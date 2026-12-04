//! Shared Tree-sitter parsing budget, traversal, and source coordinates.

use proc_macro2::LineColumn;
use std::{collections::BTreeSet, ops::ControlFlow};
use tree_sitter::{Language, Node, ParseOptions, Parser, Point, Tree};

pub(crate) const MAX_VISITS: usize = 65_536;
const MAX_PARSE_CHECKS: usize = 100_000;

pub(crate) struct Source<'a> {
    input: &'a str,
    lines: Vec<&'a str>,
}

impl<'a> Source<'a> {
    pub(crate) fn text(&self, node: Node<'_>) -> Option<&'a str> {
        node.utf8_text(self.input.as_bytes()).ok()
    }

    pub(crate) fn location(&self, point: Point) -> Option<LineColumn> {
        let line = self.lines.get(point.row)?;
        Some(LineColumn {
            line: point.row + 1,
            column: line.get(..point.column)?.chars().count(),
        })
    }
}

// Iterative traversal keeps deeply nested input away from the Rust stack.
// A false return from the visitor skips a subtree (e.g. a nested callable).
pub(crate) fn walk<'tree>(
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

pub(crate) fn collect_names(
    node: Node<'_>,
    source: &Source<'_>,
    budget: &mut usize,
    names: &mut BTreeSet<String>,
) -> Result<(), ()> {
    walk(node, budget, |node| {
        if matches!(
            node.kind(),
            "identifier" | "type_identifier" | "shorthand_property_identifier_pattern"
        ) {
            if let Some(name) = source.text(node) {
                names.insert(name.to_owned());
            }
            return false;
        }
        !matches!(node.kind(), "string" | "comment")
    })
}

pub(crate) fn parse<'a>(
    text: &'a str,
    language: &Language,
) -> Result<(Source<'a>, Tree), &'static str> {
    let input = text.strip_prefix('\u{feff}').unwrap_or(text);
    let source = Source {
        input,
        lines: input.split('\n').collect(),
    };
    let mut parser = Parser::new();
    parser
        .set_language(language)
        .map_err(|_| "could not initialize the committed-source syntax adapter")?;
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
        .ok_or("could not parse the selected source file within its bounds")?;
    if tree.root_node().has_error() {
        return Err("selected source file contains unsupported or invalid syntax");
    }
    Ok((source, tree))
}
