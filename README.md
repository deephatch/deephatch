# DeepHatch

DeepHatch is a planned keyboard-first desktop password manager for Windows, macOS, and Linux (GNOME). Bitwarden Cloud and Vaultwarden are separate compatibility targets, not claims of current support.

## Current status

Development only. There is no installable app, sign-in, or vault support yet. Do not use real credentials, vault data, or `.1pux` exports with this checkout. SSH agent, OS passkey-provider integration, and local `dhc` IPC are not enabled.

The [desktop architecture](docs/deephatch_cross_platform_desktop_client_architecture.md) is the source of truth. Its hardening and release criteria are not yet met.

## Verify this checkout

From the repository root with Git, Python 3.9 or newer (`python3` if your system does not provide `python`), and Rust 1.89.0 or newer with `rustfmt` and Clippy:

```sh
python -B -m unittest discover -s tests -p 'test_*.py' -v
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline
```

The checks verify the architecture, README links, and repository license, then exercise a dependency-free Rust session gate with synthetic values. The gate starts locked, rejects stale unlock attempts and outstanding permits after lock, and drops its owned session. It does not authenticate anyone, wire OS lock events, cancel already-detached work, or guarantee secret memory erasure.

Every change needs test evidence, including documentation and configuration changes. Record it in a GitHub issue and reference that issue in every commit (`Refs #<number>`).

## License

DeepHatch is licensed under the GNU General Public License, version 3 only: [GPL-3.0-only](LICENSE).
