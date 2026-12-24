# Architectural Design Document: DeepHatch Cross-Platform Desktop Client

**Project:** DeepHatch (`https://deephatch.org` · `github.com/deephatch/deephatch`)  
**Status:** Proposed architecture. Compatibility, security controls, and platform integrations are gated by the release criteria in §5 and are not certified by this document.

## 1. Scope and Release Priorities

Build **DeepHatch**, a high-usability, keyboard-first desktop password manager for **Windows, macOS, and Linux (GNOME)**, with separate, tested compatibility for **Bitwarden Cloud** and **Vaultwarden**. Official self-hosted Bitwarden is a separate compatibility target if added later. Browser-extension Native Messaging is explicitly out of scope.

* **Initial Release (v1.0 Core):** Sign-in, vault sync, supported item and attachment operations, lock/unlock lifecycle, Quick Access launcher, ownership-aware clipboard controls, and a previewable, loss-aware `.1pux` migration engine.
* **Separately Gated Capabilities:** Built-in SSH agent signing and OS passkey-provider registration. DeepHatch may store and sync passkey (`fido2Credentials`) or SSH key ciphers without acting as an OS-level provider. These integrations ship behind feature flags only after passing platform- and server-specific integration gates.
* **Security Policy:** Rely exclusively on reviewed upstream cryptographic implementations (`bitwarden/sdk-internal`) and standard wire formats. Never implement custom cryptographic primitives or silently downgrade algorithms, KDF parameters, or TLS validation for compatibility. Pin exact dependency revisions and verify licenses, redistribution terms, and audit scope before release `[sdk]`.

### 1.1 Threat Model

Design for theft of a locked device's application state, malformed/untrusted `.1pux` imports and server responses, incidental shoulder-surfing/clipboard exposure, and unauthorized requests over local IPC endpoints.

* **Trust Boundaries:** Treat an unlocked WebView renderer and arbitrary same-user processes as distinct exposure surfaces. A compromised UI can read any data authorized to cross the Tauri IPC bridge; therefore, native copy/launch actions execute directly in Rust without passing plaintext secrets to JavaScript `[tauri]`.
* **Explicit Non-Goals:** Administrator/root compromise, malicious OS kernel components, and arbitrary same-user malware are outside the boundary DeepHatch can defend against. OS clipboard and screen-capture flags reduce incidental leakage; they are not hard data-loss prevention (DLP) guarantees `[clipboard, capture]`.

---

## 2. Architecture and Trust Boundaries

```text
+-------------------------------------------------------------------+
| Packaged WebView UI (TypeScript)   OS Passkey Ext / SSH Client    |
|  * Ephemeral display only           * Least-privilege native IPC  |
+----------------------------------+--------------------------------+
                                   |
                        Scoped Tauri IPC (Typed)
                                   |
+----------------------------------v--------------------------------+
|            DeepHatch Vault Service (Tauri Host Process)           |
|  * Session & Lock Lifecycle   * In-Memory Search Index            |
|  * Native Clipboard & Launch  * Bounded .1pux Migration Engine    |
+----------------------------------+--------------------------------+
                                   |
                         Pinned SDK Adapter
                                   |
+----------------------------------v--------------------------------+
|        Encrypted Local Cache & Configured HTTPS Endpoints         |
+-------------------------------------------------------------------+
```

| Component | Responsibility and Security Limits |
| :--- | :--- |
| **DeepHatch Vault Service (Rust)** | Owns the unlocked session, key access, authorization checks, in-memory search index, `.1pux` import orchestration, and lock lifecycle. Wraps `bitwarden/sdk-internal` behind a narrow internal adapter to isolate upstream internal API churn `[sdk]`. |
| **Tauri v2 Host & WebView UI** | Serves strictly packaged local assets under a restrictive Content Security Policy (CSP); denies external navigation and remote IPC. Commands are scoped per window, validate inputs, and verify unlock state in Rust. Quick Access runs with minimal privileges and cannot invoke vault-editing commands. Native copy/launch commands resolve secrets inside Rust without returning plaintext to JS `[tauri]`. |
| **Encrypted Local Cache** | Persists only encrypted vault state and essential non-secret configuration. Documents all unencrypted metadata (e.g., server URL, user email, KDF parameters). Persistent biometric/PIN unlock tokens use OS-backed secure storage (Windows Hello/DPAPI, macOS Keychain, GNOME Keyring) or are disabled when unavailable. Telemetry and crash reports exclude vault items, tokens, import payloads, and sensitive identifiers. |
| **Native Integrations** | OS credential provider extensions and the SSH agent connect over dedicated, least-privilege IPC channels. Neither interface can export raw private keys or enumerate the full vault. Generic local CLI (`dhc`) IPC is disabled by default. |

---

## 3. Feature Design

### 3.1 Quick Access, Search, and Organization

* **Global Launcher:** Configurable global hotkey with an in-app trigger fallback for shortcut conflicts or Wayland compositor restrictions.
* **In-Memory Search Index:** Maintained strictly in Rust RAM while unlocked and purged on lock. Indexes item titles, usernames, and URLs by default; notes and eligible custom fields are opt-in. Passwords, TOTP seeds, private keys, and concealed fields are never indexed, and search queries are never persisted.
* **Performance Target:** **p95 < 50 ms** for warm query-to-results IPC on a documented reference machine against a 10,000-item synthetic fixture (cold-start latency tracked separately).
* **Organization & Navigation:** Supports folders, organization collections, favorites, trash, and password history subject to server capabilities and permissions. Custom tags are not assumed to be interoperable server fields unless verified. Bulk operations surface partial failures explicitly. URL launching validates schemes (`http` and `https` only by default), and remote favicon fetching is opt-in to prevent passive domain leakage.

### 3.2 Clipboard and Screen Capture Hygiene

* **Ownership-Aware Expiry:** Defaults to a configurable 20-second timer. Clears the clipboard only if the OS still reports the entry as DeepHatch's unchanged write, using platform sequence/change tokens (`GetClipboardSequenceNumber` on Windows, `NSPasteboard.changeCount` on macOS) `[clipboard]`. Never relies on content hashing alone or overwrites data copied subsequently by the user. Documented as best-effort on platforms/compositors lacking atomic ownership verification.
* **Clipboard History Suppression:** Applies documented Windows exclusion formats (`ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory = false`) `[clipboard]`. Treats macOS pasteboard markers (`org.nspasteboard.ConcealedType` / `TransientType`) and Linux MIME hints (`x-kde-passwordManagerHint`) as advisory, as third-party clipboard managers may ignore them. Does not promise a cross-platform "clear after single paste" guarantee.
* **Screen Capture Mitigation:** Applies `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` on Windows and `NSWindow.SharingType.none` on macOS when unlocked `[capture]`, while documenting OS/compositor capture caveats (such as `ScreenCaptureKit` or GNOME Wayland portals) and providing in-app secret masking across all platforms.

### 3.3 OS Passkey Provider (Gated by Platform)

Passkey cryptographic operations (`fido2Credentials`) are handled by the pinned Bitwarden SDK adapter, while OS registration is gated per platform `[passkey, webauthn]`:

| Platform | Implementation Path & Release Gate |
| :--- | :--- |
| **Windows** | Implement and validate Microsoft's third-party passkey provider contract (`microsoft/webauthn`). Verify supported Windows 11 builds, package identity/registration requirements, browser compatibility, and SDK parity before enabling `[passkey]`. |
| **macOS** | Implement an `AuthenticationServices` Credential Provider Extension (`ASAuthorizationCredentialProviderViewController`) paired with the DeepHatch host app via an App Group `[passkey]`. Authenticate extension-to-host IPC explicitly; never store plaintext vault data in shared App Group containers or assume the host GUI is running. |
| **Linux / GNOME** | **Deferred at launch.** Requires a documented, standardized desktop integration and end-to-end GNOME/browser verification before shipping. Will not use unprivileged virtual HID (`/dev/uhid`) permission hacks as a fallback `[passkey]`. |

* **WebAuthn Semantics:** Preserve Relying Party (RP) ID binding and User Presence (UP) / User Verification (UV) flags `[webauthn]`. Assert `UV = true` only when an approved biometric or OS PIN verification actually occurred—never treat an already-unlocked vault session as automatic user verification. Fail closed if required verification cannot be satisfied.

### 3.4 Built-In SSH Agent (Opt-In & Separately Gated)

* **Transport & Permissions:** Binds an OpenSSH-compatible agent socket in a user-private runtime directory on Linux/macOS (`0600` permissions) and an ACL-restricted named pipe on Windows `[ssh]`. Never silently overrides an existing system SSH agent.
* **Algorithm Scope:** Supports tested modern key types (Ed25519, ECDSA P-256/P-384, RSA-SHA2); rejects legacy SHA-1 `ssh-rsa` signatures and never exports private key material `[ssh]`.
* **Per-Request Authorization:** Every `SSH2_AGENTC_SIGN_REQUEST` requires explicit user approval displaying the key fingerprint and contextual caller process metadata. Because standard SSH agent requests do not carry an authenticated target hostname without OpenSSH session-bind/destination extensions, the prompt omits unverified hostnames rather than displaying spoofable values `[ssh]`. Rejects stale open approval dialogs if the vault locks or session state changes. Agent forwarding is unsupported in v1.

### 3.5 `.1pux` Migration Engine (Previewable, Loss-Aware & Resumable)

* **Bounded In-Memory Parsing:** Treats `.1pux` files as untrusted ZIP archives `[import]`. Streams `export.data` and attachment entries in memory without extracting plaintext files to disk. Enforces strict caps on entry count, compressed/uncompressed ratios (ZIP-bomb protection), path traversal, and individual attachment sizes.
* **Schema Mapping & Loss Reporting:**
  * Maps Logins, Cards, and Identities to native Bitwarden cipher types where verified.
  * Maps SSH keys, Passkeys, password history, and attachments only where versioned fixtures verify full round-trip sync and cryptographic usability (e.g., an imported passkey must pass a controlled WebAuthn assertion test before migration support is advertised) `[import, webauthn]`.
  * Flattens unmapped templates (Software Licenses, Databases, Servers, etc.) into labeled **Secure Notes** preserving field secrecy.
  * Displays a pre-import diff/preview and post-import summary explicitly listing any skipped items, unmapped fields, or missing private key material.
* **Resumable Execution:** Separates item creation from attachment uploads, tracks progress using encrypted/secret-free resume state so retries do not create duplicate ciphers, and reminds the user that their original `.1pux` archive remains unencrypted on disk.

---

## 4. Server Compatibility Matrix (Bitwarden Cloud & Vaultwarden)

Rather than assuming blanket API parity, a thin normalization layer handles verified differences while preserving strict SDK safety checks. A published compatibility matrix on `deephatch.org` tracks exact server versions, DeepHatch/SDK revisions, and tested features `[sdk, vaultwarden]`:

| Integration Area | Verification & Compatibility Strategy |
| :--- | :--- |
| **Auth & KDFs** | Test password, API-key, and MFA flows independently across Bitwarden Cloud and Vaultwarden. Honor server-advertised Argon2id/PBKDF2 parameters within enforced minimum safety floors; fail clearly on unsupported configurations. |
| **Sync & Item Round-Trips** | Verify full and incremental sync, folders, organization collections, permission enforcement, and round-trip preservation of unrecognized fields (avoiding destructive overwrites of newer server schemas). |
| **Encrypted Attachments** | Test upload, download, retries, quotas, and size limits per target server. Follow the server-negotiated upload flow (direct multipart vs. delegated pre-signed URLs) without leaking primary bearer tokens to external storage URLs. |
| **Live Sync Notifications** | Treat push notifications as sync hints only. Connect via the deployment's configured notifications route (using Vaultwarden's main HTTP reverse-proxy path rather than assuming legacy port `3012`) `[vaultwarden]`, with exponential backoff and bounded polling fallback. |

---

## 5. Hardening and Release Criteria

- [ ] **Dependency & License Gate:** Pin exact revisions of `bitwarden/sdk-internal` and all transitive dependencies. Enforce `cargo-deny` advisory and license checks in CI. Document audit scope accurately on `deephatch.org` without claiming third-party certification for unreviewed glue code `[sdk]`.
- [ ] **Memory & Crash Hygiene:** Zeroize Rust-owned secret buffers (`zeroize` crate) `[zeroize]` and evaluate targeted page-locking (`mlock` / `VirtualLock`) `[memory]` with graceful fallback under OS `RLIMIT_MEMLOCK` constraints. Disable core dumps and scrub crash diagnostics without making impossible guarantees about WebView JS heap erasure.
- [ ] **Tauri IPC & Renderer Isolation:** Audit all Tauri commands for window scoping, input validation, lock-race handling, and unauthorized caller rejection. Keep revealed secrets in the DOM short-lived `[tauri, memory]`.
- [ ] **Lock Lifecycle Verification:** Bind to OS-native session lock (`WM_WTSSESSION_CHANGE`, `NSWorkspace`, `systemd-logind`) and suspend events `[session]`. Verify that locking immediately invalidates the active session, cancels in-flight IPC/SSH/passkey requests, purges the search index, and triggers ownership-checked clipboard cleanup.
- [ ] **End-to-End Test Matrix:** Pass automated compatibility suites, adversarial `.1pux` ZIP tests, clipboard race tests, and platform-specific SSH/passkey integration gates before enabling features in release builds.

---

## Errata

| Original Section | Change and Rationale |
| :--- | :--- |
| **Branding & Project Identity** | Adopted **DeepHatch** (`deephatch.org`, `github.com/deephatch/deephatch`) and isolated local CLI IPC references to **`dhc`** to maintain clear trademark separation from Bitwarden, Vaultwarden, and 1Password. |
| **§§1–2, SDK & Platform Scope** | Replaced blanket audit, stable API, and immediate cross-platform passkey/SSH support claims with revision-pinned SDK adapters and platform-gated release criteria `[sdk]`. |
| **§§1.1, 2 & 5, WebView & Memory** | Modeled the WebView renderer as a distinct trust boundary; removed impossible claims of whole-process `mlock` and guaranteed JS garbage-collector erasure. Added Rust-native copy/launch paths and crash-dump controls `[tauri, memory]`. |
| **§3.1, Search & Organization** | Framed `< 50 ms` latency as a measurable p95 benchmark target on a 10,000-item fixture, excluded secrets from the index, and made server-dependent tags/permissions explicit `[sdk, vaultwarden]`. |
| **§§3.2 & 5, Clipboard & Capture** | Replaced content-hash clearing, universal clipboard-history blocking, and single-paste detection with OS sequence/change-token ownership checks and documented capture flags as mitigations rather than DLP boundaries `[clipboard, capture]`. |
| **§3.3, OS Passkey Providers** | Removed unverified Windows build floors, presumed GNOME WebAuthn portals, and virtual `/dev/uhid` fallbacks; aligned User Verification (`UV`) semantics strictly with WebAuthn Level 2 `[passkey, webauthn]`. |
| **§§3.4 & 5, SSH Agent** | Removed claims that basic SSH agent sign requests authenticate target hostnames or that PID checks prove caller identity; required per-request user confirmation and lock-race invalidation `[ssh]`. |
| **§3.5, `.1pux` Migration** | Replaced unconditional import guarantees with bounded ZIP-bomb-safe parsing, native mappings where verified by round-trip fixtures, explicit loss previews, and secret-free resumable state `[import, webauthn]`. |
| **§4, Server Compatibility** | Replaced "100% compatible" assertions and legacy Vaultwarden port `3012` assumptions with a versioned compatibility matrix and negotiated attachment/notification routing `[sdk, vaultwarden]`. |
| **§5, Lock Lifecycle** | Separated display sleep from OS session lock and added cancellation of pending SSH/passkey approvals on lock/resume races `[session]`. |

---

## Citation Footnotes

* **`[sdk]`** Bitwarden, [SDK internal repository](https://github.com/bitwarden/sdk-internal) and [official clients repository](https://github.com/bitwarden/clients). Evaluate APIs, licenses, and behavior at the exact pinned revision.
* **`[tauri]`** Tauri v2, [Capabilities](https://v2.tauri.app/security/capabilities/) and [Content Security Policy](https://v2.tauri.app/security/csp/).
* **`[clipboard]`** Microsoft, [Clipboard Formats: Cloud Clipboard and Clipboard History](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats#cloud-clipboard-and-clipboard-history) and [GetClipboardSequenceNumber](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getclipboardsequencenumber); Apple, [NSPasteboard.changeCount](https://developer.apple.com/documentation/appkit/nspasteboard/changecount); [nspasteboard.org conventions](https://nspasteboard.org/).
* **`[capture]`** Microsoft, [SetWindowDisplayAffinity](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowdisplayaffinity); Apple, [NSWindow.SharingType](https://developer.apple.com/documentation/appkit/nswindow/sharingtype-swift.enum) and [ScreenCaptureKit](https://developer.apple.com/documentation/screencapturekit).
* **`[passkey]`** Microsoft, [Windows WebAuthn API repository](https://github.com/microsoft/webauthn); Apple, [ASAuthorizationCredentialProviderViewController](https://developer.apple.com/documentation/authenticationservices/asauthorizationcredentialproviderviewcontroller) and [App Groups entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.application-groups); XDG Desktop Portal, [API Reference](https://flatpak.github.io/xdg-desktop-portal/docs/api-reference.html).
* **`[webauthn]`** W3C, [Web Authentication Level 2](https://www.w3.org/TR/webauthn-2/) (RP IDs, assertion verification, and UP/UV flags).
* **`[ssh]`** OpenSSH, [PROTOCOL.agent](https://github.com/openssh/openssh-portable/blob/master/PROTOCOL.agent) and [ssh-add(1)](https://man.openbsd.org/ssh-add); Microsoft, [Named Pipe Security and Access Rights](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights).
* **`[import]`** 1Password, [Export your 1Password data](https://support.1password.com/export/) and [1PUX format](https://support.1password.com/1pux-format/); OWASP, [File Upload Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/File_Upload_Cheat_Sheet.html).
* **`[vaultwarden]`** Vaultwarden, [project repository](https://github.com/dani-garcia/vaultwarden) and [Enabling WebSocket notifications](https://github.com/dani-garcia/vaultwarden/wiki/Enabling-WebSocket-notifications).
* **`[memory]`** RustCrypto, [zeroize documentation](https://docs.rs/zeroize/); Linux man-pages, `mlock(2)`; Microsoft, [VirtualLock](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtuallock).
* **`[session]`** Microsoft, [WM_WTSSESSION_CHANGE](https://learn.microsoft.com/en-us/windows/win32/termserv/wm-wtssession-change); Apple, [NSWorkspace notifications](https://developer.apple.com/documentation/appkit/nsworkspace); systemd, [logind D-Bus API](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html).