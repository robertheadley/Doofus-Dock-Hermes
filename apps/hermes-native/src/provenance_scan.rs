//! Read-only collection of selected provenance inputs from an exact Git tree.
//!
//! Working-tree contents are not consulted for evidence. Symlinks, submodule
//! entries and arbitrary source files are not opened by this collector.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const MAX_TREE_BYTES: usize = 4 * 1024 * 1024;
const MAX_FILES: usize = 128;
const MAX_TOTAL_BYTES: usize = 4 * 1024 * 1024;
const MAX_MANIFEST_BYTES: usize = 65_536;
const MAX_LEGAL_TEXT_BYTES: usize = 32_768;
const MAX_PATH_BYTES: usize = 1024;
const MAX_CHANGED_PATHS: usize = 4096;

/// A selected regular blob from the exact committed tree.
#[derive(Debug, Eq, PartialEq)]
pub struct ScanEntry {
    pub path: String,
    pub kind: &'static str,
    pub text: String,
}

/// Read only selected manifest and legal-text blobs from the submitted commit.
///
/// The revision must be a full object ID of the repository's storage hash
/// type and name a commit, not a ref, tag, or worktree. Requiring the exact
/// worktree root prevents discovery from accidentally scanning its parent.
/// No network transport, lazy object fetch, or replacement objects are allowed.
/// Any selected entry that cannot be read, decoded, or collected within the
/// budgets makes the scan incomplete and returns an error, not partial evidence.
pub fn scan(root: &Path, revision: &str) -> Result<Vec<ScanEntry>, &'static str> {
    let (root, hash_len, revision) = exact_commit(root, revision)?;
    let tree = git(
        &root,
        &["ls-tree", "-r", "-z", "--full-tree", &revision],
        MAX_TREE_BYTES,
        "provenance scan tree is unavailable or exceeds its byte budget",
    )?;
    let selected = tree_entries(&tree, hash_len)?;

    let mut total = 0;
    let mut entries = Vec::with_capacity(selected.len());
    for blob in selected {
        let size = git(
            &root,
            &["cat-file", "-s", blob.oid],
            32,
            "provenance scan blob size is unavailable",
        )?;
        let size = git_line(&size)?
            .parse::<usize>()
            .map_err(|_| "provenance scan blob size is invalid")?;
        if size > blob.byte_limit {
            return Err("provenance scan file exceeds its byte budget");
        }
        if size > MAX_TOTAL_BYTES - total {
            return Err("provenance scan exceeds its total blob byte budget");
        }
        let bytes = git(
            &root,
            &["cat-file", "blob", blob.oid],
            size,
            "provenance scan blob is unavailable or differs from its declared size",
        )?;
        if bytes.len() != size {
            return Err("provenance scan blob differs from its declared size");
        }
        let text =
            String::from_utf8(bytes).map_err(|_| "provenance scan selected file is not UTF-8")?;
        total += size;
        entries.push(ScanEntry {
            path: blob.path.to_owned(),
            kind: blob.kind,
            text,
        });
    }
    Ok(entries)
}

/// List exact changed paths between two local commits in one worktree.
///
/// Base must be an ancestor of the revision. Disabling rename detection
/// reports both sides of a move, including the removed path. A missing,
/// malformed, or oversized result is an error rather than a partial path set.
pub fn changed_paths(root: &Path, base: &str, revision: &str) -> Result<Vec<String>, &'static str> {
    check_revision_syntax(base)?;
    check_revision_syntax(revision)?;
    let (root, hash_len) = worktree(root)?;
    let base = validated_commit(&root, base, hash_len)?;
    let revision = validated_commit(&root, revision, hash_len)?;
    git(
        &root,
        &["merge-base", "--is-ancestor", &base, &revision],
        0,
        "provenance scan could not verify a local ancestor base",
    )?;
    let diff = git(
        &root,
        &[
            "diff-tree",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--ignore-submodules=none",
            "--no-relative",
            "--no-commit-id",
            "--name-only",
            "-r",
            "-z",
            &base,
            &revision,
            "--",
        ],
        MAX_TREE_BYTES,
        "provenance scan changed paths are unavailable or exceed their byte budget",
    )?;
    if diff.is_empty() {
        return Ok(Vec::new());
    }
    let paths = diff
        .strip_suffix(b"\0")
        .ok_or("provenance scan changed path output is incomplete")?;
    let mut all = Vec::new();
    for path in paths.split(|&byte| byte == b'\0') {
        if all.len() == MAX_CHANGED_PATHS {
            return Err("provenance scan exceeds its changed path budget");
        }
        all.push(canonical_path(path)?.to_owned());
    }
    all.sort_unstable();
    if all.windows(2).any(|pair| pair[0] == pair[1]) {
        return Err("provenance scan returned duplicate changed paths");
    }
    Ok(all)
}

pub(crate) fn exact_commit(
    root: &Path,
    revision: &str,
) -> Result<(PathBuf, usize, String), &'static str> {
    check_revision_syntax(revision)?;
    let (root, hash_len) = worktree(root)?;
    let revision = validated_commit(&root, revision, hash_len)?;
    Ok((root, hash_len, revision))
}

/// Resolve the checked-out commit once for a user-initiated picker. Callers
/// must keep the returned object ID, never pass HEAD to an evidence scan.
pub(crate) fn pin_checked_out_commit(root: &Path) -> Result<String, &'static str> {
    if !root.is_absolute() {
        return Err("Choose the absolute local Git worktree root.");
    }
    let (root, hash_len) = worktree(root)?;
    let output = git(
        &root,
        &["rev-parse", "--verify", "HEAD"],
        66,
        "The selected worktree has no checked-out commit.",
    )?;
    let revision = git_line(&output)?;
    check_revision_syntax(revision)?;
    validated_commit(&root, revision, hash_len)
}

fn check_revision_syntax(revision: &str) -> Result<(), &'static str> {
    if !matches!(revision.len(), 40 | 64) || !is_object_id(revision.as_bytes(), revision.len()) {
        return Err("provenance scan requires a full Git commit hash");
    }
    Ok(())
}

pub(crate) fn worktree(root: &Path) -> Result<(PathBuf, usize), &'static str> {
    if !fs::symlink_metadata(root).is_ok_and(|metadata| metadata.is_dir()) {
        return Err("provenance scan requires a real worktree root");
    }
    let root = root
        .canonicalize()
        .map_err(|_| "provenance scan worktree root is unavailable")?;
    let reported_root = git(
        &root,
        &["rev-parse", "--show-toplevel"],
        32_768,
        "Git worktree root lookup failed",
    )?;
    if !Path::new(git_line(&reported_root)?)
        .canonicalize()
        .is_ok_and(|reported| reported == root)
    {
        return Err("provenance scan requires the exact Git worktree root");
    }
    let format = git(
        &root,
        &["rev-parse", "--show-object-format"],
        16,
        "Git object format lookup failed",
    )?;
    let hash_len = match git_line(&format)? {
        "sha1" => 40,
        "sha256" => 64,
        _ => return Err("unsupported Git object format for provenance scan"),
    };
    Ok((root, hash_len))
}

fn validated_commit(root: &Path, revision: &str, hash_len: usize) -> Result<String, &'static str> {
    if revision.len() != hash_len {
        return Err("provenance scan hash does not match the Git object format");
    }
    let revision = revision.to_ascii_lowercase();
    let revision_kind = git(
        root,
        &["cat-file", "-t", &revision],
        16,
        "provenance scan commit is not available locally",
    )?;
    if git_line(&revision_kind)? != "commit" {
        return Err("provenance scan object must be a Git commit");
    }
    Ok(revision)
}

pub(crate) fn canonical_path(path: &[u8]) -> Result<&str, &'static str> {
    if path.len() > MAX_PATH_BYTES {
        return Err("provenance scan path exceeds its byte budget");
    }
    let path = std::str::from_utf8(path).map_err(|_| "provenance scan path is not UTF-8")?;
    if path
        .chars()
        .any(|character| character.is_control() || character == '\\')
        || path.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return Err("provenance scan path is not canonical");
    }
    Ok(path)
}

struct TreeBlob<'a> {
    path: &'a str,
    oid: &'a str,
    kind: &'static str,
    byte_limit: usize,
}

fn tree_entries(tree: &[u8], hash_len: usize) -> Result<Vec<TreeBlob<'_>>, &'static str> {
    let mut selected = Vec::new();
    if tree.is_empty() {
        return Ok(selected);
    }
    let records = tree
        .strip_suffix(b"\0")
        .ok_or("provenance scan tree output is incomplete")?;
    for record in records.split(|&byte| byte == b'\0') {
        let tab = record
            .iter()
            .position(|&byte| byte == b'\t')
            .ok_or("provenance scan tree record is malformed")?;
        let path = &record[tab + 1..];
        let basename = path.rsplit(|&byte| byte == b'/').next().unwrap_or_default();
        let Some((kind, byte_limit)) = classify(basename) else {
            continue;
        };
        let mut fields = record[..tab].split(|&byte| byte == b' ');
        let mode = fields.next();
        let object = fields.next();
        let oid = fields.next();
        if fields.next().is_some() || oid.is_none_or(|oid| !is_object_id(oid, hash_len)) {
            return Err("provenance scan tree record is malformed");
        }
        if !matches!(mode, Some(b"100644" | b"100755")) || object != Some(b"blob") {
            // An otherwise selected path can be a symlink or gitlink. Do not
            // dereference it or read its link target as if it were legal text.
            continue;
        }
        let path = canonical_path(path)?;
        if selected.len() == MAX_FILES {
            return Err("provenance scan exceeds its selected file budget");
        }
        let oid = oid
            .and_then(|value| std::str::from_utf8(value).ok())
            .ok_or("provenance scan tree record is malformed")?;
        selected.push(TreeBlob {
            path,
            oid,
            kind,
            byte_limit,
        });
    }
    selected.sort_unstable_by(|left, right| left.path.cmp(right.path));
    if selected.windows(2).any(|pair| pair[0].path == pair[1].path) {
        return Err("provenance scan tree contains duplicate selected paths");
    }
    Ok(selected)
}

fn classify(basename: &[u8]) -> Option<(&'static str, usize)> {
    match basename {
        b"package.json" => return Some(("package_json", MAX_MANIFEST_BYTES)),
        b"composer.json" => return Some(("composer_json", MAX_MANIFEST_BYTES)),
        _ => {}
    }
    let stem = [b".txt".as_slice(), b".md".as_slice()]
        .into_iter()
        .find_map(|suffix| {
            let start = basename.len().checked_sub(suffix.len())?;
            basename[start..]
                .eq_ignore_ascii_case(suffix)
                .then_some(&basename[..start])
        })
        .unwrap_or(basename);
    [
        (b"LICENSE".as_slice(), "license_file"),
        (b"COPYING".as_slice(), "copying_file"),
        (b"NOTICE".as_slice(), "notice_file"),
    ]
    .into_iter()
    .find_map(|(name, kind)| {
        stem.eq_ignore_ascii_case(name)
            .then_some((kind, MAX_LEGAL_TEXT_BYTES))
    })
}

pub(crate) fn is_object_id(value: &[u8], hash_len: usize) -> bool {
    value.len() == hash_len && value.iter().all(u8::is_ascii_hexdigit)
}

fn git_line(bytes: &[u8]) -> Result<&str, &'static str> {
    let bytes = bytes
        .strip_suffix(b"\r\n")
        .or_else(|| bytes.strip_suffix(b"\n"))
        .ok_or("provenance scan Git output is incomplete")?;
    std::str::from_utf8(bytes).map_err(|_| "provenance scan Git output is not UTF-8")
}

pub(crate) fn git(
    root: &Path,
    args: &[&str],
    max_output: usize,
    error: &'static str,
) -> Result<Vec<u8>, &'static str> {
    let mut command = local_git_command(root, args);
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());

    let mut child = command.spawn().map_err(|_| error)?;
    let mut bytes = Vec::new();
    let read = child.stdout.take().ok_or(error).and_then(|stdout| {
        stdout
            .take((max_output + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| error)
    });
    if read.is_err() || bytes.len() > max_output {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    if !child.wait().is_ok_and(|status| status.success()) {
        return Err(error);
    }
    Ok(bytes)
}

/// Construct a Git command anchored to a separately verified local worktree.
pub(crate) fn local_git_command(root: &Path, args: &[&str]) -> Command {
    let mut command = Command::new("git");
    // Select the repository only via its verified directory, never an
    // inherited GIT_DIR, GIT_WORK_TREE, alternate index, or config override.
    for (name, _) in std::env::vars_os() {
        if name
            .to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("GIT_")
        {
            command.env_remove(name);
        }
    }
    command
        .current_dir(root)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env(
            "GIT_GRAFT_FILE",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .arg("-c")
        .arg("core.fsmonitor=false")
        .args(args);
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_REPO: AtomicUsize = AtomicUsize::new(0);

    struct Repo(PathBuf);

    impl Repo {
        fn new(format: &str) -> Self {
            let epoch = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "doofus-provenance-scan-{}-{epoch}-{}",
                std::process::id(),
                NEXT_REPO.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            let repo = Self(path);
            repo.exec(&["init", &format!("--object-format={format}")]);
            repo
        }

        fn exec(&self, args: &[&str]) -> String {
            let output = git(&self.0, args, 4096, "fixture Git command failed").unwrap();
            String::from_utf8(output).unwrap().trim_end().to_owned()
        }

        fn commit(&self) -> String {
            self.exec(&[
                "-c",
                "user.name=Doofus Test",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "-m",
                "fixture commit",
            ]);
            self.exec(&["rev-parse", "HEAD"])
        }

        fn write(&self, path: &str, text: impl AsRef<[u8]>) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_committed_regular_blobs_in_order_and_ignores_dirty_content() {
        let repo = Repo::new("sha1");
        repo.write("z/package.json", r#"{"license":"MIT"}"#);
        repo.write("a/composer.json", "{}");
        repo.write("LICENSE.txt", "committed license");
        repo.write("COPYING", "committed copying");
        repo.write("docs/NOTICE.MD", "committed notice");
        repo.write("docs/NOTICE.md.exe", "ignored suffix");
        repo.write("code.rs", "ignored source");
        repo.exec(&["-c", "core.autocrlf=false", "add", "."]);
        let first = repo.commit();
        let oid = repo.exec(&["rev-parse", "HEAD:LICENSE.txt"]);
        repo.exec(&[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("120000,{oid},sym/LICENSE"),
        ]);
        repo.exec(&[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{first},sub/NOTICE"),
        ]);
        let revision = repo.commit();

        repo.write("LICENSE.txt", "dirty content should never be returned");
        repo.write("ignored/NOTICE", "untracked");
        let entries = scan(&repo.0, &revision).unwrap();
        assert_eq!(
            entries
                .iter()
                .map(|entry| (entry.path.as_str(), entry.kind))
                .collect::<Vec<_>>(),
            [
                ("COPYING", "copying_file"),
                ("LICENSE.txt", "license_file"),
                ("a/composer.json", "composer_json"),
                ("docs/NOTICE.MD", "notice_file"),
                ("z/package.json", "package_json"),
            ]
        );
        assert_eq!(entries[1].text, "committed license");
        assert_eq!(entries[4].text, r#"{"license":"MIT"}"#);
    }

    #[test]
    fn requires_exact_worktree_and_commit_object_and_disables_replacement_refs() {
        let repo = Repo::new("sha1");
        repo.write("nested/package.json", "{}");
        repo.exec(&["add", "."]);
        let original = repo.commit();
        let blob = repo.exec(&["rev-parse", "HEAD:nested/package.json"]);
        repo.write("nested/package.json", r#"{"license":"ISC"}"#);
        repo.exec(&["add", "."]);
        let alternate = repo.commit();
        // The scanner ignores replacement configuration; create the replacement
        // ref via update-ref because the shared fixture helper disables it.
        repo.exec(&[
            "update-ref",
            &format!("refs/replace/{original}"),
            &alternate,
        ]);
        assert_eq!(scan(&repo.0, &original).unwrap()[0].text, "{}");
        assert!(scan(&repo.0.join("nested"), &original).is_err());
        assert!(scan(&repo.0, &blob).is_err());
        assert!(scan(&repo.0, "HEAD").is_err());
        assert!(scan(&repo.0, "../main").is_err());
        assert!(scan(&repo.0, &original[..12]).is_err());
        assert!(scan(&repo.0, &"0".repeat(64)).is_err());
    }

    #[test]
    fn pins_head_once_without_accepting_parent_worktrees_or_dirty_files() {
        let repo = Repo::new("sha1");
        assert!(pin_checked_out_commit(&repo.0).is_err());
        assert!(pin_checked_out_commit(Path::new(".")).is_err());
        repo.write("nested/package.json", "{}");
        repo.exec(&["add", "."]);
        let original = repo.commit();
        let pinned = pin_checked_out_commit(&repo.0).unwrap();
        assert_eq!(pinned, original);
        assert!(pin_checked_out_commit(&repo.0.join("nested")).is_err());
        repo.write("nested/package.json", r#"{"license":"ISC"}"#);
        assert_eq!(pin_checked_out_commit(&repo.0).unwrap(), pinned);
        repo.exec(&["add", "."]);
        let newer = repo.commit();
        assert_eq!(pin_checked_out_commit(&repo.0).unwrap(), newer);
        assert_eq!(scan(&repo.0, &pinned).unwrap()[0].text, "{}");
        repo.exec(&["checkout", "--detach", &pinned]);
        assert_eq!(pin_checked_out_commit(&repo.0).unwrap(), original);
    }

    #[test]
    fn supports_full_sha256_commit_hashes() {
        let repo = Repo::new("sha256");
        repo.write("package.json", "{}");
        repo.exec(&["add", "."]);
        let revision = repo.commit();
        assert_eq!(revision.len(), 64);
        assert_eq!(pin_checked_out_commit(&repo.0).unwrap(), revision);
        assert_eq!(scan(&repo.0, &revision).unwrap()[0].kind, "package_json");
    }

    #[test]
    fn fails_closed_on_oversized_or_invalid_selected_files() {
        let repo = Repo::new("sha1");
        repo.write("package.json", "{}");
        repo.write("LICENSE", vec![b'x'; MAX_LEGAL_TEXT_BYTES + 1]);
        repo.exec(&["add", "."]);
        let revision = repo.commit();
        assert_eq!(
            scan(&repo.0, &revision),
            Err("provenance scan file exceeds its byte budget")
        );
        repo.write("LICENSE", [0xff]);
        repo.exec(&["add", "."]);
        let revision = repo.commit();
        assert_eq!(
            scan(&repo.0, &revision),
            Err("provenance scan selected file is not UTF-8")
        );
    }

    #[test]
    fn rejects_more_than_the_selected_file_budget_and_truncated_tree() {
        let repo = Repo::new("sha1");
        for number in 0..=MAX_FILES {
            repo.write(&format!("path-{number}/NOTICE"), "notice");
        }
        repo.exec(&["add", "."]);
        let revision = repo.commit();
        assert_eq!(
            scan(&repo.0, &revision),
            Err("provenance scan exceeds its selected file budget")
        );
        assert!(tree_entries(b"100644 blob omitted\tLICENSE", 40).is_err());
    }
    #[test]
    fn changed_paths_includes_deletions_and_both_sides_of_a_rename() {
        let repo = Repo::new("sha1");
        repo.write("remove.rs", "old");
        repo.write("old.rs", "old");
        repo.write("leave.rs", "same");
        repo.exec(&["add", "."]);
        let base = repo.commit();
        repo.exec(&["rm", "--quiet", "remove.rs"]);
        repo.exec(&["mv", "old.rs", "new.rs"]);
        repo.write("add.rs", "new");
        repo.exec(&["add", "add.rs"]);
        let revision = repo.commit();
        repo.write("untracked.rs", "ignored");
        assert_eq!(
            changed_paths(&repo.0, &base, &revision).unwrap(),
            ["add.rs", "new.rs", "old.rs", "remove.rs"]
        );
        assert!(changed_paths(&repo.0, &revision, &base).is_err());
        assert!(changed_paths(&repo.0, "HEAD", &revision).is_err());
        assert!(changed_paths(&repo.0, &base, &base).unwrap().is_empty());
    }

    #[test]
    fn refuses_partial_evidence_when_the_total_blob_budget_is_exhausted() {
        let repo = Repo::new("sha1");
        let exact_limit = vec![b' '; MAX_MANIFEST_BYTES];
        for number in 0..=(MAX_TOTAL_BYTES / MAX_MANIFEST_BYTES) {
            repo.write(&format!("path-{number}/package.json"), &exact_limit);
        }
        repo.exec(&["add", "."]);
        let revision = repo.commit();
        assert_eq!(
            scan(&repo.0, &revision),
            Err("provenance scan exceeds its total blob byte budget")
        );
    }
}
