# Descriptor-based fixture reads

## Context

The opt-in client uses a dedicated loopback CA. The provisioner restricts Unix ownership and mode on its state tree. Reopening an inspected pathname could select a different file. The smoke shortcut is inappropriate in the ordinary debug app.

## Decisions

Use safe Rustix 1.1.6 from the pinned registry lock with default features off and explicit std, fs and process features. It was already present in the native lock. Its new direct edge is optional and Unix-only. The synthetic client uses it only in Unix tests. Cargo resolved errno 0.3.14 and linux-raw-sys 0.12.1 alongside it in the test lock. The nine metadata projections record the reviewed package sources and declared licenses. No SDK revision changed.

Open the absolute home path one component at a time from the filesystem root. Reject differing real and effective UIDs, parent traversal, symlinks, untrusted owners and group or other write access. The DeepHatch, fixture and TLS directories must additionally be user owned and private. Hold the fixture descriptor across CA and smoke reads. Descriptor-relative opens prevent re-resolving the fixture name after a directory rename. Reject links and special files before opening, open nonblocking without following links, and compare owner, private mode, link count, device, inode and size before reading. Recheck the open file after a bounded read. Preserve the single-certificate parser and existing password validation.

Include the fixed password method only under the smoke feature or in integration tests. Preallocate its zeroizing buffer. All failures use the existing generic failure path.

## Limits

The trusted client environment supplies the home directory. Mode and owner checks do not evaluate macOS ACLs or defend against same-user content changes, including in-place edits of equal length. The reader does not certify Docker ownership, fixture generation or atomic updates across two files. The provisioning checks remain necessary. Refuse unsafe layouts without changing their permissions.

## Verification

Run the synthetic client's private_files tests with live-synthetic-collection enabled. They operate under disposable directory descriptors and never request live sign-in. Check both native feature combinations and run dev/sdk_inventory.py offline. A rollback restores the prior manifests, lockfiles, reader sources and inventory together.
