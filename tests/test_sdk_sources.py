"""Synthetic, offline provenance checks. No personal Cargo cache required."""

from contextlib import redirect_stdout
from io import BytesIO, StringIO
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

from dev import sdk_sources as sources
from dev.sdk_inventory import digest


class SourceTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.package = self.root / 'demo-1'
        self.package.mkdir()
        self.archive = self.root / 'demo-1.crate'
        self.files = {'Cargo.toml': b'[package]', 'LICENSE': b'terms', 'lib.rs': b'code'}
        for name, data in self.files.items():
            (self.package / name).write_bytes(data)
        self.row = {'status': 'Packaged', 'documents': [{'path': 'LICENSE', 'sha256': digest(b'terms')}]}
        self.write_archive(list(self.files))

    def write_archive(self, names):
        with tarfile.open(self.archive, 'w:gz') as out:
            for name in names:
                entry = tarfile.TarInfo('demo-1/' + name)
                data = self.files.get(name, b'other')
                entry.size = len(data)
                out.addfile(entry, BytesIO(data))
        self.row['archive_sha256'] = digest(self.archive.read_bytes())

    def verify(self):
        return sources.registry(self.package, self.archive, self.row)

    def test_archive_and_unpacked_source_are_both_checked(self):
        self.assertEqual(self.verify(), 3)
        (self.package / 'lib.rs').write_bytes(b'changed')
        with self.assertRaises(ValueError):
            self.verify()
        (self.package / 'lib.rs').write_bytes(b'code')
        self.archive.write_bytes(self.archive.read_bytes() + b'drift')
        with self.assertRaises(ValueError):
            self.verify()

    def test_notice_must_come_from_the_recorded_member(self):
        self.row['documents'][0]['path'] = 'lib.rs'
        with self.assertRaises(ValueError):
            self.verify()

    def test_no_ambiguous_duplicate_or_escaping_names(self):
        for path in ['lib.rs', '../outside', '/absolute', './lib.rs']:
            with self.subTest(path=path), self.assertRaises(ValueError):
                self.write_archive([*self.files, path])
                self.verify()

    def test_alias_cannot_stand_in_for_source(self):
        (self.package / 'lib.rs').rename(self.root / 'other')
        (self.package / 'lib.rs').symlink_to(self.root / 'other')
        with self.assertRaises(ValueError):
            self.verify()

    def test_sdk_bytes_must_match_the_recorded_git_blob(self):
        path = self.package / 'lib.rs'
        oid = sources.blob(b'code')
        with patch.object(sources, 'tree', return_value=b'100644 blob ' + oid + b'\tlib.rs\0'):
            self.assertEqual(sources.tracked(self.package, ['lib.rs']), 1)
            path.write_bytes(b'drift')
            with self.assertRaises(ValueError):
                sources.tracked(self.package, ['lib.rs'])

    def test_git_listing_must_cover_all_selected_package_manifests(self):
        oid = sources.blob(b'code')
        with patch.object(sources, 'tree', return_value=b'100644 blob ' + oid + b'\tlib.rs\0'):
            with self.assertRaises(ValueError):
                sources.tracked(self.package, ['lib.rs', 'crates/missing'])

    def test_unrelated_upstream_document_is_not_treated_as_packaged(self):
        self.row['status'] = 'Upstream root only'
        self.row['documents'][0]['path'] = 'upstream-only'
        self.assertEqual(self.verify(), 3)

    def test_embedded_header_must_match_first_three_lines(self):
        self.row.update(status='Gap', documents=[], embedded_header={
            'path': 'lib.rs lines 1-3', 'sha256': digest(b'first\nsecond\nthird\n')})
        self.files['lib.rs'] = b'first\nsecond\nthird\ncode'
        (self.package / 'lib.rs').write_bytes(self.files['lib.rs'])
        self.write_archive(list(self.files))
        self.assertEqual(self.verify(), 3)
        self.row['embedded_header']['sha256'] = digest(b'code')
        with self.assertRaises(ValueError):
            self.verify()

    def test_diagnostics_are_fixed(self):
        output = StringIO()
        with patch.object(sources, 'verify', side_effect=ValueError('private-input')), redirect_stdout(output):
            self.assertEqual(sources.main(['private-input']), 1)
        self.assertNotIn('private-input', output.getvalue())
