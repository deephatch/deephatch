//! One trusted Unix owner and a private, stable local filesystem.
//! Never recreate an initialized location to recover from an error.
use super::Editor;
use std::{
    fs::{DirBuilder, File, OpenOptions},
    io::{self, Read, Seek, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    sync::Arc,
};

fn require(ok: bool) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

pub(super) struct Journal {
    path: PathBuf,
    file: File,
    failed: bool,
}

impl Editor {
    /// First use only. The trusted owner supplies an absolute new child of
    /// an existing private directory. Never call as fallback for reopen.
    pub fn initialize(path: &Path) -> io::Result<Self> {
        require(path.is_absolute())?;
        DirBuilder::new().mode(0o700).create(path)?;
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path.join("state"))?;
        file.try_lock()?;
        file.write_all(b"I")?;
        file.sync_all()?;
        File::open(path)?.sync_all()?;
        File::open(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?.sync_all()?;
        Self::attach(path, file)
    }

    /// Only valid restart path. A pending byte yields a new in-process case,
    /// never a reconstructed request. Missing or malformed state is fatal.
    pub fn reopen(path: &Path) -> io::Result<Self> {
        require(path.is_absolute())?;
        let marker = path.join("state");
        require(marker.symlink_metadata()?.is_file())?;
        let file = OpenOptions::new().read(true).write(true).open(marker)?;
        file.try_lock()?;
        Self::attach(path, file)
    }

    fn attach(path: &Path, file: File) -> io::Result<Self> {
        let mut journal = Journal {
            path: path.into(),
            file,
            failed: false,
        };
        let pending = journal.read()?.then(|| Arc::new(()));
        Ok(Self {
            pending,
            journal: Some(journal),
            active: None,
        })
    }
}

impl Journal {
    fn read(&mut self) -> io::Result<bool> {
        let dir = self.path.symlink_metadata()?;
        let marker = self.path.join("state").symlink_metadata()?;
        let held = self.file.metadata()?;
        require(
            dir.is_dir()
                && dir.mode() & 0o777 == 0o700
                && marker.is_file()
                && marker.mode() & 0o777 == 0o600
                && marker.uid() == dir.uid()
                && marker.nlink() == 1
                && marker.len() == 1
                && marker.dev() == held.dev()
                && marker.ino() == held.ino(),
        )?;
        self.file.rewind()?;
        let mut byte = [0];
        self.file.read_exact(&mut byte)?;
        match byte[0] {
            b'I' => Ok(false),
            b'P' => Ok(true),
            _ => Err(io::ErrorKind::InvalidData.into()),
        }
    }

    pub(super) fn transition(&mut self, pending: bool) -> io::Result<()> {
        require(!self.failed)?;
        self.failed = true;
        require(self.read()? != pending)?;
        self.file.rewind()?;
        self.file.write_all(if pending { b"P" } else { b"I" })?;
        self.file.sync_all()?;
        require(self.read()? == pending)?;
        self.failed = false;
        Ok(())
    }
}
