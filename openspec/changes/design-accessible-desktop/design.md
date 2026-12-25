## Context

Repository baseline [abba65a](https://github.com/deephatch/deephatch/tree/abba65a), reviewed 25 December 2026. Read AGENTS.md, README, docs/deephatch_cross_platform_desktop_client_architecture.md, openspec/specs/native-vault-lifecycle and the active changes named in the proposal before rebasing. The default shell has no credential input. dev/native-demo is a reference for interaction boundaries, not permission to connect the default shell. Treat Bitwarden Cloud and Vaultwarden as separate test lanes.

## Goals / Non-Goals

Optimize time to the correct account and confidence after an action. Reward success with concise feedback and an obvious next step. No scores, streaks, fear messages, forced tour or mandatory import. No browser extension, security protocol design, remote brand lookup or parity promise.

## Decisions

### A short path through the vault

1. **First use.** In preview, show “Vault locked” and “No vault is connected.” Offer “Try sample vault” only in the enabled build. Explain that sample changes end at lock. In qualified builds offer “Connect an account” alongside a practice path. Explicit choice of Bitwarden Cloud with region or Vaultwarden with server address. Show the resolved destination before requesting credentials. Preserve non-secret choices on recoverable errors. Make language, text size and help available before sign-in.
2. **Return.** The locked screen has one primary unlock action and a labelled alternative when supported. Allow paste and accessible OS assistance. Never present a false unlock fallback. Explain timeout and focus-loss behavior before entry. Failed unlock leaves the vault locked with a short actionable error. Success focuses search. An empty vault offers “Add a login” and “Review an import”. No matching items instead offers “Clear search”. A failed request offers “Try search again”.
3. **Find.** Search remains visible. Label the actual scope (“Search titles” in the proof). In qualified production use titles, usernames and sites only as authorized. Optional filters are removable and announced. Favorite, collection, folder and trash views require support. Do not imply absence when a filter is active. Results expose only approved summary fields. For repeated titles show approved host and account hints, otherwise require inspection before use. Never silently choose the first duplicate. Do not render synthetic decoration as real identity verification.
4. **Use.** Open an item in place or in a reading view. Put the complete host and account adjacent to the action when authorized. For restricted summaries obtain detail first. Distinct text actions “Copy username”, “Copy password”, “Show password” and “Edit”. No copying from row activation. A reveal changes the action to “Hide password”. Return to results preserves position while valid. Replacing the query invalidates detail immediately. Lock remains reachable during each step.
5. **Create.** New item → Login → name, website, username, password. Mark optional fields explicitly. Offer paste or “Suggest a password”. In the offline proof show 24 characters by default, 16–64 or a 10–12 word passphrase where enabled. “Use suggestion” explicitly replaces the draft field. Cancel restores the prior value. Never regenerate on validation errors. Review the destination and account. Explain “Saving here won’t change your password on the website.” After confirmation offer “Find this login” to rehearse retrieval. On changes to existing accounts distinguish the website step from the vault update, with no automatic launch.
6. **Other items.** Secure note → explicit read → edit if permitted. Cards and identities use labelled fields with separate disclosure. Empty supported payload says “No fields to show”. For enabled time codes show remaining time as text, with a stable copy target and no spoken ticks. Never advance a counter from merely viewing an item. Attachment rows give name, size, action, progress, cancel where supported and per-file result. Unsupported fields stay intact or block editing with a reason. Trash names the item and destination, provides Restore if available and separates permanent deletion behind confirmation with Cancel focused.
7. **Import.** Choose a supported source → inspect locally → group Ready, Needs review and Blocked → select eligible rows → review destination and counts → confirm once → reconcile receipt. No raw export previews by default. Explain unsupported fields and duplicates with next steps. Keep the source until verification. Example seven-row receipt: 3 added now, 1 added earlier, 2 not selected, 1 blocked. On uncertainty offer “Review what arrived” rather than re-running the batch. No automatic upload or delete.

### Focus and state contract

| Event | Behavior | Focus or announcement |
|---|---|---|
| Quick Access | Use existing guarded window. Background invocation returns locked. Foreground clears reveal and query. | Unlock or search. Keep visible fallback on hotkey conflict. |
| Down from search | Enter first result if available. Arrows navigate without opening. Home and End inside results only. | Speak title, allowed discriminator and position. Tab exits. |
| Enter on result | Open selected detail without side effect. | Detail heading, then explicit actions in reading order. Back returns to invoking result or search. |
| Escape in main workspace | Lock in accordance with sample behavior. | Clearing uses a named button. Prevent search input default swallowing lock outside IME composition. |
| Dialog | Label, constrain focus, offer Cancel and Lock. Escape cancels only where existing policy permits, otherwise lock and label it. | Restore opener after cancel, never after lock. |
| Copy accepted | Show inline status near action. | “Password copied. Cleanup will be attempted in 20 seconds.” Use actual policy. No value, no per-second announcements. |
| Clipboard unavailable | No success state, no automatic reveal. | “Couldn’t copy. Try again.” Offer manual reveal only when authorized. Never promise removal from history. |
| Sync interrupted | Mark last confirmed update in locale format or “No confirmed sync”. | Persistent inline message with retry. Never imply local edits reached server. |
| Revision conflict | Keep valid draft only while authorized. Re-read and reconcile explicitly. | Focus conflict heading, offer review and discard. |
| Unknown write | “Save not confirmed. Check the item before trying again.” | No automatic retry or fabricated confirmation. |
| Lock or revoked permit | Replace all views including dialogs, announcements, temporary receipts and drafts. Ignore delayed replies. | Generic locked heading and next available action. Never restore old selection. |

### Visual system and localization

Use the supplied navy-and-gold deephatch identity. The board in the handoff is authoritative for the icon and wordmark. Keep the gold frame, paired dolphins, submarine, circular hatch, keyhole and ribbon intact. The lowercase white wordmark sits on navy. In RTL layouts move the lockup as a unit without reflecting the artwork. Keep the accessible product name once, with an empty alternative for an adjacent decorative icon. Use a separate text-labelled lock control. The emblem never reports session status.

Use the full emblem on the locked screen and a smaller instance in the toolbar. Check recognition at 16, 24, 32, 48 and 64 px before release. The reference SVG displays the original raster using a clipped viewport. Commission a clean vector master and optically adjusted small sizes before packaging native icons. Keep the blueprint grid, thin brass borders and fine corner details in non-text areas. Suppress ornament in forced colors. Use plain action labels without naval jargon. The board’s security language is not evidence of a completed operation.

| Board color | Hex | UI application |
|---|---|---|
| Deep Abyss Blue | #0B1D3A | Navigation, dark canvas, labels on gold and yellow |
| Submarine Gold | #F5B800 | Primary action with navy text and a 2px navy outline on light surfaces |
| Scarlet Red | #D11A2A | Destructive action with white text, error text on light surfaces |
| Polaris White | #FFFFFF | Reading surface and text on navy, teal or scarlet |
| Hazard Yellow | #FFD13B | Locked or warning label with navy ink, dark-theme focus |
| Bulkhead Teal | #0D5C75 | Light-theme focus, secondary text on white, alternate action with white text |

Additional tonal values in tokens.json separate surfaces and maintain legibility. Pair every warning with an icon and plain-language explanation. Do not use red for everyday locking. Use a 3px focus outline with a 3px surface-colored gap. Choose the ring by local background, including navy toolbars in light mode. Test focus separately from selection.

Use self-authored local category glyphs. Do not use competitor screenshots, icon packs from other clients, trade dress, signature patterns or copied wording. Keep a provenance log for each asset and review silhouette and workflow independently before merging. The branded concepts 1 and 3 govern the vault and Quick Access respectively. The working prototype refines density, labeling and state transitions. Specifications override any unsafe detail pictured.

Start from tokens.json. Use system text at the user’s default size, 1.5 line spacing, 1.25 for headings. One emphasized action per task. Use underlined links, labelled controls, outlined selection with text or check, and a distinct outer focus ring. Never use a color swatch or glyph alone for identity. Respect OS theme, forced colors, reduced motion and text scaling. No animation needed for status. Keep actions in flow.

At 64rem and wider allow simultaneous overview and details if the chosen direction needs them. Below that use one reading column with Back. Below 36rem wrap toolbar, stack actions, let labels grow, and keep Lock and Help reachable without a concealed gesture. At 320 CSS px permit vertical scroll only. Break long hosts visually without altering copied content. Avoid fixed overlays obscuring focus.

Use ICU messages with translator notes and typed parameters. See messages.en.json. Resolve explicit locale → system preferences → supported parent → English, declaring actual language on fallback spans. Use logical CSS, document lang and dir, isolated user strings, fixed LTR for canonical URL display, and automatic direction for free text. Mirror directional arrows only. Preserve exact stored text, never normalize secrets. Handle IME composition before shortcuts, use locale comparison for display sorting, and avoid interpolating sensitive fields into status messages.

## Risks / Trade-offs

- Quick copying makes wrong-account selection consequential. Require explicit account context and test near-identical names.
- Locked-on-blur environments can interrupt assistive tools. Exercise real screen readers and OS prompts. Escalate failures to native owners without relaxing revocation rules.
- Limited translations can break essential actions. Block incomplete release locales, keep language recovery available before unlock.
- A simulated control can imply unsupported authority. Keep the offline sample clearly labelled and unavailable operations absent or explained.

## Migration Plan

Stage in the isolated sample behind existing boundaries. Add reusable components to the shell only after review. Promote each server and OS independently with evidence. Roll back presentation to the existing guarded view on regression. Never fall back to a less restrictive command path. No data schema migration.

## Open Questions

Native owners must confirm which summaries, copy operations and save outcomes each build can authorize. Decide initial release locales with named reviewers. Until then use synthetic examples and English plus test locales only.


## Selected desktop presentation

**Main vault (1).** Compact navigation rail, light or dark coastal header, scoped search and item type filters. One expanded item at a time. Present the domain and an authorized account hint on otherwise identical titles. At narrow widths move navigation above the list and stack field actions. Do not show unsupported Tags. The sample simulates recent use in memory.

**Quick Access (3).** One focused search and a scrollable list above a bordered details area. Use the item glyph to avoid implying that an external account belongs to DeepHatch. A fresh invocation leaves no item open. Navigate with arrows, activate with Enter, then Tab into actions. View in vault opens the current item. The prototype uses an in-page view and an in-page shortcut. Native integration remains subject to quick-access and session requirements.

**Scale.** Default to compact spacing and 100% of the configured base font. Body text is 0.94rem and item titles are 1.03rem. Compact rows use 0.52rem vertical padding, comfortable rows 1rem. At 125% and up stack fields early. Preserve zoom and platform settings. Offer 90%, 100%, 110%, 125%, 150% and 200% presets without reducing the minimum primary hit area. Do not infer a zoom preference from device pixel ratio.

**Themes.** The default follows OS appearance for the main vault and opens Quick Access in dark mode. An explicit light or dark choice applies to both surfaces. A theme change preserves the query and selection. Production preferences may retain appearance, scale and spacing separately from sensitive session data.

**Prototype boundary.** The offline study opens on an expanded synthetic login, simulates copy and accepts sample changes only in memory. It has no authority to authenticate, connect, generate production secrets or perform native writes. Lock resets sample edits. The production client still starts locked. Do not promote prototype JavaScript into the credential path.
