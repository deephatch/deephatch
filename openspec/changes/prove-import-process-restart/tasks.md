## 1. Test the process boundary

- [x] 1.1 Exercise both lost replies with separate processes using the existing synthetic model.
- [x] 1.2 Assert stable request counts across repeated restarts and fail closed on stale checkpoints and conflicting observations.
- [x] 1.3 Run `cargo test --manifest-path crates/import-preview/Cargo.toml --locked --offline --test resume_model` locally.
- [ ] 1.4 Confirm hosted Linux, macOS and Windows results on the exact branch head.

## 2. Separate future qualification

- [ ] 2.1 Verify real server reconciliation guarantees, protected storage and fault handling before any live transfer.
