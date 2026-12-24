## 1. Offline proof

- [x] 1.1 Reproduce a conflicting password hint accepted as a username and an omitted section label with synthetic data.
- [x] 1.2 Add destination kinds, field paths, conservative metadata checks and hidden-field warnings.
- [x] 1.3 Check malformed and repeated metadata, aggregate counts beyond 128 rows, secret-free debugging and empty key markers.

## 2. Deferred verification

- [ ] 2.1 Verify each proposed destination with authorized synthetic SDK and server roundtrips before enabling transfer.
- [ ] 2.2 Verify the destination's masking and recovery behavior for hidden values before offering a template fallback.
