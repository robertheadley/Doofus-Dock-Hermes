//! Tree-sitter Python syntax facts. The indexed program is never executed.

use crate::context_code_facts::{CallSite, Dispatch, Symbol, SymbolKind};
use proc_macro2::LineColumn;
use std::{collections::BTreeSet, ops::ControlFlow};
use tree_sitter::{Node, ParseOptions, Parser, Point};

const MAX_VISITS: usize = 65_536;
const MAX_PARSE_CHECKS: usize = 100_000;
const MAX_WRITTEN_PATH: usize = 512;

struct Source<'a> {
    input: &'a str,
    lines: Vec<&'a str>,
}

impl<'a> Source<'a> {
    fn text(&self, node: Node<'_>) -> Option<&'a str> {
        node.utf8_text(self.input.as_bytes()).ok()
    }

    fn location(&self, point: Point) -> Option<LineColumn> {
        let line = self.lines.get(point.row)?;
        Some(LineColumn {
            line: point.row + 1,
            column: line.get(..point.column)?.chars().count(),
        })
    }
}

// Iterative traversal keeps deeply nested input away from the Rust stack.
// A false return from the visitor skips a subtree (e.g. a nested callable).
fn walk<'tree>(
    root: Node<'tree>,
    budget: &mut usize,
    mut visit: impl FnMut(Node<'tree>) -> bool,
) -> Result<(), ()> {
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        *budget = budget.checked_sub(1).ok_or(())?;
        if visit(node) {
            let mut cursor = node.walk();
            let children = node.named_children(&mut cursor).collect::<Vec<_>>();
            pending.extend(children.into_iter().rev());
        }
    }
    Ok(())
}

fn collect_names(
    node: Node<'_>,
    source: &Source<'_>,
    budget: &mut usize,
    names: &mut BTreeSet<String>,
) -> Result<(), ()> {
    walk(node, budget, |node| {
        if node.kind() == "identifier" {
            if let Some(name) = source.text(node) {
                names.insert(name.to_owned());
            }
            return false;
        }
        !matches!(node.kind(), "string" | "comment")
    })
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

pub(crate) fn extract(text: &str) -> Result<(Vec<Symbol>, Vec<CallSite>), &'static str> {
    let input = text.strip_prefix('\u{feff}').unwrap_or(text);
    let source = Source {
        input,
        lines: input.split('\n').collect(),
    };
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_python::LANGUAGE.into())
        .map_err(|_| "could not initialize the Python syntax adapter")?;
    let mut checks = 0;
    let mut progress = |_: &tree_sitter::ParseState| {
        checks += 1;
        if checks > MAX_PARSE_CHECKS {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let mut read = |offset, _| input.as_bytes().get(offset..).unwrap_or_default();
    let tree = parser
        .parse_with_options(
            &mut read,
            None,
            Some(ParseOptions::new().progress_callback(&mut progress)),
        )
        .ok_or("could not parse the selected Python file within its bounds")?;
    let root = tree.root_node();
    if root.has_error() {
        return Err("selected Python file contains unsupported or invalid syntax");
    }

    let mut budget = MAX_VISITS;
    let mut module_bindings = BTreeSet::new();
    let mut cursor = root.walk();
    let statements = root.named_children(&mut cursor).collect::<Vec<_>>();
    for &statement in &statements {
        if statement.kind() != "function_definition" {
            // Conservative: module-level syntax outside top-level functions
            // can rebind names. Seeing a name there prevents promotion.
            collect_names(statement, &source, &mut budget, &mut module_bindings)
                .map_err(|_| "Python syntax walk exceeded its bounds")?;
        }
    }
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
                && (local_names.contains(&call.name) || module_bindings.contains(&call.name))
            {
                call.dispatch = Dispatch::PythonPossibleShadow;
            }
            sites.push(call);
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
    Ok((symbols, sites))
}

#[cfg(test)]
mod tests {
    use super::*;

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
