//! JavaScript and TypeScript syntax adapters for the shared Code Graph.

use crate::{
    context_code_facts::{CallSite, Dispatch, Language, Symbol, SymbolKind},
    context_tree_sitter::{MAX_VISITS, Source, collect_names, parse, walk},
};
use std::collections::BTreeSet;
use tree_sitter::Node;

const MAX_WRITTEN_PATH: usize = 512;
const BOUNDS: &str = "JavaScript/TypeScript syntax walk exceeded its bounds";

struct Function<'tree> {
    name: Node<'tree>,
    callable: Node<'tree>,
    region: Node<'tree>,
}

fn declarations<'tree>(
    root: Node<'tree>,
    source: &Source<'_>,
    budget: &mut usize,
    module: &mut BTreeSet<String>,
) -> Result<Vec<Function<'tree>>, &'static str> {
    let mut cursor = root.walk();
    let mut definitions = Vec::new();
    for statement in root.named_children(&mut cursor) {
        *budget = budget.checked_sub(1).ok_or(BOUNDS)?;
        let declaration = if statement.kind() == "export_statement" {
            if let Some(declaration) = statement.child_by_field_name("declaration") {
                declaration
            } else {
                let mut cursor = statement.walk();
                if statement
                    .named_children(&mut cursor)
                    .any(|child| child.kind() == "export_clause")
                {
                    continue;
                }
                statement
            }
        } else {
            statement
        };
        match declaration.kind() {
            "function_declaration" | "generator_function_declaration" => {
                if let Some(name) = declaration.child_by_field_name("name") {
                    definitions.push(Function {
                        name,
                        callable: declaration,
                        region: declaration,
                    });
                }
            }
            // Type-only signatures have no body and do not replace a later
            // implementation with the same name.
            "function_signature" => {}
            "lexical_declaration"
                if declaration
                    .child(0)
                    .is_some_and(|kind| kind.kind() == "const") =>
            {
                let mut cursor = declaration.walk();
                let declarators = declaration
                    .named_children(&mut cursor)
                    .filter(|node| node.kind() == "variable_declarator")
                    .collect::<Vec<_>>();
                let single = declarators.len() == 1;
                for item in declarators {
                    let name = item.child_by_field_name("name");
                    let value = item.child_by_field_name("value");
                    if let (Some(name), Some(value)) = (name, value)
                        && name.kind() == "identifier"
                        && matches!(
                            value.kind(),
                            "arrow_function" | "function_expression" | "generator_function"
                        )
                    {
                        definitions.push(Function {
                            name,
                            callable: value,
                            region: if single { declaration } else { item },
                        });
                    } else {
                        collect_names(item, source, budget, module).map_err(|_| BOUNDS)?;
                    }
                }
            }
            _ => collect_names(declaration, source, budget, module).map_err(|_| BOUNDS)?,
        }
    }
    Ok(definitions)
}

fn body_sites(
    body: Node<'_>,
    source: &Source<'_>,
    budget: &mut usize,
    local: &mut BTreeSet<String>,
) -> Result<(Vec<CallSite>, bool), &'static str> {
    let mut calls = Vec::new();
    let mut bindings = Vec::new();
    let mut opaque = false;
    walk(body, budget, |node| {
        match node.kind() {
            "function_declaration" | "generator_function_declaration" | "class_declaration" => {
                bindings.extend(node.child_by_field_name("name"));
                return false;
            }
            "function_expression"
            | "generator_function"
            | "arrow_function"
            | "method_definition"
            | "class"
            | "string"
            | "comment" => return false,
            "variable_declarator" => bindings.extend(node.child_by_field_name("name")),
            "assignment_expression" | "augmented_assignment_expression" | "for_in_statement" => {
                bindings.extend(node.child_by_field_name("left"));
            }
            "catch_clause" => bindings.extend(node.child_by_field_name("parameter")),
            "update_expression" => bindings.extend(node.child_by_field_name("argument")),
            "with_statement" => opaque = true,
            "call_expression" => {
                if let Some(callee) = node.child_by_field_name("function") {
                    let ident = match callee.kind() {
                        "identifier" => Some((callee, Dispatch::ScriptLocalName)),
                        "member_expression" => callee
                            .child_by_field_name("property")
                            .map(|name| (name, Dispatch::ScriptMember)),
                        _ => None,
                    };
                    if let Some((ident, dispatch)) = ident
                        && let (Some(name), Some(written), Some(start)) = (
                            source.text(ident),
                            source.text(callee),
                            source.location(ident.start_position()),
                        )
                        && written.len() <= MAX_WRITTEN_PATH
                        && !written.chars().any(char::is_control)
                    {
                        if matches!(dispatch, Dispatch::ScriptLocalName) && name == "eval" {
                            opaque = true;
                        }
                        calls.push(CallSite {
                            name: name.into(),
                            written_path: written.into(),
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
    })
    .map_err(|_| BOUNDS)?;
    for binding in bindings {
        collect_names(binding, source, budget, local).map_err(|_| BOUNDS)?;
    }
    Ok((calls, opaque))
}

pub(crate) fn extract(
    text: &str,
    dialect: Language,
) -> Result<(Vec<Symbol>, Vec<CallSite>), &'static str> {
    let grammar = match dialect {
        Language::JavaScript => tree_sitter_javascript::LANGUAGE,
        Language::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        Language::Tsx => tree_sitter_typescript::LANGUAGE_TSX,
        _ => return Err("unsupported ECMAScript syntax dialect"),
    };
    let (source, tree) = parse(text, &grammar.into())?;
    let mut budget = MAX_VISITS;
    let mut module = BTreeSet::new();
    let functions = declarations(tree.root_node(), &source, &mut budget, &mut module)?;
    let mut symbols = Vec::new();
    let mut sites = Vec::new();
    for item in functions {
        let bad = "could not verify a JavaScript/TypeScript function location";
        let name = source.text(item.name).ok_or(bad)?;
        let start = source.location(item.name.start_position()).ok_or(bad)?;
        let region_start = source.location(item.region.start_position()).ok_or(bad)?;
        let region_end = source.location(item.region.end_position()).ok_or(bad)?;
        let body = item.callable.child_by_field_name("body").ok_or(bad)?;
        let mut local = BTreeSet::new();
        for field in ["parameter", "parameters", "type_parameters", "name"] {
            if let Some(binding) = item.callable.child_by_field_name(field)
                && !(field == "name" && binding == item.name)
            {
                collect_names(binding, &source, &mut budget, &mut local).map_err(|_| BOUNDS)?;
            }
        }
        let (calls, opaque) = body_sites(body, &source, &mut budget, &mut local)?;
        for mut call in calls {
            call.enclosing_function = Some(name.into());
            call.free_function_start = Some(start);
            if matches!(call.dispatch, Dispatch::ScriptLocalName)
                && (opaque || local.contains(&call.name) || module.contains(&call.name))
            {
                call.dispatch = Dispatch::ScriptPossibleShadow;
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
    fn javascript_reports_exports_arrow_functions_and_whole_body_shadows() {
        let code = "export const café = () => 1;\nfunction run() { café(); }\nfunction shadow() { café(); var café = () => 1; }";
        let (symbols, calls) = extract(code, Language::JavaScript).unwrap();
        assert_eq!(
            symbols.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["café", "run", "shadow"]
        );
        assert!(matches!(calls[0].dispatch, Dispatch::ScriptLocalName));
        assert!(matches!(calls[1].dispatch, Dispatch::ScriptPossibleShadow));
    }

    #[test]
    fn typescript_accepts_real_definitions_but_not_overload_signatures_and_tsx_parses() {
        let code = "function load(x: number): number;\nfunction load(x: number) { return x; }\nexport const view = (x: number) => load(x);";
        let (symbols, calls) = extract(code, Language::TypeScript).unwrap();
        assert_eq!(
            symbols.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["load", "view"]
        );
        assert!(matches!(calls[0].dispatch, Dispatch::ScriptLocalName));
        let tsx = "const render = () => <span>{label()}</span>; function label() { return 'ok'; }";
        assert_eq!(extract(tsx, Language::Tsx).unwrap().1[0].name, "label");
        assert!(extract(tsx, Language::TypeScript).is_err());
    }
}
