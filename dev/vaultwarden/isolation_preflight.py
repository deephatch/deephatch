"""Validate offline evidence for the proposed multi-item fixture boundary."""

from dataclasses import dataclass
from enum import Enum
import json
from pathlib import PurePosixPath
from typing import Optional


_PROJECT = "deephatch-vaultwarden-multi"
_ORIGIN = "https://127.0.0.1:18281"
_PROJECT_LABEL = "com.docker.compose.project"
_RESOURCE_LABELS = {
    ("container", f"{_PROJECT}-vaultwarden-1"): ("com.docker.compose.service", "vaultwarden"),
    ("network", f"{_PROJECT}_fixture"): ("com.docker.compose.network", "fixture"),
    ("volume", f"{_PROJECT}_vault-data"): ("com.docker.compose.volume", "vault-data"),
    ("volume", f"{_PROJECT}_tls"): ("com.docker.compose.volume", "tls"),
}

# Review the full synthetic effective-config snapshot. Unknown policy fields
# have no default meaning until a real Compose projection is qualified.
_EFFECTIVE_CONFIG = {
    "name": _PROJECT,
    "services": {
        "vaultwarden": {
            "image": "docker.io/vaultwarden/server:1.37.5@sha256:"
                     "4fe17f415f90087377d37c755e0ea3cf189dcc6794e49cdd2a9adbb4937d9e1f",
            "read_only": True,
            "cap_drop": ["ALL"],
            "security_opt": ["no-new-privileges:true"],
            "tmpfs": ["/tmp:rw,noexec,nosuid,nodev,size=32m"],
            "ports": [
                {"host_ip": "127.0.0.1", "published": "18281", "target": 8080, "protocol": "tcp"},
            ],
            "volumes": [
                {"type": "volume", "source": "vault-data", "target": "/data"},
                {"type": "volume", "source": "tls", "target": "/tls", "read_only": True,
                 "volume": {"nocopy": True}},
            ],
            "networks": ["fixture"],
            "environment": {
                "DOMAIN": _ORIGIN,
                "ROCKET_ADDRESS": "0.0.0.0",
                "ROCKET_PORT": "8080",
                "ROCKET_TLS": '{certs="/tls/server.crt",key="/tls/server.key"}',
                "SIGNUPS_ALLOWED": "false",
                "INVITATIONS_ALLOWED": "false",
                "PUSH_ENABLED": "false",
                "DISABLE_ICON_DOWNLOAD": "true",
                "LOG_LEVEL": "warn",
                "EXTENDED_LOGGING": "false",
            },
            "healthcheck": {
                "test": ["CMD", "curl", "--disable", "--fail", "--silent", "--show-error",
                         "--cacert", "/tls/ca.crt", "https://127.0.0.1:8080/alive"],
                "interval": "3s",
                "timeout": "2s",
                "retries": 10,
            },
        },
    },
    "networks": {"fixture": {"driver": "bridge", "name": f"{_PROJECT}_fixture"}},
    "volumes": {
        "vault-data": {"name": f"{_PROJECT}_vault-data"},
        "tls": {"name": f"{_PROJECT}_tls"},
    },
}
_EXPECTED_CONFIG = json.dumps(_EFFECTIVE_CONFIG, sort_keys=True, allow_nan=False)


class IsolationFailure(str, Enum):
    """Fixed failure categories. Observation content never enters diagnostics."""

    CONTEXT_MISMATCH = "context_mismatch"
    INHERITED_ENVIRONMENT = "inherited_environment"
    CONFIG_DRIFT = "effective_config_drift"
    PROJECT_COLLISION = "project_collision"
    PORT_COLLISION = "port_collision"
    RESOURCE_OWNERSHIP = "resource_ownership"
    CLIENT_BOUNDARY = "client_boundary"
    RESET_TARGET = "reset_target"
    STATE_PATH = "state_path"


@dataclass(frozen=True)
class Target:
    """Trusted operator pins, independent of discovered configuration."""

    context: str
    endpoint: str
    state_parent: str


@dataclass(frozen=True)
class Resource:
    kind: str
    name: str
    labels: dict[str, str]
    external: bool
    foreign_consumers: bool


@dataclass(frozen=True)
class DockerEvidence:
    context: str
    endpoint: str
    local_daemon: bool
    effective_config: dict
    inventory_complete: bool
    port_origin: str
    port_available: Optional[bool]
    projects: tuple[str, ...]
    resources: tuple[Resource, ...]
    inherits_environment: bool
    environment: dict[str, str]


@dataclass(frozen=True)
class ClientEvidence:
    origin: str
    ca_path: str
    verify_tls: bool
    follow_redirects: bool
    use_proxy: bool
    inherits_environment: bool
    environment: dict[str, str]


@dataclass(frozen=True)
class StateEvidence:
    path: str
    resolved_path: str
    # Every parent, confirmed as an actual directory under trusted ownership.
    trusted_ancestors: tuple[str, ...]
    exists: bool
    is_directory: bool
    private_owner_verified: bool


def check_preflight(
    target: Target, docker: DockerEvidence, client: ClientEvidence, state: StateEvidence,
    *, reset_project: Optional[str] = None,
) -> Optional[IsolationFailure]:
    """Check a synthetic snapshot. A clean result is evidence for tests only."""
    if reset_project is not None and reset_project != _PROJECT:
        return IsolationFailure.RESET_TARGET
    if (
        not target.context or docker.context != target.context or docker.endpoint != target.endpoint
        or not _local_socket(target.endpoint) or docker.local_daemon is not True
    ):
        return IsolationFailure.CONTEXT_MISMATCH
    if (
        docker.inherits_environment is not False or docker.environment != {}
        or client.inherits_environment is not False or client.environment != {}
    ):
        return IsolationFailure.INHERITED_ENVIRONMENT
    if not _matches_config(docker.effective_config):
        return IsolationFailure.CONFIG_DRIFT
    reset = reset_project is not None
    resource_failure = _check_resources(docker, reset)
    if resource_failure is not None:
        return resource_failure
    if docker.port_origin != _ORIGIN or (not reset and docker.port_available is not True):
        return IsolationFailure.PORT_COLLISION
    if not _absolute_path(target.state_parent):
        return IsolationFailure.STATE_PATH
    root = PurePosixPath(target.state_parent) / "vaultwarden-multi"
    if (
        state.path != str(root) or state.resolved_path != str(root)
        or state.trusted_ancestors != tuple(map(str, reversed(root.parents)))
        or state.exists is not reset or state.is_directory is not reset
        or (reset and state.private_owner_verified is not True)
    ):
        return IsolationFailure.STATE_PATH
    if (
        client.origin != _ORIGIN or client.ca_path != str(root / "tls" / "ca.crt")
        or client.verify_tls is not True or client.follow_redirects is not False
        or client.use_proxy is not False
    ):
        return IsolationFailure.CLIENT_BOUNDARY
    return None


def _absolute_path(value: str) -> bool:
    if not isinstance(value, str) or not value.startswith("/") or value.startswith("//"):
        return False
    path = PurePosixPath(value)
    return (
        str(path) == value and len(path.parts) > 1 and ".." not in path.parts
        and not any(ord(char) < 32 or char in "\x7f\\" for char in value)
    )


def _local_socket(endpoint: str) -> bool:
    return (
        isinstance(endpoint, str) and endpoint.startswith("unix://")
        and not any(char in endpoint for char in "?#%")
        and _absolute_path(endpoint[len("unix://"):])
    )


def _matches_config(config: dict) -> bool:
    try:
        # JSON preserves the boolean versus integer distinction relevant to
        # hardening options, unlike an ordinary Python dictionary comparison.
        return json.dumps(config, sort_keys=True, allow_nan=False) == _EXPECTED_CONFIG
    except (TypeError, ValueError, RecursionError):
        return False


def _check_resources(docker: DockerEvidence, reset: bool) -> Optional[IsolationFailure]:
    if (
        docker.inventory_complete is not True or not isinstance(docker.resources, tuple)
        or not isinstance(docker.projects, tuple)
        or any(not isinstance(project, str) for project in docker.projects)
    ):
        return IsolationFailure.RESOURCE_OWNERSHIP
    found = set()
    for resource in docker.resources:
        if (
            not isinstance(resource, Resource) or not isinstance(resource.name, str)
            or not isinstance(resource.kind, str) or not isinstance(resource.labels, dict)
        ):
            return IsolationFailure.RESOURCE_OWNERSHIP
        if (
            not resource.name.startswith((_PROJECT + "-", _PROJECT + "_"))
            and resource.name != _PROJECT
            and resource.labels.get(_PROJECT_LABEL) != _PROJECT
        ):
            continue
        if not reset:
            return IsolationFailure.PROJECT_COLLISION
        key = (resource.kind, resource.name)
        expected = _RESOURCE_LABELS.get(key)
        if (
            key in found or expected is None or resource.external is not False
            or resource.foreign_consumers is not False or resource.labels.get(_PROJECT_LABEL) != _PROJECT
            or resource.labels.get(expected[0]) != expected[1]
        ):
            return IsolationFailure.RESOURCE_OWNERSHIP
        found.add(key)
    target_records = docker.projects.count(_PROJECT)
    if target_records:
        if not reset:
            return IsolationFailure.PROJECT_COLLISION
        if target_records != 1 or not found:
            return IsolationFailure.RESOURCE_OWNERSHIP
    return None
