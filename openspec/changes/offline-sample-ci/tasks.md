## 1. Offline sample coverage

- [x] 1.1 Guard the new Linux step and existing renderer and WebView checks with workflow tests.
- [x] 1.2 Test both wrapper adapters with synthetic sources and fixed output codes.
- [x] 1.3 Add locked fetch, offline tests, formatting and build in the existing Linux desktop job.
- [x] 1.4 Exercise local non-GUI commands and validate OpenSpec.
- [x] 1.5 Verify the full desktop job on hosted Ubuntu.

## Hosted evidence

The complete [Ubuntu 24.04.5 Desktop build](https://github.com/deephatch/deephatch/actions/runs/51720445742/job/159885589498) passed on [PR #92](https://github.com/deephatch/deephatch/pull/92) head `0e567e52508c5955b507a81e6c04a5c9f02bf330`. Rust 1.100.1 ran the native demo, sample import host and sample import wrapper tests and built the wrapper offline after locked fetches. The renderer tests and locked WebKitGTK checks also passed. The GNOME session used virtual X11.

The job checked out GitHub’s test merge `0b5ef91a041c754f6a8464bdcf3ae5ecda025478`, with the same tree as the head (`d7a32bb4dc14be369799c0cf09a23426feafcbc5`).
