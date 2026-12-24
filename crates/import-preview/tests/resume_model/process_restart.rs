//! Re-exec this test binary. Only the supervisor survives both lost replies.
//! The two files contain a small fixed vocabulary of synthetic markers.
use super::*;
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::PathBuf,
    process::{self, Command},
    sync::atomic::{AtomicUsize, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const CHILD: &str = "DEEPHATCH_SYNTHETIC_RESTART_CHILD";
const CREATED: i32 = 71;
const STORED: i32 = 72;
const COMPLETE: i32 = 73;
const HOLD: i32 = 74;
const JOURNAL: &str = "journal";
const SERVER: &str = "requests";
const CREATE: &[u8] = b"v1 plan1 dest1 item1 create\n";
const PARENT: &[u8] = b"v1 plan1 dest1 item1 parent0\n";
const UPLOAD: &[u8] = b"v1 plan1 dest1 item1 parent0 upload1\n";
const DONE: &[u8] = b"v1 plan1 dest1 item1 parent0 upload1 done\n";
const ACCEPTED: &[u8] = b"accepted plan1 dest1 item1\n";
const SAVED: &[u8] = b"stored plan1 dest1 item1 parent0 upload1\n";
const UPLOAD_ID: Upload = Upload {
    item: FIRST,
    parent: Parent(0),
    number: 1,
};

// Model exactly one approved plan, destination, item, and upload. The fixture
// decodes by exact byte equality. Any other encoding or extra byte fails closed.
fn checkpoint(journal: &Journal) -> &'static [u8] {
    match (journal.item, journal.attachment) {
        (Item::Intent(FIRST), Attachment::Pending) => CREATE,
        (Item::Confirmed(FIRST, Parent(0)), Attachment::Pending) => PARENT,
        (Item::Confirmed(FIRST, Parent(0)), Attachment::Intent(UPLOAD_ID)) => UPLOAD,
        (Item::Confirmed(FIRST, Parent(0)), Attachment::Confirmed(UPLOAD_ID)) => DONE,
        _ => panic!("unexpected synthetic checkpoint"),
    }
}

fn write_marker(mut file: File, marker: &[u8]) {
    file.write_all(marker).unwrap();
    file.sync_all().unwrap();
}

fn retain(journal: &Journal) {
    write_marker(File::create(JOURNAL).unwrap(), checkpoint(journal));
}

fn read_marker(path: &str) -> Option<Vec<u8>> {
    if !fs::symlink_metadata(path).ok()?.is_file() {
        return None;
    }
    let mut data = Vec::new();
    File::open(path)
        .ok()?
        .take(128)
        .read_to_end(&mut data)
        .ok()?;
    Some(data)
}

fn first_process() -> ! {
    let journal = Journal {
        item: Item::Intent(FIRST),
        attachment: Attachment::Pending,
    };
    write_marker(File::create_new(JOURNAL).unwrap(), checkpoint(&journal));
    let mut server = Server::default();
    let request = server.dispatch(&journal);
    assert_eq!(server.commit(request), Parent(0));
    write_marker(File::create_new(SERVER).unwrap(), ACCEPTED);
    // Skip destructors and deliberately leave just the unacknowledged intent.
    process::exit(CREATED);
}

fn recover() -> Option<i32> {
    let journal_bytes = read_marker(JOURNAL)?;
    let observations = read_marker(SERVER)?;
    let stored = [ACCEPTED, SAVED].concat();
    let mut server = Server {
        creates: vec![(FIRST, Create::Committed(Parent(0)))],
    };
    match (journal_bytes.as_slice(), observations.as_slice()) {
        (CREATE, ACCEPTED) => {
            let mut journal = Journal {
                item: Item::Intent(FIRST),
                attachment: Attachment::Pending,
            };
            let evidence = server.observe(FIRST);
            resume(&mut server, &mut journal, TARGET, &evidence);
            assert_eq!(server.creates, [(FIRST, Create::Committed(Parent(0)))]);
            assert_eq!(journal.report(TARGET), Report::AttachmentPending(Parent(0)));
            retain(&journal);
            assert_eq!(journal.begin_attachment(TARGET), Some(Parent(0)));
            retain(&journal);
            // This fixture has one writer. Request write access for Windows sync_all.
            let mut log = OpenOptions::new().write(true).open(SERVER).unwrap();
            log.seek(SeekFrom::End(0)).unwrap();
            write_marker(log, SAVED);
            process::exit(STORED);
        }
        (UPLOAD | DONE, events) if events == stored => {
            let mut journal = Journal {
                item: Item::Confirmed(FIRST, Parent(0)),
                attachment: if journal_bytes == UPLOAD {
                    Attachment::Intent(UPLOAD_ID)
                } else {
                    Attachment::Confirmed(UPLOAD_ID)
                },
            };
            assert_eq!(journal.begin_attachment(TARGET), None);
            let evidence = [UploadEvidence::Stored(UPLOAD_ID)];
            assert_eq!(journal.reconcile_attachment(TARGET, &evidence), None);
            assert_eq!(journal.report(TARGET), Report::Complete(Parent(0)));
            if journal_bytes == UPLOAD {
                retain(&journal);
            }
            Some(COMPLETE)
        }
        _ => None,
    }
}

// Only the supervisor selects the directory. No CLI argument, journal field,
// or environment variable can supply a path to an import or vault.
#[test]
#[ignore = "subprocess entry point for the restart tests"]
fn worker() {
    let Some(action) = env::var_os(CHILD) else {
        return;
    };
    let cwd = env::current_dir().unwrap().canonicalize().unwrap();
    assert_eq!(
        cwd.parent().unwrap(),
        env::temp_dir().canonicalize().unwrap()
    );
    assert!(
        cwd.file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("dh-restart-")
    );
    if action == "first" {
        first_process();
    }
    assert_eq!(action, "recover");
    process::exit(recover().unwrap_or(HOLD));
}

struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let sequence = NEXT.fetch_add(1, Ordering::Relaxed);
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("dh-restart-{}-{nonce}-{sequence}", process::id()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        }
        #[cfg(not(unix))]
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn run(&self, action: &str, code: i32) {
        let status = Command::new(env::current_exe().unwrap())
            .args(["--ignored", "--exact", "process_restart::worker"])
            .env(CHILD, action)
            .current_dir(&self.0)
            .output()
            .unwrap()
            .status;
        assert_eq!(status.code(), Some(code));
    }

    fn check(&self, name: &str, expected: &[u8]) {
        assert!(fs::read(self.0.join(name)).unwrap() == expected);
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        for name in [JOURNAL, SERVER] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
fn restart_after_both_acceptances_adopts_without_replay() {
    let dir = Sandbox::new();
    dir.run("first", CREATED);
    dir.check(JOURNAL, CREATE);
    dir.check(SERVER, ACCEPTED);
    dir.run("recover", STORED);
    dir.check(JOURNAL, UPLOAD);
    let expected = [ACCEPTED, SAVED].concat();
    dir.check(SERVER, &expected);
    for _ in 0..2 {
        dir.run("recover", COMPLETE);
        dir.check(JOURNAL, DONE);
        dir.check(SERVER, &expected);
    }
}

#[test]
fn stale_wrong_or_missing_checkpoint_does_not_repeat_a_request() {
    let dir = Sandbox::new();
    let path = dir.0.join(JOURNAL);
    dir.run("first", CREATED);
    for invalid in [
        UPLOAD,
        DONE,
        b"v1 plan2 dest1 item1 create\n",
        b"v1 plan1 dest2 item1 create\n",
        b"v1 plan1 dest1 item2 create\n",
        b"v1 plan1 dest1 item1 create",
    ] {
        fs::write(&path, invalid).unwrap();
        dir.run("recover", HOLD);
        dir.check(JOURNAL, invalid);
        dir.check(SERVER, ACCEPTED);
    }
    fs::write(&path, CREATE).unwrap();
    dir.run("recover", STORED);
    let expected = [ACCEPTED, SAVED].concat();
    for invalid in [
        CREATE,
        PARENT,
        b"v1 plan1 dest1 item1 parent9 upload1\n",
        b"v1 plan1 dest1 item1 parent0 upload2\n",
        b"",
        &[0; 129],
    ] {
        fs::write(&path, invalid).unwrap();
        dir.run("recover", HOLD);
        dir.check(JOURNAL, invalid);
        dir.check(SERVER, &expected);
    }
    fs::remove_file(&path).unwrap();
    dir.run("recover", HOLD);
    assert!(!path.exists());
    dir.check(SERVER, &expected);
}

#[test]
fn absent_or_conflicting_server_evidence_stays_unresolved() {
    let dir = Sandbox::new();
    let log = dir.0.join(SERVER);
    dir.run("first", CREATED);
    dir.run("recover", STORED);
    for events in [
        ACCEPTED.to_vec(),
        [ACCEPTED, SAVED, SAVED].concat(),
        [ACCEPTED, ACCEPTED, SAVED].concat(),
        SAVED.to_vec(),
    ] {
        fs::write(&log, &events).unwrap();
        dir.run("recover", HOLD);
        dir.check(JOURNAL, UPLOAD);
        dir.check(SERVER, &events);
    }
    fs::remove_file(&log).unwrap();
    dir.run("recover", HOLD);
    dir.check(JOURNAL, UPLOAD);
    assert!(!log.exists());
}
