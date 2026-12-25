## 1. Read-only fields

- [x] 1.1 Validate matching record shapes and bound selected fields.
- [x] 1.2 Authenticate populated synthetic fields through the SDK and reject any failed decryption.
- [x] 1.3 Restrict publication to selected details and keep search title-only.
- [x] 1.4 Render explicit reveal and hide actions with an empty state.
- [x] 1.5 Validate separate offline samples and confirm the live fixture remains empty.

## 2. Headless native response verification

- [x] 2.1 Share the existing selected-item JSON projection with the offline test target without changing dependencies or default features.
- [x] 2.2 Exercise distinct SDK-encrypted fields, empty responses, title-only search, selection mismatch and stale permits. Run the separate desktop owner tests.
- [ ] 2.3 Verify populated records against a separately approved live fixture. The existing pilot has empty records and remains unchanged.

## 3. Local Vault guidance

- [x] 3.1 Distinguish an empty Card or Identity from a failed reveal. Verify keyboard interaction, 320-pixel layout, lock cleanup and stale response handling in headless tests. Update native smoke assertions.
