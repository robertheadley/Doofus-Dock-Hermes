use doofusdock_core::{
    SemanticBlock, SemanticContentDocument, SemanticInline, SemanticInlineKind,
    SemanticLineBreakKind, SemanticListItem, SemanticSourceRange, SemanticStructuredListItem,
    SemanticTableCell, SemanticTableCellAlignment, SemanticTableRow, SemanticTaskListItem,
    SemanticTaskState,
};
use doofusdock_render_egui::semantic_content_renderer::{
    MAX_RENDERED_SEMANTIC_NODES, MAX_RENDERED_SEMANTIC_SOURCE_BYTES, render_semantic_content,
};
use serde_json::json;

fn range(start_byte: usize, end_byte: usize) -> SemanticSourceRange {
    SemanticSourceRange {
        start_byte,
        end_byte,
    }
}

fn text(id: &str, value: &str, start: usize, end: usize) -> SemanticInline {
    SemanticInline {
        id: id.into(),
        range: range(start, end),
        content: SemanticInlineKind::Text { text: value.into() },
    }
}

#[test]
fn semantic_content_renders_accessible_headings_and_inert_unsafe_values() {
    let document = SemanticContentDocument::new(
        "render-document",
        90,
        vec![
            SemanticBlock::Heading {
                id: "heading".into(),
                range: range(0, 7),
                level: 1,
                content: vec![text("heading-text", "Example", 2, 7)],
            },
            SemanticBlock::Paragraph {
                id: "paragraph".into(),
                range: range(8, 65),
                content: vec![
                    text("html", "<script>literal</script> ", 8, 33),
                    SemanticInline {
                        id: "link".into(),
                        range: range(34, 45),
                        content: SemanticInlineKind::Link {
                            destination: "javascript:UNSAFE_DESTINATION".into(),
                            content: vec![text("link-label", "visible link text", 34, 45)],
                        },
                    },
                    SemanticInline {
                        id: "inline-extension".into(),
                        range: range(46, 65),
                        content: SemanticInlineKind::Extension {
                            namespace: "test".into(),
                            name: "run".into(),
                            payload: json!({"secret": "UNSAFE_PAYLOAD"}),
                        },
                    },
                ],
            },
            SemanticBlock::List {
                id: "list".into(),
                range: range(66, 75),
                ordered: true,
                items: vec![SemanticListItem {
                    id: "item".into(),
                    range: range(66, 75),
                    content: vec![text("item-text", "one", 70, 73)],
                }],
            },
            SemanticBlock::Code {
                id: "code".into(),
                range: range(76, 82),
                language: None,
                text: "<b>code</b>".into(),
            },
            SemanticBlock::Extension {
                id: "extension".into(),
                range: range(83, 90),
                namespace: "test".into(),
                name: "render".into(),
                payload: json!({"secret": "UNSAFE_BLOCK_PAYLOAD"}),
            },
        ],
    );
    document.validate().unwrap();

    let context = egui::Context::default();
    context.enable_accesskit();
    let mut report = None;
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 500.0),
            )),
            focused: true,
            ..Default::default()
        },
        |ui| report = Some(render_semantic_content(ui, &document).unwrap()),
    );
    let update = output
        .platform_output
        .accesskit_update
        .take()
        .expect("semantic content should publish an AccessKit update");
    output.textures_delta.clear();
    let nodes = update
        .nodes
        .iter()
        .map(|(_, node)| node)
        .collect::<Vec<_>>();
    assert!(nodes.iter().any(|node| {
        node.role() == accesskit::Role::Heading && node.label() == Some("Example")
    }));
    let labels = nodes
        .iter()
        .flat_map(|node| [node.label(), node.value()])
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(labels.contains("<script>literal</script>"));
    assert!(labels.contains("visible link text"));
    assert!(labels.contains("unsupported content"));
    assert!(labels.contains("unsupported inline content"));
    assert!(!labels.contains("UNSAFE_DESTINATION"));
    assert!(!labels.contains("UNSAFE_PAYLOAD"));
    assert!(!labels.contains("UNSAFE_BLOCK_PAYLOAD"));
    assert!(
        !nodes
            .iter()
            .any(|node| { matches!(node.role(), accesskit::Role::Link | accesskit::Role::Button) })
    );
    let report = report.expect("render report");
    assert_eq!(report.blocks_rendered, 5);
    assert_eq!(report.extension_placeholders, 2);
}

#[test]
fn semantic_task_list_markers_render_as_static_selectable_labels() {
    let source_len = 10;
    let document = SemanticContentDocument::new(
        "task-list-render",
        source_len,
        vec![SemanticBlock::TaskList {
            id: "tasks".into(),
            range: range(0, source_len),
            ordered: false,
            items: vec![
                SemanticTaskListItem {
                    id: "active".into(),
                    range: range(0, 4),
                    content: vec![text("active-text", "todo", 0, 4)],
                    task_state: Some(SemanticTaskState::Active),
                },
                SemanticTaskListItem {
                    id: "completed".into(),
                    range: range(5, 10),
                    content: vec![text("completed-text", "done!", 5, 10)],
                    task_state: Some(SemanticTaskState::Completed),
                },
            ],
        }],
    );
    document.validate().unwrap();

    let context = egui::Context::default();
    context.enable_accesskit();
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 160.0),
            )),
            focused: true,
            ..Default::default()
        },
        |ui| {
            render_semantic_content(ui, &document).unwrap();
        },
    );
    let update = output.platform_output.accesskit_update.take().unwrap();
    output.textures_delta.clear();
    let nodes = update
        .nodes
        .iter()
        .map(|(_, node)| node)
        .collect::<Vec<_>>();
    let labels = nodes
        .iter()
        .flat_map(|node| [node.label(), node.value()])
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(labels.contains("[ ] "));
    assert!(labels.contains("[x] "));
    assert!(labels.contains("todo"));
    assert!(labels.contains("done!"));
    assert!(!nodes.iter().any(|node| {
        matches!(
            node.role(),
            accesskit::Role::CheckBox | accesskit::Role::Button
        )
    }));
}

#[test]
fn structured_lists_render_start_nested_blocks_and_static_task_markers() {
    let document = SemanticContentDocument::new(
        "structured-list-render",
        80,
        vec![SemanticBlock::StructuredList {
            id: "root-list".into(),
            range: range(0, 80),
            ordered: true,
            start: Some(7),
            tight: false,
            items: vec![
                SemanticStructuredListItem {
                    id: "outer-item".into(),
                    range: range(0, 48),
                    task_state: None,
                    blocks: vec![
                        SemanticBlock::Paragraph {
                            id: "outer-first-paragraph".into(),
                            range: range(0, 12),
                            content: vec![text("outer-first-text", "outer first", 0, 11)],
                        },
                        SemanticBlock::StructuredList {
                            id: "nested-list".into(),
                            range: range(14, 34),
                            ordered: true,
                            start: Some(2),
                            tight: true,
                            items: vec![
                                SemanticStructuredListItem {
                                    id: "nested-item-one".into(),
                                    range: range(14, 24),
                                    task_state: None,
                                    blocks: vec![SemanticBlock::Paragraph {
                                        id: "nested-paragraph-one".into(),
                                        range: range(14, 24),
                                        content: vec![text(
                                            "nested-text-one",
                                            "nested one",
                                            14,
                                            24,
                                        )],
                                    }],
                                },
                                SemanticStructuredListItem {
                                    id: "nested-item-two".into(),
                                    range: range(25, 34),
                                    task_state: Some(SemanticTaskState::Completed),
                                    blocks: vec![SemanticBlock::Paragraph {
                                        id: "nested-paragraph-two".into(),
                                        range: range(25, 34),
                                        content: vec![text("nested-text-two", "done text", 25, 34)],
                                    }],
                                },
                            ],
                        },
                        SemanticBlock::Paragraph {
                            id: "outer-second-paragraph".into(),
                            range: range(35, 48),
                            content: vec![text("outer-second-text", "second para", 35, 46)],
                        },
                    ],
                },
                SemanticStructuredListItem {
                    id: "outer-task-item".into(),
                    range: range(50, 80),
                    task_state: Some(SemanticTaskState::Active),
                    blocks: vec![SemanticBlock::Paragraph {
                        id: "outer-task-paragraph".into(),
                        range: range(55, 68),
                        content: vec![text("outer-task-text", "task child", 55, 65)],
                    }],
                },
            ],
        }],
    );
    document.validate().unwrap();

    let context = egui::Context::default();
    context.enable_accesskit();
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(600.0, 500.0),
            )),
            focused: true,
            ..Default::default()
        },
        |ui| {
            render_semantic_content(ui, &document).unwrap();
        },
    );
    let update = output.platform_output.accesskit_update.take().unwrap();
    output.textures_delta.clear();
    let nodes = update
        .nodes
        .iter()
        .map(|(_, node)| node)
        .collect::<Vec<_>>();
    let labels = nodes
        .iter()
        .flat_map(|node| [node.label(), node.value()])
        .flatten()
        .collect::<Vec<_>>();
    for expected in [
        "7. ",
        "2. ",
        "[x] ",
        "[ ] ",
        "outer first",
        "nested one",
        "done text",
        "second para",
        "task child",
    ] {
        assert!(
            labels.contains(&expected),
            "missing accessible label {expected:?}: {labels:?}"
        );
    }
    assert!(!nodes.iter().any(|node| {
        matches!(
            node.role(),
            accesskit::Role::Button | accesskit::Role::CheckBox
        )
    }));

    let label_bounds = |label: &str| {
        nodes
            .iter()
            .find(|node| node.label() == Some(label) || node.value() == Some(label))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("missing accessible bounds for {label:?}"))
    };
    let outer_marker = label_bounds("7. ");
    let nested_marker = label_bounds("2. ");
    assert!(
        nested_marker.x0 > outer_marker.x0,
        "nested list marker should be indented relative to its parent: outer={outer_marker:?}, nested={nested_marker:?}"
    );
}

#[test]
fn tight_structured_lists_remove_inter_item_vertical_gap() {
    let make_items = |prefix: &str, start_byte: usize| {
        (0..2)
            .map(|index| {
                let begin = start_byte + index * 8;
                SemanticStructuredListItem {
                    id: format!("{prefix}-item-{index}"),
                    range: range(begin, begin + 8),
                    task_state: None,
                    blocks: vec![SemanticBlock::Paragraph {
                        id: format!("{prefix}-paragraph-{index}"),
                        range: range(begin, begin + 8),
                        content: vec![text(
                            &format!("{prefix}-text-{index}"),
                            "one row!",
                            begin,
                            begin + 8,
                        )],
                    }],
                }
            })
            .collect::<Vec<_>>()
    };
    let document = SemanticContentDocument::new(
        "list-spacing-render",
        48,
        vec![
            SemanticBlock::StructuredList {
                id: "tight-list".into(),
                range: range(0, 16),
                ordered: true,
                start: Some(2),
                tight: true,
                items: make_items("tight", 0),
            },
            SemanticBlock::StructuredList {
                id: "loose-list".into(),
                range: range(24, 40),
                ordered: true,
                start: Some(5),
                tight: false,
                items: make_items("loose", 24),
            },
        ],
    );
    document.validate().unwrap();

    let context = egui::Context::default();
    context.enable_accesskit();
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(500.0, 300.0),
            )),
            focused: true,
            ..Default::default()
        },
        |ui| {
            render_semantic_content(ui, &document).unwrap();
        },
    );
    let update = output.platform_output.accesskit_update.take().unwrap();
    output.textures_delta.clear();
    let nodes = update
        .nodes
        .iter()
        .map(|(_, node)| node)
        .collect::<Vec<_>>();
    let y0 = |label: &str| {
        nodes
            .iter()
            .find(|node| node.label() == Some(label) || node.value() == Some(label))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("missing accessible bounds for {label:?}"))
            .y0
    };
    let height = |label: &str| {
        let bounds = nodes
            .iter()
            .find(|node| node.label() == Some(label) || node.value() == Some(label))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("missing accessible bounds for {label:?}"));
        bounds.y1 - bounds.y0
    };
    let tight_gap = y0("3. ") - (y0("2. ") + height("2. "));
    let loose_gap = y0("6. ") - (y0("5. ") + height("5. "));
    assert!(
        loose_gap > tight_gap + 1.0,
        "loose spacing should exceed tight spacing: tight={tight_gap}, loose={loose_gap}"
    );
}

#[test]
fn semantic_content_labels_copy_text_through_egui_selection() {
    let expected = "plain bold italic strike link";
    let document = SemanticContentDocument::new(
        "copy-render",
        expected.len(),
        vec![SemanticBlock::Paragraph {
            id: "paragraph".into(),
            range: range(0, expected.len()),
            content: vec![
                text("copy-plain", "plain ", 0, 6),
                SemanticInline {
                    id: "copy-strong-node".into(),
                    range: range(6, 10),
                    content: SemanticInlineKind::Strong {
                        content: vec![text("copy-bold", "bold", 6, 10)],
                    },
                },
                text("copy-space-one", " ", 10, 11),
                SemanticInline {
                    id: "copy-emphasis-node".into(),
                    range: range(11, 17),
                    content: SemanticInlineKind::Emphasis {
                        content: vec![text("copy-italic", "italic", 11, 17)],
                    },
                },
                text("copy-space-two", " ", 17, 18),
                SemanticInline {
                    id: "copy-strike-node".into(),
                    range: range(18, 24),
                    content: SemanticInlineKind::Strikethrough {
                        content: vec![text("copy-strike", "strike", 18, 24)],
                    },
                },
                text("copy-space-three", " ", 24, 25),
                SemanticInline {
                    id: "copy-link-node".into(),
                    range: range(25, expected.len()),
                    content: SemanticInlineKind::Link {
                        destination: "https://example.invalid".into(),
                        content: vec![text("copy-link-text", "link", 25, expected.len())],
                    },
                },
            ],
        }],
    );
    let context = egui::Context::default();
    context.all_styles_mut(|style| style.interaction.selectable_labels = false);
    let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 80.0));
    let render = |input| {
        context.run_ui(input, |ui| {
            render_semantic_content(ui, &document).unwrap();
        })
    };

    let mut output = render(egui::RawInput {
        screen_rect: Some(screen_rect),
        time: Some(0.0),
        focused: true,
        ..Default::default()
    });
    let shape = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == expected => Some(shape),
            _ => None,
        })
        .expect("combined styled paragraph shape");
    let shape_pos = shape.pos;
    let shape_size = shape.galley.size();
    let sections = shape.galley.job.sections.clone();
    assert!(
        sections
            .iter()
            .any(|section| section.format.color
                == egui::Style::default().visuals.strong_text_color())
    );
    assert!(sections.iter().any(|section| section.format.italics));
    assert!(
        sections
            .iter()
            .any(|section| section.format.strikethrough != egui::Stroke::NONE)
    );
    output.textures_delta.clear();
    let start = egui::pos2(shape_pos.x + 0.5, shape_pos.y + shape_size.y * 0.5);
    let end = egui::pos2(
        shape_pos.x + shape_size.x - 0.5,
        shape_pos.y + shape_size.y * 0.5,
    );
    let mut output = render(egui::RawInput {
        screen_rect: Some(screen_rect),
        time: Some(0.1),
        focused: true,
        events: vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            },
        ],
        ..Default::default()
    });
    output.textures_delta.clear();
    let mut output = render(egui::RawInput {
        screen_rect: Some(screen_rect),
        time: Some(0.2),
        focused: true,
        events: vec![egui::Event::PointerMoved(end)],
        ..Default::default()
    });
    output.textures_delta.clear();
    let mut output = render(egui::RawInput {
        screen_rect: Some(screen_rect),
        time: Some(0.3),
        focused: true,
        events: vec![egui::Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        }],
        ..Default::default()
    });
    output.textures_delta.clear();
    let mut output = render(egui::RawInput {
        screen_rect: Some(screen_rect),
        time: Some(0.4),
        focused: true,
        events: vec![egui::Event::Copy],
        ..Default::default()
    });
    assert!(
        output
            .platform_output
            .commands
            .contains(&egui::OutputCommand::CopyText(expected.to_owned()))
    );
    output.textures_delta.clear();
}
#[test]
fn soft_break_stays_in_flow_and_hard_break_advances_to_next_row() {
    let document = SemanticContentDocument::new(
        "line-break-render",
        3,
        vec![SemanticBlock::Paragraph {
            id: "paragraph".into(),
            range: range(0, 3),
            content: vec![
                text("first", "A", 0, 1),
                SemanticInline {
                    id: "soft-break".into(),
                    range: range(1, 1),
                    content: SemanticInlineKind::LineBreak {
                        break_kind: SemanticLineBreakKind::Soft,
                    },
                },
                text("second", "B", 1, 2),
                SemanticInline {
                    id: "hard-break".into(),
                    range: range(2, 2),
                    content: SemanticInlineKind::LineBreak {
                        break_kind: SemanticLineBreakKind::Hard,
                    },
                },
                text("third", "C", 2, 3),
            ],
        }],
    );
    let context = egui::Context::default();
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 160.0),
            )),
            ..Default::default()
        },
        |ui| {
            render_semantic_content(ui, &document).unwrap();
        },
    );
    let galley = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == "A B\nC" => Some(&shape.galley),
            _ => None,
        })
        .expect("one selectable galley contains both break kinds");
    assert!(
        galley.rows.len() >= 2,
        "hard break should advance to another row"
    );
    output.textures_delta.clear();
}

#[test]
fn semantic_table_renders_accessible_rows_cells_and_header_values() {
    let cell =
        |id: &str, value: &str, start: usize, end: usize, alignment: SemanticTableCellAlignment| {
            SemanticTableCell {
                id: id.into(),
                range: range(start, end),
                alignment,
                content: vec![text(&format!("{id}-text"), value, start, end)],
            }
        };
    let document = SemanticContentDocument::new(
        "table-render",
        10,
        vec![SemanticBlock::Table {
            id: "table".into(),
            range: range(0, 10),
            header: SemanticTableRow {
                id: "header".into(),
                range: range(0, 5),
                cells: vec![
                    cell(
                        "name-header",
                        "Name",
                        0,
                        2,
                        SemanticTableCellAlignment::Left,
                    ),
                    cell(
                        "value-header",
                        "Value",
                        3,
                        5,
                        SemanticTableCellAlignment::Right,
                    ),
                ],
            },
            rows: vec![SemanticTableRow {
                id: "row".into(),
                range: range(6, 10),
                cells: vec![
                    cell("name-cell", "Ada", 6, 8, SemanticTableCellAlignment::Left),
                    cell("value-cell", "7", 9, 10, SemanticTableCellAlignment::Right),
                ],
            }],
        }],
    );
    let context = egui::Context::default();
    context.enable_accesskit();
    let mut report = None;
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 300.0),
            )),
            focused: true,
            ..Default::default()
        },
        |ui| report = Some(render_semantic_content(ui, &document).unwrap()),
    );
    let update = output
        .platform_output
        .accesskit_update
        .take()
        .expect("semantic table should publish an AccessKit update");
    output.textures_delta.clear();
    let nodes = update
        .nodes
        .iter()
        .map(|(_, node)| node)
        .collect::<Vec<_>>();
    assert!(
        nodes
            .iter()
            .any(|node| node.role() == accesskit::Role::Table)
    );
    assert!(nodes.iter().any(|node| node.role() == accesskit::Role::Row));
    assert!(
        nodes.iter().any(
            |node| node.role() == accesskit::Role::ColumnHeader && node.label() == Some("Name")
        )
    );
    assert!(
        nodes
            .iter()
            .any(|node| node.role() == accesskit::Role::Cell && node.label() == Some("Ada"))
    );
    for label in ["Name", "Ada"] {
        let bounds = nodes
            .iter()
            .find(|node| node.label() == Some(label))
            .and_then(|node| node.bounds())
            .expect("table cell bounds");
        assert!(
            ((bounds.x1 - bounds.x0) - 120.0).abs() < 0.5,
            "table cell {label:?} should keep the full 120-point hit/accessibility bounds: {bounds:?}"
        );
    }
    let positions = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) => Some((
                shape.galley.job.text.clone(),
                (shape.pos.x, shape.galley.size().x),
            )),
            _ => None,
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    assert!(
        (positions["Name"].0 - positions["Ada"].0).abs() < 0.5,
        "left column positions: Name={:?}, Ada={:?}",
        positions["Name"],
        positions["Ada"]
    );
    assert!(
        ((positions["Value"].0 + positions["Value"].1) - (positions["7"].0 + positions["7"].1))
            .abs()
            < 0.5,
        "right-aligned column content should share a trailing edge: Value={:?}, 7={:?}",
        positions["Value"],
        positions["7"]
    );
    let name_shape = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == "Name" => {
                Some((shape.pos, shape.galley.size()))
            }
            _ => None,
        })
        .expect("header cell text shape");
    let start = egui::pos2(name_shape.0.x + 0.5, name_shape.0.y + name_shape.1.y * 0.5);
    let end = egui::pos2(
        name_shape.0.x + name_shape.1.x - 0.5,
        name_shape.0.y + name_shape.1.y * 0.5,
    );
    let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 300.0));
    let render_table = |time, events| {
        context.run_ui(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                time: Some(time),
                focused: true,
                events,
                ..Default::default()
            },
            |ui| {
                render_semantic_content(ui, &document).unwrap();
            },
        )
    };
    let mut output = render_table(
        0.1,
        vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            },
        ],
    );
    output.textures_delta.clear();
    let mut output = render_table(0.2, vec![egui::Event::PointerMoved(end)]);
    output.textures_delta.clear();
    let mut output = render_table(
        0.3,
        vec![egui::Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        }],
    );
    output.textures_delta.clear();
    let mut output = render_table(0.4, vec![egui::Event::Copy]);
    assert!(
        output
            .platform_output
            .commands
            .contains(&egui::OutputCommand::CopyText("Name".into())),
        "header copy commands: {:?}",
        output.platform_output.commands
    );
    output.textures_delta.clear();
    assert_eq!(report.unwrap().blocks_rendered, 1);
}

#[test]
fn semantic_table_cells_preserve_strikethrough_text_format() {
    let document = SemanticContentDocument::new(
        "table-strikethrough",
        11,
        vec![SemanticBlock::Table {
            id: "table".into(),
            range: range(0, 11),
            header: SemanticTableRow {
                id: "header".into(),
                range: range(0, 6),
                cells: vec![SemanticTableCell {
                    id: "header-cell".into(),
                    range: range(0, 6),
                    alignment: SemanticTableCellAlignment::Left,
                    content: vec![text("header-text", "Header", 0, 6)],
                }],
            },
            rows: vec![SemanticTableRow {
                id: "row".into(),
                range: range(7, 11),
                cells: vec![SemanticTableCell {
                    id: "cell".into(),
                    range: range(7, 11),
                    alignment: SemanticTableCellAlignment::Left,
                    content: vec![SemanticInline {
                        id: "strike".into(),
                        range: range(7, 11),
                        content: SemanticInlineKind::Strikethrough {
                            content: vec![text("struck-text", "done", 7, 11)],
                        },
                    }],
                }],
            }],
        }],
    );
    document.validate().unwrap();

    let context = egui::Context::default();
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        render_semantic_content(ui, &document).unwrap();
    });
    assert!(output.shapes.iter().any(|clipped| {
        match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == "done" => shape
                .galley
                .job
                .sections
                .iter()
                .any(|section| section.format.strikethrough != egui::Stroke::NONE),
            _ => false,
        }
    }));
    output.textures_delta.clear();
}

#[test]
fn renderer_applies_emphasis_and_strong_styles() {
    let document = SemanticContentDocument::new(
        "formatting-render",
        21,
        vec![SemanticBlock::Paragraph {
            id: "paragraph".into(),
            range: range(0, 21),
            content: vec![
                SemanticInline {
                    id: "emphasis".into(),
                    range: range(0, 8),
                    content: SemanticInlineKind::Emphasis {
                        content: vec![text("emphasis-text", "italic", 1, 7)],
                    },
                },
                text("space", " ", 8, 9),
                SemanticInline {
                    id: "strong".into(),
                    range: range(9, 21),
                    content: SemanticInlineKind::Strong {
                        content: vec![text("strong-text", "bold", 11, 15)],
                    },
                },
            ],
        }],
    );
    document.validate().unwrap();

    let context = egui::Context::default();
    let mut strong_color = egui::Color32::PLACEHOLDER;
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 100.0),
            )),
            ..Default::default()
        },
        |ui| {
            strong_color = ui.visuals().strong_text_color();
            render_semantic_content(ui, &document).unwrap();
        },
    );
    output.textures_delta.clear();
    let text_shapes = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) => Some(shape),
            _ => None,
        })
        .collect::<Vec<_>>();
    let shape = text_shapes
        .iter()
        .find(|shape| shape.galley.job.text == "italic bold")
        .expect("single selectable galley for formatted paragraph");
    assert!(
        shape
            .galley
            .job
            .sections
            .iter()
            .any(|section| section.format.italics)
    );
    assert!(
        shape
            .galley
            .job
            .sections
            .iter()
            .any(|section| section.format.color == strong_color)
    );
}

#[test]
fn renderer_rejects_oversized_documents_before_creating_widgets() {
    let document =
        SemanticContentDocument::new("oversized", MAX_RENDERED_SEMANTIC_SOURCE_BYTES + 1, vec![]);
    let context = egui::Context::default();
    let mut result = None;
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 200.0),
            )),
            ..Default::default()
        },
        |ui| {
            result = Some(render_semantic_content(ui, &document));
        },
    );
    output.textures_delta.clear();
    assert!(result.unwrap().is_err());
}

#[test]
fn renderer_rejects_node_count_above_the_per_frame_limit() {
    let blocks = (0..=MAX_RENDERED_SEMANTIC_NODES)
        .map(|index| SemanticBlock::Code {
            id: format!("block-{index}"),
            range: range(0, 0),
            language: None,
            text: String::new(),
        })
        .collect();
    let document = SemanticContentDocument::new("too-many-nodes", 0, blocks);
    let context = egui::Context::default();
    let mut result = None;
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(300.0, 200.0),
            )),
            ..Default::default()
        },
        |ui| result = Some(render_semantic_content(ui, &document)),
    );
    output.textures_delta.clear();
    assert!(result.unwrap().is_err());
}

#[test]
fn renderer_applies_the_per_frame_node_limit_to_tables() {
    let header = SemanticTableRow {
        id: "header-row".into(),
        range: range(0, 0),
        cells: (0..64)
            .map(|column| SemanticTableCell {
                id: format!("header-cell-{column}"),
                range: range(0, 0),
                alignment: SemanticTableCellAlignment::None,
                content: vec![],
            })
            .collect(),
    };
    let rows = (0..8)
        .map(|row| SemanticTableRow {
            id: format!("row-{row}"),
            range: range(0, 0),
            cells: (0..64)
                .map(|column| SemanticTableCell {
                    id: format!("cell-{row}-{column}"),
                    range: range(0, 0),
                    alignment: SemanticTableCellAlignment::None,
                    content: vec![],
                })
                .collect(),
        })
        .collect();
    let document = SemanticContentDocument::new(
        "oversized-table",
        0,
        vec![SemanticBlock::Table {
            id: "table".into(),
            range: range(0, 0),
            header,
            rows,
        }],
    );
    let context = egui::Context::default();
    let mut result = None;
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        result = Some(render_semantic_content(ui, &document))
    });
    output.textures_delta.clear();
    assert!(
        result
            .unwrap()
            .unwrap_err()
            .0
            .contains("renderer node limit")
    );
}

#[test]
fn renderer_renders_blockquotes_and_thematic_breaks_with_accessibility_selection_and_bounds() {
    let document = SemanticContentDocument::new(
        "blockquote-break-render",
        30,
        vec![
            SemanticBlock::BlockQuote {
                id: "quote-outer".into(),
                range: range(0, 24),
                blocks: vec![SemanticBlock::Paragraph {
                    id: "quote-p".into(),
                    range: range(2, 24),
                    content: vec![text("quote-text", "Quoted copy target", 2, 20)],
                }],
            },
            SemanticBlock::ThematicBreak {
                id: "divider".into(),
                range: range(26, 29),
            },
        ],
    );
    document.validate().unwrap();

    let context = egui::Context::default();
    context.enable_accesskit();
    context.global_style_mut(|style| style.interaction.selectable_labels = false);
    let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 200.0));
    let mut report = None;
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(screen_rect),
            focused: true,
            ..Default::default()
        },
        |ui| report = Some(render_semantic_content(ui, &document).unwrap()),
    );
    let update = output
        .platform_output
        .accesskit_update
        .take()
        .expect("blockquote and thematic break should publish an AccessKit update");
    output.textures_delta.clear();
    let nodes = update
        .nodes
        .iter()
        .map(|(_, node)| node)
        .collect::<Vec<_>>();
    assert!(
        nodes
            .iter()
            .any(|node| node.role() == accesskit::Role::Blockquote)
    );
    // AccessKit 0.25.2 has no non-interactive Separator role; static thematic
    // breaks must not claim adjustable Splitter semantics.
    assert!(
        !nodes
            .iter()
            .any(|node| node.role() == accesskit::Role::Splitter)
    );
    assert!(
        nodes
            .iter()
            .any(|node| node.role() == accesskit::Role::GenericContainer)
    );
    assert_eq!(report.unwrap().blocks_rendered, 2);

    let quoted_shape = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == "Quoted copy target" => {
                Some((shape.pos, shape.galley.size()))
            }
            _ => None,
        })
        .expect("quoted paragraph text shape");
    assert!(
        quoted_shape.0.x >= 10.0,
        "blockquote content should be indented: pos={:?}",
        quoted_shape.0
    );

    let start = egui::pos2(
        quoted_shape.0.x + 0.5,
        quoted_shape.0.y + quoted_shape.1.y * 0.5,
    );
    let end = egui::pos2(
        quoted_shape.0.x + quoted_shape.1.x - 0.5,
        quoted_shape.0.y + quoted_shape.1.y * 0.5,
    );
    let render_quote = |time, events| {
        context.run_ui(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                time: Some(time),
                focused: true,
                events,
                ..Default::default()
            },
            |ui| {
                render_semantic_content(ui, &document).unwrap();
            },
        )
    };
    let mut output = render_quote(
        0.1,
        vec![
            egui::Event::PointerMoved(start),
            egui::Event::PointerButton {
                pos: start,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            },
        ],
    );
    output.textures_delta.clear();
    let mut output = render_quote(0.2, vec![egui::Event::PointerMoved(end)]);
    output.textures_delta.clear();
    let mut output = render_quote(
        0.3,
        vec![egui::Event::PointerButton {
            pos: end,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        }],
    );
    output.textures_delta.clear();
    let mut output = render_quote(0.4, vec![egui::Event::Copy]);
    assert!(
        output
            .platform_output
            .commands
            .contains(&egui::OutputCommand::CopyText("Quoted copy target".into())),
        "blockquote copy commands: {:?}",
        output.platform_output.commands
    );
    output.textures_delta.clear();

    let children = (0..MAX_RENDERED_SEMANTIC_NODES)
        .map(|index| SemanticBlock::ThematicBreak {
            id: format!("hr-{index}"),
            range: range(0, 0),
        })
        .collect();
    let oversized_quote = SemanticContentDocument::new(
        "oversized-blockquote",
        0,
        vec![SemanticBlock::BlockQuote {
            id: "quote-limit".into(),
            range: range(0, 0),
            blocks: children,
        }],
    );
    let mut bounded_result = None;
    let mut output = context.run_ui(egui::RawInput::default(), |ui| {
        bounded_result = Some(render_semantic_content(ui, &oversized_quote));
    });
    output.textures_delta.clear();
    assert!(
        bounded_result
            .unwrap()
            .unwrap_err()
            .0
            .contains("renderer node limit")
    );
}

#[test]
fn image_alt_fallback_is_selectable_and_exposed_as_an_inert_image_role() {
    let document = SemanticContentDocument::new(
        "image-render",
        16,
        vec![SemanticBlock::Paragraph {
            id: "paragraph".into(),
            range: range(0, 16),
            content: vec![
                SemanticInline {
                    id: "image".into(),
                    range: range(0, 8),
                    content: SemanticInlineKind::Image {
                        destination: "https://img.example/photo.png".into(),
                        title: Some("Photo".into()),
                        alt: "mountain view".into(),
                    },
                },
                SemanticInline {
                    id: "decorative".into(),
                    range: range(9, 9),
                    content: SemanticInlineKind::Image {
                        destination: "assets/divider.svg".into(),
                        title: None,
                        alt: String::new(),
                    },
                },
            ],
        }],
    );
    document.validate().unwrap();

    let context = egui::Context::default();
    context.enable_accesskit();
    let mut report = None;
    let mut output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 120.0),
            )),
            focused: true,
            ..Default::default()
        },
        |ui| report = Some(render_semantic_content(ui, &document).unwrap()),
    );
    let update = output
        .platform_output
        .accesskit_update
        .take()
        .expect("image fallback should publish an AccessKit update");
    output.textures_delta.clear();
    let nodes = update
        .nodes
        .iter()
        .map(|(_, node)| node)
        .collect::<Vec<_>>();
    assert!(nodes.iter().any(|node| {
        node.role() == accesskit::Role::Image && node.label() == Some("mountain view")
    }));
    let labels = nodes
        .iter()
        .filter_map(|node| node.label())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(labels.contains("mountain view"));
    assert!(!labels.contains("img.example"));
    assert_eq!(report.unwrap().blocks_rendered, 1);
}
