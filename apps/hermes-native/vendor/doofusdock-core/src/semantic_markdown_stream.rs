//! Bounded append-only Markdown snapshots built on full-source Rushdown parses.
//!
//! This adapter accepts chunks, retries the complete accumulated source after
//! each chunk, and retains the last valid snapshot if a partial source is
//! rejected. It does not expose parser tokens or perform rendering/actions.

use crate::{SemanticContentDocument, SemanticContentError, parse_markdown_rushdown};

pub const MAX_SEMANTIC_MARKDOWN_STREAM_UPDATES: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SemanticMarkdownStreamStatus {
    SnapshotUpdated { revision: u64 },
    RetainedLastGood { revision: u64, reason: String },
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

impl SemanticMarkdownStream {
    pub fn new(document_id: impl Into<String>) -> Result<Self, SemanticContentError> {
        let document_id = document_id.into();
        // Validate the stable caller identity before accepting any source.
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

    /// Append one UTF-8 chunk and reparse the bounded accumulated source.
    ///
    /// An accepted chunk is retained even when parsing rejects the current
    /// prefix, so a later chunk can complete unfinished syntax. Policy errors
    /// (empty chunk, byte cap, or update cap) leave the stream unchanged.
    pub fn append(
        &mut self,
        chunk: &str,
    ) -> Result<SemanticMarkdownStreamStatus, SemanticContentError> {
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

        let mut next_source = self.source.clone();
        next_source.push_str(chunk);
        let next_revision = self
            .revision
            .checked_add(1)
            .ok_or_else(|| error("Markdown stream revision overflow"))?;
        self.source = next_source;
        self.revision = next_revision;
        self.update_count += 1;

        match parse_markdown_rushdown(self.document_id.clone(), &self.source) {
            Ok(document) => {
                self.snapshot = Some(document);
                self.snapshot_revision = Some(self.revision);
                self.last_error = None;
                Ok(SemanticMarkdownStreamStatus::SnapshotUpdated {
                    revision: self.revision,
                })
            }
            Err(parse_error) => {
                let reason = parse_error.to_string();
                self.last_error = Some(reason.clone());
                Ok(SemanticMarkdownStreamStatus::RetainedLastGood {
                    revision: self.revision,
                    reason,
                })
            }
        }
    }

    /// Return the latest successfully parsed snapshot, if any.
    pub fn snapshot(&self) -> Option<&SemanticContentDocument> {
        self.snapshot.as_ref()
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    /// Return the input revision that produced the last successful snapshot.
    ///
    /// This can be older than [`Self::revision`] after parser rejection.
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
    ///
    /// The revision advances so clients that key state by document ID and
    /// revision cannot mistake a reset stream for an earlier snapshot.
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
