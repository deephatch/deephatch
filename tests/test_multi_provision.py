"""Offline tests for the disposable fixture. Never contact Docker or a vault."""

import contextlib
import io
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import Mock, patch
from uuid import UUID

from dev.vaultwarden import multi as m
from dev.vaultwarden.multi_client import ACCOUNT, Client, FixtureError
from dev.vaultwarden.synthetic_dataset import load_dataset


GEN = "a" * 32


def normalized(temporary=False):
    config = m.config_for(GEN, temporary)
    svc = config["services"]["vaultwarden"]
    svc["command"] = None
    svc.setdefault("entrypoint", None)
    svc["ports"][0]["mode"] = "ingress"
    svc["networks"] = {"fixture": None}
    config["networks"]["fixture"]["ipam"] = {}
    for section in ("networks", "volumes"):
        for key, value in config[section].items():
            value["name"] = m.PROJECT + "_" + key
    return config


class Operations(unittest.TestCase):
    def test_exact_approval_arguments_and_fixed_diagnostics(self):
        with patch.object(m, "execute") as execute, contextlib.redirect_stdout(io.StringIO()):
            for args in ([], ["provision"], ["reset"], ["reset", "--delete", "other"]):
                self.assertEqual(m.main(args), 2)
            execute.assert_not_called()

    @unittest.skipUnless(os.name == "posix", "POSIX fixture runner")
    def test_no_output_from_failing_backend(self):
        with TemporaryDirectory() as parent, patch.object(m, "parents"), \
                patch.object(m, "ROOT", Path(parent) / "vaultwarden-multi"), \
                patch.object(m, "execute", side_effect=ValueError("sensitive")), \
                contextlib.redirect_stdout(io.StringIO()) as output:
            old = os.umask(0o077)
            try:
                self.assertEqual(m.main(["verify"]), 1)
            finally:
                os.umask(old)
            self.assertNotIn("sensitive", output.getvalue())

    def test_config_rejects_drift_and_registration_outside_the_window(self):
        for temporary in (False, True):
            m.validate_config(normalized(temporary), GEN, temporary)
            for key, invalid in (("read_only", False), ("entrypoint", ["sh"]),
                                 ("ports", []), ("labels", {})):
                config = normalized(temporary)
                config["services"]["vaultwarden"][key] = invalid
                with self.assertRaises((FixtureError, IndexError)):
                    m.validate_config(config, GEN, temporary)
        self.assertEqual(m.TEMPORARY[:3], ["/usr/bin/timeout", "--kill-after=5s", "150s"])
        self.assertIn("mkdir /data/.signup-once && exec", m.TEMPORARY[-1])
        with self.assertRaises(FixtureError):
            m.validate_config(normalized(True), GEN, False)

    def test_registration_always_restores_closed_service(self):
        for failed_at in ("start", "register", "none"):
            client = Mock()
            if failed_at == "register":
                client.register.side_effect = TimeoutError
            with patch.object(m, "start") as start:
                if failed_at == "start":
                    start.side_effect = [TimeoutError(), None]
                if failed_at == "none":
                    m.register(GEN, client)
                else:
                    with self.assertRaises(TimeoutError):
                        m.register(GEN, client)
                self.assertEqual([call.kwargs for call in start.call_args_list],
                                 [{"temporary": True}, {}])

    def test_foreign_consumer_or_label_blocks_reset(self):
        name = m.PROJECT + "_tls"
        for generation, user in (("bad", m.CONTAINER), (GEN, "unrelated")):
            def fake(kind, verb, *args):
                if kind == "ps":
                    return user.encode()
                if verb == "ls":
                    return name.encode() if kind == "volume" else b""
                return json.dumps([{"Name": name, "CreatedAt": "before", "Mountpoint": "/fixture",
                                    "Driver": "local", "Scope": "local", "Options": None, "Labels": {
                    m.LABEL: generation, m.policy._PROJECT_LABEL: m.PROJECT,
                    "com.docker.compose.volume": "tls",
                }}]).encode()
            with patch.object(m, "docker", side_effect=fake), self.assertRaises(FixtureError):
                m.inventory(GEN, partial=True)


class FakeDocker:
    """Independent name listings and immutable identifiers for reset tests."""

    def __init__(self):
        self.objects = {(kind, name): {"container": "a" * 64, "network": "b" * 64}.get(kind, name)
                        for kind, name in m.policy._RESOURCE_LABELS}
        self.consumer = "a" * 64
        self.created = "earlier"
        self.actions = []

    def __call__(self, *args):
        kind, verb, *rest = args
        if kind == "stop":
            self.actions.append(args)
            return b""
        if kind == "ps":
            return self.consumer.encode()
        if verb == "ls":
            return "\n".join(name for k, name in self.objects if k == kind).encode()
        if verb == "rm":
            self.actions.append(args)
            key, = [key for key, ident in self.objects.items() if ident == rest[0]]
            del self.objects[key]
            if kind == "container":
                self.consumer = ""
            return b""
        if verb != "inspect":
            raise AssertionError("unexpected Docker operation")
        name, = rest
        key = kind, name
        label, value = m.policy._RESOURCE_LABELS[key]
        labels = {m.LABEL: GEN, m.policy._PROJECT_LABEL: m.PROJECT, label: value}
        obj = {"Name": name, "Id": self.objects[key], "Labels": labels, "CreatedAt": self.created,
               "Driver": "local", "Scope": "local", "Options": None, "Mountpoint": "/fixture"}
        if kind == "container":
            obj.update(Name="/" + name, Config={"Labels": labels})
        return json.dumps([obj]).encode()


@unittest.skipUnless(os.name == "posix", "POSIX file modes")
class PrivateState(unittest.TestCase):
    def setUp(self):
        folder = TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name) / "vaultwarden-multi"
        self.root.mkdir(mode=0o700)
        self.save("generation", GEN)
        compose = patch.object(m, "compose")
        compose.start()
        self.addCleanup(compose.stop)
        setting = patch.object(m, "ROOT", self.root)
        setting.start()
        self.addCleanup(setting.stop)

    def save(self, file, data):
        path = self.root / file
        path.write_text(data)
        path.chmod(0o600)

    def test_real_tls_generator_publishes_only_the_allowed_files(self):
        with TemporaryDirectory(dir=self.root.parent) as home:
            state = Path(home) / ".local/state/deephatch/vaultwarden"
            tls = state / "tls"
            script = str(m.HERE / "create-tls.sh")
            m.run("/bin/sh", script, home=home)
            self.assertEqual({p.name for p in state.iterdir()}, {"tls"})
            self.assertEqual({p.name for p in tls.iterdir()}, {"ca.crt", "server.crt", "server.key"})
            certificate = (tls / "server.crt").read_bytes()
            m.run("/bin/sh", script, home=home)
            self.assertTrue((tls / "server.crt").read_bytes() == certificate)
            tls.rename(self.root / "tls")
            self.assertEqual(m.inspect_state(), GEN)

    def test_legacy_or_symlinked_state_never_removed(self):
        self.save("unknown", "")
        with patch.object(m, "docker") as docker:
            with self.assertRaises(FixtureError):
                m.reset()
            (self.root / "unknown").unlink()
            (self.root / "tls").symlink_to(self.root.parent, target_is_directory=True)
            with self.assertRaises(FixtureError):
                m.reset()
            docker.assert_not_called()

    def test_partial_reset_keeps_generation_until_teardown_finishes(self):
        key = ("volume", m.PROJECT + "_tls")
        with patch.object(m, "inventory", return_value={key: "original"}), \
                patch.object(m, "resource_identity", return_value="original"), \
                patch.object(m, "docker", side_effect=TimeoutError):
            with self.assertRaises(TimeoutError):
                m.reset()
        self.assertEqual(m.inspect_state(), GEN)
        with patch.object(m, "inventory", side_effect=[{key: "original"}] * 2 + [{}]), \
                patch.object(m, "resource_identity", return_value="original"), \
                patch.object(m, "docker") as docker:
            m.reset()
            docker.assert_called_once_with("volume", "rm", key[1])
        self.assertFalse(self.root.exists())

    def test_replacement_after_stop_cannot_remove_same_name_container(self):
        key = ("container", m.CONTAINER)
        first = {key: "a" * 64}
        second = {key: "b" * 64}
        with patch.object(m, "inventory", side_effect=[first, first, second]), \
                patch.object(m, "resource_identity", return_value=first[key]), \
                patch.object(m, "docker") as docker:
            with self.assertRaises(FixtureError):
                m.reset()
            docker.assert_called_once_with("stop", first[key])
        self.assertEqual(m.inspect_state(), GEN)

    def test_replacement_prior_to_removal_blocks_network_or_volume_delete(self):
        for key in [("network", m.PROJECT + "_fixture"), ("volume", m.PROJECT + "_tls")]:
            with patch.object(m, "inventory", return_value={key: "a" * 64}), \
                    patch.object(m, "resource_identity", return_value="b" * 64), \
                    patch.object(m, "docker") as docker:
                with self.assertRaises(FixtureError):
                    m.reset()
                docker.assert_not_called()
            self.assertEqual(m.inspect_state(), GEN)

    def test_changed_generation_after_stop_blocks_removal(self):
        objects = {("container", m.CONTAINER): "c" * 64}
        with patch.object(m, "inventory", return_value=objects), \
                patch.object(m, "resource_identity", return_value="c" * 64), \
                patch.object(m, "docker", side_effect=lambda *_: self.save("generation", "d" * 32)) as docker:
            with self.assertRaises(FixtureError):
                m.reset()
            docker.assert_called_once_with("stop", "c" * 64)
        self.assertEqual(m.inspect_state(), "d" * 32)

    def test_reset_targets_verified_ids_and_volumes_without_consumers(self):
        engine = FakeDocker()
        with patch.object(m, "docker", side_effect=engine):
            m.reset()
        self.assertEqual(engine.actions, [
            ("stop", "a" * 64),
            ("container", "rm", "a" * 64),
            ("network", "rm", "b" * 64),
            ("volume", "rm", m.PROJECT + "_vault-data"),
            ("volume", "rm", m.PROJECT + "_tls"),
        ])
        self.assertFalse(self.root.exists())

    def test_same_name_consumer_or_recreated_volume_blocks_teardown(self):
        for mutation in ("consumer", "created"):
            engine = FakeDocker()
            def replace(*args):
                output = engine(*args)
                if args[:2] == ("network", "rm"):
                    if mutation == "consumer":
                        engine.consumer = "f" * 64
                    else:
                        engine.created = "later"
                return output
            with patch.object(m, "docker", side_effect=replace), self.assertRaises(FixtureError):
                m.reset()
            self.assertEqual(len(engine.actions), 3)
            self.assertEqual(m.inspect_state(), GEN)

    def test_repeated_provision_is_read_only_or_refuses_partial_state(self):
        with patch.object(m, "check_context"), patch.object(m, "BINARY", Path(__file__)), \
                patch.object(m, "Client") as client, patch.object(m, "create") as create, \
                patch.object(m, "health"):
            with self.assertRaises(FileNotFoundError):
                m.execute("provision")
            self.save("ready", '{"ids":{}}')
            client.return_value.verify.return_value = {"ids": {}}
            m.execute("provision")
            client.return_value.verify.assert_called_once_with()
            client.return_value.verify.return_value = {"ids": {"x": "y"}}
            with self.assertRaises(FixtureError):
                m.execute("provision")
            create.assert_not_called()


class SyntheticClient(unittest.TestCase):
    def test_independent_details_and_duplicate_identity(self):
        items = list(load_dataset().values())
        kinds = {"secure_note": 2, "card": 3, "identity": 4}
        rows = [dict(id=str(UUID(int=index)), type=kinds[item["kind"]],
                     deletedDate=None, organizationId=None, content=item)
                for index, item in enumerate(items, start=1)]
        by_id = {row["id"]: row for row in rows}
        profile = dict(id=str(UUID(int=12)), email=ACCOUNT, organizations=[])
        auth = {"access_token": "fixture", "UserDecryptionOptions": {
            "MasterPasswordUnlock": {"Salt": ACCOUNT, "MasterKeyWrappedUserKey": "wrapped"},
        }}

        def request(path, *args, **kwargs):
            if path == "/identity/connect/token":
                return auth
            if path.startswith("/api/sync"):
                return {"profile": profile, "ciphers": list(reversed(rows))}
            return by_id[path.split("/")[-1]]

        def sdk(op, **kwargs):
            if op == "login":
                return "fixture"
            return [dict(title=row["content"]["title"], notes=row["content"].get("notes"))
                    for row in kwargs["items"]]

        client = Client.__new__(Client)
        client.request = Mock(side_effect=request)
        client.sdk = sdk
        client.check_registration = Mock()
        result = client.verify()
        self.assertEqual(len(result["ids"]), 5)
        self.assertEqual(client.request.call_count, 7)
        with self.assertRaises(FixtureError):
            client.verify(seed=True)
        for delta in (-1, 1):
            def wrong_count(operation, **kwargs):
                result = sdk(operation, **kwargs)
                if operation != "decrypt":
                    return result
                return result[:-1] if delta < 0 else result + [result[-1]]
            client.sdk = wrong_count
            with self.assertRaises(FixtureError):
                client.verify()
        client.sdk = sdk
        by_id[rows[0]["id"]] = rows[1]
        from dev.vaultwarden.synthetic_readback import ReadbackError
        with self.assertRaises(ReadbackError):
            client.verify()

    def test_request_refuses_redirect_and_closes(self):
        client = Client.__new__(Client)
        client.tls = object()
        with patch("dev.vaultwarden.multi_client.HTTPSConnection") as conn:
            conn.return_value.getresponse.return_value.status = 307
            with self.assertRaises(FixtureError):
                client.request("/api/config")
            conn.assert_called_once_with("127.0.0.1", 18281, context=client.tls, timeout=6)
            conn.return_value.close.assert_called_once()
