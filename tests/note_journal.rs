#![cfg(unix)]
#[path = "support/note_qualification.rs"]
mod fixture;
use deephatch_core::matched_pair::Server;
use deephatch_core::{SessionGate, note_editor::*};
use fixture::{PAIR, evidence, qualify};
use std::{
    env, fs,
    os::unix::fs::{DirBuilderExt, PermissionsExt, symlink},
    path::PathBuf,
    process::{self, Command},
    sync::RwLock,
};

// A child can briefly inherit another test's locked file before exec, even
// with close-on-exec. Keep process creation outside sibling journal lifetimes.
// Non-spawning cases still run concurrently and test real nonblocking locks.
static PROCESS_CREATION: RwLock<()> = RwLock::new(());

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = env::temp_dir().canonicalize().unwrap().join(format!(
            "note-journal-{}-{:?}",
            process::id(),
            std::thread::current().id()
        ));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> PathBuf {
        self.0.join("guard")
    }
    fn marker(&self) -> PathBuf {
        self.path().join("state")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
fn unlocked() -> SessionGate<()> {
    let mut gate = SessionGate::new();
    let a = gate.begin_unlock().unwrap();
    assert!(gate.finish_unlock(a, Some(())));
    gate
}
fn note<'a>(revision: &'a str, body: &'a str) -> Snapshot<'a> {
    Snapshot {
        id: "example",
        revision,
        body,
        personal_secure_note: true,
    }
}
fn send(e: &mut Editor, s: Selection<'_>) -> Attempt {
    assert!(e.begin(s, note("base", "old")));
    qualify(e, s);
    assert!(e.change(s, "changed"));
    e.dispatch(s, note("base", "old")).unwrap().attempt
}

#[test]
fn restart_boundary() {
    let g = unlocked();
    let p = g.permit().unwrap();
    let s = Selection {
        session: &p,
        id: "example",
        generation: 1,
    };
    if env::args().any(|arg| arg == "__journal_child") {
        let root = env::current_dir().unwrap();
        assert_eq!(
            root.parent().unwrap(),
            env::temp_dir().canonicalize().unwrap()
        );
        assert!(
            root.file_name()
                .unwrap()
                .as_encoded_bytes()
                .starts_with(b"note-journal-")
        );
        let path = root.join("guard");
        let mut e = Editor::reopen(&path).unwrap();
        if env::args().any(|arg| arg == "__expect_blocked") {
            assert!(e.unresolved() && !e.begin(s, note("base", "old")));
            process::exit(42);
        }
        let a = send(&mut e, s);
        assert!(fs::read(path.join("state")).unwrap() == b"P");
        if env::args().any(|arg| arg == "__success") {
            let check = e.acknowledge(s, a, "next").unwrap();
            assert!(e.verify(s, check, note("next", "changed")));
            process::exit(43);
        }
        process::exit(41);
    }
    let f = Fixture::new();
    drop(Editor::initialize(&f.path()).unwrap());
    let spawning = PROCESS_CREATION.write().unwrap();
    for (mode, code) in [
        ("__success", 43),
        ("__dispatch", 41),
        ("__expect_blocked", 42),
    ] {
        let status = Command::new(env::current_exe().unwrap())
            .current_dir(&f.0)
            .args([
                "--exact",
                "restart_boundary",
                "--skip",
                "__journal_child",
                "--skip",
                mode,
            ])
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(code));
    }
    drop(spawning);
    let mut e = Editor::reopen(&f.path()).unwrap();
    assert!(e.unresolved() && e.draft(s).is_none());
    let case = e.pending_case().unwrap();
    assert!(e.resolve(&p, &case, Resolution::CommitReconciled));
    assert!(e.dispatch(s, note("base", "old")).is_none());
    assert!(fs::read(f.marker()).unwrap() == b"I");
}

#[test]
fn repeated_reopen_requires_current_case_and_never_replays_save() {
    let _no_spawn = PROCESS_CREATION.read().unwrap();
    let f = Fixture::new();
    let g = unlocked();
    let p = g.permit().unwrap();
    let s = Selection {
        session: &p,
        id: "example",
        generation: 1,
    };
    let mut saves = 0;
    let mut save = |_: Dispatch<'_>| saves += 1;
    let mut e = Editor::initialize(&f.path()).unwrap();
    assert!(e.begin(s, note("base", "old")));
    qualify(&mut e, s);
    assert!(e.change(s, "changed"));
    save(e.dispatch(s, note("base", "old")).unwrap());
    drop(e); // Interrupted before the fake save returned any acknowledgement.

    let previous = Editor::reopen(&f.path()).unwrap().pending_case().unwrap();
    let mut e = Editor::reopen(&f.path()).unwrap();
    assert!(!e.resolve(&p, &previous, Resolution::ConfirmedNoCommit));
    assert!(fs::read(f.marker()).unwrap() == b"P");
    assert!(!e.begin(s, note("base", "old")));
    if let Some(request) = e.dispatch(s, note("base", "old")) {
        save(request);
    }
    let current = e.pending_case().unwrap();
    assert!(e.resolve(&p, &current, Resolution::ConfirmedNoCommit));
    drop(e);

    let mut e = Editor::reopen(&f.path()).unwrap();
    assert!(!e.unresolved() && e.pending_case().is_none());
    assert!(e.draft(s).is_none() && e.begin(s, note("base", "old")));
    if let Some(request) = e.dispatch(s, note("base", "old")) {
        save(request);
    }
    assert_eq!(saves, 1);
    assert!(fs::read(f.marker()).unwrap() == b"I");
}

#[test]
fn only_matching_completion_clears_newer_attempt() {
    let _no_spawn = PROCESS_CREATION.read().unwrap();
    let f = Fixture::new();
    let g = unlocked();
    let p = g.permit().unwrap();
    let s = Selection {
        session: &p,
        id: "example",
        generation: 1,
    };
    let mut e = Editor::initialize(&f.path()).unwrap();
    assert!(Editor::reopen(&f.path()).is_err());
    let old = send(&mut e, s);
    let late = e.acknowledge(s, old, "next").unwrap();
    drop(e);
    let mut e = Editor::reopen(&f.path()).unwrap();
    let case = e.pending_case().unwrap();
    assert!(e.resolve(&p, &case, Resolution::CommitReconciled));
    let a = send(&mut e, s);
    let fresh = e.acknowledge(s, a, "next").unwrap();
    assert!(!e.verify(s, late, note("next", "changed")));
    assert!(fs::read(f.marker()).unwrap() == b"P");
    assert!(e.verify(s, fresh, note("next", "changed")));
    drop(e);
    let mut e = Editor::reopen(&f.path()).unwrap();
    assert!(!e.unresolved());
    let a = send(&mut e, s);
    assert!(e.conflict(s, a));
    assert!(e.draft(s) == Some("changed"));
    drop(e);
    assert!(!Editor::reopen(&f.path()).unwrap().unresolved());
}

#[test]
fn absent_corrupt_or_exposed_state_never_initializes_on_open() {
    let _no_spawn = PROCESS_CREATION.read().unwrap();
    let f = Fixture::new();
    assert!(Editor::reopen(&f.path()).is_err());
    drop(Editor::initialize(&f.path()).unwrap());
    assert_eq!(fs::read_dir(f.path()).unwrap().count(), 1);
    assert_eq!(
        fs::metadata(f.path()).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(f.marker()).unwrap().permissions().mode() & 0o777,
        0o600
    );
    for bad in ["", "?", "II", "IP"] {
        fs::write(f.marker(), bad).unwrap();
        assert!(Editor::reopen(&f.path()).is_err());
    }
    fs::write(f.marker(), "I").unwrap();
    fs::set_permissions(f.marker(), fs::Permissions::from_mode(0o644)).unwrap();
    assert!(Editor::reopen(&f.path()).is_err());
    fs::remove_file(f.marker()).unwrap();
    assert!(Editor::initialize(&f.path()).is_err() && Editor::reopen(&f.path()).is_err());
    let outside = f.0.join("outside");
    fs::write(&outside, "I").unwrap();
    symlink(&outside, f.marker()).unwrap();
    assert!(Editor::reopen(&f.path()).is_err());
}

#[test]
fn removed_marker_before_dispatch_or_confirmation_blocks() {
    let _no_spawn = PROCESS_CREATION.read().unwrap();
    let g = unlocked();
    let p = g.permit().unwrap();
    let s = Selection {
        session: &p,
        id: "example",
        generation: 1,
    };
    for sent in [false, true] {
        let f = Fixture::new();
        let mut e = Editor::initialize(&f.path()).unwrap();
        assert!(e.begin(s, note("base", "old")));
        qualify(&mut e, s);
        assert!(e.change(s, "changed"));
        if sent {
            let a = e.dispatch(s, note("base", "old")).unwrap().attempt;
            let fresh = e.acknowledge(s, a, "next").unwrap();
            fs::remove_file(f.marker()).unwrap();
            assert!(!e.verify(s, fresh, note("next", "changed")));
        } else {
            fs::remove_file(f.marker()).unwrap();
            assert!(e.dispatch(s, note("base", "old")).is_none());
        }
        assert!(e.unresolved() && e.dispatch(s, note("base", "old")).is_none());
        assert!(Editor::reopen(&f.path()).is_err());
    }
}

// Serial, inert fixture. The editor only receives an exit with no save reply.
// Run a new store process per request and keep the parent as an independent
// observer. The journal's pending byte cannot establish who wrote the winner.
#[test]
fn cold_editor_and_store_after_lost_commit_reply() {
    use std::io::Write;
    use std::path::Path;

    const BEFORE: &str = "left:1:unchanged\nexample:base:old\nright:2:unrelated\n";
    const AFTER: &str = "left:1:unchanged\nexample:next:changed\nright:2:unrelated\n";
    const LOST: i32 = 61;
    const CONFLICT: i32 = 62;
    const BLOCKED: i32 = 63;
    let run = |root: &Path, mode: &str| {
        Command::new(env::current_exe().unwrap())
            .current_dir(root)
            .args([
                "--exact",
                "cold_editor_and_store_after_lost_commit_reply",
                "--skip",
                "__cold_child",
                "--skip",
                mode,
            ])
            .status()
            .unwrap()
            .code()
            .unwrap()
    };
    if env::args().any(|a| a == "__cold_child") {
        let root = env::current_dir().unwrap();
        assert_eq!(
            root.parent().unwrap(),
            env::temp_dir().canonicalize().unwrap()
        );
        assert!(
            root.file_name()
                .unwrap()
                .as_encoded_bytes()
                .starts_with(b"note-journal-")
        );
        assert_eq!(root.metadata().unwrap().permissions().mode() & 0o777, 0o700);
        let guard = root.join("guard");
        if env::args().any(|a| a == "__store") {
            assert_eq!(fs::read(guard.join("state")).unwrap(), b"P");
            let request = fs::read_to_string("request").unwrap();
            let fields: Vec<_> = request.split(':').collect();
            assert_eq!(fields.len(), 3);
            let rows = fs::read_to_string("rows").unwrap();
            let mut records: Vec<_> = rows.lines().map(String::from).collect();
            let target = records
                .iter_mut()
                .find(|row| row.split(':').next() == Some(fields[0]))
                .unwrap();
            let mut attempts = fs::OpenOptions::new()
                .append(true)
                .open("attempts")
                .unwrap();
            writeln!(attempts, "{request}").unwrap();
            if target.split(':').nth(1) != Some(fields[1]) {
                process::exit(CONFLICT);
            }
            *target = format!("{}:next:{}", fields[0], fields[2]);
            let mut replacement = fs::File::create_new("replacement").unwrap();
            writeln!(replacement, "{}", records.join("\n")).unwrap();
            replacement.sync_all().unwrap();
            fs::rename("replacement", "rows").unwrap();
            process::exit(LOST);
        }

        let gate = unlocked();
        let permit = gate.permit().unwrap();
        let selection = Selection {
            session: &permit,
            id: "example",
            generation: 1,
        };
        let mut editor = Editor::reopen(&guard).unwrap();
        if env::args().any(|a| a == "__editor") {
            assert!(editor.begin(selection, note("base", "old")));
            qualify(&mut editor, selection);
            assert!(editor.change(selection, "changed"));
            let save = editor.dispatch(selection, note("base", "old")).unwrap();
            let mut request = fs::File::create_new("request").unwrap();
            write!(
                request,
                "{}:{}:{}",
                save.id, save.expected_revision, save.body
            )
            .unwrap();
            drop(request);
            assert_eq!(run(&root, "__store"), LOST);
            process::exit(LOST);
        }
        assert!(env::args().any(|a| a == "__reopen"));
        assert_eq!(fs::read_to_string("rows").unwrap(), AFTER);
        assert!(editor.unresolved() && editor.pending_case().is_some());
        assert!(editor.draft(selection).is_none());
        for snapshot in [note("base", "old"), note("next", "changed")] {
            assert!(!editor.begin(selection, snapshot));
            assert!(!editor.change(selection, "retry"));
            assert!(editor.dispatch(selection, note("base", "old")).is_none());
        }
        process::exit(BLOCKED);
    }

    let _exclusive = PROCESS_CREATION.write().unwrap();
    let f = Fixture::new();
    drop(Editor::initialize(&f.path()).unwrap());
    fs::write(f.0.join("rows"), BEFORE).unwrap();
    fs::write(f.0.join("attempts"), "").unwrap();
    assert_eq!(run(&f.0, "__editor"), LOST);
    assert_eq!(fs::read_to_string(f.0.join("rows")).unwrap(), AFTER);
    // A separate writer captured the old revision before the first commit.
    fs::write(f.0.join("request"), "example:base:competing").unwrap();
    assert_eq!(run(&f.0, "__store"), CONFLICT);
    for _ in 0..2 {
        assert_eq!(run(&f.0, "__reopen"), BLOCKED);
        assert_eq!(fs::read(f.marker()).unwrap(), b"P");
        assert_eq!(fs::read_to_string(f.0.join("rows")).unwrap(), AFTER);
        assert_eq!(
            fs::read_to_string(f.0.join("attempts")).unwrap(),
            "example:base:changed\nexample:base:competing\n"
        );
    }
}

#[test]
fn failed_dispatch_preflight_leaves_the_journal_idle_across_reopen() {
    let _no_spawn = PROCESS_CREATION.read().unwrap();
    let gate = unlocked();
    let permit = gate.permit().unwrap();
    let s = Selection {
        session: &permit,
        id: "example",
        generation: 1,
    };
    for fresh in [
        note("next", "old"),
        note("base", "other"),
        Snapshot {
            personal_secure_note: false,
            ..note("next", "old")
        },
    ] {
        let f = Fixture::new();
        let mut e = Editor::initialize(&f.path()).unwrap();
        assert!(e.begin(s, note("base", "old")));
        qualify(&mut e, s);
        assert!(e.change(s, "changed"));
        assert!(e.dispatch(s, fresh).is_none());
        assert!(!e.unresolved());
        assert_eq!(fs::read(f.marker()).unwrap(), b"I");
        drop(e);
        let mut reopened = Editor::reopen(&f.path()).unwrap();
        assert!(!reopened.unresolved() && reopened.draft(s).is_none());
        assert!(reopened.dispatch(s, note("base", "old")).is_none());
        assert!(reopened.begin(s, note("next", "other")));
    }
}

#[test]
fn denied_dispatch_keeps_idle_marker_and_recovery_grants_no_permission() {
    let _no_spawn = PROCESS_CREATION.read().unwrap();
    let f = Fixture::new();
    let g = unlocked();
    let p = g.permit().unwrap();
    let s = Selection {
        session: &p,
        id: "example",
        generation: 1,
    };
    let base = note("base", "old");
    let mut e = Editor::initialize(&f.path()).unwrap();
    assert!(e.begin(s, base) && e.change(s, "unqualified"));
    assert!(e.dispatch(s, base).is_none() && !e.unresolved());
    assert_eq!(fs::read(f.marker()).unwrap(), b"I");
    assert!(e.begin(s, base));
    let old = evidence(e.request_qualification(s, PAIR).unwrap());
    drop(e);
    let mut e = Editor::reopen(&f.path()).unwrap();
    assert!(e.begin(s, base));
    assert!(e.request_qualification(s, PAIR).is_some());
    assert!(!e.qualify_synthetic(s, old));
    assert!(!e.change(s, "retry") && e.dispatch(s, base).is_none());
    let mut stock = PAIR;
    stock.server = Server::UpstreamVaultwarden;
    assert!(e.begin(s, base));
    let mut observation = evidence(e.request_qualification(s, stock).unwrap());
    observation.observed = stock;
    assert!(!e.qualify_synthetic(s, observation));
    assert!(!e.change(s, "stock") && e.dispatch(s, base).is_none());
    assert_eq!(fs::read(f.marker()).unwrap(), b"I");
    let _lost = send(&mut e, s);
    drop(e);
    let mut e = Editor::reopen(&f.path()).unwrap();
    assert!(e.request_qualification(s, PAIR).is_none());
    assert_eq!(fs::read(f.marker()).unwrap(), b"P");
    let case = e.pending_case().unwrap();
    assert!(e.resolve(&p, &case, Resolution::ConfirmedNoCommit));
    assert!(e.begin(s, base) && e.change(s, "retry"));
    assert!(e.dispatch(s, base).is_none() && !e.unresolved());
    assert_eq!(fs::read(f.marker()).unwrap(), b"I");
}
