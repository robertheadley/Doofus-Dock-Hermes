//! Read the authoritative JSON records of one explicitly supplied legacy store.
//!
//! No registry, profile discovery, journal, manifest, or derived index is
//! consulted. The caller must supply a quiescent, trusted project store;
//! type and metadata rechecks detect ordinary changes but are not a lock or
//! an atomic snapshot across directories. Record validation does not confer
//! authority, select a scope, or authorize any action.

use crate::memory_legacy::{MAX_RECORD_BYTES, MemoryRecord, parse_record};
use std::collections::BTreeSet;
use std::fs::{self, Metadata, OpenOptions};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const MAX_RECORDS: usize = 4096;
const MAX_TOTAL_BYTES: usize = 16 * 1024 * 1024;
const MAX_ROOT_COMPONENTS: usize = 128;

// The exact insertion order and plural preference directory of legacy CLASS_DIRS.
const CLASS_DIRS: [(&str, &str); 6] = [
    ("declarative", "declarative"),
    ("episodic", "episodic"),
    ("procedural", "procedural"),
    ("preference", "preferences"),
    ("structural", "structural"),
    ("operational", "operational"),
];

/// Read bounded, validated records in legacy class order, then ID order.
///
/// Returns no partial store when a selected path is noncanonical, unreadable,
/// oversized, or inconsistent with the record's class or identity. A class
/// directory may be absent; if present, it may contain only canonical records.
pub fn read_store(root: &Path) -> Result<Vec<MemoryRecord>, &'static str> {
    let root = checked_root(root)?;
    let root_metadata = directory(&root)?;
    let records_dir = root.join("records");
    let records_metadata = directory(&records_dir)?;
    let classes = class_directories(&records_dir)?;
    let mut records = Vec::new();
    let mut seen = BTreeSet::new();
    let mut bytes_read = 0;
    let mut class_metadatas = Vec::with_capacity(classes.len());

    for (class, name) in classes {
        let path = records_dir.join(name);
        let class_metadata = directory(&path)?;
        let entries = record_ids(&path, MAX_RECORDS - records.len())?;

        for id in entries {
            if !seen.insert(id.clone()) {
                return Err("legacy memory store contains duplicate record IDs");
            }
            let file = path.join(format!("{id}.json"));
            let (record, size) = read_record(&file, MAX_TOTAL_BYTES - bytes_read)?;
            if record.id != id || record.class != class {
                return Err("legacy memory record identity does not match its path");
            }
            bytes_read += size;
            records.push(record);
        }
        unchanged_directory(&path, &class_metadata)?;
        class_metadatas.push((path, class_metadata));
    }

    // Recheck traversed directories, including earlier classes, before
    // returning. This is a best-effort consistency check, not synchronization.
    checked_root(&root)?;
    unchanged_directory(&root, &root_metadata)?;
    unchanged_directory(&records_dir, &records_metadata)?;
    for (path, metadata) in class_metadatas {
        unchanged_directory(&path, &metadata)?;
    }
    Ok(records)
}

fn checked_root(root: &Path) -> Result<PathBuf, &'static str> {
    if root.as_os_str().is_empty() {
        return Err("legacy memory store root was not supplied");
    }
    let absolute = if root.is_absolute() {
        root.to_owned()
    } else {
        std::env::current_dir()
            .map_err(|_| "legacy memory store current directory is unavailable")?
            .join(root)
    };
    let mut path = PathBuf::new();
    for (count, part) in absolute.components().enumerate() {
        if count == MAX_ROOT_COMPONENTS {
            return Err("legacy memory store root is too deep");
        }
        match part {
            Component::ParentDir => return Err("legacy memory store root path is noncanonical"),
            Component::Prefix(_) => {
                path.push(part.as_os_str());
                continue;
            }
            Component::CurDir => continue,
            Component::RootDir | Component::Normal(_) => path.push(part.as_os_str()),
        }
        directory(&path)?;
    }
    Ok(path)
}

fn directory(path: &Path) -> Result<Metadata, &'static str> {
    let metadata =
        fs::symlink_metadata(path).map_err(|_| "legacy memory store directory is unavailable")?;
    if is_link_or_reparse(&metadata) || !metadata.is_dir() {
        return Err("legacy memory store path is not a regular directory");
    }
    Ok(metadata)
}

fn unchanged_directory(path: &Path, expected: &Metadata) -> Result<(), &'static str> {
    if !same_metadata(expected, &directory(path)?) {
        return Err("legacy memory store directory changed during read");
    }
    Ok(())
}

fn class_directories(path: &Path) -> Result<Vec<(&'static str, &'static str)>, &'static str> {
    let entries = fs::read_dir(path).map_err(|_| "legacy memory record listing is unavailable")?;
    let mut seen = BTreeSet::new();
    for (count, entry) in entries.enumerate() {
        if count == CLASS_DIRS.len() {
            return Err("legacy memory store exceeds its class directory budget");
        }
        let name = entry
            .map_err(|_| "legacy memory record directory entry is unavailable")?
            .file_name();
        let (_, directory_name) = CLASS_DIRS
            .iter()
            .copied()
            .find(|(_, directory_name)| name == *directory_name)
            .ok_or("legacy memory store contains a noncanonical class directory")?;
        if !seen.insert(directory_name) {
            return Err("legacy memory store contains duplicate class directories");
        }
    }
    Ok(CLASS_DIRS
        .into_iter()
        .filter(|(_, name)| seen.contains(name))
        .collect())
}

fn record_ids(path: &Path, budget: usize) -> Result<BTreeSet<String>, &'static str> {
    let entries = fs::read_dir(path).map_err(|_| "legacy memory record listing is unavailable")?;
    let mut ids = BTreeSet::new();
    for (count, entry) in entries.enumerate() {
        if count == budget {
            return Err("legacy memory store exceeds its record count budget");
        }
        let name = entry
            .map_err(|_| "legacy memory record directory entry is unavailable")?
            .file_name();
        let id = name
            .to_str()
            .and_then(|name| name.strip_suffix(".json"))
            .filter(|id| is_legacy_id(id))
            .ok_or("legacy memory store contains a noncanonical record filename")?;
        if !ids.insert(id.to_owned()) {
            return Err("legacy memory store contains duplicate record paths");
        }
    }
    Ok(ids)
}

pub(crate) fn is_legacy_id(id: &str) -> bool {
    #[cfg(windows)]
    {
        // Win32 interprets these stems as devices even with a .json suffix.
        let stem = id.split('.').next().unwrap_or_default();
        if matches!(stem, "con" | "prn" | "aux" | "nul")
            || stem
                .strip_prefix("com")
                .or_else(|| stem.strip_prefix("lpt"))
                .is_some_and(|digit| matches!(digit.as_bytes(), [b'1'..=b'9']))
        {
            return false;
        }
    }
    let bytes = id.as_bytes();
    (3..=128).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(byte))
}

fn read_record(path: &Path, remaining: usize) -> Result<(MemoryRecord, usize), &'static str> {
    let pre = regular_file(path)?;
    let size: usize = pre
        .len()
        .try_into()
        .map_err(|_| "legacy memory record exceeds its byte budget")?;
    if size > MAX_RECORD_BYTES {
        return Err("legacy memory record exceeds its byte budget");
    }
    if size > remaining {
        return Err("legacy memory store exceeds its total byte budget");
    }

    let bytes = read_file_contents(path, &pre, size)?;
    Ok((parse_record(&bytes)?, size))
}

/// Read one explicitly selected canonical project file with the same
/// bounded regular-file and reparse checks as the legacy record reader.
pub(crate) fn read_project_json(path: &Path, max_bytes: usize) -> Result<Vec<u8>, &'static str> {
    let parent = path
        .parent()
        .ok_or("project evidence parent is unavailable")?;
    let name = path
        .file_name()
        .ok_or("project evidence filename is unavailable")?;
    let parent = checked_root(parent)?;
    let parent_metadata = directory(&parent)?;
    let selected = parent.join(name);
    let pre = regular_file(&selected)?;
    let size =
        usize::try_from(pre.len()).map_err(|_| "project evidence exceeds its byte budget")?;
    if size > max_bytes {
        return Err("project evidence exceeds its byte budget");
    }
    let bytes = read_file_contents(&selected, &pre, size)?;
    checked_root(&parent)?;
    unchanged_directory(&parent, &parent_metadata)?;
    Ok(bytes)
}

fn read_file_contents(path: &Path, pre: &Metadata, size: usize) -> Result<Vec<u8>, &'static str> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT and FILE_SHARE_READ. Do not traverse a
        // final link swapped in before open or share this handle with writers.
        options.custom_flags(0x0020_0000).share_mode(0x0000_0001);
    }
    let mut file = options
        .open(path)
        .map_err(|_| "legacy memory record could not be opened read-only")?;
    let opened = file
        .metadata()
        .map_err(|_| "legacy memory record metadata is unavailable")?;
    if is_link_or_reparse(&opened) || !opened.is_file() || !same_metadata(pre, &opened) {
        return Err("legacy memory record changed during read");
    }

    let mut bytes = Vec::with_capacity(size);
    (&mut file)
        .take((size + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "legacy memory record could not be read")?;
    let after = file
        .metadata()
        .map_err(|_| "legacy memory record metadata is unavailable")?;
    if bytes.len() != size
        || !same_metadata(&opened, &after)
        || !same_metadata(&opened, &regular_file(path)?)
    {
        return Err("legacy memory record changed during read");
    }
    Ok(bytes)
}

fn regular_file(path: &Path) -> Result<Metadata, &'static str> {
    let metadata =
        fs::symlink_metadata(path).map_err(|_| "legacy memory record path is unavailable")?;
    if is_link_or_reparse(&metadata) || !metadata.is_file() {
        return Err("legacy memory record path is not a regular file");
    }
    Ok(metadata)
}

fn is_link_or_reparse(metadata: &Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x0400 != 0
    }
    #[cfg(not(windows))]
    false
}

fn same_metadata(left: &Metadata, right: &Metadata) -> bool {
    if left.file_type() != right.file_type()
        || left.len() != right.len()
        || !left
            .modified()
            .is_ok_and(|time| right.modified().is_ok_and(|other| time == other))
    {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        left.dev() == right.dev()
            && left.ino() == right.ino()
            && left.ctime() == right.ctime()
            && left.ctime_nsec() == right.ctime_nsec()
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        left.creation_time() == right.creation_time()
            && left.file_attributes() == right.file_attributes()
    }
    #[cfg(not(any(unix, windows)))]
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_ROOT: AtomicUsize = AtomicUsize::new(0);

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let epoch = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "doofus-memory-store-{}-{epoch}-{}",
                std::process::id(),
                NEXT_ROOT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            fs::create_dir(path.join("records")).unwrap();
            Self(path)
        }

        fn put(&self, dir: &str, filename: &str, class: &str, id: &str) {
            let json = format!(
                r#"{{"authority":{{"source":"project","strength":"verified"}},"class":"{class}","confidence":1.0,"content":"Disposable record","created_at":"2026-12-03T10:00:00.000Z","derived":false,"edges":[],"id":"{id}","provenance":{{"created_by":"agent"}},"quarantine":{{}},"rationale":null,"record_version":1,"relations":{{}},"review":{{}},"schema_version":1,"scope":{{"branch":null,"project":"fixture","repository":null,"role":null,"task":null,"user":null,"workspace":null}},"status":"accepted","subject":"fixture","ttl":null,"type":"fixture","updated_at":"2026-12-03T10:00:00.000Z","validity":{{"from":"2026-12-03T10:00:00.000Z","until":null}}}}"#
            );
            let checksum = Sha256::digest(json.as_bytes());
            let json = json.replacen(
                "\"class\":",
                &format!("\"checksum\":\"sha256:{checksum:x}\",\"class\":"),
                1,
            );
            let path = self.0.join("records").join(dir);
            fs::create_dir_all(&path).unwrap();
            fs::write(path.join(filename), format!("{json}\n")).unwrap();
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_only_canonical_class_records_in_legacy_order() {
        let fixture = Fixture::new();
        fixture.put("preferences", "pref.c.json", "preference", "pref.c");
        fixture.put("operational", "oper.b.json", "operational", "oper.b");
        fixture.put("declarative", "decl.b.json", "declarative", "decl.b");
        fixture.put("declarative", "decl.a.json", "declarative", "decl.a");
        fs::write(fixture.0.join("manifest.json"), "not consulted").unwrap();
        fs::write(fixture.0.join("search.sqlite"), "not consulted").unwrap();
        fs::create_dir(fixture.0.join("events")).unwrap();
        fs::write(
            fixture.0.join("events").join("private.json"),
            "not consulted",
        )
        .unwrap();
        let records = read_store(&fixture.0).unwrap();
        assert_eq!(
            records
                .iter()
                .map(|record| record.id.as_str())
                .collect::<Vec<_>>(),
            ["decl.a", "decl.b", "pref.c", "oper.b"]
        );
        assert_eq!(records[2].class, "preference");
    }

    #[test]
    fn rejects_wrong_class_wrong_id_duplicate_ids_and_bad_names() {
        let fixture = Fixture::new();
        fixture.put("declarative", "decl.a.json", "structural", "decl.a");
        assert_eq!(
            read_store(&fixture.0).err(),
            Some("legacy memory record identity does not match its path")
        );
        fixture.put("declarative", "decl.a.json", "declarative", "decl.b");
        assert_eq!(
            read_store(&fixture.0).err(),
            Some("legacy memory record identity does not match its path")
        );
        fixture.put("declarative", "decl.a.json", "declarative", "decl.a");
        fixture.put("preferences", "decl.a.json", "preference", "decl.a");
        assert_eq!(
            read_store(&fixture.0).err(),
            Some("legacy memory store contains duplicate record IDs")
        );
        fs::remove_file(fixture.0.join("records/preferences/decl.a.json")).unwrap();
        fixture.put("preferences", "PREF.json", "preference", "pref");
        assert_eq!(
            read_store(&fixture.0).err(),
            Some("legacy memory store contains a noncanonical record filename")
        );
    }

    #[test]
    fn fails_closed_on_bad_layout_and_bounds() {
        let fixture = Fixture::new();
        let unknown = fixture.0.join("records/preference");
        fs::create_dir(&unknown).unwrap();
        assert_eq!(
            read_store(&fixture.0).err(),
            Some("legacy memory store contains a noncanonical class directory")
        );
        fs::remove_dir(&unknown).unwrap();
        let dir = fixture.0.join("records/declarative");
        fs::create_dir(&dir).unwrap();
        let path = dir.join("big.json");
        fs::write(&path, vec![0; MAX_RECORD_BYTES + 1]).unwrap();
        assert_eq!(
            read_store(&fixture.0).err(),
            Some("legacy memory record exceeds its byte budget")
        );
        fs::write(&path, [0; 2]).unwrap();
        assert_eq!(
            read_record(&path, 1).err(),
            Some("legacy memory store exceeds its total byte budget")
        );
        assert_eq!(
            record_ids(&dir, 0).err(),
            Some("legacy memory store exceeds its record count budget")
        );
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert_eq!(
            read_store(&fixture.0).err(),
            Some("legacy memory record path is not a regular file")
        );
    }

    #[cfg(unix)]
    #[test]
    fn rejects_root_class_and_dangling_file_symlinks() {
        use std::os::unix::fs::symlink;

        let fixture = Fixture::new();
        let outside = Fixture::new();
        outside.put("preferences", "pref.c.json", "preference", "pref.c");

        let link_root = fixture.0.join("link");
        symlink(&outside.0, &link_root).unwrap();
        assert!(read_store(&link_root).is_err());
        let class = fixture.0.join("records/preferences");
        symlink(outside.0.join("records/preferences"), &class).unwrap();
        assert!(read_store(&fixture.0).is_err());
        fs::remove_file(&class).unwrap();
        fs::create_dir(&class).unwrap();
        symlink(outside.0.join("missing"), class.join("pref.c.json")).unwrap();
        assert_eq!(
            read_store(&fixture.0).err(),
            Some("legacy memory record path is not a regular file")
        );
    }
}
