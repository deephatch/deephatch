Current progress and constraints are in [implementation.md](implementation.md). [Issue #25](https://github.com/deephatch/deephatch/issues/25) tracks the sample and [#33](https://github.com/deephatch/deephatch/issues/33) tracks Quick Access. Unchecked groups still require the full evidence described below.

## 1. Scope and evidence

- [ ] 1.1 Product and design verify the board icon at native sizes and check all color pairs in the rendered product, document changes to the concept and record asset origin. Check independent appearance before implementation.
- [ ] 1.2 Native lead provides a build × OS × backend capability matrix for DX01–07 with explicit denied, pending and revoked responses.
- [ ] 1.3 QA opens a tracking issue with synthetic fixtures and baseline measurements. Record the issue in every commit per repository guidance.

## 2. Foundations

- [ ] 2.1 UI lead implements semantic tokens, system themes, scalable controls, focus, status and error primitives. Exercise AX01–04.
- [ ] 2.2 Localization lead wires catalog, locale resolution, language picker and CI flags for missing keys and parameters. Exercise IX01–02.
- [ ] 2.3 Native and UI leads prove lock reset from every overlay, including delayed replies, and default-shell isolation. Exercise DX01 and DX04.

## 3. First complete journey

- [ ] 3.1 Implement sample first run, empty, locked, failed and unlocked views. Verify AX05 in qualified builds.
- [ ] 3.2 Implement scoped search, duplicate handling, result navigation, details and Quick Access fallback. Benchmark DX02 and DX04.
- [ ] 3.3 Exercise DX03 against synthetic accepted, denied and uncertain outcomes. Leave unqualified clipboard paths disabled.
- [ ] 3.4 Run the first usability round in verification.md before broadening scope. Resolve all wrong-account errors.

## 4. Authoring and migration

- [ ] 4.1 Implement Login and Secure Note drafts, suggestions, conflict and uncertain-save recovery. Exercise DX05.
- [ ] 4.2 Implement import preview and reconciled receipt with mixed eligibility. Exercise DX06.
- [ ] 4.3 Implement authorized item variants, attachments, filters, permissions, sync, trash and restore. Exercise DX07.

## 5. Qualification

- [ ] 5.1 Complete manual assistive technology and language matrix, record all applicable WCAG criteria and repeat usability round.
- [ ] 5.2 Record separate native evidence for each target. No feature promotion on missing evidence.
- [ ] 5.3 Run strict OpenSpec validation and repository tests. Link issue evidence and independent design review. Archive only after behavior is verified.
