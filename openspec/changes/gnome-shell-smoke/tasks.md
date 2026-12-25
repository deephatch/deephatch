## 1. Hosted integration

- [x] 1.1 Add private GNOME Shell and WebKitGTK execution to the Ubuntu job.
- [x] 1.2 Verify identity before and after the locked preview and bound cleanup.
- [x] 1.3 Test startup failures, identity changes and workflow isolation.
- [x] 1.4 Confirm GNOME Shell startup and locked WebView success in hosted Ubuntu logs.

## Hosted evidence

The [Ubuntu desktop log](https://github.com/deephatch/deephatch/actions/runs/51720445742/job/159885589498) for [PR #92](https://github.com/deephatch/deephatch/pull/92) head `0e567e52508c5955b507a81e6c04a5c9f02bf330` confirms GNOME Shell 46.0 with Mutter 46.2 started on X11 under Xvfb. On Ubuntu 24.04.5 with WebKitGTK 2.52.6 the packaged UI remained locked, rejected unknown IPC and denied external navigation. The GNOME harness reported success. This covers a virtual X11 session only.

The job checked out GitHub’s test merge `0b5ef91a041c754f6a8464bdcf3ae5ecda025478`, with the same tree as the head (`d7a32bb4dc14be369799c0cf09a23426feafcbc5`).
