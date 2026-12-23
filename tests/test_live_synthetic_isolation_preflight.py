"""Exercise the prospective isolation contract without a Docker daemon or client."""

from dataclasses import replace
import json
from pathlib import Path
import unittest

from dev.vaultwarden.isolation_preflight import (
    ClientEvidence,
    DockerEvidence,
    IsolationFailure,
    Resource,
    StateEvidence,
    Target,
    check_preflight,
)


ROOT = Path(__file__).resolve().parents[1]
PROJECT = "deephatch-vaultwarden-multi"
STANDING = "deephatch-vaultwarden-fixture"
TARGET = Target("desktop-linux", "unix:///home/synthetic/.docker/run/docker.sock",
                "/home/synthetic/.local/state/deephatch")
STATE_ROOT = TARGET.state_parent + "/vaultwarden-multi"
ANCESTORS = (
    "/", "/home", "/home/synthetic", "/home/synthetic/.local",
    "/home/synthetic/.local/state", TARGET.state_parent,
)
ORIGIN = "https://127.0.0.1:18281"
PROJECT_LABEL = "com.docker.compose.project"


def effective_config():
    path = ROOT / "dev" / "vaultwarden" / "compose.json"
    config = json.loads(path.read_text(encoding="utf-8"))
    config["name"] = PROJECT
    service = config["services"]["vaultwarden"]
    service["ports"][0]["published"] = "18281"
    service["environment"]["DOMAIN"] = ORIGIN
    for kind in ("networks", "volumes"):
        for key, resource in config[kind].items():
            resource["name"] = f"{PROJECT}_{key}"
    return config


def compose_resource(kind, name, key, project=PROJECT, *, external=False):
    return Resource(kind, name, {
        PROJECT_LABEL: project,
        f"com.docker.compose.{kind if kind != 'container' else 'service'}": key,
    }, external=external, foreign_consumers=False)


def project_resources():
    return (
        compose_resource("container", PROJECT + "-vaultwarden-1", "vaultwarden"),
        compose_resource("network", PROJECT + "_fixture", "fixture"),
        compose_resource("volume", PROJECT + "_vault-data", "vault-data"),
        compose_resource("volume", PROJECT + "_tls", "tls"),
    )


class FakeDocker:
    def snapshot(self, **changes):
        return replace(DockerEvidence(
            context=TARGET.context, endpoint=TARGET.endpoint, local_daemon=True,
            effective_config=effective_config(), inventory_complete=True,
            port_origin=ORIGIN, port_available=True,
            projects=(STANDING,),
            resources=(compose_resource("volume", STANDING + "_vault-data", "vault-data", STANDING),),
            inherits_environment=False, environment={},
        ), **changes)


class FakeClient:
    def plan(self, **changes):
        return replace(ClientEvidence(
            origin=ORIGIN, ca_path=STATE_ROOT + "/tls/ca.crt", verify_tls=True,
            follow_redirects=False, use_proxy=False, inherits_environment=False, environment={},
        ), **changes)


class IsolationPreflightTests(unittest.TestCase):
    def setUp(self):
        self.docker = FakeDocker()
        self.client = FakeClient()
        self.fresh = StateEvidence(
            path=STATE_ROOT, resolved_path=STATE_ROOT, trusted_ancestors=ANCESTORS,
            exists=False, is_directory=False, private_owner_verified=False,
        )
        self.reset_state = replace(
            self.fresh, exists=True, is_directory=True, private_owner_verified=True
        )

    def check(self, *, docker=None, client=None, state=None, reset_project=None, target=TARGET):
        return check_preflight(
            target, self.docker.snapshot() if docker is None else docker,
            self.client.plan() if client is None else client,
            self.fresh if state is None else state, reset_project=reset_project,
        )

    def test_accepts_only_synthetic_evidence_for_a_fresh_isolated_project(self):
        self.assertIsNone(self.check())

    def test_project_or_resource_collision_rejects_a_fresh_start(self):
        for docker in (
            self.docker.snapshot(projects=(STANDING, PROJECT)),
            self.docker.snapshot(resources=project_resources()),
        ):
            self.assertIs(self.check(docker=docker), IsolationFailure.PROJECT_COLLISION)

    def test_occupied_or_unverified_port_rejects_a_fresh_start(self):
        for fields in (
            {"port_available": False}, {"port_available": None}, {"port_available": 1},
            {"port_origin": "https://127.0.0.1:18280"},
        ):
            docker = self.docker.snapshot(**fields)
            self.assertIs(self.check(docker=docker), IsolationFailure.PORT_COLLISION)

    def test_requires_complete_inventory_on_the_expected_local_context(self):
        for fields in (
            {"context": "other-local"}, {"endpoint": "ssh://foreign.example"},
            {"local_daemon": None},
        ):
            self.assertIs(
                self.check(docker=self.docker.snapshot(**fields)),
                IsolationFailure.CONTEXT_MISMATCH,
            )
        self.assertIs(
            self.check(target=replace(TARGET, endpoint="tcp://127.0.0.1:2375"),
                       docker=self.docker.snapshot(endpoint="tcp://127.0.0.1:2375")),
            IsolationFailure.CONTEXT_MISMATCH,
        )
        self.assertIs(
            self.check(docker=self.docker.snapshot(inventory_complete=False)),
            IsolationFailure.RESOURCE_OWNERSHIP,
        )

    def test_shared_external_and_bind_volumes_reject_the_effective_configuration(self):
        for mutation in (
            lambda config: config["volumes"]["vault-data"].update(name=f"{STANDING}_vault-data"),
            lambda config: config["volumes"]["tls"].update(external=True),
            lambda config: config["volumes"]["tls"].update(driver_opts={"device": "/host"}),
            lambda config: config["services"]["vaultwarden"]["volumes"][0].update(
                type="bind", source="/host/data"
            ),
        ):
            config = effective_config()
            mutation(config)
            self.assertIs(
                self.check(docker=self.docker.snapshot(effective_config=config)),
                IsolationFailure.CONFIG_DRIFT,
            )

    def test_rejects_inherited_invocation_and_unreviewed_environment(self):
        for options in (
            {"inherits_environment": True},
            {"environment": {"DOCKER_HOST": "synthetic"}},
            {"environment": {"HTTPS_PROXY": "synthetic"}},
            {"environment": {"BW_SESSION": "synthetic"}},
        ):
            self.assertIs(self.check(docker=self.docker.snapshot(**options)),
                          IsolationFailure.INHERITED_ENVIRONMENT)
            self.assertIs(self.check(client=self.client.plan(**options)),
                          IsolationFailure.INHERITED_ENVIRONMENT)
        config = effective_config()
        config["services"]["vaultwarden"]["environment"]["ADMIN_TOKEN"] = "synthetic"
        self.assertIs(
            self.check(docker=self.docker.snapshot(effective_config=config)),
            IsolationFailure.CONFIG_DRIFT,
        )

    def test_rejects_effective_config_drift(self):
        for mutation in (
            lambda config: config.update(name=STANDING),
            lambda config: config["networks"]["fixture"].update(external=True),
            lambda config: config["services"]["vaultwarden"]["ports"][0].update(
                host_ip="0.0.0.0"
            ),
            lambda config: config["services"]["vaultwarden"].update(read_only=1),
            lambda config: config["services"]["vaultwarden"].update(cap_drop=[]),
            lambda config: config["services"]["vaultwarden"].update(security_opt=[]),
            lambda config: config["services"]["vaultwarden"].update(image="unqualified"),
            lambda config: config["services"]["vaultwarden"].update(env_file=[".env"]),
            lambda config: config["services"]["vaultwarden"]["environment"].update(
                SIGNUPS_ALLOWED="true"
            ),
            lambda config: config["services"]["vaultwarden"]["healthcheck"]["test"].append(
                "--insecure"
            ),
        ):
            config = effective_config()
            mutation(config)
            self.assertIs(
                self.check(docker=self.docker.snapshot(effective_config=config)),
                IsolationFailure.CONFIG_DRIFT,
            )

    def test_requires_exact_client_origin_and_dedicated_trust(self):
        for fields in (
            {"origin": "https://127.0.0.1:18280"}, {"origin": ORIGIN + "/"},
            {"ca_path": TARGET.state_parent + "/vaultwarden/tls/ca.crt"},
            {"verify_tls": False}, {"follow_redirects": True}, {"use_proxy": True},
        ):
            self.assertIs(self.check(client=self.client.plan(**fields)),
                          IsolationFailure.CLIENT_BOUNDARY)

    def test_named_reset_projection_accepts_only_project_owned_resources(self):
        docker = self.docker.snapshot(projects=(STANDING, PROJECT), resources=project_resources(),
                                      port_available=False)
        self.assertIsNone(self.check(docker=docker, state=self.reset_state, reset_project=PROJECT))
        self.assertIs(self.check(docker=docker, state=self.reset_state, reset_project=STANDING),
                      IsolationFailure.RESET_TARGET)

    def test_reset_rejects_a_port_observation_for_the_standing_fixture(self):
        docker = self.docker.snapshot(
            projects=(STANDING, PROJECT), resources=project_resources(),
            port_origin="https://127.0.0.1:18280", port_available=None,
        )
        self.assertIs(
            self.check(docker=docker, state=self.reset_state, reset_project=PROJECT),
            IsolationFailure.PORT_COLLISION,
        )

    def test_reset_rejects_duplicate_target_project_records(self):
        docker = self.docker.snapshot(
            projects=(STANDING, PROJECT, PROJECT), resources=project_resources(),
            port_available=False,
        )
        self.assertIs(
            self.check(docker=docker, state=self.reset_state, reset_project=PROJECT),
            IsolationFailure.RESOURCE_OWNERSHIP,
        )

    def test_reset_accepts_verified_state_only_cleanup(self):
        docker = self.docker.snapshot(port_available=None)
        self.assertIsNone(self.check(docker=docker, state=self.reset_state, reset_project=PROJECT))

    def test_reset_refuses_wrong_resource_labels_duplicates_and_unexpected_names(self):
        allowed = project_resources()
        for inventory in (
            (replace(allowed[0], labels={}),),
            (replace(allowed[1], labels={PROJECT_LABEL: STANDING}),),
            (replace(allowed[2], labels={PROJECT_LABEL: PROJECT, "com.docker.compose.volume": "tls"}),),
            (replace(allowed[3], external=True),),
            (replace(allowed[3], foreign_consumers=True),),
            (replace(allowed[0], name=PROJECT + "-unexpected"),),
            (replace(allowed[0], name="renamed-foreign-resource"),),
            allowed + (allowed[0],),
        ):
            docker = self.docker.snapshot(resources=inventory)
            self.assertIs(self.check(docker=docker, state=self.reset_state, reset_project=PROJECT),
                          IsolationFailure.RESOURCE_OWNERSHIP)

    def test_reset_refuses_foreign_or_ambiguous_state_paths(self):
        for state in (
            replace(self.reset_state, path=TARGET.state_parent + "/vaultwarden"),
            replace(self.reset_state, path=TARGET.state_parent + "/elsewhere/../vaultwarden-multi"),
            replace(self.reset_state, path=STATE_ROOT + "/"),
            replace(self.reset_state, resolved_path="/home/synthetic/outside"),
            replace(self.reset_state, trusted_ancestors=ANCESTORS[:-1]),
            replace(self.reset_state, trusted_ancestors=ANCESTORS + ("/unexpected",)),
            replace(self.reset_state, private_owner_verified=False),
            replace(self.reset_state, exists=False),
            replace(self.reset_state, is_directory=False),
        ):
            self.assertIs(self.check(state=state, reset_project=PROJECT), IsolationFailure.STATE_PATH)

    def test_fresh_mode_rejects_existing_state_even_when_private(self):
        self.assertIs(self.check(state=self.reset_state), IsolationFailure.STATE_PATH)
