## 1. Native owner

- [x] 1.1 Select the pinned Mac workspace observer independently of the optional shortcut.
- [x] 1.2 Apply each received event under the owner mutex and schedule renderer cleanup after releasing it.
- [x] 1.3 Test received signals during sign-in, repeated wake, stale commands and display sleep.
- [x] 1.4 Subscribe to logout and power-off requests and test active and pending revocation.

## 2. Manual evidence

- [ ] 2.1 Verify physical system sleep and wake and distinguish display sleep on macOS.
- [ ] 2.2 Verify Lock Screen and user switching separately, including pending operations and renderer clearance.
- [ ] 2.3 Verify notification delivery and renderer clearing on a logout request independently of Lock Screen.
