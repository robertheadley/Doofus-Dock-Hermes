use doofusdock_core::{
    MAX_SEMANTIC_CONTENT_BYTES, MAX_SEMANTIC_NODES, MAX_SEMANTIC_SOURCE_BYTES,
    MAX_SEMANTIC_TEXT_BYTES, SemanticBlock, SemanticContentDocument, SemanticInline,
    SemanticInlineKind, SemanticListItem, SemanticSourceRange,
};

fn range(start_byte: usize, end_byte: usize) -> SemanticSourceRange {
    SemanticSourceRange {
        start_byte,
        end_byte,
    }
}

fn sample() -> SemanticContentDocument {
    SemanticContentDocument::new(
        "manual-v1",
        96,
        vec![
            SemanticBlock::Heading {
                id: "heading-intro".into(),
                range: range(0, 12),
                level: 2,
                content: vec![SemanticInline {
                    id: "heading-text".into(),
                    range: range(3, 12),
                    content: SemanticInlineKind::Text {
                        text: "Intro text".into(),
                    },
                }],
            },
            SemanticBlock::Paragraph {
                id: "paragraph-links".into(),
                range: range(13, 49),
                content: vec![SemanticInline {
                    id: "link-unsafe".into(),
                    range: range(13, 49),
                    content: SemanticInlineKind::Link {
                        destination: "javascript:alert(1)".into(),
                        content: vec![SemanticInline {
                            id: "link-label".into(),
                            range: range(14, 18),
                            content: SemanticInlineKind::Text {
                                text: "open".into(),
                            },
                        }],
                    },
                }],
            },
            SemanticBlock::List {
                id: "steps".into(),
                range: range(50, 70),
                ordered: true,
                items: vec![SemanticListItem {
                    id: "step-1".into(),
                    range: range(51, 69),
                    content: vec![SemanticInline {
                        id: "step-text".into(),
                        range: range(54, 69),
                        content: SemanticInlineKind::Text {
                            text: "<script>raw</script> {{run}}".into(),
                        },
                    }],
                }],
            },
            SemanticBlock::Code {
                id: "sample-code".into(),
                range: range(71, 85),
                language: Some("text".into()),
                text: "<b>literal</b>".into(),
            },
            SemanticBlock::Extension {
                id: "custom-block".into(),
                range: range(86, 96),
                namespace: "example.org".into(),
                name: "widget".into(),
                payload: serde_json::json!({"html":"<script>bad()</script>", "directive":"{{run}}"}),
            },
        ],
    )
}

#[test]
fn semantic_content_json_round_trips_all_typed_content() {
    let document = sample();
    let raw = document.to_json().unwrap();
    let decoded = SemanticContentDocument::from_json(&raw).unwrap();
    assert_eq!(decoded, document);
}

#[test]
fn schema_v2_preserves_nested_emphasis_and_strong_while_v1_stays_readable() {
    let mut document = SemanticContentDocument::new(
        "formatting-v2",
        9,
        vec![SemanticBlock::Paragraph {
            id: "p".into(),
            range: range(0, 9),
            content: vec![SemanticInline {
                id: "em".into(),
                range: range(0, 9),
                content: SemanticInlineKind::Emphasis {
                    content: vec![SemanticInline {
                        id: "strong".into(),
                        range: range(1, 8),
                        content: SemanticInlineKind::Strong {
                            content: vec![SemanticInline {
                                id: "text".into(),
                                range: range(2, 7),
                                content: SemanticInlineKind::Text {
                                    text: "hello".into(),
                                },
                            }],
                        },
                    }],
                },
            }],
        }],
    );
    document.schema_version = 2;
    assert_eq!(document.schema_version, 2);
    let json = document.to_json().unwrap();
    assert_eq!(SemanticContentDocument::from_json(&json).unwrap(), document);
    let projection = document.to_urne_projection().unwrap();
    assert!(
        projection
            .nodes
            .iter()
            .any(|node| { node.id == "semantic:formatting-v2:em" && node.node_type == "emphasis" })
    );
    assert!(
        projection.nodes.iter().any(|node| {
            node.id == "semantic:formatting-v2:strong" && node.node_type == "strong"
        })
    );

    let legacy = SemanticContentDocument::from_json(
        r#"{"schema_version":1,"document_id":"legacy","source_byte_len":0,"blocks":[]}"#,
    )
    .unwrap();
    assert_eq!(legacy.schema_version, 1);
    assert!(legacy.to_json().unwrap().contains("\"schema_version\":1"));

    let mut v2_marked_as_v1: serde_json::Value = serde_json::from_str(&json).unwrap();
    v2_marked_as_v1["schema_version"] = serde_json::json!(1);
    let error = SemanticContentDocument::from_json(&v2_marked_as_v1.to_string()).unwrap_err();
    assert!(error.0.contains("schema_version 2"));
}

#[test]
fn tables_require_schema_v3_and_project_as_rows_and_cells() {
    use doofusdock_core::{
        SemanticTableCell, SemanticTableCellAlignment as Alignment, SemanticTableRow,
    };

    let row =
        |row_id: &str, cell_data: &[(&str, &str, usize, usize, Alignment)]| SemanticTableRow {
            id: row_id.into(),
            range: range(
                cell_data.first().map_or(0, |cell| cell.2),
                cell_data.last().map_or(0, |cell| cell.3),
            ),
            cells: cell_data
                .iter()
                .map(|(id, text, start, end, alignment)| SemanticTableCell {
                    id: (*id).into(),
                    range: range(*start, *end),
                    alignment: *alignment,
                    content: vec![SemanticInline {
                        id: format!("{id}-text"),
                        range: range(*start, *end),
                        content: SemanticInlineKind::Text {
                            text: (*text).into(),
                        },
                    }],
                })
                .collect(),
        };
    let document = SemanticContentDocument::new(
        "table-v3",
        18,
        vec![SemanticBlock::Table {
            id: "table".into(),
            range: range(0, 18),
            header: row(
                "header-row",
                &[
                    ("head-a", "A", 0, 1, Alignment::Left),
                    ("head-b", "B", 2, 3, Alignment::Right),
                ],
            ),
            rows: vec![row(
                "body-row",
                &[
                    ("body-a", "x", 10, 11, Alignment::Left),
                    ("body-b", "y", 12, 13, Alignment::Right),
                ],
            )],
        }],
    );
    document.validate().unwrap();
    assert_eq!(document.schema_version, 3);
    let projection = document.to_urne_projection().unwrap();
    assert!(
        projection
            .nodes
            .iter()
            .any(|node| node.node_type == "table")
    );
    assert!(projection.nodes.iter().any(|node| {
        node.node_type == "table_header_cell" && node.metadata["alignment"] == "left"
    }));
    assert!(
        projection
            .nodes
            .iter()
            .any(|node| node.node_type == "table_cell")
    );
    assert!(projection.nodes.iter().any(|node| {
        node.node_type == "table_row"
            && node.metadata["index"] == 1
            && node.metadata["row_index"] == 1
    }));
    assert!(projection.nodes.iter().any(|node| {
        node.node_type == "table"
            && node.metadata["row_count"] == 2
            && node.metadata["body_row_count"] == 1
    }));
    assert!(projection.nodes.iter().any(|node| {
        node.node_type == "table_header_row"
            && node.metadata["row_index"] == 0
            && node.metadata["header"] == true
    }));
    assert!(
        projection
            .nodes
            .iter()
            .any(|node| node.node_type == "table_cell" && node.metadata["column"] == 1)
    );
    assert_eq!(
        SemanticContentDocument::from_json(&document.to_json().unwrap()).unwrap(),
        document
    );

    for version in [1, 2] {
        let mut old_schema = document.clone();
        old_schema.schema_version = version;
        assert!(
            old_schema
                .validate()
                .unwrap_err()
                .0
                .contains("schema_version 3")
        );
    }
    let mut ragged = document.clone();
    if let SemanticBlock::Table { rows, .. } = &mut ragged.blocks[0] {
        rows[0].cells.pop();
    }
    assert!(
        ragged
            .validate()
            .unwrap_err()
            .0
            .contains("same number of cells")
    );

    let mut row_outside_table = document.clone();
    if let SemanticBlock::Table { range, .. } = &mut row_outside_table.blocks[0] {
        range.end_byte = 3;
    }
    assert!(
        row_outside_table
            .validate()
            .unwrap_err()
            .0
            .contains("within its table range")
    );

    use doofusdock_core::{MAX_SEMANTIC_TABLE_COLUMNS, MAX_SEMANTIC_TABLE_ROWS};
    let mut too_many_columns = document.clone();
    if let SemanticBlock::Table { header, .. } = &mut too_many_columns.blocks[0] {
        header.cells = (0..=MAX_SEMANTIC_TABLE_COLUMNS)
            .map(|index| SemanticTableCell {
                id: format!("column-{index}"),
                range: range(0, 0),
                alignment: Alignment::None,
                content: vec![],
            })
            .collect();
    }
    assert!(
        too_many_columns
            .validate()
            .unwrap_err()
            .0
            .contains("column count")
    );

    let mut at_row_limit = document.clone();
    if let SemanticBlock::Table { rows, .. } = &mut at_row_limit.blocks[0] {
        *rows = (0..MAX_SEMANTIC_TABLE_ROWS)
            .map(|index| SemanticTableRow {
                id: format!("row-limit-{index}"),
                range: range(0, 0),
                cells: (0..2)
                    .map(|column| SemanticTableCell {
                        id: format!("row-limit-cell-{index}-{column}"),
                        range: range(0, 0),
                        alignment: Alignment::None,
                        content: vec![],
                    })
                    .collect(),
            })
            .collect();
    }
    at_row_limit.validate().unwrap();

    let mut too_many_rows = document;
    if let SemanticBlock::Table { rows, .. } = &mut too_many_rows.blocks[0] {
        *rows = (0..=MAX_SEMANTIC_TABLE_ROWS)
            .map(|index| SemanticTableRow {
                id: format!("row-limit-{index}"),
                range: range(0, 0),
                cells: vec![SemanticTableCell {
                    id: format!("row-limit-cell-{index}"),
                    range: range(0, 0),
                    alignment: Alignment::None,
                    content: vec![],
                }],
            })
            .collect();
    }
    assert!(
        too_many_rows
            .validate()
            .unwrap_err()
            .0
            .contains("row count")
    );
}

#[test]
fn projection_is_deterministic_and_keeps_links_and_extensions_inert() {
    let document = sample();
    let first = document.to_urne_projection().unwrap();
    let second = document.to_urne_projection().unwrap();
    assert_eq!(first, second);
    assert!(
        first.nodes.iter().any(
            |node| node.id == "semantic:manual-v1:heading-intro" && node.node_type == "heading"
        )
    );
    let link = first
        .nodes
        .iter()
        .find(|node| node.id == "semantic:manual-v1:link-unsafe")
        .unwrap();
    assert_eq!(link.node_type, "link");
    assert_eq!(link.metadata["destination"], "javascript:alert(1)");
    assert_eq!(link.metadata["inert"], true);
    let raw_text = first
        .nodes
        .iter()
        .find(|node| node.id == "semantic:manual-v1:step-text")
        .unwrap();
    assert_eq!(raw_text.node_type, "text");
    assert_eq!(raw_text.label, "<script>raw</script> {{run}}");
    let extension = first
        .nodes
        .iter()
        .find(|node| node.id == "semantic:manual-v1:custom-block")
        .unwrap();
    assert_eq!(extension.metadata["inert"], true);
    assert_eq!(extension.metadata["payload"]["directive"], "{{run}}");
    assert!(
        !first
            .edges
            .iter()
            .any(|edge| edge.target.contains("javascript"))
    );
}

#[test]
fn validation_rejects_duplicate_ids_and_invalid_ranges() {
    let mut duplicate = sample();
    if let SemanticBlock::Heading { content, .. } = &mut duplicate.blocks[0] {
        content[0].id = "paragraph-links".into();
    }
    assert!(duplicate.validate().unwrap_err().0.contains("duplicate"));

    let mut out_of_bounds = sample();
    if let SemanticBlock::Code { range, .. } = &mut out_of_bounds.blocks[3] {
        range.end_byte = 97;
    }
    assert!(
        out_of_bounds
            .validate()
            .unwrap_err()
            .0
            .contains("source range")
    );

    let mut reversed = sample();
    if let SemanticBlock::Code { range, .. } = &mut reversed.blocks[3] {
        *range = SemanticSourceRange {
            start_byte: 80,
            end_byte: 70,
        };
    }
    assert!(reversed.validate().unwrap_err().0.contains("source range"));
}

#[test]
fn validation_enforces_document_and_inline_bounds() {
    let mut too_large = sample();
    too_large.source_byte_len = MAX_SEMANTIC_SOURCE_BYTES + 1;
    assert!(
        too_large
            .validate()
            .unwrap_err()
            .0
            .contains("source_byte_len")
    );

    let raw_with_unknown_field =
        r#"{"schema_version":1,"document_id":"x","source_byte_len":0,"blocks":[],"execute":true}"#;
    assert!(SemanticContentDocument::from_json(raw_with_unknown_field).is_err());

    let raw_with_unknown_inline_field = r#"{"schema_version":1,"document_id":"x","source_byte_len":1,"blocks":[{"kind":"paragraph","id":"p","range":{"start_byte":0,"end_byte":1},"content":[{"id":"i","range":{"start_byte":0,"end_byte":1},"content":{"kind":"text","text":"x"},"execute":true}]}]}"#;
    assert!(SemanticContentDocument::from_json(raw_with_unknown_inline_field).is_err());

    let large_blocks = (0..65)
        .map(|index| SemanticBlock::Code {
            id: format!("code-{index}"),
            range: range(0, 0),
            language: None,
            text: "x".repeat(MAX_SEMANTIC_TEXT_BYTES),
        })
        .collect();
    let too_much_content = SemanticContentDocument::new("large", 0, large_blocks);
    assert!(
        too_much_content
            .validate()
            .unwrap_err()
            .0
            .contains("total semantic content")
    );

    assert!(
        SemanticContentDocument::from_json(&" ".repeat(MAX_SEMANTIC_CONTENT_BYTES + 1)).is_err()
    );
}

#[test]
fn semantic_node_bound_keeps_projection_within_urne_root_limit() {
    let blocks = (0..MAX_SEMANTIC_NODES)
        .map(|index| SemanticBlock::Code {
            id: format!("node-{index}"),
            range: range(0, 0),
            language: None,
            text: String::new(),
        })
        .collect();
    let document = SemanticContentDocument::new("bounded", 0, blocks);
    let projection = document.to_urne_projection().unwrap();
    assert_eq!(projection.nodes.len(), 4_096);
    assert_eq!(projection.edges.len(), 4_095);

    let too_many_blocks = (0..MAX_SEMANTIC_NODES + 1)
        .map(|index| SemanticBlock::Code {
            id: format!("node-{index}"),
            range: range(0, 0),
            language: None,
            text: String::new(),
        })
        .collect();
    let document = SemanticContentDocument::new("over-bound", 0, too_many_blocks);
    assert!(document.validate().unwrap_err().0.contains("node count"));
}
