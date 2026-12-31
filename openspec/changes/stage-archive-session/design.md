## Source and authority

The native adapter builds one immutable ZIP in memory from a fixed fictional resource. Its process-wide cache contains only built-in sample bytes. Each preview runs the bounded planner, checks the third item is inactive and prepares two separate scoped note decisions using the [native staging rules](../stage-fictional-note/design.md). Both eligible items must have the same title and expected positions. The adapter returns the collision flag and a single-use approval function. It accepts no paths or archive bytes from the renderer.

The current session owns this function with its random preview nonce, eligible ordinals and collision decisions. Lock, replacement preview, collection changes or a matching confirmation consume or discard the pending decision. Closing the archive preview sends an empty selection and empty consent under the same nonce, including when a preview reply arrives after close. A cancellation request cannot add an item. If its reply is lost, the renderer has discarded the nonce. A replacement preview or lock clears any remaining pending state.

## Publication

The archive-specific validator accepts only ordinal 1 or 2 and a single selection. No bulk action is offered. An already consumed ordinal remains unavailable after removal. A matching title requires exact Keep both consent, with another native title check before publication. The approved decision returns one validated note, published with a new ID through the same capacity-limited collection and session permit as other sample records. The normal title summary appears after publication. The body crosses into the UI only on explicit reveal. The receipt contains three fixed-code outcomes.

## Evidence

Run the [sample commands](../../../README.md#preview-a-synthetic-import-in-the-sample-vault), `cargo test --manifest-path crates/import-preview/Cargo.toml --locked --offline --test stage` and `node --test tests/test_native_demo.cjs`. With Playwright installed and PLAYWRIGHT_MODULE set, run `node --test --test-name-pattern="opt-in sample preview" tests/test_native_demo_browser.cjs`. Browser coverage uses synthetic IPC. The desktop smoke exercises actual native IPC and needs a logged-in graphical session. These rehearsals do not qualify personal archives or durable migration.
