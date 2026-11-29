use super::*;

#[test]
fn finish_projection_rejects_cycles_and_dangling_relationships() {
    let mut cyclic = UrneProjection {
        version: URNE_VERSION,
        nodes: vec![
            urne_node(
                "test",
                "a".into(),
                "A".into(),
                "a".into(),
                vec![],
                vec![],
                Map::new(),
            ),
            urne_node(
                "test",
                "b".into(),
                "B".into(),
                "b".into(),
                vec![],
                vec![],
                Map::new(),
            ),
        ],
        edges: vec![typed_edge("a", "b", "links"), typed_edge("b", "a", "links")],
        diagnostics: Vec::new(),
        sources: BTreeMap::new(),
    };
    let cycle_error = finish_projection(&mut cyclic, "cycle-fixture").unwrap_err();
    assert_eq!(cycle_error.code, crate::ErrorCode::InvalidLayout);
    assert!(cycle_error.message.contains("acyclic"));

    let mut dangling = UrneProjection {
        version: URNE_VERSION,
        nodes: vec![urne_node(
            "test",
            "a".into(),
            "A".into(),
            "a".into(),
            vec![],
            vec![],
            Map::new(),
        )],
        edges: vec![typed_edge("a", "missing", "links")],
        diagnostics: Vec::new(),
        sources: BTreeMap::new(),
    };
    assert_eq!(
        finish_projection(&mut dangling, "dangling-fixture")
            .unwrap_err()
            .code,
        crate::ErrorCode::InvalidLayout
    );
}

#[test]
fn window_rules_project_as_separate_deterministic_workspace_policy() {
    let document = LayoutDocument::new("layout", "workbench");
    let rules = crate::WindowRuleSet {
        schema_version: 1,
        rules: vec![crate::WindowRule {
            id: "pin-editor".into(),
            enabled: true,
            priority: 10,
            overrides: Vec::new(),
            event_kinds: [crate::FrameworkEventKind::PanelCreated].into(),
            predicate: crate::WindowRulePredicate {
                panel_role: Some("editor".into()),
                ..crate::WindowRulePredicate::default()
            },
            actions: vec![crate::WindowRuleAction::SetPinned { pinned: true }],
        }],
    };
    let first = UrneProjection::from_layout(&document)
        .unwrap()
        .with_window_rules(&document.workspace, &rules)
        .unwrap();
    let second = UrneProjection::from_layout(&document)
        .unwrap()
        .with_window_rules(&document.workspace, &rules)
        .unwrap();
    assert_eq!(first, second);
    assert!(first.sources.contains_key("doofusdock.window_rules"));
    let rule_node = first
        .nodes
        .iter()
        .find(|node| node.metadata.get("dock_kind").and_then(Value::as_str) == Some("window_rule"))
        .unwrap();
    assert_eq!(rule_node.source, "doofusdock.window_rules");
    assert_eq!(
        rule_node.metadata.get("event_kinds"),
        Some(&serde_json::json!(["panel_created"]))
    );
    assert_eq!(
        rule_node.metadata.get("enabled").and_then(Value::as_bool),
        Some(true)
    );
    assert!(
        first
            .edges
            .iter()
            .any(|edge| edge.edge_type == "contains_rule")
    );
    assert!(
        UrneProjection::from_layout(&document)
            .unwrap()
            .with_window_rules(&"missing".into(), &rules)
            .is_err()
    );
}

#[test]
fn workspace_catalog_projects_as_deterministic_lifecycle_metadata() {
    let document = LayoutDocument::new("layout", "work");
    let mut catalog = crate::WorkspaceCatalog::default();
    let work = crate::WorkspaceId::from("work");
    catalog.create(work.clone(), "Work").unwrap();
    catalog
        .duplicate_layout_template(&work, "research".into(), "Research")
        .unwrap();
    let first = UrneProjection::from_layout(&document)
        .unwrap()
        .with_workspace_catalog(&catalog)
        .unwrap();
    let second = UrneProjection::from_layout(&document)
        .unwrap()
        .with_workspace_catalog(&catalog)
        .unwrap();
    assert_eq!(first, second);
    assert!(first.sources.contains_key("doofusdock.workspaces"));
    assert!(first.edges.iter().any(|edge| {
        edge.edge_type == "uses_layout_template" && edge.source.starts_with("workspace_context:")
    }));
    assert!(first.nodes.iter().any(|node| {
        node.metadata.get("workspace_id").and_then(Value::as_str) == Some("research")
            && node.metadata.get("template_source").and_then(Value::as_str) == Some("work")
    }));
}

#[test]
fn framework_events_project_as_deterministic_immutable_workspace_facts() {
    let document = LayoutDocument::new("layout", "workbench");
    let mut hub = crate::EventHub::new(8).unwrap();
    let first = hub
        .publish(
            3,
            crate::FrameworkEventKind::PanelMoved,
            "move-panels".into(),
            BTreeMap::from([("panel".into(), "alpha".into())]),
        )
        .unwrap()
        .unwrap();
    let second = hub
        .publish(
            3,
            crate::FrameworkEventKind::PanelMoved,
            "move-panels".into(),
            BTreeMap::from([("panel".into(), "beta".into())]),
        )
        .unwrap()
        .unwrap();
    let geometry = hub
        .publish(
            3,
            crate::FrameworkEventKind::NativeViewportGeometryObserved,
            "native-geometry".into(),
            BTreeMap::from([
                ("window".into(), "floating".into()),
                ("geometry".into(), "-1280,120,640,480".into()),
            ]),
        )
        .unwrap()
        .unwrap();
    let root_geometry = hub
        .publish(
            3,
            crate::FrameworkEventKind::NativeRootViewportGeometryObserved,
            "native-root-geometry".into(),
            BTreeMap::from([("geometry".into(), "0,0,1280,720".into())]),
        )
        .unwrap()
        .unwrap();
    let transition_started = hub
        .publish(
            3,
            crate::FrameworkEventKind::TransitionStarted,
            "transition-start".into(),
            BTreeMap::from([("transition".into(), "morph-1".into())]),
        )
        .unwrap()
        .unwrap();
    let transition_completed = hub
        .publish(
            3,
            crate::FrameworkEventKind::TransitionCompleted,
            "transition-complete".into(),
            BTreeMap::from([("transition".into(), "morph-1".into())]),
        )
        .unwrap()
        .unwrap();
    let pip_changed = hub
        .publish(
            3,
            crate::FrameworkEventKind::PictureInPictureChanged,
            "pip-change".into(),
            BTreeMap::from([
                ("window".into(), "floating".into()),
                ("picture_in_picture".into(), "true".into()),
            ]),
        )
        .unwrap()
        .unwrap();
    let window_monitor_changed = hub
        .publish(
            3,
            crate::FrameworkEventKind::WindowMonitorChanged,
            "window-monitor-change".into(),
            BTreeMap::from([
                ("window".into(), "floating".into()),
                ("monitor".into(), "display-2".into()),
                ("scale".into(), "1.25".into()),
            ]),
        )
        .unwrap()
        .unwrap();
    let events = [
        first,
        second,
        geometry,
        root_geometry,
        transition_started,
        transition_completed,
        pip_changed,
        window_monitor_changed,
    ];
    let first_projection = UrneProjection::from_layout(&document)
        .unwrap()
        .with_framework_events(&document.workspace, &events)
        .unwrap();
    let second_projection = UrneProjection::from_layout(&document)
        .unwrap()
        .with_framework_events(&document.workspace, &events)
        .unwrap();
    assert_eq!(first_projection, second_projection);
    assert!(first_projection.sources.contains_key("doofusdock.events"));
    let event_nodes = first_projection
        .nodes
        .iter()
        .filter(|node| {
            node.metadata.get("dock_kind").and_then(Value::as_str) == Some("framework_event")
        })
        .collect::<Vec<_>>();
    assert_eq!(event_nodes.len(), 8);
    assert!(event_nodes.iter().any(|node| {
        node.metadata.get("event_kind").and_then(Value::as_str) == Some("panel_moved")
            && node.metadata.get("revision").and_then(Value::as_u64) == Some(3)
    }));
    assert!(
        first_projection
            .edges
            .iter()
            .any(|edge| edge.edge_type == "contains_event")
    );
    for token in [
        "native_viewport_geometry_observed",
        "native_root_viewport_geometry_observed",
        "transition_started",
        "transition_completed",
        "picture_in_picture_changed",
        "window_monitor_changed",
    ] {
        assert!(event_nodes.iter().any(|node| {
            node.metadata.get("event_kind").and_then(Value::as_str) == Some(token)
        }));
    }
    assert!(
        UrneProjection::from_layout(&document)
            .unwrap()
            .with_framework_events(&"missing".into(), &events)
            .is_err()
    );

    let mut invalid = events.clone();
    invalid[0].payload.insert("bad\nkey".into(), "value".into());
    assert!(
        UrneProjection::from_layout(&document)
            .unwrap()
            .with_framework_events(&document.workspace, &invalid)
            .is_err()
    );
}
