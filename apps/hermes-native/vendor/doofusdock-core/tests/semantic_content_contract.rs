use doofusdock_core::{
    MAX_SEMANTIC_CONTENT_BYTES, MAX_SEMANTIC_NODES, MAX_SEMANTIC_ORDERED_LIST_VALUE,
    MAX_SEMANTIC_SOURCE_BYTES, MAX_SEMANTIC_TEXT_BYTES, SemanticBlock, SemanticContentDocument,
    SemanticInline, SemanticInlineKind, SemanticListItem, SemanticSourceRange,
    SemanticStructuredListItem, SemanticTaskListItem, SemanticTaskState,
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
fn schema_v6_gates_line_breaks_and_preserves_schema_v1_through_v5() {
    let mut document = SemanticContentDocument::new(
        "line-break-v6",
        8,
        vec![SemanticBlock::Paragraph {
            id: "paragraph".into(),
            range: range(0, 8),
            content: vec![
                SemanticInline {
                    id: "strike".into(),
                    range: range(2, 6),
                    content: SemanticInlineKind::Strikethrough {
                        content: vec![SemanticInline {
                            id: "text".into(),
                            range: range(2, 6),
                            content: SemanticInlineKind::Text {
                                text: "gone".into(),
                            },
                        }],
                    },
                },
                SemanticInline {
                    id: "line-break".into(),
                    range: range(6, 6),
                    content: SemanticInlineKind::LineBreak {
                        break_kind: doofusdock_core::SemanticLineBreakKind::Hard,
                    },
                },
            ],
        }],
    );
    document.validate().unwrap();
    let raw = document.to_json().unwrap();
    assert_eq!(SemanticContentDocument::from_json(&raw).unwrap(), document);
    let projection = document.to_urne_projection().unwrap();
    let strike = projection
        .nodes
        .iter()
        .find(|node| node.node_type == "strikethrough")
        .unwrap();
    assert_eq!(strike.label, "Strikethrough");
    assert_eq!(strike.child_ids, vec!["semantic:line-break-v6:text"]);
    let line_break = projection
        .nodes
        .iter()
        .find(|node| node.node_type == "line_break")
        .unwrap();
    assert_eq!(line_break.label, "Hard line break");
    assert_eq!(line_break.metadata["break_kind"], "hard");

    document.schema_version = 5;
    let error = document.validate().unwrap_err();
    assert!(error.0.contains("schema_version 6"));

    for version in 1..=7 {
        let legacy = SemanticContentDocument::from_json(&format!(
            r#"{{"schema_version":{version},"document_id":"v{version}","source_byte_len":0,"blocks":[]}}"#
        ))
        .unwrap();
        assert_eq!(legacy.schema_version, version);
        assert!(
            legacy
                .to_json()
                .unwrap()
                .contains(&format!("\"schema_version\":{version}"))
        );
    }
}

#[test]
fn schema_v7_gates_task_state_and_omits_none_for_legacy_json_shape() {
    let mut legacy = SemanticContentDocument::new(
        "legacy-list",
        7,
        vec![SemanticBlock::List {
            id: "list".into(),
            range: range(0, 7),
            ordered: false,
            items: vec![SemanticListItem {
                id: "item".into(),
                range: range(0, 7),
                content: vec![],
            }],
        }],
    );
    legacy.schema_version = 6;
    let legacy_json = legacy.to_json().unwrap();
    assert!(!legacy_json.contains("task_state"));
    assert_eq!(
        SemanticContentDocument::from_json(&legacy_json).unwrap(),
        legacy
    );

    let mut task = SemanticContentDocument::new(
        "task-list",
        7,
        vec![SemanticBlock::TaskList {
            id: "tasks".into(),
            range: range(0, 7),
            ordered: false,
            items: vec![SemanticTaskListItem {
                id: "completed".into(),
                range: range(0, 7),
                content: vec![],
                task_state: Some(SemanticTaskState::Completed),
            }],
        }],
    );
    task.validate().unwrap();
    let projection = task.to_urne_projection().unwrap();
    let item = projection
        .nodes
        .iter()
        .find(|node| node.node_type == "list_item")
        .unwrap();
    assert_eq!(item.metadata["task_state"], "completed");
    let raw = task.to_json().unwrap();
    assert_eq!(SemanticContentDocument::from_json(&raw).unwrap(), task);

    task.schema_version = 6;
    let error = task.validate().unwrap_err();
    assert!(
        error
            .0
            .contains("task lists require semantic content schema_version 7")
    );
}

#[test]
fn schema_v8_images_are_bounded_inert_and_keep_older_versions_compatible() {
    let image = SemanticInline {
        id: "image-cat".into(),
        range: range(2, 3),
        content: SemanticInlineKind::Image {
            destination: "../assets/cat.png".into(),
            title: Some("Portrait".into()),
            alt: "猫".into(),
        },
    };
    let mut document = SemanticContentDocument::new(
        "image-document",
        4,
        vec![SemanticBlock::Paragraph {
            id: "paragraph".into(),
            range: range(0, 4),
            content: vec![image],
        }],
    );
    document.schema_version = 8;
    assert_eq!(document.schema_version, 8);
    document.validate().unwrap();
    let projection = document.to_urne_projection().unwrap();
    let projected_image = projection
        .nodes
        .iter()
        .find(|node| node.node_type == "image")
        .unwrap();
    assert_eq!(projected_image.label, "猫");
    assert_eq!(projected_image.metadata["destination"], "../assets/cat.png");
    assert_eq!(projected_image.metadata["alt"], "猫");
    assert_eq!(projected_image.metadata["title"], "Portrait");
    assert_eq!(projected_image.metadata["inert"], true);
    let raw = document.to_json().unwrap();
    assert_eq!(SemanticContentDocument::from_json(&raw).unwrap(), document);

    document.schema_version = 7;
    assert!(
        document
            .validate()
            .unwrap_err()
            .0
            .contains("image inline nodes require semantic content schema_version 8")
    );

    for unsafe_destination in [
        "javascript:alert(1)",
        "data:image/png;base64,AAAA",
        "mailto:person@example.com",
        "image\\path.png",
        "image path.png",
    ] {
        let mut unsafe_image = SemanticContentDocument::new(
            "unsafe-image",
            unsafe_destination.len(),
            vec![SemanticBlock::Paragraph {
                id: "paragraph".into(),
                range: range(0, unsafe_destination.len()),
                content: vec![SemanticInline {
                    id: "image".into(),
                    range: range(0, unsafe_destination.len()),
                    content: SemanticInlineKind::Image {
                        destination: unsafe_destination.into(),
                        title: None,
                        alt: "alt".into(),
                    },
                }],
            }],
        );
        assert!(
            unsafe_image.validate().is_err(),
            "accepted {unsafe_destination:?}"
        );
        unsafe_image.schema_version = 7;
        assert!(unsafe_image.validate().is_err());
    }
}

#[test]
fn schema_v9_structured_lists_are_recursive_bounded_and_urne_projected() {
    let mut document = SemanticContentDocument::new(
        "structured-list-v9",
        16,
        vec![SemanticBlock::StructuredList {
            id: "outer-list".into(),
            range: range(0, 16),
            ordered: true,
            start: Some(4),
            tight: false,
            items: vec![
                SemanticStructuredListItem {
                    id: "task-item".into(),
                    range: range(0, 9),
                    task_state: Some(SemanticTaskState::Active),
                    blocks: vec![
                        SemanticBlock::Paragraph {
                            id: "first-paragraph".into(),
                            range: range(0, 3),
                            content: vec![SemanticInline {
                                id: "first-text".into(),
                                range: range(0, 3),
                                content: SemanticInlineKind::Text { text: "one".into() },
                            }],
                        },
                        SemanticBlock::StructuredList {
                            id: "nested-list".into(),
                            range: range(4, 9),
                            ordered: false,
                            start: None,
                            tight: true,
                            items: vec![SemanticStructuredListItem {
                                id: "nested-item".into(),
                                range: range(4, 9),
                                task_state: None,
                                blocks: vec![SemanticBlock::Paragraph {
                                    id: "nested-paragraph".into(),
                                    range: range(6, 9),
                                    content: vec![SemanticInline {
                                        id: "nested-text".into(),
                                        range: range(6, 9),
                                        content: SemanticInlineKind::Text { text: "two".into() },
                                    }],
                                }],
                            }],
                        },
                    ],
                },
                SemanticStructuredListItem {
                    id: "empty-item".into(),
                    range: range(10, 16),
                    task_state: Some(SemanticTaskState::Completed),
                    blocks: vec![],
                },
            ],
        }],
    );
    assert_eq!(document.schema_version, 9);
    document.validate().unwrap();
    let raw = document.to_json().unwrap();
    assert_eq!(SemanticContentDocument::from_json(&raw).unwrap(), document);

    let projection = document.to_urne_projection().unwrap();
    let outer = projection
        .nodes
        .iter()
        .find(|node| node.id == "semantic:structured-list-v9:outer-list")
        .unwrap();
    assert_eq!(outer.metadata["ordered"], true);
    assert_eq!(outer.metadata["start"], 4);
    assert_eq!(outer.metadata["tight"], false);
    assert_eq!(outer.metadata["task_list"], true);
    assert_eq!(outer.child_ids.len(), 2);
    let task_item = projection
        .nodes
        .iter()
        .find(|node| node.id == "semantic:structured-list-v9:task-item")
        .unwrap();
    assert_eq!(task_item.metadata["task_state"], "active");
    assert_eq!(
        task_item.child_ids,
        vec![
            "semantic:structured-list-v9:first-paragraph",
            "semantic:structured-list-v9:nested-list",
        ]
    );
    let nested = projection
        .nodes
        .iter()
        .find(|node| node.id == "semantic:structured-list-v9:nested-list")
        .unwrap();
    assert_eq!(nested.metadata["ordered"], false);
    assert_eq!(nested.metadata["tight"], true);
    assert!(nested.metadata.get("start").is_none());

    document.schema_version = 8;
    assert!(
        document
            .validate()
            .unwrap_err()
            .0
            .contains("schema_version 9")
    );
}

#[test]
fn schema_v9_structured_list_bounds_and_ordering_are_validated() {
    let make_document = |ordered: bool,
                         start: Option<u32>,
                         list_range: SemanticSourceRange,
                         item_range: SemanticSourceRange,
                         child_range: SemanticSourceRange| {
        SemanticContentDocument::new(
            "structured-list-invalid",
            12,
            vec![SemanticBlock::StructuredList {
                id: "list".into(),
                range: list_range,
                ordered,
                start,
                tight: true,
                items: vec![SemanticStructuredListItem {
                    id: "item".into(),
                    range: item_range,
                    task_state: None,
                    blocks: vec![SemanticBlock::Paragraph {
                        id: "paragraph".into(),
                        range: child_range.clone(),
                        content: vec![],
                    }],
                }],
            }],
        )
    };
    assert!(
        make_document(true, None, range(0, 10), range(0, 10), range(1, 2))
            .validate()
            .unwrap_err()
            .0
            .contains("require a start")
    );
    make_document(true, Some(0), range(0, 10), range(0, 10), range(1, 2))
        .validate()
        .expect("CommonMark ordered lists permit a zero start");
    assert!(
        make_document(false, Some(1), range(0, 10), range(0, 10), range(1, 2))
            .validate()
            .unwrap_err()
            .0
            .contains("must omit it")
    );
    assert!(
        make_document(true, Some(1), range(0, 5), range(6, 10), range(6, 7))
            .validate()
            .unwrap_err()
            .0
            .contains("item range")
    );
    assert!(
        make_document(true, Some(1), range(0, 10), range(1, 5), range(6, 7))
            .validate()
            .unwrap_err()
            .0
            .contains("child range")
    );

    let at_maximum = make_document(
        true,
        Some(MAX_SEMANTIC_ORDERED_LIST_VALUE),
        range(0, 10),
        range(0, 10),
        range(1, 2),
    );
    at_maximum.validate().unwrap();
    let mut past_maximum = at_maximum;
    if let SemanticBlock::StructuredList { items, .. } = &mut past_maximum.blocks[0] {
        items.push(SemanticStructuredListItem {
            id: "last-item".into(),
            range: range(10, 10),
            task_state: None,
            blocks: vec![],
        });
    }
    assert!(
        past_maximum
            .validate()
            .unwrap_err()
            .0
            .contains("CommonMark nine-digit limit")
    );
}

#[test]
fn schema_v9_structured_lists_apply_recursive_depth_node_and_byte_bounds() {
    let mut nested = SemanticBlock::Paragraph {
        id: "leaf-paragraph".into(),
        range: range(0, 0),
        content: vec![],
    };
    for level in 0..18 {
        nested = SemanticBlock::StructuredList {
            id: format!("nested-list-{level}"),
            range: range(0, 0),
            ordered: false,
            start: None,
            tight: true,
            items: vec![SemanticStructuredListItem {
                id: format!("nested-item-{level}"),
                range: range(0, 0),
                task_state: None,
                blocks: vec![nested],
            }],
        };
    }
    let too_deep = SemanticContentDocument::new("too-deep-list", 0, vec![nested]);
    assert!(
        too_deep
            .validate()
            .unwrap_err()
            .0
            .contains("nesting exceeds")
    );

    let too_many_items = SemanticContentDocument::new(
        "too-many-list-items",
        0,
        vec![SemanticBlock::StructuredList {
            id: "large-list".into(),
            range: range(0, 0),
            ordered: false,
            start: None,
            tight: true,
            items: (0..MAX_SEMANTIC_NODES)
                .map(|index| SemanticStructuredListItem {
                    id: format!("item-{index}"),
                    range: range(0, 0),
                    task_state: None,
                    blocks: vec![],
                })
                .collect(),
        }],
    );
    assert!(
        too_many_items
            .validate()
            .unwrap_err()
            .0
            .contains("node count")
    );

    let large_text = "x".repeat(MAX_SEMANTIC_TEXT_BYTES);
    let too_many_bytes = SemanticContentDocument::new(
        "too-many-list-bytes",
        0,
        vec![SemanticBlock::StructuredList {
            id: "large-content-list".into(),
            range: range(0, 0),
            ordered: false,
            start: None,
            tight: false,
            items: vec![SemanticStructuredListItem {
                id: "large-content-item".into(),
                range: range(0, 0),
                task_state: None,
                blocks: (0..65)
                    .map(|index| SemanticBlock::Paragraph {
                        id: format!("paragraph-{index}"),
                        range: range(0, 0),
                        content: vec![SemanticInline {
                            id: format!("text-{index}"),
                            range: range(0, 0),
                            content: SemanticInlineKind::Text {
                                text: large_text.clone(),
                            },
                        }],
                    })
                    .collect(),
            }],
        }],
    );
    assert!(
        too_many_bytes
            .validate()
            .unwrap_err()
            .0
            .contains("total semantic content")
    );
}

#[test]
fn schema_v5_strikethrough_round_trips_and_is_rejected_by_v4() {
    let mut document = SemanticContentDocument::new(
        "strike-v5",
        4,
        vec![SemanticBlock::Paragraph {
            id: "paragraph".into(),
            range: range(0, 4),
            content: vec![SemanticInline {
                id: "strike".into(),
                range: range(0, 4),
                content: SemanticInlineKind::Strikethrough {
                    content: vec![SemanticInline {
                        id: "text".into(),
                        range: range(0, 4),
                        content: SemanticInlineKind::Text {
                            text: "gone".into(),
                        },
                    }],
                },
            }],
        }],
    );
    document.schema_version = 5;
    document.validate().unwrap();
    assert_eq!(
        SemanticContentDocument::from_json(&document.to_json().unwrap()).unwrap(),
        document
    );
    document.schema_version = 4;
    assert!(
        document
            .validate()
            .unwrap_err()
            .0
            .contains("schema_version 5")
    );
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
    let mut document = SemanticContentDocument::new(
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
    document.schema_version = 3;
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
fn blockquotes_and_thematic_breaks_require_schema_v4_and_project_deterministically() {
    let mut document = SemanticContentDocument::new(
        "quote-break-v4",
        32,
        vec![
            SemanticBlock::BlockQuote {
                id: "outer-quote".into(),
                range: range(0, 26),
                blocks: vec![
                    SemanticBlock::Paragraph {
                        id: "outer-p".into(),
                        range: range(2, 10),
                        content: vec![SemanticInline {
                            id: "outer-text".into(),
                            range: range(2, 10),
                            content: SemanticInlineKind::Text {
                                text: "Outer".into(),
                            },
                        }],
                    },
                    SemanticBlock::BlockQuote {
                        id: "inner-quote".into(),
                        range: range(11, 26),
                        blocks: vec![SemanticBlock::Paragraph {
                            id: "inner-p".into(),
                            range: range(15, 25),
                            content: vec![SemanticInline {
                                id: "inner-text".into(),
                                range: range(15, 25),
                                content: SemanticInlineKind::Text {
                                    text: "Inner".into(),
                                },
                            }],
                        }],
                    },
                ],
            },
            SemanticBlock::ThematicBreak {
                id: "rule-1".into(),
                range: range(28, 31),
            },
        ],
    );
    document.schema_version = 4;
    assert_eq!(document.schema_version, 4);
    document.validate().unwrap();
    let json = document.to_json().unwrap();
    assert_eq!(SemanticContentDocument::from_json(&json).unwrap(), document);

    let first = document.to_urne_projection().unwrap();
    let second = document.to_urne_projection().unwrap();
    assert_eq!(first, second);
    let outer = first
        .nodes
        .iter()
        .find(|node| node.id == "semantic:quote-break-v4:outer-quote")
        .expect("outer blockquote URNE node");
    assert_eq!(outer.node_type, "blockquote");
    assert_eq!(outer.metadata["block_count"], 2);
    assert!(
        outer
            .child_ids
            .contains(&"semantic:quote-break-v4:inner-quote".to_owned())
    );
    assert!(first.nodes.iter().any(|node| {
        node.id == "semantic:quote-break-v4:rule-1" && node.node_type == "thematic_break"
    }));

    for version in [1, 2, 3] {
        let mut old_quote = SemanticContentDocument::new(
            "old-quote",
            4,
            vec![SemanticBlock::BlockQuote {
                id: "q".into(),
                range: range(0, 4),
                blocks: vec![],
            }],
        );
        old_quote.schema_version = version;
        assert!(
            old_quote
                .validate()
                .unwrap_err()
                .0
                .contains("schema_version 4")
        );

        let mut old_break = SemanticContentDocument::new(
            "old-break",
            3,
            vec![SemanticBlock::ThematicBreak {
                id: "hr".into(),
                range: range(0, 3),
            }],
        );
        old_break.schema_version = version;
        assert!(
            old_break
                .validate()
                .unwrap_err()
                .0
                .contains("schema_version 4")
        );
    }

    let mut child_outside = document.clone();
    if let SemanticBlock::BlockQuote { range: outer, .. } = &mut child_outside.blocks[0] {
        outer.end_byte = 12;
    }
    assert!(
        child_outside
            .validate()
            .unwrap_err()
            .0
            .contains("within its blockquote range")
    );

    let mut deep = SemanticBlock::ThematicBreak {
        id: "leaf".into(),
        range: range(0, 0),
    };
    for level in 0..33 {
        deep = SemanticBlock::BlockQuote {
            id: format!("nest-{level}"),
            range: range(0, 0),
            blocks: vec![deep],
        };
    }
    let too_deep = SemanticContentDocument::new("deep-quote", 0, vec![deep]);
    assert!(
        too_deep
            .validate()
            .unwrap_err()
            .0
            .contains("nesting exceeds")
    );

    let oversize_blocks = (0..65)
        .map(|index| SemanticBlock::Code {
            id: format!("q-code-{index}"),
            range: range(0, 0),
            language: None,
            text: "x".repeat(MAX_SEMANTIC_TEXT_BYTES),
        })
        .collect();
    let oversized_quote = SemanticContentDocument::new(
        "oversized-quote",
        0,
        vec![SemanticBlock::BlockQuote {
            id: "q-big".into(),
            range: range(0, 0),
            blocks: oversize_blocks,
        }],
    );
    assert!(
        oversized_quote
            .validate()
            .unwrap_err()
            .0
            .contains("total semantic content")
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
