"""Guard against accidental use on a developer machine."""

import os


def require(ok):
    if not ok:
        raise RuntimeError("Synthetic clipboard proof failed")


def check_runner(platform):
    expected = {
        "GITHUB_ACTIONS": "true",
        "GITHUB_REPOSITORY": "deephatch/deephatch",
        "DEEPHATCH_RUNNER_TYPE": "github-hosted",
        "RUNNER_OS": platform,
        "DEEPHATCH_CLIPBOARD_PROOF": "hosted-synthetic",
    }
    require(all(os.environ.get(key) == value for key, value in expected.items()))
