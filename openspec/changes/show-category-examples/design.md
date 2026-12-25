## Context

The guide covers 22 published categories, Custom and Unknown. Category recognition, example display, session creation and transfer eligibility are distinct decisions. The illustrations are editorial examples and do not establish source field names or schema compatibility.

## Decisions

Use a static typed list of label and value pairs for each category. Match every category explicitly so a new entry requires a deliberate choice. Illustrate Custom with an equipment loan. Leave Unknown empty to avoid guessing its structure.

Use fictional names and inert example.invalid hosts. Replace sensitive material and file contents with the literal text “Not included”. Provide no credential, account number, clinical detail, key, recovery material or file. Bound each label to 24 ASCII characters and each value to 40. Require unique labels within each illustration.

Pass the illustration with the existing active-session guide response. Start with values hidden, render plain text only and reset on category change. The response already contains these fictional values. Hiding them is a display choice and must never serve as an access boundary for actual vault fields.

## Risks and limits

An illustration may suggest that a category can be imported. Keep guide-only categories clearly marked, preserve the existing four session editors and leave all source codes, preview decisions and confirmation authority unchanged.
