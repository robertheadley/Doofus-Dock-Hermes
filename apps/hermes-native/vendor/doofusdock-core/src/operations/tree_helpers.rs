use super::{Operation, apply_operation};
use crate::*;

pub(super) fn descriptor<'a>(
    doc: &'a LayoutDocument,
    p: &PanelId,
) -> DockResult<&'a PanelDescriptor> {
    doc.descriptor(p).ok_or_else(|| {
        DockError::new(
            ErrorCode::NotFound,
            "Panel descriptor was not registered.",
            p.0.clone(),
        )
    })
}
pub(super) fn edge_allowed(d: &PanelDescriptor, e: DockEdge, split: bool) -> bool {
    (if split {
        d.docking.allow_split
    } else {
        d.docking.allow_auto_hide
    }) && d.docking.allowed_edges.contains(&e)
}
pub(super) fn walk_mut(
    n: &mut NodePtr,
    id: &NodeId,
    f: &mut impl FnMut(&mut Node) -> bool,
) -> bool {
    let node = std::sync::Arc::make_mut(n);
    if &node.id == id {
        return f(node);
    }
    match &mut node.kind {
        NodeKind::Tabs { items, .. } => items.iter_mut().any(|c| walk_mut(c, id, f)),
        NodeKind::DocumentWell { groups, .. } => groups.iter_mut().any(|c| walk_mut(c, id, f)),
        NodeKind::Split { children, .. } | NodeKind::Extension { children, .. } => {
            children.iter_mut().any(|c| walk_mut(c, id, f))
        }
        _ => false,
    }
}
pub(super) fn replace(
    doc: &mut LayoutDocument,
    id: &NodeId,
    mut f: impl FnMut(&mut Node) -> bool,
) -> bool {
    if let Some(n) = doc.root.as_mut()
        && walk_mut(n, id, &mut f)
    {
        return true;
    }
    for w in &mut doc.floating_windows {
        if walk_mut(&mut w.root, id, &mut f) {
            return true;
        }
    }
    false
}
pub(super) fn extract(n: NodePtr, p: &PanelId) -> (Option<NodePtr>, Option<NodePtr>) {
    match &n.kind {
        NodeKind::Panel { panel } if panel == p => (None, Some(n)),
        NodeKind::Tabs {
            active_index,
            items,
            minimized,
        } => {
            let mut kept = Vec::with_capacity(items.len());
            let mut taken = None;
            let mut active = *active_index;
            for (i, child) in items.iter().cloned().enumerate() {
                if taken.is_some() {
                    kept.push(child);
                    continue;
                }
                let (next, got) = extract(child, p);
                if let Some(got) = got {
                    taken = Some(got);
                    if i < active {
                        active -= 1
                    } else if i == active {
                        active = active.min(kept.len())
                    }
                }
                if let Some(next) = next {
                    kept.push(next)
                }
            }
            if taken.is_none() {
                return (Some(n), None);
            }
            if kept.is_empty() {
                (None, taken)
            } else if kept.len() == 1 {
                (kept.pop(), taken)
            } else {
                active = active.min(kept.len() - 1);
                (
                    Some(Node::tabs_with_minimized(
                        n.id.clone(),
                        kept,
                        active,
                        *minimized,
                    )),
                    taken,
                )
            }
        }
        NodeKind::Split {
            orientation,
            weights,
            children,
        } => {
            let mut kept = Vec::with_capacity(children.len());
            let mut ws = Vec::with_capacity(weights.len());
            let mut taken = None;
            for (child, weight) in children.iter().cloned().zip(weights.iter().copied()) {
                if taken.is_some() {
                    kept.push(child);
                    ws.push(weight);
                    continue;
                }
                let (next, got) = extract(child, p);
                if got.is_some() {
                    taken = got
                }
                if let Some(next) = next {
                    kept.push(next);
                    ws.push(weight)
                }
            }
            if taken.is_none() {
                return (Some(n), None);
            }
            if kept.is_empty() {
                (None, taken)
            } else if kept.len() == 1 {
                (kept.pop(), taken)
            } else {
                let total: f64 = ws.iter().sum();
                if total > 0.0 {
                    ws.iter_mut().for_each(|w| *w /= total)
                }
                (
                    Some(Node::split(n.id.clone(), *orientation, kept, ws)),
                    taken,
                )
            }
        }
        NodeKind::DocumentWell {
            active_group,
            groups,
        } => {
            let mut kept = Vec::with_capacity(groups.len());
            let mut active = *active_group;
            let mut taken = None;
            for (i, child) in groups.iter().cloned().enumerate() {
                if taken.is_some() {
                    kept.push(child);
                    continue;
                }
                let (next, got) = extract(child, p);
                if got.is_some() {
                    taken = got
                }
                if let Some(mut next) = next {
                    if !matches!(next.kind, NodeKind::Tabs { .. }) {
                        next = Node::tabs(next.id.clone(), vec![next], 0)
                    }
                    kept.push(next)
                } else if i < active {
                    active -= 1
                }
            }
            if taken.is_none() {
                return (Some(n), None);
            }
            if kept.is_empty() {
                (None, taken)
            } else {
                active = active.min(kept.len() - 1);
                (
                    Some(std::sync::Arc::new(Node {
                        id: n.id.clone(),
                        kind: NodeKind::DocumentWell {
                            active_group: active,
                            groups: kept,
                        },
                    })),
                    taken,
                )
            }
        }
        NodeKind::Extension {
            modality,
            payload,
            children,
        } => {
            let mut kept = Vec::with_capacity(children.len());
            let mut taken = None;
            for child in children.iter().cloned() {
                if taken.is_some() {
                    kept.push(child);
                    continue;
                }
                let (next, got) = extract(child, p);
                if got.is_some() {
                    taken = got
                }
                if let Some(next) = next {
                    kept.push(next)
                }
            }
            if taken.is_none() {
                return (Some(n), None);
            }
            let mut next_payload = payload.clone();
            if is_stack_modality(modality) {
                if kept.is_empty() {
                    return (None, taken);
                }
                if let Ok(mut config) = StackConfiguration::parse(payload, children) {
                    config
                        .expanded
                        .retain(|id| kept.iter().any(|c| &c.id == id));
                    if config
                        .selected
                        .as_ref()
                        .is_some_and(|id| !kept.iter().any(|c| &c.id == id))
                    {
                        config.selected = kept.first().map(|c| c.id.clone());
                    }
                    if let Ok(payload) = config.to_payload() {
                        next_payload = payload;
                    }
                }
            }
            if modality.0 == LAYERED_MODALITY {
                if kept.is_empty() {
                    return (None, taken);
                }
                if let Ok(mut config) = LayeredConfiguration::parse(payload, children) {
                    config
                        .back_to_front
                        .retain(|id| kept.iter().any(|c| &c.id == id));
                    if !kept.iter().any(|child| child.id == config.active)
                        && let Some(top) = config.back_to_front.last()
                    {
                        config.active = top.clone();
                    }
                    if let Ok(payload) = config.to_payload() {
                        next_payload = payload;
                    }
                }
            }
            (
                Some(std::sync::Arc::new(Node {
                    id: n.id.clone(),
                    kind: NodeKind::Extension {
                        modality: modality.clone(),
                        payload: next_payload,
                        children: kept,
                    },
                })),
                taken,
            )
        }
        _ => (Some(n), None),
    }
}
pub(super) fn take_panel(doc: &mut LayoutDocument, p: &PanelId) -> Option<NodePtr> {
    if let Some(root) = doc.root.take() {
        let (next, taken) = extract(root, p);
        doc.root = next;
        if taken.is_some() {
            return taken;
        }
    }
    let mut i = 0;
    while i < doc.floating_windows.len() {
        let root = doc.floating_windows[i].root.clone();
        let (next, taken) = extract(root, p);
        if let Some(next) = next {
            doc.floating_windows[i].root = next
        } else {
            doc.floating_windows.remove(i);
        }
        if taken.is_some() {
            return taken;
        }
        i += 1;
    }
    None
}
pub(super) fn take_for_move(doc: &mut LayoutDocument, p: &PanelId) -> Option<NodePtr> {
    if let Some(node) = take_panel(doc, p) {
        return Some(node);
    }
    let i = doc.auto_hide_panels.iter().position(|d| &d.panel == p)?;
    doc.auto_hide_panels.remove(i);
    Some(Node::panel(format!("drawer-{}", p.0), p.clone()))
}
pub(super) fn live(doc: &LayoutDocument, p: &PanelId) -> bool {
    find_panel_container(doc, p).is_some()
}
pub(super) fn insert_node(
    n: &mut NodePtr,
    target: &NodeId,
    insert: Option<NodePtr>,
    f: &mut impl FnMut(&mut Node, Option<NodePtr>) -> bool,
) -> bool {
    let node = std::sync::Arc::make_mut(n);
    if &node.id == target {
        return f(node, insert);
    }
    match &mut node.kind {
        NodeKind::Tabs { items, .. } => items
            .iter_mut()
            .any(|c| insert_node(c, target, insert.clone(), f)),
        NodeKind::DocumentWell { groups, .. } => groups
            .iter_mut()
            .any(|c| insert_node(c, target, insert.clone(), f)),
        NodeKind::Split { children, .. } | NodeKind::Extension { children, .. } => children
            .iter_mut()
            .any(|c| insert_node(c, target, insert.clone(), f)),
        _ => false,
    }
}
pub(super) fn insert_at(
    doc: &mut LayoutDocument,
    target: &NodeId,
    node: NodePtr,
    mut f: impl FnMut(&mut Node, NodePtr) -> bool,
) -> bool {
    let insert = Some(node);
    if let Some(root) = doc.root.as_mut()
        && insert_node(root, target, insert.clone(), &mut |n, x| {
            x.is_some_and(|x| f(n, x))
        })
    {
        return true;
    }
    for w in &mut doc.floating_windows {
        if insert_node(&mut w.root, target, insert.clone(), &mut |n, x| {
            x.is_some_and(|x| f(n, x))
        }) {
            return true;
        }
    }
    false
}
pub(super) fn finish(
    before: &LayoutDocument,
    mut after: LayoutDocument,
    op: &str,
) -> DockResult<TransactionResult> {
    validate_layout(&after)?;
    let diff = diff_layouts(before, &after);
    if !diff.is_empty() {
        after.revision = before.revision.checked_add(1).ok_or_else(|| {
            DockError::new(
                ErrorCode::ConstraintViolation,
                "Layout revision overflow.",
                before.id.0.clone(),
            )
        })?
    }
    Ok(TransactionResult {
        document: after,
        diff,
        operation_id: if op.is_empty() {
            "noop".into()
        } else {
            op.into()
        },
    })
}
pub(super) fn permitted_move<'a>(
    doc: &'a LayoutDocument,
    p: &PanelId,
) -> DockResult<&'a PanelDescriptor> {
    let d = descriptor(doc, p)?;
    if !live(doc, p) && !doc.auto_hide_panels.iter().any(|x| &x.panel == p) {
        return Err(DockError::new(
            ErrorCode::NotFound,
            "Panel is not in the active layout or auto-hide drawer.",
            p.0.clone(),
        ));
    }
    Ok(d)
}
pub(super) fn find_tab_member(node: &Node, panel: &PanelId) -> Option<(NodeId, usize)> {
    match &node.kind {
        NodeKind::Tabs { items, .. } => {
            for (index, child) in items.iter().enumerate() {
                if matches!(&child.kind, NodeKind::Panel { panel: id } if id == panel) {
                    return Some((node.id.clone(), index));
                }
                if let Some(found) = find_tab_member(child, panel) {
                    return Some(found);
                }
            }
            None
        }
        NodeKind::DocumentWell { groups, .. } => {
            groups.iter().find_map(|n| find_tab_member(n, panel))
        }
        NodeKind::Split { children, .. } | NodeKind::Extension { children, .. } => {
            children.iter().find_map(|n| find_tab_member(n, panel))
        }
        _ => None,
    }
}

pub(super) fn find_panel_leaf_in_document<'a>(
    doc: &'a LayoutDocument,
    panel: &PanelId,
) -> Option<&'a Node> {
    doc.root
        .as_deref()
        .and_then(|root| find_panel_leaf(root, panel))
        .or_else(|| {
            doc.floating_windows
                .iter()
                .find_map(|window| find_panel_leaf(&window.root, panel))
        })
}

pub(super) fn find_tab_member_in_document(
    doc: &LayoutDocument,
    panel: &PanelId,
) -> Option<(NodeId, usize)> {
    doc.root
        .as_deref()
        .and_then(|root| find_tab_member(root, panel))
        .or_else(|| {
            doc.floating_windows
                .iter()
                .find_map(|window| find_tab_member(&window.root, panel))
        })
}

#[derive(Clone, Copy)]
pub(super) enum LayerAction {
    Raise,
    Lower,
    Select,
}

pub(super) fn set_layer_state(
    doc: &LayoutDocument,
    container: NodeId,
    child: NodeId,
    action: LayerAction,
) -> DockResult<TransactionResult> {
    let node = all_find(doc, &container).ok_or_else(|| {
        DockError::new(
            ErrorCode::NotFound,
            "Layered container not found.",
            &container.0,
        )
    })?;
    let NodeKind::Extension {
        modality,
        payload,
        children,
    } = &node.kind
    else {
        return Err(DockError::new(
            ErrorCode::UnsupportedOperation,
            "Expected layered container.",
            &container.0,
        ));
    };
    if modality.0 != LAYERED_MODALITY {
        return Err(DockError::new(
            ErrorCode::UnsupportedOperation,
            "Expected layered container.",
            &container.0,
        ));
    }
    let mut config = LayeredConfiguration::parse(payload, children)?;
    if !children.iter().any(|node| node.id == child) {
        return Err(DockError::new(
            ErrorCode::NotFound,
            "Layered child not found.",
            &child.0,
        ));
    }
    match action {
        LayerAction::Raise => config.raise(&child)?,
        LayerAction::Lower => config.lower(&child)?,
        LayerAction::Select => config.raise(&child)?,
    }
    apply_operation(
        doc,
        Operation::UpdateExtensionPayload {
            container,
            payload: config.to_payload()?,
        },
    )
}

pub(super) fn first_dock_target(node: &Node) -> Option<NodeId> {
    match &node.kind {
        NodeKind::Tabs { .. } | NodeKind::Panel { .. } => Some(node.id.clone()),
        NodeKind::DocumentWell {
            active_group,
            groups,
        } => groups
            .get(*active_group)
            .or_else(|| groups.first())
            .and_then(|g| first_dock_target(g)),
        NodeKind::Split { children, .. } | NodeKind::Extension { children, .. } => {
            children.iter().find_map(|c| first_dock_target(c))
        }
        NodeKind::Placeholder { .. } => None,
    }
}
pub(super) fn collect_node_panels(node: &Node, out: &mut Vec<PanelId>) {
    match &node.kind {
        NodeKind::Panel { panel } => {
            if !out.contains(panel) {
                out.push(panel.clone());
            }
        }
        NodeKind::Tabs { items, .. }
        | NodeKind::DocumentWell { groups: items, .. }
        | NodeKind::Split {
            children: items, ..
        }
        | NodeKind::Extension {
            children: items, ..
        } => {
            for item in items {
                collect_node_panels(item, out);
            }
        }
        NodeKind::Placeholder { .. } => {}
    }
}
pub(super) fn promote_window(windows: &mut [FloatingWindow], target: &WindowId) -> DockResult<()> {
    if !windows.iter().any(|window| &window.id == target) {
        return Err(DockError::new(
            ErrorCode::NotFound,
            "Floating window was not found.",
            target.0.clone(),
        ));
    }
    let mut order: Vec<_> = windows.iter().map(|window| window.id.clone()).collect();
    order.sort_by(|left, right| {
        let left_z = windows
            .iter()
            .find(|window| &window.id == left)
            .map_or(0, |window| window.z_order_hint);
        let right_z = windows
            .iter()
            .find(|window| &window.id == right)
            .map_or(0, |window| window.z_order_hint);
        left_z.cmp(&right_z).then_with(|| left.cmp(right))
    });
    order.retain(|window| window != target);
    order.push(target.clone());
    for (index, id) in order.iter().enumerate() {
        if let Some(window) = windows.iter_mut().find(|window| &window.id == id) {
            window.z_order_hint = i32::try_from(index).map_err(|_| {
                DockError::new(
                    ErrorCode::ResourceLimit,
                    "Floating window z-order exceeds the supported range.",
                    id.0.clone(),
                )
            })?;
        }
    }
    Ok(())
}
pub(super) fn all_find<'a>(doc: &'a LayoutDocument, id: &NodeId) -> Option<&'a Node> {
    if let Some(r) = &doc.root
        && let Some(n) = find_node(r, id)
    {
        return Some(n);
    }
    doc.floating_windows
        .iter()
        .find_map(|w| find_node(&w.root, id))
}
pub(super) fn find_node<'a>(n: &'a Node, id: &NodeId) -> Option<&'a Node> {
    crate::find_node(n, id)
}
