## 1. Offline verification

- [x] 1.1 Reproduce the missing local wrapper and legacy dependency in failing tests.
- [x] 1.2 Verify the archive checksum. Retain source, MIT text and provenance. Use the existing dispatch2 queue, remove unused imports and drop the redundant unsafe block without changing subscription behavior.
- [x] 1.3 Resolve all four desktop lockfiles offline. Refresh the metadata inventory and check the explicit local path and active graphs.
- [x] 1.4 Run the regression tests and strict OpenSpec validation.

## 2. Native evidence

- [ ] 2.1 Run the native local host tests and build both Mac debug profiles on the reviewed source.
- [ ] 2.2 Repeat the #4 hosted checks on the integrated revision and review notices for the resulting dependency graph.
