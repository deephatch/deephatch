# Native event handoff

The trusted observer classifies an event and invokes the shared transition on its worker thread. The transition holds the owner mutex used for synchronous unlock publication. When the vault locks, the owner drops the session token and advances the generation before releasing the mutex. The caller can then schedule renderer clearing. A late unlock still owns its worker slot until completion but cannot publish across the generation change.

Display sleep leaves the session, generation and activity deadline intact. Focus loss, Tauri resume and the local timeout guard keep their existing pathways. The Mac observer continues to ignore unrelated notifications.

The desktop matrix runs library tests with `native-local-host` using a synthetic collection without starting an application or a backend. Only the Mac adapter subscribes to system power events. Windows and GNOME event sources remain to be implemented. Actual OS delivery, renderer clearing and clipboard cleanup remain separate checks in the [platform matrix](../../../docs/vault-service.md).
