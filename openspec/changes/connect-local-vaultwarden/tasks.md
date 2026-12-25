# Tasks

- [x] 1. Verify a separate local fixture with registration closed and five synthetic items.
- [x] 2. Test pinned-origin authentication, validated sync and decryption with fixed failure reporting.
- [x] 3. Exercise the native password and browsing flow including revocation during unlock.
- [x] 4. Verify the ordinary local bundle and default SDK-free desktop isolation.
- [x] 5. Record platform evidence, independent review and remaining limits on #17 and #25.

[Roadmap #17](https://github.com/deephatch/deephatch/issues/17) and [desktop evidence #25](https://github.com/deephatch/deephatch/issues/25) record independent review of `99a7642` for synthetic development, the Mac read-only smoke and ad hoc signature verification of the ordinary local bundle opening locked. At `a367632`, the two [package tests](../../../tests/test_native_demo_package.py) passed and `cargo tree --locked --offline --manifest-path src-tauri/Cargo.toml` showed no Bitwarden SDK or synthetic client in the default desktop graph. The [live wrapper](../../../src-tauri/native-live/Cargo.toml) remains separate. Packaged screen-reader and physical session checks remain open. This evidence covers neither distribution nor real accounts.
