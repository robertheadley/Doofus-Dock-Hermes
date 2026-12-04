//! Shared, bounded source traversal for literal relative imports.

use crate::{
    context_code_facts::Language,
    context_code_index::CommittedSourceIndex,
    context_python, context_python_modules,
    context_rust_modules::{Corpus, Unit},
    context_script, context_script_modules,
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
    pub incomplete: bool,
    skipped: usize,
}

pub(crate) fn load(
    root: &Path,
    revision: &str,
    entry: &str,
    language: Language,
    follow_imports: bool,
) -> Result<Corpus, &'static str> {
    let mut git =
        CommittedSourceIndex::open_relative_sources(root, revision, entry, follow_imports)?;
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
        let kind = if depth == 0 || language == Language::Python {
            language
        } else {
            context_script_modules::dialect(&path)
                .ok_or("invalid imported ECMAScript source path")?
        };
        let parsed = match kind {
            Language::Python => context_python::module_facts(&file.text, follow_imports),
            _ => context_script::module_facts(&file.text, kind, follow_imports),
        };
        let (symbols, calls, mut facts) = match parsed {
            Ok(facts) => facts,
            Err(reason) if depth == 0 => return Err(reason),
            Err(_) => {
                scan.skipped += 1;
                continue;
            }
        };
        for import in facts.imports.values_mut() {
            considered += 1;
            if considered > MAX_IMPORTS {
                scan.skipped += 1;
                break;
            }
            let target = match kind {
                Language::Python => {
                    context_python_modules::target_path(&path, &import.specifier, |candidate| {
                        git.contains(candidate)
                    })
                }
                _ => context_script_modules::target_path(&path, &import.specifier)
                    .filter(|candidate| git.contains(candidate)),
            };
            let Some(target) = target else {
                scan.skipped += 1;
                continue;
            };
            if seen.contains(&target) {
                import.target = Some(target);
                continue;
            }
            if depth >= MAX_DEPTH || seen.len() >= MAX_FILES {
                scan.skipped += 1;
                continue;
            }
            import.target = Some(target.clone());
            seen.insert(target.clone());
            pending.push_back((target, depth + 1));
        }
        units.push(Unit {
            module: if depth == 0 { String::new() } else { path },
            file,
            symbols,
            calls,
            imports: None,
            named: follow_imports.then_some(facts),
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
