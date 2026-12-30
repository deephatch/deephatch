"""Compare active Mac Quick Access package files with pinned sources, offline."""

import hashlib
from io import BytesIO
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import zlib

from dev import sdk_inventory as inv, sdk_notices as notices
from dev.sdk_inventory import require


def source_file(root, name):
    parts = name.split('/')
    require(all(part not in ('', '.', '..') and '\\' not in part for part in parts))
    path = root
    for part in parts:
        path = path / part
        require(not path.is_symlink())
    return notices.read_file(path)


def registry(package, archive, row):
    # Verify the entire compressed archive against the reviewed lock before
    # parsing any member. Read in memory only. Never extract onto disk.
    raw = notices.read_file(archive)
    require(inv.digest(raw) == row['archive_sha256'])
    seen = set()
    prefix = package.name + '/'
    with tarfile.open(fileobj=BytesIO(raw), mode='r:gz') as tar:
        for entry in tar:
            require(entry.isfile() and entry.name.startswith(prefix))
            name = entry.name[len(prefix):]
            require(name not in seen)
            seen.add(name)
            data = source_file(package, name)
            require(len(data) == entry.size and tar.extractfile(entry).read() == data)
    require('Cargo.toml' in seen)
    if row['status'] == 'Packaged':
        for doc in row['documents']:
            require(doc['path'] in seen)
            require(inv.digest(source_file(package, doc['path'])) == doc['sha256'])
    elif row['status'] == 'Gap':
        header = row['embedded_header']
        require('lib.rs' in seen and header['path'] == 'lib.rs lines 1-3')
        data = source_file(package, 'lib.rs')
        require(inv.digest(b''.join(data.splitlines(keepends=True)[:3])) == header['sha256'])
    else:
        require(row['status'] == 'Upstream root only')
    return len(seen)


def blob(data):
    # Match Git's existing object IDs for the pinned SDK checkout.
    return hashlib.sha1(b'blob %d\0' % len(data) + data, usedforsecurity=False).hexdigest().encode()


def tree(root, names):
    require((root / '.git').is_dir() and not (root / '.git').is_symlink())
    env = {'PATH': os.environ.get('PATH', os.defpath),
           'GIT_NO_LAZY_FETCH': '1', 'GIT_ALLOW_PROTOCOL': '', 'GIT_CONFIG_NOSYSTEM': '1',
           'GIT_CONFIG_GLOBAL': os.devnull}
    return subprocess.run([
        'git', '--no-replace-objects', '--git-dir=.git', 'ls-tree', '-rz', inv.PIN, '--', *names,
    ], cwd=root, env=env, capture_output=True, check=True, timeout=120).stdout


def tracked(root, names):
    entries = tree(root, names)
    require(entries.endswith(b'\0'))
    seen = set()
    for entry in entries[:-1].split(b'\0'):
        fields, path = entry.split(b'\t', 1)
        mode, kind, oid = fields.split()
        require(mode in (b'100644', b'100755') and kind == b'blob')
        name = path.decode()
        require(name not in seen and blob(source_file(root, name)) == oid)
        seen.add(name)
    for name in names:
        required = name + '/Cargo.toml' if name.startswith('crates/') else name
        require(required in seen)
    return len(seen)


def verify(packet):
    notices.verify(packet)
    raw = notices.read_file(packet / 'index.json')
    require(inv.digest(raw) == notices.INDEX_SHA256)
    rows = json.loads(raw)['packages']
    metadata = inv.metadata(notices.MANIFEST, notices.FEATURE, notices.TARGET)
    sources = {}
    for pkg in metadata['packages']:
        key = pkg['name'] + '@' + pkg['version']
        if key in rows:
            require(key not in sources and inv.source_key(pkg) == rows[key]['source'])
            sources[key] = Path(pkg['manifest_path']).parent
    require(sources.keys() == rows.keys())

    archives = files = 0
    sdk = set()
    root = None
    docs = {'Cargo.toml'}
    for key, row in rows.items():
        package = sources[key]
        require(package.resolve(strict=True) == package)
        name, version = key.split('@')
        if row['source'] == 'registry':
            require(package.name == f'{name}-{version}' and package.parents[1].name == 'src')
            archive = package.parents[2] / 'cache' / package.parent.name / (package.name + '.crate')
            files += registry(package, archive, row)
            archives += 1
        elif row['source'] == 'sdk':
            if root is None:
                root = package.parents[1]
            require(package == root / 'crates' / name)
            sdk.add('crates/' + name)
            for doc in row['documents']:
                require(inv.digest(source_file(root, doc['path'])) == doc['sha256'])
                docs.add(doc['path'])
    require(root is not None and sdk and archives)
    return archives, files, len(sdk), tracked(root, sorted(sdk | docs))


def main(args):
    if len(args) != 1:
        print('Usage: python3 -B -m dev.sdk_sources PACKET_DIRECTORY')
        return 2
    try:
        archives, files, packages, tracked_files = verify(Path(args[0]))
    except (OSError, ValueError, KeyError, TypeError, RuntimeError, EOFError,
            tarfile.TarError, zlib.error, subprocess.SubprocessError):
        print('Source evidence unavailable or changed. Check the pinned packet and local caches.')
        return 1
    print(f'{archives} registry archives and {files} unpacked files matched.')
    print(f'{packages} SDK packages and shared root evidence matched across {tracked_files} tracked files.')
    print('Mac Quick Access source comparison only. Package and distribution review remain open.')
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
