"""Run the real WebView smoke binary and require the runtime assertions."""

import queue
import subprocess
import sys
from threading import Thread
from time import monotonic


def run(binary):
    with subprocess.Popen([binary], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True) as child:
        lines = queue.Queue()

        def forward():
            assert child.stdout is not None
            for line in child.stdout:
                lines.put(line.rstrip())
            lines.put(None)

        Thread(target=forward, daemon=True).start()
        deadline = monotonic() + 30
        try:
            while True:
                line = lines.get(timeout=max(0, deadline - monotonic()))
                if line is None:
                    raise SystemExit("Preview exited before the WebView checks passed.")
                print(line, flush=True)
                if line == "DeepHatch smoke: packaged UI locked, unknown IPC rejected, external navigation denied":
                    return
        except queue.Empty:
            raise SystemExit("Timed out waiting for the native WebView smoke checks.") from None
        finally:
            if child.poll() is None:
                child.terminate()
                try:
                    child.wait(timeout=4)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("Usage: python3 tests/run_desktop_smoke.py <shell-smoke binary>")
    run(sys.argv[1])
