"""Fail-closed defaults for the local synthetic Vaultwarden fixture."""

import json
from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "dev" / "vaultwarden"


class VaultwardenFixtureTests(unittest.TestCase):
    def read_compose(self):
        path = FIXTURE / "compose.json"
        self.assertTrue(path.is_file(), "fixture Compose config is missing")
        return json.loads(path.read_text(encoding="utf-8"))

    def test_exposes_only_one_loopback_port_using_verified_tls(self):
        compose = self.read_compose()
        self.assertEqual(set(compose["services"]), {"vaultwarden"})
        service = compose["services"]["vaultwarden"]
        self.assertEqual(service["ports"], [{
            "host_ip": "127.0.0.1", "published": "18280", "target": 8080, "protocol": "tcp",
        }])
        self.assertEqual(service["environment"]["DOMAIN"], "https://127.0.0.1:18280")
        self.assertIn("ROCKET_TLS", service["environment"])
        check = service["healthcheck"]["test"]
        self.assertIn("--cacert", check)
        self.assertIn("https://127.0.0.1:8080/alive", check)
        self.assertNotIn("--insecure", check)
        self.assertNotIn("-k", check)

    def test_server_is_pinned_and_account_bootstrap_is_not_the_default(self):
        service = self.read_compose()["services"]["vaultwarden"]
        self.assertRegex(service["image"], r"^docker[.]io/vaultwarden/server:[0-9.]+@sha256:[0-9a-f]{64}$")
        variables = service["environment"]
        for key in ("SIGNUPS_ALLOWED", "INVITATIONS_ALLOWED", "PUSH_ENABLED"):
            self.assertEqual(variables[key], "false", key)
        self.assertEqual(variables["DISABLE_ICON_DOWNLOAD"], "true")
        self.assertFalse(any(key.startswith(("ADMIN_", "SMTP_")) for key in variables))
        self.assertNotIn("env_file", service)

    def test_data_tls_and_network_are_fixture_scoped(self):
        compose = self.read_compose()
        service = compose["services"]["vaultwarden"]
        self.assertEqual(compose["name"], "deephatch-vaultwarden-fixture")
        self.assertEqual(compose["networks"], {"fixture": {"driver": "bridge"}})
        self.assertEqual(service["networks"], ["fixture"])
        self.assertEqual(compose["volumes"], {"vault-data": {}, "tls": {}})
        self.assertEqual(service["volumes"], [
            {"type": "volume", "source": "vault-data", "target": "/data"},
            {"type": "volume", "source": "tls", "target": "/tls", "read_only": True,
             "volume": {"nocopy": True}},
        ])
        self.assertTrue(service["read_only"])
        self.assertFalse(service.get("privileged", False))
        self.assertEqual(service["cap_drop"], ["ALL"])
        self.assertIn("no-new-privileges:true", service["security_opt"])

    def test_tls_bootstrap_script_exists_and_readme_links_to_fixture(self):
        self.assertTrue((FIXTURE / "create-tls.sh").is_file())
        readme = (ROOT / "README.md").read_text(encoding="utf-8")
        self.assertIsNotNone(re.search(r"\]\(dev/vaultwarden/compose[.]json\)", readme))


if __name__ == "__main__":
    unittest.main()
