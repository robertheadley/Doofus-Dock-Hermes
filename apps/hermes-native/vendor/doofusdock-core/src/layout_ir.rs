//! Toolkit-independent Layout Intermediate Representation (`LayoutIR`) lowering
//! into canonical `LayoutDocument` and `Operation` deltas (P12-03..P12-10).

use crate::{
    DockError, DockResult, ErrorCode, LayoutDocument, LayoutId, Node, NodeId, NodePtr, Operation,
    Orientation, PanelDescriptor, PanelId, Rect, Size, WorkspaceId, validate_layout,
};
use doofus_ucm::EvidenceClaim;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const LAYOUT_IR_SCHEMA_VERSION: u32 = 1;

/// Responsive layout contract governing minimum, maximum, collapse threshold, and priority.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResponsivePolicy {
    pub min_width_px: i32,
    pub min_height_px: i32,
    pub max_width_px: i32,
    pub max_height_px: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collapse_below_px: Option<i32>,
    #[serde(default)]
    pub scrollable: bool,
    #[serde(default)]
    pub priority: u8,
}

impl Default for ResponsivePolicy {
    fn default() -> Self {
        Self {
            min_width_px: 80,
            min_height_px: 48,
            max_width_px: 4096,
            max_height_px: 4096,
            collapse_below_px: None,
            scrollable: true,
            priority: 1,
        }
    }
}

/// Canonical container/leaf slot classification in `LayoutIR`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutSlotKind {
    Split,
    Tabs,
    Panel,
    Toolbar,
    Statusbar,
    Header,
    Grid,
    Collection,
    ContentWell,
}

/// Hierarchical node in `LayoutIR`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutNodeSpec {
    pub id: String,
    pub kind: LayoutSlotKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orientation: Option<Orientation>,
    #[serde(default)]
    pub weights: Vec<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic_region_id: Option<String>,
    #[serde(default)]
    pub responsive: ResponsivePolicy,
    #[serde(default)]
    pub children: Vec<LayoutNodeSpec>,
}

/// Deterministic, versioned layout IR lowering to `LayoutDocument`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayoutIr {
    pub schema_version: u32,
    pub layout_id: String,
    pub workspace_title: String,
    pub reference_dimensions: [u32; 2],
    pub root: LayoutNodeSpec,
    #[serde(default)]
    pub source_sha256: String,
    #[serde(default)]
    pub evidence: Vec<EvidenceClaim>,
}

/// Per-panel bounds check at a target viewport size.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutRectCheck {
    pub panel_id: String,
    pub rect: Rect,
    pub meets_min_size: bool,
    pub within_viewport: bool,
}

/// Geometric verification summary across an arbitrary viewport resolution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutGeometryVerification {
    pub viewport: [u32; 2],
    pub passed: bool,
    pub overlap_pairs: Vec<(String, String)>,
    pub out_of_bounds_panels: Vec<String>,
    pub under_min_panels: Vec<String>,
    pub panel_rects: Vec<LayoutRectCheck>,
}

impl LayoutIr {
    /// Validate tree structure, unique IDs, split weights, and responsive contracts.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != LAYOUT_IR_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported LayoutIr schema_version {}; expected {LAYOUT_IR_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.layout_id.trim().is_empty() || self.workspace_title.trim().is_empty() {
            return Err("LayoutIr requires non-empty layout_id and workspace_title.".into());
        }
        if self.reference_dimensions[0] == 0 || self.reference_dimensions[1] == 0 {
            return Err("LayoutIr reference_dimensions must be positive.".into());
        }
        for claim in &self.evidence {
            claim.validate()?;
        }
        let mut node_ids = BTreeSet::new();
        let mut panel_ids = BTreeSet::new();
        validate_node_recursive(&self.root, &mut node_ids, &mut panel_ids)?;
        if panel_ids.is_empty() {
            return Err("LayoutIr must declare at least one leaf panel.".into());
        }
        Ok(())
    }

    /// Deterministically compile `LayoutIr` into a canonical validated `LayoutDocument`.
    pub fn lower_to_layout_document(&self) -> DockResult<LayoutDocument> {
        self.validate()
            .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, self.layout_id.as_str()))?;
        let mut panels = Vec::new();
        let root_node = lower_node(&self.root, &mut panels);

        let mut doc = LayoutDocument::new(
            LayoutId::from(self.layout_id.as_str()),
            WorkspaceId::from(self.layout_id.as_str()),
        );
        doc.panels = Arc::new(panels);
        doc.root = Some(root_node);
        validate_layout(&doc)?;
        Ok(doc)
    }

    /// Evaluate resolved pixel geometry at `(width, height)` for overlap, bounds, and minimums.
    pub fn verify_at_viewport(&self, width: u32, height: u32) -> LayoutGeometryVerification {
        let vp_w = i32::try_from(width).unwrap_or(i32::MAX).max(1);
        let vp_h = i32::try_from(height).unwrap_or(i32::MAX).max(1);
        let mut checks = Vec::new();
        collect_rects(
            &self.root,
            Rect {
                x: 0,
                y: 0,
                width: vp_w,
                height: vp_h,
            },
            vp_w,
            vp_h,
            &mut checks,
        );

        let mut overlap_pairs = Vec::new();
        for (i, a) in checks.iter().enumerate() {
            for b in checks.iter().skip(i + 1) {
                let ox = a.rect.x < b.rect.x + b.rect.width && b.rect.x < a.rect.x + a.rect.width;
                let oy = a.rect.y < b.rect.y + b.rect.height && b.rect.y < a.rect.y + a.rect.height;
                if ox && oy {
                    overlap_pairs.push((a.panel_id.clone(), b.panel_id.clone()));
                }
            }
        }
        let out_of_bounds_panels: Vec<String> = checks
            .iter()
            .filter(|c| !c.within_viewport)
            .map(|c| c.panel_id.clone())
            .collect();
        let under_min_panels: Vec<String> = checks
            .iter()
            .filter(|c| !c.meets_min_size)
            .map(|c| c.panel_id.clone())
            .collect();
        let passed = overlap_pairs.is_empty() && out_of_bounds_panels.is_empty();
        LayoutGeometryVerification {
            viewport: [width, height],
            passed,
            overlap_pairs,
            out_of_bounds_panels,
            under_min_panels,
            panel_rects: checks,
        }
    }

    /// Compute incremental `Operation` updates from `self` to `updated`, keeping unchanged
    /// panel identities undisturbed (`P12-10`).
    pub fn diff_to_operations(&self, updated: &LayoutIr) -> Vec<Operation> {
        let mut ops = Vec::new();
        let old_panels = collect_panel_descriptors(&self.root);
        let new_panels = collect_panel_descriptors(&updated.root);

        for old_id in old_panels.keys() {
            if !new_panels.contains_key(old_id) {
                ops.push(Operation::ClosePanel {
                    panel: PanelId::from(old_id.as_str()),
                });
            }
        }
        for (new_id, desc) in &new_panels {
            if !old_panels.contains_key(new_id) {
                ops.push(Operation::AddPanel {
                    descriptor: desc.clone(),
                    target: None,
                });
            }
        }

        let old_splits = collect_split_weights(&self.root);
        let new_splits = collect_split_weights(&updated.root);
        for (split_id, new_w) in new_splits {
            if let Some(old_w) = old_splits.get(&split_id)
                && old_w.len() == new_w.len()
                && old_w
                    .iter()
                    .zip(new_w.iter())
                    .any(|(a, b)| (a - b).abs() > 1e-4)
            {
                ops.push(Operation::ResizeSplit {
                    split: NodeId::from(split_id.as_str()),
                    weights: new_w,
                });
            }
        }
        ops
    }
}

fn validate_node_recursive(
    node: &LayoutNodeSpec,
    node_ids: &mut BTreeSet<String>,
    panel_ids: &mut BTreeSet<String>,
) -> Result<(), String> {
    if node.id.trim().is_empty() || !node_ids.insert(node.id.clone()) {
        return Err(format!(
            "Invalid or duplicate LayoutNodeSpec id '{}'.",
            node.id
        ));
    }
    let r = &node.responsive;
    if r.min_width_px < 0
        || r.min_height_px < 0
        || r.max_width_px < r.min_width_px
        || r.max_height_px < r.min_height_px
    {
        return Err(format!(
            "Node '{}' has invalid responsive min/max bounds.",
            node.id
        ));
    }
    match node.kind {
        LayoutSlotKind::Split => {
            if node.children.is_empty() {
                return Err(format!("Split node '{}' must have children.", node.id));
            }
            if !node.weights.is_empty() {
                if node.weights.len() != node.children.len() {
                    return Err(format!(
                        "Split node '{}' weights length {} != children len {}.",
                        node.id,
                        node.weights.len(),
                        node.children.len()
                    ));
                }
                if node.weights.iter().any(|w| !w.is_finite() || *w <= 0.0) {
                    return Err(format!(
                        "Split node '{}' weights must be finite positive numbers.",
                        node.id
                    ));
                }
            }
            for ch in &node.children {
                validate_node_recursive(ch, node_ids, panel_ids)?;
            }
        }
        LayoutSlotKind::Tabs => {
            if node.children.is_empty() {
                return Err(format!(
                    "Tabs node '{}' must contain at least one child.",
                    node.id
                ));
            }
            for ch in &node.children {
                validate_node_recursive(ch, node_ids, panel_ids)?;
            }
        }
        _ => {
            if node.children.is_empty() {
                let pid = node.panel_id.as_deref().unwrap_or(&node.id);
                if pid.trim().is_empty() || !panel_ids.insert(pid.to_owned()) {
                    return Err(format!("Invalid or duplicate leaf panel id '{pid}'."));
                }
            } else {
                for ch in &node.children {
                    validate_node_recursive(ch, node_ids, panel_ids)?;
                }
            }
        }
    }
    Ok(())
}

fn build_panel_descriptor(node: &LayoutNodeSpec) -> PanelDescriptor {
    let pid = node.panel_id.as_deref().unwrap_or(&node.id);
    let title = node.title.as_deref().unwrap_or(pid);
    let mut desc = PanelDescriptor::new(pid, title);
    desc.minimum = Size::new(
        node.responsive.min_width_px.max(0),
        node.responsive.min_height_px.max(0),
    );
    desc.maximum = Size::new(
        node.responsive.max_width_px.max(desc.minimum.width),
        node.responsive.max_height_px.max(desc.minimum.height),
    );
    desc.provider_key = format!("compiled.{}", sanitize_role(pid));
    desc.role = sanitize_role(node.semantic_region_id.as_deref().unwrap_or("panel"));
    desc
}

fn lower_node(node: &LayoutNodeSpec, panels: &mut Vec<PanelDescriptor>) -> NodePtr {
    match node.kind {
        LayoutSlotKind::Split => {
            let children: Vec<NodePtr> = node
                .children
                .iter()
                .map(|c| lower_node(c, panels))
                .collect();
            let weights = if node.weights.len() == children.len() {
                node.weights.clone()
            } else {
                vec![1.0 / children.len().max(1) as f64; children.len()]
            };
            Node::split(
                node.id.as_str(),
                node.orientation.unwrap_or(Orientation::Horizontal),
                children,
                weights,
            )
        }
        LayoutSlotKind::Tabs => {
            let items: Vec<NodePtr> = node
                .children
                .iter()
                .map(|c| lower_node(c, panels))
                .collect();
            Node::tabs(node.id.as_str(), items, 0)
        }
        _ if !node.children.is_empty() => {
            let children: Vec<NodePtr> = node
                .children
                .iter()
                .map(|c| lower_node(c, panels))
                .collect();
            let count = children.len().max(1);
            Node::split(
                node.id.as_str(),
                node.orientation.unwrap_or(Orientation::Vertical),
                children,
                vec![1.0 / count as f64; count],
            )
        }
        _ => {
            let desc = build_panel_descriptor(node);
            let pid = desc.id.clone();
            panels.push(desc);
            Node::panel(node.id.as_str(), pid)
        }
    }
}

fn collect_rects(
    node: &LayoutNodeSpec,
    rect: Rect,
    vp_w: i32,
    vp_h: i32,
    out: &mut Vec<LayoutRectCheck>,
) {
    match node.kind {
        LayoutSlotKind::Split => {
            let n = node.children.len();
            if n == 0 {
                return;
            }
            let sum: f64 = if node.weights.len() == n {
                node.weights.iter().sum::<f64>().max(1e-6)
            } else {
                n as f64
            };
            let orient = node.orientation.unwrap_or(Orientation::Horizontal);
            let mut offset = 0i32;
            for (i, ch) in node.children.iter().enumerate() {
                let w_norm = if node.weights.len() == n {
                    node.weights[i] / sum
                } else {
                    1.0 / n as f64
                };
                let ch_rect = match orient {
                    Orientation::Horizontal => {
                        let cw = if i + 1 == n {
                            (rect.width - offset).max(1)
                        } else {
                            ((rect.width as f64 * w_norm).round() as i32).max(1)
                        };
                        let r = Rect {
                            x: rect.x + offset,
                            y: rect.y,
                            width: cw,
                            height: rect.height,
                        };
                        offset += cw;
                        r
                    }
                    Orientation::Vertical => {
                        let ch_h = if i + 1 == n {
                            (rect.height - offset).max(1)
                        } else {
                            ((rect.height as f64 * w_norm).round() as i32).max(1)
                        };
                        let r = Rect {
                            x: rect.x,
                            y: rect.y + offset,
                            width: rect.width,
                            height: ch_h,
                        };
                        offset += ch_h;
                        r
                    }
                };
                collect_rects(ch, ch_rect, vp_w, vp_h, out);
            }
        }
        LayoutSlotKind::Tabs => {
            if let Some(first) = node.children.first() {
                collect_rects(first, rect, vp_w, vp_h, out);
            }
        }
        _ if !node.children.is_empty() => {
            let split_equiv = LayoutNodeSpec {
                kind: LayoutSlotKind::Split,
                orientation: Some(node.orientation.unwrap_or(Orientation::Vertical)),
                weights: vec![1.0; node.children.len()],
                ..node.clone()
            };
            collect_rects(&split_equiv, rect, vp_w, vp_h, out);
        }
        _ => {
            let pid = node.panel_id.as_deref().unwrap_or(&node.id).to_owned();
            let meets_min_size = rect.width >= node.responsive.min_width_px
                && rect.height >= node.responsive.min_height_px;
            let within_viewport = rect.x >= 0
                && rect.y >= 0
                && rect.width > 0
                && rect.height > 0
                && rect.x + rect.width <= vp_w
                && rect.y + rect.height <= vp_h;
            out.push(LayoutRectCheck {
                panel_id: pid,
                rect,
                meets_min_size,
                within_viewport,
            });
        }
    }
}

fn collect_panel_descriptors(node: &LayoutNodeSpec) -> BTreeMap<String, PanelDescriptor> {
    let mut map = BTreeMap::new();
    fn visit(n: &LayoutNodeSpec, out: &mut BTreeMap<String, PanelDescriptor>) {
        if n.children.is_empty() && !matches!(n.kind, LayoutSlotKind::Split | LayoutSlotKind::Tabs)
        {
            let desc = build_panel_descriptor(n);
            out.insert(desc.id.0.clone(), desc);
        } else {
            for c in &n.children {
                visit(c, out);
            }
        }
    }
    visit(node, &mut map);
    map
}

fn collect_split_weights(node: &LayoutNodeSpec) -> BTreeMap<String, Vec<f64>> {
    let mut map = BTreeMap::new();
    fn visit(n: &LayoutNodeSpec, out: &mut BTreeMap<String, Vec<f64>>) {
        if matches!(n.kind, LayoutSlotKind::Split) {
            let weights = if n.weights.len() == n.children.len() {
                n.weights.clone()
            } else {
                vec![1.0 / n.children.len().max(1) as f64; n.children.len()]
            };
            out.insert(n.id.clone(), weights);
        }
        for c in &n.children {
            visit(c, out);
        }
    }
    visit(node, &mut map);
    map
}

fn sanitize_role(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "_.:-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(120)
        .collect();
    if clean.is_empty() {
        "panel".into()
    } else {
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_layout_ir(weights: Vec<f64>) -> LayoutIr {
        LayoutIr {
            schema_version: LAYOUT_IR_SCHEMA_VERSION,
            layout_id: "sample_app".into(),
            workspace_title: "Sample Workspace".into(),
            reference_dimensions: [1280, 800],
            source_sha256: "0".repeat(64),
            evidence: Vec::new(),
            root: LayoutNodeSpec {
                id: "root_split".into(),
                kind: LayoutSlotKind::Split,
                orientation: Some(Orientation::Horizontal),
                weights,
                title: None,
                panel_id: None,
                semantic_region_id: None,
                responsive: ResponsivePolicy::default(),
                children: vec![
                    LayoutNodeSpec {
                        id: "left_panel_node".into(),
                        kind: LayoutSlotKind::Panel,
                        orientation: None,
                        weights: vec![],
                        title: Some("Explorer".into()),
                        panel_id: Some("explorer".into()),
                        semantic_region_id: Some("files".into()),
                        responsive: ResponsivePolicy::default(),
                        children: vec![],
                    },
                    LayoutNodeSpec {
                        id: "right_tabs_node".into(),
                        kind: LayoutSlotKind::Tabs,
                        orientation: None,
                        weights: vec![],
                        title: None,
                        panel_id: None,
                        semantic_region_id: None,
                        responsive: ResponsivePolicy::default(),
                        children: vec![LayoutNodeSpec {
                            id: "center_panel_node".into(),
                            kind: LayoutSlotKind::ContentWell,
                            orientation: None,
                            weights: vec![],
                            title: Some("Console".into()),
                            panel_id: Some("console".into()),
                            semantic_region_id: Some("console".into()),
                            responsive: ResponsivePolicy::default(),
                            children: vec![],
                        }],
                    },
                ],
            },
        }
    }

    #[test]
    fn layout_ir_lowers_verifies_multi_viewport_and_diffs_incrementally() {
        let ir = sample_layout_ir(vec![0.25, 0.75]);
        let doc = ir.lower_to_layout_document().expect("lowers and validates");
        assert_eq!(doc.panels.len(), 2);

        for [w, h] in [[960, 640], [1280, 800], [1920, 1080]] {
            let check = ir.verify_at_viewport(w, h);
            assert!(check.passed, "viewport {w}x{h} failed: {check:?}");
            assert!(check.overlap_pairs.is_empty());
        }

        let updated = sample_layout_ir(vec![0.35, 0.65]);
        let ops = ir.diff_to_operations(&updated);
        assert!(
            ops.iter()
                .any(|op| matches!(op, Operation::ResizeSplit { .. }))
        );
    }
}
