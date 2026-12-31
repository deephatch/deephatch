## 1. Synthetic write decisions

- [x] 1.1 Reproduce dispatch without capability evidence, then require an explicit trusted policy.
- [x] 1.2 Deny unknown and current backends, separate creation from editing and reject implicit fallback.
- [x] 1.3 Exercise two authorized writers, a post-preflight change, stale replies, unchanged neighbors and no retry.
- [x] 1.4 Run the full offline Secure Note suite including restart tests.

## 2. Offline Rust editor

- [x] 2.1 Reproduce unqualified dispatch and bind the matched-pair check to one draft.
- [x] 2.2 Reject replay, stale context, stock, unknown and incomplete observations before journaling.
- [x] 2.3 Require fresh qualification after conflict review and keep recovery independent of write permission.
