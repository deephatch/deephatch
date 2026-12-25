## Timing boundaries

Retain the [Quick Access IPC measurement](../quick-access/design.md) with 100, one and zero rows. Wait for its lock notification before invoking the ordinary unlock control. Only the benchmark builds a 10,000-item collection. Limit its initial empty browse to 32 summaries before populating visible selection IDs. All indexed searches still cover the full collection, and the ordinary renderer keeps its 32-row validation bound.

In the second session, dispatch a local input event for each query. Check that the previous result count and rows clear before accepting another result. Use the first animation frame that reports the expected count. Read the first row’s layout bounds or those of the visible no-match message, then stop timing. Check the count, first ID, geometry and keyboard focus. Send document-local Down and Up events for hits and Down alone for misses. Require focus to end in search every time.

Each of the six cases discards 20 warmups and reports the 190th ordered duration of 200 measurements. Return only the six integer microsecond values, each bounded by the 60-second process deadline. Finish with Escape, wait for lock notification and cleared DOM, then check native session and permit removal.

## Interpretation

The frame interval, machine load and WebView scheduling affect these measurements. They exclude typing, startup, indexing and subsequent keyboard checks. The [architecture target](../../../docs/deephatch_cross_platform_desktop_client_architecture.md) applies only to IPC. This test cannot establish physical display presentation, hardware shortcut delivery, or clipboard safety.

## Native verification

An early run failed at startup without document focus. The benchmark now requests initial native window focus before WebView focus and requires 300 ms of continuous readiness within the original five-second startup budget. Diagnostics use fixed labels. Run one desktop smoke at a time on an unlocked foreground desktop. Other local development apps were closed during the reruns. The exact cause of the focus contention was not isolated.

Three consecutive runs of the revised harness passed keyboard focus, layout and final lock checks. See the [reference configuration and observations](../../../README.md#native-search-observations).

An independent follow-up run of tree `dd88bd9` failed during the wait for rendered results. Its single diagnostic could represent lost focus, visibility, lock, an invalid reply or timeout. It did not identify a specific cause. A separate timing defect allowed the first frame to arrive late before the timeout began, and allowed ready results to bypass the elapsed-time check.

The corrected four-second budget starts at input dispatch. A timer covers a stalled frame loop. Each animation frame checks foreground focus, session state, the deadline, search errors and result count. The final layout read must also finish inside the budget. The first fault ends the run without a retry or partial report. Chromium tests inject an overdue first frame, a stalled reply, rejection, an incorrect count, lock and focus loss. The diagnostic changes cannot retroactively attribute the failed run to one of those faults.
