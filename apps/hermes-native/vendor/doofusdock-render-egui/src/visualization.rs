//! Static egui adapter for the shared presentation visualization grammar.
use doofusdock_presentation::{
    Box2, CompiledVisualization, CompiledVisualizationAxis, VisualizationChannel,
    VisualizationDatum, VisualizationPrimitive, VisualizationRecord, VisualizationSpec,
};
use egui::{Align2, Color32, FontId, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};

const PLOT_LEFT_INSET: f32 = 48.0;
const PLOT_TOP_INSET: f32 = 20.0;
const PLOT_RIGHT_INSET: f32 = 12.0;
const PLOT_BOTTOM_INSET: f32 = 38.0;
const MIN_PLOT_SIZE: f32 = 24.0;
const MAX_ACCESSIBLE_TABLE_ROWS: usize = 50;
const MAX_ACCESSIBLE_TABLE_FIELDS: usize = 16;
const MAX_ACCESSIBLE_CELL_BYTES: usize = 128;

/// Compile and paint a static chart using the shared spec and presentation geometry.
/// Data execution, chart interaction, axis labels and export remain host capabilities.
pub fn paint_visualization(
    ui: &mut Ui,
    spec: &VisualizationSpec,
    rows: &[VisualizationRecord],
    desired_size: Vec2,
) -> Result<Response, String> {
    if !desired_size.x.is_finite()
        || !desired_size.y.is_finite()
        || desired_size.x < PLOT_LEFT_INSET + PLOT_RIGHT_INSET + MIN_PLOT_SIZE
        || desired_size.y < PLOT_TOP_INSET + PLOT_BOTTOM_INSET + MIN_PLOT_SIZE
    {
        return Err("Visualization widget must be finite and at least 84 by 82 points.".into());
    }
    let (outer_rect, response) = ui.allocate_exact_size(desired_size, Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, true, &spec.accessibility.summary)
    });
    let plot_rect = Rect::from_min_max(
        outer_rect.min + Vec2::new(PLOT_LEFT_INSET, PLOT_TOP_INSET),
        outer_rect.max - Vec2::new(PLOT_RIGHT_INSET, PLOT_BOTTOM_INSET),
    );
    if plot_rect.width() < MIN_PLOT_SIZE || plot_rect.height() < MIN_PLOT_SIZE {
        return Err("Visualization plot area is too small after layout insets.".into());
    }
    let bounds = Box2 {
        x: f64::from(plot_rect.left()),
        y: f64::from(plot_rect.top()),
        w: f64::from(plot_rect.width()),
        h: f64::from(plot_rect.height()),
    };
    let compiled = spec.compile_cartesian(rows, bounds)?;
    paint_compiled(
        ui,
        outer_rect,
        plot_rect,
        &compiled,
        &spec.accessibility.summary,
    );
    paint_accessible_table(ui, spec, rows);
    Ok(response)
}

fn paint_compiled(
    ui: &Ui,
    outer_rect: Rect,
    plot_rect: Rect,
    compiled: &CompiledVisualization,
    summary: &str,
) {
    let painter = ui.painter().with_clip_rect(plot_rect);
    painter.rect_filled(plot_rect, 0.0, ui.visuals().extreme_bg_color);
    let grid = ui.visuals().widgets.noninteractive.bg_stroke;
    let axis_color = ui.visuals().widgets.noninteractive.fg_stroke.color;
    painter.line_segment(
        [plot_rect.left_bottom(), plot_rect.right_bottom()],
        Stroke::new(1.0, axis_color),
    );
    let labels = ui.painter().with_clip_rect(outer_rect);
    let label_color = ui.visuals().text_color();
    labels.text(
        Pos2::new(outer_rect.center().x, outer_rect.top() + 2.0),
        Align2::CENTER_TOP,
        truncate_utf8(summary, 96),
        FontId::proportional(11.0),
        label_color,
    );
    for axis in &compiled.axes {
        paint_axis_labels(
            &labels,
            axis,
            plot_rect,
            FontId::proportional(10.0),
            label_color,
            grid,
        );
    }
    if let Some(y_axis) = compiled
        .axes
        .iter()
        .find(|axis| axis.channel == VisualizationChannel::Y)
    {
        let axis_title = match &y_axis.unit {
            Some(unit) => format!("{} ({unit})", y_axis.field_id),
            None => y_axis.field_id.clone(),
        };
        labels.text(
            outer_rect.left_top() + Vec2::new(4.0, 2.0),
            Align2::LEFT_TOP,
            axis_title,
            FontId::proportional(10.0),
            label_color,
        );
    }
    if let Some(x_axis) = compiled
        .axes
        .iter()
        .find(|axis| axis.channel == VisualizationChannel::X)
    {
        let axis_title = match &x_axis.unit {
            Some(unit) => format!("{} ({unit})", x_axis.field_id),
            None => x_axis.field_id.clone(),
        };
        labels.text(
            Pos2::new(plot_rect.center().x, outer_rect.bottom() - 12.0),
            Align2::CENTER_BOTTOM,
            axis_title,
            FontId::proportional(10.0),
            label_color,
        );
    }
    painter.line_segment(
        [plot_rect.left_bottom(), plot_rect.left_top()],
        Stroke::new(1.0, axis_color),
    );
    for mark in &compiled.marks {
        let color = layer_color(ui, mark.layer_index);
        match &mark.primitive {
            VisualizationPrimitive::Point { center, radius } => {
                painter.circle_filled(pos(*center), (*radius as f32).clamp(1.0, 20.0), color);
            }
            VisualizationPrimitive::Polyline { points } => {
                let points: Vec<_> = points.iter().copied().map(pos).collect();
                if points.len() >= 2 {
                    painter.add(Shape::line(points, Stroke::new(2.0, color)));
                }
            }
            VisualizationPrimitive::Rect { bounds } => {
                let rect = Rect::from_min_max(
                    Pos2::new(bounds.x as f32, bounds.y as f32),
                    Pos2::new((bounds.x + bounds.w) as f32, (bounds.y + bounds.h) as f32),
                );
                painter.rect_filled(rect, 0.0, color);
            }
            VisualizationPrimitive::Polygon { vertices } => {
                let points: Vec<_> = vertices.iter().copied().map(pos).collect();
                if points.len() >= 3 {
                    painter.add(Shape::closed_line(points, Stroke::new(1.0, color)));
                }
            }
            VisualizationPrimitive::Rule { start, end } => {
                painter.line_segment([pos(*start), pos(*end)], Stroke::new(1.5, color));
            }
        }
    }
}

fn paint_axis_labels(
    painter: &egui::Painter,
    axis: &CompiledVisualizationAxis,
    plot_rect: Rect,
    font: FontId,
    color: Color32,
    grid: Stroke,
) {
    for tick in &axis.ticks {
        let position = tick.position as f32;
        match axis.channel {
            VisualizationChannel::X => {
                painter.line_segment(
                    [
                        Pos2::new(position, plot_rect.top()),
                        Pos2::new(position, plot_rect.bottom()),
                    ],
                    grid,
                );
                painter.text(
                    Pos2::new(position, plot_rect.bottom() + 3.0),
                    Align2::CENTER_TOP,
                    &tick.label,
                    font.clone(),
                    color,
                );
            }
            VisualizationChannel::Y => {
                painter.line_segment(
                    [
                        Pos2::new(plot_rect.left(), position),
                        Pos2::new(plot_rect.right(), position),
                    ],
                    grid,
                );
                painter.text(
                    Pos2::new(plot_rect.left() - 4.0, position),
                    Align2::RIGHT_CENTER,
                    &tick.label,
                    font.clone(),
                    color,
                );
            }
            _ => {}
        }
    }
}

fn paint_accessible_table(ui: &mut Ui, spec: &VisualizationSpec, rows: &[VisualizationRecord]) {
    ui.collapsing("Chart data table", |ui| {
        ui.label(&spec.accessibility.summary);
        let shown = rows.len().min(MAX_ACCESSIBLE_TABLE_ROWS);
        for row in rows.iter().take(shown) {
            let values = spec
                .accessibility
                .data_table_fields
                .iter()
                .take(MAX_ACCESSIBLE_TABLE_FIELDS)
                .map(|field_id| {
                    let value = row
                        .0
                        .get(field_id)
                        .map(display_datum)
                        .map(|text| truncate_utf8(&text, MAX_ACCESSIBLE_CELL_BYTES))
                        .unwrap_or_else(|| "—".to_owned());
                    format!("{field_id}: {value}")
                })
                .collect::<Vec<_>>()
                .join("  |  ");
            ui.label(values);
        }
        if spec.accessibility.data_table_fields.len() > MAX_ACCESSIBLE_TABLE_FIELDS {
            ui.label(format!(
                "Showing {} of {} fields.",
                MAX_ACCESSIBLE_TABLE_FIELDS,
                spec.accessibility.data_table_fields.len()
            ));
        }
        if rows.len() > shown {
            ui.label(format!("Showing {shown} of {} rows.", rows.len()));
        }
    });
}

fn truncate_utf8(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_owned();
    }
    let mut end = max_bytes;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &value[..end])
}

fn display_datum(value: &VisualizationDatum) -> String {
    match value {
        VisualizationDatum::Number(value) => value.to_string(),
        VisualizationDatum::Text(value) => value.clone(),
        VisualizationDatum::Boolean(value) => value.to_string(),
        VisualizationDatum::Geometry(points) => format!("geometry ({} vertices)", points.len()),
        VisualizationDatum::Null => "—".into(),
    }
}

fn layer_color(ui: &Ui, layer_index: usize) -> Color32 {
    const PALETTE: [Color32; 6] = [
        Color32::from_rgb(74, 166, 255),
        Color32::from_rgb(255, 167, 72),
        Color32::from_rgb(86, 205, 157),
        Color32::from_rgb(220, 120, 220),
        Color32::from_rgb(255, 112, 112),
        Color32::from_rgb(225, 210, 94),
    ];
    if layer_index == 0 {
        ui.visuals().selection.bg_fill
    } else {
        PALETTE[(layer_index - 1) % PALETTE.len()]
    }
}

fn pos(point: [f64; 2]) -> Pos2 {
    Pos2::new(point[0] as f32, point[1] as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofusdock_presentation::{
        AggregateOperation, MissingDataPolicy, VISUALIZATION_SPEC_VERSION,
        VisualizationAccessibility, VisualizationChannel, VisualizationCoordinates,
        VisualizationDataSource, VisualizationEncoding, VisualizationField,
        VisualizationInteraction, VisualizationLayer, VisualizationMark, VisualizationProvenance,
        VisualizationScale, VisualizationTransform, VisualizationValueType,
    };
    use std::collections::BTreeMap;

    #[test]
    fn static_line_chart_renders_and_exposes_its_data_table() {
        let mut spec = sample_spec();
        spec.layers[0].transforms.clear();
        let rows = vec![
            sample_row(0.0, 10.0),
            sample_row(1.0, 50.0),
            sample_row(2.0, 90.0),
        ];
        let context = egui::Context::default();
        let mut rendered = false;
        let mut output = context.run_ui(egui::RawInput::default(), &mut |ui: &mut egui::Ui| {
            let response = paint_visualization(ui, &spec, &rows, Vec2::new(300.0, 180.0));
            assert!(response.is_ok());
            rendered = true;
        });
        output.textures_delta.clear();
        assert!(rendered);
        assert!(!output.shapes.is_empty());
    }

    fn sample_spec() -> VisualizationSpec {
        VisualizationSpec {
            schema_version: VISUALIZATION_SPEC_VERSION,
            id: "chart.render-test".into(),
            archetype_id: "viz.temporal".into(),
            source: VisualizationDataSource {
                source_id: "source.rows".into(),
                fields: vec![
                    VisualizationField {
                        id: "time".into(),
                        value_type: VisualizationValueType::Temporal,
                        unit: None,
                    },
                    VisualizationField {
                        id: "value".into(),
                        value_type: VisualizationValueType::Quantitative,
                        unit: None,
                    },
                ],
                max_rows: 10,
            },
            coordinates: VisualizationCoordinates::Cartesian,
            layers: vec![VisualizationLayer {
                id: "line".into(),
                mark: VisualizationMark::Line,
                encodings: vec![
                    VisualizationEncoding {
                        channel: VisualizationChannel::X,
                        field_id: "time".into(),
                        scale: VisualizationScale::Time,
                    },
                    VisualizationEncoding {
                        channel: VisualizationChannel::Y,
                        field_id: "value".into(),
                        scale: VisualizationScale::Linear {
                            domain: Some([0.0, 100.0]),
                            range: None,
                        },
                    },
                ],
                transforms: vec![VisualizationTransform::Aggregate {
                    field_id: "value".into(),
                    operation: AggregateOperation::Mean,
                }],
            }],
            interactions: vec![VisualizationInteraction::KeyboardNavigation],
            missing_data: MissingDataPolicy::SkipRow,
            accessibility: VisualizationAccessibility {
                summary: "Values over time".into(),
                data_table_fields: vec!["time".into(), "value".into()],
            },
            provenance: VisualizationProvenance {
                description: "Renderer test input".into(),
                source_refs: vec!["test.fixture".into()],
            },
        }
    }

    fn sample_row(time: f64, value: f64) -> VisualizationRecord {
        VisualizationRecord(BTreeMap::from([
            ("time".into(), VisualizationDatum::Number(time)),
            ("value".into(), VisualizationDatum::Number(value)),
        ]))
    }
}
