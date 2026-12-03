#![cfg(feature = "markdown-rushdown")]

use doofusdock_core::{
    MAX_RUSHDOWN_MARKDOWN_BYTES, SemanticBlock, SemanticInline, SemanticInlineKind,
    parse_markdown_rushdown,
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
            | SemanticBlock::TaskList { range, .. }
            | SemanticBlock::Code { range, .. }
            | SemanticBlock::Extension { range, .. }
            | SemanticBlock::Table { range, .. }
            | SemanticBlock::BlockQuote { range, .. }
            | SemanticBlock::ThematicBreak { range, .. } => {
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
                if let SemanticBlock::TaskList { items, .. } = block {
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
fn parses_strikethrough_as_nested_formatting_and_keeps_links_inert() {
    let plain_source = "~~gone~~";
    let plain = parse_markdown_rushdown("strike-plain", plain_source).unwrap();
    assert_eq!(plain.schema_version, 9);
    let SemanticBlock::Paragraph { content, .. } = &plain.blocks[0] else {
        panic!("paragraph expected")
    };
    let [strike] = content.as_slice() else {
        panic!("one semantic strikethrough wrapper expected")
    };
    assert_eq!(strike.range.start_byte, 2);
    assert_eq!(strike.range.end_byte, 6);
    let SemanticInlineKind::Strikethrough { content } = &strike.content else {
        panic!("strikethrough node expected")
    };
    assert!(matches!(
        content.as_slice(),
        [SemanticInline { content: SemanticInlineKind::Text { text }, .. }] if text == "gone"
    ));

    let unicode_source = "~~éclair~~";
    let unicode = parse_markdown_rushdown("strike-unicode", unicode_source).unwrap();
    let SemanticBlock::Paragraph { content, .. } = &unicode.blocks[0] else {
        panic!("paragraph expected")
    };
    let SemanticInlineKind::Strikethrough { content } = &content[0].content else {
        panic!("unicode strikethrough wrapper expected")
    };
    assert_eq!(
        (content[0].range.start_byte, content[0].range.end_byte),
        (2, 9)
    );
    assert!(matches!(
        &content[0].content,
        SemanticInlineKind::Text { text } if text == "éclair"
    ));
    assert_eq!(unicode.source_byte_len, unicode_source.len());
    unicode.validate().unwrap();

    let nested_source = "~~**bold** and [link](https://example.com)~~";
    let nested = parse_markdown_rushdown("strike-nested", nested_source).unwrap();
    let SemanticBlock::Paragraph { content, .. } = &nested.blocks[0] else {
        panic!("paragraph expected")
    };
    let SemanticInlineKind::Strikethrough { content } = &content[0].content else {
        panic!("outer strikethrough wrapper expected")
    };
    assert!(content.iter().any(|inline| matches!(
        &inline.content,
        SemanticInlineKind::Strong { content }
            if matches!(content.as_slice(), [SemanticInline { content: SemanticInlineKind::Text { text }, .. }] if text == "bold")
    )));
    let link = content
        .iter()
        .find(|inline| matches!(&inline.content, SemanticInlineKind::Link { .. }))
        .expect("link label should remain represented under strikethrough");
    assert!(link.range.start_byte < link.range.end_byte);
    assert!(link.range.end_byte <= nested_source.len());
    assert!(matches!(
        &link.content,
        SemanticInlineKind::Link { destination, content }
            if destination == "https://example.com"
                && matches!(content.as_slice(), [SemanticInline { content: SemanticInlineKind::Text { text }, .. }] if text == "link")
    ));
    nested.validate().unwrap();
    let projection = nested.to_urne_projection().unwrap();
    assert!(projection.nodes.iter().any(|node| {
        node.node_type == "strikethrough"
            && node.id == format!("semantic:{}:{}", nested.document_id, content_id(&nested))
    }));
}

#[test]
fn parses_soft_and_hard_line_breaks_with_zero_width_source_anchors() {
    use doofusdock_core::SemanticLineBreakKind as BreakKind;

    let cases = [
        ("soft-lf", "a\nb", BreakKind::Soft, 1),
        ("soft-crlf", "a\r\nb", BreakKind::Soft, 1),
        ("hard-two-spaces", "a  \nb", BreakKind::Hard, 1),
        ("hard-two-spaces-crlf", "a  \r\nb", BreakKind::Hard, 1),
        ("hard-backslash", "a\\\nb", BreakKind::Hard, 1),
        ("hard-backslash-crlf", "a\\\r\nb", BreakKind::Hard, 1),
        ("unicode-hard", "é  \nb", BreakKind::Hard, 2),
    ];

    for (document_id, source, expected_kind, expected_anchor) in cases {
        let document = parse_markdown_rushdown(document_id, source).unwrap();
        let SemanticBlock::Paragraph { content, .. } = &document.blocks[0] else {
            panic!("paragraph expected for {document_id}")
        };
        let breaks = content
            .iter()
            .filter_map(|inline| match inline.content {
                SemanticInlineKind::LineBreak { break_kind: kind } => Some((inline, kind)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(breaks.len(), 1, "{document_id}: {content:#?}");
        let (inline, actual_kind) = breaks[0];
        assert_eq!(actual_kind, expected_kind, "{document_id}");
        assert_eq!(
            (inline.range.start_byte, inline.range.end_byte),
            (expected_anchor, expected_anchor),
            "{document_id}"
        );
        assert!(source.is_char_boundary(inline.range.start_byte));
        document.validate().unwrap();
        let projection = document.to_urne_projection().unwrap();
        let break_node = projection
            .nodes
            .iter()
            .find(|node| node.id == format!("semantic:{}:{}", document.document_id, inline.id))
            .unwrap();
        assert_eq!(break_node.node_type, "line_break");
        assert_eq!(
            break_node.metadata["break_kind"],
            if expected_kind == BreakKind::Hard {
                "hard"
            } else {
                "soft"
            }
        );
    }

    let escaped_source = "a\\\\\nb";
    let escaped = parse_markdown_rushdown("escaped-backslash", escaped_source).unwrap();
    let SemanticBlock::Paragraph { content, .. } = &escaped.blocks[0] else {
        panic!("paragraph expected")
    };
    let escaped_breaks = content
        .iter()
        .filter_map(|inline| match inline.content {
            SemanticInlineKind::LineBreak { break_kind: kind } => Some(kind),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(escaped_breaks, [BreakKind::Soft]);
}

#[test]
fn parses_gfm_task_items_without_checkbox_syntax_in_content() {
    use doofusdock_core::SemanticTaskState::{Active, Completed};

    let source = "- [ ] pending\n- [x] finished\n- ordinary\n";
    let document = parse_markdown_rushdown("tasks", source).unwrap();
    assert_eq!(document.schema_version, 9);
    let SemanticBlock::TaskList { items, .. } = &document.blocks[0] else {
        panic!("list expected")
    };
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].task_state, Some(Active));
    assert_eq!(items[1].task_state, Some(Completed));
    assert_eq!(items[2].task_state, None);
    let item_text = |index: usize| {
        let SemanticInlineKind::Text { text } = &items[index].content[0].content else {
            panic!("text expected")
        };
        text.as_str()
    };
    assert_eq!(item_text(0), "pending");
    assert_eq!(item_text(1), "finished");
    assert_eq!(item_text(2), "ordinary");
    assert!(!items[0].content.iter().any(|inline| {
        matches!(&inline.content, SemanticInlineKind::Text { text } if text.contains("[ ]"))
    }));
    for item in items {
        assert!(source.is_char_boundary(item.range.start_byte));
        assert!(source.is_char_boundary(item.range.end_byte));
        assert_inline_ranges(
            &item.content,
            item.range.start_byte,
            item.range.end_byte,
            source,
        );
    }
    let projection = document.to_urne_projection().unwrap();
    let task_items = projection
        .nodes
        .iter()
        .filter(|node| node.node_type == "list_item")
        .collect::<Vec<_>>();
    assert_eq!(task_items[0].metadata["task_state"], "active");
    assert_eq!(task_items[1].metadata["task_state"], "completed");
    assert!(task_items[2].metadata.get("task_state").is_none());
}

fn content_id(document: &doofusdock_core::SemanticContentDocument) -> &str {
    let SemanticBlock::Paragraph { content, .. } = &document.blocks[0] else {
        unreachable!()
    };
    content[0].id.as_str()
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
fn gfm_linkify_converts_bare_urls_and_email_with_bounded_inert_destinations() {
    for probe in [
        "https://example.com/path",
        "www.example.org/docs",
        "me@example.com",
        "<https://safe.example/x>",
        "`www.code.example`",
        "[manual](https://manual.example)",
        "ftp://files.example",
    ] {
        assert!(
            parse_markdown_rushdown("linkify-probe", probe).is_ok(),
            "linkify parse failed for {probe:?}"
        );
    }
    let source = "Héy https://example.com/path, www.example.org/docs! me@example.com. <https://safe.example/x> `www.code.example` [manual](https://manual.example) ftp://files.example";
    let document = parse_markdown_rushdown("linkify", source)
        .unwrap_or_else(|error| panic!("linkify parse failed for {source:?}: {error}"));
    let SemanticBlock::Paragraph { content, .. } = &document.blocks[0] else {
        panic!("paragraph expected")
    };

    let links = content
        .iter()
        .filter_map(|inline| match &inline.content {
            SemanticInlineKind::Link {
                destination,
                content,
            } => Some((
                destination.as_str(),
                semantic_text(content),
                inline.range.start_byte,
                inline.range.end_byte,
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        links
            .iter()
            .map(|link| (link.0, link.1.as_str()))
            .collect::<Vec<_>>(),
        [
            ("https://example.com/path", "https://example.com/path"),
            ("http://www.example.org/docs", "www.example.org/docs"),
            ("mailto:me@example.com", "me@example.com"),
            ("https://safe.example/x", "https://safe.example/x"),
            ("https://manual.example", "manual"),
        ]
    );
    for (destination, label, start, end) in links {
        assert_eq!(&source[start..end], label);
        assert!(source.is_char_boundary(start) && source.is_char_boundary(end));
        assert!(!destination.starts_with("ftp:"));
    }
    assert!(content.iter().any(|inline| matches!(
        &inline.content,
        SemanticInlineKind::Code { text } if text == "www.code.example"
    )));
    assert!(content.iter().any(|inline| matches!(
        &inline.content,
        SemanticInlineKind::Text { text } if text.contains("ftp://files.example")
    )));
    assert!(
        document
            .to_urne_projection()
            .unwrap()
            .nodes
            .iter()
            .any(|node| { node.node_type == "link" && node.metadata.get("destination").is_some() })
    );
}

#[test]
fn parses_images_as_inert_alt_text_with_source_ranges_and_safe_destinations() {
    let source = "Héy ![猫](https://img.example/cat.png \"portrait\") then ![](../empty.png) and ![ref][cat] and ![*strong*](relative.png)\n\n[cat]: /assets/ref.png\n";
    let document = parse_markdown_rushdown("images", source).unwrap();
    assert_eq!(document.schema_version, 9);
    let SemanticBlock::Paragraph { content, .. } = &document.blocks[0] else {
        panic!("paragraph expected")
    };
    let images = content
        .iter()
        .filter_map(|inline| match &inline.content {
            SemanticInlineKind::Image {
                destination,
                title,
                alt,
            } => Some((
                destination.as_str(),
                title.as_deref(),
                alt.as_str(),
                inline.range.start_byte,
                inline.range.end_byte,
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(images.len(), 4);
    assert_eq!(
        images
            .iter()
            .map(|image| (image.0, image.1, image.2))
            .collect::<Vec<_>>(),
        [
            ("https://img.example/cat.png", Some("portrait"), "猫"),
            ("../empty.png", None, ""),
            ("/assets/ref.png", None, "ref"),
            ("relative.png", None, "strong"),
        ]
    );
    let cat_range = (
        source.find("猫").unwrap(),
        source.find("猫").unwrap() + "猫".len(),
    );
    assert_eq!((images[0].3, images[0].4), cat_range);
    let empty_anchor = source.find("![]").unwrap() + 2;
    assert_eq!((images[1].3, images[1].4), (empty_anchor, empty_anchor));
    let ref_range = (
        source.find("![ref]").unwrap() + 2,
        source.find("![ref]").unwrap() + 5,
    );
    assert_eq!((images[2].3, images[2].4), ref_range);
    let strong_range = (
        source.find("![*strong*]").unwrap() + 3,
        source.find("![*strong*]").unwrap() + 9,
    );
    assert_eq!((images[3].3, images[3].4), strong_range);
    for image in &images {
        assert!(source.is_char_boundary(image.3) && source.is_char_boundary(image.4));
    }
    let projection = document.to_urne_projection().unwrap();
    let projected_images = projection
        .nodes
        .iter()
        .filter(|node| node.node_type == "image")
        .collect::<Vec<_>>();
    assert_eq!(projected_images.len(), 4);
    assert!(
        projected_images
            .iter()
            .all(|node| node.metadata["inert"] == true)
    );
    assert!(projected_images.iter().any(|node| node.label == "猫"));

    for destination in [
        "javascript:alert(1)",
        "data:image/png;base64,AAAA",
        "mailto:image@example.com",
        "image\\path.png",
    ] {
        let markdown = format!("![alt]({destination})");
        assert!(
            parse_markdown_rushdown("unsafe-image", &markdown).is_err(),
            "accepted unsafe image destination {destination:?}"
        );
    }
}

#[test]
fn unsupported_constructs_fail_closed_instead_of_losing_content() {
    for source in ["<script>bad()</script>", "a <span>x</span>"] {
        let error = parse_markdown_rushdown("doc", source).unwrap_err();
        assert!(
            error.0.contains("unsupported Rushdown"),
            "{source:?}: {error}"
        );
    }
    assert!(parse_markdown_rushdown("doc", "![alt](x.png)").is_ok());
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
    assert!(parse_markdown_rushdown("doc", "- outer\n  - inner\n").is_ok());
    assert!(parse_markdown_rushdown("doc", "3. starts at three\n").is_ok());
    assert!(parse_markdown_rushdown("doc", "- first paragraph\n\n  second paragraph\n").is_ok());
    assert!(parse_markdown_rushdown("doc", "- outer\n  <script>bad()</script>\n").is_err());
}

#[test]
fn parses_nested_loose_and_start_aware_structured_lists() {
    use doofusdock_core::{SemanticBlock, SemanticTaskState};

    let nested_source = "- outer\n  - inner\n";
    let nested = parse_markdown_rushdown("nested-list", nested_source).unwrap();
    let SemanticBlock::StructuredList {
        ordered,
        start,
        tight,
        items,
        ..
    } = &nested.blocks[0]
    else {
        panic!("nested list should use the structured-list schema")
    };
    assert!(!ordered);
    assert_eq!(*start, None);
    assert!(*tight);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].blocks.len(), 2);
    assert!(matches!(items[0].blocks[1], SemanticBlock::List { .. }));
    nested.validate().unwrap();

    let loose_source = "- first paragraph\n\n  second paragraph\n";
    let loose = parse_markdown_rushdown("loose-list", loose_source).unwrap();
    let SemanticBlock::StructuredList { tight, items, .. } = &loose.blocks[0] else {
        panic!("loose list should use the structured-list schema")
    };
    assert!(!tight);
    assert_eq!(items[0].blocks.len(), 2);
    assert!(
        items[0]
            .blocks
            .iter()
            .all(|block| matches!(block, SemanticBlock::Paragraph { .. }))
    );
    loose.validate().unwrap();

    let ordered_source = "3. third\n4. fourth\n";
    let ordered = parse_markdown_rushdown("ordered-list", ordered_source).unwrap();
    let SemanticBlock::StructuredList {
        ordered: is_ordered,
        start,
        items,
        ..
    } = &ordered.blocks[0]
    else {
        panic!("non-default ordered list should use the structured-list schema")
    };
    assert!(*is_ordered);
    assert_eq!(*start, Some(3));
    assert_eq!(items.len(), 2);
    ordered.validate().unwrap();

    let zero_start = parse_markdown_rushdown("zero-start-list", "0. zero\n").unwrap();
    let SemanticBlock::StructuredList { start, .. } = &zero_start.blocks[0] else {
        panic!("non-default ordered list should use the structured-list schema")
    };
    assert_eq!(*start, Some(0));
    zero_start.validate().unwrap();

    let task_source = "- [x] outer\n  - [ ] inner\n";
    let task = parse_markdown_rushdown("nested-tasks", task_source).unwrap();
    let SemanticBlock::StructuredList { items, .. } = &task.blocks[0] else {
        panic!("nested task list should use the structured-list schema")
    };
    assert_eq!(items[0].task_state, Some(SemanticTaskState::Completed));
    let SemanticBlock::TaskList {
        items: child_items, ..
    } = &items[0].blocks[1]
    else {
        panic!("nested task list should retain the legacy task-list form")
    };
    assert_eq!(child_items.len(), 1);
    assert_eq!(child_items[0].task_state, Some(SemanticTaskState::Active));

    for (source, document) in [
        (nested_source, &nested),
        (loose_source, &loose),
        (ordered_source, &ordered),
        (task_source, &task),
    ] {
        let [SemanticBlock::StructuredList { range, .. }] = document.blocks.as_slice() else {
            panic!("structured list expected")
        };
        assert!(source.is_char_boundary(range.start_byte));
        assert!(source.is_char_boundary(range.end_byte));
        assert!(range.end_byte <= source.len());
    }
}

#[test]
fn parses_gfm_tables_with_alignment_formatting_ranges_and_deterministic_ids() {
    use doofusdock_core::SemanticTableCellAlignment as Alignment;

    let source = "| Nämé | Score |\n| :--- | ---: |\n| **Éda** | `10` |\n| Bob | 8 |\n";
    let first = parse_markdown_rushdown("table-doc", source).unwrap();
    let second = parse_markdown_rushdown("table-doc", source).unwrap();
    assert_eq!(first, second);
    assert_eq!(
        first.schema_version,
        doofusdock_core::SEMANTIC_CONTENT_SCHEMA_VERSION
    );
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
fn parses_blockquotes_and_thematic_breaks_with_nesting_ranges_and_limits() {
    let source = "> Outer *quote*\n>\n> > Nested **inner** with [ref](https://example.com/q)\n>\n> ---\n>\n> - item one\n\n***\n\n___\n";
    let first = parse_markdown_rushdown("quote-doc", source).unwrap();
    let second = parse_markdown_rushdown("quote-doc", source).unwrap();
    assert_eq!(first, second);
    assert_eq!(
        first.schema_version,
        doofusdock_core::SEMANTIC_CONTENT_SCHEMA_VERSION
    );
    assert_eq!(first.blocks.len(), 3);
    let SemanticBlock::BlockQuote {
        range: outer_range,
        blocks: outer_children,
        ..
    } = &first.blocks[0]
    else {
        panic!("expected top-level blockquote")
    };
    assert!(outer_range.start_byte < outer_range.end_byte && outer_range.end_byte <= source.len());
    assert!(source.is_char_boundary(outer_range.start_byte));
    assert!(source.is_char_boundary(outer_range.end_byte));
    assert_eq!(outer_children.len(), 4);
    assert!(matches!(outer_children[0], SemanticBlock::Paragraph { .. }));
    let SemanticBlock::BlockQuote {
        range: inner_range,
        blocks: inner_children,
        ..
    } = &outer_children[1]
    else {
        panic!("expected nested blockquote")
    };
    assert!(inner_range.start_byte >= outer_range.start_byte);
    assert!(inner_range.end_byte <= outer_range.end_byte);
    assert_eq!(inner_children.len(), 1);
    assert!(matches!(
        outer_children[2],
        SemanticBlock::ThematicBreak { .. }
    ));
    assert!(matches!(outer_children[3], SemanticBlock::List { .. }));
    assert!(matches!(
        first.blocks[1],
        SemanticBlock::ThematicBreak { .. }
    ));
    assert!(matches!(
        first.blocks[2],
        SemanticBlock::ThematicBreak { .. }
    ));

    let projection = first.to_urne_projection().unwrap();
    assert_eq!(
        projection
            .nodes
            .iter()
            .filter(|node| node.node_type == "blockquote")
            .count(),
        2
    );
    assert_eq!(
        projection
            .nodes
            .iter()
            .filter(|node| node.node_type == "thematic_break")
            .count(),
        3
    );

    let quoted_table =
        parse_markdown_rushdown("quoted-table", "> | Col |\n> | --- |\n> | val |\n").unwrap();
    assert!(matches!(
        &quoted_table.blocks[0],
        SemanticBlock::BlockQuote { blocks, .. } if matches!(blocks.as_slice(), [SemanticBlock::Table { .. }])
    ));

    let empty_quote = parse_markdown_rushdown("empty-quote", ">\n").unwrap();
    assert!(matches!(
        &empty_quote.blocks[0],
        SemanticBlock::BlockQuote { blocks, .. } if blocks.is_empty()
    ));

    let quoted_ref = parse_markdown_rushdown(
        "quoted-ref",
        "> [r]: https://example.com/ref\n>\n> [label][r]\n",
    )
    .unwrap();
    assert!(matches!(
        &quoted_ref.blocks[0],
        SemanticBlock::BlockQuote { blocks, .. } if blocks.len() == 1
    ));

    let utf8_break_source = "Hëllo\n\n---\n\n> Écho\n";
    let utf8_break = parse_markdown_rushdown("utf8-break", utf8_break_source).unwrap();
    let SemanticBlock::ThematicBreak { range, .. } = &utf8_break.blocks[1] else {
        panic!("expected thematic break after UTF-8 paragraph")
    };
    assert!(range.start_byte <= range.end_byte && range.end_byte <= utf8_break_source.len());
    assert!(utf8_break_source.is_char_boundary(range.start_byte));
    assert!(utf8_break_source.is_char_boundary(range.end_byte));
    assert_eq!(range.start_byte, utf8_break_source.find("---").unwrap());

    assert!(parse_markdown_rushdown("unsafe-quote", "> [bad](javascript:alert(1))").is_err());
    let quoted_image = parse_markdown_rushdown("image-in-quote", "> ![img](x.png)").unwrap();
    assert!(matches!(
        &quoted_image.blocks[0],
        SemanticBlock::BlockQuote { blocks, .. }
            if matches!(&blocks[0], SemanticBlock::Paragraph { content, .. }
                if matches!(&content[0].content, SemanticInlineKind::Image { alt, .. } if alt == "img"))
    ));
    assert!(parse_markdown_rushdown("html-in-quote", "> <script>x</script>").is_err());

    let deep_quote = format!("{}deep", "> ".repeat(34));
    let deep_error = parse_markdown_rushdown("deep-quote", &deep_quote).unwrap_err();
    assert!(
        deep_error.0.contains("nesting exceeds"),
        "expected nesting limit rejection: {deep_error}"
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
