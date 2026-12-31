## 1. Offline sample
- [x] 1.1 Add explicit Linux-only logind observation with a current-session binding and fail-closed admission.
- [x] 1.2 Add offline coverage for startup races, relevant notifications, repeated resume, observer loss and owner revocation.
- [x] 1.3 Exercise the opt-in code in the Linux workflow without running the application.

## 2. Qualification
- [ ] 2.1 Record Linux build and offline test results on the reviewed revision.
- [ ] 2.2 Verify physical lock, display blanking, suspend, resume and renderer cleanup during in-flight activity before claiming GNOME support.

## 3. Synthetic loopback opt-in
- [x] 3.1 Keep the ordinary local build unchanged and retain the offline-only feature’s refusal of a local backend.
- [x] 3.2 Check startup, blocked admission, active permits, stale authentication and loss through the native owner without a system bus.
- [x] 3.3 Add an offline Ubuntu library test for the combined features without SDK access.
- [ ] 3.4 Confirm the hosted combined build and qualify actual logind delivery, loopback authentication and renderer clearing in a supervised synthetic session.
