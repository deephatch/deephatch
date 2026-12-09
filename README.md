# DeepHatch

DeepHatch is a planned keyboard-first desktop password manager for Windows, macOS, and Linux (GNOME). Bitwarden Cloud and Vaultwarden are separate compatibility targets, not claims of current support.

## Current status

Development only. There is no installable app, sign-in, or vault support yet. Do not use real credentials, vault data, or `.1pux` exports with this checkout. SSH agent, OS passkey-provider integration, and local `dhc` IPC are not enabled.

The [desktop architecture](docs/deephatch_cross_platform_desktop_client_architecture.md) is the source of truth. Its hardening and release criteria are not yet met.

## Verify this checkout

From the repository root with Git and Python 3.9 or newer (`python3` if your system does not provide `python`):

```sh
python -B -m unittest discover -s tests -p 'test_*.py' -v
```

The tests verify that the architecture matches the supplied file and that repository-relative README links work. Record each change and its test evidence in a GitHub issue, and reference that issue in every commit.
