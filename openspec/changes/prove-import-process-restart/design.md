# Process restart harness

## Scope

A Rust integration test creates an exclusive temporary directory for one synthetic plan with one destination, one item and one attachment. It starts the current test executable with the exact ignored worker name, a fixed action and this directory as the working directory. No vault, user export, secret or network endpoint is accepted. A single supervisor waits for each child to terminate before starting its successor. Each scenario uses a different directory. The supervisor removes the two known files and the directory on exit.

## Checkpoints

1. Retain the create intent before dispatch through the existing fake server. Sync its accepted request marker and exit with code 71 before recording confirmation.
2. A fresh process requires the exact retained intent and exactly one accepted request. Rebuild the synthetic observation and call the existing item recovery path. Assert one create. Record the adopted parent, then the pending upload intent. Append exactly one storage marker and exit with code 72 before recording upload confirmation.
3. Require the precise upload checkpoint and matching request sequence. Call the existing attachment reconciliation logic and retain the complete checkpoint. A further child rechecks completion. Both exit with code 73. Neither process may issue another request.
4. Hold with code 74 on other combinations, including a prior create checkpoint paired with upload evidence. Missing evidence never counts as proof of absence. The supervisor checks the markers after each child and fails on unexpected status or modification.

## Limits

Only two fixed lost-reply boundaries are exercised. The process exits deliberately without Rust stack unwinding after syncing the synthetic markers. A partial checkpoint, including the intermediate parent alone, needs review. The fake server log represents independent authoritative evidence by assumption. Coordinated rollback of both files, production authentication, multiple writers, machine power loss, atomic persistence and real server semantics remain unverified. No marker encodes a suggested production identifier or storage format.
