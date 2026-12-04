//! Tree-sitter Python syntax facts. The indexed program is never executed.

use crate::context_code_facts::{CallSite, Dispatch, ModuleFacts, NamedImport, Symbol, SymbolKind};
use crate::context_python_modules::{explicit_relative, identifier};
use crate::context_tree_sitter::{MAX_VISITS, Source, collect_names, parse, walk};
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

const MAX_WRITTEN_PATH: usize = 512;
const BOUNDS: &str = "Python syntax walk exceeded its bounds";

fn import_from(
    statement: Node<'_>,
    source: &Source<'_>,
    budget: &mut usize,
    bindings: &mut BTreeSet<String>,
    imports: &mut BTreeMap<String, NamedImport>,
) -> Result<(), &'static str> {
    let specifier = statement
        .child_by_field_name("module_name")
        .filter(|module| module.kind() == "relative_import")
        .and_then(|module| source.text(module))
        .filter(|module| explicit_relative(module));
    let Some(specifier) = specifier else {
        return collect_names(statement, source, budget, bindings).map_err(|_| BOUNDS);
    };
    let declaration = source.location(statement.start_position()).ok_or(BOUNDS)?;
    let mut cursor = statement.walk();
    for item in statement.children_by_field_name("name", &mut cursor) {
        *budget = budget.checked_sub(1).ok_or(BOUNDS)?;
        let (name, local) = if item.kind() == "aliased_import" {
            (
                item.child_by_field_name("name"),
                item.child_by_field_name("alias"),
            )
        } else {
            (Some(item), Some(item))
        };
        if let (Some(name), Some(local)) = (
            name.and_then(|node| source.text(node)),
            local.and_then(|node| source.text(node)),
        ) && identifier(name)
            && identifier(local)
        {
            let binding = NamedImport {
                local: local.into(),
                imported: name.into(),
                specifier: specifier.into(),
                declaration,
                target: None,
            };
            if imports.insert(local.into(), binding).is_some() {
                bindings.insert(local.into());
            }
        } else {
            collect_names(item, source, budget, bindings).map_err(|_| BOUNDS)?;
        }
    }
    Ok(())
}

fn body_nodes(
    body: Node<'_>,
    source: &Source<'_>,
    budget: &mut usize,
    names: &mut BTreeSet<String>,
) -> Result<Vec<CallSite>, ()> {
    let mut calls = Vec::new();
    let mut bindings = Vec::new();
    walk(body, budget, |node| {
        match node.kind() {
            "function_definition" | "class_definition" => {
                // A nested declaration binds a name, but its body is not
                // part of a module-level function's call-site inventory.
                bindings.extend(node.child_by_field_name("name"));
                return false;
            }
            "decorated_definition" => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    if matches!(child.kind(), "function_definition" | "class_definition") {
                        bindings.extend(child.child_by_field_name("name"));
                    }
                }
                return false;
            }
            "lambda" | "string" | "comment" => return false,
            "assignment" | "augmented_assignment" | "for_statement" | "for_in_clause" => {
                bindings.extend(node.child_by_field_name("left"));
            }
            "named_expression" => bindings.extend(node.child_by_field_name("name")),
            "except_clause" => bindings.extend(node.child_by_field_name("alias")),
            "as_pattern"
            | "global_statement"
            | "nonlocal_statement"
            | "delete_statement"
            | "import_statement"
            | "import_from_statement"
            | "case_pattern"
            | "type_alias_statement" => bindings.push(node),
            "call" => {
                if let Some(callee) = node.child_by_field_name("function") {
                    let ident = match callee.kind() {
                        "identifier" => Some((callee, Dispatch::PythonLocalName)),
                        "attribute" => callee
                            .child_by_field_name("attribute")
                            .map(|name| (name, Dispatch::PythonAttribute)),
                        _ => None,
                    };
                    if let Some((ident, dispatch)) = ident
                        && let (Some(name), Some(path), Some(start)) = (
                            source.text(ident),
                            source.text(callee),
                            source.location(ident.start_position()),
                        )
                        && path.len() <= MAX_WRITTEN_PATH
                        && !path.chars().any(char::is_control)
                    {
                        calls.push(CallSite {
                            name: name.into(),
                            written_path: path.into(),
                            enclosing_function: None,
                            enclosing_impl_trait: None,
                            written_self_type: None,
                            dispatch,
                            start,
                            free_function_start: None,
                        });
                    }
                }
            }
            _ => {}
        }
        true
    })?;
    for binding in bindings {
        collect_names(binding, source, budget, names)?;
    }
    Ok(calls)
}

#[cfg(test)]
fn extract(text: &str) -> Result<(Vec<Symbol>, Vec<CallSite>), &'static str> {
    let (symbols, sites, _) = module_facts(text, false)?;
    Ok((symbols, sites))
}

pub(crate) fn module_facts(
    text: &str,
    follow_imports: bool,
) -> Result<(Vec<Symbol>, Vec<CallSite>, ModuleFacts), &'static str> {
    let (source, tree) = parse(text, &tree_sitter_python::LANGUAGE.into())?;
    let root = tree.root_node();

    let mut budget = MAX_VISITS;
    let mut module_bindings = BTreeSet::new();
    let mut facts = ModuleFacts::default();
    // Python normalizes identifier spellings; without a normalization pass,
    // a non-ASCII identifier could alias an otherwise plain imported name.
    let mut bindings_opaque = false;
    let mut normalized_opaque = false;
    let check_normalization = follow_imports && !text.is_ascii();
    if check_normalization || text.contains('*') || (follow_imports && text.contains("global")) {
        let mut globals = Vec::new();
        walk(root, &mut budget, |node| match node.kind() {
            "identifier" => {
                normalized_opaque |=
                    check_normalization && source.text(node).is_some_and(|name| !name.is_ascii());
                false
            }
            "wildcard_import" => {
                bindings_opaque = true;
                false
            }
            "global_statement" if follow_imports => {
                globals.push(node);
                false
            }
            "comment" | "string" => false,
            _ => !bindings_opaque,
        })
        .map_err(|_| BOUNDS)?;
        for node in globals {
            collect_names(node, &source, &mut budget, &mut module_bindings).map_err(|_| BOUNDS)?;
        }
    }
    let mut cursor = root.walk();
    let statements = root.named_children(&mut cursor).collect::<Vec<_>>();
    for &statement in &statements {
        budget = budget.checked_sub(1).ok_or(BOUNDS)?;
        if statement.kind() == "import_from_statement"
            && follow_imports
            && !bindings_opaque
            && !normalized_opaque
        {
            import_from(
                statement,
                &source,
                &mut budget,
                &mut module_bindings,
                &mut facts.imports,
            )?;
            continue;
        }
        if statement.kind() != "function_definition" {
            // Conservative: module-level syntax outside top-level functions
            // can rebind names. Seeing a name there prevents promotion.
            collect_names(statement, &source, &mut budget, &mut module_bindings)
                .map_err(|_| "Python syntax walk exceeded its bounds")?;
        }
    }
    // A later local function declaration can compete with an import binding.
    for statement in &statements {
        if statement.kind() == "function_definition"
            && let Some(name) = statement
                .child_by_field_name("name")
                .and_then(|node| source.text(node))
            && facts.imports.contains_key(name)
        {
            module_bindings.insert(name.into());
        }
    }
    // Do not follow imports already known to be unsafe even if no call uses them.
    facts.imports.retain(|name, _| {
        !bindings_opaque && !normalized_opaque && !module_bindings.contains(name)
    });
    let mut symbols = Vec::new();
    let mut sites = Vec::new();
    for function in statements
        .into_iter()
        .filter(|node| node.kind() == "function_definition")
    {
        let bad = "could not verify a Python function location";
        let ident = function.child_by_field_name("name").ok_or(bad)?;
        let name = source.text(ident).ok_or(bad)?;
        let start = source.location(ident.start_position()).ok_or(bad)?;
        let body = function.child_by_field_name("body").ok_or(bad)?;
        let region_start = source.location(function.start_position()).ok_or(bad)?;
        let region_end = source.location(function.end_position()).ok_or(bad)?;
        let mut local_names = BTreeSet::new();
        for field in ["parameters", "type_parameters"] {
            if let Some(parameters) = function.child_by_field_name(field) {
                collect_names(parameters, &source, &mut budget, &mut local_names)
                    .map_err(|_| "Python syntax walk exceeded its bounds")?;
            }
        }
        for mut call in body_nodes(body, &source, &mut budget, &mut local_names)
            .map_err(|_| "Python syntax walk exceeded its bounds")?
        {
            call.enclosing_function = Some(name.into());
            call.free_function_start = Some(start);
            if matches!(call.dispatch, Dispatch::PythonLocalName)
                && (bindings_opaque
                    || local_names.contains(&call.name)
                    || module_bindings.contains(&call.name))
            {
                call.dispatch = Dispatch::PythonPossibleShadow;
            }
            sites.push(call);
        }
        if follow_imports
            && !bindings_opaque
            && !normalized_opaque
            && identifier(name)
            && !module_bindings.contains(name)
        {
            facts.exports.insert(name.into());
        }
        symbols.push(Symbol {
            name: name.into(),
            qualified_name: name.into(),
            kind: SymbolKind::Function,
            declared_trait: None,
            start,
            region: Some((region_start, region_end)),
        });
    }
    sites.sort_by_key(|call| call.start);
    Ok((symbols, sites, facts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_imports_only_expose_unshadowed_named_bindings() {
        let code = "from ..shared import (render as view, validate)\n\
                    from external import other\n\
                    def run():\n    view()\n    validate()\n    other()\n\
                    def shadow(view):\n    view()\n";
        let (_, calls, facts) = module_facts(code, true).unwrap();
        assert_eq!(
            facts.imports.keys().map(String::as_str).collect::<Vec<_>>(),
            ["validate", "view"]
        );
        assert_eq!(facts.imports["view"].specifier, "..shared");
        assert_eq!(facts.imports["view"].imported, "render");
        assert!(matches!(calls[0].dispatch, Dispatch::PythonLocalName));
        assert!(matches!(calls[1].dispatch, Dispatch::PythonLocalName));
        assert!(matches!(calls[2].dispatch, Dispatch::PythonPossibleShadow));
        assert!(matches!(calls[3].dispatch, Dispatch::PythonPossibleShadow));
        for prefix in [
            "if guard:\n    from mystery import *\n",
            "def mutate():\n    global view\n    view = other\n",
            "K = 1\n",
        ] {
            let (_, calls, facts) = module_facts(&format!("{prefix}{code}"), true).unwrap();
            assert!(!facts.imports.contains_key("view"));
            assert!(matches!(calls[0].dispatch, Dispatch::PythonPossibleShadow));
        }
    }

    #[test]
    fn parses_async_functions_and_keeps_likely_shadows_unresolved() {
        let code = "def helper():\n    pass\n\nasync def run(callback):\n    await helper()\n    callback()\n    obj.read()\n    print('helper()')\n";
        let (symbols, calls) = extract(code).unwrap();
        assert_eq!(
            symbols
                .iter()
                .map(|symbol| symbol.name.as_str())
                .collect::<Vec<_>>(),
            ["helper", "run"]
        );
        assert_eq!(
            calls
                .iter()
                .map(|call| call.written_path.as_str())
                .collect::<Vec<_>>(),
            ["helper", "callback", "obj.read", "print"]
        );
        assert!(matches!(calls[0].dispatch, Dispatch::PythonLocalName));
        assert!(matches!(calls[1].dispatch, Dispatch::PythonPossibleShadow));
        assert!(matches!(calls[2].dispatch, Dispatch::PythonAttribute));
    }
}
