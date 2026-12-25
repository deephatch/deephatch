//! Offline compatibility model for the first proposed client/server pair.
//!
//! No approved builds ship here. The caller supplies independent policy and
//! observation inputs. Never derive approval or freshness from a server reply.
//! Even a synthetic match conveys no authority to read or write a vault.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Server {
    TemporaryVaultwardenFork,
    UpstreamVaultwarden,
    Bitwarden,
    Unknown,
}

/// Wire contract, independent of the client and server release numbers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    V1,
    V2Reserved,
    Unknown,
}

/// SHA-256 artifact identities. The server identity is for the server binary,
/// not the Bitwarden SDK linked into the client.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    pub client_build: [u8; 32],
    pub server_build: [u8; 32],
    pub server: Server,
    pub protocol: Protocol,
}

/// A missing or unverified property must remain false. These describe
/// independently reviewed guarantees, not self-reported capabilities.
#[derive(Clone, Copy, Default)]
pub struct Checks {
    /// Exact item revision, body and account revision in one transaction.
    pub exact_revision: bool,
    /// All writers honor the condition or refuse before changing state.
    pub all_writers: bool,
    /// Rotation cannot leave a mixture of old and new encryption.
    pub key_rotation: bool,
    /// Batches, links and attachment changes cannot partially apply.
    pub related_changes: bool,
}

#[derive(Clone, Copy)]
pub struct Evidence {
    pub observed: Pair,
    /// Nonzero generation assigned by the trusted test driver at observation.
    pub generation: u64,
    pub checks: Checks,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    PersonalSecureNoteBody,
    Create,
    FullItem,
    SharedNote,
    KeyRotation,
    RelatedChanges,
    Other,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Block {
    Missing,
    Stale,
    Mismatch,
    UnsupportedPair,
    IncompleteChecks,
    UnsupportedOperation,
}

/// Fixed diagnostics suitable for a future CLI. No permit or request is issued.
#[derive(Debug, PartialEq, Eq)]
pub enum Assessment {
    Blocked(Block),
    SyntheticV1Match,
}

/// Compare one explicitly selected pair. The driver must invalidate prior
/// observations on lock, target or policy change, upgrade and rollback, and
/// never reuse a generation. This pure function cannot establish freshness.
pub fn assess(
    approved: Option<Pair>,
    current_generation: u64,
    evidence: Option<Evidence>,
    operation: Operation,
) -> Assessment {
    use Assessment::Blocked;
    let (Some(pair), Some(observation)) = (approved, evidence) else {
        return Blocked(Block::Missing);
    };
    if current_generation == 0 || current_generation != observation.generation {
        return Blocked(Block::Stale);
    }
    if pair != observation.observed {
        return Blocked(Block::Mismatch);
    }
    if pair.server != Server::TemporaryVaultwardenFork
        || pair.protocol != Protocol::V1
        || pair.client_build == [0; 32]
        || pair.server_build == [0; 32]
    {
        return Blocked(Block::UnsupportedPair);
    }
    if operation != Operation::PersonalSecureNoteBody {
        return Blocked(Block::UnsupportedOperation);
    }
    let checks = observation.checks;
    if !(checks.exact_revision
        && checks.all_writers
        && checks.key_rotation
        && checks.related_changes)
    {
        return Blocked(Block::IncompleteChecks);
    }
    Assessment::SyntheticV1Match
}
