## Context

The sample editor accepts fictional passwords up to 128 UTF-8 bytes. A suggestion must fit this limit and must leave an existing draft intact until the user chooses Use.

## Goals / Non-Goals

Support a keyboard-accessible practice workflow. The small vocabulary and generated suggestions are examples for the offline demonstration. Production password guidance, account updates and real vault use are outside scope.

## Decisions

Only the focused and ready packaged sample with a current unlocked session can invoke `demo_generate_password`. It accepts the session and exactly one set of settings. Random passwords take length, digits and symbols. Passphrases take a word count. No draft, custom alphabet, word list or seed is accepted. The native handler returns a string or the existing fixed command denial. It retains no suggestion.

Use the existing `getrandom` dependency. Random passwords default to 24 characters with digits and symbols enabled. Uppercase and lowercase ASCII letters are required. Every enabled group must appear. For an alphabet of size N, accept byte values below the largest multiple of N at most 256. Reducing the accepted bytes modulo N gives equal counts for every character. Take the requested number of accepted characters in order. Retry the whole batch if it yields too few characters or misses a required group. This preserves equal weighting across valid strings. Stop after 64 batches of 128 bytes and fail immediately on any random source error.

Passphrases use one independent byte per word as a direct index into 256 distinct original lowercase words. Repeated words are valid. Ten to twelve words of at most eight letters with hyphens require at most 107 bytes.

Keep a pending suggestion outside rendered application state. Show status without the value and require Use to replace only the masked password field. Save remains a separate action. Discard, form changes that invalidate the request, editor closure and lock must prevent late results from repopulating the draft.

## Risks / Trade-offs

The sample sends suggestions through the packaged renderer bridge. Removing references does not guarantee erasure of native, WebView or IPC memory. No generated suggestion is intentionally logged, indexed, persisted or sent to the clipboard.
