"""Explicit developer-only provisioning on Docker Desktop for macOS. See #22."""

import json
import os
from pathlib import Path
import re
import secrets
import socket
import stat
import subprocess
import sys
import tempfile

from . import isolation_preflight as policy
from .multi_client import BINARY, Client, require

HERE = Path(__file__).resolve().parent
HOME = Path.home()
ROOT = HOME / ".local/state/deephatch/vaultwarden-multi"
PROJECT = policy._PROJECT
CONTAINER = PROJECT + "-vaultwarden-1"
IMAGE = policy._EFFECTIVE_CONFIG["services"]["vaultwarden"]["image"]
LABEL = "org.deephatch.fixture-generation"
SOCKET = "unix://" + str(HOME / ".docker/run/docker.sock")
TLS_FILES = {"server.crt", "server.key", "ca.crt"}
FILES = {"password", "generation", "seed-attempted", "ready"}
TEMPORARY = [
    "/usr/bin/timeout", "--kill-after=5s", "150s", "/bin/sh", "-ec",
    "mkdir /data/.signup-once && exec /start.sh",
]
OPERATIONS = {
    ("provision", "--allow-temporary-registration"): "provision",
    ("verify",): "verify",
    ("reset", "--delete", PROJECT): "reset",
}


def run(*args, stdin=None, home=HOME):
    env = {"HOME": str(home), "PATH": "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"}
    return subprocess.run(
        args, env=env, input=stdin, capture_output=True, check=True, timeout=45,
    ).stdout


def docker(*args, stdin=None):
    # Select the verified local daemon explicitly even if the current context changes.
    return run("docker", "--host", SOCKET, *args, stdin=stdin)


def check_context():
    require(sys.platform == "darwin")
    require(run("docker", "context", "show").strip() == b"desktop-linux")
    endpoint = run("docker", "context", "inspect", "desktop-linux",
                   "--format", "{{.Endpoints.docker.Host}}")
    require(endpoint.decode().strip() == SOCKET)
    require(docker("info", "--format", "{{.OperatingSystem}}").strip() == b"Docker Desktop")
    require(docker("compose", "version", "--short").strip().lstrip(b"v") == b"5.8.1")


def private(path, directory=False):
    info = path.lstat()
    require(info.st_uid == os.getuid() and info.st_mode & 0o077 == 0)
    if directory:
        require(stat.S_ISDIR(info.st_mode))
    else:
        require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1)


def parents():
    require(ROOT == HOME / ".local/state/deephatch/vaultwarden-multi")
    for path in reversed(ROOT.parents):
        if not os.path.lexists(path):
            require(path.is_relative_to(HOME))
            path.mkdir(mode=0o700)
        info = path.lstat()
        require(stat.S_ISDIR(info.st_mode) and info.st_uid in (0, os.getuid()))
        require(not info.st_mode & 0o022)
    private(ROOT.parent, directory=True)


def inspect_state():
    private(ROOT, directory=True)
    for path in ROOT.iterdir():
        if path.name == "tls":
            private(path, directory=True)
            for cert in path.iterdir():
                require(cert.name in TLS_FILES)
                private(cert)
        else:
            require(path.name in FILES)
            private(path)
    generation = (ROOT / "generation").read_text(encoding="ascii")
    require(re.fullmatch("[a-f0-9]{32}", generation))
    return generation


def components(config):
    return [config["services"]["vaultwarden"], config["networks"]["fixture"],
            *config["volumes"].values()]


def config_for(generation, temporary):
    config = json.loads((HERE / "multi.json").read_bytes())
    for part in components(config):
        require("labels" not in part)
        part["labels"] = {LABEL: generation}
    if temporary:
        server = config["services"]["vaultwarden"]
        server["entrypoint"] = TEMPORARY
        server["environment"]["SIGNUPS_ALLOWED"] = "true"
    return config


def validate_config(effective, generation, temporary):
    # Project Compose 5.8.1's normalized defaults onto the offline contract.
    for part in components(effective):
        require(part.pop("labels") == {LABEL: generation})
    svc = effective["services"]["vaultwarden"]
    require(svc.pop("command") is None)
    require(svc.pop("entrypoint") == (TEMPORARY if temporary else None))
    require(effective["networks"]["fixture"].pop("ipam") == {})
    require(svc["ports"][0].pop("mode") == "ingress")
    require(svc["networks"] == {"fixture": None})
    svc["networks"] = ["fixture"]
    if temporary:
        require(svc["environment"]["SIGNUPS_ALLOWED"] == "true")
        svc["environment"]["SIGNUPS_ALLOWED"] = "false"
    require(policy._matches_config(effective))


def compose(generation, *args, temporary=False):
    # Feed the exact bytes we checked. Never leave a signup-enabled file on disk.
    data = json.dumps(config_for(generation, temporary)).encode()
    flags = ("compose", "--env-file", "/dev/null", "-p", PROJECT, "-f", "-")
    effective = docker(*flags, "config", "--format", "json", stdin=data)
    validate_config(json.loads(effective), generation, temporary)
    return docker(*flags, *args, stdin=data)


def resource_identity(key, generation, container_id):
    kind, name = key
    obj, = json.loads(docker(kind, "inspect", name))
    require(obj.get("Name") == ("/" + name if kind == "container" else name))
    labels = (obj["Config"] if kind == "container" else obj)["Labels"]
    label, value = policy._RESOURCE_LABELS[key]
    require(labels and labels.get(policy._PROJECT_LABEL) == PROJECT)
    require(labels.get(label) == value and labels.get(LABEL) == generation)
    if kind == "volume":
        # Docker exposes no immutable local-volume ID or conditional remove.
        # Compare creation and ownership metadata immediately before removal.
        require(obj["Driver"] == "local" and obj["Scope"] == "local" and not obj["Options"])
        require(obj["CreatedAt"] and obj["Mountpoint"])
        identity = (obj["CreatedAt"], obj["Mountpoint"], obj["Driver"], obj["Scope"],
                    tuple(sorted(labels.items())))
    else:
        identity = obj["Id"]
        require(re.fullmatch("[a-f0-9]{64}", identity))
    if kind != "container":
        target = name if kind == "volume" else identity
        consumers = docker("ps", "-a", "--no-trunc", "--filter", kind + "=" + target,
                           "--format", "{{.ID}}")
        allowed = {container_id} if container_id else set()
        require(set(consumers.decode().splitlines()) <= allowed)
    return identity


def inventory(generation, *, partial=False):
    found = {}
    for kind in ("container", "network", "volume"):
        field = "{{.Names}}" if kind == "container" else "{{.Name}}"
        all_states = ("-a",) if kind == "container" else ()
        for extra in ((), ("--filter", "label=" + policy._PROJECT_LABEL + "=" + PROJECT)):
            names = docker(kind, "ls", *all_states, *extra, "--format", field)
            for name in names.decode().splitlines():
                if not extra and not name.startswith(PROJECT):
                    continue
                key = (kind, name)
                require(generation and key in policy._RESOURCE_LABELS)
                identity = resource_identity(key, generation, found.get(("container", CONTAINER)))
                require(key not in found or found[key] == identity)
                found[key] = identity
    if generation and not partial:
        require(found.keys() == policy._RESOURCE_LABELS.keys())
    return found


def start(generation, client, temporary=False):
    inventory(generation)
    compose(generation, "up", "-d", "--wait", "--wait-timeout", "25",
            "--pull", "never", temporary=temporary)
    health(generation, client, temporary)


def health(generation, client, temporary=False):
    inventory(generation)
    obj, = json.loads(docker("inspect", CONTAINER))
    require(obj["State"]["Health"]["Status"] == "healthy")
    require(obj["Config"]["Image"].removeprefix("docker.io/") == IMAGE.removeprefix("docker.io/"))
    require("SIGNUPS_ALLOWED=" + str(temporary).lower() in obj["Config"]["Env"])
    require(obj["NetworkSettings"]["Ports"] == {
        "8080/tcp": [{"HostIp": "127.0.0.1", "HostPort": "18281"}],
    })
    require(obj["HostConfig"]["ReadonlyRootfs"] is True)
    require(obj["HostConfig"]["CapDrop"] == ["ALL"])
    require("no-new-privileges:true" in obj["HostConfig"]["SecurityOpt"])
    require({(m["Type"], m["Name"], m["Destination"], m["RW"]) for m in obj["Mounts"]
             if m["Type"] != "tmpfs"} == {
                 ("volume", PROJECT + "_vault-data", "/data", True),
                 ("volume", PROJECT + "_tls", "/tls", False),
             })
    require(set(obj["NetworkSettings"]["Networks"]) == {PROJECT + "_fixture"})
    expected_env = config_for(generation, temporary)["services"]["vaultwarden"]["environment"]
    require(all(key + "=" + value in obj["Config"]["Env"] for key, value in expected_env.items()))
    if temporary:
        require(obj["Config"]["Entrypoint"] == TEMPORARY)
    client.check_registration(temporary)


def register(generation, client):
    payload = client.sdk("register")
    try:
        start(generation, client, temporary=True)
        client.register(payload)
    finally:
        start(generation, client)


def create():
    inventory(None)
    with socket.socket() as port:
        port.bind(("127.0.0.1", 18281))
    ROOT.mkdir(mode=0o700)
    generation = secrets.token_hex(16)
    (ROOT / "generation").write_text(generation, encoding="ascii")
    with tempfile.TemporaryDirectory(dir=ROOT.parent) as scratch:
        # Give the standing TLS generator an empty private HOME. Only its fresh
        # leaf and CA certificate move into this generation.
        run("/bin/sh", str(HERE / "create-tls.sh"), home=scratch)
        (Path(scratch) / ".local/state/deephatch/vaultwarden/tls").rename(ROOT / "tls")
    with (ROOT / "password").open("x", encoding="ascii") as file:
        file.write(secrets.token_urlsafe(32))
    require(inspect_state() == generation)
    compose(generation, "create", "--no-build", "--pull", "never")
    inventory(generation)
    archive = run("tar", "--format=ustar", "-C", str(ROOT / "tls"), "-cf", "-", *sorted(TLS_FILES))
    docker("run", "--rm", "-i", "--network", "none", "--read-only", "--cap-drop", "ALL",
           "--security-opt", "no-new-privileges:true", "--mount",
           "type=volume,src=" + PROJECT + "_tls,dst=/tls,volume-nocopy",
           "--entrypoint", "tar", IMAGE, "-xf", "-", "--no-same-owner", "-C", "/tls",
           stdin=archive)
    client = Client(ROOT)
    start(generation, client)
    register(generation, client)
    verified = client.verify(seed=True)
    with (ROOT / "ready").open("x", encoding="utf-8") as file:
        json.dump(verified, file)


def reset():
    generation = inspect_state()
    compose(generation, "config", "--quiet")
    remaining = inventory(generation, partial=True)

    def recheck(key):
        require(inventory(generation, partial=True) == remaining)
        require(inspect_state() == generation)
        identity = resource_identity(key, generation, remaining.get(("container", CONTAINER)))
        require(identity == remaining[key])

    # Keep the initial identities throughout teardown. Never follow a new
    # object that happens to acquire the old Compose name after inspection.
    for key in policy._RESOURCE_LABELS:
        if key not in remaining:
            continue
        kind, name = key
        target = name if kind == "volume" else remaining[key]
        if kind == "container":
            recheck(key)
            docker("stop", target)
        recheck(key)
        docker(kind, "rm", target)
        del remaining[key]
    inventory(None)
    require(inspect_state() == generation)
    for name in TLS_FILES:
        (ROOT / "tls" / name).unlink(missing_ok=True)
    if (ROOT / "tls").exists():
        (ROOT / "tls").rmdir()
    for name in FILES - {"generation"}:
        (ROOT / name).unlink(missing_ok=True)
    (ROOT / "generation").unlink()
    ROOT.rmdir()


def execute(operation):
    check_context()
    if operation == "reset":
        reset()
        return
    require(BINARY.is_file() and not BINARY.is_symlink())
    if not os.path.lexists(ROOT):
        require(operation == "provision")
        create()
        return
    generation = inspect_state()
    compose(generation, "config", "--quiet")
    ready = json.loads((ROOT / "ready").read_bytes())
    client = Client(ROOT)
    health(generation, client)
    require(ready == client.verify())


def main(args):
    operation = OPERATIONS.get(tuple(args))
    if not operation:
        print("Use verify, provision --allow-temporary-registration or reset --delete " + PROJECT)
        return 2
    try:
        import fcntl

        os.umask(0o077)
        parents()
        fd = os.open(ROOT.parent, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            execute(operation)
        finally:
            os.close(fd)
    except (Exception, KeyboardInterrupt):
        print("Fixture operation failed. Check isolation and readiness before any approved reset.")
        return 1
    print("Disposable fixture removed." if operation == "reset" else "Verified all five items.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
