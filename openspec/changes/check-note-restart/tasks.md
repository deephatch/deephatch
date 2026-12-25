## 1. Offline restart verification

- [x] 1.1 Crash separate create and edit writers before and after acknowledgement.
- [x] 1.2 Reuse acknowledgement and readback validation with a fresh read-only handle.
- [x] 1.3 Exercise changed neighbors, conflicts, incomplete evidence, marker damage and repeated restarts.
- [x] 1.4 Run `python3 -B -m unittest discover -s tests -p 'test_secure_note_*.py' -v`.
