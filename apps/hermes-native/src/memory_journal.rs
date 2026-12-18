//! Filesystem boundary for the shared, read-only journal verification.
pub use doofus_core::memory_journal::DEFAULT_HISTORY_VERSIONS;
pub use doofus_core::memory_journal::{history, inspect};

pub fn read(root: &std::path::Path) -> Result<Vec<u8>, &'static str> {
    let path = root
        .join(".doofus")
        .join("memory")
        .join("events")
        .join("events.jsonl");
    crate::memory_store_read::read_project_json(
        &path,
        doofus_core::memory_journal::JOURNAL_BYTE_LIMIT,
    )
}
