"""Pinned synthetic client for the disposable developer fixture only."""

from http.client import HTTPSConnection
import json
from pathlib import Path
import ssl
import subprocess
from urllib.parse import urlencode
from uuid import UUID, uuid4

from .synthetic_dataset import load_dataset
from .synthetic_readback import (
    DetailObservation, ItemObservation, ReadbackEvidence, verify_readback,
)

ACCOUNT = "roundtrip@deephatch.test"
BINARY = Path(__file__).parent / "seed/target/debug/dh-fixture-setup"
KINDS = {2: "secure_note", 3: "card", 4: "identity"}


class FixtureError(Exception):
    """Discard all lower-level diagnostics at the operator boundary."""


def require(condition):
    if not condition:
        raise FixtureError()


class Client:
    def __init__(self, state):
        self.state = state
        self.tls = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        self.tls.load_verify_locations(cafile=str(state / "tls/ca.crt"))

    def request(self, path, payload=None, *, token=None, form=False):
        # No proxy, URL joining, automatic redirects or persistent connections.
        conn = HTTPSConnection("127.0.0.1", 18281, context=self.tls, timeout=6)
        headers = {"Accept": "application/json"}
        if token:
            headers["Authorization"] = "Bearer " + token
        if payload is not None:
            headers["Content-Type"] = (
                "application/x-www-form-urlencoded" if form else "application/json"
            )
            payload = (urlencode(payload) if form else json.dumps(payload)).encode()
        try:
            conn.request("POST" if payload else "GET", path, body=payload, headers=headers)
            response = conn.getresponse()
            require(response.status in (200, 201, 204))
            data = response.read(1_000_001)
            require(len(data) <= 1_000_000)
            return json.loads(data) if data else None
        finally:
            conn.close()

    def check_registration(self, enabled):
        config = self.request("/api/config")
        require(config["settings"]["disableUserRegistration"] is (not enabled))

    def sdk(self, operation, **data):
        password = (self.state / "password").read_text(encoding="ascii")
        result = subprocess.run(
            [str(BINARY)], env={}, capture_output=True, timeout=90, check=True,
            input=json.dumps(dict(op=operation, password=password, **data)).encode(),
        )
        return json.loads(result.stdout)

    def register(self, payload):
        payload["emailVerificationToken"] = self.request(
            "/identity/accounts/register/send-verification-email",
            {"email": ACCOUNT, "name": "DeepHatch fixture"},
        )
        require(isinstance(payload["emailVerificationToken"], str)
                and payload["emailVerificationToken"])
        self.request("/identity/accounts/register/finish", payload)

    def verify(self, *, seed=False):
        self.check_registration(False)
        dataset = load_dataset()
        require(len(dataset) == 5)
        auth = self.request("/identity/connect/token", dict(
            grant_type="password", username=ACCOUNT, password=self.sdk("login"),
            scope="api offline_access", client_id="desktop", deviceIdentifier=str(uuid4()),
            deviceName="deephatch-multi", deviceType="7",
        ), form=True)
        token = auth["access_token"]
        unlock = auth["UserDecryptionOptions"]["MasterPasswordUnlock"]
        require(unlock["Salt"] == ACCOUNT)
        wrapped = unlock["MasterKeyWrappedUserKey"]

        def sync():
            response = self.request("/api/sync?excludeDomains=true", token=token)
            profile = response["profile"]
            require(profile["email"] == ACCOUNT and not profile["organizations"])
            return str(UUID(profile["id"])), response["ciphers"]

        generation, rows = sync()
        if seed:
            require(rows == [])
            items = self.sdk("encrypt", wrapped=wrapped, items=list(dataset.values()))
            require(len(items) == len(dataset))
            (self.state / "seed-attempted").touch(exist_ok=False)
            for item in items:
                item["encryptedFor"] = generation
                self.request("/api/ciphers", item, token=token)
            owner, rows = sync()
            require(owner == generation)
        require(len(rows) == len(dataset))
        ids = sorted(str(UUID(row["id"])) for row in rows)
        details = [self.request("/api/ciphers/" + ident, token=token) for ident in ids]
        encrypted = rows + details
        decoded = self.sdk("decrypt", wrapped=wrapped, items=encrypted)
        require(isinstance(decoded, list) and len(decoded) == len(encrypted))
        observed = [
            ItemObservation(
                row["id"], KINDS[row["type"]], plain["title"], plain["notes"],
                row["deletedDate"] is None, row["organizationId"] is None,
            )
            for row, plain in zip(encrypted, decoded)
        ]
        detail_rows = observed[len(rows):]
        require(len(ids) == len(detail_rows))
        verified = verify_readback(ReadbackEvidence(
            generation, True, tuple(observed[:len(rows)]),
            tuple(DetailObservation(generation, ident, detail)
                  for ident, detail in zip(ids, detail_rows)),
        ))
        require(verified.item_count == len(dataset))
        return {
            "generation": generation,
            "ids": {key: verified.server_id(key, generation=generation) for key in dataset},
        }
