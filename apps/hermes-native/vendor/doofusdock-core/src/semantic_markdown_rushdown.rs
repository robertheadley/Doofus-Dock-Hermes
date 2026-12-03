//! Opt-in, parser-at-once Markdown adapter using Rushdown.
//!
//! This deliberately supports only the semantic content model's current subset.
//! Unsupported Markdown nodes return an error rather than disappearing. Parsed
//! links and source text are inert metadata; this module does not render HTML,
//! navigate links, execute directives, or provide incremental parsing.

use crate::{
    MAX_SEMANTIC_NODES, MAX_SEMANTIC_SOURCE_BYTES, SemanticBlock, SemanticContentDocument,
    SemanticContentError, SemanticInline, SemanticInlineKind, SemanticLineBreakKind,
    SemanticListItem, SemanticSourceRange, SemanticTableCell, SemanticTableCellAlignment,
    SemanticTableRow, SemanticTaskListItem, SemanticTaskState,
};
use rushdown::{
    ast::{Arena, KindData, NodeRef, TableCellAlignment, Task, TextQualifier, TypeData},
    parser::{
        LinkifyOptions, Options, ParseOptions, Parser, ParserExtension, gfm_linkify,
        gfm_strikethrough, gfm_table, gfm_task_list_item,
    },
};

/// A tighter source limit for parser-at-once Markdown than the semantic store limit.
pub const MAX_RUSHDOWN_MARKDOWN_BYTES: usize = 65_536;

/// Parse a bounded Markdown document into the existing typed semantic model.
///
/// Node identifiers are deterministic for identical parser output and caller
/// supplied document IDs. They are not stable across edits or incremental
/// updates; Rushdown exposes a full-source parse rather than a streaming-token
/// interface. Conversion also enforces a node and nesting budget after parsing.
pub fn parse_markdown_rushdown(
    document_id: impl Into<String>,
    source: &str,
) -> Result<SemanticContentDocument, SemanticContentError> {
    if source.len() > MAX_RUSHDOWN_MARKDOWN_BYTES || source.len() > MAX_SEMANTIC_SOURCE_BYTES {
        return Err(error("Markdown source exceeds the parser-at-once limit"));
    }
    let document_id = document_id.into();
    // Reject invalid caller identity before invoking the parser or allocating an AST.
    SemanticContentDocument::new(document_id.clone(), source.len(), Vec::new()).validate()?;

    let parser = Parser::with_extensions(
        Options::default(),
        gfm_table()
            .and(gfm_strikethrough())
            .and(gfm_task_list_item())
            .and(gfm_linkify(LinkifyOptions {
                allowed_protocols: vec!["http".into(), "https".into(), "mailto".into()],
                ..LinkifyOptions::default()
            })),
    );
    let (arena, root) = parser.parse(source, ParseOptions::default());
    let mut converter = Converter {
        arena: &arena,
        source,
        nodes: 0,
        next_id: 0,
        content_bytes: 0,
        in_table_cell: false,
    };
    let mut blocks = Vec::new();
    for child in arena[root].children(&arena) {
        // Reference definitions are parser metadata. Resolved `Link` nodes
        // carry their destinations; definitions have no rendered block.
        if matches!(
            arena[child].kind_data(),
            KindData::LinkReferenceDefinition(_)
        ) {
            converter.bump(0)?;
            continue;
        }
        blocks.push(converter.block(child, 0)?);
        if blocks.len() > crate::MAX_SEMANTIC_BLOCKS {
            return Err(error(
                "Markdown block count exceeds the semantic content limit",
            ));
        }
    }
    let document = SemanticContentDocument::new(document_id, source.len(), blocks);
    document.validate()?;
    Ok(document)
}

struct Converter<'a> {
    arena: &'a Arena,
    source: &'a str,
    nodes: usize,
    next_id: usize,
    content_bytes: usize,
    in_table_cell: bool,
}

impl Converter<'_> {
    fn bump(&mut self, depth: usize) -> Result<(), SemanticContentError> {
        if depth > 32 {
            return Err(error("Markdown nesting exceeds the adapter limit"));
        }
        self.nodes = self.nodes.saturating_add(1);
        if self.nodes > MAX_SEMANTIC_NODES {
            return Err(error("Markdown AST exceeds the semantic node limit"));
        }
        Ok(())
    }

    fn id(&mut self, prefix: &str) -> String {
        let id = format!("{prefix}-{:04}", self.next_id);
        self.next_id += 1;
        id
    }

    fn account_text(&mut self, text: &str, field: &str) -> Result<(), SemanticContentError> {
        if text.len() > crate::MAX_SEMANTIC_TEXT_BYTES {
            return Err(error(format!(
                "Markdown {field} exceeds the semantic text limit"
            )));
        }
        self.content_bytes = self.content_bytes.saturating_add(text.len());
        if self.content_bytes > crate::MAX_SEMANTIC_CONTENT_BYTES {
            return Err(error(
                "Markdown conversion exceeds the semantic content byte limit",
            ));
        }
        Ok(())
    }

    fn block(
        &mut self,
        node_ref: NodeRef,
        depth: usize,
    ) -> Result<SemanticBlock, SemanticContentError> {
        self.bump(depth)?;
        let node = &self.arena[node_ref];
        match node.kind_data() {
            KindData::Paragraph(_) => Ok(SemanticBlock::Paragraph {
                id: self.id("paragraph"),
                range: block_range(self.arena, node_ref, self.source.len(), depth)?,
                content: self.inlines(node_ref, depth + 1)?,
            }),
            KindData::Heading(heading) => Ok(SemanticBlock::Heading {
                id: self.id("heading"),
                range: block_range(self.arena, node_ref, self.source.len(), depth)?,
                level: heading.level(),
                content: self.inlines(node_ref, depth + 1)?,
            }),
            KindData::CodeBlock(code) => {
                let text = code.value().iter(self.source).collect::<String>();
                self.account_text(&text, "code block")?;
                let language = code
                    .language(self.source)
                    .as_option()
                    .map(|value| value.str(self.source).into_owned());
                if let Some(language) = &language {
                    self.account_text(language, "code language")?;
                }
                Ok(SemanticBlock::Code {
                    id: self.id("code"),
                    range: block_range(self.arena, node_ref, self.source.len(), depth)?,
                    language,
                    text,
                })
            }
            KindData::List(list) => {
                let range = block_range(self.arena, node_ref, self.source.len(), depth)?;
                let ordered = list.is_ordered();
                let start = ordered.then_some(list.start());
                if start.is_some_and(|value| value > 999_999_999) {
                    return Err(error(
                        "Rushdown ordered list start exceeds the supported bound",
                    ));
                }
                let tight = list.is_tight();
                let item_refs = node.children(self.arena).collect::<Vec<_>>();
                let mut legacy_shape = tight && (!ordered || start == Some(1));
                for item_ref in &item_refs {
                    let item = &self.arena[*item_ref];
                    if !matches!(item.kind_data(), KindData::ListItem(_)) {
                        return Err(error("Rushdown list contains a non-item node"));
                    }
                    let mut content_children = 0usize;
                    let mut only_paragraph = true;
                    for child in item.children(self.arena) {
                        if matches!(
                            self.arena[child].kind_data(),
                            KindData::LinkReferenceDefinition(_)
                        ) {
                            continue;
                        }
                        content_children += 1;
                        only_paragraph &=
                            matches!(self.arena[child].kind_data(), KindData::Paragraph(_));
                    }
                    legacy_shape &= content_children == 1 && only_paragraph;
                }

                let mut legacy_items = Vec::new();
                let mut structured_items = Vec::new();
                let mut has_task = false;
                for item_ref in item_refs {
                    self.bump(depth + 1)?;
                    let item = &self.arena[item_ref];
                    let task_state = match item.kind_data() {
                        KindData::ListItem(list_item) => match list_item.task() {
                            Some(Task::Active) => Some(SemanticTaskState::Active),
                            Some(Task::Completed) => Some(SemanticTaskState::Completed),
                            Some(_) => return Err(error("unsupported Rushdown task state")),
                            None => None,
                        },
                        _ => return Err(error("Rushdown list contains a non-item node")),
                    };
                    has_task |= task_state.is_some();
                    let item_range =
                        block_range(self.arena, item_ref, self.source.len(), depth + 1)?;
                    let item_id = self.id("item");
                    if legacy_shape {
                        let mut content = Vec::new();
                        for child in item.children(self.arena) {
                            if matches!(
                                self.arena[child].kind_data(),
                                KindData::LinkReferenceDefinition(_)
                            ) {
                                self.bump(depth + 2)?;
                                continue;
                            }
                            content.extend(self.inlines(child, depth + 2)?);
                        }
                        legacy_items.push(SemanticTaskListItem {
                            id: item_id,
                            range: item_range,
                            content,
                            task_state,
                        });
                    } else {
                        let mut blocks = Vec::new();
                        for child in item.children(self.arena) {
                            if matches!(
                                self.arena[child].kind_data(),
                                KindData::LinkReferenceDefinition(_)
                            ) {
                                self.bump(depth + 2)?;
                                continue;
                            }
                            blocks.push(self.block(child, depth + 2)?);
                            if blocks.len() > crate::MAX_SEMANTIC_BLOCKS {
                                return Err(error(
                                    "structured Markdown list item exceeds the block limit",
                                ));
                            }
                        }
                        structured_items.push(crate::SemanticStructuredListItem {
                            id: item_id,
                            range: item_range,
                            task_state,
                            blocks,
                        });
                    }
                    if legacy_items.len().max(structured_items.len()) > crate::MAX_SEMANTIC_BLOCKS {
                        return Err(error("Markdown list exceeds the item limit"));
                    }
                }

                if !legacy_shape {
                    Ok(SemanticBlock::StructuredList {
                        id: self.id("structured-list"),
                        range,
                        ordered,
                        start,
                        tight,
                        items: structured_items,
                    })
                } else if has_task {
                    Ok(SemanticBlock::TaskList {
                        id: self.id("task-list"),
                        range,
                        ordered,
                        items: legacy_items,
                    })
                } else {
                    Ok(SemanticBlock::List {
                        id: self.id("list"),
                        range,
                        ordered,
                        items: legacy_items
                            .into_iter()
                            .map(|item| SemanticListItem {
                                id: item.id,
                                range: item.range,
                                content: item.content,
                            })
                            .collect(),
                    })
                }
            }
            KindData::Table(_) => self.table(node_ref, depth),
            KindData::Blockquote(_) => {
                let id = self.id("blockquote");
                let range = block_range(self.arena, node_ref, self.source.len(), depth)?;
                let mut blocks = Vec::new();
                for child_ref in node.children(self.arena) {
                    if matches!(
                        self.arena[child_ref].kind_data(),
                        KindData::LinkReferenceDefinition(_)
                    ) {
                        self.bump(depth + 1)?;
                        continue;
                    }
                    blocks.push(self.block(child_ref, depth + 1)?);
                    if blocks.len() > crate::MAX_SEMANTIC_BLOCKS {
                        return Err(error("Markdown block quote exceeds the block limit"));
                    }
                }
                Ok(SemanticBlock::BlockQuote { id, range, blocks })
            }
            KindData::ThematicBreak(_) => Ok(SemanticBlock::ThematicBreak {
                id: self.id("thematic-break"),
                range: block_range(self.arena, node_ref, self.source.len(), depth)?,
            }),
            other => Err(unsupported(other.kind_name(), "block")),
        }
    }

    fn table(
        &mut self,
        node_ref: NodeRef,
        depth: usize,
    ) -> Result<SemanticBlock, SemanticContentError> {
        let node = &self.arena[node_ref];
        let range = block_range(self.arena, node_ref, self.source.len(), depth)?;
        let mut header = None;
        let mut rows = Vec::new();
        for child in node.children(self.arena) {
            let child_node = &self.arena[child];
            match child_node.kind_data() {
                KindData::TableHeader(_) => {
                    if header.is_some() {
                        return Err(error("Rushdown table contains multiple header groups"));
                    }
                    let mut header_rows = child_node.children(self.arena);
                    let row_ref = header_rows
                        .next()
                        .ok_or_else(|| error("Rushdown table header is empty"))?;
                    if header_rows.next().is_some() {
                        return Err(error("Rushdown table header must contain one row"));
                    }
                    header = Some(self.table_row(row_ref, depth + 2)?);
                }
                KindData::TableBody(_) => {
                    for row_ref in child_node.children(self.arena) {
                        if rows.len() >= crate::MAX_SEMANTIC_TABLE_ROWS {
                            return Err(error("Markdown table exceeds the row limit"));
                        }
                        rows.push(self.table_row(row_ref, depth + 2)?);
                    }
                }
                other => return Err(unsupported(other.kind_name(), "table structure")),
            }
        }
        let header = header.ok_or_else(|| error("Rushdown table is missing a header"))?;
        let columns = header.cells.len();
        self.reject_surplus_table_cells(&header, columns)?;
        for row in &rows {
            self.reject_surplus_table_cells(row, columns)?;
            if row.cells.len() != columns {
                return Err(error(
                    "Rushdown table row does not match its header column count",
                ));
            }
        }
        Ok(SemanticBlock::Table {
            id: self.id("table"),
            range,
            header,
            rows,
        })
    }

    fn reject_surplus_table_cells(
        &self,
        row: &SemanticTableRow,
        expected_columns: usize,
    ) -> Result<(), SemanticContentError> {
        let source = self
            .source
            .get(row.range.start_byte..)
            .ok_or_else(|| error("Rushdown table row starts outside the Markdown source"))?;
        let line_end = source.find(['\n', '\r']).unwrap_or(source.len());
        let line = &source[..line_end];
        let first_non_space = line.bytes().position(|byte| !byte.is_ascii_whitespace());
        let last_non_space = line.bytes().rposition(|byte| !byte.is_ascii_whitespace());
        let mut pipes = Vec::new();
        let mut backslash_run = 0usize;
        for (index, byte) in line.bytes().enumerate() {
            if byte == b'|' && backslash_run.is_multiple_of(2) {
                pipes.push(index);
            }
            backslash_run = if byte == b'\\' {
                backslash_run.saturating_add(1)
            } else {
                0
            };
        }
        let leading_pipe = first_non_space
            .and_then(|first| pipes.first().map(|pipe| (*pipe == first) as usize))
            .unwrap_or(0);
        let trailing_pipe = last_non_space
            .and_then(|last| pipes.last().map(|pipe| (*pipe == last) as usize))
            .unwrap_or(0);
        let source_columns = pipes
            .len()
            .saturating_add(1)
            .saturating_sub(leading_pipe)
            .saturating_sub(trailing_pipe);
        if source_columns > expected_columns {
            return Err(error(
                "Rushdown table row contains more source cells than the header; excess cells would be lost",
            ));
        }
        Ok(())
    }

    fn table_row(
        &mut self,
        node_ref: NodeRef,
        depth: usize,
    ) -> Result<SemanticTableRow, SemanticContentError> {
        self.bump(depth)?;
        let node = &self.arena[node_ref];
        let range = block_range(self.arena, node_ref, self.source.len(), depth)?;
        let mut cells = Vec::new();
        for cell_ref in node.children(self.arena) {
            self.bump(depth + 1)?;
            let cell_node = &self.arena[cell_ref];
            let KindData::TableCell(cell_data) = cell_node.kind_data() else {
                return Err(unsupported(cell_node.kind_data().kind_name(), "table row"));
            };
            if cells.len() >= crate::MAX_SEMANTIC_TABLE_COLUMNS {
                return Err(error("Markdown table exceeds the column limit"));
            }
            let alignment = match cell_data.alignment() {
                TableCellAlignment::Left => SemanticTableCellAlignment::Left,
                TableCellAlignment::Center => SemanticTableCellAlignment::Center,
                TableCellAlignment::Right => SemanticTableCellAlignment::Right,
                TableCellAlignment::None => SemanticTableCellAlignment::None,
                _ => return Err(error("unsupported Rushdown table cell alignment")),
            };
            cells.push(SemanticTableCell {
                id: self.id("cell"),
                range: match block_range(self.arena, cell_ref, self.source.len(), depth + 1) {
                    Ok(range) => range,
                    Err(error) if error.0 == "Rushdown omitted block source positions" => {
                        SemanticSourceRange {
                            start_byte: range.end_byte,
                            end_byte: range.end_byte,
                        }
                    }
                    Err(error) => return Err(error),
                },
                alignment,
                content: {
                    let previous = self.in_table_cell;
                    self.in_table_cell = true;
                    let content = self.inlines(cell_ref, depth + 2);
                    self.in_table_cell = previous;
                    content?
                },
            });
        }
        if cells.is_empty() {
            return Err(error("Rushdown table row is empty"));
        }
        Ok(SemanticTableRow {
            id: self.id("row"),
            range,
            cells,
        })
    }

    fn inlines(
        &mut self,
        parent: NodeRef,
        depth: usize,
    ) -> Result<Vec<SemanticInline>, SemanticContentError> {
        let mut output = Vec::new();
        for child in self.arena[parent].children(self.arena) {
            let line_break = match self.arena[child].kind_data() {
                KindData::Text(text) if text.has_qualifiers(TextQualifier::HARD_LINE_BREAK) => {
                    Some((
                        SemanticLineBreakKind::Hard,
                        text.index()
                            .map(|index| index.stop())
                            .or_else(|| self.arena[child].pos())
                            .ok_or_else(|| error("Rushdown omitted qualified text position"))?,
                    ))
                }
                KindData::Text(text) if text.has_qualifiers(TextQualifier::SOFT_LINE_BREAK) => {
                    Some((
                        SemanticLineBreakKind::Soft,
                        text.index()
                            .map(|index| index.stop())
                            .or_else(|| self.arena[child].pos())
                            .ok_or_else(|| error("Rushdown omitted qualified text position"))?,
                    ))
                }
                _ => None,
            };
            output.push(self.inline(child, depth)?);
            if let Some((kind, anchor)) = line_break {
                self.bump(depth)?;
                let prefix = match kind {
                    SemanticLineBreakKind::Soft => "soft-break",
                    SemanticLineBreakKind::Hard => "hard-break",
                };
                output.push(SemanticInline {
                    id: self.id(prefix),
                    range: checked_range(anchor, anchor, self.source.len())?,
                    content: SemanticInlineKind::LineBreak { break_kind: kind },
                });
            }
        }
        Ok(output)
    }

    fn inline(
        &mut self,
        node_ref: NodeRef,
        depth: usize,
    ) -> Result<SemanticInline, SemanticContentError> {
        self.bump(depth)?;
        let node = &self.arena[node_ref];
        let mut range_override = None;
        let (kind, text) = match node.kind_data() {
            KindData::Text(text) => {
                let mut text = text.value().str(self.source).into_owned();
                if self.in_table_cell {
                    text = text.replace("\\|", "|");
                }
                self.account_text(&text, "inline text")?;
                (SemanticInlineKind::Text { text }, Some("text"))
            }
            KindData::CodeSpan(code) => {
                let text = code.value().str(self.source).into_owned();
                self.account_text(&text, "code span")?;
                (SemanticInlineKind::Code { text }, Some("code"))
            }
            KindData::Link(link) => {
                let destination = link.destination().str(self.source).into_owned();
                validate_markdown_link_destination(&destination)?;
                self.account_text(&destination, "link destination")?;
                let content = match link.link_kind() {
                    rushdown::ast::LinkKind::Auto(auto) => {
                        // Rushdown's linkifier stores the source-backed label
                        // on AutoLink and attaches a synthetic, unindexed Text
                        // child. Convert the label directly instead of
                        // recursing into that source-less implementation node.
                        self.bump(depth + 1)?;
                        let (text, range) = auto_link_label(auto.text(), self.source)?;
                        self.account_text(&text, "inline text")?;
                        vec![SemanticInline {
                            id: self.id("text"),
                            range,
                            content: SemanticInlineKind::Text { text },
                        }]
                    }
                    _ => self.inlines(node_ref, depth + 1)?,
                };
                (
                    SemanticInlineKind::Link {
                        destination,
                        content,
                    },
                    Some("link"),
                )
            }
            KindData::Image(image) => {
                let destination = image.destination().str(self.source).into_owned();
                validate_markdown_image_destination(&destination)?;
                self.account_text(&destination, "image destination")?;
                let raw_title = image.title().str(self.source).into_owned();
                let title = if raw_title.is_empty() {
                    None
                } else {
                    self.account_text(&raw_title, "image title")?;
                    Some(raw_title)
                };
                let alt_content = self.inlines(node_ref, depth + 1)?;
                let alt = semantic_inline_text(&alt_content);
                self.account_text(&alt, "image alt text")?;
                range_override = Some(
                    if let (Some(start), Some(end)) = (
                        alt_content.iter().map(|part| part.range.start_byte).min(),
                        alt_content.iter().map(|part| part.range.end_byte).max(),
                    ) {
                        checked_range(start, end, self.source.len())?
                    } else {
                        let anchor = node
                            .pos()
                            .ok_or_else(|| error("Rushdown omitted empty image source anchor"))?;
                        checked_range(anchor, anchor, self.source.len())?
                    },
                );
                (
                    SemanticInlineKind::Image {
                        destination,
                        title,
                        alt,
                    },
                    Some("image"),
                )
            }
            KindData::Emphasis(_) => (
                SemanticInlineKind::Emphasis {
                    content: self.inlines(node_ref, depth + 1)?,
                },
                Some("emphasis"),
            ),
            KindData::Strong(_) => (
                SemanticInlineKind::Strong {
                    content: self.inlines(node_ref, depth + 1)?,
                },
                Some("strong"),
            ),
            KindData::Strikethrough(_) => (
                SemanticInlineKind::Strikethrough {
                    content: self.inlines(node_ref, depth + 1)?,
                },
                Some("strikethrough"),
            ),
            other => return Err(unsupported(other.kind_name(), "inline")),
        };
        let range = match range_override {
            Some(range) => range,
            None => inline_range(node, &kind, self.source.len())?,
        };
        let id = self.id(text.expect("inline kind has an ID prefix"));
        Ok(SemanticInline {
            id,
            range,
            content: kind,
        })
    }
}

fn block_range(
    arena: &Arena,
    node_ref: NodeRef,
    source_len: usize,
    depth: usize,
) -> Result<SemanticSourceRange, SemanticContentError> {
    if depth > 32 {
        return Err(error("Markdown nesting exceeds the adapter limit"));
    }
    let node = &arena[node_ref];
    let mut start = node.pos();
    let mut end = node.pos();
    let mut recurse_children = true;
    if let TypeData::Block(block) = node.type_data() {
        for segment in block.source() {
            start = Some(start.map_or(segment.start(), |value| value.min(segment.start())));
            end = Some(end.map_or(segment.stop(), |value| value.max(segment.stop())));
        }
    }
    match node.kind_data() {
        KindData::Text(text) => {
            if let Some(index) = text.index() {
                start = Some(start.map_or(index.start(), |value| value.min(index.start())));
                end = Some(end.map_or(index.stop(), |value| value.max(index.stop())));
            }
        }
        KindData::CodeSpan(code) => {
            if let Some(stop) = value_end(code.value(), source_len)? {
                end = Some(end.map_or(stop, |value| value.max(stop)));
            }
        }
        KindData::Link(link) => {
            if let rushdown::ast::LinkKind::Auto(auto) = link.link_kind() {
                if let Some(range) = value_source_range(auto.text(), source_len)? {
                    start =
                        Some(start.map_or(range.start_byte, |value| value.min(range.start_byte)));
                    end = Some(end.map_or(range.end_byte, |value| value.max(range.end_byte)));
                }
                // AutoLink's child is a synthetic Text with no source index.
                recurse_children = false;
            }
        }
        _ => {}
    }
    if start.is_none() && end.is_none() && matches!(node.kind_data(), KindData::TableCell(_)) {
        // Rushdown pads short body rows with source-less empty TableCell nodes.
        // Anchor those semantic empty cells at their containing row start.
        if let Some(parent_start) = node.parent().and_then(|parent| arena[parent].pos()) {
            start = Some(parent_start);
            end = Some(parent_start);
        }
    }
    if recurse_children {
        for child in node.children(arena) {
            let child_range = block_range(arena, child, source_len, depth + 1)?;
            start = Some(start.map_or(child_range.start_byte, |value| {
                value.min(child_range.start_byte)
            }));
            end = Some(end.map_or(child_range.end_byte, |value| {
                value.max(child_range.end_byte)
            }));
        }
    }
    checked_range(
        start.ok_or_else(|| error("Rushdown omitted block source positions"))?,
        end.ok_or_else(|| error("Rushdown omitted block source positions"))?,
        source_len,
    )
}

fn inline_range(
    node: &rushdown::ast::Node,
    kind: &SemanticInlineKind,
    source_len: usize,
) -> Result<SemanticSourceRange, SemanticContentError> {
    if let KindData::Link(link) = node.kind_data()
        && let rushdown::ast::LinkKind::Auto(_) = link.link_kind()
        && let SemanticInlineKind::Link { content, .. } = kind
    {
        let start = content.iter().map(|part| part.range.start_byte).min();
        let end = content.iter().map(|part| part.range.end_byte).max();
        if let (Some(start), Some(end)) = (start, end) {
            return checked_range(start, end, source_len);
        }
        return Err(error("Rushdown omitted auto-link label source range"));
    }
    let mut start = node
        .pos()
        .ok_or_else(|| error("Rushdown omitted inline source position"))?;
    let mut end = start;
    match node.kind_data() {
        KindData::Text(text) => {
            if let Some(index) = text.index() {
                end = index.stop();
            }
        }
        KindData::CodeSpan(code) => end = value_end(code.value(), source_len)?.unwrap_or(start),
        KindData::Link(_) => {
            // Reference links can point back to a definition earlier in the
            // source. Their semantic range must describe this occurrence, so
            // use the source-backed label range and omit link delimiters.
            if let SemanticInlineKind::Link { content, .. } = kind {
                if let Some(content_start) = content.iter().map(|part| part.range.start_byte).min()
                {
                    start = content_start;
                }
                end = content
                    .iter()
                    .map(|part| part.range.end_byte)
                    .max()
                    .unwrap_or(start);
            }
        }
        KindData::Emphasis(_) | KindData::Strong(_) | KindData::Strikethrough(_) => {
            let children = match kind {
                SemanticInlineKind::Emphasis { content }
                | SemanticInlineKind::Strong { content }
                | SemanticInlineKind::Strikethrough { content } => content,
                _ => unreachable!("Rushdown formatting kind maps to a semantic wrapper"),
            };
            // Formatting wrapper positions point to the opening delimiter.
            // Semantic ranges track the formatted content, like link-label
            // ranges, so exclude both Markdown delimiters.
            if let Some(content_start) = children.iter().map(|part| part.range.start_byte).min() {
                start = content_start;
                end = children
                    .iter()
                    .map(|part| part.range.end_byte)
                    .max()
                    .unwrap_or(content_start);
            }
        }
        _ => {}
    }
    checked_range(start, end, source_len)
}

fn value_end(
    value: &rushdown::text::Value,
    source_len: usize,
) -> Result<Option<usize>, SemanticContentError> {
    use rushdown::text::Value;
    let end = match value {
        Value::Index(index, _) => Some(index.stop()),
        Value::Indices(indices, _) => indices.iter().map(|index| index.stop()).max(),
        _ => None,
    };
    if let Some(end) = end
        && end > source_len
    {
        return Err(error("Rushdown inline range exceeds source length"));
    }
    Ok(end)
}

fn value_source_range(
    value: &rushdown::text::Value,
    source_len: usize,
) -> Result<Option<SemanticSourceRange>, SemanticContentError> {
    use rushdown::text::Value;
    let bounds = match value {
        Value::Index(index, _) => Some((index.start(), index.stop())),
        Value::Indices(indices, _) => {
            let start = indices.iter().map(|index| index.start()).min();
            let end = indices.iter().map(|index| index.stop()).max();
            start.zip(end)
        }
        _ => None,
    };
    bounds
        .map(|(start, end)| checked_range(start, end, source_len))
        .transpose()
}

fn auto_link_label(
    value: &rushdown::text::Value,
    source: &str,
) -> Result<(String, SemanticSourceRange), SemanticContentError> {
    let range = value_source_range(value, source.len())?
        .ok_or_else(|| error("Rushdown omitted auto-link label source range"))?;
    let text = value.str(source).into_owned();
    if text.starts_with('<') && text.ends_with('>') && text.len() >= 2 {
        let inner = checked_range(range.start_byte + 1, range.end_byte - 1, source.len())?;
        return Ok((source[inner.start_byte..inner.end_byte].to_owned(), inner));
    }
    Ok((text, range))
}

fn checked_range(
    start: usize,
    end: usize,
    source_len: usize,
) -> Result<SemanticSourceRange, SemanticContentError> {
    if start > end || end > source_len {
        return Err(error("Rushdown source range is invalid"));
    }
    Ok(SemanticSourceRange {
        start_byte: start,
        end_byte: end,
    })
}

/// Reject active or ambiguous destinations before they enter a parsed
/// Markdown document. The renderer still treats accepted destinations as
/// inert metadata; a host must apply its own policy before offering navigation.
fn validate_markdown_link_destination(destination: &str) -> Result<(), SemanticContentError> {
    if destination.is_empty()
        || destination.chars().any(|character| {
            character.is_control() || character.is_whitespace() || character == '\\'
        })
    {
        return Err(error(
            "Markdown link destination is empty or contains unsafe whitespace",
        ));
    }

    let first_delimiter = destination.find(['/', '?', '#']);
    if let Some(colon) = destination.find(':')
        && first_delimiter.is_none_or(|delimiter| colon < delimiter)
    {
        let scheme = &destination[..colon];
        let mut characters = scheme.chars();
        let valid_scheme = characters
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
            && characters.all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '+' | '.' | '-')
            });
        if !valid_scheme
            || !matches!(
                scheme.to_ascii_lowercase().as_str(),
                "http" | "https" | "mailto"
            )
        {
            return Err(error(
                "Markdown link destination uses a disallowed URL scheme",
            ));
        }
    }

    Ok(())
}

fn validate_markdown_image_destination(destination: &str) -> Result<(), SemanticContentError> {
    if destination.is_empty()
        || destination.chars().any(|character| {
            character.is_control() || character.is_whitespace() || character == '\\'
        })
    {
        return Err(error(
            "Markdown image destination is empty or contains unsafe whitespace",
        ));
    }
    let first_delimiter = destination.find(['/', '?', '#']);
    if let Some(colon) = destination.find(':')
        && first_delimiter.is_none_or(|delimiter| colon < delimiter)
        && !matches!(
            destination[..colon].to_ascii_lowercase().as_str(),
            "http" | "https"
        )
    {
        return Err(error(
            "Markdown image destination uses a disallowed URL scheme",
        ));
    }
    Ok(())
}

fn semantic_inline_text(content: &[SemanticInline]) -> String {
    let mut output = String::new();
    for inline in content {
        match &inline.content {
            SemanticInlineKind::Text { text } | SemanticInlineKind::Code { text } => {
                output.push_str(text);
            }
            SemanticInlineKind::Link { content, .. }
            | SemanticInlineKind::Emphasis { content }
            | SemanticInlineKind::Strong { content }
            | SemanticInlineKind::Strikethrough { content } => {
                output.push_str(&semantic_inline_text(content));
            }
            SemanticInlineKind::Image { alt, .. } => output.push_str(alt),
            SemanticInlineKind::LineBreak { break_kind } => output.push_str(match break_kind {
                SemanticLineBreakKind::Soft => " ",
                SemanticLineBreakKind::Hard => "\n",
            }),
            SemanticInlineKind::Extension { .. } => {}
        }
    }
    output
}

fn unsupported(kind: &str, context: &str) -> SemanticContentError {
    error(format!("unsupported Rushdown {context} node: {kind}"))
}

fn error(message: impl Into<String>) -> SemanticContentError {
    SemanticContentError(message.into())
}
