//! Bounded traversal of explicit relative ECMAScript imports at one Git commit.

use crate::{
    context_code_facts::Language,
    context_code_index::CommittedSourceIndex,
    context_rust_modules::{Corpus, Unit},
    context_script,
};
use serde::Serialize;
use std::{
    collections::{BTreeSet, VecDeque},
    path::Path,
};

const MAX_FILES: usize = 24;
const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_DEPTH: usize = 8;
const MAX_IMPORTS: usize = 512;

#[derive(Default, Serialize)]
pub(crate) struct ImportScan {
    indexed_files: usize,
    incomplete: bool,
    skipped: usize,
}

fn dialect(path: &str) -> Option<Language> {
    if path.ends_with(".d.ts") || path.ends_with(".d.mts") || path.ends_with(".d.cts") {
        return None;
    }
    Language::for_path(path).filter(|kind| {
        matches!(
            kind,
            Language::JavaScript | Language::TypeScript | Language::Tsx
        )
    })
}

pub(crate) fn explicit_relative(specifier: &str) -> bool {
    (specifier.starts_with("./") || specifier.starts_with("../"))
        && specifier.len() <= 240
        && specifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.'))
        && dialect(specifier).is_some()
}

pub(crate) fn target_path(importer: &str, specifier: &str) -> Option<String> {
    if !explicit_relative(specifier) {
        return None;
    }
    let parent = importer.rsplit_once('/').map(|(dir, _)| dir);
    let mut parts = parent
        .into_iter()
        .flat_map(|dir| dir.split('/'))
        .collect::<Vec<_>>();
    for part in specifier.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop()?;
            }
            "" | "node_modules" | ".git" => return None,
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

pub(crate) fn load(
    root: &Path,
    revision: &str,
    entry: &str,
    language: Language,
    follow_imports: bool,
) -> Result<Corpus, &'static str> {
    let mut git = CommittedSourceIndex::open_script(root, revision, entry, follow_imports)?;
    let mut pending = VecDeque::from([(entry.to_owned(), 0)]);
    let mut seen = BTreeSet::from([entry.to_owned()]);
    let mut units = Vec::new();
    let mut remaining = MAX_BYTES;
    let mut considered = 0;
    let mut scan = ImportScan::default();
    while let Some((path, depth)) = pending.pop_front() {
        let Some(file) = git.read(&path, remaining)? else {
            if depth == 0 {
                return Err("code graph entry file exceeds the source byte budget");
            }
            scan.skipped += 1;
            continue;
        };
        remaining -= file.text.len();
        let kind = if depth == 0 {
            language
        } else {
            dialect(&path).ok_or("invalid imported ECMAScript source path")?
        };
        let (symbols, calls, facts) =
            match context_script::module_facts(&file.text, kind, follow_imports) {
                Ok(facts) => facts,
                Err(reason) if depth == 0 => return Err(reason),
                Err(_) => {
                    scan.skipped += 1;
                    continue;
                }
            };
        for import in facts.imports.values() {
            considered += 1;
            if considered > MAX_IMPORTS {
                scan.skipped += 1;
                break;
            }
            let Some(target) = target_path(&path, &import.specifier) else {
                scan.skipped += 1;
                continue;
            };
            if seen.contains(&target) {
                continue;
            }
            if depth >= MAX_DEPTH || seen.len() >= MAX_FILES || !git.contains(&target) {
                scan.skipped += 1;
                continue;
            }
            seen.insert(target.clone());
            pending.push_back((target, depth + 1));
        }
        units.push(Unit {
            module: if depth == 0 { String::new() } else { path },
            file,
            symbols,
            calls,
            imports: None,
            script: follow_imports.then_some(facts),
        });
    }
    scan.indexed_files = units.len();
    scan.incomplete = scan.skipped > 0;
    Ok(Corpus {
        revision: git.finish()?,
        language,
        units,
        scan: None,
        import_scan: follow_imports.then_some(scan),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_specifiers_are_relative_explicit_and_stay_in_git_tree() {
        assert_eq!(
            target_path("src/app.ts", "../shared/ui.tsx").as_deref(),
            Some("shared/ui.tsx")
        );
        assert_eq!(
            target_path("src/app.ts", "./sub/run.mjs").as_deref(),
            Some("src/sub/run.mjs")
        );
        for spec in [
            "react",
            "./util",
            "./index.d.ts",
            "./util.js?raw",
            "file:/util.js",
            "../../outside.js",
            "./x//y.ts",
            "./node_modules/p/index.js",
            r"./hid\u0064en.js",
        ] {
            assert_eq!(target_path("src/app.ts", spec), None, "{spec}");
        }
    }
}
