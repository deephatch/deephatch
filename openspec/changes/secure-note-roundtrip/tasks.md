## 1. Offline model

- [x] 1.1 Check create, edit, revision and normalization behavior in the pinned Vaultwarden source.
- [x] 1.2 Model bounded create and edit intents, independent reads and session revocation.
- [x] 1.3 Run `python3 -B -m unittest discover -s tests -p test_secure_note_roundtrip.py -v`.

## 2. Deferred live qualification

- [ ] 2.1 Obtain read-only acceptance and approval for an isolated synthetic write fixture.
- [ ] 2.2 Verify complete SDK roundtrip and unknown-field handling with the official client.
- [ ] 2.3 Test concurrent updates, transport interruption, lock and restart without duplicate creation or silent overwrite. Record sanitized evidence on #30.
