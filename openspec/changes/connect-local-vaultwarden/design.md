# Local Vaultwarden development client

## Scope and trust

Use an isolated build and locked dependency graph. The default desktop preview remains SDK-free. Only disposable synthetic data may enter this client. No distribution, user-configurable server, real credentials, persistent session, migration, or write support. SDK qualification and release review remain under #4.

The provisioning process owns account creation and seed writes. The ordinary client accepts a password for the fixed local test account. It reads its dedicated CA locally and has a single permitted endpoint at https://127.0.0.1:18281. It must not inherit proxy routing, follow redirects, install trust system-wide, or use the standing one-note fixture. Validate bounded replies and KDF parameters before SDK operations. Use the pinned SDK for key handling and decryption. Reject an invalid or incomplete collection as a unit.

## Session and interaction

Associate each unlock with the current native authorization attempt. A lock or focus loss cancels pending authorization even if network work finishes later. Keep slow network and SDK work off the UI thread. Publish summaries only after successful validation. Use server item IDs for selection. Keep note text hidden until explicit reveal. Clear the password input on submission and revoke the session on lock. Return fixed diagnostics without logging credentials or server payloads. No fallback to the offline sample on failure.

## Verification

Run the offline and live clients separately. Exercise wrong credentials, unavailable service, duplicate titles, keyboard interaction, stale replies and focus changes. Keep smoke-only credential handling out of the ordinary application. Local WebView focus tests do not establish OS sleep and wake behavior.
