use doofusdock_core::{
    SemanticBlock, SemanticContentDocument, SemanticInline, SemanticInlineKind, SemanticListItem,
    SemanticSourceRange, SemanticTableCell, SemanticTableCellAlignment, SemanticTableRow,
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
fn semantic_content_labels_copy_text_through_egui_selection() {
    let expected = "copyable paragraph";
    let document = SemanticContentDocument::new(
        "copy-render",
        expected.len(),
        vec![SemanticBlock::Paragraph {
            id: "paragraph".into(),
            range: range(0, expected.len()),
            content: vec![text("copyable-text", expected, 0, expected.len())],
        }],
    );
    let context = egui::Context::default();
    context.all_styles_mut(|style| style.interaction.selectable_labels = false);
    let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 80.0));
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
    let (shape_pos, shape_size) = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.text() == expected => {
                Some((shape.pos, shape.galley.size()))
            }
            _ => None,
        })
        .expect("copyable paragraph shape");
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
    assert!(text_shapes.iter().any(|shape| {
        shape.galley.job.text == "italic"
            && shape
                .galley
                .job
                .sections
                .iter()
                .any(|section| section.format.italics)
    }));
    assert!(text_shapes.iter().any(|shape| {
        shape.galley.job.text == "bold"
            && shape
                .galley
                .job
                .sections
                .iter()
                .any(|section| section.format.color == strong_color)
    }));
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
