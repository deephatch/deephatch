use deephatch_core::{
    matched_pair::{Checks, Evidence, Pair, Protocol, Server},
    note_editor::{Editor, Selection},
};

pub const PAIR: Pair = Pair {
    client_build: [1; 32],
    server_build: [2; 32],
    server: Server::TemporaryVaultwardenFork,
    protocol: Protocol::V1,
};

pub fn evidence(generation: u64) -> Evidence {
    Evidence {
        observed: PAIR,
        generation,
        checks: Checks {
            exact_revision: true,
            all_writers: true,
            key_rotation: true,
            related_changes: true,
        },
    }
}

pub fn qualify(e: &mut Editor, s: Selection<'_>) {
    let generation = e.request_qualification(s, PAIR).unwrap();
    assert!(e.qualify_synthetic(s, evidence(generation)));
}
