# Design

## Project boundary

Use a separate local Compose project named `deephatch-vaultwarden-multi` at `https://127.0.0.1:18281`. The standing fixture uses `deephatch-vaultwarden-fixture` and port `18280`. The multi-item project will have its own Compose definition, bridge, data and TLS volumes, and private local state directory. Use generated synthetic credentials and a project-specific CA. Supply that CA only to the opt-in clients. All clients involved in provisioning or verification must verify TLS, pin the exact loopback origin, and reject redirects and proxies. An unavailable port or a project, resource ownership, or trust mismatch stops the operation.

Use the same Vaultwarden 1.37.5 tag and digest as the standing fixture. Keep loopback binding, read-only root filesystem, capability drop, no-new-privileges, temporary filesystem restrictions, read-only runtime TLS mount, and verified healthcheck. Keep public registration, invitations, admin access, outbound notifications, and icon downloads disabled in the committed runtime. Use non-external project-owned named volumes with no host bind mounts. Refuse to run if the effective Compose configuration or target Docker context does not meet these conditions.

## Provisioning and operator notice

Select and qualify a supported account setup and item import route using pinned Bitwarden client tooling with public signups disabled. Record the selected versions and runtime assumptions. Any proposed security relaxation, such as temporary signup enablement, or user-facing tradeoff requires explicit owner approval before implementation. For a security relaxation, record the exact isolated target, time window, and restoration verification. Database edits, copied account databases, credential reuse, and copied one-note volumes are outside this design.

Notify JT before starting the additional local service. Include the Docker context, project, loopback origin, and intended duration. Fresh disposable setup and read-back can proceed after notice when the supported route preserves the hardening and passes isolation checks. A destructive reset requires explicit confirmation of the named target or prior approval that covers that exact reset. This planning change runs only offline tests. If no supported route meets the hardening requirements, record the blocker on issue #22 and request approval only for a specific proposed exception.

## Manifest and verification

Load `dev/vaultwarden/synthetic-dataset.json` through the existing validator. Use its five source IDs as fixture identities and retain UTF-8 exactly. Create three personal Secure Notes, including the two identical titles with different bodies and the Unicode title and body, plus one personal card and one personal identity. Card and identity are type-and-title placeholders. If the selected client requires additional fields, use minimal synthetic placeholders and document their effect on read-back. Obtain owner approval if they change user-facing behavior. Write only manifest-defined synthetic items through the reviewed route. Keep the disposable credential and any client session state in a private, separate local location. Do not put passwords or tokens in arguments, checked-in files, or fixture output.

Verify over the qualified read-only client path that the account has the exact expected active personal item count, kinds, titles, and note bodies. Build a per-generation mapping from manifest IDs to the server-assigned item IDs and confirm one-to-one correspondence using the complete expected item data. Sort or filter the rows independently and verify both identically titled Secure Notes still select their own bodies by server item ID. The client must handle the card and identity according to issue #23's unsupported-type handling. Treat server item IDs as scoped to one generation. A reset reproduces logical identities and content with a fresh mapping. Output fixed diagnostics and aggregate pass/fail results, including for content mismatch. Keep credentials, item content, keys, tokens, and raw response bodies out of logs and saved verification evidence.

The offline acceptance tests use a complete synthetic listing and independent detail observations keyed by requested server ID. Every detail must agree with its listing and belong to the same generation. The comparison of two fresh generations checks both against the same manifest snapshot and verifies each generation's ID mapping independently. The offline validator returns a mapping for test use and fixed failure codes.

## Failure and reset

Serialize runs per project. Mark a generation ready only after complete read-back. A repeated run on a verified generation is read-only and leaves item IDs intact. Partial initialization, extra items, and manifest drift leave the generation unready and require an explicitly approved reset. Never append a fresh seed into a populated or ambiguous vault.

Reset must verify the exact local Docker context, project name, Compose resource labels, and expected allowlist before changing state. Remove only the verified multi-item project resources and state root, after checking that the state root and its parents resolve to the intended path and cannot traverse outside that scope. Refuse foreign, external, unlabeled, or otherwise unexpected resources. Avoid Docker-wide cleanup. On partial teardown, record a fixed failure and require revalidation of any remaining resources before resuming. After fresh provisioning, verify the manifest and check that the standing one-note proof keeps its original origin and CA. If the standing fixture is already running, verify its proof using read-only access.

## Risks to verify

- An open port does not establish fixture identity. Verify the project-owned resources and exact origin with the dedicated CA before the first request. A different Docker context can contain a project with the same name.
- A supported client can cache login state or print item data. Qualify its local state and output handling before it receives a credential, including failure diagnostics and cleanup of the disposable client profile.
- Successful import alone can hide silent drops, Unicode changes, swapped note identities, or extra items. Require independent read-back and validate the dataset at the logical item level. Server IDs and encrypted representations can vary across generations.

## Compatibility and handoff

Record the pinned image, client and Compose versions, tested host and architecture, and sanitized outcomes in the issue. The existing one-note proof keeps its hard-coded origin, CA, account path, and response constraints. Hand the dedicated origin, CA and account setup, manifest identity rules, expected item kinds, and generation readiness criteria to issue #23. Issue #23 starts with an offline synthetic wire-to-SDK-to-native test that uses the same manifest IDs. Future live integration can build on that test with a separately gated read-only client for the prepared fixture. Reverify the provisioning route and isolation when any qualified version or dependency changes. The result is evidence for the tested synthetic Vaultwarden configuration.

## Operator procedure for the disposable development project

JT approved a temporary registration window of up to five minutes per setup on the dedicated loopback origin and scoped resets of this project on December 24. The bootstrap starts the pinned image with a server-side 150-second timeout and five-second kill grace. A one-use directory on the generation's data volume prevents restarting registration on that generation. The controller requests the normal hardened runtime in a finally block and verifies disabled registration over HTTPS before login. A failed restoration stops the workflow. After a controller crash, wait for the server timeout and use the approved reset procedure before reprovisioning. Registration can admit other local users during the window. Use a trusted development machine with no untrusted workloads.

The initial local qualification on macOS arm64 used Docker Desktop, Compose 5.8.1, Vaultwarden 1.37.5 and Bitwarden SDK revision `b4467706d9e45c555f8183bc0040cdda5fc5034e`. The registration handler used the verification token returned to the local client with mail disabled, the SDK-generated wrapped symmetric key and asymmetric key pair, and PBKDF2 with 600,000 iterations. Five personal items were encrypted with separate item keys, created under the authenticated account and verified against the manifest by independent reads. Both temporary registration windows lasted about four seconds. No live reset was attempted. The original pilot lacks the generation labels and ready record required here. The repository tool refuses to adopt or remove it.

The standalone helper now pins DeepHatch SDK fork revision `578f543ffa90d7bab18e6c3822fd361d541c10fc`. Fresh live qualification of this revision and the guarded reset remains pending. Its private input and output travel over subprocess pipes. Never run the helper directly, redirect its output to disk, or use real credentials. Use a clean trusted checkout and build it locally with the default Cargo target location. No fixture registration or seeding runs in CI or in the desktop client.

Use the local macOS Docker Desktop context `desktop-linux`, Compose 5.8.1, Python 3.10 or newer, OpenSSL and Rust. Before starting, notify the owner and ensure the exact image in `dev/vaultwarden/multi.json` is cached locally. The operator must have permission for the temporary registration window. Run from the repository root.

```sh
cargo build --locked --manifest-path dev/vaultwarden/seed/Cargo.toml
python3 -B -m dev.vaultwarden.multi provision --allow-temporary-registration
python3 -B -m dev.vaultwarden.multi verify
```

The opt-in client uses `~/.local/state/deephatch/vaultwarden-multi/tls/ca.crt` and the private sibling file `vaultwarden-multi/password`. A fresh provision creates a local ownership marker and matching labels. Only a completed read-back yields the generation and ID mapping in the private ready file. Later provision calls verify the existing generation. A mismatch, an unknown file, an incomplete seed or ambiguous ownership fails closed. Keep the client stopped during teardown. With explicit reset authorization for this generation only, run `python3 -B -m dev.vaultwarden.multi reset --delete deephatch-vaultwarden-multi`. Inspect the failure before retrying any partial teardown. Do not remove foreign resources to make a check pass.
