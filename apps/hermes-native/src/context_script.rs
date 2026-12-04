//! JavaScript and TypeScript syntax adapters for the shared Code Graph.

use crate::{
    context_code_facts::{CallSite, Dispatch, Language, Symbol, SymbolKind},
    context_tree_sitter::{MAX_VISITS, Source, collect_names, parse, walk},
};
use proc_macro2::LineColumn;
use std::collections::{BTreeMap, BTreeSet};
use tree_sitter::Node;

const MAX_WRITTEN_PATH: usize = 512;
const BOUNDS: &str = "JavaScript/TypeScript syntax walk exceeded its bounds";

struct Function<'tree> {
    name: Node<'tree>,
    callable: Node<'tree>,
    region: Node<'tree>,
    exported: bool,
}

#[derive(Debug)]
pub(crate) struct NamedImport {
    pub local: String,
    pub imported: String,
    pub specifier: String,
    pub declaration: LineColumn,
}

#[derive(Default)]
pub(crate) struct ModuleFacts {
    pub exports: BTreeSet<String>,
    pub imports: BTreeMap<String, NamedImport>,
}

struct Declarations<'tree> {
    functions: Vec<Function<'tree>>,
    bindings: BTreeSet<String>,
    imports: BTreeMap<String, NamedImport>,
}

fn has_child(node: Node<'_>, kind: &str) -> bool {
    (0..node.child_count()).any(|index| node.child(index).is_some_and(|n| n.kind() == kind))
}

fn import_clause(
    statement: Node<'_>,
    source: &Source<'_>,
    budget: &mut usize,
    bindings: &mut BTreeSet<String>,
    imports: &mut BTreeMap<String, NamedImport>,
) -> Result<(), &'static str> {
    let specifier = statement
        .child_by_field_name("source")
        .and_then(|node| source.text(node))
        .and_then(|s| s.get(1..s.len().saturating_sub(1)))
        .filter(|s| crate::context_script_modules::explicit_relative(s));
    let span = source.location(statement.start_position()).ok_or(BOUNDS)?;
    let Some(specifier) = specifier
        .filter(|_| !has_child(statement, "type") && !has_child(statement, "import_attribute"))
    else {
        return collect_names(statement, source, budget, bindings).map_err(|_| BOUNDS);
    };
    let mut cursor = statement.walk();
    for clause in statement
        .named_children(&mut cursor)
        .filter(|node| node.kind() == "import_clause")
    {
        let mut cursor = clause.walk();
        for part in clause.named_children(&mut cursor) {
            if part.kind() != "named_imports" {
                collect_names(part, source, budget, bindings).map_err(|_| BOUNDS)?;
                continue;
            }
            let mut cursor = part.walk();
            for spec in part.named_children(&mut cursor) {
                *budget = budget.checked_sub(1).ok_or(BOUNDS)?;
                let name = spec.child_by_field_name("name");
                let binding = spec.child_by_field_name("alias").or(name);
                if spec.kind() == "import_specifier"
                    && !has_child(spec, "type")
                    && let (Some(imported), Some(local)) = (name, binding)
                    && imported.kind() == "identifier"
                    && local.kind() == "identifier"
                    && let (Some(imported), Some(local)) =
                        (source.text(imported), source.text(local))
                    && imported != "default"
                {
                    let item = NamedImport {
                        local: local.into(),
                        imported: imported.into(),
                        specifier: specifier.into(),
                        declaration: span,
                    };
                    if imports.insert(local.into(), item).is_some() {
                        bindings.insert(local.into());
                    }
                } else {
                    collect_names(spec, source, budget, bindings).map_err(|_| BOUNDS)?;
                }
            }
        }
    }
    Ok(())
}

fn declarations<'tree>(
    root: Node<'tree>,
    source: &Source<'_>,
    budget: &mut usize,
    follow_imports: bool,
) -> Result<Declarations<'tree>, &'static str> {
    let mut cursor = root.walk();
    let mut functions = Vec::new();
    let mut module = BTreeSet::new();
    let mut imports = BTreeMap::new();
    for statement in root.named_children(&mut cursor) {
        *budget = budget.checked_sub(1).ok_or(BOUNDS)?;
        if follow_imports && statement.kind() == "import_statement" {
            import_clause(statement, source, budget, &mut module, &mut imports)?;
            continue;
        }
        let exported = statement.kind() == "export_statement" && !has_child(statement, "default");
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
                    functions.push(Function {
                        name,
                        callable: declaration,
                        region: declaration,
                        exported,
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
                        functions.push(Function {
                            name,
                            callable: value,
                            region: if single { declaration } else { item },
                            exported,
                        });
                    } else {
                        collect_names(item, source, budget, &mut module).map_err(|_| BOUNDS)?;
                    }
                }
            }
            _ => collect_names(declaration, source, budget, &mut module).map_err(|_| BOUNDS)?,
        }
    }
    Ok(Declarations {
        functions,
        bindings: module,
        imports,
    })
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

#[cfg(test)]
fn extract(text: &str, dialect: Language) -> Result<(Vec<Symbol>, Vec<CallSite>), &'static str> {
    let (symbols, calls, _) = module_facts(text, dialect, false)?;
    Ok((symbols, calls))
}

pub(crate) fn module_facts(
    text: &str,
    dialect: Language,
    follow_imports: bool,
) -> Result<(Vec<Symbol>, Vec<CallSite>, ModuleFacts), &'static str> {
    let grammar = match dialect {
        Language::JavaScript => tree_sitter_javascript::LANGUAGE,
        Language::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        Language::Tsx => tree_sitter_typescript::LANGUAGE_TSX,
        _ => return Err("unsupported ECMAScript syntax dialect"),
    };
    let (source, tree) = parse(text, &grammar.into())?;
    let mut budget = MAX_VISITS;
    // Raw identifier spellings cannot prove binding identity when escapes occur.
    let mut has_escapes = false;
    if text.contains(r"\u") {
        walk(tree.root_node(), &mut budget, |node| {
            if has_escapes {
                return false;
            }
            match node.kind() {
                "identifier" | "type_identifier" | "shorthand_property_identifier_pattern" => {
                    has_escapes = source.text(node).is_some_and(|name| name.contains(r"\u"));
                    false
                }
                "string" | "comment" | "regex" => false,
                _ => true,
            }
        })
        .map_err(|_| BOUNDS)?;
    }
    let Declarations {
        functions,
        mut bindings,
        imports,
    } = declarations(
        tree.root_node(),
        &source,
        &mut budget,
        follow_imports && !has_escapes,
    )?;
    let mut exports = BTreeSet::new();
    for item in &functions {
        if let Some(name) = source.text(item.name)
            && imports.contains_key(name)
        {
            bindings.insert(name.to_owned());
        }
    }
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
                && (has_escapes
                    || opaque
                    || local.contains(&call.name)
                    || bindings.contains(&call.name))
            {
                call.dispatch = Dispatch::ScriptPossibleShadow;
            }
            sites.push(call);
        }
        if item.exported && !bindings.contains(name) && !has_escapes {
            exports.insert(name.into());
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
    Ok((symbols, sites, ModuleFacts { exports, imports }))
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
    fn escaped_bindings_do_not_create_guessed_import_edges() {
        let text = r#"import { run as render } from './widget.mjs';
            function entry(\u0072ender) { render(); }"#;
        let (_, calls, facts) = module_facts(text, Language::JavaScript, true).unwrap();
        assert!(facts.imports.is_empty());
        assert!(matches!(calls[0].dispatch, Dispatch::ScriptPossibleShadow));
        let safe = r#"import { run as render } from './widget.mjs';
            function entry() { render(); return "\u263A"; }"#;
        let (_, calls, facts) = module_facts(safe, Language::JavaScript, true).unwrap();
        assert!(facts.imports.contains_key("render"));
        assert!(matches!(calls[0].dispatch, Dispatch::ScriptLocalName));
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
