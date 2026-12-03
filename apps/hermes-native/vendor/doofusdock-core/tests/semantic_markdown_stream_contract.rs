#![cfg(feature = "markdown-rushdown")]

use doofusdock_core::{
    MAX_SEMANTIC_MARKDOWN_STREAM_UPDATES, SemanticMarkdownStream, SemanticMarkdownStreamStatus,
    parse_markdown_rushdown,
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
