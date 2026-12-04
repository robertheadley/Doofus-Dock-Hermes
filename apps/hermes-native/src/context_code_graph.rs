//! A bounded, explicitly syntactic Doofus Code Graph query.

use crate::{
    context_code_facts::{Dispatch, NamedImport},
    context_rust_calls::CallSite,
    context_rust_imports::Binding,
    context_rust_modules::{self, Corpus},
    context_rust_symbols::{Symbol, SymbolKind, utf8_column},
};
use doofusdock_core::{URNE_VERSION, UrneEdge, UrneNode, UrneProjection};
use proc_macro2::LineColumn;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{Read, Write};
use std::path::Path;

const SOURCE: &str = "doofus.code_graph";
const MAX_REQUEST_BYTES: usize = 4096;
const MAX_FUNCTIONS: usize = 2048;
const MAX_CALLS: usize = 8192;
const MAX_VISIBLE_SYMBOLS: usize = 48;
const MAX_VISIBLE_SITES: usize = 96;
const MAX_PREVIEW_BYTES: usize = 4096;
const MAX_FUNCTION_PREVIEW: usize = 768;
const CANDIDATE: &str = "same_file_syntax_candidate";
const AUTHORITY: &str = "syntactic_candidates_not_program_slicing";

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Direction {
    Dependencies,
    Dependents,
    Both,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    schema_version: u8,
    #[serde(alias = "entry_file")]
    crate_root: String,
    symbol: String,
    direction: Direction,
    max_hops: Option<usize>,
    max_symbols: Option<usize>,
    #[serde(default)]
    include_context: bool,
    #[serde(default)]
    follow_modules: bool,
    #[serde(default)]
    follow_imports: bool,
}

#[derive(Serialize)]
pub(crate) struct ReviewCode {
    kind: &'static str,
    symbol: String,
    distance: usize,
    provenance: Map<String, Value>,
    region_start_line: usize,
    region_end_line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet_truncated: Option<bool>,
}

#[derive(Serialize)]
pub(crate) struct ReviewSummary {
    revision: String,
    entry_file: String,
    anchor: String,
    direction: Direction,
    max_hops: usize,
    authority: &'static str,
    language: &'static str,
    symbol_limit_reached: bool,
    source_scan_incomplete: bool,
    max_symbols: usize,
    follow_modules: bool,
    follow_imports: bool,
    include_context: bool,
}

pub(crate) struct Review {
    pub summary: ReviewSummary,
    pub rows: Vec<ReviewCode>,
}

struct Source<'a> {
    revision: &'a str,
    path: &'a str,
    blob: &'a str,
}

impl Source<'_> {
    fn id(&self, kind: &str, line: usize, column: usize) -> String {
        let mut digest = Sha256::new();
        for piece in [
            kind,
            self.revision,
            self.path,
            self.blob,
            &line.to_string(),
            &column.to_string(),
        ] {
            digest.update(piece);
            digest.update(b"\0");
        }
        format!("{kind}:{:x}", digest.finalize())
    }

    fn origin(&self, line: usize, column: usize) -> Map<String, Value> {
        Map::from_iter([
            ("kind".into(), json!("committed_git_source")),
            ("revision".into(), json!(self.revision)),
            ("blob_oid".into(), json!(self.blob)),
            ("path".into(), json!(self.path)),
            ("line".into(), json!(line)),
            ("column".into(), json!(column)),
        ])
    }

    fn node(
        &self,
        kind: &str,
        label: String,
        line: usize,
        column: usize,
        metadata: Map<String, Value>,
    ) -> UrneNode {
        UrneNode {
            id: self.id(kind, line, column),
            node_type: kind.into(),
            label,
            state: "unknown".into(),
            source: SOURCE.into(),
            source_ref: format!("{}#L{}", self.path, line),
            parent_ids: Vec::new(),
            child_ids: Vec::new(),
            metadata,
            provenance: self.origin(line, column),
        }
    }

    fn edge(&self, kind: &str, from: &str, to: &str, line: usize, column: usize) -> UrneEdge {
        UrneEdge {
            source: from.into(),
            target: to.into(),
            edge_type: kind.into(),
            metadata: Map::new(),
            provenance: self.origin(line, column),
        }
    }
}

struct Definition<'a> {
    unit: usize,
    name: String,
    symbol: &'a Symbol,
}

struct Site<'a> {
    caller: usize,
    call: &'a CallSite,
    candidate: Option<usize>,
    import: Option<&'a Binding>,
    named_import: Option<&'a NamedImport>,
    reason: &'static str,
}

fn rooted_target(caller: &str, written: &str) -> Option<String> {
    if let Some(path) = written.strip_prefix("crate::") {
        return Some(path.to_owned());
    }
    let parent = caller.rsplit_once("::").map_or("", |(scope, _)| scope);
    let mut modules = if parent.is_empty() {
        Vec::new()
    } else {
        parent.split("::").collect::<Vec<_>>()
    };
    let path = if let Some(path) = written.strip_prefix("self::") {
        path
    } else {
        let mut path = written;
        modules.pop()?;
        path = path.strip_prefix("super::")?;
        while let Some(rest) = path.strip_prefix("super::") {
            modules.pop()?;
            path = rest;
        }
        path
    };
    modules.push(path);
    Some(modules.join("::"))
}

fn distances(
    anchor: usize,
    adjacency: &[BTreeSet<usize>],
    max_hops: usize,
) -> BTreeMap<usize, usize> {
    let mut distance = BTreeMap::from([(anchor, 0)]);
    let mut queue = VecDeque::from([anchor]);
    while let Some(node) = queue.pop_front() {
        let next = distance[&node] + 1;
        if next > max_hops {
            continue;
        }
        for &neighbor in &adjacency[node] {
            if let std::collections::btree_map::Entry::Vacant(entry) = distance.entry(neighbor) {
                entry.insert(next);
                queue.push_back(neighbor);
            }
        }
    }
    distance
}

fn syntax_offset(lines: &[(usize, &str)], location: LineColumn) -> Option<usize> {
    let &(offset, line) = lines.get(location.line.checked_sub(1)?)?;
    let bom = usize::from(location.line == 1 && line.starts_with('\u{feff}'));
    let column = location.column + bom;
    let byte = line
        .char_indices()
        .map(|(index, _)| index)
        .chain(std::iter::once(line.len()))
        .nth(column)?;
    Some(offset + byte)
}

fn source_lines(text: &str) -> Vec<(usize, &str)> {
    let mut offset = 0;
    text.split_inclusive('\n')
        .map(|raw| {
            let line = raw.strip_suffix('\n').unwrap_or(raw);
            let line = line.strip_suffix('\r').unwrap_or(line);
            let pair = (offset, line);
            offset += raw.len();
            pair
        })
        .collect()
}

fn source_region<'a>(
    symbol: &Symbol,
    lines: &[(usize, &str)],
    text: &'a str,
) -> Option<(LineColumn, LineColumn, &'a str)> {
    let (start, end) = symbol.region?;
    let bytes = text.get(syntax_offset(lines, start)?..syntax_offset(lines, end)?)?;
    (!bytes.is_empty()).then_some((start, end, bytes))
}

fn utf8_prefix(value: &str, budget: usize) -> &str {
    let mut end = budget.min(value.len());
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}

fn compile(
    corpus: &Corpus,
    request: &Request,
    mut review: Option<&mut Vec<ReviewCode>>,
) -> Result<(Value, bool), &'static str> {
    let hops = request.max_hops.unwrap_or(2);
    let limit = request.max_symbols.unwrap_or(24);
    if !(1..=4).contains(&hops) || !(1..=MAX_VISIBLE_SYMBOLS).contains(&limit) {
        return Err("invalid code graph slice budget");
    }
    let definitions: Vec<_> = corpus
        .units
        .iter()
        .enumerate()
        .flat_map(|(index, unit)| {
            unit.symbols
                .iter()
                .filter(|symbol| symbol.kind == SymbolKind::Function)
                .map(move |symbol| Definition {
                    unit: index,
                    name: context_rust_modules::qualified(&unit.module, &symbol.qualified_name),
                    symbol,
                })
        })
        .collect();
    if definitions.len() > MAX_FUNCTIONS
        || corpus
            .units
            .iter()
            .map(|unit| unit.calls.len())
            .sum::<usize>()
            > MAX_CALLS
    {
        return Err("code graph source exceeds its relationship budget");
    }
    let mut names = BTreeMap::<&str, Vec<usize>>::new();
    let mut spans = BTreeMap::<(usize, LineColumn), usize>::new();
    for (index, definition) in definitions.iter().enumerate() {
        names.entry(&definition.name).or_default().push(index);
        spans.insert((definition.unit, definition.symbol.start), index);
    }
    let Some([anchor]) = names.get(request.symbol.as_str()).map(Vec::as_slice) else {
        return Err("code graph anchor is missing or ambiguous in the indexed source");
    };
    let anchor = *anchor;
    let mut outbound = vec![BTreeSet::new(); definitions.len()];
    let mut inbound = vec![BTreeSet::new(); definitions.len()];
    let mut sites = Vec::new();
    let files: BTreeMap<_, _> = corpus
        .units
        .iter()
        .map(|unit| (unit.file.path.as_str(), unit))
        .collect();
    for (unit_index, unit) in corpus.units.iter().enumerate() {
        for call in &unit.calls {
            let Some(caller) = call
                .free_function_start
                .and_then(|start| spans.get(&(unit_index, start)).copied())
            else {
                continue;
            };
            let definition = &definitions[caller];
            let mut import = None;
            let mut named_import = None;
            let mut unresolved = "unresolved_call_syntax";
            let mut target_name = match call.dispatch {
                Dispatch::PythonLocalName | Dispatch::ScriptLocalName => {
                    named_import = unit
                        .named
                        .as_ref()
                        .and_then(|facts| facts.imports.get(&call.name));
                    if let Some(binding) = named_import {
                        unresolved = if matches!(call.dispatch, Dispatch::PythonLocalName) {
                            "python_relative_import_without_indexed_definition"
                        } else {
                            "ecmascript_explicit_import_without_indexed_named_export"
                        };
                        binding
                            .target
                            .as_deref()
                            .and_then(|path| files.get(path))
                            .filter(|target| {
                                target
                                    .named
                                    .as_ref()
                                    .is_some_and(|facts| facts.exports.contains(&binding.imported))
                            })
                            .map(|target| {
                                context_rust_modules::qualified(&target.module, &binding.imported)
                            })
                    } else {
                        Some(context_rust_modules::qualified(&unit.module, &call.name))
                    }
                }
                Dispatch::PythonPossibleShadow => {
                    unresolved = "possible_python_rebinding";
                    None
                }
                Dispatch::ScriptPossibleShadow => {
                    unresolved = "possible_ecmascript_rebinding";
                    None
                }
                Dispatch::ScriptMember => {
                    unresolved = "unresolved_ecmascript_member";
                    None
                }
                Dispatch::PythonAttribute => {
                    unresolved = "unresolved_python_attribute";
                    None
                }
                _ => None,
            };
            if call.is_written_path() {
                target_name = rooted_target(&definition.name, &call.written_path);
                if target_name.is_none()
                    && let Some(imports) = &unit.imports
                {
                    let local = definition
                        .symbol
                        .qualified_name
                        .rsplit_once("::")
                        .map_or("", |(path, _)| path);
                    let (head, suffix) = call
                        .written_path
                        .split_once("::")
                        .map_or((call.written_path.as_str(), None), |(head, tail)| {
                            (head, Some(tail))
                        });
                    match imports.candidate(local, definition.symbol.start, head) {
                        Ok(Some(binding)) => {
                            let written = suffix.map_or_else(
                                || binding.written_path.clone(),
                                |tail| format!("{}::{tail}", binding.written_path),
                            );
                            target_name = rooted_target(&definition.name, &written);
                            if target_name.is_some() {
                                import = Some(binding);
                            } else {
                                unresolved = "unsupported_import_binding";
                            }
                        }
                        Ok(None) => {}
                        Err(reason) => unresolved = reason,
                    }
                }
            }
            let (candidate, reason) = match target_name {
                Some(name) => match names.get(name.as_str()).map(Vec::as_slice) {
                    Some([target])
                        if named_import.is_some()
                            && matches!(call.dispatch, Dispatch::PythonLocalName) =>
                    {
                        (Some(*target), "python_relative_import_syntax_candidate")
                    }
                    Some([target]) if matches!(call.dispatch, Dispatch::PythonLocalName) => {
                        (Some(*target), "python_same_module_syntax_candidate")
                    }
                    Some([target]) if named_import.is_some() => {
                        (Some(*target), "ecmascript_explicit_import_syntax_candidate")
                    }
                    Some([target]) if matches!(call.dispatch, Dispatch::ScriptLocalName) => {
                        (Some(*target), "ecmascript_same_module_syntax_candidate")
                    }
                    Some([target]) if import.is_some() => {
                        (Some(*target), "explicit_import_syntax_candidate")
                    }
                    Some([target]) if definitions[*target].unit == unit_index => {
                        (Some(*target), CANDIDATE)
                    }
                    Some([target]) => (Some(*target), "cross_file_syntax_candidate"),
                    Some(_) => (None, "ambiguous_definition"),
                    None if request.follow_modules => {
                        (None, "outside_indexed_modules_or_no_definition")
                    }
                    None => (None, "outside_selected_file_or_no_definition"),
                },
                None => (None, unresolved),
            };
            if let Some(target) = candidate {
                outbound[caller].insert(target);
                inbound[target].insert(caller);
            }
            sites.push(Site {
                caller,
                call,
                candidate,
                import,
                named_import,
                reason,
            });
        }
    }
    let mut found = match request.direction {
        Direction::Dependencies | Direction::Both => distances(anchor, &outbound, hops),
        Direction::Dependents => distances(anchor, &inbound, hops),
    };
    if matches!(request.direction, Direction::Both) {
        for (node, distance) in distances(anchor, &inbound, hops) {
            let existing = found.entry(node).or_insert(distance);
            *existing = (*existing).min(distance);
        }
    }
    let mut visible: Vec<_> = found.into_iter().collect();
    visible.sort_unstable_by_key(|&(node, distance)| (distance, node));
    let symbol_limit_reached = visible.len() > limit;
    visible.truncate(limit);
    let line_indexes = corpus
        .units
        .iter()
        .map(|unit| source_lines(&unit.file.text))
        .collect::<Vec<_>>();
    let source_for = |index: usize| {
        let file = &corpus.units[index].file;
        Source {
            revision: &corpus.revision,
            path: &file.path,
            blob: &file.blob,
        }
    };
    let mut projection = UrneProjection {
        version: URNE_VERSION,
        nodes: Vec::new(),
        edges: Vec::new(),
        diagnostics: Vec::new(),
        sources: BTreeMap::from([(
            SOURCE.into(),
            format!(
                "{} syntax at an exact local Git commit",
                corpus.language.label()
            ),
        )]),
    };
    let mut file_ids = BTreeMap::<usize, String>::new();
    let mut selected = BTreeMap::<usize, String>::new();
    let mut preview_budget = MAX_PREVIEW_BYTES;
    for (index, distance) in visible {
        let item = &definitions[index];
        let definition = item.symbol;
        let source = source_for(item.unit);
        let lines = &line_indexes[item.unit];
        let text = &corpus.units[item.unit].file.text;
        let file_id = file_ids.entry(item.unit).or_insert_with(|| {
            let file_node = source.node("code_file", source.path.to_owned(), 1, 1, Map::new());
            let id = file_node.id.clone();
            projection.nodes.push(file_node);
            id
        });
        let line = definition.start.line;
        let column = lines
            .get(line.saturating_sub(1))
            .and_then(|(_, line)| utf8_column(definition.start, &definition.name, line))
            .ok_or("code graph could not verify a definition location")?;
        let (start, end, region) = source_region(definition, lines, text)
            .ok_or("code graph could not verify a function region")?;
        let mut metadata = Map::from_iter([
            ("distance".into(), json!(distance)),
            ("region_start_line".into(), json!(start.line)),
            ("region_end_line".into(), json!(end.line)),
        ]);
        let preview = request.include_context.then(|| {
            let text = utf8_prefix(region, preview_budget.min(MAX_FUNCTION_PREVIEW));
            preview_budget -= text.len();
            (text, text.len() < region.len())
        });
        if let Some((text, truncated)) = preview {
            metadata.insert("context_text".into(), json!(text));
            metadata.insert("context_truncated".into(), json!(truncated));
        }
        if let Some(rows) = review.as_deref_mut() {
            rows.push(ReviewCode {
                kind: "committed_code",
                symbol: item.name.clone(),
                distance,
                provenance: source.origin(line, column),
                region_start_line: start.line,
                region_end_line: end.line,
                text: preview.and_then(|(text, _)| (!text.is_empty()).then(|| text.to_owned())),
                snippet_truncated: preview.map(|(_, truncated)| truncated),
            });
        }
        let node = source.node("code_symbol", item.name.clone(), line, column, metadata);
        projection
            .edges
            .push(source.edge("contains", file_id, &node.id, line, column));
        selected.insert(index, node.id.clone());
        projection.nodes.push(node);
    }
    let mut candidates = Vec::new();
    let mut outside_slice = 0;
    for site in sites {
        let has_caller = selected.contains_key(&site.caller);
        let has_target = site
            .candidate
            .is_some_and(|target| selected.contains_key(&target));
        match (has_caller, has_target, site.candidate) {
            (true, true, _) | (true, false, None) => candidates.push(site),
            (true, false, Some(_)) | (false, true, Some(_)) => outside_slice += 1,
            _ => {}
        }
    }
    candidates.sort_by_key(|site| {
        (
            site.candidate.is_none(),
            definitions[site.caller].unit,
            site.call.start,
        )
    });
    let site_limit_reached = candidates.len() > MAX_VISIBLE_SITES;
    candidates.truncate(MAX_VISIBLE_SITES);
    for site in candidates {
        let unit = definitions[site.caller].unit;
        let source = source_for(unit);
        let lines = &line_indexes[unit];
        let line = site.call.start.line;
        let column = lines
            .get(line.saturating_sub(1))
            .and_then(|(_, line)| utf8_column(site.call.start, &site.call.name, line))
            .ok_or("code graph could not verify a call location")?;
        let caller = &selected[&site.caller];
        let target = site.candidate.map(|target| &selected[&target]);
        let mut metadata = Map::from_iter([
            ("resolution".into(), json!(site.reason)),
            ("caller_symbol_id".into(), json!(caller)),
            ("candidate_symbol_id".into(), json!(target)),
        ]);
        if let Some(import) = site.import {
            let line = import.declaration.line;
            let column = lines
                .get(line.saturating_sub(1))
                .and_then(|(_, line)| utf8_column(import.declaration, "use", line))
                .ok_or("code graph could not verify an import declaration location")?;
            metadata.insert(
                "import_binding".into(),
                json!({
                    "alias": import.alias, "written_import_path": import.written_path,
                    "provenance": source.origin(line, column),
                }),
            );
        }
        if let Some(import) = site.named_import {
            let keyword = if matches!(site.call.dispatch, Dispatch::PythonLocalName) {
                "from"
            } else {
                "import"
            };
            let line = import.declaration.line;
            let column = lines
                .get(line.saturating_sub(1))
                .and_then(|(_, line)| utf8_column(import.declaration, keyword, line))
                .ok_or("code graph could not verify an source import location")?;
            metadata.insert(
                "import_binding".into(),
                json!({
                    "alias": import.local,
                    "imported_name": import.imported,
                    "written_import_path": import.specifier,
                    "provenance": source.origin(line, column),
                }),
            );
        }
        let node = source.node(
            "code_call_site",
            site.call.written_path.clone(),
            line,
            column,
            metadata,
        );
        projection
            .edges
            .push(source.edge("contains_call", caller, &node.id, line, column));
        if let Some(target) = target {
            // Both arrows point to the occurrence. Real recursion stays visible
            // without turning the URNE representation into a cyclic graph.
            projection.edges.push(source.edge(
                "candidate_target_of",
                target,
                &node.id,
                line,
                column,
            ));
        }
        projection.nodes.push(node);
    }
    finish_links(&mut projection)?;
    let mut result = json!({
        "schema_version": 1, "kind": "doofus_code_call_neighborhood",
        "authority": AUTHORITY,
        "anchor_id": selected[&anchor], "direction": request.direction,
        "max_hops": hops, "symbol_limit_reached": symbol_limit_reached,
        "site_limit_reached": site_limit_reached, "candidate_sites_outside_slice": outside_slice,
        "urne": projection,
    });
    result["language"] = json!(corpus.language.label());
    if let Some(scan) = &corpus.scan {
        result["module_scan"] = json!(scan);
    }
    if let Some(scan) = &corpus.import_scan {
        result["import_scan"] = json!(scan);
    }
    if request.follow_imports {
        result["follow_imports"] = json!(true);
    }
    Ok((result, symbol_limit_reached))
}

fn finish_links(projection: &mut UrneProjection) -> Result<(), &'static str> {
    let lookup: BTreeMap<_, _> = projection
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.clone(), index))
        .collect();
    for edge in &projection.edges {
        let from = *lookup
            .get(&edge.source)
            .ok_or("code graph source node is missing")?;
        let to = *lookup
            .get(&edge.target)
            .ok_or("code graph target node is missing")?;
        projection.nodes[from].child_ids.push(edge.target.clone());
        projection.nodes[to].parent_ids.push(edge.source.clone());
    }
    for node in &mut projection.nodes {
        node.child_ids.sort_unstable();
        node.child_ids.dedup();
        node.parent_ids.sort_unstable();
        node.parent_ids.dedup();
    }
    Ok(())
}

pub fn run(
    root: &Path,
    revision: &str,
    input: impl Read,
    mut output: impl Write,
) -> Result<(), &'static str> {
    let mut bytes = Vec::new();
    input
        .take((MAX_REQUEST_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "could not read code graph request")?;
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err("code graph request exceeds its byte budget");
    }
    let request: Request =
        serde_json::from_slice(&bytes).map_err(|_| "invalid code graph request")?;
    let corpus = load(root, revision, &request)?;
    let (result, _) = compile(&corpus, &request, None)?;
    serde_json::to_writer(&mut output, &result).map_err(|_| "could not write code graph result")?;
    output
        .write_all(b"\n")
        .map_err(|_| "could not finish code graph result")
}

fn load(root: &Path, revision: &str, request: &Request) -> Result<Corpus, &'static str> {
    if request.schema_version != 1
        || !root.is_absolute()
        || request.symbol.is_empty()
        || request.symbol.len() > 256
        || request.symbol.chars().any(char::is_control)
    {
        return Err("invalid code graph schema, project root, or anchor");
    }
    context_rust_modules::load(
        root,
        revision,
        &request.crate_root,
        request.follow_modules,
        request.follow_imports,
    )
}

pub(crate) fn review(
    root: &Path,
    revision: &str,
    request: &Request,
) -> Result<Review, &'static str> {
    let corpus = load(root, revision, request)?;
    let mut rows = Vec::new();
    let (_, symbol_limit_reached) = compile(&corpus, request, Some(&mut rows))?;
    let summary = ReviewSummary {
        revision: corpus.revision.clone(),
        entry_file: request.crate_root.clone(),
        anchor: request.symbol.clone(),
        direction: request.direction,
        max_hops: request.max_hops.unwrap_or(2),
        max_symbols: request.max_symbols.unwrap_or(24),
        follow_modules: request.follow_modules,
        follow_imports: request.follow_imports,
        authority: AUTHORITY,
        language: corpus.language.label(),
        symbol_limit_reached,
        source_scan_incomplete: corpus.scan.as_ref().is_some_and(|scan| scan.incomplete)
            || corpus
                .import_scan
                .as_ref()
                .is_some_and(|scan| scan.incomplete),
        include_context: request.include_context,
    };
    Ok(Review { summary, rows })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_preserve_utf8_and_skip_same_line_unrelated_source() {
        let text = "\u{feff}fn left() {} pub fn café() { café(); } fn right() {}";
        let symbols = crate::context_rust_symbols::extract(text).unwrap();
        let symbol = symbols.iter().find(|symbol| symbol.name == "café").unwrap();
        assert_eq!(
            source_region(symbol, &source_lines(text), text).unwrap().2,
            "pub fn café() { café(); }"
        );
    }

    #[test]
    fn bounded_distances_are_stable_on_recursive_and_self_edges() {
        let graph = [
            BTreeSet::from([0, 1]),
            BTreeSet::from([0, 2]),
            BTreeSet::new(),
        ];
        assert_eq!(
            distances(0, &graph, 2),
            BTreeMap::from([(0, 0), (1, 1), (2, 2)])
        );
        assert_eq!(distances(0, &graph, 1), BTreeMap::from([(0, 0), (1, 1)]));
    }
}
