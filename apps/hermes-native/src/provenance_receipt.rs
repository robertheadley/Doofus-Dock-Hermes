//! Immutable content-addressed evidence artifacts. This is not a task ledger.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_RECEIPT_BYTES: usize = 8 * 1024 * 1024;
static NEXT_STAGE: AtomicU64 = AtomicU64::new(0);

struct BoundedBytes(Vec<u8>);

impl Write for BoundedBytes {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > MAX_RECEIPT_BYTES.saturating_sub(self.0.len()) {
            return Err(io::Error::other("receipt exceeds byte budget"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn is_link(metadata: &Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn checked_directory(directory: &Path) -> Result<PathBuf, &'static str> {
    if directory.as_os_str().is_empty()
        || directory
            .components()
            .any(|component| component == Component::ParentDir)
    {
        return Err("invalid receipt directory");
    }
    #[cfg(windows)]
    if !directory.is_absolute()
        && matches!(
            directory.components().next(),
            Some(Component::Prefix(_) | Component::RootDir)
        )
    {
        return Err("invalid receipt directory");
    }
    let absolute = if directory.is_absolute() {
        directory.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|_| "could not resolve receipt directory")?
            .join(directory)
    };
    // Check the lexical ancestors before any operation can traverse them.
    // The caller must control the directory; this is not a directory-handle
    // sandbox for simultaneous adversarial filesystem changes.
    for path in absolute.ancestors().collect::<Vec<_>>().into_iter().rev() {
        if path.as_os_str().is_empty() {
            continue;
        }
        #[cfg(windows)]
        if matches!(path.components().next(), Some(Component::Prefix(_))) && !path.has_root() {
            continue;
        }
        let metadata =
            fs::symlink_metadata(path).map_err(|_| "receipt directory does not exist")?;
        if is_link(&metadata) || !metadata.is_dir() {
            return Err("receipt directory must not traverse a link");
        }
    }
    Ok(absolute)
}

struct Staging(PathBuf);

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn stage(directory: &Path) -> Result<(Staging, File), &'static str> {
    for _ in 0..64 {
        let sequence = NEXT_STAGE.fetch_add(1, Ordering::Relaxed);
        let path = directory.join(format!(
            ".doofus-receipt-{}-{sequence}.tmp",
            std::process::id()
        ));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        match options.open(&path) {
            Ok(file) => return Ok((Staging(path), file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err("could not stage provenance receipt"),
        }
    }
    Err("could not allocate a provenance receipt staging name")
}

fn verify_existing(path: &Path, expected: &[u8]) -> Result<bool, &'static str> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(_) => return Err("could not inspect provenance receipt"),
    };
    if is_link(&metadata) || !metadata.is_file() || metadata.len() != expected.len() as u64 {
        return Err("existing provenance receipt is not the expected regular file");
    }
    let file = File::open(path).map_err(|_| "could not open existing provenance receipt")?;
    let opened_metadata = file
        .metadata()
        .map_err(|_| "could not inspect opened receipt")?;
    if !opened_metadata.is_file() || opened_metadata.len() != expected.len() as u64 {
        return Err("existing provenance receipt is not the expected regular file");
    }
    let mut bytes = Vec::new();
    file.take(expected.len() as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "could not read existing provenance receipt")?;
    if bytes != expected {
        return Err("existing provenance receipt content mismatch");
    }
    Ok(true)
}

#[cfg(unix)]
fn sync_directory(directory: &Path) -> Result<(), &'static str> {
    File::open(directory)
        .and_then(|file| file.sync_all())
        .map_err(|_| "could not sync provenance receipt directory")
}

#[cfg(not(unix))]
fn sync_directory(_: &Path) -> Result<(), &'static str> {
    // The staged file is flushed before publication on every platform.
    Ok(())
}

/// Persist compact JSON at `<sha256>.json` without replacing a standing record.
///
/// The caller selects an existing directory that it controls. The filesystem
/// must support an atomic same-directory hard link. A repeated receipt is
/// accepted only when the existing regular file matches byte for byte.
pub fn persist(directory: &Path, value: &Value) -> Result<String, &'static str> {
    let mut bytes = BoundedBytes(Vec::new());
    serde_json::to_writer(&mut bytes, value)
        .map_err(|_| "could not encode bounded provenance receipt")?;
    persist_bytes(directory, &bytes.0, "json")
}

/// Reuse the same no-clobber staging path for reviewed terminal context.
pub(crate) fn persist_terminal(directory: &Path, bytes: &[u8]) -> Result<String, &'static str> {
    persist_bytes(directory, bytes, "txt")
}

fn persist_bytes(directory: &Path, bytes: &[u8], extension: &str) -> Result<String, &'static str> {
    let directory = checked_directory(directory)?;
    let digest = format!("{:x}", Sha256::digest(bytes));
    let destination = directory.join(format!("{digest}.{extension}"));
    if verify_existing(&destination, bytes)? {
        sync_directory(&directory)?;
        return Ok(digest);
    }

    let (staged, mut file) = stage(&directory)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| "could not write and sync provenance receipt")?;
    drop(file);
    match fs::hard_link(&staged.0, &destination) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
            if !verify_existing(&destination, bytes)? {
                return Err("existing provenance receipt changed during publication");
            }
        }
        Err(_) => return Err("could not atomically publish provenance receipt"),
    }
    drop(staged);
    sync_directory(&directory)?;
    Ok(digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Temp(PathBuf);

    impl Temp {
        fn new() -> Self {
            let base = std::env::temp_dir().canonicalize().unwrap();
            for _ in 0..64 {
                let sequence = NEXT_STAGE.fetch_add(1, Ordering::Relaxed);
                let path = base.join(format!(
                    "doofus-receipt-test-{}-{sequence}",
                    std::process::id()
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("could not create temporary fixture: {error}"),
                }
            }
            panic!("could not allocate a temporary fixture")
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn identical_bytes_deduplicate_and_different_receipts_do_not_clobber() {
        let dir = Temp::new();
        let first = json!({"revision": "a"});
        let second = json!({"revision": "b"});
        let one = persist(&dir.0, &first).unwrap();
        assert_eq!(
            one,
            format!("{:x}", Sha256::digest(serde_json::to_vec(&first).unwrap()))
        );
        assert_eq!(one, persist(&dir.0, &first).unwrap());
        let two = persist(&dir.0, &second).unwrap();
        assert_ne!(one, two);
        assert_eq!(
            fs::read(dir.0.join(format!("{one}.json"))).unwrap(),
            serde_json::to_vec(&first).unwrap()
        );
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
    }

    #[test]
    fn corrupt_receipt_is_rejected_without_replacement() {
        let dir = Temp::new();
        let original = json!({"revision": "a"});
        let digest = persist(&dir.0, &original).unwrap();
        let path = dir.0.join(format!("{digest}.json"));
        let corrupt = br#"{"revision":"z"}"#;
        fs::write(&path, corrupt).unwrap();
        assert!(persist(&dir.0, &original).is_err());
        assert_eq!(fs::read(path).unwrap(), corrupt);
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[test]
    fn does_not_create_directories_or_unbounded_records() {
        let dir = Temp::new();
        assert!(persist(&dir.0.join("absent"), &json!({})).is_err());
        assert!(persist(&dir.0, &json!("x".repeat(MAX_RECEIPT_BYTES))).is_err());
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_linked_destinations_and_directory_ancestors() {
        use std::os::unix::fs::symlink;

        let dir = Temp::new();
        let real = dir.0.join("real");
        fs::create_dir(&real).unwrap();
        fs::create_dir(real.join("child")).unwrap();
        let alias = dir.0.join("alias");
        symlink(&real, &alias).unwrap();
        assert!(persist(&alias.join("child"), &json!({})).is_err());

        let value = json!({"ok": true});
        let bytes = serde_json::to_vec(&value).unwrap();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        let external = dir.0.join("external");
        fs::write(&external, &bytes).unwrap();
        let destination = real.join(format!("{digest}.json"));
        symlink(external, &destination).unwrap();
        assert!(persist(&real, &value).is_err());
        assert!(
            fs::symlink_metadata(destination)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }

    #[test]
    fn concurrent_identical_writes_publish_one_record() {
        let dir = Temp::new();
        let results = std::thread::scope(|scope| {
            let handles = (0..8)
                .map(|_| scope.spawn(|| persist(&dir.0, &json!({"identical": true})).unwrap()))
                .collect::<Vec<_>>();
            handles
                .into_iter()
                .map(|thread| thread.join().unwrap())
                .collect::<Vec<_>>()
        });
        assert!(results.iter().all(|digest| digest == &results[0]));
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }
}
