# DeepHatch

DeepHatch is a planned keyboard-first desktop password manager for Windows, macOS, and Linux (GNOME). Bitwarden Cloud and Vaultwarden are separate compatibility targets, not claims of current support.

## Current status

Development only. There is no installable release, sign-in, or vault support yet. The native preview opens a locked window with no credential input. Do not use real credentials, vault data, or `.1pux` exports with this checkout. SSH agent, OS passkey-provider integration, and local `dhc` IPC are not enabled.

The [desktop architecture](docs/deephatch_cross_platform_desktop_client_architecture.md) is the source of truth. Its hardening and release criteria are not yet met. The [prelogin KDF policy](docs/kdf-policy.md) documents the native validation guard, the isolated wire decoder, and their limits; neither is wired into sign-in.

## Verify this checkout

From the repository root with Git, Python 3.9 or newer (`python3` if your system does not provide `python`), and Rust 1.89.0 or newer with `rustfmt` and Clippy:

```sh
python -B -m unittest discover -s tests -p 'test_*.py' -v
cargo fmt --all -- --check
cargo clippy --locked --offline --all-targets -- -D warnings
cargo test --locked --offline
cargo test --manifest-path crates/prelogin/Cargo.toml --locked
```

The prelogin decoder command may fetch its locked dependencies on the first run; it does not contact a vault server.

The checks verify the architecture, README links, and repository license, then exercise a dependency-free Rust session gate with synthetic values. The gate starts locked, rejects stale unlock attempts and outstanding permits after lock, and drops its owned session. It does not authenticate anyone, wire OS lock events, cancel already-detached work, or guarantee secret memory erasure.

Every change needs test evidence, including documentation and configuration changes. Record it in a GitHub issue and reference that issue in every commit (`Refs #<number>`).

## Run the locked desktop preview

From the repository root, with Node.js 22 or newer, Rust 1.100.1, and the [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/):

```sh
npm ci --ignore-scripts --no-fund --no-audit
npm run build
cargo run --manifest-path src-tauri/Cargo.toml --locked
```

The window should show **Vault locked** and **No vault is connected**. There is no sign-in, vault connection, or import in this preview; the local Vaultwarden fixture is not required to launch it. Close the window to quit. The frontend is built and packaged locally; no frontend development server is used.

To test the smoke probe logic without launching a window, run `node --test tests/test_shell_smoke.cjs`. To exercise the actual macOS WebView checks:

```sh
cargo build --manifest-path src-tauri/Cargo.toml --locked --features shell-smoke
python3 tests/run_desktop_smoke.py src-tauri/target/debug/deephatch-desktop
```

The smoke probe allows up to five seconds for the packaged frontend to initialize, then requires the native IPC and external navigation denials. The Python runner still requires the native success marker. CI compiles the smoke code and tests the probe logic; it does not launch a WebView.

## Local Vaultwarden fixture

For development only. Use Docker Compose v2 or later and OpenSSL on macOS or Linux. The [fixture definition](dev/vaultwarden/compose.json) pins Vaultwarden and publishes HTTPS only at `127.0.0.1:18280`. It uses dedicated Docker volumes and a separate bridge network. Do not put real vault data in it.

```sh
sh dev/vaultwarden/stage-tls.sh
docker compose -f dev/vaultwarden/compose.json up -d --wait
curl --disable --fail --silent --show-error \
  --cacert "$HOME/.local/state/deephatch/vaultwarden/tls/ca.crt" \
  https://127.0.0.1:18280/api/config
```

The CA is for this fixture only. Do not install it system-wide or bypass certificate verification. The committed configuration disables sign-up, invitations, and admin access. Stop the fixture without deleting its data with `docker compose -f dev/vaultwarden/compose.json down`.

## License

DeepHatch is licensed under the GNU General Public License, version 3 only: [GPL-3.0-only](LICENSE).
