## Why

Issue #100 asks how to tell which rows were added in a sample batch, which were already handled and which still need attention. Showing only the first copy leaves the other outcomes unclear.

## What changes

Add a read-only summary of the latest confirmed sample import. Show counts and seven numbered outcomes with omission warnings. Clear stale results and explain how to check native history after an uncertain confirmation.

## Impact

The offline sample import and sample OTP windows share this view. The native import reply and commands stay unchanged. The feature adds no persistence, file access, live import, permissions or vault writes outside the temporary session.
