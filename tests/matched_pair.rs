use deephatch_core::matched_pair::{
    Assessment::{Blocked, SyntheticV1Match},
    Block, Checks, Evidence, Operation, Pair, Protocol, Server, assess,
};

const PAIR: Pair = Pair {
    client_build: [1; 32],
    server_build: [2; 32],
    server: Server::TemporaryVaultwardenFork,
    protocol: Protocol::V1,
};
const BODY: Operation = Operation::PersonalSecureNoteBody;
const CURRENT: u64 = 9;

fn evidence() -> Evidence {
    Evidence {
        observed: PAIR,
        generation: CURRENT,
        checks: Checks {
            exact_revision: true,
            all_writers: true,
            key_rotation: true,
            related_changes: true,
        },
    }
}

#[test]
fn only_the_explicit_synthetic_pair_matches() {
    assert_eq!(
        assess(Some(PAIR), CURRENT, Some(evidence()), BODY),
        SyntheticV1Match
    );
    assert_eq!(
        assess(None, CURRENT, Some(evidence()), BODY),
        Blocked(Block::Missing)
    );
    assert_eq!(
        assess(Some(PAIR), CURRENT, None, BODY),
        Blocked(Block::Missing)
    );
}

#[test]
fn equal_unsupported_pairs_are_still_blocked() {
    for pair in [
        Pair {
            client_build: [0; 32],
            ..PAIR
        },
        Pair {
            server_build: [0; 32],
            ..PAIR
        },
        Pair {
            server: Server::Unknown,
            ..PAIR
        },
        Pair {
            server: Server::UpstreamVaultwarden,
            ..PAIR
        },
        Pair {
            server: Server::Bitwarden,
            ..PAIR
        },
        Pair {
            protocol: Protocol::Unknown,
            ..PAIR
        },
        Pair {
            protocol: Protocol::V2Reserved,
            ..PAIR
        },
    ] {
        let observation = Evidence {
            observed: pair,
            ..evidence()
        };
        assert_eq!(
            assess(Some(pair), CURRENT, Some(observation), BODY),
            Blocked(Block::UnsupportedPair)
        );
    }
}

#[test]
fn changing_either_artifact_or_protocol_never_negotiates_a_fallback() {
    for other in [
        Pair {
            client_build: [3; 32],
            ..PAIR
        },
        Pair {
            server_build: [4; 32],
            ..PAIR
        },
        Pair {
            server: Server::UpstreamVaultwarden,
            ..PAIR
        },
        Pair {
            protocol: Protocol::V2Reserved,
            ..PAIR
        },
        Pair {
            protocol: Protocol::Unknown,
            ..PAIR
        },
    ] {
        let changed = Evidence {
            observed: other,
            ..evidence()
        };
        assert_eq!(
            assess(Some(PAIR), CURRENT, Some(changed), BODY),
            Blocked(Block::Mismatch)
        );
        assert_eq!(
            assess(Some(other), CURRENT, Some(evidence()), BODY),
            Blocked(Block::Mismatch)
        );
    }
}

#[test]
fn restoring_the_same_builds_after_rollback_requires_fresh_evidence() {
    for (now, seen) in [
        (0, 0),
        (CURRENT, 0),
        (CURRENT, CURRENT + 1),
        (CURRENT + 2, CURRENT),
    ] {
        let old = Evidence {
            generation: seen,
            ..evidence()
        };
        assert_eq!(
            assess(Some(PAIR), now, Some(old), BODY),
            Blocked(Block::Stale)
        );
    }
}

#[test]
fn every_consistency_check_is_required_even_for_body_only_edits() {
    let all = evidence().checks;
    for checks in [
        Checks::default(),
        Checks {
            exact_revision: false,
            ..all
        },
        Checks {
            all_writers: false,
            ..all
        },
        Checks {
            key_rotation: false,
            ..all
        },
        Checks {
            related_changes: false,
            ..all
        },
    ] {
        let incomplete = Evidence {
            checks,
            ..evidence()
        };
        assert_eq!(
            assess(Some(PAIR), CURRENT, Some(incomplete), BODY),
            Blocked(Block::IncompleteChecks)
        );
    }
}

#[test]
fn compatibility_does_not_extend_to_other_operations() {
    for operation in [
        Operation::Create,
        Operation::FullItem,
        Operation::SharedNote,
        Operation::KeyRotation,
        Operation::RelatedChanges,
        Operation::Other,
    ] {
        assert_eq!(
            assess(Some(PAIR), CURRENT, Some(evidence()), operation),
            Blocked(Block::UnsupportedOperation)
        );
    }
}
