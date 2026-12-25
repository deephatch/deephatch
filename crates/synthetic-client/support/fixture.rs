// Shared only by the Unix development binary and disposable fixture tests.
// Walk one component per descriptor. Never resolve a checked pathname again.
use rustix::{
    fs::{AtFlags, FileType, Mode, OFlags, Stat, fstat, openat, statat},
    process::{geteuid, getuid},
};
use std::{ffi::OsStr, fs::File, io::Read, path::Component};

const OPEN: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK);
const CA_LIMIT: usize = 16 * 1024;

pub(super) struct Fixture(File);

fn directory_ok(dir: &File, private: bool) -> Option<()> {
    let stat = fstat(dir).ok()?;
    let uid = geteuid().as_raw();
    let owned = stat.st_uid == uid;
    let safe = if private {
        owned && stat.st_mode & 0o077 == 0
    } else {
        (owned || stat.st_uid == 0) && stat.st_mode & 0o022 == 0
    };
    (safe && FileType::from_raw_mode(stat.st_mode) == FileType::Directory).then_some(())
}

fn child(dir: &File, name: &OsStr, private: bool) -> Option<File> {
    let file = File::from(openat(dir, name, OPEN | OFlags::DIRECTORY, Mode::empty()).ok()?);
    directory_ok(&file, private)?;
    Some(file)
}

fn private_leaf(stat: &Stat) -> bool {
    FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile
        && stat.st_uid == geteuid().as_raw()
        && stat.st_mode & 0o077 == 0
        && stat.st_nlink == 1
}

fn matches_leaf(file: &File, expected: &Stat) -> Option<()> {
    let actual = fstat(file).ok()?;
    (private_leaf(&actual)
        && (actual.st_dev, actual.st_ino, actual.st_size)
            == (expected.st_dev, expected.st_ino, expected.st_size))
        .then_some(())
}

fn read_into(dir: &File, leaf: &str, limit: usize, bytes: &mut Vec<u8>) -> Option<()> {
    directory_ok(dir, true)?;
    let expected = statat(dir, leaf, AtFlags::SYMLINK_NOFOLLOW).ok()?;
    if !private_leaf(&expected) || !(1..=limit).contains(&usize::try_from(expected.st_size).ok()?) {
        return None;
    }
    let file = File::from(openat(dir, leaf, OPEN, Mode::empty()).ok()?);
    matches_leaf(&file, &expected)?;
    (&file).take((limit + 1) as u64).read_to_end(bytes).ok()?;
    matches_leaf(&file, &expected)?;
    (bytes.len() == expected.st_size as usize).then_some(())
}

impl Fixture {
    pub(super) fn open() -> Option<Self> {
        let home = std::env::home_dir()?;
        let mut parts = home.components();
        if parts.next() != Some(Component::RootDir) || getuid() != geteuid() {
            return None;
        }
        let mut dir = File::open("/").ok()?;
        directory_ok(&dir, false)?;
        for part in parts {
            let Component::Normal(name) = part else {
                return None;
            };
            dir = child(&dir, name, false)?;
        }
        Self::from_home(dir)
    }

    // Synthetic tests supply a disposable directory descriptor here.
    fn from_home(home: File) -> Option<Self> {
        directory_ok(&home, false)?;
        let local = child(&home, OsStr::new(".local"), false)?;
        let state = child(&local, OsStr::new("state"), false)?;
        let app = child(&state, OsStr::new("deephatch"), true)?;
        child(&app, OsStr::new("vaultwarden-multi"), true).map(Self)
    }

    pub(super) fn ca(&self) -> Option<Vec<u8>> {
        directory_ok(&self.0, true)?;
        let tls = child(&self.0, OsStr::new("tls"), true)?;
        let mut bytes = Vec::with_capacity(CA_LIMIT + 1);
        read_into(&tls, "ca.crt", CA_LIMIT, &mut bytes)?;
        Some(bytes)
    }
}
