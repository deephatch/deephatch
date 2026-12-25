"""Exercise the disposable controller with a private filesystem and no external I/O."""

from contextlib import ExitStack, contextmanager, redirect_stderr, redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from uuid import UUID

from dev.vaultwarden import multi as m, multi_client as client
from dev.vaultwarden.synthetic_dataset import load_dataset

if __package__:
    from . import test_multi_provision as fixtures
else:  # unittest discover -s tests
    import test_multi_provision as fixtures


PROVISION = ["provision", "--allow-temporary-registration"]
RESET = ["reset", "--delete", m.PROJECT]
FAILED = "Fixture operation failed. Check isolation and readiness before any approved reset."
VERIFIED = "Verified all five items."


class Environment:
    """Fake the external tools and vault, retaining real seed, readback and reset logic."""

    def __init__(self, failure):
        self.failure = failure
        self.injected = []
        self.changes = []
        self.starts = []
        self.enabled = False
        self.engine = None
        self.rows = {}
        self.details = []
        self.syncs = 0
        self.number = 0

    def fail(self, stage):
        if stage == self.failure:
            self.injected.append(stage)
            raise OSError("private backend diagnostic")

    def run(self, *args, home=None):
        if args == ("/bin/sh", str(m.HERE / "create-tls.sh")):
            self.changes.append("tls")
            self.fail("tls")
            if Path(home).parent == m.ROOT.parent:
                tls = Path(home) / ".local/state/deephatch/vaultwarden/tls"
                tls.mkdir(parents=True)
                for name in m.TLS_FILES:
                    (tls / name).write_bytes(b"inert")
                return b""
        if args == ("tar", "--format=ustar", "-C", str(m.ROOT / "tls"),
                    "-cf", "-", *sorted(m.TLS_FILES)):
            return b"archive"
        raise AssertionError("unexpected tool")

    def docker(self, *args, stdin=None):
        if args[:2] == ("run", "--rm") and stdin == b"archive":
            self.changes.append("staging")
            self.fail("staging")
            return b""
        if args[:2] == ("inspect", m.CONTAINER):
            return self.runtime()
        if args[0] != "compose":
            if self.engine is None and args[1] == "ls":
                return b""
            if args[0] == "stop" or args[1] == "rm":
                self.changes.append("teardown")
            return self.engine(*args)

        flags = ("compose", "--env-file", "/dev/null", "-p", m.PROJECT, "-f", "-")
        if args[:len(flags)] != flags:
            raise AssertionError("unexpected compose flags")
        action = args[len(flags):]
        config = json.loads(stdin)
        temporary = config["services"]["vaultwarden"]["environment"]["SIGNUPS_ALLOWED"] == "true"
        if config != m.config_for(fixtures.GEN, temporary):
            raise AssertionError("unexpected compose input")
        if action == ("config", "--format", "json"):
            return json.dumps(fixtures.normalized(temporary)).encode()
        if action == ("config", "--quiet") and not temporary:
            return b""
        if action == ("create", "--no-build", "--pull", "never") and not temporary:
            self.changes.append("compose")
            self.engine = fixtures.FakeDocker()
            self.number += 1
            self.owner = str(UUID(int=self.number * 10))
            self.rows.clear()
            self.starts.clear()
            self.fail("compose")
            return b""
        if action == ("up", "-d", "--wait", "--wait-timeout", "25", "--pull", "never"):
            self.changes.append("up")
            self.starts.append(temporary)
            if self.enabled and not temporary:
                self.fail("restoration")
            self.enabled = temporary
            self.fail("temporary-start" if temporary else "start")
            return b""
        raise AssertionError("unexpected compose action")

    def runtime(self):
        service = m.config_for(fixtures.GEN, self.enabled)["services"]["vaultwarden"]
        return json.dumps([{
            "State": {"Health": {"Status": "healthy"}},
            "Config": {"Image": m.IMAGE, "Entrypoint": service.get("entrypoint"),
                       "Env": [f"{key}={value}" for key, value in service["environment"].items()]},
            "NetworkSettings": {"Networks": {m.PROJECT + "_fixture": {}},
                                "Ports": {"8080/tcp": [{"HostIp": "127.0.0.1", "HostPort": "18281"}]}},
            "HostConfig": {"ReadonlyRootfs": True, "CapDrop": ["ALL"],
                           "SecurityOpt": ["no-new-privileges:true"]},
            "Mounts": [{"Type": "volume", "Name": m.PROJECT + "_" + volume["source"],
                        "Destination": volume["target"], "RW": not volume.get("read_only")}
                       for volume in service["volumes"]],
        }]).encode()

    def sdk(self, operation, **data):
        if operation == "register":
            return {}
        if operation == "login":
            return "synthetic"
        if operation == "encrypt":
            self.changes.append("encrypt")
            return [{"content": item} for item in data["items"]]
        if operation == "decrypt":
            return [dict(title=row["content"]["title"], notes=row["content"].get("notes"))
                    for row in data["items"]]
        raise AssertionError("unexpected SDK operation")

    def request(self, path, payload=None, *, token=None, form=False):
        if path == "/api/config":
            return {"settings": {"disableUserRegistration": not self.enabled}}
        if self.enabled:
            if path == "/identity/accounts/register/send-verification-email":
                self.changes.append("registration")
                return "example"
            if path == "/identity/accounts/register/finish":
                self.changes.append("finish")
                self.fail("registration")
                return
            raise AssertionError("unexpected operation while signups enabled")
        if path == "/identity/connect/token" and form:
            unlock = {"Salt": client.ACCOUNT, "MasterKeyWrappedUserKey": "synthetic"}
            return {"access_token": "sample", "UserDecryptionOptions": {"MasterPasswordUnlock": unlock}}
        if token != "sample":
            raise AssertionError("missing synthetic token")
        if path == "/api/sync?excludeDomains=true":
            self.syncs += 1
            return {"profile": dict(id=self.owner, email=client.ACCOUNT, organizations=[]),
                    "ciphers": list(reversed(self.rows.values()))}
        if path == "/api/ciphers" and payload["encryptedFor"] == self.owner:
            self.changes.append("post")
            ident = str(UUID(int=self.number * 10 + len(self.rows) + 1))
            item = payload["content"]
            kind = {"secure_note": 2, "card": 3, "identity": 4}[item["kind"]]
            self.rows[ident] = dict(id=ident, type=kind, content=item,
                                    deletedDate=None, organizationId=None)
            if len(self.rows) == 2:
                self.fail("partial-seed")  # Accepted, then the response is lost.
            return
        if path.startswith("/api/ciphers/"):
            ident = path.split("/")[-1]
            self.details.append(ident)
            self.fail("verification")
            return self.rows[ident]
        raise AssertionError("unexpected request")


@unittest.skipUnless(os.name == "posix", "POSIX directory locks and file modes")
class Lifecycle(unittest.TestCase):
    @contextmanager
    def isolated(self, failure=None):
        env = Environment(failure)
        with ExitStack() as stack:
            root = Path(stack.enter_context(TemporaryDirectory())) / "vaultwarden-multi"
            stack.enter_context(patch.multiple(
                m, ROOT=root, BINARY=Path(__file__), run=env.run, docker=env.docker,
                parents=lambda: m.private(root.parent, directory=True), check_context=lambda: None,
            ))
            stack.enter_context(patch.object(m.secrets, "token_hex", side_effect=lambda _: fixtures.GEN))
            stack.enter_context(patch.object(m.secrets, "token_urlsafe", return_value="fictional"))
            stack.enter_context(patch.object(client.ssl, "SSLContext", autospec=True))
            stack.enter_context(patch.object(client.Client, "request", side_effect=env.request))
            stack.enter_context(patch.object(client.Client, "sdk", side_effect=env.sdk))
            port = stack.enter_context(patch.object(m.socket, "socket", autospec=True))
            for target, name in ((m.subprocess, "run"), (m.subprocess, "Popen"),
                                 (client, "HTTPSConnection"), (m.socket, "create_connection")):
                guard = stack.enter_context(patch.object(target, name, side_effect=AssertionError))
                stack.callback(guard.assert_not_called)
            if failure == "publication":
                def incomplete(_, file):
                    file.write("{")
                    env.fail("publication")
                stack.enter_context(patch.object(m.json, "dump", side_effect=incomplete))
            yield env
            self.assertEqual(port.call_count, env.changes.count("tls"))
            port.return_value.__enter__.return_value.bind.assert_called_with(("127.0.0.1", 18281))

    def invoke(self, args, expected):
        with redirect_stdout(StringIO()) as output, redirect_stderr(StringIO()) as errors:
            previous = os.umask(0o077)
            try:
                result = m.main(args)
            finally:
                os.umask(previous)
        self.assertEqual(errors.getvalue(), "")
        self.assertEqual(output.getvalue(), expected + "\n")
        self.assertEqual(result, 1 if expected == FAILED else 0)

    def test_two_fresh_generations_and_read_only_repeats(self):
        with self.isolated() as env:
            receipts = []
            for generation in ("a" * 32, "b" * 32):
                with patch.object(fixtures, "GEN", generation):
                    self.invoke(PROVISION, VERIFIED)
                    self.assertEqual(m.inspect_state(), generation)
                    self.assertEqual(env.starts, [False, True, False])
                    self.assertFalse(env.enabled)
                    ready = json.loads((m.ROOT / "ready").read_bytes())
                    receipts.append(ready)
                    self.assertEqual(ready["generation"], env.owner)
                    self.assertEqual({key: env.rows[ident]["content"]
                                      for key, ident in ready["ids"].items()}, load_dataset())
                    changes = env.changes.copy()
                    self.assertEqual(changes.count("post"), 5 * len(receipts))
                    self.assertEqual(changes.count("finish"), len(receipts))
                    for args in (PROVISION, ["verify"]):
                        env.details.clear()
                        before = env.syncs
                        self.invoke(args, VERIFIED)
                        self.assertEqual(env.syncs, before + 1)
                        self.assertCountEqual(env.details, env.rows.keys())
                        self.assertEqual(env.changes, changes)
                        self.assertEqual(json.loads((m.ROOT / "ready").read_bytes()), ready)
                    self.invoke(RESET, "Disposable fixture removed.")
                    self.assertFalse(m.ROOT.exists())
                    self.assertFalse(env.engine.objects)
            first, second = receipts
            self.assertNotEqual(first["generation"], second["generation"])
            self.assertTrue(set(first["ids"].values()).isdisjoint(second["ids"].values()))

    def test_complete_receipt_after_lost_acknowledgement_requires_readback(self):
        with self.isolated("after-write") as env:
            dump = json.dump

            def written(receipt, file):
                dump(receipt, file)
                env.fail("after-write")

            with patch.object(m.json, "dump", side_effect=written):
                self.invoke(PROVISION, FAILED)
            self.assertEqual(env.injected, ["after-write"])
            self.assertEqual(env.changes.count("post"), 5)
            changes = env.changes.copy()
            env.details.clear()
            self.invoke(PROVISION, VERIFIED)
            self.assertCountEqual(env.details, env.rows.keys())
            env.rows.popitem()
            self.invoke(PROVISION, FAILED)
            self.assertEqual(env.changes, changes)

    def test_interruption_never_reopens_or_reseeds_on_retry(self):
        for stage in ("tls", "compose", "staging", "start", "temporary-start", "registration",
                      "restoration", "partial-seed", "verification", "publication"):
            with self.subTest(stage=stage), self.isolated(stage) as env:
                self.invoke(PROVISION, FAILED)
                self.assertEqual(env.injected, [stage])
                self.assertEqual(m.inspect_state(), fixtures.GEN)
                posts = {"partial-seed": 2, "verification": 5, "publication": 5}.get(stage, 0)
                self.assertEqual(env.changes.count("post"), posts)
                self.assertEqual((m.ROOT / "seed-attempted").exists(), bool(posts))
                if stage not in ("tls", "compose", "staging", "start"):
                    self.assertEqual(env.starts, [False, True, False])
                # A failed restore can leave only the bounded temporary service.
                self.assertEqual(env.enabled, stage == "restoration")
                ready = m.ROOT / "ready"
                if ready.exists():
                    self.assertEqual(stage, "publication")
                    with self.assertRaises(json.JSONDecodeError):
                        json.loads(ready.read_bytes())
                env.failure = None
                changes = env.changes.copy()
                for args in (PROVISION, ["verify"]):
                    self.invoke(args, FAILED)
                    self.assertEqual(env.changes, changes)
                self.invoke(RESET, "Disposable fixture removed.")
                self.assertFalse(m.ROOT.exists())
