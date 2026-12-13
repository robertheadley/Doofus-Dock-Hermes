#![cfg(feature = "markdown-rushdown")]

use doofusdock_core::{
    MAX_SEMANTIC_MARKDOWN_STREAM_UPDATES, MarkdownScrollAnchor, MarkdownSelectionAnchor,
    SemanticBlock, SemanticMarkdownStream, SemanticMarkdownStreamStatus, parse_markdown_rushdown,
};

#[test]
fn append_stream_keeps_complete_prefix_ids_and_matches_final_full_parse() {
    let mut stream = SemanticMarkdownStream::new("streamed-document").unwrap();
    let first = stream
        .append("# Title\n\nStable paragraph.\n\n**unfinished")
        .unwrap();
    assert!(matches!(
        first,
        SemanticMarkdownStreamStatus::SnapshotUpdated { revision: 1 }
    ));
    let first_snapshot = stream.snapshot().expect("first snapshot expected");
    let stable_prefix = first_snapshot.blocks[..2].to_vec();

    let second = stream
        .append("**\n\n> Quoted note\n\n---\n\n![cat](cat.png)\n\n3. ordered\n   - nested\n\n- first paragraph\n\n  second paragraph\n")
        .unwrap();
    assert!(matches!(
        second,
        SemanticMarkdownStreamStatus::SnapshotUpdated { revision: 2 }
    ));
    let final_snapshot = stream.snapshot().expect("final snapshot expected");
    let full_parse = parse_markdown_rushdown("streamed-document", stream.source()).unwrap();
    assert_eq!(final_snapshot, &full_parse);
    assert_eq!(final_snapshot.blocks[..2], stable_prefix);
    assert_eq!(stream.revision(), 2);
}

#[test]
fn rejected_prefix_retains_last_good_snapshot_and_recovers_after_reset() {
    let mut stream = SemanticMarkdownStream::new("stream-recovery").unwrap();
    stream.append("known-good").unwrap();
    let last_good = stream.snapshot().unwrap().clone();
    let rejected = stream.append("\n\n<script>unsupported</script>").unwrap();
    assert!(matches!(
        rejected,
        SemanticMarkdownStreamStatus::RetainedLastGood { revision: 2, .. }
    ));
    assert_eq!(stream.snapshot(), Some(&last_good));
    assert_eq!(stream.snapshot_revision(), Some(1));
    assert!(stream.last_error().is_some());
    assert!(stream.source().ends_with("<script>unsupported</script>"));

    stream.reset().unwrap();
    assert!(stream.source().is_empty());
    assert!(stream.snapshot().is_none());
    assert_eq!(stream.snapshot_revision(), None);
    assert_eq!(stream.revision(), 3);
    assert!(stream.last_error().is_none());
    assert!(matches!(
        stream.append("new source").unwrap(),
        SemanticMarkdownStreamStatus::SnapshotUpdated { revision: 4 }
    ));
    assert_eq!(stream.snapshot_revision(), Some(4));
}

#[test]
fn append_policy_limits_reject_without_mutating_the_stream() {
    let mut stream = SemanticMarkdownStream::new("stream-limits").unwrap();
    assert!(stream.append("").is_err());
    assert_eq!(stream.revision(), 0);

    for _ in 0..MAX_SEMANTIC_MARKDOWN_STREAM_UPDATES {
        stream.append("x").unwrap();
    }
    let source_before_rejection = stream.source().to_owned();
    assert!(stream.append("y").is_err());
    assert_eq!(stream.source(), source_before_rejection);
    assert_eq!(stream.update_count(), MAX_SEMANTIC_MARKDOWN_STREAM_UPDATES);

    let mut oversized = SemanticMarkdownStream::new("stream-oversized").unwrap();
    let too_large = "x".repeat(doofusdock_core::MAX_RUSHDOWN_MARKDOWN_BYTES + 1);
    assert!(oversized.append(&too_large).is_err());
    assert!(oversized.source().is_empty());
    assert_eq!(oversized.revision(), 0);
}

#[test]
fn streaming_reconciles_unclosed_fence_preserves_prefix_ids_anchors_and_final_equivalence() {
    let mut stream = SemanticMarkdownStream::new("stream-reconcile").unwrap();

    // Chunk 1: completed heading + intro + unclosed fenced code block.
    let (s1, d1) = stream
        .append_and_reconcile("# Audio Engine\n\nSignal graph overview.\n\n```rust\nlet sr = 48_")
        .unwrap();
    assert!(matches!(
        s1,
        SemanticMarkdownStreamStatus::SnapshotUpdated { revision: 1 }
    ));
    assert!(d1.incomplete_tail_repaired);
    assert_eq!(d1.side_effects_emitted, 0);
    let snap1 = stream.snapshot().unwrap().clone();
    assert_eq!(snap1.blocks.len(), 3);
    assert!(matches!(snap1.blocks[2], SemanticBlock::Code { .. }));

    let SemanticBlock::Paragraph {
        id: intro_id,
        range: intro_range,
        ..
    } = &snap1.blocks[1]
    else {
        panic!("expected intro paragraph");
    };
    let sel_anchor = MarkdownSelectionAnchor {
        anchor_block_id: intro_id.clone(),
        start_byte_in_source: intro_range.start_byte,
        end_byte_in_source: intro_range.end_byte,
    };
    let scroll_anchor = MarkdownScrollAnchor {
        anchor_block_id: intro_id.clone(),
        offset_within_block_px: 12.5,
    };

    // Chunk 2: finishes code block line, closes fence, and adds trailing paragraph.
    let (s2, d2) = stream
        .append_and_reconcile("000;\n```\n\nFinal status line.\n")
        .unwrap();
    assert!(matches!(
        s2,
        SemanticMarkdownStreamStatus::SnapshotUpdated { revision: 2 }
    ));
    assert!(!d2.incomplete_tail_repaired);
    assert_eq!(d2.side_effects_emitted, 0);
    assert_eq!(d2.preserved_block_ids.len(), 2);
    assert_eq!(d2.updated_block_ids.len(), 1);
    assert!(d2.preserved_block_ids.contains(intro_id));
    assert_eq!(d2.appended_block_ids.len(), 1);

    let remapped_sel = stream.remap_selection_anchor(&sel_anchor).unwrap();
    assert_eq!(remapped_sel.anchor_block_id, *intro_id);
    assert_eq!(remapped_sel.end_byte_in_source, intro_range.end_byte);
    let remapped_scroll = stream.remap_scroll_anchor(&scroll_anchor).unwrap();
    assert_eq!(remapped_scroll.anchor_block_id, *intro_id);

    assert!(stream.verify_final_equivalence().unwrap());
    let fresh = parse_markdown_rushdown("stream-reconcile", stream.source()).unwrap();
    assert_eq!(stream.snapshot(), Some(&fresh));
}
