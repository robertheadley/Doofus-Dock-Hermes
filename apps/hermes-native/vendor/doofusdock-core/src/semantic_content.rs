//! Versioned, parser-independent semantic content for document-like UI.
//!
//! This model does not execute Markdown, HTML, links, or directives. The
//! optional `markdown-rushdown` feature supplies a bounded parser adapter;
//! consumers can render only the typed content represented here.

use crate::{UrneEdge, UrneNode, UrneProjection};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};

pub const SEMANTIC_CONTENT_SCHEMA_VERSION: u32 = 9;
pub const LEGACY_SEMANTIC_CONTENT_SCHEMA_VERSION: u32 = 1;
pub const SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_INLINE_FORMATTING: u32 = 2;
pub const SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_TABLES: u32 = 3;
pub const SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_QUOTES_AND_BREAKS: u32 = 4;
pub const SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_STRIKETHROUGH: u32 = 5;
pub const SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_LINE_BREAKS: u32 = 6;
pub const SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_TASK_LISTS: u32 = 7;
pub const SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_IMAGES: u32 = 8;
pub const SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_STRUCTURED_LISTS: u32 = 9;
pub const MAX_SEMANTIC_SOURCE_BYTES: usize = 1_048_576;
pub const MAX_SEMANTIC_BLOCKS: usize = 4096;
/// Leaves one slot for the document root within the existing URNE node cap.
pub const MAX_SEMANTIC_NODES: usize = 4_095;
pub const MAX_SEMANTIC_TEXT_BYTES: usize = 65_536;
pub const MAX_SEMANTIC_EXTENSION_BYTES: usize = 65_536;
pub const MAX_SEMANTIC_CONTENT_BYTES: usize = 4_194_304;
pub const MAX_SEMANTIC_TABLE_COLUMNS: usize = 64;
pub const MAX_SEMANTIC_TABLE_ROWS: usize = 1024;
/// CommonMark permits at most nine digits in an ordered-list marker.
pub const MAX_SEMANTIC_ORDERED_LIST_VALUE: u32 = 999_999_999;
const MAX_NODE_ID_BYTES: usize = 128;
const MAX_NESTING_DEPTH: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticSourceRange {
    pub start_byte: usize,
    pub end_byte: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticContentDocument {
    pub schema_version: u32,
    pub document_id: String,
    /// Length of the original UTF-8 source. Ranges are byte offsets into it.
    pub source_byte_len: usize,
    pub blocks: Vec<SemanticBlock>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "snake_case")]
pub enum SemanticBlock {
    Paragraph {
        id: String,
        range: SemanticSourceRange,
        content: Vec<SemanticInline>,
    },
    Heading {
        id: String,
        range: SemanticSourceRange,
        level: u8,
        content: Vec<SemanticInline>,
    },
    List {
        id: String,
        range: SemanticSourceRange,
        ordered: bool,
        items: Vec<SemanticListItem>,
    },
    TaskList {
        id: String,
        range: SemanticSourceRange,
        ordered: bool,
        items: Vec<SemanticTaskListItem>,
    },
    StructuredList {
        id: String,
        range: SemanticSourceRange,
        ordered: bool,
        start: Option<u32>,
        tight: bool,
        items: Vec<SemanticStructuredListItem>,
    },
    Code {
        id: String,
        range: SemanticSourceRange,
        language: Option<String>,
        text: String,
    },
    Extension {
        id: String,
        range: SemanticSourceRange,
        namespace: String,
        name: String,
        payload: Value,
    },
    Table {
        id: String,
        range: SemanticSourceRange,
        header: SemanticTableRow,
        rows: Vec<SemanticTableRow>,
    },
    BlockQuote {
        id: String,
        range: SemanticSourceRange,
        blocks: Vec<SemanticBlock>,
    },
    ThematicBreak {
        id: String,
        range: SemanticSourceRange,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticListItem {
    pub id: String,
    pub range: SemanticSourceRange,
    pub content: Vec<SemanticInline>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticTaskState {
    Active,
    Completed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticTaskListItem {
    pub id: String,
    pub range: SemanticSourceRange,
    pub content: Vec<SemanticInline>,
    pub task_state: Option<SemanticTaskState>,
}

/// A schema-v9 list item capable of holding paragraphs and nested blocks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticStructuredListItem {
    pub id: String,
    pub range: SemanticSourceRange,
    pub task_state: Option<SemanticTaskState>,
    pub blocks: Vec<SemanticBlock>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticTableRow {
    pub id: String,
    pub range: SemanticSourceRange,
    pub cells: Vec<SemanticTableCell>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticTableCellAlignment {
    Left,
    Center,
    Right,
    #[default]
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticLineBreakKind {
    Soft,
    Hard,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticTableCell {
    pub id: String,
    pub range: SemanticSourceRange,
    pub alignment: SemanticTableCellAlignment,
    pub content: Vec<SemanticInline>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticInline {
    pub id: String,
    pub range: SemanticSourceRange,
    pub content: SemanticInlineKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "snake_case")]
pub enum SemanticInlineKind {
    Text {
        text: String,
    },
    Code {
        text: String,
    },
    Link {
        destination: String,
        content: Vec<SemanticInline>,
    },
    Image {
        destination: String,
        title: Option<String>,
        alt: String,
    },
    Emphasis {
        content: Vec<SemanticInline>,
    },
    Strong {
        content: Vec<SemanticInline>,
    },
    Strikethrough {
        content: Vec<SemanticInline>,
    },
    LineBreak {
        break_kind: SemanticLineBreakKind,
    },
    Extension {
        namespace: String,
        name: String,
        payload: Value,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticContentError(pub String);

impl std::fmt::Display for SemanticContentError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}
impl std::error::Error for SemanticContentError {}

impl SemanticContentDocument {
    pub fn new(
        document_id: impl Into<String>,
        source_byte_len: usize,
        blocks: Vec<SemanticBlock>,
    ) -> Self {
        Self {
            schema_version: SEMANTIC_CONTENT_SCHEMA_VERSION,
            document_id: document_id.into(),
            source_byte_len,
            blocks,
        }
    }

    pub fn to_json(&self) -> Result<String, SemanticContentError> {
        self.validate()?;
        let raw =
            serde_json::to_string(self).map_err(|error| SemanticContentError(error.to_string()))?;
        if raw.len() > MAX_SEMANTIC_CONTENT_BYTES {
            return Err(error(
                "serialized semantic content exceeds the configured limit",
            ));
        }
        Ok(raw)
    }

    pub fn from_json(raw: &str) -> Result<Self, SemanticContentError> {
        if raw.len() > MAX_SEMANTIC_CONTENT_BYTES {
            return Err(error("semantic content JSON exceeds the configured limit"));
        }
        let document: Self = serde_json::from_str(raw).map_err(|error| {
            SemanticContentError(format!("invalid semantic content JSON: {error}"))
        })?;
        document.validate()?;
        Ok(document)
    }

    pub fn validate(&self) -> Result<(), SemanticContentError> {
        if !matches!(
            self.schema_version,
            LEGACY_SEMANTIC_CONTENT_SCHEMA_VERSION
                | SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_INLINE_FORMATTING
                | SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_TABLES
                | SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_QUOTES_AND_BREAKS
                | SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_STRIKETHROUGH
                | SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_LINE_BREAKS
                | SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_TASK_LISTS
                | SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_IMAGES
                | SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_STRUCTURED_LISTS
        ) {
            return Err(error("unsupported schema_version"));
        }
        validate_id(&self.document_id, "document_id")?;
        if self.source_byte_len > MAX_SEMANTIC_SOURCE_BYTES {
            return Err(error("source_byte_len exceeds the configured limit"));
        }
        if self.blocks.len() > MAX_SEMANTIC_BLOCKS {
            return Err(error("block count exceeds the configured limit"));
        }
        let mut ids = HashSet::new();
        let mut count = 0;
        let mut content_bytes = 0usize;
        for block in &self.blocks {
            validate_block(
                block,
                self.source_byte_len,
                &mut ids,
                &mut count,
                0,
                self.schema_version,
            )?;
            account_block_bytes(block, &mut content_bytes)?;
        }
        Ok(())
    }

    /// Create a deterministic URNE content tree. IDs come from this document;
    /// link destinations and extension payloads are metadata only.
    pub fn to_urne_projection(&self) -> Result<UrneProjection, SemanticContentError> {
        self.validate()?;
        let root_id = format!("semantic-document:{}", self.document_id);
        let mut projection = UrneProjection {
            version: 2,
            nodes: vec![urne_node(
                "document",
                root_id.clone(),
                self.document_id.clone(),
                String::new(),
                vec![],
                self.blocks
                    .iter()
                    .map(|block| urne_id(&self.document_id, block.id()))
                    .collect(),
                json_map(
                    serde_json::json!({"semantic_content_schema_version": self.schema_version, "source_byte_len": self.source_byte_len}),
                ),
            )],
            edges: Vec::new(),
            diagnostics: Vec::new(),
            sources: BTreeMap::from([(
                "doofusdock.semantic_content".to_owned(),
                "validated parser-independent semantic content (read-only projection)".to_owned(),
            )]),
        };
        for block in &self.blocks {
            project_block(&self.document_id, block, &root_id, &mut projection);
        }
        Ok(projection)
    }
}

impl SemanticBlock {
    fn id(&self) -> &str {
        match self {
            Self::Paragraph { id, .. }
            | Self::Heading { id, .. }
            | Self::List { id, .. }
            | Self::TaskList { id, .. }
            | Self::StructuredList { id, .. }
            | Self::Code { id, .. }
            | Self::Extension { id, .. }
            | Self::Table { id, .. }
            | Self::BlockQuote { id, .. }
            | Self::ThematicBreak { id, .. } => id,
        }
    }

    fn range(&self) -> &SemanticSourceRange {
        match self {
            Self::Paragraph { range, .. }
            | Self::Heading { range, .. }
            | Self::List { range, .. }
            | Self::TaskList { range, .. }
            | Self::StructuredList { range, .. }
            | Self::Code { range, .. }
            | Self::Extension { range, .. }
            | Self::Table { range, .. }
            | Self::BlockQuote { range, .. }
            | Self::ThematicBreak { range, .. } => range,
        }
    }
}

fn validate_block(
    block: &SemanticBlock,
    source_len: usize,
    ids: &mut HashSet<String>,
    count: &mut usize,
    depth: usize,
    schema_version: u32,
) -> Result<(), SemanticContentError> {
    if depth > MAX_NESTING_DEPTH {
        return Err(error("content nesting exceeds the configured limit"));
    }
    bump(count)?;
    match block {
        SemanticBlock::Paragraph { id, range, content } => {
            base(id, range, source_len, ids)?;
            validate_inlines(content, source_len, ids, count, depth + 1, schema_version)?;
        }
        SemanticBlock::Heading {
            id,
            range,
            level,
            content,
        } => {
            base(id, range, source_len, ids)?;
            if !(1..=6).contains(level) {
                return Err(error("heading level must be between 1 and 6"));
            }
            validate_inlines(content, source_len, ids, count, depth + 1, schema_version)?;
        }
        SemanticBlock::List {
            id, range, items, ..
        } => {
            base(id, range, source_len, ids)?;
            if items.len() > MAX_SEMANTIC_BLOCKS {
                return Err(error("list item count exceeds the configured limit"));
            }
            for item in items {
                bump(count)?;
                base(&item.id, &item.range, source_len, ids)?;
                validate_inlines(
                    &item.content,
                    source_len,
                    ids,
                    count,
                    depth + 1,
                    schema_version,
                )?;
            }
        }
        SemanticBlock::TaskList {
            id, range, items, ..
        } => {
            if schema_version < SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_TASK_LISTS {
                return Err(error(
                    "task lists require semantic content schema_version 7",
                ));
            }
            base(id, range, source_len, ids)?;
            if items.len() > MAX_SEMANTIC_BLOCKS {
                return Err(error("task list item count exceeds the configured limit"));
            }
            for item in items {
                bump(count)?;
                base(&item.id, &item.range, source_len, ids)?;
                validate_inlines(
                    &item.content,
                    source_len,
                    ids,
                    count,
                    depth + 1,
                    schema_version,
                )?;
            }
        }
        SemanticBlock::StructuredList {
            id,
            range,
            ordered,
            start,
            items,
            ..
        } => {
            if schema_version < SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_STRUCTURED_LISTS {
                return Err(error(
                    "structured lists require semantic content schema_version 9",
                ));
            }
            base(id, range, source_len, ids)?;
            if (*ordered && start.is_none()) || (!*ordered && start.is_some()) {
                return Err(error(
                    "ordered structured lists require a start value and unordered lists must omit it",
                ));
            }
            if let Some(start) = start {
                let last_offset = u32::try_from(items.len().saturating_sub(1))
                    .map_err(|_| error("ordered list item count exceeds the ordinal range"))?;
                if *start > MAX_SEMANTIC_ORDERED_LIST_VALUE
                    || start
                        .checked_add(last_offset)
                        .is_none_or(|last| last > MAX_SEMANTIC_ORDERED_LIST_VALUE)
                {
                    return Err(error(
                        "ordered list item values exceed the CommonMark nine-digit limit",
                    ));
                }
            }
            if items.len() > MAX_SEMANTIC_BLOCKS {
                return Err(error(
                    "structured list item count exceeds the configured limit",
                ));
            }
            for item in items {
                bump(count)?;
                base(&item.id, &item.range, source_len, ids)?;
                if !range_is_within(&item.range, range) {
                    return Err(error(
                        "structured list item range must be within its list range",
                    ));
                }
                if item.blocks.len() > MAX_SEMANTIC_BLOCKS {
                    return Err(error(
                        "structured list item block count exceeds the configured limit",
                    ));
                }
                for child in &item.blocks {
                    if !range_is_within(child.range(), &item.range) {
                        return Err(error(
                            "structured list child range must be within its item range",
                        ));
                    }
                    validate_block(child, source_len, ids, count, depth + 2, schema_version)?;
                }
            }
        }
        SemanticBlock::Code {
            id,
            range,
            language,
            text,
        } => {
            base(id, range, source_len, ids)?;
            bounded_text(text, "code text")?;
            if let Some(language) = language {
                bounded_text(language, "code language")?;
            }
        }
        SemanticBlock::Extension {
            id,
            range,
            namespace,
            name,
            payload,
        } => {
            base(id, range, source_len, ids)?;
            validate_extension(namespace, name, payload)?;
        }
        SemanticBlock::Table {
            id,
            range,
            header,
            rows,
        } => {
            if schema_version < SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_TABLES {
                return Err(error(
                    "table nodes require semantic content schema_version 3",
                ));
            }
            base(id, range, source_len, ids)?;
            if rows.len() > MAX_SEMANTIC_TABLE_ROWS {
                return Err(error("table row count exceeds the configured limit"));
            }
            let mut context = SemanticTableValidationContext {
                source_len,
                ids,
                count,
                depth,
                schema_version,
            };
            validate_table_row(header, range, &mut context, None)?;
            let columns = header.cells.len();
            for row in rows {
                validate_table_row(row, range, &mut context, Some(columns))?;
            }
        }
        SemanticBlock::BlockQuote { id, range, blocks } => {
            if schema_version < SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_QUOTES_AND_BREAKS {
                return Err(error(
                    "blockquote nodes require semantic content schema_version 4",
                ));
            }
            base(id, range, source_len, ids)?;
            if blocks.len() > MAX_SEMANTIC_BLOCKS {
                return Err(error("blockquote block count exceeds the configured limit"));
            }
            for child in blocks {
                let child_range = child.range();
                if child_range.start_byte < range.start_byte
                    || child_range.end_byte > range.end_byte
                    || child_range.start_byte > child_range.end_byte
                {
                    return Err(error(
                        "blockquote child range must be within its blockquote range",
                    ));
                }
                validate_block(child, source_len, ids, count, depth + 1, schema_version)?;
            }
        }
        SemanticBlock::ThematicBreak { id, range } => {
            if schema_version < SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_QUOTES_AND_BREAKS {
                return Err(error(
                    "thematic_break nodes require semantic content schema_version 4",
                ));
            }
            base(id, range, source_len, ids)?;
        }
    }
    Ok(())
}

fn validate_inlines(
    inlines: &[SemanticInline],
    source_len: usize,
    ids: &mut HashSet<String>,
    count: &mut usize,
    depth: usize,
    schema_version: u32,
) -> Result<(), SemanticContentError> {
    if depth > MAX_NESTING_DEPTH {
        return Err(error("content nesting exceeds the configured limit"));
    }
    for inline in inlines {
        bump(count)?;
        base(&inline.id, &inline.range, source_len, ids)?;
        match &inline.content {
            SemanticInlineKind::Text { text } | SemanticInlineKind::Code { text } => {
                bounded_text(text, "inline text")?
            }
            SemanticInlineKind::Link {
                destination,
                content,
            } => {
                bounded_text(destination, "link destination")?;
                validate_inlines(content, source_len, ids, count, depth + 1, schema_version)?;
            }
            SemanticInlineKind::Image {
                destination,
                title,
                alt,
            } => {
                if schema_version < SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_IMAGES {
                    return Err(error(
                        "image inline nodes require semantic content schema_version 8",
                    ));
                }
                validate_image_destination(destination)?;
                bounded_text(title.as_deref().unwrap_or_default(), "image title")?;
                bounded_text(alt, "image alt text")?;
            }
            SemanticInlineKind::Emphasis { content } | SemanticInlineKind::Strong { content } => {
                if schema_version < SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_INLINE_FORMATTING {
                    return Err(error(
                        "emphasis and strong inline nodes require semantic content schema_version 2",
                    ));
                }
                validate_inlines(content, source_len, ids, count, depth + 1, schema_version)?;
            }
            SemanticInlineKind::Strikethrough { content } => {
                if schema_version < SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_STRIKETHROUGH {
                    return Err(error(
                        "strikethrough inline nodes require semantic content schema_version 5",
                    ));
                }
                validate_inlines(content, source_len, ids, count, depth + 1, schema_version)?;
            }
            SemanticInlineKind::LineBreak { .. } => {
                if schema_version < SEMANTIC_CONTENT_SCHEMA_VERSION_WITH_LINE_BREAKS {
                    return Err(error(
                        "line_break inline nodes require semantic content schema_version 6",
                    ));
                }
            }
            SemanticInlineKind::Extension {
                namespace,
                name,
                payload,
            } => validate_extension(namespace, name, payload)?,
        }
    }
    Ok(())
}

fn bump(count: &mut usize) -> Result<(), SemanticContentError> {
    *count += 1;
    if *count > MAX_SEMANTIC_NODES {
        Err(error("node count exceeds the configured limit"))
    } else {
        Ok(())
    }
}

struct SemanticTableValidationContext<'a> {
    source_len: usize,
    ids: &'a mut HashSet<String>,
    count: &'a mut usize,
    depth: usize,
    schema_version: u32,
}

fn validate_table_row(
    row: &SemanticTableRow,
    table_range: &SemanticSourceRange,
    context: &mut SemanticTableValidationContext<'_>,
    expected_columns: Option<usize>,
) -> Result<(), SemanticContentError> {
    bump(context.count)?;
    base(&row.id, &row.range, context.source_len, context.ids)?;
    if row.range.start_byte < table_range.start_byte
        || row.range.end_byte > table_range.end_byte
        || row.range.start_byte > row.range.end_byte
    {
        return Err(error("table row range must be within its table range"));
    }
    if row.cells.is_empty() || row.cells.len() > MAX_SEMANTIC_TABLE_COLUMNS {
        return Err(error(
            "table column count is empty or exceeds the configured limit",
        ));
    }
    if expected_columns.is_some_and(|columns| row.cells.len() != columns) {
        return Err(error(
            "table rows must have the same number of cells as the header",
        ));
    }
    for cell in &row.cells {
        bump(context.count)?;
        base(&cell.id, &cell.range, context.source_len, context.ids)?;
        if cell.range.start_byte < row.range.start_byte
            || cell.range.end_byte > row.range.end_byte
            || cell.range.start_byte > cell.range.end_byte
        {
            return Err(error("table cell range must be within its row range"));
        }
        validate_inlines(
            &cell.content,
            context.source_len,
            context.ids,
            context.count,
            context.depth + 2,
            context.schema_version,
        )?;
    }
    Ok(())
}

fn base(
    id: &str,
    range: &SemanticSourceRange,
    source_len: usize,
    ids: &mut HashSet<String>,
) -> Result<(), SemanticContentError> {
    validate_id(id, "node id")?;
    if !ids.insert(id.to_owned()) {
        return Err(error("duplicate semantic node id"));
    }
    if range.start_byte > range.end_byte || range.end_byte > source_len {
        return Err(error("source range is reversed or exceeds source_byte_len"));
    }
    Ok(())
}

fn range_is_within(child: &SemanticSourceRange, parent: &SemanticSourceRange) -> bool {
    child.start_byte <= child.end_byte
        && child.start_byte >= parent.start_byte
        && child.end_byte <= parent.end_byte
}

fn validate_id(id: &str, field: &str) -> Result<(), SemanticContentError> {
    if id.is_empty()
        || id.len() > MAX_NODE_ID_BYTES
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:~".contains(&b))
    {
        return Err(error(format!(
            "{field} must be 1..={MAX_NODE_ID_BYTES} ASCII identifier bytes"
        )));
    }
    Ok(())
}
fn bounded_text(text: &str, field: &str) -> Result<(), SemanticContentError> {
    if text.len() > MAX_SEMANTIC_TEXT_BYTES {
        Err(error(format!("{field} exceeds the configured limit")))
    } else {
        Ok(())
    }
}
fn validate_extension(
    namespace: &str,
    name: &str,
    payload: &Value,
) -> Result<(), SemanticContentError> {
    bounded_text(namespace, "extension namespace")?;
    bounded_text(name, "extension name")?;
    let size = serde_json::to_vec(payload)
        .map_err(|error| SemanticContentError(error.to_string()))?
        .len();
    if namespace.is_empty() || name.is_empty() || size > MAX_SEMANTIC_EXTENSION_BYTES {
        return Err(error(
            "extension identity is empty or payload exceeds the configured limit",
        ));
    }
    Ok(())
}

fn validate_image_destination(destination: &str) -> Result<(), SemanticContentError> {
    if destination.is_empty()
        || destination.chars().any(|character| {
            character.is_control() || character.is_whitespace() || character == '\\'
        })
    {
        return Err(error(
            "image destination is empty or contains unsafe whitespace",
        ));
    }
    if let Some(colon) = destination.find(':')
        && destination
            .find(['/', '?', '#'])
            .is_none_or(|delimiter| colon < delimiter)
    {
        let scheme = destination[..colon].to_ascii_lowercase();
        if !matches!(scheme.as_str(), "http" | "https") {
            return Err(error("image destination uses a disallowed URL scheme"));
        }
    }
    Ok(())
}

fn account_block_bytes(
    block: &SemanticBlock,
    total: &mut usize,
) -> Result<(), SemanticContentError> {
    match block {
        SemanticBlock::Paragraph { content, .. } | SemanticBlock::Heading { content, .. } => {
            account_inline_bytes(content, total)?;
        }
        SemanticBlock::List { items, .. } => {
            for item in items {
                account_inline_bytes(&item.content, total)?;
            }
        }
        SemanticBlock::TaskList { items, .. } => {
            for item in items {
                account_inline_bytes(&item.content, total)?;
            }
        }
        SemanticBlock::StructuredList { items, .. } => {
            for item in items {
                for child in &item.blocks {
                    account_block_bytes(child, total)?;
                }
            }
        }
        SemanticBlock::Code { language, text, .. } => {
            account_bytes(text.len(), total)?;
            if let Some(language) = language {
                account_bytes(language.len(), total)?;
            }
        }
        SemanticBlock::Extension {
            namespace,
            name,
            payload,
            ..
        } => {
            account_extension(namespace, name, payload, total)?;
        }
        SemanticBlock::Table { header, rows, .. } => {
            for row in std::iter::once(header).chain(rows) {
                for cell in &row.cells {
                    account_inline_bytes(&cell.content, total)?;
                }
            }
        }
        SemanticBlock::BlockQuote { blocks, .. } => {
            for child in blocks {
                account_block_bytes(child, total)?;
            }
        }
        SemanticBlock::ThematicBreak { .. } => {}
    }
    Ok(())
}

fn account_inline_bytes(
    inlines: &[SemanticInline],
    total: &mut usize,
) -> Result<(), SemanticContentError> {
    for inline in inlines {
        match &inline.content {
            SemanticInlineKind::Text { text } | SemanticInlineKind::Code { text } => {
                account_bytes(text.len(), total)?;
            }
            SemanticInlineKind::Link {
                destination,
                content,
            } => {
                account_bytes(destination.len(), total)?;
                account_inline_bytes(content, total)?;
            }
            SemanticInlineKind::Image {
                destination,
                title,
                alt,
            } => {
                account_bytes(destination.len(), total)?;
                if let Some(title) = title {
                    account_bytes(title.len(), total)?;
                }
                account_bytes(alt.len(), total)?;
            }
            SemanticInlineKind::Emphasis { content }
            | SemanticInlineKind::Strong { content }
            | SemanticInlineKind::Strikethrough { content } => {
                account_inline_bytes(content, total)?;
            }
            SemanticInlineKind::LineBreak { .. } => {}
            SemanticInlineKind::Extension {
                namespace,
                name,
                payload,
            } => {
                account_extension(namespace, name, payload, total)?;
            }
        }
    }
    Ok(())
}

fn account_extension(
    namespace: &str,
    name: &str,
    payload: &Value,
    total: &mut usize,
) -> Result<(), SemanticContentError> {
    account_bytes(namespace.len(), total)?;
    account_bytes(name.len(), total)?;
    let payload_len = serde_json::to_vec(payload)
        .map_err(|error| SemanticContentError(error.to_string()))?
        .len();
    account_bytes(payload_len, total)
}

fn account_bytes(bytes: usize, total: &mut usize) -> Result<(), SemanticContentError> {
    *total = total.saturating_add(bytes);
    if *total > MAX_SEMANTIC_CONTENT_BYTES {
        Err(error("total semantic content exceeds the configured limit"))
    } else {
        Ok(())
    }
}

fn project_block(
    document_id: &str,
    block: &SemanticBlock,
    parent: &str,
    projection: &mut UrneProjection,
) {
    let id = urne_id(document_id, block.id());
    let (kind, label, range, children, metadata) = match block {
        SemanticBlock::Paragraph { range, content, .. } => (
            "paragraph",
            "Paragraph".to_owned(),
            range,
            content.as_slice(),
            Map::new(),
        ),
        SemanticBlock::Heading {
            range,
            level,
            content,
            ..
        } => (
            "heading",
            format!("Heading {level}"),
            range,
            content.as_slice(),
            json_map(serde_json::json!({"level": level})),
        ),
        SemanticBlock::Code {
            range,
            language,
            text,
            ..
        } => (
            "code",
            "Code".to_owned(),
            range,
            &[][..],
            json_map(serde_json::json!({"language": language, "text": text})),
        ),
        SemanticBlock::Extension {
            range,
            namespace,
            name,
            payload,
            ..
        } => (
            "extension",
            format!("{namespace}:{name}"),
            range,
            &[][..],
            json_map(
                serde_json::json!({"inert": true, "namespace": namespace, "name": name, "payload": payload}),
            ),
        ),
        SemanticBlock::List {
            range,
            ordered,
            items,
            ..
        } => {
            let item_ids: Vec<_> = items
                .iter()
                .map(|item| urne_id(document_id, &item.id))
                .collect();
            let mut metadata = json_map(serde_json::json!({"ordered": ordered}));
            metadata.extend(range_metadata(range));
            add_node(
                projection,
                urne_node(
                    "list",
                    id.clone(),
                    if *ordered { "Ordered list" } else { "List" }.into(),
                    parent.into(),
                    vec![parent.into()],
                    item_ids,
                    metadata,
                ),
                parent,
            );
            for item in items {
                let item_id = urne_id(document_id, &item.id);
                let child_ids = item
                    .content
                    .iter()
                    .map(|child| urne_id(document_id, &child.id))
                    .collect();
                add_node(
                    projection,
                    urne_node(
                        "list_item",
                        item_id.clone(),
                        "List item".into(),
                        id.clone(),
                        vec![id.clone()],
                        child_ids,
                        range_metadata(&item.range),
                    ),
                    &id,
                );
                for inline in &item.content {
                    project_inline(document_id, inline, &item_id, projection);
                }
            }
            return;
        }
        SemanticBlock::TaskList {
            range,
            ordered,
            items,
            ..
        } => {
            let item_ids = items
                .iter()
                .map(|item| urne_id(document_id, &item.id))
                .collect();
            let mut metadata = json_map(serde_json::json!({"ordered": ordered, "task_list": true}));
            metadata.extend(range_metadata(range));
            add_node(
                projection,
                urne_node(
                    "list",
                    id.clone(),
                    "Task list".into(),
                    parent.into(),
                    vec![parent.into()],
                    item_ids,
                    metadata,
                ),
                parent,
            );
            for item in items {
                let item_id = urne_id(document_id, &item.id);
                let child_ids = item
                    .content
                    .iter()
                    .map(|child| urne_id(document_id, &child.id))
                    .collect();
                let mut item_metadata = range_metadata(&item.range);
                if let Some(task_state) = item.task_state {
                    item_metadata.insert(
                        "task_state".into(),
                        serde_json::Value::String(
                            match task_state {
                                SemanticTaskState::Active => "active",
                                SemanticTaskState::Completed => "completed",
                            }
                            .into(),
                        ),
                    );
                }
                add_node(
                    projection,
                    urne_node(
                        "list_item",
                        item_id.clone(),
                        "Task list item".into(),
                        id.clone(),
                        vec![id.clone()],
                        child_ids,
                        item_metadata,
                    ),
                    &id,
                );
                for inline in &item.content {
                    project_inline(document_id, inline, &item_id, projection);
                }
            }
            return;
        }
        SemanticBlock::StructuredList {
            range,
            ordered,
            start,
            tight,
            items,
            ..
        } => {
            let item_ids = items
                .iter()
                .map(|item| urne_id(document_id, &item.id))
                .collect();
            let mut metadata = json_map(serde_json::json!({
                "ordered": ordered,
                "tight": tight,
                "task_list": items.iter().any(|item| item.task_state.is_some()),
            }));
            if let Some(start) = start {
                metadata.insert("start".into(), serde_json::json!(start));
            }
            metadata.extend(range_metadata(range));
            add_node(
                projection,
                urne_node(
                    "list",
                    id.clone(),
                    if items.iter().any(|item| item.task_state.is_some()) {
                        "Task list".into()
                    } else if *ordered {
                        "Ordered list".into()
                    } else {
                        "List".into()
                    },
                    parent.into(),
                    vec![parent.into()],
                    item_ids,
                    metadata,
                ),
                parent,
            );
            for item in items {
                let item_id = urne_id(document_id, &item.id);
                let child_ids = item
                    .blocks
                    .iter()
                    .map(|child| urne_id(document_id, child.id()))
                    .collect();
                let mut item_metadata = range_metadata(&item.range);
                if let Some(task_state) = item.task_state {
                    item_metadata.insert(
                        "task_state".into(),
                        serde_json::Value::String(
                            match task_state {
                                SemanticTaskState::Active => "active",
                                SemanticTaskState::Completed => "completed",
                            }
                            .into(),
                        ),
                    );
                }
                add_node(
                    projection,
                    urne_node(
                        "list_item",
                        item_id.clone(),
                        if item.task_state.is_some() {
                            "Task list item".into()
                        } else {
                            "List item".into()
                        },
                        id.clone(),
                        vec![id.clone()],
                        child_ids,
                        item_metadata,
                    ),
                    &id,
                );
                for child in &item.blocks {
                    project_block(document_id, child, &item_id, projection);
                }
            }
            return;
        }
        SemanticBlock::Table {
            range,
            header,
            rows,
            ..
        } => {
            let row_ids: Vec<_> = std::iter::once(header)
                .chain(rows)
                .map(|row| urne_id(document_id, &row.id))
                .collect();
            let mut metadata = json_map(serde_json::json!({
                "columns": header.cells.len(),
                "row_count": rows.len() + 1,
                "body_row_count": rows.len(),
            }));
            metadata.extend(range_metadata(range));
            add_node(
                projection,
                urne_node(
                    "table",
                    id.clone(),
                    "Table".into(),
                    parent.into(),
                    vec![parent.into()],
                    row_ids,
                    metadata,
                ),
                parent,
            );
            for (row_index, row) in std::iter::once(header).chain(rows).enumerate() {
                let row_id = urne_id(document_id, &row.id);
                let cell_ids: Vec<_> = row
                    .cells
                    .iter()
                    .map(|cell| urne_id(document_id, &cell.id))
                    .collect();
                let is_header = row_index == 0;
                let mut row_metadata = json_map(serde_json::json!({
                    "index": row_index,
                    "row_index": row_index,
                    "header": is_header,
                }));
                row_metadata.extend(range_metadata(&row.range));
                add_node(
                    projection,
                    urne_node(
                        if is_header {
                            "table_header_row"
                        } else {
                            "table_row"
                        },
                        row_id.clone(),
                        if is_header { "Header row" } else { "Row" }.into(),
                        id.clone(),
                        vec![id.clone()],
                        cell_ids,
                        row_metadata,
                    ),
                    &id,
                );
                for (column, cell) in row.cells.iter().enumerate() {
                    let cell_id = urne_id(document_id, &cell.id);
                    let inline_ids = cell
                        .content
                        .iter()
                        .map(|inline| urne_id(document_id, &inline.id))
                        .collect();
                    let mut metadata = json_map(serde_json::json!({
                        "alignment": cell.alignment,
                        "header": is_header,
                        "column": column,
                    }));
                    metadata.extend(range_metadata(&cell.range));
                    add_node(
                        projection,
                        urne_node(
                            if is_header {
                                "table_header_cell"
                            } else {
                                "table_cell"
                            },
                            cell_id.clone(),
                            if is_header { "Header cell" } else { "Cell" }.into(),
                            row_id.clone(),
                            vec![row_id.clone()],
                            inline_ids,
                            metadata,
                        ),
                        &row_id,
                    );
                    for inline in &cell.content {
                        project_inline(document_id, inline, &cell_id, projection);
                    }
                }
            }
            return;
        }
        SemanticBlock::BlockQuote { range, blocks, .. } => {
            let child_ids: Vec<_> = blocks
                .iter()
                .map(|child| urne_id(document_id, child.id()))
                .collect();
            let mut metadata = json_map(serde_json::json!({
                "block_count": blocks.len(),
            }));
            metadata.extend(range_metadata(range));
            add_node(
                projection,
                urne_node(
                    "blockquote",
                    id.clone(),
                    "Block quote".into(),
                    parent.into(),
                    vec![parent.into()],
                    child_ids,
                    metadata,
                ),
                parent,
            );
            for child in blocks {
                project_block(document_id, child, &id, projection);
            }
            return;
        }
        SemanticBlock::ThematicBreak { range, .. } => (
            "thematic_break",
            "Thematic break".to_owned(),
            range,
            &[][..],
            Map::new(),
        ),
    };
    let child_ids = children
        .iter()
        .map(|child| urne_id(document_id, &child.id))
        .collect();
    let mut metadata = metadata;
    metadata.extend(range_metadata(range));
    add_node(
        projection,
        urne_node(
            kind,
            id.clone(),
            label,
            parent.into(),
            vec![parent.into()],
            child_ids,
            metadata,
        ),
        parent,
    );
    for child in children {
        project_inline(document_id, child, &id, projection);
    }
}

fn project_inline(
    document_id: &str,
    inline: &SemanticInline,
    parent: &str,
    projection: &mut UrneProjection,
) {
    let id = urne_id(document_id, &inline.id);
    let (kind, label, children, mut metadata) = match &inline.content {
        SemanticInlineKind::Text { text } => ("text", text.clone(), vec![], Map::new()),
        SemanticInlineKind::Code { text } => ("inline_code", text.clone(), vec![], Map::new()),
        SemanticInlineKind::Link {
            destination,
            content,
        } => (
            "link",
            "Link".to_owned(),
            content
                .iter()
                .map(|part| urne_id(document_id, &part.id))
                .collect(),
            json_map(serde_json::json!({"destination": destination, "inert": true})),
        ),
        SemanticInlineKind::Image {
            destination,
            title,
            alt,
        } => (
            "image",
            if alt.is_empty() {
                "Image".into()
            } else {
                alt.clone()
            },
            vec![],
            json_map(serde_json::json!({
                "alt": alt,
                "destination": destination,
                "inert": true,
                "title": title,
            })),
        ),
        SemanticInlineKind::Emphasis { content } | SemanticInlineKind::Strong { content } => {
            let (kind, label) = if matches!(&inline.content, SemanticInlineKind::Emphasis { .. }) {
                ("emphasis", "Emphasis")
            } else {
                ("strong", "Strong")
            };
            (
                kind,
                label.to_owned(),
                content
                    .iter()
                    .map(|part| urne_id(document_id, &part.id))
                    .collect(),
                Map::new(),
            )
        }
        SemanticInlineKind::Strikethrough { content } => (
            "strikethrough",
            "Strikethrough".to_owned(),
            content
                .iter()
                .map(|part| urne_id(document_id, &part.id))
                .collect(),
            Map::new(),
        ),
        SemanticInlineKind::LineBreak { break_kind: kind } => {
            let (label, break_kind) = match kind {
                SemanticLineBreakKind::Soft => ("Soft line break", "soft"),
                SemanticLineBreakKind::Hard => ("Hard line break", "hard"),
            };
            (
                "line_break",
                label.to_owned(),
                vec![],
                json_map(serde_json::json!({"break_kind": break_kind})),
            )
        }
        SemanticInlineKind::Extension {
            namespace,
            name,
            payload,
        } => (
            "extension",
            format!("{namespace}:{name}"),
            vec![],
            json_map(
                serde_json::json!({"inert": true, "namespace": namespace, "name": name, "payload": payload}),
            ),
        ),
    };
    metadata.extend(range_metadata(&inline.range));
    add_node(
        projection,
        urne_node(
            kind,
            id.clone(),
            label,
            parent.into(),
            vec![parent.into()],
            children,
            metadata,
        ),
        parent,
    );
    let nested = match &inline.content {
        SemanticInlineKind::Link { content, .. }
        | SemanticInlineKind::Emphasis { content }
        | SemanticInlineKind::Strong { content }
        | SemanticInlineKind::Strikethrough { content } => Some(content.as_slice()),
        _ => None,
    };
    if let Some(content) = nested {
        for child in content {
            project_inline(document_id, child, &id, projection);
        }
    }
}

fn add_node(projection: &mut UrneProjection, node: UrneNode, parent: &str) {
    projection.edges.push(UrneEdge {
        source: parent.into(),
        target: node.id.clone(),
        edge_type: "contains".into(),
        metadata: Map::new(),
        provenance: Map::new(),
    });
    projection.nodes.push(node);
}
fn urne_node(
    node_type: &str,
    id: String,
    label: String,
    source_ref: String,
    parent_ids: Vec<String>,
    child_ids: Vec<String>,
    metadata: Map<String, Value>,
) -> UrneNode {
    UrneNode {
        id,
        node_type: node_type.into(),
        label,
        state: "static".into(),
        source: "doofusdock.semantic_content".into(),
        source_ref,
        parent_ids,
        child_ids,
        metadata,
        provenance: Map::new(),
    }
}
fn urne_id(document_id: &str, node_id: &str) -> String {
    format!("semantic:{document_id}:{node_id}")
}
fn range_metadata(range: &SemanticSourceRange) -> Map<String, Value> {
    json_map(
        serde_json::json!({"source_range": {"start_byte": range.start_byte, "end_byte": range.end_byte}}),
    )
}
fn json_map(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}
fn error(message: impl Into<String>) -> SemanticContentError {
    SemanticContentError(message.into())
}
