"""Offline provisioning baseline for the standing fixture and synthetic manifest."""

import json
from pathlib import Path
import unittest

from dev.vaultwarden.synthetic_dataset import load_dataset


VAULTWARDEN = Path(__file__).resolve().parents[1] / "dev" / "vaultwarden"


class LiveSyntheticProvisioningBaselineTests(unittest.TestCase):
    def test_manifest_identities_survive_reordering_and_fresh_load(self):
        expected_kinds = {
            "synthetic-note-north": "secure_note",
            "synthetic-note-south": "secure_note",
            "synthetic-note-unicode": "secure_note",
            "synthetic-card": "card",
            "synthetic-identity": "identity",
        }
        baseline = load_dataset()
        reordered = dict(reversed(baseline.items()))
        self.assertEqual({key: item["kind"] for key, item in reordered.items()}, expected_kinds)
        for key in expected_kinds:
            self.assertTrue(reordered[key] == baseline[key], "fixture identity changed")

        north = reordered["synthetic-note-north"]
        south = reordered["synthetic-note-south"]
        self.assertTrue(north["title"] == south["title"], "duplicate titles diverged")
        self.assertTrue(north["notes"] != south["notes"], "duplicate notes became indistinct")
        self.assertTrue(load_dataset() == baseline, "fresh fixture data changed")

    def test_standing_fixture_compatibility_pin_and_resource_scope(self):
        compose = json.loads((VAULTWARDEN / "compose.json").read_text(encoding="utf-8"))
        service = compose["services"]["vaultwarden"]
        self.assertEqual(
            service["image"],
            "docker.io/vaultwarden/server:1.37.5@sha256:"
            "4fe17f415f90087377d37c755e0ea3cf189dcc6794e49cdd2a9adbb4937d9e1f",
        )
        self.assertEqual(compose["name"], "deephatch-vaultwarden-fixture")
        self.assertEqual(service["ports"], [
            {"host_ip": "127.0.0.1", "published": "18280", "target": 8080, "protocol": "tcp"},
        ])
        self.assertEqual(service["environment"]["DOMAIN"], "https://127.0.0.1:18280")
        self.assertEqual(compose["volumes"], {"vault-data": {}, "tls": {}})
        self.assertEqual(compose["networks"], {"fixture": {"driver": "bridge"}})
        self.assertEqual(service["networks"], ["fixture"])
        self.assertEqual(
            {mount["source"]: mount["type"] for mount in service["volumes"]},
            {"vault-data": "volume", "tls": "volume"},
        )


if __name__ == "__main__":
    unittest.main()
