#![cfg(feature = "markdown-rushdown")]

use doofusdock_core::{
    MAX_RUSHDOWN_MARKDOWN_BYTES, SemanticBlock, SemanticInlineKind, parse_markdown_rushdown,
};

#[test]
fn parses_supported_blocks_inert_links_and_deterministic_ids() {
    let source = "# Héading\n\nA [link](https://example.com/path) and `code`.\n\n- first\n- second\n\n```rs\nfn main() {}\n```\n";
    let first = parse_markdown_rushdown("doc", source).unwrap();
    let second = parse_markdown_rushdown("doc", source).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.source_byte_len, source.len());
    assert!(matches!(
        first.blocks[0],
        SemanticBlock::Heading { level: 1, .. }
    ));
    let SemanticBlock::Paragraph { content, .. } = &first.blocks[1] else {
        panic!("paragraph expected")
    };
    assert!(content.iter().any(|inline| matches!(
        &inline.content,
        SemanticInlineKind::Link { destination, .. } if destination == "https://example.com/path"
    )));
    assert!(matches!(
        first.blocks[2],
        SemanticBlock::List { ordered: false, .. }
    ));
    assert!(
        matches!(first.blocks[3], SemanticBlock::Code { language: Some(ref language), .. } if language == "rs")
    );
    for block in &first.blocks {
        match block {
            SemanticBlock::Paragraph { range, .. }
            | SemanticBlock::Heading { range, .. }
            | SemanticBlock::List { range, .. }
            | SemanticBlock::Code { range, .. }
            | SemanticBlock::Extension { range, .. }
            | SemanticBlock::Table { range, .. } => {
                assert!(range.start_byte <= range.end_byte);
                assert!(range.end_byte <= source.len());
                assert!(source.is_char_boundary(range.start_byte));
                assert!(source.is_char_boundary(range.end_byte));
                let inlines = match block {
                    SemanticBlock::Paragraph { content, .. }
                    | SemanticBlock::Heading { content, .. } => Some(content.as_slice()),
                    _ => None,
                };
                if let Some(inlines) = inlines {
                    assert_inline_ranges(inlines, range.start_byte, range.end_byte, source);
                }
                if let SemanticBlock::List { items, .. } = block {
                    for item in items {
                        assert_inline_ranges(
                            &item.content,
                            item.range.start_byte,
                            item.range.end_byte,
                            source,
                        );
                    }
                }
            }
            _ => panic!("unexpected semantic block variant"),
        }
    }
}

#[test]
fn markdown_links_reject_unsafe_schemes_and_backslash_destinations() {
    for destination in [
        "javascript:alert(1)",
        "JaVaScRiPt:alert(1)",
        "data:text/html,unsafe",
        "file:///private/path",
        "vbscript:msgbox(1)",
        "https:\\example.com\\path",
    ] {
        let source = format!("[link]({destination})");
        assert!(
            parse_markdown_rushdown("doc", &source).is_err(),
            "unsafe destination accepted: {destination:?}"
        );
    }

    for destination in [
        "https://example.com/path",
        "http://example.com/path",
        "mailto:team@example.com",
        "/docs/guide",
        "../guide",
        "#section",
    ] {
        let source = format!("[link]({destination})");
        assert!(
            parse_markdown_rushdown("doc", &source).is_ok(),
            "safe destination rejected: {destination:?}"
        );
    }
}

#[test]
fn unsupported_constructs_fail_closed_instead_of_losing_content() {
    for source in ["> quote", "<script>bad()</script>", "![alt](x.png)", "---"] {
        let error = parse_markdown_rushdown("doc", source).unwrap_err();
        assert!(
            error.0.contains("unsupported Rushdown"),
            "{source:?}: {error}"
        );
    }
    let formatted = parse_markdown_rushdown("doc", "*em* and **strong**").unwrap();
    let SemanticBlock::Paragraph { content, .. } = &formatted.blocks[0] else {
        panic!("paragraph expected")
    };
    assert!(content.iter().any(|inline| matches!(
        &inline.content,
        SemanticInlineKind::Emphasis { content }
            if content.iter().any(|child| matches!(&child.content, SemanticInlineKind::Text { text } if text == "em"))
    )));
    assert!(content.iter().any(|inline| matches!(
        &inline.content,
        SemanticInlineKind::Strong { content }
            if content.iter().any(|child| matches!(&child.content, SemanticInlineKind::Text { text } if text == "strong"))
    )));
    let emphasis = content
        .iter()
        .find(|inline| matches!(&inline.content, SemanticInlineKind::Emphasis { .. }))
        .expect("emphasis wrapper expected");
    assert_eq!((emphasis.range.start_byte, emphasis.range.end_byte), (1, 3));
    let strong = content
        .iter()
        .find(|inline| matches!(&inline.content, SemanticInlineKind::Strong { .. }))
        .expect("strong wrapper expected");
    assert_eq!((strong.range.start_byte, strong.range.end_byte), (11, 17));
    assert_inline_ranges(
        content,
        0,
        "*em* and **strong**".len(),
        "*em* and **strong**",
    );
    assert!(parse_markdown_rushdown("doc", "- outer\n  - inner\n").is_err());
    assert!(parse_markdown_rushdown("doc", "3. starts at three\n").is_err());
    assert!(parse_markdown_rushdown("doc", "- first paragraph\n\n  second paragraph\n").is_err());
}

#[test]
fn parses_gfm_tables_with_alignment_formatting_ranges_and_deterministic_ids() {
    use doofusdock_core::SemanticTableCellAlignment as Alignment;

    let source = "| Nämé | Score |\n| :--- | ---: |\n| **Éda** | `10` |\n| Bob | 8 |\n";
    let first = parse_markdown_rushdown("table-doc", source).unwrap();
    let second = parse_markdown_rushdown("table-doc", source).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.schema_version, 3);
    let SemanticBlock::Table {
        range,
        header,
        rows,
        ..
    } = &first.blocks[0]
    else {
        panic!("a GFM table should become a typed table block")
    };
    assert_eq!(header.cells.len(), 2);
    assert_eq!(header.cells[0].alignment, Alignment::Left);
    assert_eq!(header.cells[1].alignment, Alignment::Right);
    assert_eq!(rows.len(), 2);
    assert!(matches!(
        rows[0].cells[0].content[0].content,
        SemanticInlineKind::Strong { .. }
    ));
    assert!(matches!(
        rows[0].cells[1].content[0].content,
        SemanticInlineKind::Code { .. }
    ));
    assert!(range.start_byte < range.end_byte && range.end_byte <= source.len());
    for row in std::iter::once(header).chain(rows) {
        assert!(row.range.start_byte >= range.start_byte);
        assert!(row.range.end_byte <= range.end_byte);
        for cell in &row.cells {
            assert!(cell.range.start_byte >= row.range.start_byte);
            assert!(cell.range.end_byte <= row.range.end_byte);
            assert!(source.is_char_boundary(cell.range.start_byte));
            assert!(source.is_char_boundary(cell.range.end_byte));
            assert_inline_ranges(
                &cell.content,
                cell.range.start_byte,
                cell.range.end_byte,
                source,
            );
        }
    }
    first.validate().unwrap();
    let projection = first.to_urne_projection().unwrap();
    assert!(
        projection
            .nodes
            .iter()
            .any(|node| node.node_type == "table")
    );
    assert!(
        projection
            .nodes
            .iter()
            .any(|node| node.node_type == "table_header_cell")
    );

    let escaped_pipe = parse_markdown_rushdown(
        "escaped-pipe-table",
        "| Name | Memo |\n| --- | --- |\n| Ada | x\\|y |\n",
    )
    .unwrap();
    let SemanticBlock::Table { rows, .. } = &escaped_pipe.blocks[0] else {
        panic!("escaped pipe table should remain structured")
    };
    assert_eq!(rows[0].cells.len(), 2);
    let escaped_cell_text = semantic_text(&rows[0].cells[1].content);
    assert!(escaped_cell_text.contains("x|y"), "{escaped_cell_text:?}");

    let surplus_cells = "| A | B |\n| --- | --- |\n| x | y | excess |\n";
    let error = parse_markdown_rushdown("surplus-cells", surplus_cells).unwrap_err();
    assert!(error.0.contains("excess cells would be lost"), "{error}");

    let short_and_empty = parse_markdown_rushdown(
        "short-empty-table",
        "| A | B |\n| --- | --- |\n| | only |\n| short |\n",
    )
    .unwrap();
    let SemanticBlock::Table { rows, .. } = &short_and_empty.blocks[0] else {
        panic!("short rows should be padded without losing the table structure")
    };
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.cells.len() == 2));
    assert!(rows[0].cells[0].content.is_empty());

    let header_only = parse_markdown_rushdown("header-only", "| A | B |\n| --- | --- |\n").unwrap();
    assert!(matches!(
        &header_only.blocks[0],
        SemanticBlock::Table { rows, .. } if rows.is_empty()
    ));

    let linked = parse_markdown_rushdown(
        "linked-table",
        "| Ref |\n| --- |\n| [manual](https://example.com/docs) |\n",
    )
    .unwrap();
    let SemanticBlock::Table { rows, .. } = &linked.blocks[0] else {
        panic!("linked table should remain structured")
    };
    assert!(matches!(
        &rows[0].cells[0].content[0].content,
        SemanticInlineKind::Link { .. }
    ));
    let linked_projection = linked.to_urne_projection().unwrap();
    assert!(
        linked_projection
            .nodes
            .iter()
            .any(|node| { node.node_type == "link" && node.metadata["inert"] == true })
    );
    let unsafe_link_table = "| Ref |\n| --- |\n| [bad](javascript:alert(1)) |\n";
    assert!(parse_markdown_rushdown("unsafe-table-link", unsafe_link_table).is_err());

    let all_alignments = parse_markdown_rushdown(
        "all-alignments",
        "| L | C | R | N |\n| :--- | :---: | ---: | --- |\n| l | c | r | n |\n",
    )
    .unwrap();
    let SemanticBlock::Table { header, .. } = &all_alignments.blocks[0] else {
        panic!("alignment table should be structured")
    };
    assert_eq!(
        header
            .cells
            .iter()
            .map(|cell| cell.alignment)
            .collect::<Vec<_>>(),
        vec![
            Alignment::Left,
            Alignment::Center,
            Alignment::Right,
            Alignment::None
        ]
    );
}

#[test]
fn validates_document_identity_and_bounds_reference_link_expansion() {
    assert!(parse_markdown_rushdown("bad id", "valid").is_err());
    let destination = "d".repeat(4_400);
    let source = format!(
        "[r]: <https://{destination}>\n\n{}",
        "[x][r] ".repeat(1_000)
    );
    assert!(source.len() < MAX_RUSHDOWN_MARKDOWN_BYTES);
    let error = parse_markdown_rushdown("doc", &source).unwrap_err();
    assert!(error.0.contains("content byte limit"), "{error}");
}

#[test]
fn source_and_conversion_limits_are_enforced() {
    assert!(parse_markdown_rushdown("doc", &"x".repeat(MAX_RUSHDOWN_MARKDOWN_BYTES)).is_ok());
    let too_large = "x".repeat(MAX_RUSHDOWN_MARKDOWN_BYTES + 1);
    assert!(
        parse_markdown_rushdown("doc", &too_large)
            .unwrap_err()
            .0
            .contains("limit")
    );

    let many_nodes = (0..2_100).map(|_| "x").collect::<Vec<_>>().join("\n\n");
    assert!(
        parse_markdown_rushdown("doc", &many_nodes)
            .unwrap_err()
            .0
            .contains("node limit")
    );
}

fn semantic_text(inlines: &[doofusdock_core::SemanticInline]) -> String {
    let mut text = String::new();
    for inline in inlines {
        match &inline.content {
            SemanticInlineKind::Text { text: value } | SemanticInlineKind::Code { text: value } => {
                text.push_str(value);
            }
            SemanticInlineKind::Link { content, .. }
            | SemanticInlineKind::Emphasis { content }
            | SemanticInlineKind::Strong { content } => text.push_str(&semantic_text(content)),
            SemanticInlineKind::Extension { .. } => {}
            _ => {}
        }
    }
    text
}

fn assert_inline_ranges(
    inlines: &[doofusdock_core::SemanticInline],
    parent_start: usize,
    parent_end: usize,
    source: &str,
) {
    for inline in inlines {
        assert!(inline.range.start_byte <= inline.range.end_byte);
        assert!(inline.range.start_byte >= parent_start);
        assert!(inline.range.end_byte <= parent_end);
        assert!(source.is_char_boundary(inline.range.start_byte));
        assert!(source.is_char_boundary(inline.range.end_byte));
        if let SemanticInlineKind::Link { content, .. }
        | SemanticInlineKind::Emphasis { content }
        | SemanticInlineKind::Strong { content } = &inline.content
            && !content.is_empty()
        {
            assert!(inline.range.start_byte < inline.range.end_byte);
            assert_inline_ranges(
                content,
                inline.range.start_byte,
                inline.range.end_byte,
                source,
            );
        }
    }
}
