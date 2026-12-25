## Context

The sample already has a read-only Login, explicit reveal and a separate optional code provider. Temporary cards and identities already use a session-bound record editor. Issue #72 combines those behaviors for fictional Logins.

## Goals / Non-Goals

Allow testing with made-up values. No real account access, navigation, credential validation, clipboard writes, persistence, autofill or network activity. No new IPC commands or dependencies.

## Decisions

Use the existing offline-only `sample_login` record kind. Require title, website label, username and password. Construct the inert website text natively under `.example.invalid`. The label allows 1–32 lowercase ASCII letters or digits with internal hyphens. A username allows 1–32 ASCII letters, digits, periods, underscores or hyphens. The password must contain a non-whitespace character, fit 128 UTF-8 bytes and exclude control characters. Preserve its spaces. Reject extra fields, including OTP material.

Issue a random session record ID and grant edit permission through the native session’s editable set. Keep the 25-item limit and existing revision, focus, selection, kind and confirmation checks. Only the immutable built-in ID may reach the optional OTP provider. Matching its title or fields grants no access. Sample creation capability and import eligibility remain independent.

Send only title, ID and kind to the list. Show a constant mask until explicit reveal. Editing requests a selected temporary item's draft with its short site label. Keep password input masked and disable autocomplete. Discard stale responses and clear draft and detail values on lock.

## Risks / Trade-offs

The sample cannot tell whether a person entered actual credentials. Require fictional data in the UI and documentation. Titles are visible, and neither IPC nor renderer memory is guaranteed to be securely erased. No claims about real credentials or site validity are made.
