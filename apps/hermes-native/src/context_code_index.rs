//! Bounded text and syntax-only symbol search over exact committed Git code.

use crate::context_code_facts::Language;
use crate::context_rust_calls::{self, CallSite};
use crate::context_rust_symbols::{self, Symbol, SymbolKind};
use crate::provenance_scan::{canonical_path, exact_commit, git, is_object_id, local_git_command};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Stdio};

const MAX_REQUEST_BYTES: usize = 4096;
const MAX_QUERY_BYTES: usize = 256;
const MAX_TREE_BYTES: usize = 4 * 1024 * 1024;
const MAX_FILES: usize = 2048;
const MAX_FILE_BYTES: usize = 256 * 1024;
const MAX_TOTAL_BYTES: usize = 16 * 1024 * 1024;
const MAX_EXCERPT_BYTES: usize = 384;
const DEFAULT_LIMIT: usize = 25;
const MAX_LIMIT: usize = 100;
const BAD_TREE: &str = "committed code index received malformed Git tree data";
const BAD_BLOB: &str = "committed code index could not read an exact local Git blob";

#[derive(Clone, Copy, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    #[default]
    Text,
    RustSymbols,
    RustCalls,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema_version: u8,
    query: String,
    #[serde(default)]
    mode: Mode,
    symbol_kind: Option<SymbolKind>,
    enclosing_function: Option<String>,
    path_prefix: Option<String>,
    limit: Option<usize>,
    #[serde(default = "default_case_sensitive")]
    case_sensitive: bool,
}

fn default_case_sensitive() -> bool {
    true
}

impl Request {
    fn validate(&self) -> Result<(), &'static str> {
        if self.schema_version != 1 {
            return Err("unsupported committed code index request schema");
        }
        if self.query.len() > MAX_QUERY_BYTES || self.query.chars().any(char::is_control) {
            return Err("committed code index requires a bounded single-line literal query");
        }
        if self.query.trim().is_empty() {
            match self.mode {
                Mode::Text => {
                    return Err(
                        "committed code index requires a bounded single-line literal query",
                    );
                }
                Mode::RustSymbols | Mode::RustCalls if self.path_prefix.is_none() => {
                    return Err("empty structural enumeration requires an explicit path prefix");
                }
                Mode::RustSymbols | Mode::RustCalls => {}
            }
        }
        if self.symbol_kind.is_some() && self.mode != Mode::RustSymbols {
            return Err("symbol kind filtering requires Rust symbol search mode");
        }
        if let Some(name) = &self.enclosing_function {
            if self.mode != Mode::RustCalls {
                return Err("enclosing function filtering requires Rust call search mode");
            }
            if name.trim().is_empty()
                || name.len() > MAX_QUERY_BYTES
                || name.chars().any(char::is_control)
            {
                return Err("invalid enclosing function name");
            }
        }
        if !(1..=MAX_LIMIT).contains(&self.limit.unwrap_or(DEFAULT_LIMIT)) {
            return Err("committed code index result limit must be between 1 and 100");
        }
        if let Some(prefix) = &self.path_prefix {
            index_path(prefix.as_bytes())
                .map_err(|_| "committed code index path prefix is not canonical")?;
        }
        Ok(())
    }
}

#[derive(Serialize)]
struct ResultSet<'a> {
    schema_version: u8,
    revision: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    mode: Option<Mode>,
    matches: Vec<Match<'a>>,
    files_examined: usize,
    skipped_files: usize,
    scan_truncated: bool,
    results_truncated: bool,
}

#[derive(Serialize)]
struct Match<'a> {
    path: &'a str,
    blob_oid: &'a str,
    line: usize,
    /// One-based UTF-8 byte column, not a grapheme or UI display width.
    column: usize,
    excerpt: String,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    detail: Option<StructuralMatch>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum StructuralMatch {
    Symbol(Symbol),
    Call(CallSite),
}

impl StructuralMatch {
    fn identity(&self) -> (proc_macro2::LineColumn, &str, &str) {
        match self {
            Self::Symbol(symbol) => (symbol.start, &symbol.name, &symbol.qualified_name),
            Self::Call(call) => (call.start, &call.name, &call.written_path),
        }
    }

    fn in_scope(&self, request: &Request) -> bool {
        match self {
            Self::Symbol(symbol) => request.symbol_kind.is_none_or(|kind| kind == symbol.kind),
            Self::Call(call) => request
                .enclosing_function
                .as_ref()
                .is_none_or(|name| call.enclosing_function.as_ref() == Some(name)),
        }
    }
}

fn structural_entries(source: &str, mode: Mode) -> Result<Vec<StructuralMatch>, ()> {
    match mode {
        Mode::RustSymbols => Ok(context_rust_symbols::extract(source)?
            .into_iter()
            .map(StructuralMatch::Symbol)
            .collect()),
        Mode::RustCalls => Ok(context_rust_calls::extract(source)?
            .into_iter()
            .map(StructuralMatch::Call)
            .collect()),
        Mode::Text => Err(()),
    }
}

struct Blob<'a> {
    path: &'a str,
    oid: &'a str,
}

fn index_path(path: &[u8]) -> Result<&str, &'static str> {
    let path = canonical_path(path)?;
    if path
        .chars()
        .any(|character| matches!(character, ':' | '<' | '>' | '"' | '|' | '?' | '*'))
        || path.split('/').any(|segment| segment.ends_with(['.', ' ']))
    {
        return Err("committed code index path is not canonical");
    }
    Ok(path)
}

fn code_path(path: &[u8]) -> bool {
    let name = path.rsplit(|&byte| byte == b'/').next().unwrap_or_default();
    if matches!(name, b"Dockerfile" | b"Makefile" | b"CMakeLists.txt") {
        return true;
    }
    // Restrict to selected code/build languages. Generic text, JSON/YAML,
    // environment files, and deployment credentials are not index inputs.
    let Some(dot) = name.iter().rposition(|&byte| byte == b'.') else {
        return false;
    };
    [
        b"rs".as_slice(),
        b"py",
        b"js",
        b"jsx",
        b"mjs",
        b"cjs",
        b"ts",
        b"tsx",
        b"mts",
        b"cts",
        b"go",
        b"java",
        b"kt",
        b"kts",
        b"c",
        b"h",
        b"cc",
        b"hh",
        b"cpp",
        b"hpp",
        b"cxx",
        b"cs",
        b"swift",
        b"rb",
        b"php",
        b"sh",
        b"bash",
        b"ps1",
        b"psm1",
        b"lua",
        b"zig",
        b"vue",
        b"svelte",
        b"css",
        b"scss",
        b"html",
        b"sql",
        b"wgsl",
    ]
    .iter()
    .any(|extension| name[dot + 1..].eq_ignore_ascii_case(extension))
}

fn in_scope(path: &str, prefix: Option<&str>) -> bool {
    prefix.is_none_or(|prefix| {
        path == prefix
            || path
                .strip_prefix(prefix)
                .is_some_and(|suffix| suffix.starts_with('/'))
    })
}

fn tree_blobs<'a>(
    tree: &'a [u8],
    hash_len: usize,
    prefix: Option<&str>,
    mode: Mode,
) -> Result<Vec<Blob<'a>>, &'static str> {
    if tree.is_empty() {
        return Ok(Vec::new());
    }
    let records = tree.strip_suffix(b"\0").ok_or(BAD_TREE)?;
    let mut blobs = Vec::new();
    for record in records.split(|&byte| byte == b'\0') {
        let tab = record
            .iter()
            .position(|&byte| byte == b'\t')
            .ok_or(BAD_TREE)?;
        let path = &record[tab + 1..];
        let selected = match mode {
            Mode::Text => code_path(path),
            Mode::RustSymbols | Mode::RustCalls => {
                path.len() >= 3 && path[path.len() - 3..].eq_ignore_ascii_case(b".rs")
            }
        };
        if !selected {
            continue;
        }
        let mut fields = record[..tab].split(|&byte| byte == b' ');
        let mode = fields.next().ok_or(BAD_TREE)?;
        let kind = fields.next().ok_or(BAD_TREE)?;
        let oid = fields.next().ok_or(BAD_TREE)?;
        if fields.next().is_some() || !is_object_id(oid, hash_len) {
            return Err(BAD_TREE);
        }
        if !matches!(mode, b"100644" | b"100755") || kind != b"blob" {
            // Never treat symlink targets or Git links as source content.
            continue;
        }
        let path = index_path(path)?;
        if in_scope(path, prefix) {
            blobs.push(Blob {
                path,
                oid: std::str::from_utf8(oid).map_err(|_| BAD_TREE)?,
            });
        }
    }
    blobs.sort_unstable_by_key(|blob| blob.path);
    if blobs.windows(2).any(|pair| pair[0].path == pair[1].path) {
        return Err(BAD_TREE);
    }
    Ok(blobs)
}

struct ObjectReader {
    child: Child,
    input: Option<ChildStdin>,
    output: BufReader<ChildStdout>,
}

impl ObjectReader {
    fn start(root: &Path) -> Result<Self, &'static str> {
        let mut child = local_git_command(root, &["cat-file", "--batch-command"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| BAD_BLOB)?;
        match (child.stdin.take(), child.stdout.take()) {
            (Some(input), Some(output)) => Ok(Self {
                child,
                input: Some(input),
                output: BufReader::new(output),
            }),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                Err(BAD_BLOB)
            }
        }
    }

    fn request(&mut self, command: &str, oid: &str) -> Result<usize, &'static str> {
        let input = self.input.as_mut().ok_or(BAD_BLOB)?;
        writeln!(input, "{command} {oid}").map_err(|_| BAD_BLOB)?;
        input.flush().map_err(|_| BAD_BLOB)?;
        let mut header = Vec::new();
        self.output
            .by_ref()
            .take(128)
            .read_until(b'\n', &mut header)
            .map_err(|_| BAD_BLOB)?;
        let header = header.strip_suffix(b"\n").ok_or(BAD_BLOB)?;
        let header = std::str::from_utf8(header).map_err(|_| BAD_BLOB)?;
        let mut words = header.split(' ');
        if words.next() != Some(oid) || words.next() != Some("blob") {
            return Err(BAD_BLOB);
        }
        let size = words
            .next()
            .filter(|value| !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|value| value.parse::<usize>().ok())
            .ok_or(BAD_BLOB)?;
        if words.next().is_some() {
            return Err(BAD_BLOB);
        }
        Ok(size)
    }

    fn read_blob(&mut self, oid: &str, size: usize) -> Result<Vec<u8>, &'static str> {
        if self.request("contents", oid)? != size {
            return Err(BAD_BLOB);
        }
        let mut bytes = vec![0; size];
        self.output.read_exact(&mut bytes).map_err(|_| BAD_BLOB)?;
        let mut separator = [0];
        self.output
            .read_exact(&mut separator)
            .map_err(|_| BAD_BLOB)?;
        if separator != [b'\n'] {
            return Err(BAD_BLOB);
        }
        Ok(bytes)
    }

    fn finish(mut self) -> Result<(), &'static str> {
        drop(self.input.take());
        if self.child.wait().is_ok_and(|status| status.success()) {
            Ok(())
        } else {
            Err(BAD_BLOB)
        }
    }
}

impl Drop for ObjectReader {
    fn drop(&mut self) {
        if self.input.take().is_some() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

fn for_search(text: &str, case_sensitive: bool) -> Cow<'_, str> {
    if case_sensitive {
        Cow::Borrowed(text)
    } else {
        // ASCII lowercasing does not change UTF-8 byte positions.
        Cow::Owned(text.to_ascii_lowercase())
    }
}

fn excerpt(line: &str, offset: usize) -> String {
    let mut start = offset.saturating_sub(80);
    while !line.is_char_boundary(start) {
        start -= 1;
    }
    let mut end = line.len().min(start + MAX_EXCERPT_BYTES);
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    line[start..end].to_owned()
}

/// Catalog committed Rust files, opening source bytes only when requested.
pub(crate) struct CommittedSourceIndex {
    pub revision: String,
    paths: BTreeMap<String, String>,
    objects: ObjectReader,
}

pub(crate) struct CommittedSourceFile {
    pub path: String,
    pub blob: String,
    pub text: String,
}

impl CommittedSourceIndex {
    pub(crate) fn open(
        root: &Path,
        revision: &str,
        crate_root: &str,
        follow_modules: bool,
    ) -> Result<Self, &'static str> {
        let mode = match Language::for_path(crate_root) {
            Some(Language::Rust) => Mode::RustSymbols,
            Some(_) if !follow_modules => Mode::Text,
            _ => {
                return Err(
                    "code graph requires an explicit committed source file in a supported language",
                );
            }
        };
        let prefix = if follow_modules {
            crate_root.rsplit_once('/').map(|(directory, _)| directory)
        } else {
            Some(crate_root)
        };
        Self::open_scoped(root, revision, crate_root, prefix, mode)
    }

    pub(crate) fn open_relative_sources(
        root: &Path,
        revision: &str,
        entry: &str,
        follow_imports: bool,
    ) -> Result<Self, &'static str> {
        Self::open_scoped(
            root,
            revision,
            entry,
            (!follow_imports).then_some(entry),
            Mode::Text,
        )
    }

    fn open_scoped(
        root: &Path,
        revision: &str,
        entry: &str,
        prefix: Option<&str>,
        mode: Mode,
    ) -> Result<Self, &'static str> {
        index_path(entry.as_bytes())?;
        let (root, hash_len, revision) = exact_commit(root, revision)?;
        let mut args = vec![
            "--literal-pathspecs",
            "ls-tree",
            "-r",
            "-z",
            "--full-tree",
            &revision,
        ];
        if let Some(prefix) = prefix {
            args.extend(["--", prefix]);
        }
        let tree = git(&root, &args, MAX_TREE_BYTES, BAD_TREE)?;
        let paths = tree_blobs(&tree, hash_len, prefix, mode)?
            .into_iter()
            .map(|blob| (blob.path.to_owned(), blob.oid.to_owned()))
            .collect::<BTreeMap<_, _>>();
        if !paths.contains_key(entry) {
            return Err("code graph entry file is unavailable");
        }
        let objects = ObjectReader::start(&root)?;
        Ok(Self {
            revision,
            paths,
            objects,
        })
    }

    pub(crate) fn contains(&self, path: &str) -> bool {
        self.paths.contains_key(path)
    }

    pub(crate) fn read(
        &mut self,
        path: &str,
        total_remaining: usize,
    ) -> Result<Option<CommittedSourceFile>, &'static str> {
        let blob = self
            .paths
            .get(path)
            .ok_or("code graph source file is unavailable")?;
        let size = self.objects.request("info", blob)?;
        if size > MAX_FILE_BYTES || size > total_remaining {
            return Ok(None);
        }
        let text = String::from_utf8(self.objects.read_blob(blob, size)?)
            .map_err(|_| "code graph source file is not UTF-8")?;
        if text
            .chars()
            .any(|character| character.is_control() && !matches!(character, '\t' | '\r' | '\n'))
        {
            return Err("code graph source file contains unsupported control characters");
        }
        Ok(Some(CommittedSourceFile {
            path: path.into(),
            blob: blob.clone(),
            text,
        }))
    }

    pub(crate) fn finish(self) -> Result<String, &'static str> {
        self.objects.finish()?;
        Ok(self.revision)
    }
}

/// Search source bytes from one exact Git commit, never dirty files, refs,
/// replacement objects, lazy fetch, or another worktree. This is an operator
/// read operation, not a persistent catalog or permission grant.
pub fn run(
    root: &Path,
    revision: &str,
    input: impl Read,
    mut output: impl Write,
) -> Result<(), &'static str> {
    let mut data = Vec::new();
    input
        .take((MAX_REQUEST_BYTES + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|_| "committed code index request could not be read")?;
    if data.len() > MAX_REQUEST_BYTES {
        return Err("committed code index request exceeds its byte budget");
    }
    let request: Request =
        serde_json::from_slice(&data).map_err(|_| "invalid committed code index request")?;
    request.validate()?;

    let (root, hash_len, revision) = exact_commit(root, revision)?;
    let mut args = vec![
        "--literal-pathspecs",
        "ls-tree",
        "-r",
        "-z",
        "--full-tree",
        &revision,
    ];
    if let Some(path) = &request.path_prefix {
        args.extend(["--", path]);
    }
    let tree = git(
        &root,
        &args,
        MAX_TREE_BYTES,
        "committed code index tree unavailable or over its byte budget",
    )?;
    let blobs = tree_blobs(
        &tree,
        hash_len,
        request.path_prefix.as_deref(),
        request.mode,
    )?;
    let mut results = ResultSet {
        schema_version: 1,
        revision: &revision,
        mode: (request.mode != Mode::Text).then_some(request.mode),
        matches: Vec::new(),
        files_examined: 0,
        skipped_files: 0,
        scan_truncated: blobs.len() > MAX_FILES,
        results_truncated: false,
    };

    if !blobs.is_empty() {
        let limit = request.limit.unwrap_or(DEFAULT_LIMIT);
        let query_text = if request.mode != Mode::Text {
            request.query.trim()
        } else {
            &request.query
        };
        let query = for_search(query_text, request.case_sensitive);
        let mut objects = ObjectReader::start(&root)?;
        let mut total_bytes = 0;
        for blob in blobs.iter().take(MAX_FILES) {
            let size = objects.request("info", blob.oid)?;
            if size > MAX_FILE_BYTES {
                results.scan_truncated = true;
                results.skipped_files += 1;
                continue;
            }
            if size > MAX_TOTAL_BYTES - total_bytes {
                results.scan_truncated = true;
                break;
            }
            total_bytes += size;
            let bytes = objects.read_blob(blob.oid, size)?;
            let Ok(text) = String::from_utf8(bytes) else {
                results.skipped_files += 1;
                continue;
            };
            if text
                .chars()
                .any(|character| character.is_control() && !matches!(character, '\t' | '\r' | '\n'))
            {
                results.skipped_files += 1;
                continue;
            }
            if request.mode != Mode::Text {
                let Ok(entries) = structural_entries(&text, request.mode) else {
                    results.skipped_files += 1;
                    continue;
                };
                results.files_examined += 1;
                let lines = text.lines().collect::<Vec<_>>();
                for entry in entries {
                    let (location, name, searchable) = entry.identity();
                    if !entry.in_scope(&request)
                        || !for_search(searchable, request.case_sensitive).contains(query.as_ref())
                    {
                        continue;
                    }
                    let Some(line) = location
                        .line
                        .checked_sub(1)
                        .and_then(|index| lines.get(index))
                    else {
                        results.scan_truncated = true;
                        continue;
                    };
                    let Some(column) = context_rust_symbols::utf8_column(location, name, line)
                    else {
                        results.scan_truncated = true;
                        continue;
                    };
                    if results.matches.len() == limit {
                        results.results_truncated = true;
                        break;
                    }
                    results.matches.push(Match {
                        path: blob.path,
                        blob_oid: blob.oid,
                        line: location.line,
                        column,
                        excerpt: excerpt(line, column - 1),
                        detail: Some(entry),
                    });
                }
                if results.results_truncated {
                    break;
                }
                continue;
            }
            results.files_examined += 1;
            let searchable = for_search(&text, request.case_sensitive);
            for (line_number, (line, haystack)) in text.lines().zip(searchable.lines()).enumerate()
            {
                let Some(offset) = haystack.find(query.as_ref()) else {
                    continue;
                };
                if results.matches.len() == limit {
                    results.results_truncated = true;
                    break;
                }
                results.matches.push(Match {
                    path: blob.path,
                    blob_oid: blob.oid,
                    line: line_number + 1,
                    column: offset + 1,
                    excerpt: excerpt(line, offset),
                    detail: None,
                });
            }
            if results.results_truncated {
                break;
            }
        }
        objects.finish()?;
    }

    serde_json::to_writer(&mut output, &results)
        .map_err(|_| "committed code index report could not be written")?;
    output
        .write_all(b"\n")
        .map_err(|_| "committed code index report could not be written")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static NEXT_REPO: AtomicUsize = AtomicUsize::new(0);

    struct Repo(PathBuf);

    impl Repo {
        fn new(format: &str) -> Self {
            let epoch = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "doofus-code-index-{}-{epoch}-{}",
                std::process::id(),
                NEXT_REPO.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            let repo = Self(path);
            repo.git(&["init", &format!("--object-format={format}")]);
            repo
        }

        fn git(&self, args: &[&str]) -> String {
            let bytes = git(&self.0, args, 4096, "test Git command failed").unwrap();
            String::from_utf8(bytes).unwrap().trim().to_owned()
        }

        fn write(&self, path: &str, text: impl AsRef<[u8]>) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn stage(&self) {
            self.git(&["add", "-A"]);
        }

        fn commit(&self) -> String {
            self.git(&[
                "-c",
                "user.name=Doofus Test",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "-m",
                "fixed code index fixture",
            ]);
            self.git(&["rev-parse", "HEAD"])
        }

        fn search(&self, revision: &str, request: Value) -> Value {
            query(&self.0, revision, request).unwrap()
        }
    }

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn query(root: &Path, revision: &str, request: Value) -> Result<Value, &'static str> {
        let input = serde_json::to_vec(&request).unwrap();
        let mut output = Vec::new();
        run(root, revision, input.as_slice(), &mut output)?;
        Ok(serde_json::from_slice(&output).unwrap())
    }

    #[test]
    fn finds_exact_committed_lines_and_blob_identity_not_worktree_or_replacement() {
        let repo = Repo::new("sha1");
        repo.write("src/main.rs", "fn stable() {}\n// café Needle starter\n");
        repo.write("src/skip.txt", "Needle hidden");
        repo.stage();
        let commit = repo.commit();
        let oid = repo.git(&["rev-parse", "HEAD:src/main.rs"]);
        repo.write("src/main.rs", "Needle later commit\n");
        repo.stage();
        let replacement = repo.commit();
        repo.git(&["replace", &commit, &replacement]);
        repo.write("src/main.rs", "Needle dirty\n");
        let found = repo.search(
            &commit.to_ascii_uppercase(),
            json!({
                "schema_version":1,"query":"needle","case_sensitive":false
            }),
        );
        assert_eq!(found["revision"], commit);
        assert_eq!(
            found["matches"],
            json!([{
                "path":"src/main.rs","line":2,"column":10,"excerpt":"// café Needle starter","blob_oid":oid
            }])
        );
        assert_eq!(found["files_examined"], 1);
        assert_eq!(found["scan_truncated"], false);
        assert_eq!(found["results_truncated"], false);
        assert!(
            repo.search(&commit, json!({"schema_version":1,"query":"needle"}))["matches"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn scopes_at_segments_and_accepts_exact_file_and_literal_directory_names() {
        let repo = Repo::new("sha1");
        for path in [
            "a/main.rs",
            "a/nested/b.js",
            "aa/peer.py",
            "a[b]/literal.rs",
        ] {
            repo.write(path, "Needle marker");
        }
        repo.stage();
        let commit = repo.commit();
        for (prefix, expected) in [
            ("a", vec!["a/main.rs", "a/nested/b.js"]),
            ("a/main.rs", vec!["a/main.rs"]),
            ("a[b]", vec!["a[b]/literal.rs"]),
            ("missing", vec![]),
        ] {
            let found = repo.search(
                &commit,
                json!({
                    "schema_version":1,"query":"Needle","path_prefix":prefix
                }),
            );
            let paths: Vec<_> = found["matches"]
                .as_array()
                .unwrap()
                .iter()
                .map(|hit| hit["path"].as_str().unwrap())
                .collect();
            assert_eq!(paths, expected, "{prefix}");
        }
    }

    #[test]
    fn ignores_symlink_blobs_and_records_over_budget_or_nontext_code() {
        let repo = Repo::new("sha1");
        repo.write("src/huge.rs", vec![b'x'; MAX_FILE_BYTES + 1]);
        repo.write("src/binary.rs", b"Needle\0other");
        repo.write("src/valid.rs", "Needle here");
        repo.stage();
        let target = repo.git(&["rev-parse", ":src/valid.rs"]);
        repo.git(&[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("120000,{target},fake.rs"),
        ]);
        let commit = repo.commit();
        let found = repo.search(&commit, json!({"schema_version":1,"query":"Needle"}));
        assert_eq!(found["files_examined"], 1);
        assert_eq!(found["skipped_files"], 2);
        assert_eq!(found["scan_truncated"], true);
        assert_eq!(found["matches"].as_array().unwrap().len(), 1);
        assert_eq!(found["matches"][0]["path"], "src/valid.rs");
    }

    #[test]
    fn truncates_match_count_without_splitting_utf8_excerpt_boundaries() {
        let repo = Repo::new("sha256");
        let prefix = "ø".repeat(100);
        repo.write("z.js", "needle\nneedle second\n");
        repo.write("a.rs", format!("{prefix}needle\n"));
        repo.stage();
        let commit = repo.commit();
        let found = repo.search(
            &commit,
            json!({"schema_version":1,"query":"needle","limit":1}),
        );
        assert_eq!(found["revision"].as_str().unwrap().len(), 64);
        assert_eq!(found["matches"][0]["path"], "a.rs");
        assert_eq!(found["matches"][0]["column"], 201);
        assert!(
            found["matches"][0]["excerpt"]
                .as_str()
                .unwrap()
                .ends_with("needle")
        );
        assert_eq!(found["results_truncated"], true);
        let no_extra = repo.search(
            &commit,
            json!({
                "schema_version":1,"query":"needle","limit":1,"path_prefix":"a.rs"
            }),
        );
        assert_eq!(no_extra["results_truncated"], false);
    }

    #[test]
    fn rejects_revision_aliases_noncommits_wrong_root_and_invalid_request() {
        let repo = Repo::new("sha1");
        repo.write("src/test.rs", "needle");
        repo.stage();
        let commit = repo.commit();
        let blob = repo.git(&["rev-parse", "HEAD:src/test.rs"]);
        for revision in ["HEAD", "main", &commit[..8], &blob] {
            assert!(
                query(
                    &repo.0,
                    revision,
                    json!({"schema_version":1,"query":"needle"})
                )
                .is_err()
            );
        }
        assert!(
            query(
                &repo.0.join("src"),
                &commit,
                json!({"schema_version":1,"query":"needle"})
            )
            .is_err()
        );
        for bad in [
            json!({"schema_version":2,"query":"needle"}),
            json!({"schema_version":1,"query":"need\nle"}),
            json!({"schema_version":1,"query":"needle","path_prefix":"../src"}),
            json!({"schema_version":1,"query":"needle","path_prefix":"C:/src"}),
            json!({"schema_version":1,"query":"needle","limit":0}),
            json!({"schema_version":1,"query":"needle","ignored":true}),
        ] {
            assert!(query(&repo.0, &commit, bad).is_err());
        }
    }
}
