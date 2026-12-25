#![cfg(unix)]

#[allow(dead_code)] // The harness must never open the process home.
mod local {
    include!("../support/fixture.rs");
    #[cfg(feature = "live-synthetic-collection")]
    include!("../support/smoke_password.rs");
    #[test]
    fn reject_changed_leaf_identity_or_owner() {
        let home = super::Home::new();
        let leaf = home.root().join("tls/ca.crt");
        let first = File::open(&leaf).unwrap();
        let mut state = fstat(&first).unwrap();
        assert!(matches_leaf(&first, &state).is_some());
        std::fs::rename(&leaf, home.0.join("first")).unwrap();
        home.write("tls/ca.crt", b"changed");
        assert!(matches_leaf(&File::open(leaf).unwrap(), &state).is_none());
        state.st_uid ^= 1;
        assert!(!private_leaf(&state));
    }
    pub(super) fn synthetic(home: File) -> Option<Fixture> {
        Fixture::from_home(home)
    }
}
use local::Fixture;
use std::{
    fs::{self, File, Permissions},
    os::unix::fs::{DirBuilderExt, PermissionsExt, symlink},
    path::PathBuf,
};

struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        let base = std::env::temp_dir().join(format!(
            "dh-files-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::DirBuilder::new().mode(0o700).create(&base).unwrap();
        let root = base.join(".local/state/deephatch/vaultwarden-multi");
        fs::create_dir_all(root.join("tls")).unwrap();
        for dir in root.join("tls").ancestors().take(6) {
            fs::set_permissions(dir, Permissions::from_mode(0o700)).unwrap();
        }
        let home = Self(base);
        home.write("tls/ca.crt", b"fixture");
        home
    }
    fn root(&self) -> PathBuf {
        self.0.join(".local/state/deephatch/vaultwarden-multi")
    }
    fn write(&self, leaf: &str, data: &[u8]) {
        let p = self.root().join(leaf);
        fs::write(&p, data).unwrap();
        fs::set_permissions(p, Permissions::from_mode(0o600)).unwrap();
    }
    fn fixture(&self) -> Option<Fixture> {
        local::synthetic(File::open(&self.0).unwrap())
    }
    fn read(&self) -> Option<Vec<u8>> {
        self.fixture()?.ca()
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap()
    }
}

#[test]
fn only_bounded_regular_private_files() {
    let home = Home::new();
    assert_eq!(home.read().unwrap(), b"fixture");
    for size in [0, 1, 16384, 16385] {
        home.write("tls/ca.crt", &vec![1; size]);
        assert_eq!(home.read().is_some(), (1..=16384).contains(&size));
    }
    home.write("tls/ca.crt", b"ok");
    let leaf = home.root().join("tls/ca.crt");
    fs::set_permissions(&leaf, Permissions::from_mode(0o640)).unwrap();
    assert!(home.read().is_none());
    fs::set_permissions(&leaf, Permissions::from_mode(0o600)).unwrap();
    fs::hard_link(&leaf, home.0.join("alias")).unwrap();
    assert!(home.read().is_none());
    fs::remove_file(&leaf).unwrap();
    symlink(home.0.join("alias"), &leaf).unwrap();
    assert!(home.read().is_none());
    fs::remove_file(&leaf).unwrap();
    fs::create_dir(&leaf).unwrap();
    assert!(home.read().is_none());
}

#[test]
fn reject_directory_links_and_unsafe_ancestors() {
    let home = Home::new();
    for (i, dir) in home.root().join("tls").ancestors().take(6).enumerate() {
        fs::set_permissions(
            dir,
            Permissions::from_mode(if i < 3 { 0o750 } else { 0o720 }),
        )
        .unwrap();
        assert!(home.read().is_none());
        fs::set_permissions(dir, Permissions::from_mode(0o700)).unwrap();
        if i < 5 {
            let moved = dir.with_extension("real");
            fs::rename(dir, &moved).unwrap();
            symlink(&moved, dir).unwrap();
            assert!(home.read().is_none());
            fs::remove_file(dir).unwrap();
            fs::rename(moved, dir).unwrap();
        }
    }
}

#[test]
fn pinned_directory_survives_path_replacement() {
    let home = Home::new();
    let pinned = home.fixture().unwrap();
    fs::rename(home.root(), home.0.join("first")).unwrap();
    fs::create_dir_all(home.root().join("tls")).unwrap();
    home.write("tls/ca.crt", b"replacement");
    assert_eq!(pinned.ca().unwrap(), b"fixture");
}

#[cfg(feature = "live-synthetic-collection")]
#[test]
fn developer_password_has_its_own_limit_and_private_leaf_checks() {
    let home = Home::new();
    let fixture = home.fixture().unwrap();
    assert!(fixture.password().is_none());
    for size in [0, 1, 1024, 1025, 1026] {
        home.write("password", &vec![1; size]);
        assert_eq!(fixture.password().is_some(), (1..=1025).contains(&size));
    }
    home.write("password", b"sample\n");
    let bytes: zeroize::Zeroizing<Vec<u8>> = fixture.password().unwrap();
    assert!(bytes.as_slice() == b"sample\n");
    fs::hard_link(home.root().join("password"), home.0.join("link")).unwrap();
    assert!(fixture.password().is_none());
    assert!(fixture.ca().is_some());
}
