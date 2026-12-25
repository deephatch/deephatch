# Mac workspace notification adapter

This directory contains the four Rust source files, formatter settings and [MIT notice](LICENSE) from the cached crates.io package [nsworkspace 0.2.0](https://crates.io/crates/nsworkspace/0.2.0), by Mikhael Khrustik. The upstream package records [revision 5ab3ccc5](https://github.com/mishamyrt/nsworkspace-rs/tree/5ab3ccc5f777373b71b624b33935ed42d05f140a). The archive SHA-256 is `f2cd6096b7a45767ae315b982256036ba353a7356eebf9c35a2b3a34e24df5bf`.

The local Cargo.toml comes from Cargo.toml.orig. It names this private copy `deephatch-nsworkspace`, disables publishing, omits the example-only ctrlc development dependency and replaces dispatch 0.2 with dispatch2 =0.3.1. Examples and upstream project files are omitted.

In `src/monitor.rs`, the main queue call in `Monitor::terminate` uses `dispatch2::DispatchQueue` in place of `dispatch::Queue`. The local copy also drops two unused imports (`NSObjectNSThreadPerformAdditions` and `crate::monitor`) and removes the redundant `unsafe` block around `app.terminate(None)`. DeepHatch subscribes through the existing Tauri run loop and does not use the wrapper's termination loop. Notification selectors, channels and upstream Objective-C calls are unchanged.

Run `python3 -B -m unittest discover -s tests -p test_mac_workspace.py` from the repository root. The test reverses the documented edits in memory and checks the resulting upstream file hashes, including the original manifest and license. Review future changes against a verified archive before updating those hashes. See [the design](../../openspec/changes/replace-mac-dispatch/design.md) for scope and remaining evidence.
