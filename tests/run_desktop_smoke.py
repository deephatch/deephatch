"""Build the exact shell-smoke binary and require its native WebView assertions."""

import argparse
import json
from pathlib import Path
import queue
import subprocess
from threading import Thread
from time import monotonic


MANIFEST = Path(__file__).resolve().parents[1] / "src-tauri" / "Cargo.toml"
BINARY = "deephatch-desktop"


def smoke_executable(output, manifest, *, binary=BINARY, feature="shell-smoke"):
    candidates = []
    for line in output.splitlines():
        if not line.strip():
            continue
        try:
            message = json.loads(line)
        except ValueError:
            raise SystemExit("Cargo emitted invalid JSON while reporting the smoke build.") from None
        if not isinstance(message, dict) or message.get("reason") != "compiler-artifact":
            continue
        target = message.get("target")
        features = message.get("features")
        source = message.get("manifest_path")
        filename = message.get("executable")
        if (
            isinstance(target, dict)
            and target.get("name") == binary
            and target.get("kind") == ["bin"]
            and isinstance(features, list)
            and feature in features
            and isinstance(source, str)
            and Path(source).resolve() == manifest
            and isinstance(filename, str)
        ):
            candidates.append(Path(filename))
    if len(candidates) != 1 or not candidates[0].is_absolute() or not candidates[0].is_file():
        raise SystemExit(f"Cargo did not report one usable DeepHatch {feature} executable.")
    return candidates[0]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--offline", action="store_true", help="use only cached Cargo dependencies")
    args = parser.parse_args(argv)
    cmd = [
        "cargo", "build", "--manifest-path", str(MANIFEST), "--locked",
        "--features", "shell-smoke", "--bin", BINARY, "--message-format=json-render-diagnostics",
    ]
    if args.offline:
        cmd.append("--offline")
    try:
        result = subprocess.run(cmd, stdout=subprocess.PIPE, encoding="utf-8", check=True)
    except subprocess.CalledProcessError as error:
        raise SystemExit(f"Cargo failed to build the desktop smoke binary (exit {error.returncode}).") from None
    except FileNotFoundError:
        raise SystemExit("Cargo was not found; install the desktop Rust toolchain first.") from None
    run(smoke_executable(result.stdout, MANIFEST))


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
    main()
