use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod catalog;
mod tree_helpers;

use catalog::MAX_PREFLIGHT_TARGETS;
pub use catalog::*;
use tree_helpers::find_node;
use tree_helpers::*;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "operation",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Operation {
    SetTabPinned {
        panel: PanelId,
        pinned: bool,
    },
    SetPanelWorkspaceMemberships {
        panel: PanelId,
        tags: BTreeSet<String>,
    },
    ConvertContainer {
        container: NodeId,
        target: ContainerModality,
    },
    SetStackExpanded {
        container: NodeId,
        child: NodeId,
        expanded: bool,
    },
    RaiseLayer {
        container: NodeId,
        child: NodeId,
    },
    LowerLayer {
        container: NodeId,
        child: NodeId,
    },
    SelectLayer {
        container: NodeId,
        child: NodeId,
    },
    TabPanel {
        panel: PanelId,
        target_tabs: NodeId,
        index: usize,
    },
    CenterPanel {
        panel: PanelId,
        target_panel: PanelId,
    },
    /// Move an ordered, unique selection into a tab group in one transaction.
    CenterPanelGroup {
        panels: Vec<PanelId>,
        target_panel: PanelId,
    },
    /// Exchange the panel identities at two active layout leaves atomically.
    SwapPanels {
        first: PanelId,
        second: PanelId,
    },
    RootPanel {
        panel: PanelId,
    },
    SplitPanel {
        panel: PanelId,
        target: NodeId,
        orientation: Orientation,
        before: bool,
        ratio: f64,
    },
    FloatPanel {
        panel: PanelId,
        window: WindowId,
        geometry: Rect,
        monitor: String,
        scale: f64,
    },
    FloatGroup {
        group: NodeId,
        window: WindowId,
        geometry: Rect,
        monitor: String,
        scale: f64,
    },
    ReorderPanel {
        panel: PanelId,
        container: NodeId,
        /// Insertion boundary before the original child at this index; `child_count` appends.
        index: usize,
    },
    ClosePanel {
        panel: PanelId,
    },
    /// Atomically park all supplied panels in the reopenable closed set.
    /// Used for group-close UI so one forbidden member cannot partially close a group.
    ClosePanelGroup {
        panels: Vec<PanelId>,
    },
    ReopenPanel {
        panel: PanelId,
        target_tabs: NodeId,
        index: usize,
    },
    ResizeSplit {
        split: NodeId,
        weights: Vec<f64>,
    },
    SetGroupMinimized {
        group: NodeId,
        minimized: bool,
    },
    AutoHide {
        panel: PanelId,
        edge: DockEdge,
    },
    PinPanel {
        panel: PanelId,
        target_tabs: NodeId,
        index: usize,
    },
    Maximize {
        panel: PanelId,
    },
    RestoreMaximized,
    SelectTab {
        tabs: NodeId,
        index: usize,
    },
    ActivateDocumentGroup {
        well: NodeId,
        index: usize,
    },
    UpdateExtensionPayload {
        container: NodeId,
        payload: String,
    },
    AddPanel {
        descriptor: PanelDescriptor,
        target: Option<NodeId>,
    },
    AddGroup {
        descriptor: PanelDescriptor,
        target: Option<NodeId>,
        orientation: Orientation,
        before: bool,
        ratio: f64,
    },
    UpdateFloatingWindow {
        window: WindowId,
        geometry: Rect,
    },
    SetScratchpad {
        window: WindowId,
        config: Option<ScratchpadConfig>,
    },
    SetPictureInPicture {
        window: WindowId,
        enabled: bool,
    },
    ActivateFloatingWindow {
        window: WindowId,
    },
    RecoverFloatingWindow {
        window: WindowId,
        geometry: Rect,
        monitor_id: String,
        scale: f64,
    },
    DockFloatingWindow {
        window: WindowId,
        target_panel: Option<PanelId>,
    },
    /// Close a floating window and park its panels in the reopenable closed set.
    /// The entire window is rejected atomically if any member is non-closable.
    CloseFloatingWindow {
        window: WindowId,
    },
    ClearLayout,
}

impl Operation {
    /// Stable snake-case operation discriminator used by capability reports
    /// and the internally tagged Serde request representation.
    pub fn id(&self) -> &'static str {
        operation_name(self)
    }
}

pub fn apply_operation(doc: &LayoutDocument, op: Operation) -> DockResult<TransactionResult> {
    match op {
        Operation::SetTabPinned { panel, pinned } => {
            descriptor(doc, &panel)?;
            let mut next = doc.clone();
            if pinned {
                next.pinned_panels.insert(panel);
            } else {
                next.pinned_panels.remove(&panel);
            }
            finish(doc, next, "set-tab-pinned")
        }
        Operation::SetPanelWorkspaceMemberships { panel, tags } => {
            descriptor(doc, &panel)?;
            if tags.len() > 64
                || tags.iter().any(|tag| {
                    tag.is_empty()
                        || tag.len() > 64
                        || !tag.chars().all(|character| {
                            character.is_ascii_alphanumeric() || "_.:-".contains(character)
                        })
                })
            {
                return Err(DockError::new(
                    ErrorCode::SchemaError,
                    "Panel workspace tags are invalid or exceed their bound.",
                    panel.0,
                ));
            }
            let mut next = doc.clone();
            let target = std::sync::Arc::make_mut(&mut next.panels)
                .iter_mut()
                .find(|descriptor| descriptor.id == panel)
                .expect("validated panel descriptor exists");
            target.workspace_memberships = tags;
            finish(doc, next, "set-panel-workspace-memberships")
        }
        Operation::ConvertContainer { container, target } => {
            let node = all_find(doc, &container).ok_or_else(|| {
                DockError::new(ErrorCode::NotFound, "Container not found.", &container.0)
            })?;
            let kind = crate::modality::converted_container(node, &target)?;
            let mut next = doc.clone();
            replace(&mut next, &container, |node| {
                node.kind = kind.clone();
                true
            });
            validate_layout_replacement(doc, &next)?;
            finish(doc, next, "convert-container")
        }
        Operation::SetStackExpanded {
            container,
            child,
            expanded,
        } => {
            let node = all_find(doc, &container).ok_or_else(|| {
                DockError::new(ErrorCode::NotFound, "Stack not found.", &container.0)
            })?;
            let NodeKind::Extension {
                modality,
                payload,
                children,
            } = &node.kind
            else {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Expected stack container.",
                    &container.0,
                ));
            };
            if !is_stack_modality(modality) {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Expected stack modality.",
                    &container.0,
                ));
            }
            let mut config = StackConfiguration::parse(payload, children)?;
            if !children.iter().any(|n| n.id == child) {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Stack child not found.",
                    &child.0,
                ));
            }
            config.selected = Some(child.clone());
            if expanded {
                if !config.multiple {
                    config.expanded.clear();
                }
                config.expanded.insert(child);
            } else {
                config.expanded.remove(&child);
            }
            apply_operation(
                doc,
                Operation::UpdateExtensionPayload {
                    container,
                    payload: config.to_payload()?,
                },
            )
        }
        Operation::RaiseLayer { container, child } => {
            set_layer_state(doc, container, child, LayerAction::Raise)
        }
        Operation::LowerLayer { container, child } => {
            set_layer_state(doc, container, child, LayerAction::Lower)
        }
        Operation::SelectLayer { container, child } => {
            set_layer_state(doc, container, child, LayerAction::Select)
        }
        Operation::TabPanel {
            panel,
            target_tabs,
            index,
        } => {
            let d = descriptor(doc, &panel)?;
            if !d.docking.allow_tab {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Panel policy forbids tab docking.",
                    panel.0,
                ));
            }
            permitted_move(doc, &panel)?;
            let mut next = doc.clone();
            let moving = take_for_move(&mut next, &panel).ok_or_else(|| {
                DockError::new(
                    ErrorCode::NotFound,
                    "Panel could not be detached.",
                    panel.0.clone(),
                )
            })?;
            let ok = insert_at(&mut next, &target_tabs, moving, |n, x| {
                if let NodeKind::Tabs {
                    items,
                    active_index,
                    ..
                } = &mut n.kind
                {
                    if index > items.len() {
                        false
                    } else {
                        items.insert(index, x);
                        *active_index = index;
                        true
                    }
                } else {
                    false
                }
            });
            if !ok {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Target tab group was not found after detaching the panel.",
                    target_tabs.0,
                ));
            }
            finish(doc, next, "dock-as-tab")
        }
        Operation::CenterPanel {
            panel,
            target_panel,
        } => {
            if panel == target_panel {
                return Err(DockError::new(
                    ErrorCode::Conflict,
                    "A panel cannot be docked as a tab of itself.",
                    panel.0,
                ));
            }
            if !descriptor(doc, &panel)?.docking.allow_tab {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Panel policy forbids tab docking.",
                    panel.0,
                ));
            }
            let target_leaf_id = find_panel_leaf_in_document(doc, &target_panel)
                .map(|node| node.id.clone())
                .ok_or_else(|| {
                    DockError::new(
                        ErrorCode::NotFound,
                        "Target panel is not active in the primary layout.",
                        target_panel.0.clone(),
                    )
                })?;
            permitted_move(doc, &panel)?;
            let mut next = doc.clone();
            let moving = take_for_move(&mut next, &panel).ok_or_else(|| {
                DockError::new(
                    ErrorCode::NotFound,
                    "Panel could not be detached.",
                    panel.0.clone(),
                )
            })?;
            if let Some((tabs_id, _)) = find_tab_member_in_document(&next, &target_panel) {
                let mut inserted = false;
                replace(&mut next, &tabs_id, |node| {
                    if let NodeKind::Tabs {
                        items,
                        active_index,
                        ..
                    } = &mut node.kind
                        && let Some(at) = items.iter().position(|child| matches!(&child.kind, NodeKind::Panel { panel: id } if id == &target_panel)) {
                            items.insert(at + 1, moving.clone()); *active_index = at + 1; inserted = true; return true;
                        }
                    false
                });
                if inserted {
                    return finish(doc, next, "center-panel");
                }
            }
            let target = all_find(&next, &target_leaf_id)
                .map(|node| std::sync::Arc::new(node.clone()))
                .ok_or_else(|| {
                    DockError::new(
                        ErrorCode::NotFound,
                        "Target disappeared during center docking.",
                        target_panel.0.clone(),
                    )
                })?;
            let wrapper = Node::tabs(
                format!("center-tabs-{}-{}", doc.revision + 1, target_panel.0),
                vec![target, moving],
                1,
            );
            if !replace(&mut next, &target_leaf_id, |node| {
                *node = (*wrapper).clone();
                true
            }) {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Target disappeared during center docking.",
                    target_panel.0,
                ));
            }
            finish(doc, next, "center-panel")
        }
        Operation::CenterPanelGroup {
            panels,
            target_panel,
        } => {
            if panels.is_empty() || panels.len() > MAX_PREFLIGHT_TARGETS - 1 {
                return Err(DockError::new(
                    ErrorCode::ResourceLimit,
                    "A centered panel group must contain between 1 and 1023 panels.",
                    "center_panel_group",
                ));
            }
            let unique: std::collections::BTreeSet<_> = panels.iter().collect();
            if unique.len() != panels.len() {
                return Err(DockError::new(
                    ErrorCode::DuplicateId,
                    "A centered panel group cannot contain duplicate panel IDs.",
                    "center_panel_group",
                ));
            }
            if unique.contains(&target_panel) {
                return Err(DockError::new(
                    ErrorCode::Conflict,
                    "The target panel cannot also be part of the moved selection.",
                    target_panel.0,
                ));
            }
            for panel in &panels {
                if !descriptor(doc, panel)?.docking.allow_tab {
                    return Err(DockError::new(
                        ErrorCode::UnsupportedOperation,
                        "Panel policy forbids tab docking.",
                        panel.0.clone(),
                    ));
                }
                permitted_move(doc, panel)?;
            }
            let target_leaf_id = find_panel_leaf_in_document(doc, &target_panel)
                .map(|node| node.id.clone())
                .ok_or_else(|| {
                    DockError::new(
                        ErrorCode::NotFound,
                        "Target panel is not active in the primary layout.",
                        target_panel.0.clone(),
                    )
                })?;

            let mut next = doc.clone();
            let mut moving = Vec::with_capacity(panels.len());
            for panel in &panels {
                moving.push(take_for_move(&mut next, panel).ok_or_else(|| {
                    DockError::new(
                        ErrorCode::NotFound,
                        "A selected panel could not be detached.",
                        panel.0.clone(),
                    )
                })?);
            }

            if let Some((tabs_id, _)) = find_tab_member_in_document(&next, &target_panel) {
                let mut inserted = false;
                replace(&mut next, &tabs_id, |node| {
                    if let NodeKind::Tabs {
                        items,
                        active_index,
                        ..
                    } = &mut node.kind
                        && let Some(at) = items.iter().position(|child| {
                            matches!(
                                &child.kind,
                                NodeKind::Panel { panel: id } if id == &target_panel
                            )
                        })
                    {
                        let insertion = at + 1;
                        let count = moving.len();
                        for (offset, child) in moving.iter().cloned().enumerate() {
                            items.insert(insertion + offset, child);
                        }
                        *active_index = insertion + count - 1;
                        inserted = true;
                        return true;
                    }
                    false
                });
                if inserted {
                    return finish(doc, next, "center-panel-group");
                }
            }

            let target = all_find(&next, &target_leaf_id)
                .map(|node| std::sync::Arc::new(node.clone()))
                .ok_or_else(|| {
                    DockError::new(
                        ErrorCode::NotFound,
                        "Target disappeared during group center docking.",
                        target_panel.0.clone(),
                    )
                })?;
            let mut children = Vec::with_capacity(moving.len() + 1);
            children.push(target);
            children.extend(moving);
            let active_index = children.len() - 1;
            let wrapper = Node::tabs(
                format!("center-tabs-{}-{}", doc.revision + 1, target_panel.0),
                children,
                active_index,
            );
            if !replace(&mut next, &target_leaf_id, |node| {
                *node = (*wrapper).clone();
                true
            }) {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Target disappeared during group center docking.",
                    target_panel.0,
                ));
            }
            finish(doc, next, "center-panel-group")
        }
        Operation::SwapPanels { first, second } => {
            if first == second {
                return Err(DockError::new(
                    ErrorCode::Conflict,
                    "A panel cannot be swapped with itself.",
                    first.0,
                ));
            }
            for panel in [&first, &second] {
                let descriptor = permitted_move(doc, panel)?;
                if descriptor.reparent != ReparentCapability::Supported {
                    return Err(DockError::new(
                        ErrorCode::UnsupportedOperation,
                        "Panel swap requires fully supported content reparenting.",
                        panel.0.clone(),
                    ));
                }
            }
            let leaf_id = |panel: &PanelId| {
                doc.root
                    .as_ref()
                    .and_then(|root| find_panel_leaf(root, panel))
                    .map(|node| node.id.clone())
                    .or_else(|| {
                        doc.floating_windows.iter().find_map(|window| {
                            find_panel_leaf(&window.root, panel).map(|node| node.id.clone())
                        })
                    })
            };
            let first_leaf = leaf_id(&first).ok_or_else(|| {
                DockError::new(
                    ErrorCode::NotFound,
                    "First panel is not active.",
                    first.0.clone(),
                )
            })?;
            let second_leaf = leaf_id(&second).ok_or_else(|| {
                DockError::new(
                    ErrorCode::NotFound,
                    "Second panel is not active.",
                    second.0.clone(),
                )
            })?;
            let mut next = doc.clone();
            let first_replaced = replace(&mut next, &first_leaf, |node| {
                if let NodeKind::Panel { panel } = &mut node.kind {
                    *panel = second.clone();
                    true
                } else {
                    false
                }
            });
            let second_replaced = replace(&mut next, &second_leaf, |node| {
                if let NodeKind::Panel { panel } = &mut node.kind {
                    *panel = first.clone();
                    true
                } else {
                    false
                }
            });
            if !first_replaced || !second_replaced {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "A panel leaf disappeared during the swap.",
                    format!("{}:{}", first.0, second.0),
                ));
            }
            finish(doc, next, "swap-panels")
        }
        Operation::RootPanel { panel } => {
            if doc.root.is_some() {
                return Err(DockError::new(
                    ErrorCode::Conflict,
                    "Root placement requires an empty host.",
                    panel.0,
                ));
            }
            descriptor(doc, &panel)?;
            permitted_move(doc, &panel)?;
            let mut next = doc.clone();
            next.root = take_for_move(&mut next, &panel);
            finish(doc, next, "dock-as-root")
        }
        Operation::SplitPanel {
            panel,
            target,
            orientation,
            before,
            ratio,
        } => {
            if !ratio.is_finite() || ratio <= 0.0 || ratio >= 1.0 {
                return Err(DockError::new(
                    ErrorCode::ConstraintViolation,
                    "Split ratio must be between zero and one.",
                    target.0,
                ));
            }
            let d = descriptor(doc, &panel)?;
            let edge = match (orientation, before) {
                (Orientation::Horizontal, true) => DockEdge::Left,
                (Orientation::Horizontal, false) => DockEdge::Right,
                (Orientation::Vertical, true) => DockEdge::Top,
                (Orientation::Vertical, false) => DockEdge::Bottom,
            };
            if !edge_allowed(d, edge, true) {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Panel policy forbids requested split edge.",
                    panel.0,
                ));
            }
            permitted_move(doc, &panel)?;
            let collapsed_tab_sibling = all_find(doc, &target).and_then(|node| match &node.kind {
                NodeKind::Tabs { items, .. } if items.len() == 2 => items
                    .iter()
                    .find(|item| !matches!(&item.kind, NodeKind::Panel { panel: p } if p == &panel))
                    .map(|item| item.id.clone()),
                _ => None,
            });
            let mut next = doc.clone();
            let moving = take_for_move(&mut next, &panel).unwrap();
            let effective_target = if all_find(&next, &target).is_some() {
                target.clone()
            } else {
                collapsed_tab_sibling.unwrap_or_else(|| target.clone())
            };
            let id = NodeId(format!("split-{}", doc.revision + 1));
            let ok = insert_at(&mut next, &effective_target, moving, |n, x| {
                let old = std::sync::Arc::new(n.clone());
                let (children, weights) = if before {
                    (vec![x, old], vec![ratio, 1.0 - ratio])
                } else {
                    (vec![old, x], vec![1.0 - ratio, ratio])
                };
                *n = (*Node::split(id.clone(), orientation, children, weights)).clone();
                true
            });
            if !ok {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Split target was not found.",
                    target.0,
                ));
            }
            finish(doc, next, "split-panel")
        }
        Operation::FloatPanel {
            panel,
            window,
            geometry,
            monitor,
            scale,
        } => {
            let d = descriptor(doc, &panel)?;
            if !d.docking.allow_float {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Panel policy forbids floating.",
                    panel.0,
                ));
            }
            if window.is_empty() {
                return Err(DockError::new(
                    ErrorCode::InvalidId,
                    "Window ID cannot be empty.",
                    "float",
                ));
            }
            if doc.floating_windows.iter().any(|w| w.id == window) {
                return Err(DockError::new(
                    ErrorCode::DuplicateId,
                    "Floating window already exists.",
                    window.0,
                ));
            }
            permitted_move(doc, &panel)?;
            let mut next = doc.clone();
            if next.maximized_panel.as_ref() == Some(&panel) {
                next.maximized_panel = None;
            }
            let root = take_for_move(&mut next, &panel).unwrap();
            let z = next.floating_windows.len() as i32;
            next.floating_windows.push(FloatingWindow {
                id: window,
                geometry,
                monitor_id: monitor,
                scale,
                z_order_hint: z,
                picture_in_picture: false,
                scratchpad: None,
                root,
            });
            finish(doc, next, "float-panel")
        }
        Operation::FloatGroup {
            group,
            window,
            geometry,
            monitor,
            scale,
        } => {
            let group_node = all_find(doc, &group).ok_or_else(|| {
                DockError::new(
                    ErrorCode::NotFound,
                    "Dock group was not found.",
                    group.0.clone(),
                )
            })?;
            if !matches!(&group_node.kind, NodeKind::Tabs { .. }) {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Only a tab group can be floated as a group.",
                    group.0,
                ));
            }
            if window.is_empty() {
                return Err(DockError::new(
                    ErrorCode::InvalidId,
                    "Window ID cannot be empty.",
                    "float-group",
                ));
            }
            if doc.floating_windows.iter().any(|entry| entry.id == window) {
                return Err(DockError::new(
                    ErrorCode::DuplicateId,
                    "Floating window already exists.",
                    window.0,
                ));
            }
            let mut panels = Vec::new();
            collect_node_panels(group_node, &mut panels);
            if panels.is_empty() {
                return Err(DockError::new(
                    ErrorCode::ConstraintViolation,
                    "Dock group contains no panels.",
                    group.0,
                ));
            }
            for panel in &panels {
                let descriptor = permitted_move(doc, panel)?;
                if !descriptor.docking.allow_float {
                    return Err(DockError::new(
                        ErrorCode::UnsupportedOperation,
                        "Panel policy forbids floating.",
                        panel.0.clone(),
                    ));
                }
            }
            let root = std::sync::Arc::new(group_node.clone());
            let mut next = doc.clone();
            for panel in &panels {
                take_panel(&mut next, panel).ok_or_else(|| {
                    DockError::new(
                        ErrorCode::NotFound,
                        "Panel disappeared while floating group.",
                        panel.0.clone(),
                    )
                })?;
                if next.maximized_panel.as_ref() == Some(panel) {
                    next.maximized_panel = None;
                }
            }
            let z = next
                .floating_windows
                .iter()
                .map(|entry| entry.z_order_hint)
                .max()
                .unwrap_or(-1)
                .saturating_add(1);
            next.floating_windows.push(FloatingWindow {
                id: window,
                geometry,
                monitor_id: monitor,
                scale,
                z_order_hint: z,
                picture_in_picture: false,
                scratchpad: None,
                root,
            });
            finish(doc, next, "float-group")
        }
        Operation::ReorderPanel {
            panel,
            container,
            index,
        } => {
            let d = descriptor(doc, &panel)?;
            let n = all_find(doc, &container).ok_or_else(|| {
                DockError::new(
                    ErrorCode::NotFound,
                    "Container not found.",
                    container.0.clone(),
                )
            })?;
            let count = match &n.kind {
                NodeKind::Tabs { items, .. } => items.len(),
                NodeKind::Split { children, .. } => children.len(),
                _ => {
                    return Err(DockError::new(
                        ErrorCode::NotFound,
                        "Target must be tabs or split.",
                        container.0,
                    ));
                }
            };
            if index > count {
                return Err(DockError::new(
                    ErrorCode::ConstraintViolation,
                    "Reorder insertion boundary outside container.",
                    index.to_string(),
                ));
            }
            if matches!(n.kind, NodeKind::Tabs { .. }) && !d.docking.allow_tab
                || matches!(n.kind, NodeKind::Split { .. }) && !d.docking.allow_split
            {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Panel policy forbids reorder.",
                    panel.0,
                ));
            }
            let mut next = doc.clone();
            let mut ok = false;
            replace(&mut next, &container, |n| {
                let list = match &mut n.kind {
                    NodeKind::Tabs { items, .. } => items,
                    NodeKind::Split { children, .. } => children,
                    _ => return false,
                };
                let from = list
                    .iter()
                    .position(|c| matches!(&c.kind,NodeKind::Panel{panel:p} if p==&panel));
                if let Some(from) = from {
                    let item = list.remove(from);
                    let dst = if index > from { index - 1 } else { index };
                    list.insert(dst, item);
                    if let NodeKind::Tabs { active_index, .. } = &mut n.kind {
                        *active_index = dst
                    }
                    ok = true
                }
                true
            });
            if !ok {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Panel must be a direct child of reorder target.",
                    panel.0,
                ));
            }
            finish(doc, next, "reorder-panel")
        }
        Operation::ClosePanel { panel } => {
            let d = descriptor(doc, &panel)?;
            if d.close_policy == ClosePolicy::Forbidden {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Panel cannot be closed.",
                    panel.0,
                ));
            }
            let mut next = doc.clone();
            if take_panel(&mut next, &panel).is_none() {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Panel is not open.",
                    panel.0,
                ));
            }
            if next.maximized_panel.as_ref() == Some(&panel) {
                next.maximized_panel = None;
            }
            next.auto_hide_panels.retain(|x| x.panel != panel);
            if !next.closed_panels.contains(&panel) {
                next.closed_panels.push(panel.clone())
            }
            finish(doc, next, "close-panel")
        }
        Operation::ClosePanelGroup { panels } => {
            if panels.is_empty() {
                return Err(DockError::new(
                    ErrorCode::InvalidLayout,
                    "Cannot close an empty panel group.",
                    "panels",
                ));
            }
            let unique: std::collections::BTreeSet<_> = panels.iter().collect();
            if unique.len() != panels.len() {
                return Err(DockError::new(
                    ErrorCode::InvalidLayout,
                    "Panel group contains duplicate panel identifiers.",
                    "panels",
                ));
            }
            for panel in &panels {
                if descriptor(doc, panel)?.close_policy == ClosePolicy::Forbidden {
                    return Err(DockError::new(
                        ErrorCode::UnsupportedOperation,
                        "Panel group contains a panel that cannot be closed.",
                        panel.0.clone(),
                    ));
                }
            }
            let mut next = doc.clone();
            for panel in panels {
                if take_panel(&mut next, &panel).is_none() {
                    return Err(DockError::new(
                        ErrorCode::NotFound,
                        "Panel group contains a panel that is not open.",
                        panel.0.clone(),
                    ));
                }
                if next.maximized_panel.as_ref() == Some(&panel) {
                    next.maximized_panel = None;
                }
                next.auto_hide_panels.retain(|entry| entry.panel != panel);
                if !next.closed_panels.contains(&panel) {
                    next.closed_panels.push(panel);
                }
            }
            finish(doc, next, "close-panel-group")
        }
        Operation::ReopenPanel {
            panel,
            target_tabs,
            index,
        } => {
            if !doc.closed_panels.contains(&panel) {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Panel is not closed.",
                    panel.0,
                ));
            }
            let mut next = doc.clone();
            next.closed_panels.retain(|p| p != &panel);
            let node = Node::panel(
                format!("reopen-{}-{}", next.revision + 1, panel.0),
                panel.clone(),
            );
            if next.root.is_none() && (target_tabs.is_empty() || target_tabs.0 == "root") {
                next.root = Some(node);
                return finish(doc, next, "reopen-panel");
            }
            let tab_group_id = format!("reopen-tabs-{}-{}", next.revision + 1, panel.0);
            let ok = insert_at(&mut next, &target_tabs, node, |n, x| match &mut n.kind {
                NodeKind::Tabs {
                    items,
                    active_index,
                    ..
                } => {
                    if index > items.len() {
                        false
                    } else {
                        items.insert(index, x);
                        *active_index = index;
                        true
                    }
                }
                NodeKind::Panel { .. } => {
                    if index > 1 {
                        false
                    } else {
                        let existing = std::sync::Arc::new(n.clone());
                        let items = if index == 0 {
                            vec![x, existing]
                        } else {
                            vec![existing, x]
                        };
                        *n = (*Node::tabs(tab_group_id.clone(), items, index)).clone();
                        true
                    }
                }
                _ => false,
            });
            if !ok {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Reopen target tabs not found.",
                    target_tabs.0,
                ));
            }
            finish(doc, next, "reopen-panel")
        }
        Operation::ResizeSplit { split, weights } => {
            let mut next = doc.clone();
            let mut valid = false;
            let ok = replace(&mut next, &split, |n| {
                if let NodeKind::Split {
                    weights: current, ..
                } = &mut n.kind
                {
                    if weights.len() != current.len() {
                        return false;
                    }
                    *current = weights.clone();
                    valid = true;
                    true
                } else {
                    false
                }
            });
            if !ok || !valid {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Split node not found or invalid weights.",
                    split.0,
                ));
            }
            finish(doc, next, "resize-split")
        }
        Operation::SetGroupMinimized { group, minimized } => {
            let mut next = doc.clone();
            let updated = replace(&mut next, &group, |node| {
                if let NodeKind::Tabs {
                    minimized: current, ..
                } = &mut node.kind
                {
                    *current = minimized;
                    true
                } else {
                    false
                }
            });
            if !updated {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Tab group not found.",
                    group.0,
                ));
            }
            finish(doc, next, "set-group-minimized")
        }
        Operation::AutoHide { panel, edge } => {
            let d = descriptor(doc, &panel)?;
            if !edge_allowed(d, edge, false) {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Panel policy forbids auto-hide edge.",
                    panel.0,
                ));
            }
            if !live(doc, &panel) {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Only a docked panel may be auto-hidden.",
                    panel.0,
                ));
            }
            let mut next = doc.clone();
            if next.maximized_panel.as_ref() == Some(&panel) {
                next.maximized_panel = None;
            }
            take_panel(&mut next, &panel);
            next.auto_hide_panels.push(AutoHidePanel {
                panel: panel.clone(),
                edge,
            });
            finish(doc, next, "auto-hide")
        }
        Operation::PinPanel {
            panel,
            target_tabs,
            index,
        } => {
            let d = descriptor(doc, &panel)?;
            if !d.docking.allow_tab {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Panel policy forbids tab docking.",
                    panel.0,
                ));
            }
            if !doc.auto_hide_panels.iter().any(|x| x.panel == panel) {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Panel is not auto-hidden.",
                    panel.0,
                ));
            }
            let target = find_node(
                doc.root.as_ref().ok_or_else(|| {
                    DockError::new(
                        ErrorCode::NotFound,
                        "Pin target not found.",
                        target_tabs.0.clone(),
                    )
                })?,
                &target_tabs,
            )
            .ok_or_else(|| {
                DockError::new(
                    ErrorCode::NotFound,
                    "Pin target not found.",
                    target_tabs.0.clone(),
                )
            })?;
            if matches!(target.kind, NodeKind::Tabs { .. }) {
                return apply_operation(
                    doc,
                    Operation::TabPanel {
                        panel,
                        target_tabs,
                        index,
                    },
                );
            }
            if doc.root.as_ref().is_none_or(|r| r.id != target.id) {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Pin target must be tabs or primary root.",
                    target_tabs.0,
                ));
            }
            if index > 1 {
                return Err(DockError::new(
                    ErrorCode::ConstraintViolation,
                    "Root pin index must be zero or one.",
                    index.to_string(),
                ));
            }
            let mut next = doc.clone();
            let moved = take_for_move(&mut next, &panel).unwrap();
            let old = next.root.take().unwrap();
            let items = if index == 0 {
                vec![moved, old]
            } else {
                vec![old, moved]
            };
            next.root = Some(Node::tabs(format!("pin-tabs-{}", panel.0), items, index));
            finish(doc, next, "pin-panel")
        }
        Operation::Maximize { panel } => {
            if !live(doc, &panel) {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Only an open panel can be maximized.",
                    panel.0,
                ));
            }
            let mut next = doc.clone();
            next.maximized_panel = Some(panel);
            finish(doc, next, "maximize")
        }
        Operation::RestoreMaximized => {
            let mut next = doc.clone();
            next.maximized_panel = None;
            finish(doc, next, "restore-maximized")
        }
        Operation::SelectTab { tabs, index } => {
            let n = all_find(doc, &tabs).ok_or_else(|| {
                DockError::new(ErrorCode::NotFound, "Tab group not found.", tabs.0.clone())
            })?;
            let count = if let NodeKind::Tabs { items, .. } = &n.kind {
                items.len()
            } else {
                0
            };
            if index >= count {
                return Err(DockError::new(
                    ErrorCode::ConstraintViolation,
                    "Tab index out of range.",
                    index.to_string(),
                ));
            }
            let mut next = doc.clone();
            let ok = replace(&mut next, &tabs, |n| {
                if let NodeKind::Tabs { active_index, .. } = &mut n.kind {
                    *active_index = index;
                    true
                } else {
                    false
                }
            });
            if !ok {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Tab group not found.",
                    tabs.0,
                ));
            }
            finish(doc, next, "select-tab")
        }
        Operation::ActivateDocumentGroup { well, index } => {
            let n = all_find(doc, &well).ok_or_else(|| {
                DockError::new(
                    ErrorCode::NotFound,
                    "Document well not found.",
                    well.0.clone(),
                )
            })?;
            let count = if let NodeKind::DocumentWell { groups, .. } = &n.kind {
                groups.len()
            } else {
                0
            };
            if index >= count {
                return Err(DockError::new(
                    ErrorCode::ConstraintViolation,
                    "Document group index out of range.",
                    index.to_string(),
                ));
            }
            let mut next = doc.clone();
            let ok = replace(&mut next, &well, |n| {
                if let NodeKind::DocumentWell { active_group, .. } = &mut n.kind {
                    *active_group = index;
                    true
                } else {
                    false
                }
            });
            if !ok {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Document well not found.",
                    well.0,
                ));
            }
            finish(doc, next, "activate-document-group")
        }
        Operation::UpdateExtensionPayload { container, payload } => {
            let mut next = doc.clone();
            let ok = replace(&mut next, &container, |node| {
                if let NodeKind::Extension {
                    payload: current, ..
                } = &mut node.kind
                {
                    *current = payload.clone();
                    true
                } else {
                    false
                }
            });
            if !ok {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Extension container was not found.",
                    container.0,
                ));
            }
            finish(doc, next, "update-extension-payload")
        }
        Operation::AddPanel { descriptor, target } => {
            if descriptor.id.is_empty() {
                return Err(DockError::new(
                    ErrorCode::InvalidId,
                    "Panel descriptor ID cannot be empty.",
                    "add-panel",
                ));
            }
            if doc.descriptor(&descriptor.id).is_some() {
                return Err(DockError::new(
                    ErrorCode::DuplicateId,
                    "Panel descriptor already exists.",
                    descriptor.id.0,
                ));
            }
            if !descriptor.docking.allow_tab && doc.root.is_some() {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Panel policy forbids tab docking.",
                    descriptor.id.0,
                ));
            }
            let panel = descriptor.id.clone();
            let mut next = doc.clone();
            std::sync::Arc::make_mut(&mut next.panels).push(descriptor);
            let panel_node = Node::panel(
                format!("panel-node-{}-{}", doc.revision + 1, panel.0),
                panel.clone(),
            );
            if next.root.is_none() && target.is_none() {
                next.root = Some(panel_node);
                return finish(doc, next, "add-panel");
            }
            let target_id = target
                .or_else(|| next.root.as_deref().and_then(first_dock_target))
                .ok_or_else(|| {
                    DockError::new(
                        ErrorCode::NotFound,
                        "No dockable target group found for new panel.",
                        panel.0.clone(),
                    )
                })?;
            let tab_group_id = format!("tabs-{}-{}", doc.revision + 1, panel.0);
            let ok = insert_at(&mut next, &target_id, panel_node, |n, x| {
                match &mut n.kind {
                    NodeKind::Tabs {
                        items,
                        active_index,
                        ..
                    } => {
                        items.push(x);
                        *active_index = items.len() - 1;
                        true
                    }
                    NodeKind::Panel { .. } => {
                        let existing = std::sync::Arc::new(n.clone());
                        *n = (*Node::tabs(tab_group_id.clone(), vec![existing, x], 1)).clone();
                        true
                    }
                    _ => false,
                }
            });
            if !ok {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Target group was not found for new panel.",
                    target_id.0,
                ));
            }
            finish(doc, next, "add-panel")
        }
        Operation::AddGroup {
            descriptor,
            target,
            orientation,
            before,
            ratio,
        } => {
            if descriptor.id.is_empty() {
                return Err(DockError::new(
                    ErrorCode::InvalidId,
                    "Panel descriptor ID cannot be empty.",
                    "add-group",
                ));
            }
            if doc.descriptor(&descriptor.id).is_some() {
                return Err(DockError::new(
                    ErrorCode::DuplicateId,
                    "Panel descriptor already exists.",
                    descriptor.id.0,
                ));
            }
            if !ratio.is_finite() || ratio <= 0.0 || ratio >= 1.0 {
                return Err(DockError::new(
                    ErrorCode::ConstraintViolation,
                    "Split ratio must be between zero and one.",
                    descriptor.id.0,
                ));
            }
            let edge = match (orientation, before) {
                (Orientation::Horizontal, true) => DockEdge::Left,
                (Orientation::Horizontal, false) => DockEdge::Right,
                (Orientation::Vertical, true) => DockEdge::Top,
                (Orientation::Vertical, false) => DockEdge::Bottom,
            };
            if !edge_allowed(&descriptor, edge, true) {
                return Err(DockError::new(
                    ErrorCode::UnsupportedOperation,
                    "Panel policy forbids requested split edge.",
                    descriptor.id.0,
                ));
            }
            let panel = descriptor.id.clone();
            let mut next = doc.clone();
            std::sync::Arc::make_mut(&mut next.panels).push(descriptor);
            let panel_node = Node::panel(
                format!("panel-node-{}-{}", doc.revision + 1, panel.0),
                panel.clone(),
            );
            if next.root.is_none() && target.is_none() {
                next.root = Some(panel_node);
                return finish(doc, next, "add-group");
            }
            let target_id = target
                .or_else(|| next.root.as_ref().map(|r| r.id.clone()))
                .ok_or_else(|| {
                    DockError::new(
                        ErrorCode::NotFound,
                        "Split target was not found.",
                        panel.0.clone(),
                    )
                })?;
            let split_id = NodeId(format!("split-{}-{}", doc.revision + 1, panel.0));
            let ok = insert_at(&mut next, &target_id, panel_node, |n, x| {
                let old = std::sync::Arc::new(n.clone());
                let (children, weights) = if before {
                    (vec![x, old], vec![ratio, 1.0 - ratio])
                } else {
                    (vec![old, x], vec![1.0 - ratio, ratio])
                };
                *n = (*Node::split(split_id.clone(), orientation, children, weights)).clone();
                true
            });
            if !ok {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Split target was not found.",
                    target_id.0,
                ));
            }
            finish(doc, next, "add-group")
        }
        Operation::UpdateFloatingWindow { window, geometry } => {
            if geometry.width <= 0 || geometry.height <= 0 {
                return Err(DockError::new(
                    ErrorCode::ConstraintViolation,
                    "Floating window width and height must be positive.",
                    window.0,
                ));
            }
            let mut next = doc.clone();
            let Some(entry) = next.floating_windows.iter_mut().find(|w| w.id == window) else {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Floating window was not found.",
                    window.0,
                ));
            };
            entry.geometry = geometry;
            promote_window(&mut next.floating_windows, &window)?;
            finish(doc, next, "update-floating-window")
        }
        Operation::SetScratchpad { window, config } => {
            let mut next = doc.clone();
            let Some(entry) = next
                .floating_windows
                .iter_mut()
                .find(|entry| entry.id == window)
            else {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Scratchpad target floating window was not found.",
                    window.0,
                ));
            };
            let becoming_visible = config.as_ref().is_some_and(|config| {
                config.visible
                    && entry
                        .scratchpad
                        .as_ref()
                        .is_none_or(|previous| !previous.visible)
            });
            if becoming_visible
                && let Some(position) = config.as_ref().and_then(|config| config.summon_position)
            {
                entry.geometry.x = position.x;
                entry.geometry.y = position.y;
            }
            entry.scratchpad = config;
            if becoming_visible {
                promote_window(&mut next.floating_windows, &window)?;
            }
            finish(doc, next, "set-scratchpad")
        }
        Operation::SetPictureInPicture { window, enabled } => {
            let mut next = doc.clone();
            let Some(entry) = next
                .floating_windows
                .iter_mut()
                .find(|entry| entry.id == window)
            else {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Floating window was not found.",
                    window.0,
                ));
            };
            if enabled {
                let bounds = entry.geometry;
                let aspect = bounds.width as f64 / bounds.height.max(1) as f64;
                if !matches!(&entry.root.kind, NodeKind::Panel { .. })
                    || !(120..=1600).contains(&bounds.width)
                    || !(68..=1200).contains(&bounds.height)
                    || !(0.4..=3.0).contains(&aspect)
                {
                    return Err(DockError::new(
                        ErrorCode::ConstraintViolation,
                        "Picture-in-picture requires one panel and bounded geometry.",
                        window.0,
                    ));
                }
            }
            entry.picture_in_picture = enabled;
            finish(doc, next, "set-picture-in-picture")
        }
        Operation::ActivateFloatingWindow { window } => {
            let mut next = doc.clone();
            promote_window(&mut next.floating_windows, &window)?;
            finish(doc, next, "activate-floating-window")
        }
        Operation::RecoverFloatingWindow {
            window,
            geometry,
            monitor_id,
            scale,
        } => {
            if geometry.width <= 0
                || geometry.height <= 0
                || monitor_id.trim().is_empty()
                || !scale.is_finite()
                || scale <= 0.0
            {
                return Err(DockError::new(
                    ErrorCode::ConstraintViolation,
                    "Recovered floating-window state is invalid.",
                    window.0,
                ));
            }
            let mut next = doc.clone();
            let Some(entry) = next
                .floating_windows
                .iter_mut()
                .find(|entry| entry.id == window)
            else {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Floating window was not found.",
                    window.0,
                ));
            };
            entry.geometry = geometry;
            entry.monitor_id = monitor_id;
            entry.scale = scale;
            finish(doc, next, "recover-floating-window")
        }
        Operation::DockFloatingWindow {
            window,
            target_panel,
        } => {
            let source = doc
                .floating_windows
                .iter()
                .find(|entry| entry.id == window)
                .ok_or_else(|| {
                    DockError::new(
                        ErrorCode::NotFound,
                        "Floating window was not found.",
                        window.0.clone(),
                    )
                })?;
            let source_root = source.root.clone();
            let mut panels = Vec::new();
            collect_node_panels(&source_root, &mut panels);
            if panels.is_empty() {
                return Err(DockError::new(
                    ErrorCode::InvalidLayout,
                    "Floating window has no dockable panels.",
                    window.0,
                ));
            }
            let mut root_panels = Vec::new();
            if let Some(root) = &doc.root {
                collect_node_panels(root, &mut root_panels);
            }
            let target = target_panel.or_else(|| root_panels.first().cloned());
            if let Some(target_id) = &target
                && !root_panels.contains(target_id)
            {
                return Err(DockError::new(
                    ErrorCode::NotFound,
                    "Dock target must be an active panel in the main root.",
                    target_id.0.clone(),
                ));
            }
            for panel in &panels {
                let descriptor = permitted_move(doc, panel)?;
                if !descriptor.docking.allow_tab {
                    return Err(DockError::new(
                        ErrorCode::UnsupportedOperation,
                        "Panel policy forbids tab docking.",
                        panel.0.clone(),
                    ));
                }
            }
            let mut next = doc.clone();
            if let Some(target_panel) = target {
                let target_leaf_id = next
                    .root
                    .as_ref()
                    .and_then(|root| find_panel_leaf(root, &target_panel))
                    .map(|node| node.id.clone())
                    .ok_or_else(|| {
                        DockError::new(
                            ErrorCode::NotFound,
                            "Dock target disappeared before group insertion.",
                            target_panel.0.clone(),
                        )
                    })?;
                let insertion = next
                    .root
                    .as_ref()
                    .and_then(|root| find_tab_member(root, &target_panel));
                let mut inserted = false;
                if let Some((tabs_id, index)) = insertion {
                    replace(&mut next, &tabs_id, |node| {
                        if let NodeKind::Tabs {
                            items,
                            active_index,
                            ..
                        } = &mut node.kind
                        {
                            items.insert(index + 1, source_root.clone());
                            *active_index = index + 1;
                            inserted = true;
                            true
                        } else {
                            false
                        }
                    });
                } else if let Some(target) = next
                    .root
                    .as_ref()
                    .and_then(|root| find_node(root, &target_leaf_id))
                    .cloned()
                {
                    let wrapper = Node::tabs(
                        format!("dock-window-tabs-{}-{}", doc.revision + 1, target_panel.0),
                        vec![std::sync::Arc::new(target), source_root.clone()],
                        1,
                    );
                    inserted = replace(&mut next, &target_leaf_id, |node| {
                        *node = (*wrapper).clone();
                        true
                    });
                }
                if !inserted {
                    return Err(DockError::new(
                        ErrorCode::NotFound,
                        "Dock target disappeared during group insertion.",
                        target_panel.0,
                    ));
                }
            } else {
                if next.root.is_some() {
                    return Err(DockError::new(
                        ErrorCode::Conflict,
                        "A floating group requires an empty root when no dock target is provided.",
                        window.0,
                    ));
                }
                next.root = Some(source_root);
            }
            next.floating_windows.retain(|entry| entry.id != window);
            if next.floating_windows.iter().any(|entry| entry.id == window) {
                return Err(DockError::new(
                    ErrorCode::InvalidLayout,
                    "Dock operation did not consume the floating window.",
                    window.0,
                ));
            }
            next.revision = doc.revision;
            finish(doc, next, "dock-floating-window")
        }
        Operation::CloseFloatingWindow { window } => {
            let source = doc
                .floating_windows
                .iter()
                .find(|entry| entry.id == window)
                .ok_or_else(|| {
                    DockError::new(
                        ErrorCode::NotFound,
                        "Floating window was not found.",
                        window.0.clone(),
                    )
                })?;
            let mut panels = Vec::new();
            collect_node_panels(&source.root, &mut panels);
            if panels.is_empty() {
                return Err(DockError::new(
                    ErrorCode::InvalidLayout,
                    "Floating window has no closable panels.",
                    window.0,
                ));
            }
            for panel in &panels {
                let descriptor = descriptor(doc, panel)?;
                if descriptor.close_policy == ClosePolicy::Forbidden {
                    return Err(DockError::new(
                        ErrorCode::UnsupportedOperation,
                        "Floating window contains a panel that cannot be closed.",
                        panel.0.clone(),
                    ));
                }
            }
            let mut next = doc.clone();
            next.floating_windows.retain(|entry| entry.id != window);
            for panel in panels {
                if next.maximized_panel.as_ref() == Some(&panel) {
                    next.maximized_panel = None;
                }
                next.auto_hide_panels.retain(|entry| entry.panel != panel);
                if !next.closed_panels.contains(&panel) {
                    next.closed_panels.push(panel);
                }
            }
            finish(doc, next, "close-floating-window")
        }
        Operation::ClearLayout => {
            let mut open_panels = Vec::new();
            if let Some(root) = &doc.root {
                collect_node_panels(root, &mut open_panels);
            }
            for window in &doc.floating_windows {
                collect_node_panels(&window.root, &mut open_panels);
            }
            for drawer in &doc.auto_hide_panels {
                if !open_panels.contains(&drawer.panel) {
                    open_panels.push(drawer.panel.clone());
                }
            }
            for panel in &open_panels {
                if descriptor(doc, panel)?.close_policy == ClosePolicy::Forbidden {
                    return Err(DockError::new(
                        ErrorCode::UnsupportedOperation,
                        "Cannot clear layout while a non-closable panel is active.",
                        panel.0.clone(),
                    ));
                }
            }
            let mut next = doc.clone();
            next.root = None;
            next.floating_windows.clear();
            next.auto_hide_panels.clear();
            next.maximized_panel = None;
            for panel in open_panels {
                if !next.closed_panels.contains(&panel) {
                    next.closed_panels.push(panel);
                }
            }
            finish(doc, next, "clear-layout")
        }
    }
}
