# Tasks

## 1. Offline baseline

- [x] 1.1 Check the existing manifest contract and the standing fixture pin and isolation baseline with offline unit tests. Run `rtk proxy python3 -B -m unittest discover -s tests -p test_live_synthetic_provisioning_baseline.py -v` from the repository root.
- [x] 1.2 Before adding runtime configuration or provisioning code, write failing offline tests for project and port collision, shared or external volumes, inherited environment, effective config drift, resource ownership, and reset path rejection. Use fakes for Docker and client operations. Run `rtk proxy python3 -B -m unittest discover -s tests -p test_live_synthetic_isolation_preflight.py -v` from the repository root.
- [x] 1.3 Validate complete synthetic listings and independently selected details against the manifest. Verify generation-scoped IDs, exact content, fixed diagnostics, and equivalent fresh generations with fake reads. Run `rtk proxy python3 -B -m unittest discover -s tests -p test_live_synthetic_readback.py -v` from the repository root.

## 2. Implementation

- [ ] 2.1 Qualify and record the supported, version-pinned account setup and item import route under the fixture’s hardening defaults. Obtain explicit owner approval before implementing any proposed security relaxation or user-facing tradeoff.
- [ ] 2.2 Add the separate disposable Compose configuration, TLS staging, and synthetic credential handling. Verify that the effective configuration preserves hardening and rejects nonlocal contexts and ownership mismatches.
- [ ] 2.3 Implement opt-in manifest provisioning, connect the qualified live client to the read-back validator, and implement fixed diagnostics, guarded teardown, and project serialization. Test failure and retry at each lifecycle boundary, including a partially completed seed or reset.
- [x] 2.4 Keep the tooling outside app builds and default CI execution. Run the offline tests in CI without a Docker daemon or fixture credentials.

## 3. Live verification

- [ ] 3.1 Notify JT before starting the additional local service. Verify the context and disposable target, then run fresh provision, read-back, and a read-only repeat. Obtain explicit owner approval before destructive reset and fresh provision. Confirm digest, TLS, item counts, kind and content match, and ID-based duplicate-title selection. Compare logical fixture content across generations.
- [ ] 3.2 Check that the existing one-note smoke proof and its origin, TLS configuration, and resource definitions remain intact. Use read-only verification for any already-running standing fixture. Record sanitized results, qualified tool versions and platform, and limitations under issue #22. Document the fixture handoff to issue #23 without publishing credentials or item contents.

## 4. Repository tooling follow-up

- [x] 4.1 Add the developer-only SDK helper, dedicated Compose definition, bounded opt-in registration and read-back, ownership guards and serialized teardown.
- [x] 4.2 Exercise offline approval, configuration drift, restoration, read-only repetition, ID verification, consumer ownership, symlink and partial teardown tests in `tests/test_multi_provision.py`.
- [ ] 4.3 Qualify the checked-in workflow and updated SDK on a fresh disposable project, compare two generations after an authorized guarded reset and recheck standing fixture isolation. The earlier pilot remains separate evidence.
- [x] 4.4 Exercise the real TLS generator in a temporary home. Keep the CA serial file with the disposable signing material and verify that the three published files pass private state inspection.

## Verification boundary

At `a367632`, the [Ubuntu Foundation job](https://github.com/deephatch/deephatch/actions/runs/51721152157/job/159887883776) passed. Its [Python discovery step](../../../.github/workflows/verify.yml) includes the offline synthetic suites and [mocked provisioning tests](../../../tests/test_multi_provision.py). All 26 synthetic checks and 15 provisioning checks passed locally without Docker or vault credentials. The [seed helper](../../../dev/vaultwarden/seed/Cargo.toml) remains a separate developer build outside the desktop and default CI.

[Issue #22](https://github.com/deephatch/deephatch/issues/22) records the five-item pilot and repeat read with the earlier helper. Setup used two approved temporary registration windows. The [operator procedure](design.md#operator-procedure-for-the-disposable-development-project) explains why this leaves the original closed-registration requirement open. Offline tests cover configuration drift and partial teardown. They cannot establish effective runtime hardening, recovery at every boundary, fresh provisioning with the current helper, cross-generation equivalence or a post-reset standing-fixture check and handoff.
