## Scope

Run after the existing Linux WebKitGTK checks so sample compilation cannot affect the binaries they exercise. Keep the desktop matrix, required status names, locked shell tests, clipboard workflow and event filters intact.

Use Rust 1.100.1 and the two committed lockfiles. Fetch only the hosted Linux target for both manifests. Share the desktop target directory within this job to reuse matching Tauri dependencies. Test the native demo and import host separately because features change the exposed commands. Then test the separate adapter's fixed renderer codes and note selection and build its ordinary debug binary. No binary is uploaded or launched.

The existing Node renderer tests use fake IPC. Keep focus-sensitive sample window smokes and optional Playwright checks separate. The ordinary locked WebView runtime tests remain required. These sample checks do not exercise a live client, Vaultwarden, personal files or authentication.

## Verification

Check the workflow contract with Python discovery. Run the existing Node tests and the locked offline Cargo commands from the Ubuntu step on a host with cached dependencies. Confirm hosted Linux package fetch, test execution and final build on the PR.
