//! The ordinary client has no write path. Only this gated test owns this driver.
use super::*;
use deephatch_core::{
    SessionGate, SessionPermit,
    note_editor::{Attempt, Editor, Selection, Snapshot},
};

#[path = "../../tests/support/note_qualification.rs"]
mod qualification;

const DRAFT: &str = "Different synthetic draft\n東京 🐣";
const NEXT: &str = "2025-01-02T03:04:06.456Z";

// Represent two separately fetched responses. The fixed fixture has exactly
// two records with identical titles. A duplicate cannot replace either one.
struct Observation {
    detail: Vec<u8>,
    inventory: Vec<Vec<u8>>,
}

fn observe(selected: &Value, neighbor: &Value) -> Observation {
    Observation {
        detail: serde_json::to_vec(selected).unwrap(),
        inventory: vec![
            serde_json::to_vec(neighbor).unwrap(),
            serde_json::to_vec(selected).unwrap(),
        ],
    }
}

#[derive(Clone)]
struct Baseline {
    neighbor: Vec<u8>,
    wire: Value,
    opened: CipherView,
}

impl Baseline {
    fn synthetic(ctx: &mut KeyStoreContext<KeySlotIds>, key: SymmetricKeySlotId) -> Option<Self> {
        let bytes = seal(fixture(), ctx, key)?;
        let opened = checked_open(&bytes, &fixture(), ctx, key)?;
        let wire = serde_json::from_slice(&bytes).ok()?;
        let mut other = fixture();
        other.id =
            Some(serde_json::from_value(json!("00000000-0000-4000-8000-000000000003")).ok()?);
        let neighbor = seal(other.clone(), ctx, key)?;
        checked_open(&neighbor, &other, ctx, key)?;
        Some(Self {
            wire,
            opened,
            neighbor,
        })
    }

    fn snapshot(&self) -> Option<Snapshot<'_>> {
        Some(Snapshot {
            id: self.wire["id"].as_str()?,
            revision: self.wire["revisionDate"].as_str()?,
            body: self.opened.notes.as_deref()?,
            // checked_open required the complete supported personal fixture.
            personal_secure_note: true,
        })
    }

    fn verify_read(
        &self,
        observation: Observation,
        acknowledged: Option<&str>,
        ctx: &mut KeyStoreContext<KeySlotIds>,
        key: SymmetricKeySlotId,
    ) -> Option<Self> {
        let Observation { detail, inventory } = observation;
        let [a, b] = inventory.as_slice() else {
            return None;
        };
        if detail.len() > 8192
            || detail == self.neighbor
            || !((a == &detail && b == &self.neighbor) || (b == &detail && a == &self.neighbor))
        {
            return None;
        }
        // Only revision-only drift is a supported conflict in this fixture.
        // Compare ciphertext too, including every unrelated field and key.
        let wire: Value = serde_json::from_slice(&detail).ok()?;
        let revision = wire.get("revisionDate")?.as_str()?;
        if acknowledged.is_some_and(|ack| ack != revision) {
            return None;
        }
        let mut expected = self.clone();
        expected.wire["revisionDate"] = json!(revision);
        if wire != expected.wire {
            return None;
        }
        expected.opened.revision_date = revision.parse().ok()?;
        expected.opened = checked_open(&detail, &expected.opened, ctx, key)?;
        Some(expected)
    }

    fn prepare(
        &self,
        editor: &mut Editor,
        selection: Selection<'_>,
        fresh: Observation,
        ctx: &mut KeyStoreContext<KeySlotIds>,
        key: SymmetricKeySlotId,
    ) -> Option<Proposal> {
        editor.draft(selection)?;
        let Some(observed) = self.verify_read(fresh, None, ctx, key) else {
            editor.revoke();
            return None;
        };
        let request = editor.dispatch(selection, observed.snapshot()?)?;
        let mut expected = self.opened.clone();
        expected.notes = Some(request.body.to_owned());
        let id = request.id.to_owned();
        let revision = request.expected_revision.to_owned();
        let attempt = request.attempt;
        let mut build = || {
            // Legacy seal can randomize unrelated fields. Carry only its
            // encrypted body into the exact original item and reopen it.
            let sealed = seal(expected.clone(), ctx, key)?;
            let encrypted: Value = serde_json::from_slice(&sealed).ok()?;
            let mut wire = self.wire.clone();
            let notes = encrypted.get("notes")?.as_str()?;
            wire["notes"] = json!(notes);
            checked_open(&serde_json::to_vec(&wire).ok()?, &expected, ctx, key)?;
            Some(wire)
        };
        let Some(wire) = build().filter(|_| editor.draft(selection).is_some()) else {
            editor.unknown(attempt);
            return None;
        };
        Some(Proposal {
            id,
            revision,
            attempt,
            expected: Self {
                neighbor: self.neighbor.clone(),
                wire,
                opened: expected,
            },
        })
    }
}

struct Proposal {
    id: String,
    revision: String,
    attempt: Attempt,
    expected: Baseline,
}

impl Proposal {
    fn confirm(
        self,
        editor: &mut Editor,
        selection: Selection<'_>,
        revision: &str,
        read: impl FnOnce() -> Option<Observation>,
        ctx: &mut KeyStoreContext<KeySlotIds>,
        key: SymmetricKeySlotId,
    ) -> bool {
        let Some(check) = editor.acknowledge(selection, self.attempt, revision) else {
            return false;
        };
        // Gate decryption again after the caller returns both fresh reads.
        let verified = read().and_then(|observation| {
            editor.draft(selection)?;
            self.expected
                .verify_read(observation, Some(revision), ctx, key)
        });
        let Some(snapshot) = verified.as_ref().and_then(Baseline::snapshot) else {
            editor.revoke();
            return false;
        };
        editor.verify(selection, check, snapshot)
    }
}

fn start<'a>(base: &'a Baseline, permit: &'a SessionPermit) -> (Editor, Selection<'a>) {
    let snapshot = base.snapshot().expect("supported fixture");
    let selection = Selection {
        session: permit,
        generation: 1,
        id: snapshot.id,
    };
    let mut editor = Editor::default();
    assert!(editor.begin(selection, snapshot));
    qualification::qualify(&mut editor, selection);
    assert!(editor.change(selection, DRAFT));
    (editor, selection)
}

fn unlocked() -> (SessionGate<()>, SessionPermit) {
    let mut gate = SessionGate::new();
    let unlock = gate.begin_unlock().unwrap();
    assert!(gate.finish_unlock(unlock, Some(())));
    let permit = gate.permit().unwrap();
    (gate, permit)
}

#[test]
fn independent_read_checks_complete_cipher_before_editor_success() {
    let store = KeyStore::<KeySlotIds>::default();
    let mut ctx = store.context();
    let key = ctx.generate_symmetric_key();
    let base = Baseline::synthetic(&mut ctx, key).unwrap();
    let neighbor: Value = serde_json::from_slice(&base.neighbor).unwrap();
    // These unrelated changes are still readable, so plain decryption
    // success (or comparing the selected body alone) would not catch them.
    let second = seal(base.opened.clone(), &mut ctx, key).unwrap();
    let alternate: Value = serde_json::from_slice(&second).unwrap();
    let mut changed_neighbor = neighbor.clone();
    changed_neighbor["favorite"] = json!(false);
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Read {
        Unchanged,
        Missing,
        Favorite,
        Revision,
        WrongBody,
        Extension,
        WrongId,
        Lock,
        ReencryptedTitle,
        ChangedNeighbor,
        MissingNeighbor,
        DuplicatedTarget,
        Disagreement,
    }
    for fault in [
        Read::Unchanged,
        Read::Missing,
        Read::Favorite,
        Read::Revision,
        Read::WrongBody,
        Read::Extension,
        Read::WrongId,
        Read::Lock,
        Read::ReencryptedTitle,
        Read::ChangedNeighbor,
        Read::MissingNeighbor,
        Read::DuplicatedTarget,
        Read::Disagreement,
    ] {
        let (mut gate, permit) = unlocked();
        let (mut editor, selection) = start(&base, &permit);
        // Separate synthetic storage accepts an exact-revision body update.
        let mut stored = base.wire.clone();
        let fresh = observe(&stored, &neighbor);
        let proposal = base
            .prepare(&mut editor, selection, fresh, &mut ctx, key)
            .unwrap();
        assert!(editor.unresolved());
        assert!(stored["id"] == proposal.id && stored["revisionDate"] == proposal.revision);
        stored["notes"] = proposal.expected.wire["notes"].clone();
        stored["revisionDate"] = json!(NEXT);
        assert!(stored["notes"] != base.wire["notes"]);

        let read = || {
            match fault {
                Read::Unchanged => {}
                Read::Missing => return None,
                Read::Favorite => stored["favorite"] = json!(false),
                Read::Revision => stored["revisionDate"] = base.wire["revisionDate"].clone(),
                Read::WrongBody => stored["notes"] = base.wire["notes"].clone(),
                Read::Extension => stored["fields"][0]["extra"] = json!(true),
                Read::WrongId => stored["id"] = base.wire["folderId"].clone(),
                Read::Lock => gate.lock(),
                Read::ReencryptedTitle => stored["name"] = alternate["name"].clone(),
                Read::ChangedNeighbor
                | Read::MissingNeighbor
                | Read::DuplicatedTarget
                | Read::Disagreement => {}
            }
            let mut fresh = observe(&stored, &neighbor);
            match fault {
                Read::ChangedNeighbor => {
                    fresh.inventory[0] = serde_json::to_vec(&changed_neighbor).ok()?
                }
                Read::MissingNeighbor => {
                    fresh.inventory.remove(0);
                }
                Read::DuplicatedTarget => fresh.inventory[0] = fresh.detail.clone(),
                Read::Disagreement => fresh.inventory[1] = serde_json::to_vec(&base.wire).unwrap(),
                _ => fresh.inventory.reverse(),
            }
            Some(fresh)
        };
        assert_eq!(
            proposal.confirm(&mut editor, selection, NEXT, read, &mut ctx, key),
            fault == Read::Unchanged
        );
        assert_eq!(editor.unresolved(), fault != Read::Unchanged);
        assert_eq!(editor.pending_case().is_some(), fault != Read::Unchanged);
        assert!(editor.draft(selection).is_none());
    }
}

#[test]
fn replacement_key_or_metadata_change_never_starts_a_save() {
    let store = KeyStore::<KeySlotIds>::default();
    let mut ctx = store.context();
    let key = ctx.generate_symmetric_key();
    let base = Baseline::synthetic(&mut ctx, key).unwrap();
    let neighbor: Value = serde_json::from_slice(&base.neighbor).unwrap();
    let replacement = seal(fixture(), &mut ctx, key).unwrap();
    assert!(checked_open(&replacement, &fixture(), &mut ctx, key).is_some());
    let replacement: Value = serde_json::from_slice(&replacement).unwrap();
    let mut changed = base.wire.clone();
    changed["reprompt"] = json!(0);
    let (mut gate, permit) = unlocked();
    let duplicate = observe(&base.wire, &base.wire);
    let mut changed_neighbor = neighbor.clone();
    changed_neighbor["favorite"] = json!(false);
    let mut split = observe(&base.wire, &neighbor);
    split.detail = serde_json::to_vec(&changed).unwrap();
    for fresh in [
        observe(&replacement, &neighbor),
        observe(&changed, &neighbor),
        duplicate,
        split,
        observe(&base.wire, &changed_neighbor),
    ] {
        let (mut editor, selection) = start(&base, &permit);
        assert!(
            base.prepare(&mut editor, selection, fresh, &mut ctx, key)
                .is_none()
        );
        assert!(!editor.unresolved() && editor.draft(selection).is_none());
    }
    let mut editor = Editor::default();
    let selection = Selection {
        session: &permit,
        id: base.snapshot().unwrap().id,
        generation: 1,
    };
    assert!(editor.begin(selection, base.snapshot().unwrap()));
    assert!(editor.change(selection, DRAFT));
    assert!(
        base.prepare(
            &mut editor,
            selection,
            observe(&base.wire, &neighbor),
            &mut ctx,
            key
        )
        .is_none()
    );
    assert!(!editor.unresolved() && editor.draft(selection).is_none());

    let (mut editor, selection) = start(&base, &permit);
    let mut later = base.wire.clone();
    later["revisionDate"] = json!(NEXT);

    assert!(
        base.prepare(
            &mut editor,
            selection,
            observe(&later, &neighbor),
            &mut ctx,
            key
        )
        .is_none()
    );
    assert!(!editor.unresolved() && editor.draft(selection) == Some(DRAFT));
    assert!(
        base.prepare(
            &mut editor,
            selection,
            observe(&base.wire, &neighbor),
            &mut ctx,
            key
        )
        .is_none()
    );
    let (mut editor, selection) = start(&base, &permit);
    gate.lock();
    assert!(
        base.prepare(
            &mut editor,
            selection,
            observe(&base.wire, &neighbor),
            &mut ctx,
            key
        )
        .is_none()
    );
    assert!(!editor.unresolved());
}
