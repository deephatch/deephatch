## Decisions

Limit the buffer passed to the planner to the existing archive cap plus one byte to detect oversize input without accepting a truncated prefix. Standard input is dedicated to one archive because Rust may read ahead beyond that buffer. Both modes use the ordinary planner and retain its validation and expansion limits. Project only numeric totals and fixed enum keys. Keep source rows and parser diagnostics out of the process output. Use distinct exit codes for usage, resource limits, unsupported input and operational failure.

The CLI withholds the inventory when the sum of active, archived and trashed items is zero. Empty sources and misplaced records can produce the same empty projection. Preserve the library’s empty projection behavior. An unknown category or an inactive record still counts toward the total, even when no fields are candidates.

A single recognized item can hide a much larger misplaced collection. Check direct hierarchy keys during the shared inventory pass before returning any positive count. For misplaced keys, retain only whether the JSON token is a nonempty array. Leave unrelated metadata and nested extension objects alone. Derived deserialization rejects duplicate hierarchy keys. A mixed layout returns the existing fixed invalid-data error across preview, review and planning.

## Limits

The owner's shell controls redirection. The command cannot protect shell history, system copies or memory after use. Counts may themselves be sensitive. Synthetic fixtures establish no guarantee of compatibility with a real export. Transfer, credential usability and source retirement remain outside this change.
