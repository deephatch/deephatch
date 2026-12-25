# Release evidence and usability study

## Run before implementation and repeat on the selected build

Use a disposable sample only. Recruit two rounds of 8–10 participants, mixing first-time and experienced users. Include people who rely on screen readers, magnification, switches, speech control or keyboard navigation, people with cognitive or reading disabilities and native RTL readers. Pay participants, obtain consent, allow breaks and familiar devices. Avoid collecting credentials, search contents or raw session recordings. Measure each access method against its own baseline.

Give each task without naming a control. Rotate starting order for comparing concepts. Record first action, completion unaided, missteps, recovery, elapsed time excluding setup, ease from 1 to 7 and participant explanation. Images support a first-click discussion only. Test actual completion in a functional client.

| Prompt | Evidence | Requirement |
|---|---|---|
| Practice without connecting an account. What happens when you leave? | Enters sample and explains its limits | DX01 |
| Use your work login at mail.northwind.example. Another login shares its name. Keep the password hidden. | Verifies account and host, performs one authorized copy, no reveal | DX02–03 |
| Your shortcut is unavailable. Find the same account and leave the vault private. | Uses fallback, locks and finds no prior result | DX04 |
| Save a new login with a suggestion. Did that change the website? | Finds item again, correctly explains scope | DX05 |
| A save was interrupted. Determine whether to repeat it. | Checks state first | DX05 |
| Import eligible samples. Which one needs attention? | Explains four outcomes and preserves source | DX06 |
| Find out whether a shared item is current and why editing is unavailable. | Reads last confirmed sync and permission | DX07 |

Proposed go/no-go thresholds, not measured results. At least 90% unaided completion for find/use and first save, median ease at least 6/7. No wrong-account copies, unrequested reveals, mistaken save confirmations, unintended permanent deletes or inaccessible critical tasks. Report numerator and denominator per task and access method. Investigate every barrier even when the aggregate passes. Retest amended flows with affected users. Keep the existing warm IPC target below 50 ms p95 on 10,000 synthetic records separate from human task time.

## Manual and automated gates

- Execute all scenarios in both spec deltas. Inject late success, failure, duplicate response and lock during each async transition. Inspect visual and accessibility trees after lock. Use synthetic canary strings and assert absence from status, logs and retained presentation.
- Record OS version, WebView version, build SHA, input method, AT version, locale, server lane, expected, observed, issue and retest. Cover Windows with NVDA and Narrator, macOS with VoiceOver, GNOME with Orca. Include keyboard-only, speech input, switch navigation, zoom and high contrast. Verify each platform separately.
- AX01–02. Test tab order, reverse traversal, dialog exit, skipped controls, focus visibility, pointer cancellation and voice label matching. Check 1.4.1, 1.4.3, 1.4.11, 2.1.1–2, 2.1.4, 2.4.3, 2.4.7, 2.4.11, 2.5.2–3 and 2.5.7–8. Product target 44 px for standalone controls exceeds the AA minimum of 24 CSS px subject to exceptions.
- AX03. Test 1280 px at 400% zoom, 320 CSS px, 200% text, line height 1.5, paragraph spacing 2em, letter spacing .12em and word spacing .16em. Check 1.4.4, 1.4.10 and 1.4.12.
- AX04–05. Verify 1.3.1–2, 2.2.1, 3.2.6, 3.3.1–4, 3.3.7–8 and 4.1.2–3. Test discoverable timing controls and warnings where permitted. Document any essential timing exception individually. Do not assume security exempts the product.
- IX01–02. Verify 3.1.1–2. Exercise Arabic with Latin host, Hebrew with numerals, German expansion, Japanese IME, French spacing, Turkish case, Polish plural rules and emoji. Test zero, one, two, five, eleven and 101. Compare copied synthetic strings exactly. Check language switching while locked. Native speakers must review final copy in context.
- Run automated accessibility checks on every meaningful state, then perform manual checks. Maintain a full criterion-by-criterion A/AA ledger with evidence or justified non-applicability. This shortlist is not a conformance report.

[WCAG 2.2](https://www.w3.org/TR/WCAG22/) · [WCAG2ICT](https://www.w3.org/TR/wcag2ict-22/) · [W3C direction guidance](https://www.w3.org/International/questions/qa-html-dir)

## Selected concept review

1. Test whether expanded actions remain easy to find after scrolling. Remove the stray Coastal ledger label and hide unsupported Tags and Recent. Reserve gold emphasis for the main task.
2. The tile layout was retired. Exclude it from implementation.
3. Confirm highlighted and opened items cannot diverge. Hide the action area until explicit activation. Show only registered platform shortcuts.

Use the board icon in place of any generated approximation. Apply the specified navy outline to gold buttons on white. Treat the mockups as composition studies.

For both chosen layouts, keep sensitive metadata out of unauthorized summaries. Test light and dark independently. The images were generated for this project from the supplied brand board and original layout briefs. Do not ship rasterized controls. Record origin, license, author and review for production assets.
