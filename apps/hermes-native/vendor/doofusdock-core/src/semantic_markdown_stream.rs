//! Bounded streaming Markdown snapshots and reconciliation built on Rushdown.
//!
//! Accepts bounded UTF-8 chunks, repairs unclosed fenced-code previews safely,
//! reconciles unchanged completed prefix block IDs, remaps selection/scroll
//! anchors, emits zero side effects during parsing, and guarantees deterministic
//! final equivalence to a full-source parse.

use crate::{
    SemanticBlock, SemanticContentDocument, SemanticContentError, SemanticSourceRange,
    parse_markdown_rushdown,
};
use serde::{Deserialize, Serialize};

pub const MAX_SEMANTIC_MARKDOWN_STREAM_UPDATES: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SemanticMarkdownStreamStatus {
    SnapshotUpdated { revision: u64 },
    RetainedLastGood { revision: u64, reason: String },
}

/// Stable byte-span selection anchor anchored to a reconciled block ID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkdownSelectionAnchor {
    pub anchor_block_id: String,
    pub start_byte_in_source: usize,
    pub end_byte_in_source: usize,
}

/// Stable scroll position anchored to a reconciled block ID and local pixel offset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MarkdownScrollAnchor {
    pub anchor_block_id: String,
    pub offset_within_block_px: f32,
}

/// Pure reconciliation summary comparing two sequential streaming snapshots.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamReconcileDelta {
    pub revision: u64,
    pub preserved_block_ids: Vec<String>,
    pub updated_block_ids: Vec<String>,
    pub appended_block_ids: Vec<String>,
    pub removed_block_ids: Vec<String>,
    pub incomplete_tail_repaired: bool,
    pub side_effects_emitted: usize,
}

#[derive(Clone, Debug)]
pub struct SemanticMarkdownStream {
    document_id: String,
    source: String,
    snapshot: Option<SemanticContentDocument>,
    snapshot_revision: Option<u64>,
    revision: u64,
    update_count: usize,
    last_error: Option<String>,
}

fn block_kind_tag(block: &SemanticBlock) -> &'static str {
    match block {
        SemanticBlock::Paragraph { .. } => "paragraph",
        SemanticBlock::Heading { .. } => "heading",
        SemanticBlock::List { .. } => "list",
        SemanticBlock::TaskList { .. } => "task_list",
        SemanticBlock::StructuredList { .. } => "structured_list",
        SemanticBlock::Code { .. } => "code",
        SemanticBlock::Extension { .. } => "extension",
        SemanticBlock::Table { .. } => "table",
        SemanticBlock::BlockQuote { .. } => "blockquote",
        SemanticBlock::ThematicBreak { .. } => "thematic_break",
    }
}

fn block_id_and_range(block: &SemanticBlock) -> (&str, &SemanticSourceRange) {
    match block {
        SemanticBlock::Paragraph { id, range, .. }
        | SemanticBlock::Heading { id, range, .. }
        | SemanticBlock::List { id, range, .. }
        | SemanticBlock::TaskList { id, range, .. }
        | SemanticBlock::StructuredList { id, range, .. }
        | SemanticBlock::Code { id, range, .. }
        | SemanticBlock::Extension { id, range, .. }
        | SemanticBlock::Table { id, range, .. }
        | SemanticBlock::BlockQuote { id, range, .. }
        | SemanticBlock::ThematicBreak { id, range } => (id.as_str(), range),
    }
}

fn set_block_id(block: &mut SemanticBlock, next_id: String) {
    match block {
        SemanticBlock::Paragraph { id, .. }
        | SemanticBlock::Heading { id, .. }
        | SemanticBlock::List { id, .. }
        | SemanticBlock::TaskList { id, .. }
        | SemanticBlock::StructuredList { id, .. }
        | SemanticBlock::Code { id, .. }
        | SemanticBlock::Extension { id, .. }
        | SemanticBlock::Table { id, .. }
        | SemanticBlock::BlockQuote { id, .. }
        | SemanticBlock::ThematicBreak { id, .. } => *id = next_id,
    }
}

fn clamp_block_ranges(block: &mut SemanticBlock, max_len: usize) {
    let range = match block {
        SemanticBlock::Paragraph { range, .. }
        | SemanticBlock::Heading { range, .. }
        | SemanticBlock::List { range, .. }
        | SemanticBlock::TaskList { range, .. }
        | SemanticBlock::StructuredList { range, .. }
        | SemanticBlock::Code { range, .. }
        | SemanticBlock::Extension { range, .. }
        | SemanticBlock::Table { range, .. }
        | SemanticBlock::ThematicBreak { range, .. } => range,
        SemanticBlock::BlockQuote { range, blocks, .. } => {
            for child in blocks {
                clamp_block_ranges(child, max_len);
            }
            range
        }
    };
    range.start_byte = range.start_byte.min(max_len);
    range.end_byte = range.end_byte.min(max_len).max(range.start_byte);
}

fn detect_unclosed_fence_repair(source: &str) -> Option<String> {
    let mut open_fence: Option<(char, usize)> = None;
    for raw_line in source.lines() {
        let trimmed = raw_line.trim_start();
        if let Some((fence_ch, fence_len)) = open_fence {
            let close_len = trimmed.chars().take_while(|&c| c == fence_ch).count();
            if close_len >= fence_len && trimmed[close_len..].trim().is_empty() {
                open_fence = None;
            }
        } else if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let fence_ch = trimmed.chars().next()?;
            let fence_len = trimmed.chars().take_while(|&c| c == fence_ch).count();
            let rest = &trimmed[fence_len..];
            if fence_ch == '`' && rest.contains('`') {
                continue;
            }
            open_fence = Some((fence_ch, fence_len));
        }
    }
    let (fence_ch, fence_len) = open_fence?;
    let closer: String = std::iter::repeat_n(fence_ch, fence_len).collect();
    if source.ends_with('\n') {
        Some(format!("{source}{closer}\n"))
    } else {
        Some(format!("{source}\n{closer}\n"))
    }
}

fn reconcile_blocks(
    prev: Option<&SemanticContentDocument>,
    next: &mut SemanticContentDocument,
    revision: u64,
    incomplete_tail_repaired: bool,
) -> StreamReconcileDelta {
    let Some(prev_doc) = prev else {
        let appended_block_ids = next
            .blocks
            .iter()
            .map(|b| block_id_and_range(b).0.to_owned())
            .collect();
        return StreamReconcileDelta {
            revision,
            preserved_block_ids: Vec::new(),
            updated_block_ids: Vec::new(),
            appended_block_ids,
            removed_block_ids: Vec::new(),
            incomplete_tail_repaired,
            side_effects_emitted: 0,
        };
    };

    let matched_len = prev_doc.blocks.len().min(next.blocks.len());
    let mut matched_prefix = 0usize;
    let mut preserved_block_ids = Vec::new();
    let mut updated_block_ids = Vec::new();

    for idx in 0..matched_len {
        let prev_b = &prev_doc.blocks[idx];
        let next_b = &mut next.blocks[idx];
        let (prev_id, prev_range) = block_id_and_range(prev_b);
        let (_, next_range) = block_id_and_range(next_b);
        if block_kind_tag(prev_b) == block_kind_tag(next_b)
            && prev_range.start_byte == next_range.start_byte
        {
            let kept_id = prev_id.to_owned();
            set_block_id(next_b, kept_id.clone());
            if prev_b == next_b {
                preserved_block_ids.push(kept_id);
            } else {
                updated_block_ids.push(kept_id);
            }
            matched_prefix = idx + 1;
        } else {
            break;
        }
    }

    let appended_block_ids = next.blocks[matched_prefix..]
        .iter()
        .map(|b| block_id_and_range(b).0.to_owned())
        .collect();
    let removed_block_ids = prev_doc.blocks[matched_prefix..]
        .iter()
        .map(|b| block_id_and_range(b).0.to_owned())
        .collect();

    StreamReconcileDelta {
        revision,
        preserved_block_ids,
        updated_block_ids,
        appended_block_ids,
        removed_block_ids,
        incomplete_tail_repaired,
        side_effects_emitted: 0,
    }
}

impl SemanticMarkdownStream {
    pub fn new(document_id: impl Into<String>) -> Result<Self, SemanticContentError> {
        let document_id = document_id.into();
        SemanticContentDocument::new(document_id.clone(), 0, Vec::new()).validate()?;
        Ok(Self {
            document_id,
            source: String::new(),
            snapshot: None,
            snapshot_revision: None,
            revision: 0,
            update_count: 0,
            last_error: None,
        })
    }

    fn push_validated_chunk(&mut self, chunk: &str) -> Result<u64, SemanticContentError> {
        if chunk.is_empty() {
            return Err(error("Markdown stream chunk must not be empty"));
        }
        if self.update_count >= MAX_SEMANTIC_MARKDOWN_STREAM_UPDATES {
            return Err(error(
                "Markdown stream update count exceeds the configured limit",
            ));
        }
        let next_len = self
            .source
            .len()
            .checked_add(chunk.len())
            .ok_or_else(|| error("Markdown stream source length overflow"))?;
        if next_len > crate::MAX_RUSHDOWN_MARKDOWN_BYTES {
            return Err(error(
                "Markdown stream exceeds the parser-at-once source limit",
            ));
        }
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or_else(|| error("Markdown stream revision overflow"))?;
        self.source.push_str(chunk);
        self.revision = next_revision;
        self.update_count += 1;
        Ok(next_revision)
    }

    /// Append one UTF-8 chunk and reparse the bounded accumulated source.
    pub fn append(
        &mut self,
        chunk: &str,
    ) -> Result<SemanticMarkdownStreamStatus, SemanticContentError> {
        let next_revision = self.push_validated_chunk(chunk)?;
        match parse_markdown_rushdown(self.document_id.clone(), &self.source) {
            Ok(document) => {
                self.snapshot = Some(document);
                self.snapshot_revision = Some(next_revision);
                self.last_error = None;
                Ok(SemanticMarkdownStreamStatus::SnapshotUpdated {
                    revision: next_revision,
                })
            }
            Err(parse_error) => {
                let reason = parse_error.to_string();
                self.last_error = Some(reason.clone());
                Ok(SemanticMarkdownStreamStatus::RetainedLastGood {
                    revision: next_revision,
                    reason,
                })
            }
        }
    }

    /// Append one UTF-8 chunk, repair any unclosed fenced code block for preview,
    /// and reconcile stable block IDs with zero emitted side effects.
    pub fn append_and_reconcile(
        &mut self,
        chunk: &str,
    ) -> Result<(SemanticMarkdownStreamStatus, StreamReconcileDelta), SemanticContentError> {
        let next_revision = self.push_validated_chunk(chunk)?;
        let repaired = detect_unclosed_fence_repair(&self.source);
        let parse_src = repaired.as_deref().unwrap_or(&self.source);
        let incomplete_tail_repaired = repaired.is_some();

        match parse_markdown_rushdown(self.document_id.clone(), parse_src) {
            Ok(mut document) => {
                if incomplete_tail_repaired {
                    let raw_len = self.source.len();
                    document.source_byte_len = raw_len;
                    for block in &mut document.blocks {
                        clamp_block_ranges(block, raw_len);
                    }
                    document.validate()?;
                }
                let delta = reconcile_blocks(
                    self.snapshot.as_ref(),
                    &mut document,
                    next_revision,
                    incomplete_tail_repaired,
                );
                self.snapshot = Some(document);
                self.snapshot_revision = Some(next_revision);
                self.last_error = None;
                Ok((
                    SemanticMarkdownStreamStatus::SnapshotUpdated {
                        revision: next_revision,
                    },
                    delta,
                ))
            }
            Err(parse_error) => {
                let reason = parse_error.to_string();
                self.last_error = Some(reason.clone());
                let preserved_block_ids = self
                    .snapshot
                    .as_ref()
                    .map(|doc| {
                        doc.blocks
                            .iter()
                            .map(|b| block_id_and_range(b).0.to_owned())
                            .collect()
                    })
                    .unwrap_or_default();
                Ok((
                    SemanticMarkdownStreamStatus::RetainedLastGood {
                        revision: next_revision,
                        reason,
                    },
                    StreamReconcileDelta {
                        revision: next_revision,
                        preserved_block_ids,
                        updated_block_ids: Vec::new(),
                        appended_block_ids: Vec::new(),
                        removed_block_ids: Vec::new(),
                        incomplete_tail_repaired,
                        side_effects_emitted: 0,
                    },
                ))
            }
        }
    }

    /// Verify that the reconciled stream snapshot matches a fresh full-source parse.
    pub fn verify_final_equivalence(&self) -> Result<bool, SemanticContentError> {
        let fresh = parse_markdown_rushdown(self.document_id.clone(), &self.source)?;
        Ok(self.snapshot.as_ref() == Some(&fresh))
    }

    /// Remap a byte-span selection anchor against the current reconciled snapshot.
    pub fn remap_selection_anchor(
        &self,
        anchor: &MarkdownSelectionAnchor,
    ) -> Option<MarkdownSelectionAnchor> {
        let doc = self.snapshot.as_ref()?;
        let max_len = doc.source_byte_len;
        let start = anchor.start_byte_in_source.min(max_len);
        let end = anchor.end_byte_in_source.min(max_len).max(start);

        let anchor_block_id = if doc
            .blocks
            .iter()
            .any(|b| block_id_and_range(b).0 == anchor.anchor_block_id)
        {
            anchor.anchor_block_id.clone()
        } else {
            doc.blocks
                .iter()
                .rev()
                .find(|b| block_id_and_range(b).1.start_byte <= start)
                .or_else(|| doc.blocks.first())
                .map(|b| block_id_and_range(b).0.to_owned())?
        };

        Some(MarkdownSelectionAnchor {
            anchor_block_id,
            start_byte_in_source: start,
            end_byte_in_source: end,
        })
    }

    /// Remap a scroll anchor against the current reconciled snapshot.
    pub fn remap_scroll_anchor(
        &self,
        anchor: &MarkdownScrollAnchor,
    ) -> Option<MarkdownScrollAnchor> {
        let doc = self.snapshot.as_ref()?;
        let anchor_block_id = if doc
            .blocks
            .iter()
            .any(|b| block_id_and_range(b).0 == anchor.anchor_block_id)
        {
            anchor.anchor_block_id.clone()
        } else {
            block_id_and_range(doc.blocks.last()?).0.to_owned()
        };
        Some(MarkdownScrollAnchor {
            anchor_block_id,
            offset_within_block_px: anchor.offset_within_block_px.max(0.0),
        })
    }

    /// Return the latest successfully parsed snapshot, if any.
    pub fn snapshot(&self) -> Option<&SemanticContentDocument> {
        self.snapshot.as_ref()
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    /// Return the input revision that produced the last successful snapshot.
    pub fn snapshot_revision(&self) -> Option<u64> {
        self.snapshot_revision
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn update_count(&self) -> usize {
        self.update_count
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Drop source and snapshots while retaining the validated document ID.
    pub fn reset(&mut self) -> Result<(), SemanticContentError> {
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or_else(|| error("Markdown stream revision overflow"))?;
        self.source.clear();
        self.snapshot = None;
        self.snapshot_revision = None;
        self.revision = next_revision;
        self.update_count = 0;
        self.last_error = None;
        Ok(())
    }
}

fn error(message: &str) -> SemanticContentError {
    SemanticContentError(message.to_owned())
}
