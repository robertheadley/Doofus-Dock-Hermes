//! Bounded, inert egui rendering for the parser-independent semantic content model.
//!
//! This adapter renders the currently represented text structures only. Links
//! remain plain text and extension payloads are never interpreted or displayed.

use doofusdock_core::{
    SemanticBlock, SemanticContentDocument, SemanticContentError, SemanticInline,
    SemanticInlineKind, SemanticLineBreakKind, SemanticTableCell, SemanticTableCellAlignment,
    SemanticTableRow,
};

/// Maximum source size rendered in one immediate-mode frame by this adapter.
pub const MAX_RENDERED_SEMANTIC_SOURCE_BYTES: usize = 262_144;
/// Maximum semantic nodes rendered in one immediate-mode frame by this adapter.
pub const MAX_RENDERED_SEMANTIC_NODES: usize = 512;
const SEMANTIC_TABLE_COLUMN_WIDTH: f32 = 120.0;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SemanticContentRenderReport {
    pub blocks_rendered: usize,
    pub extension_placeholders: usize,
}

#[derive(Clone, Copy, Default)]
struct InlineStyle {
    italic: bool,
    strong: bool,
    strikethrough: bool,
}

/// Render supported semantic content as static text after validating its bounds.
///
/// The source byte and node caps are stricter than the core model's storage caps
/// so an embedding host cannot accidentally create thousands of widgets in one
/// frame. Navigation, HTML/directive execution, extension dispatch and resource
/// loading are intentionally not performed.
pub fn render_semantic_content(
    ui: &mut egui::Ui,
    document: &SemanticContentDocument,
) -> Result<SemanticContentRenderReport, SemanticContentError> {
    document.validate()?;
    if document.source_byte_len > MAX_RENDERED_SEMANTIC_SOURCE_BYTES {
        return Err(SemanticContentError(
            "semantic content exceeds the renderer source limit".into(),
        ));
    }
    let node_count = document.blocks.iter().try_fold(0usize, |total, block| {
        total
            .checked_add(block_node_count(block)?)
            .ok_or_else(|| SemanticContentError("semantic content node count overflow".into()))
    })?;
    if node_count > MAX_RENDERED_SEMANTIC_NODES {
        return Err(SemanticContentError(
            "semantic content exceeds the renderer node limit".into(),
        ));
    }

    let mut report = SemanticContentRenderReport::default();
    ui.push_id(("semantic-content", document.document_id.as_str()), |ui| {
        for block in &document.blocks {
            ui.push_id(("semantic-block", block_id(block)), |ui| {
                render_block(ui, block, &mut report);
            });
            report.blocks_rendered += 1;
        }
    });
    Ok(report)
}

fn block_id(block: &SemanticBlock) -> &str {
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
        | SemanticBlock::ThematicBreak { id, .. } => id,
        _ => "unsupported-semantic-block",
    }
}

fn block_node_count(block: &SemanticBlock) -> Result<usize, SemanticContentError> {
    let descendants = match block {
        SemanticBlock::Paragraph { content, .. } | SemanticBlock::Heading { content, .. } => {
            inline_node_count(content)?
        }
        SemanticBlock::List { items, .. } => items.iter().try_fold(0usize, |total, item| {
            total
                .checked_add(
                    1usize
                        .checked_add(inline_node_count(&item.content)?)
                        .ok_or_else(|| {
                            SemanticContentError("semantic content node count overflow".into())
                        })?,
                )
                .ok_or_else(|| SemanticContentError("semantic content node count overflow".into()))
        })?,
        SemanticBlock::TaskList { items, .. } => items.iter().try_fold(0usize, |total, item| {
            total
                .checked_add(
                    1usize
                        .checked_add(inline_node_count(&item.content)?)
                        .ok_or_else(|| {
                            SemanticContentError("semantic content node count overflow".into())
                        })?,
                )
                .ok_or_else(|| SemanticContentError("semantic content node count overflow".into()))
        })?,
        SemanticBlock::StructuredList { items, .. } => {
            items.iter().try_fold(0usize, |total, item| {
                let item_nodes = item.blocks.iter().try_fold(1usize, |item_total, child| {
                    item_total
                        .checked_add(block_node_count(child)?)
                        .ok_or_else(|| {
                            SemanticContentError("semantic content node count overflow".into())
                        })
                })?;
                total.checked_add(item_nodes).ok_or_else(|| {
                    SemanticContentError("semantic content node count overflow".into())
                })
            })?
        }
        SemanticBlock::Code { .. }
        | SemanticBlock::Extension { .. }
        | SemanticBlock::ThematicBreak { .. } => 0,
        SemanticBlock::BlockQuote { blocks, .. } => {
            blocks.iter().try_fold(0usize, |total, child| {
                total.checked_add(block_node_count(child)?).ok_or_else(|| {
                    SemanticContentError("semantic content node count overflow".into())
                })
            })?
        }
        SemanticBlock::Table { header, rows, .. } => {
            rows.iter()
                .try_fold(table_row_node_count(header)?, |total, row| {
                    total
                        .checked_add(table_row_node_count(row)?)
                        .ok_or_else(|| {
                            SemanticContentError("semantic content node count overflow".into())
                        })
                })?
        }
        _ => {
            return Err(SemanticContentError(
                "renderer does not support this semantic block variant".into(),
            ));
        }
    };
    1usize
        .checked_add(descendants)
        .ok_or_else(|| SemanticContentError("semantic content node count overflow".into()))
}

fn table_row_node_count(row: &SemanticTableRow) -> Result<usize, SemanticContentError> {
    row.cells.iter().try_fold(1usize, |total, cell| {
        let cell_nodes = 1usize
            .checked_add(inline_node_count(&cell.content)?)
            .ok_or_else(|| SemanticContentError("semantic content node count overflow".into()))?;
        total
            .checked_add(cell_nodes)
            .ok_or_else(|| SemanticContentError("semantic content node count overflow".into()))
    })
}

fn inline_node_count(inlines: &[SemanticInline]) -> Result<usize, SemanticContentError> {
    inlines.iter().try_fold(0usize, |total, inline| {
        let descendants = match &inline.content {
            SemanticInlineKind::Link { content, .. }
            | SemanticInlineKind::Emphasis { content }
            | SemanticInlineKind::Strong { content }
            | SemanticInlineKind::Strikethrough { content } => inline_node_count(content)?,
            SemanticInlineKind::Text { .. }
            | SemanticInlineKind::Code { .. }
            | SemanticInlineKind::Image { .. }
            | SemanticInlineKind::LineBreak { .. }
            | SemanticInlineKind::Extension { .. } => 0,
            _ => {
                return Err(SemanticContentError(
                    "renderer does not support this semantic inline variant".into(),
                ));
            }
        };
        total
            .checked_add(1usize.checked_add(descendants).ok_or_else(|| {
                SemanticContentError("semantic content node count overflow".into())
            })?)
            .ok_or_else(|| SemanticContentError("semantic content node count overflow".into()))
    })
}

fn render_block(
    ui: &mut egui::Ui,
    block: &SemanticBlock,
    report: &mut SemanticContentRenderReport,
) {
    match block {
        SemanticBlock::Paragraph { content, .. } => render_inline_row(ui, content, report),
        SemanticBlock::Heading { level, content, .. } => {
            let text = plain_inline_text(content, report);
            let size = match level {
                1 => 28.0,
                2 => 24.0,
                3 => 20.0,
                4 => 18.0,
                5 => 16.0,
                _ => 14.0,
            };
            let response = ui.add(
                egui::Label::new(egui::RichText::new(text.clone()).size(size).strong())
                    .wrap()
                    .selectable(true),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Heading, ui.is_enabled(), text.as_str())
            });
        }
        SemanticBlock::List { ordered, items, .. } => {
            for (index, item) in items.iter().enumerate() {
                ui.push_id(("semantic-list-item", item.id.as_str()), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let marker = if *ordered {
                            format!("{}. ", index + 1)
                        } else {
                            "• ".to_owned()
                        };
                        add_static_text(ui, &marker, egui::RichText::new(&marker));
                        render_inline_contents(ui, &item.content, report);
                    });
                });
            }
        }
        SemanticBlock::TaskList { ordered, items, .. } => {
            for (index, item) in items.iter().enumerate() {
                ui.push_id(("semantic-task-list-item", item.id.as_str()), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let marker = match item.task_state {
                            Some(doofusdock_core::SemanticTaskState::Active) => "[ ] ".to_owned(),
                            Some(doofusdock_core::SemanticTaskState::Completed) => {
                                "[x] ".to_owned()
                            }
                            None if *ordered => format!("{}. ", index + 1),
                            None => "• ".to_owned(),
                        };
                        add_static_text(ui, &marker, egui::RichText::new(&marker));
                        render_inline_contents(ui, &item.content, report);
                    });
                });
            }
        }
        SemanticBlock::StructuredList {
            id,
            ordered,
            start,
            tight,
            items,
            ..
        } => {
            ui.push_id(("semantic-structured-list", id.as_str()), |ui| {
                ui.scope(|ui| {
                    if *tight {
                        ui.spacing_mut().item_spacing.y = 0.0;
                    }
                    for (index, item) in items.iter().enumerate() {
                        ui.push_id(("semantic-structured-list-item", item.id.as_str()), |ui| {
                            ui.horizontal_top(|ui| {
                                let marker = structured_list_marker(
                                    *ordered,
                                    *start,
                                    index,
                                    item.task_state,
                                );
                                add_static_text(ui, &marker, egui::RichText::new(&marker));
                                ui.vertical(|ui| {
                                    for child in &item.blocks {
                                        ui.push_id(
                                            ("semantic-structured-list-block", block_id(child)),
                                            |ui| render_block(ui, child, report),
                                        );
                                    }
                                });
                            });
                        });
                    }
                });
            });
        }
        SemanticBlock::Code { text, .. } => {
            let response = ui.add(
                egui::Label::new(egui::RichText::new(text).monospace())
                    .wrap()
                    .selectable(true),
            );
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), text.as_str())
            });
        }
        SemanticBlock::Extension { .. } => {
            report.extension_placeholders += 1;
            add_static_text(
                ui,
                "[unsupported content]",
                egui::RichText::new("[unsupported content]"),
            );
        }
        SemanticBlock::Table {
            id, header, rows, ..
        } => render_table(ui, id, header, rows, report),
        SemanticBlock::BlockQuote { id, blocks, .. } => {
            render_blockquote(ui, id, blocks, report);
        }
        SemanticBlock::ThematicBreak { id, .. } => {
            // AccessKit 0.25.2 does not expose a non-interactive Separator role,
            // and Role::Splitter denotes an adjustable divider. Keep the visual
            // rule inside a non-interactive GenericContainer instead.
            ui.scope_builder(
                egui::UiBuilder::new()
                    .id_salt(("semantic-thematic-break", id.as_str()))
                    .accessibility_role(egui::accesskit::Role::GenericContainer),
                |ui| {
                    ui.separator();
                },
            );
        }
        _ => {
            ui.add(egui::Label::new("[unsupported content]").selectable(true));
        }
    }
}

fn structured_list_marker(
    ordered: bool,
    start: Option<u32>,
    index: usize,
    task_state: Option<doofusdock_core::SemanticTaskState>,
) -> String {
    match task_state {
        Some(doofusdock_core::SemanticTaskState::Active) => "[ ] ".to_owned(),
        Some(doofusdock_core::SemanticTaskState::Completed) => "[x] ".to_owned(),
        None if ordered => {
            let first = start.unwrap_or(1);
            let number = u32::try_from(index)
                .ok()
                .and_then(|offset| first.checked_add(offset))
                .unwrap_or(first);
            format!("{number}. ")
        }
        None => "• ".to_owned(),
    }
}

fn render_blockquote(
    ui: &mut egui::Ui,
    id: &str,
    blocks: &[SemanticBlock],
    report: &mut SemanticContentRenderReport,
) {
    let accent_color = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let scope = ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(("semantic-blockquote", id))
            .accessibility_role(egui::accesskit::Role::Blockquote),
        |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: 12,
                    right: 4,
                    top: 4,
                    bottom: 4,
                })
                .show(ui, |ui| {
                    for child in blocks {
                        ui.push_id(("semantic-block", block_id(child)), |ui| {
                            render_block(ui, child, report);
                        });
                    }
                });
        },
    );
    let rect = scope.response.rect;
    let bar = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 2.0, rect.top() + 2.0),
        egui::pos2(
            rect.left() + 5.0,
            (rect.bottom() - 2.0).max(rect.top() + 2.0),
        ),
    );
    ui.painter().rect_filled(bar, 1.0, accent_color);
}

fn render_table(
    ui: &mut egui::Ui,
    id: &str,
    header: &SemanticTableRow,
    rows: &[SemanticTableRow],
    report: &mut SemanticContentRenderReport,
) {
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(("semantic-table", id))
            .accessibility_role(egui::accesskit::Role::Table),
        |ui| {
            egui::ScrollArea::horizontal()
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        render_table_row(ui, header, true, report);
                        for (index, row) in rows.iter().enumerate() {
                            if index % 2 == 0 {
                                egui::Frame::new()
                                    .fill(ui.visuals().faint_bg_color)
                                    .show(ui, |ui| render_table_row(ui, row, false, report));
                            } else {
                                render_table_row(ui, row, false, report);
                            }
                        }
                    });
                });
        },
    );
}

fn render_table_row(
    ui: &mut egui::Ui,
    row: &SemanticTableRow,
    header: bool,
    report: &mut SemanticContentRenderReport,
) {
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt(("semantic-table-row", row.id.as_str()))
            .layout(egui::Layout::left_to_right(egui::Align::Center))
            .accessibility_role(egui::accesskit::Role::Row),
        |ui| {
            for cell in &row.cells {
                render_table_cell(ui, cell, header, report);
            }
        },
    );
}

fn render_table_cell(
    ui: &mut egui::Ui,
    cell: &SemanticTableCell,
    header: bool,
    report: &mut SemanticContentRenderReport,
) {
    let role = if header {
        egui::accesskit::Role::ColumnHeader
    } else {
        egui::accesskit::Role::Cell
    };
    let align = match cell.alignment {
        SemanticTableCellAlignment::Center => egui::Align::Center,
        SemanticTableCellAlignment::Right => egui::Align::Max,
        SemanticTableCellAlignment::Left | SemanticTableCellAlignment::None => egui::Align::Min,
    };
    let mut job = egui::text::LayoutJob::default();
    append_table_inlines(
        &mut job,
        &cell.content,
        report,
        ui.visuals().text_color(),
        ui.visuals().strong_text_color(),
        header,
        false,
        false,
        false,
    );
    job.wrap.max_width = SEMANTIC_TABLE_COLUMN_WIDTH;
    job.halign = egui::Align::Min;
    let label = job.text.clone();
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let height = galley
        .size()
        .y
        .max(ui.text_style_height(&egui::TextStyle::Body));
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(SEMANTIC_TABLE_COLUMN_WIDTH, height),
        egui::Sense::click_and_drag(),
    );
    let x = match align {
        egui::Align::Min => rect.left(),
        egui::Align::Center => rect.center().x - galley.size().x * 0.5,
        egui::Align::Max => rect.right() - galley.size().x,
    }
    .clamp(
        rect.left(),
        (rect.right() - galley.size().x).max(rect.left()),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(role, ui.is_enabled(), label.as_str()));
    let mut selection_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("semantic-table-cell-selection", cell.id.as_str()))
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    selection_ui.set_clip_rect(selection_ui.clip_rect().intersect(rect));
    egui::text_selection::LabelSelectionState::label_text_selection(
        &selection_ui,
        &response,
        egui::pos2(x, rect.top()),
        galley,
        ui.visuals().text_color(),
        egui::Stroke::NONE,
    );
}

#[allow(clippy::too_many_arguments)]
fn append_table_inlines(
    job: &mut egui::text::LayoutJob,
    inlines: &[SemanticInline],
    report: &mut SemanticContentRenderReport,
    text_color: egui::Color32,
    strong_color: egui::Color32,
    header: bool,
    strong: bool,
    italic: bool,
    strikethrough: bool,
) {
    for inline in inlines {
        match &inline.content {
            SemanticInlineKind::Text { text } => append_table_text(
                job,
                text,
                if header || strong {
                    strong_color
                } else {
                    text_color
                },
                italic,
                false,
                strikethrough,
            ),
            SemanticInlineKind::Code { text } => append_table_text(
                job,
                text,
                if header || strong {
                    strong_color
                } else {
                    text_color
                },
                italic,
                true,
                strikethrough,
            ),
            SemanticInlineKind::Image { alt, .. } => append_table_text(
                job,
                alt,
                if header || strong {
                    strong_color
                } else {
                    text_color
                },
                italic,
                false,
                strikethrough,
            ),
            SemanticInlineKind::Link { content, .. } => append_table_inlines(
                job,
                content,
                report,
                text_color,
                strong_color,
                header,
                strong,
                italic,
                strikethrough,
            ),
            SemanticInlineKind::Emphasis { content } => append_table_inlines(
                job,
                content,
                report,
                text_color,
                strong_color,
                header,
                strong,
                true,
                strikethrough,
            ),
            SemanticInlineKind::Strong { content } => append_table_inlines(
                job,
                content,
                report,
                text_color,
                strong_color,
                header,
                true,
                italic,
                strikethrough,
            ),
            SemanticInlineKind::Strikethrough { content } => append_table_inlines(
                job,
                content,
                report,
                text_color,
                strong_color,
                header,
                strong,
                italic,
                true,
            ),
            SemanticInlineKind::LineBreak { break_kind: kind } => append_table_text(
                job,
                match kind {
                    SemanticLineBreakKind::Soft => " ",
                    SemanticLineBreakKind::Hard => "\n",
                },
                if header || strong {
                    strong_color
                } else {
                    text_color
                },
                italic,
                false,
                strikethrough,
            ),
            SemanticInlineKind::Extension { .. } => {
                report.extension_placeholders += 1;
                append_table_text(
                    job,
                    "[unsupported inline content]",
                    if header || strong {
                        strong_color
                    } else {
                        text_color
                    },
                    italic,
                    false,
                    strikethrough,
                );
            }
            _ => append_table_text(
                job,
                "[unsupported inline content]",
                if header || strong {
                    strong_color
                } else {
                    text_color
                },
                italic,
                false,
                strikethrough,
            ),
        }
    }
}

fn append_table_text(
    job: &mut egui::text::LayoutJob,
    text: &str,
    color: egui::Color32,
    italic: bool,
    code: bool,
    strikethrough: bool,
) {
    let default_font_id = egui::TextFormat::default().font_id;
    let format = egui::TextFormat {
        color,
        italics: italic,
        strikethrough: if strikethrough {
            egui::Stroke::new(1.0, color)
        } else {
            egui::Stroke::NONE
        },
        font_id: if code {
            egui::FontId::monospace(default_font_id.size)
        } else {
            default_font_id
        },
        ..Default::default()
    };
    job.append(text, 0.0, format);
}

fn render_inline_row(
    ui: &mut egui::Ui,
    content: &[SemanticInline],
    report: &mut SemanticContentRenderReport,
) {
    render_inline_contents(ui, content, report);
}

fn render_inline_contents(
    ui: &mut egui::Ui,
    content: &[SemanticInline],
    report: &mut SemanticContentRenderReport,
) {
    render_inline_contents_styled(ui, content, report, InlineStyle::default());
}

fn render_inline_contents_styled(
    ui: &mut egui::Ui,
    content: &[SemanticInline],
    report: &mut SemanticContentRenderReport,
    style: InlineStyle,
) {
    let mut job = egui::text::LayoutJob::default();
    let mut plain_text = String::new();
    let mut run_index = 0usize;
    append_selectable_inline_run(
        ui,
        content,
        report,
        style,
        &mut job,
        &mut plain_text,
        &mut run_index,
    );
    flush_selectable_inline_run(ui, &mut job, &mut plain_text, &mut run_index);
}

fn append_selectable_inline_run(
    ui: &mut egui::Ui,
    inlines: &[SemanticInline],
    report: &mut SemanticContentRenderReport,
    style: InlineStyle,
    job: &mut egui::text::LayoutJob,
    plain_text: &mut String,
    run_index: &mut usize,
) {
    for inline in inlines {
        match &inline.content {
            SemanticInlineKind::Text { text } => {
                append_selectable_inline_text(ui.style(), job, plain_text, text, style, false);
            }
            SemanticInlineKind::Code { text } => {
                append_selectable_inline_text(ui.style(), job, plain_text, text, style, true);
            }
            SemanticInlineKind::Image { alt, .. } => {
                flush_selectable_inline_run(ui, job, plain_text, run_index);
                let visible = if alt.is_empty() {
                    "[Image]".to_owned()
                } else {
                    format!("[Image: {alt}]")
                };
                ui.push_id(("semantic-inline-image", inline.id.as_str()), |ui| {
                    let response = ui.add(egui::Label::new(visible).selectable(true));
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Image, ui.is_enabled(), alt)
                    });
                });
            }
            // Link destinations are deliberately ignored; formatting their
            // child text into the current galley keeps it selectable as one run.
            SemanticInlineKind::Link { content, .. } => {
                append_selectable_inline_run(ui, content, report, style, job, plain_text, run_index)
            }
            SemanticInlineKind::Emphasis { content } => append_selectable_inline_run(
                ui,
                content,
                report,
                InlineStyle {
                    italic: true,
                    ..style
                },
                job,
                plain_text,
                run_index,
            ),
            SemanticInlineKind::Strong { content } => append_selectable_inline_run(
                ui,
                content,
                report,
                InlineStyle {
                    strong: true,
                    ..style
                },
                job,
                plain_text,
                run_index,
            ),
            SemanticInlineKind::Strikethrough { content } => append_selectable_inline_run(
                ui,
                content,
                report,
                InlineStyle {
                    strikethrough: true,
                    ..style
                },
                job,
                plain_text,
                run_index,
            ),
            SemanticInlineKind::LineBreak { break_kind } => {
                let text = match break_kind {
                    SemanticLineBreakKind::Soft => " ",
                    SemanticLineBreakKind::Hard => "\n",
                };
                append_selectable_inline_text(ui.style(), job, plain_text, text, style, false);
            }
            SemanticInlineKind::Extension { .. } => {
                flush_selectable_inline_run(ui, job, plain_text, run_index);
                report.extension_placeholders += 1;
                ui.push_id(("semantic-inline-extension", inline.id.as_str()), |ui| {
                    add_static_text(
                        ui,
                        "[unsupported inline content]",
                        egui::RichText::new("[unsupported inline content]"),
                    );
                });
            }
            _ => {
                flush_selectable_inline_run(ui, job, plain_text, run_index);
                ui.push_id(("semantic-inline-unsupported", inline.id.as_str()), |ui| {
                    add_static_text(
                        ui,
                        "[unsupported inline content]",
                        egui::RichText::new("[unsupported inline content]"),
                    );
                });
            }
        }
    }
}

fn append_selectable_inline_text(
    text_style: &egui::Style,
    job: &mut egui::text::LayoutJob,
    plain_text: &mut String,
    text: &str,
    style: InlineStyle,
    code: bool,
) {
    let mut rich = egui::RichText::new(text);
    if code {
        rich = rich.monospace();
    }
    if style.strong {
        rich = rich.strong();
    }
    if style.italic {
        rich = rich.italics();
    }
    if style.strikethrough {
        rich = rich.strikethrough();
    }
    rich.append_to(
        job,
        text_style,
        egui::FontSelection::Default,
        egui::Align::Min,
    );
    plain_text.push_str(text);
}

fn flush_selectable_inline_run(
    ui: &mut egui::Ui,
    job: &mut egui::text::LayoutJob,
    plain_text: &mut String,
    run_index: &mut usize,
) {
    if plain_text.is_empty() {
        return;
    }
    let text = std::mem::take(plain_text);
    let job = std::mem::take(job);
    let run_id = *run_index;
    *run_index += 1;
    ui.push_id(("semantic-inline-run", run_id), |ui| {
        let response = ui.add(egui::Label::new(job).wrap().selectable(true));
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), text.as_str())
        });
    });
}

fn add_static_text(ui: &mut egui::Ui, label: &str, rich_text: egui::RichText) {
    let response = ui.add(egui::Label::new(rich_text).selectable(true));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, ui.is_enabled(), label));
}

fn plain_inline_text(
    content: &[SemanticInline],
    report: &mut SemanticContentRenderReport,
) -> String {
    let mut text = String::new();
    for inline in content {
        match &inline.content {
            SemanticInlineKind::Text { text: value } | SemanticInlineKind::Code { text: value } => {
                text.push_str(value)
            }
            SemanticInlineKind::Image { alt, .. } => text.push_str(alt),
            SemanticInlineKind::Link { content, .. } => {
                text.push_str(&plain_inline_text(content, report));
            }
            SemanticInlineKind::Emphasis { content }
            | SemanticInlineKind::Strong { content }
            | SemanticInlineKind::Strikethrough { content } => {
                text.push_str(&plain_inline_text(content, report));
            }
            SemanticInlineKind::LineBreak { break_kind: kind } => text.push_str(match kind {
                SemanticLineBreakKind::Soft => " ",
                SemanticLineBreakKind::Hard => "\n",
            }),
            SemanticInlineKind::Extension { .. } => {
                report.extension_placeholders += 1;
                text.push_str("[unsupported inline content]");
            }
            _ => text.push_str("[unsupported inline content]"),
        }
    }
    text
}
