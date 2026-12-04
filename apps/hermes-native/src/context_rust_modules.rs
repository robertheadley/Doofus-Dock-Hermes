//! Bounded conventional Rust module discovery, independent of the graph view.

use crate::{
    context_code_facts::Language,
    context_code_index::{CommittedSourceFile, CommittedSourceIndex},
    context_python,
    context_rust_calls::{self, CallSite},
    context_rust_imports::Imports,
    context_rust_symbols::{self, Symbol},
    context_script::ModuleFacts,
    context_script_modules::{self, ImportScan},
};
use serde::Serialize;
use std::collections::{BTreeSet, VecDeque};
use std::path::Path;
use syn::{Item, ext::IdentExt};

const MAX_FILES: usize = 24;
const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_DEPTH: usize = 8;
const MAX_DECLARATIONS: usize = 512;
const MAX_DIAGNOSTICS: usize = 32;

pub(crate) struct Unit {
    pub file: CommittedSourceFile,
    pub module: String,
    pub symbols: Vec<Symbol>,
    pub calls: Vec<CallSite>,
    pub imports: Option<Imports>,
    pub script: Option<ModuleFacts>,
}

pub(crate) struct Corpus {
    pub revision: String,
    pub language: Language,
    pub units: Vec<Unit>,
    pub scan: Option<ModuleScan>,
    pub import_scan: Option<ImportScan>,
}

#[derive(Default, Serialize)]
pub(crate) struct ModuleScan {
    pub indexed_files: usize,
    pub incomplete: bool,
    diagnostic_count: usize,
    diagnostics: Vec<Diagnostic>,
}

#[derive(Serialize)]
struct Diagnostic {
    module: String,
    declaring_path: String,
    declaring_blob_oid: String,
    declaration_line: usize,
    reason: &'static str,
}

struct Module {
    name: String,
    directory: String,
    depth: usize,
    line: usize,
    unsupported: bool,
}

fn append_path(base: &str, name: &str, separator: &str) -> String {
    if base.is_empty() {
        name.into()
    } else {
        format!("{base}{separator}{name}")
    }
}

fn declarations(
    items: &[Item],
    prefix: &str,
    directory: &str,
    depth: usize,
    pending: &mut Vec<Module>,
) {
    for item in items {
        let Item::Mod(module) = item else { continue };
        let name = append_path(prefix, &module.ident.to_string(), "::");
        let child_dir = append_path(directory, &module.ident.unraw().to_string(), "/");
        let unsupported = module.attrs.iter().any(|attribute| {
            ["path", "cfg", "cfg_attr"]
                .iter()
                .any(|name| attribute.path().is_ident(name))
        });
        let child_depth = depth + 1;
        match &module.content {
            Some((_, items)) if !unsupported && child_depth <= MAX_DEPTH => {
                declarations(items, &name, &child_dir, child_depth, pending);
            }
            _ => pending.push(Module {
                name,
                directory: child_dir,
                depth: child_depth,
                line: module.ident.span().start().line,
                unsupported,
            }),
        }
    }
}

impl ModuleScan {
    fn note(&mut self, file: &CommittedSourceFile, module: &Module, reason: &'static str) {
        self.incomplete = true;
        self.diagnostic_count += 1;
        if self.diagnostics.len() < MAX_DIAGNOSTICS {
            self.diagnostics.push(Diagnostic {
                module: module.name.clone(),
                declaring_path: file.path.clone(),
                declaring_blob_oid: file.blob.clone(),
                declaration_line: module.line,
                reason,
            });
        }
    }
}

struct PendingFile {
    path: String,
    module: String,
    directory: String,
    depth: usize,
    declaration: Option<(usize, Module)>,
}

pub(crate) fn load(
    root: &Path,
    revision: &str,
    crate_root: &str,
    follow: bool,
    follow_imports: bool,
) -> Result<Corpus, &'static str> {
    let language =
        Language::for_path(crate_root).ok_or("code graph source language is not supported")?;
    if !matches!(language, Language::Rust | Language::Python) {
        if follow {
            return Err("follow_modules is supported only for Rust Code Graph sources");
        }
        return context_script_modules::load(root, revision, crate_root, language, follow_imports);
    }
    if language == Language::Python {
        if follow || follow_imports {
            return Err(
                "module and import traversal are currently supported only for Rust Code Graph sources",
            );
        }
        let mut git = CommittedSourceIndex::open(root, revision, crate_root, false)?;
        let file = git
            .read(crate_root, MAX_BYTES)?
            .ok_or("code graph entry file exceeds the source byte budget")?;
        let (symbols, calls) = context_python::extract(&file.text)?;
        return Ok(Corpus {
            revision: git.finish()?,
            language,
            units: vec![Unit {
                file,
                module: String::new(),
                symbols,
                calls,
                imports: None,
                script: None,
            }],
            scan: None,
            import_scan: None,
        });
    }
    let mut git = CommittedSourceIndex::open(root, revision, crate_root, follow)?;
    let base = crate_root
        .rsplit_once('/')
        .map_or("", |(directory, _)| directory);
    let mut pending = VecDeque::from([PendingFile {
        path: crate_root.into(),
        module: String::new(),
        directory: base.into(),
        depth: 0,
        declaration: None,
    }]);
    let mut visited = BTreeSet::from([crate_root.to_owned()]);
    let mut scanned_declarations = 0;
    let mut remaining = MAX_BYTES;
    let mut units = Vec::<Unit>::new();
    let mut scan = ModuleScan::default();
    while let Some(candidate) = pending.pop_front() {
        let file = match git.read(&candidate.path, remaining)? {
            Some(file) => file,
            None => {
                let Some((parent, declaration)) = &candidate.declaration else {
                    return Err("code graph crate-root file exceeds the source byte budget");
                };
                scan.note(&units[*parent].file, declaration, "module_source_budget");
                continue;
            }
        };
        remaining -= file.text.len();
        let Ok(parsed) = context_rust_symbols::parse(&file.text) else {
            let Some((parent, declaration)) = &candidate.declaration else {
                return Err("code graph could not parse the selected Rust file within its bounds");
            };
            scan.note(
                &units[*parent].file,
                declaration,
                "module_parse_unavailable",
            );
            continue;
        };
        let calls = match context_rust_calls::from_parsed(&parsed) {
            Ok(calls) => calls,
            Err(()) => {
                let Some((parent, declaration)) = &candidate.declaration else {
                    return Err("code graph call walk exceeded its bounds");
                };
                scan.note(
                    &units[*parent].file,
                    declaration,
                    "module_parse_unavailable",
                );
                continue;
            }
        };
        let parent = units.len();
        if follow {
            let mut found = Vec::new();
            declarations(
                &parsed.items,
                &candidate.module,
                &candidate.directory,
                candidate.depth,
                &mut found,
            );
            for module in found {
                scanned_declarations += 1;
                if scanned_declarations > MAX_DECLARATIONS || module.depth > MAX_DEPTH {
                    scan.note(&file, &module, "module_discovery_budget");
                    if scanned_declarations > MAX_DECLARATIONS {
                        break;
                    }
                    continue;
                }
                if module.unsupported {
                    scan.note(&file, &module, "conditional_or_overridden_module");
                    continue;
                }
                let flat = format!("{}.rs", module.directory);
                let nested = format!("{}/mod.rs", module.directory);
                let path = match (git.contains(&flat), git.contains(&nested)) {
                    (true, false) => flat,
                    (false, true) => nested,
                    (true, true) => {
                        scan.note(&file, &module, "ambiguous_module_files");
                        continue;
                    }
                    (false, false) => {
                        scan.note(&file, &module, "module_file_unavailable");
                        continue;
                    }
                };
                if visited.len() == MAX_FILES {
                    scan.note(&file, &module, "module_discovery_budget");
                    continue;
                }
                if !visited.insert(path.clone()) {
                    scan.note(&file, &module, "duplicate_module_file");
                    continue;
                }
                pending.push_back(PendingFile {
                    path,
                    module: module.name.clone(),
                    directory: module.directory.clone(),
                    depth: module.depth,
                    declaration: Some((parent, module)),
                });
            }
        }
        units.push(Unit {
            file,
            module: candidate.module,
            symbols: context_rust_symbols::from_parsed(&parsed),
            calls,
            imports: follow_imports.then(|| Imports::from_parsed(&parsed)),
            script: None,
        });
    }
    scan.indexed_files = units.len();
    let revision = git.finish()?;
    Ok(Corpus {
        revision,
        language,
        units,
        scan: follow.then_some(scan),
        import_scan: None,
    })
}

pub(crate) fn qualified(module: &str, name: &str) -> String {
    append_path(module, name, "::")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inline_modules_scope_conventional_paths_but_not_overrides() {
        let file = context_rust_symbols::parse(
            r#"
            mod named { mod r#type; }
            #[path="../other.rs"] mod opaque;
            #[cfg(test)] mod maybe { mod nested; }
        "#,
        )
        .unwrap();
        let mut output = Vec::new();
        declarations(&file.items, "start", "src/start", 0, &mut output);
        assert_eq!(output[0].name, "start::named::r#type");
        assert_eq!(output[0].directory, "src/start/named/type");
        assert!(output[1].unsupported && output[2].unsupported);
        assert_eq!(output.len(), 3);
    }
}
