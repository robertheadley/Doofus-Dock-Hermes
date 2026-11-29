use super::*;
use crate::WorkspacePreferencesStore;

fn workspace_document(workspace: &str, panel: &str) -> LayoutDocument {
    let mut document = LayoutDocument::new(format!("{workspace}-layout"), workspace);
    std::sync::Arc::make_mut(&mut document.panels).push(crate::PanelDescriptor::new(panel, panel));
    document.root = Some(crate::Node::tabs(
        format!("{workspace}-tabs"),
        vec![crate::Node::panel(format!("{panel}-node"), panel)],
        0,
    ));
    document
}

#[test]
fn document_host_retains_bounded_exact_revision_rule_contexts() {
    let work = WorkspaceId::from("work");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    let mut host =
        WorkspaceDocumentHost::new(catalog, [workspace_document("work", "editor")], 32).unwrap();

    let initial = host
        .rule_contexts_for_revision(&work, 0, crate::HostCapabilities::default())
        .unwrap();
    assert_eq!(initial.len(), 1);
    assert_eq!(initial[0].revision, 0);
    assert_eq!(initial[0].panel_id, crate::PanelId::from("editor"));

    let committed = host
        .transact(
            &work,
            0,
            "pin-editor-for-context".into(),
            [crate::Operation::SetTabPinned {
                panel: "editor".into(),
                pinned: true,
            }],
        )
        .unwrap();
    assert_eq!(
        host.rule_contexts_for_revision(
            &work,
            committed.document.revision,
            crate::HostCapabilities::default(),
        )
        .unwrap()[0]
            .revision,
        1
    );
    host.undo(&work, 1).unwrap();

    for index in 0..MAX_RETAINED_RULE_REVISIONS {
        host.transact(
            &work,
            host.snapshot().revision,
            format!("bounded-context-{index}").into(),
            [crate::Operation::SetTabPinned {
                panel: "editor".into(),
                pinned: index % 2 == 0,
            }],
        )
        .unwrap();
    }
    assert!(
        host.rule_contexts_for_revision(&work, 0, crate::HostCapabilities::default())
            .is_err()
    );
    assert!(
        host.rule_contexts_for_revision(
            &work,
            host.snapshot().revision,
            crate::HostCapabilities::default(),
        )
        .is_ok()
    );
}

#[test]
fn workspace_host_polls_rule_events_with_exact_revision_contexts() {
    let work = WorkspaceId::from("work");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    let mut host =
        WorkspaceDocumentHost::new(catalog, [workspace_document("work", "editor")], 8).unwrap();
    let rules = crate::WindowRuleSet {
        schema_version: 1,
        rules: vec![crate::WindowRule {
            id: "event-pin".into(),
            enabled: true,
            priority: 1,
            overrides: Vec::new(),
            event_kinds: BTreeSet::from([
                crate::FrameworkEventKind::FocusChanged,
                crate::FrameworkEventKind::LayoutCommitted,
            ]),
            predicate: crate::WindowRulePredicate {
                panel_id: Some("editor".into()),
                ..crate::WindowRulePredicate::default()
            },
            actions: vec![crate::WindowRuleAction::SetPinned { pinned: true }],
        }],
    };
    host.observe_host_event(
        &work,
        0,
        "initial-focus".into(),
        crate::HostObservation::PanelFocused {
            panel: "editor".into(),
            floating_window: None,
        },
    )
    .unwrap();
    host.transact(
        &work,
        0,
        "user-pin".into(),
        [crate::Operation::SetTabPinned {
            panel: "editor".into(),
            pinned: true,
        }],
    )
    .unwrap();

    let triggered = host
        .poll_rule_events(&work, &rules, crate::HostCapabilities::default(), 16)
        .unwrap();
    assert_eq!(triggered.len(), 2);
    assert_eq!(
        triggered[0].event_kind,
        crate::FrameworkEventKind::FocusChanged
    );
    assert_eq!(triggered[0].evaluation.base_revision, 0);
    assert_eq!(
        triggered[1].event_kind,
        crate::FrameworkEventKind::LayoutCommitted
    );
    assert_eq!(triggered[1].evaluation.base_revision, 1);
    assert!(
        host.poll_rule_events(&work, &rules, crate::HostCapabilities::default(), 16,)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn workspace_rule_polling_matches_revision_bound_host_context_and_fails_closed_when_missing() {
    let work = WorkspaceId::from("work");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    let make_host = || {
        WorkspaceDocumentHost::new(catalog.clone(), [workspace_document("work", "editor")], 8)
            .unwrap()
    };
    let rules = crate::WindowRuleSet {
        schema_version: 1,
        rules: vec![crate::WindowRule {
            id: "primary-wide-display-rule".into(),
            enabled: true,
            priority: 1,
            overrides: Vec::new(),
            event_kinds: BTreeSet::from([crate::FrameworkEventKind::FocusChanged]),
            predicate: crate::WindowRulePredicate {
                monitor_role: Some("primary".into()),
                viewport_class: Some("wide".into()),
                user_metadata: BTreeMap::from([("display".into(), "left".into())]),
                ..crate::WindowRulePredicate::default()
            },
            actions: vec![crate::WindowRuleAction::SetPinned { pinned: true }],
        }],
    };

    let mut host = make_host();
    host.observe_host_event(
        &work,
        0,
        "host-context-focus".into(),
        crate::HostObservation::PanelFocused {
            panel: "editor".into(),
            floating_window: None,
        },
    )
    .unwrap();
    let matched = host
        .poll_rule_events_with_host_context(
            &work,
            &rules,
            crate::HostCapabilities::default(),
            16,
            |workspace, revision, panel| {
                assert_eq!(workspace, &work);
                assert_eq!(revision, 0, "resolver receives the event's old revision");
                assert_eq!(panel, &crate::PanelId::from("editor"));
                Some(crate::WindowRuleHostContext {
                    group_id: Some(crate::NodeId::from("work-tabs")),
                    modality: Some(crate::ModalityId::from("workspace:tabs")),
                    focused: true,
                    monitor_role: Some("primary".into()),
                    viewport_class: Some("wide".into()),
                    user_metadata: BTreeMap::from([("display".into(), "left".into())]),
                })
            },
        )
        .unwrap();
    assert_eq!(matched.len(), 1);
    assert_eq!(matched[0].evaluation.base_revision, 0);
    assert_eq!(
        matched[0].evaluation.matched_rules[0],
        "primary-wide-display-rule"
    );

    let mut host_without_observation = make_host();
    host_without_observation
        .observe_host_event(
            &work,
            0,
            "missing-host-context-focus".into(),
            crate::HostObservation::PanelFocused {
                panel: "editor".into(),
                floating_window: None,
            },
        )
        .unwrap();
    assert!(
        host_without_observation
            .poll_rule_events_with_host_context(
                &work,
                &rules,
                crate::HostCapabilities::default(),
                16,
                |_, _, _| None,
            )
            .unwrap()
            .is_empty()
    );
}

#[test]
fn workspace_host_explicitly_commits_triggered_rule_and_suppresses_follow_up() {
    let work = WorkspaceId::from("work");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    let mut host =
        WorkspaceDocumentHost::new(catalog, [workspace_document("work", "editor")], 8).unwrap();
    let rules = crate::WindowRuleSet {
        schema_version: 1,
        rules: vec![crate::WindowRule {
            id: "event-pin".into(),
            enabled: true,
            priority: 1,
            overrides: Vec::new(),
            event_kinds: BTreeSet::from([
                crate::FrameworkEventKind::FocusChanged,
                crate::FrameworkEventKind::LayoutCommitted,
            ]),
            predicate: crate::WindowRulePredicate {
                panel_id: Some("editor".into()),
                ..crate::WindowRulePredicate::default()
            },
            actions: vec![crate::WindowRuleAction::SetPinned { pinned: true }],
        }],
    };
    let host_capabilities = crate::HostCapabilities {
        supported: BTreeSet::from(["workspace:tabs".into()]),
    };
    host.observe_host_event(
        &work,
        0,
        "event-pin-focus".into(),
        crate::HostObservation::PanelFocused {
            panel: "editor".into(),
            floating_window: None,
        },
    )
    .unwrap();
    let triggered = host
        .poll_rule_events(&work, &rules, host_capabilities.clone(), 16)
        .unwrap()
        .pop()
        .expect("focus observation should trigger the explicit rule");
    assert_eq!(triggered.evaluation.base_revision, 0);

    let committed = host
        .commit_triggered_rule(
            &work,
            triggered,
            host_capabilities.clone(),
            "rule-origin-event-pin".into(),
        )
        .unwrap();
    assert_eq!(committed.resulting_revision, 1);
    assert!(
        host.snapshot()
            .document
            .pinned_panels
            .contains(&crate::PanelId::from("editor"))
    );
    assert!(
        host.poll_rule_events(&work, &rules, host_capabilities, 16)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn stale_triggered_rule_does_not_suppress_the_intervening_user_commit() {
    let work = WorkspaceId::from("work");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    let mut host =
        WorkspaceDocumentHost::new(catalog, [workspace_document("work", "editor")], 8).unwrap();
    let rules = crate::WindowRuleSet {
        schema_version: 1,
        rules: vec![crate::WindowRule {
            id: "event-pin".into(),
            enabled: true,
            priority: 1,
            overrides: Vec::new(),
            event_kinds: BTreeSet::from([
                crate::FrameworkEventKind::FocusChanged,
                crate::FrameworkEventKind::LayoutCommitted,
            ]),
            predicate: crate::WindowRulePredicate {
                panel_id: Some("editor".into()),
                ..crate::WindowRulePredicate::default()
            },
            actions: vec![crate::WindowRuleAction::SetPinned { pinned: true }],
        }],
    };
    let host_capabilities = crate::HostCapabilities {
        supported: BTreeSet::from(["workspace:tabs".into()]),
    };
    host.observe_host_event(
        &work,
        0,
        "stale-rule-focus".into(),
        crate::HostObservation::PanelFocused {
            panel: "editor".into(),
            floating_window: None,
        },
    )
    .unwrap();
    let triggered = host
        .poll_rule_events(&work, &rules, host_capabilities.clone(), 16)
        .unwrap()
        .pop()
        .unwrap();

    host.transact(
        &work,
        0,
        "rule-origin-stale".into(),
        [crate::Operation::SetTabPinned {
            panel: "editor".into(),
            pinned: true,
        }],
    )
    .unwrap();
    assert!(
        host.commit_triggered_rule(
            &work,
            triggered,
            host_capabilities.clone(),
            "rule-origin-stale".into(),
        )
        .is_err()
    );
    let follow_up = host
        .poll_rule_events(&work, &rules, host_capabilities, 16)
        .unwrap();
    assert_eq!(follow_up.len(), 1);
    assert_eq!(
        follow_up[0].event_kind,
        crate::FrameworkEventKind::LayoutCommitted
    );
}

#[test]
fn document_host_switches_sessions_restores_focus_and_keeps_histories_separate() {
    let work = WorkspaceId::from("work");
    let research = WorkspaceId::from("research");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    catalog.create(research.clone(), "Research").unwrap();
    let mut host = WorkspaceDocumentHost::new(
        catalog,
        [
            workspace_document("work", "editor"),
            workspace_document("research", "editor"),
        ],
        8,
    )
    .unwrap();

    host.record_focus(&work, 0, "editor".into()).unwrap();
    let changed = host
        .transact(
            &work,
            0,
            "pin-work-editor".into(),
            [crate::Operation::SetTabPinned {
                panel: "editor".into(),
                pinned: true,
            }],
        )
        .unwrap();
    assert_eq!(changed.document.revision, 1);
    assert!(host.record_focus(&work, 0, "editor".into()).is_err());
    host.record_focus(&work, 1, "editor".into()).unwrap();

    let research_activation = host.activate(&work, &research).unwrap();
    assert_eq!(research_activation.previous_workspace, work);
    assert_eq!(research_activation.active_workspace, research);
    assert_eq!(research_activation.snapshot.document.revision, 0);
    assert_eq!(research_activation.focus_restore, None);
    host.record_focus(&research, 0, "editor".into()).unwrap();
    assert!(host.activate(&work, &research).is_err());

    let work_activation = host.activate(&research, &work).unwrap();
    assert_eq!(work_activation.snapshot.document.revision, 1);
    assert_eq!(work_activation.snapshot.undo_depth, 1);
    assert_eq!(work_activation.focus_restore, Some("editor".into()));
    let undone = host.undo(&work, 1).unwrap();
    assert!(undone.document.pinned_panels.is_empty());
    assert_eq!(host.active_workspace(), &work);
}

#[test]
fn document_host_rejects_stale_mutations_after_same_revision_workspace_switch() {
    let work = WorkspaceId::from("work");
    let research = WorkspaceId::from("research");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    catalog.create(research.clone(), "Research").unwrap();
    let mut host = WorkspaceDocumentHost::new(
        catalog,
        [
            workspace_document("work", "editor"),
            workspace_document("research", "editor"),
        ],
        8,
    )
    .unwrap();

    host.transact(
        &work,
        0,
        "pin-work-editor".into(),
        [crate::Operation::SetTabPinned {
            panel: "editor".into(),
            pinned: true,
        }],
    )
    .unwrap();
    host.activate(&work, &research).unwrap();
    host.transact(
        &research,
        0,
        "pin-research-editor".into(),
        [crate::Operation::SetTabPinned {
            panel: "editor".into(),
            pinned: true,
        }],
    )
    .unwrap();
    let before_stale_calls = host.snapshot();
    assert_eq!(before_stale_calls.document.revision, 1);

    assert!(
        host.transact(
            &work,
            1,
            "stale-work-transaction".into(),
            [crate::Operation::SetTabPinned {
                panel: "editor".into(),
                pinned: false,
            }],
        )
        .is_err()
    );
    assert!(host.undo(&work, 1).is_err());
    assert!(
        host.replace_active_document(
            &work,
            1,
            workspace_document("work", "replacement-editor"),
            8,
        )
        .is_err()
    );
    assert_eq!(host.snapshot(), before_stale_calls);

    let undone = host.undo(&research, 1).unwrap();
    assert_eq!(undone.document.revision, 2);
    assert!(undone.document.pinned_panels.is_empty());
    let before_stale_redo = host.snapshot();
    assert!(host.redo(&work, 2).is_err());
    assert_eq!(host.snapshot(), before_stale_redo);

    let redone = host.redo(&research, 2).unwrap();
    assert_eq!(redone.document.revision, 3);
    assert!(redone.document.pinned_panels.contains(&"editor".into()));
}

#[test]
fn document_host_focus_history_restores_previous_placed_panel() {
    let work = WorkspaceId::from("work");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    let mut document = workspace_document("work", "editor");
    std::sync::Arc::make_mut(&mut document.panels)
        .push(crate::PanelDescriptor::new("terminal", "Terminal"));
    document.root = Some(crate::Node::tabs(
        "work-tabs",
        vec![
            crate::Node::panel("editor-node", "editor"),
            crate::Node::panel("terminal-node", "terminal"),
        ],
        0,
    ));
    let mut host = WorkspaceDocumentHost::new(catalog, [document], 8).unwrap();

    host.record_focus(&work, 0, "editor".into()).unwrap();
    host.record_focus(&work, 0, "terminal".into()).unwrap();
    host.record_focus(&work, 0, "editor".into()).unwrap();
    assert_eq!(
        host.focus_restore_candidate(&work, Some(&crate::PanelId::from("editor"))),
        Some(crate::PanelId::from("terminal"))
    );
    assert_eq!(
        host.focus_restore_candidate(&work, None),
        Some(crate::PanelId::from("editor"))
    );

    let replacement = workspace_document("work", "terminal");
    host.replace_active_document(&work, 0, replacement, 8)
        .unwrap();
    assert_eq!(
        host.focus_restore_candidate(&work, None),
        Some(crate::PanelId::from("terminal")),
        "stale focus history must be skipped when a replacement removes a panel"
    );
}

#[test]
fn pinned_scratchpad_summon_activates_its_owner_without_copying_content() {
    let work = WorkspaceId::from("work");
    let chat = WorkspaceId::from("chat");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    catalog.create(chat.clone(), "Chat").unwrap();
    catalog.activate(&chat).unwrap();

    let mut owner = workspace_document("work", "editor");
    std::sync::Arc::make_mut(&mut owner.panels)
        .push(crate::PanelDescriptor::new("terminal", "Terminal"));
    owner.floating_windows.push(crate::FloatingWindow {
        id: "terminal-window".into(),
        geometry: crate::Rect {
            x: 40,
            y: 60,
            width: 640,
            height: 420,
        },
        monitor_id: "primary".into(),
        scale: 1.0,
        z_order_hint: 0,
        picture_in_picture: false,
        scratchpad: Some(crate::ScratchpadConfig {
            name: "terminal".into(),
            visible: false,
            summon_position: Some(crate::Point { x: 40, y: 60 }),
            auto_hide_on_deactivate: true,
            pinned_across_workspaces: true,
        }),
        root: crate::Node::panel("terminal-node", "terminal"),
    });
    let mut host = WorkspaceDocumentHost::new(
        catalog,
        [owner, workspace_document("chat", "chat-editor")],
        8,
    )
    .unwrap();

    let activation = host
        .summon_pinned_scratchpad(&chat, "terminal", "summon-global-terminal".into())
        .unwrap();
    assert_eq!(activation.previous_workspace, chat);
    assert_eq!(activation.active_workspace, work);
    assert_eq!(activation.focus_restore, Some("terminal".into()));
    let snapshot = host.snapshot();
    assert_eq!(snapshot.document.floating_windows.len(), 1);
    assert_eq!(
        snapshot.document.floating_windows[0].id,
        "terminal-window".into()
    );
    assert_eq!(
        snapshot.document.floating_windows[0].root,
        crate::Node::panel("terminal-node", "terminal")
    );
    let config = snapshot.document.floating_windows[0]
        .scratchpad
        .as_ref()
        .unwrap();
    assert!(config.visible);
    assert!(config.pinned_across_workspaces);
    assert_eq!(host.snapshots()[&chat].document.floating_windows.len(), 0);
}

#[test]
fn pinned_scratchpad_move_preserves_identity_and_pairs_undo_redo() {
    let work = WorkspaceId::from("work");
    let chat = WorkspaceId::from("chat");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    catalog.create(chat.clone(), "Chat").unwrap();
    catalog.activate(&chat).unwrap();

    let mut owner = workspace_document("work", "editor");
    std::sync::Arc::make_mut(&mut owner.panels)
        .push(crate::PanelDescriptor::new("terminal", "Terminal"));
    let original_window = crate::FloatingWindow {
        id: "terminal-window".into(),
        geometry: crate::Rect {
            x: -120,
            y: 80,
            width: 640,
            height: 420,
        },
        monitor_id: "primary".into(),
        scale: 1.25,
        z_order_hint: 4,
        picture_in_picture: false,
        scratchpad: Some(crate::ScratchpadConfig {
            name: "terminal".into(),
            visible: false,
            summon_position: Some(crate::Point { x: -120, y: 80 }),
            auto_hide_on_deactivate: true,
            pinned_across_workspaces: true,
        }),
        root: crate::Node::panel("terminal-node", "terminal"),
    };
    owner.floating_windows.push(original_window.clone());
    let mut host = WorkspaceDocumentHost::new(
        catalog,
        [owner, workspace_document("chat", "chat-editor")],
        8,
    )
    .unwrap();
    host.focus_history.insert(
        work.clone(),
        VecDeque::from([
            crate::PanelId::from("terminal"),
            crate::PanelId::from("editor"),
        ]),
    );
    host.focus_history.insert(
        chat.clone(),
        VecDeque::from([crate::PanelId::from("chat-editor")]),
    );
    let source_focus_before = host.focus_history[&work].clone();
    let target_focus_before = host.focus_history[&chat].clone();

    let transfer = host
        .move_pinned_scratchpad(
            &chat,
            0,
            0,
            "terminal",
            &chat,
            "move-terminal-to-chat".into(),
        )
        .unwrap();
    assert_eq!(transfer.panels, vec![crate::PanelId::from("terminal")]);
    assert_eq!(transfer.window, original_window.id);
    assert_eq!(host.active_workspace(), &chat);
    let moved = host.snapshots();
    assert!(moved[&work].document.floating_windows.is_empty());
    assert!(
        moved[&work]
            .document
            .descriptor(&"terminal".into())
            .is_none()
    );
    assert_eq!(
        moved[&chat].document.floating_windows,
        vec![original_window.clone()]
    );
    assert!(
        moved[&chat]
            .document
            .descriptor(&"terminal".into())
            .is_some()
    );
    assert_eq!(
        host.focus_history[&work],
        VecDeque::from([crate::PanelId::from("editor")])
    );
    assert_eq!(
        host.focus_history[&chat],
        VecDeque::from([
            crate::PanelId::from("terminal"),
            crate::PanelId::from("chat-editor")
        ])
    );

    host.undo(&chat, moved[&chat].revision).unwrap();
    let undone = host.snapshots();
    assert_eq!(
        undone[&work].document.floating_windows,
        vec![original_window.clone()]
    );
    assert!(undone[&chat].document.floating_windows.is_empty());
    assert!(
        undone[&work]
            .document
            .descriptor(&"terminal".into())
            .is_some()
    );
    assert!(
        undone[&chat]
            .document
            .descriptor(&"terminal".into())
            .is_none()
    );
    assert_eq!(host.focus_history[&work], source_focus_before);
    assert_eq!(host.focus_history[&chat], target_focus_before);

    host.redo(&chat, undone[&chat].revision).unwrap();
    let redone = host.snapshots();
    assert!(redone[&work].document.floating_windows.is_empty());
    assert_eq!(
        redone[&chat].document.floating_windows,
        vec![original_window]
    );
    assert!(
        redone[&chat]
            .document
            .descriptor(&"terminal".into())
            .is_some()
    );
    assert!(
        redone[&work]
            .document
            .descriptor(&"terminal".into())
            .is_none()
    );
    assert_eq!(
        host.focus_history[&chat],
        VecDeque::from([
            crate::PanelId::from("terminal"),
            crate::PanelId::from("chat-editor")
        ])
    );
}

#[test]
fn pinned_scratchpad_move_rejects_target_identity_collision_atomically() {
    let work = WorkspaceId::from("work");
    let chat = WorkspaceId::from("chat");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    catalog.create(chat.clone(), "Chat").unwrap();
    catalog.activate(&chat).unwrap();
    let mut owner = workspace_document("work", "editor");
    std::sync::Arc::make_mut(&mut owner.panels)
        .push(crate::PanelDescriptor::new("terminal", "Terminal"));
    owner.floating_windows.push(crate::FloatingWindow {
        id: "terminal-window".into(),
        geometry: crate::Rect {
            x: 0,
            y: 0,
            width: 400,
            height: 300,
        },
        monitor_id: "primary".into(),
        scale: 1.0,
        z_order_hint: 0,
        picture_in_picture: false,
        scratchpad: Some(crate::ScratchpadConfig {
            name: "terminal".into(),
            visible: true,
            summon_position: None,
            auto_hide_on_deactivate: false,
            pinned_across_workspaces: true,
        }),
        root: crate::Node::panel("terminal-node", "terminal"),
    });
    let mut host =
        WorkspaceDocumentHost::new(catalog, [owner, workspace_document("chat", "terminal")], 8)
            .unwrap();
    let before = host.snapshots();

    assert!(
        host.move_pinned_scratchpad(
            &chat,
            before[&work].revision,
            before[&chat].revision,
            "terminal",
            &chat,
            "collision-terminal-move".into(),
        )
        .is_err()
    );
    assert_eq!(host.active_workspace(), &chat);
    assert_eq!(host.snapshots(), before);
}

#[test]
fn pinned_scratchpad_move_requires_undo_capacity_and_keeps_documents_unchanged() {
    let work = WorkspaceId::from("work");
    let chat = WorkspaceId::from("chat");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    catalog.create(chat.clone(), "Chat").unwrap();
    catalog.activate(&chat).unwrap();
    let mut owner = workspace_document("work", "editor");
    std::sync::Arc::make_mut(&mut owner.panels)
        .push(crate::PanelDescriptor::new("terminal", "Terminal"));
    owner.floating_windows.push(crate::FloatingWindow {
        id: "terminal-window".into(),
        geometry: crate::Rect {
            x: 0,
            y: 0,
            width: 400,
            height: 300,
        },
        monitor_id: "primary".into(),
        scale: 1.0,
        z_order_hint: 0,
        picture_in_picture: false,
        scratchpad: Some(crate::ScratchpadConfig {
            name: "terminal".into(),
            visible: true,
            summon_position: None,
            auto_hide_on_deactivate: false,
            pinned_across_workspaces: true,
        }),
        root: crate::Node::panel("terminal-node", "terminal"),
    });
    let mut host = WorkspaceDocumentHost::new(
        catalog,
        [owner, workspace_document("chat", "chat-editor")],
        0,
    )
    .unwrap();
    let before = host.snapshots();
    let result = host.move_pinned_scratchpad(
        &chat,
        before[&work].revision,
        before[&chat].revision,
        "terminal",
        &chat,
        "zero-history-terminal-move".into(),
    );
    assert!(result.is_err());
    assert_eq!(host.snapshots(), before);
    assert_eq!(host.active_workspace(), &chat);
}

#[test]
fn new_workspace_commit_invalidates_the_other_side_of_transfer_redo() {
    let work = WorkspaceId::from("work");
    let chat = WorkspaceId::from("chat");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    catalog.create(chat.clone(), "Chat").unwrap();
    catalog.activate(&chat).unwrap();
    let mut owner = workspace_document("work", "editor");
    std::sync::Arc::make_mut(&mut owner.panels)
        .push(crate::PanelDescriptor::new("terminal", "Terminal"));
    owner.floating_windows.push(crate::FloatingWindow {
        id: "terminal-window".into(),
        geometry: crate::Rect {
            x: 0,
            y: 0,
            width: 400,
            height: 300,
        },
        monitor_id: "primary".into(),
        scale: 1.0,
        z_order_hint: 0,
        picture_in_picture: false,
        scratchpad: Some(crate::ScratchpadConfig {
            name: "terminal".into(),
            visible: true,
            summon_position: None,
            auto_hide_on_deactivate: false,
            pinned_across_workspaces: true,
        }),
        root: crate::Node::panel("terminal-node", "terminal"),
    });
    let mut host = WorkspaceDocumentHost::new(
        catalog,
        [owner, workspace_document("chat", "chat-editor")],
        8,
    )
    .unwrap();
    host.move_pinned_scratchpad(
        &chat,
        0,
        0,
        "terminal",
        &chat,
        "invalidate-redo-terminal-move".into(),
    )
    .unwrap();
    host.undo(&chat, host.snapshot().revision).unwrap();

    host.activate(&chat, &work).unwrap();
    host.transact(
        &work,
        host.snapshot().revision,
        "work-after-transfer-undo".into(),
        [crate::Operation::SetTabPinned {
            panel: "editor".into(),
            pinned: true,
        }],
    )
    .unwrap();
    host.activate(&work, &chat).unwrap();
    let before_redo = host.snapshots();
    assert!(host.redo(&chat, before_redo[&chat].revision).is_err());
    let after_redo = host.snapshots();
    assert_eq!(
        after_redo[&work].document.floating_windows.len(),
        before_redo[&work].document.floating_windows.len()
    );
    assert_eq!(
        after_redo[&chat].document.floating_windows.len(),
        before_redo[&chat].document.floating_windows.len()
    );
    assert!(
        after_redo[&work]
            .document
            .pinned_panels
            .contains(&"editor".into())
    );
}

#[test]
fn pinned_scratchpad_summon_rejects_ambiguous_names_without_switching() {
    let work = WorkspaceId::from("work");
    let chat = WorkspaceId::from("chat");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    catalog.create(chat.clone(), "Chat").unwrap();
    catalog.activate(&chat).unwrap();
    let mut first = workspace_document("work", "work-panel");
    let mut second = workspace_document("chat", "chat-panel");
    for document in [&mut first, &mut second] {
        let panel = format!("{}-scratch", document.workspace.0);
        std::sync::Arc::make_mut(&mut document.panels)
            .push(crate::PanelDescriptor::new(panel.clone(), "Scratch"));
        document.floating_windows.push(crate::FloatingWindow {
            id: format!("{}-window", document.workspace.0).into(),
            geometry: crate::Rect {
                x: 0,
                y: 0,
                width: 300,
                height: 200,
            },
            monitor_id: "primary".into(),
            scale: 1.0,
            z_order_hint: 0,
            picture_in_picture: false,
            scratchpad: Some(crate::ScratchpadConfig {
                name: "duplicate".into(),
                visible: false,
                summon_position: None,
                auto_hide_on_deactivate: false,
                pinned_across_workspaces: true,
            }),
            root: crate::Node::panel(format!("{panel}-node"), panel),
        });
    }
    let mut host = WorkspaceDocumentHost::new(catalog, [first, second], 8).unwrap();
    assert!(
        host.summon_pinned_scratchpad(&chat, "duplicate", "ambiguous-summon".into())
            .is_err()
    );
    assert_eq!(host.active_workspace(), &chat);
    assert_eq!(host.snapshot().revision, 0);
}

#[test]
fn document_host_focus_restore_skips_hidden_scratchpad_panels() {
    let work = WorkspaceId::from("work");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    let mut document = workspace_document("work", "editor");
    std::sync::Arc::make_mut(&mut document.panels)
        .push(crate::PanelDescriptor::new("scratch", "Scratch"));
    document.floating_windows.push(crate::FloatingWindow {
        id: "scratch-window".into(),
        geometry: crate::Rect {
            x: 20,
            y: 20,
            width: 400,
            height: 300,
        },
        monitor_id: "primary".into(),
        scale: 1.0,
        z_order_hint: 0,
        picture_in_picture: false,
        scratchpad: Some(crate::ScratchpadConfig {
            name: "scratch".into(),
            visible: true,
            summon_position: None,
            auto_hide_on_deactivate: false,
            pinned_across_workspaces: false,
        }),
        root: crate::Node::panel("scratch-node", "scratch"),
    });
    let mut host = WorkspaceDocumentHost::new(catalog, [document], 8).unwrap();
    host.record_focus(&work, 0, "editor".into()).unwrap();
    host.record_focus(&work, 0, "scratch".into()).unwrap();

    host.transact(
        &work,
        0,
        "hide-scratchpad-for-focus-restore".into(),
        [crate::Operation::SetScratchpad {
            window: "scratch-window".into(),
            config: Some(crate::ScratchpadConfig {
                name: "scratch".into(),
                visible: false,
                summon_position: None,
                auto_hide_on_deactivate: false,
                pinned_across_workspaces: false,
            }),
        }],
    )
    .unwrap();
    assert_eq!(
        host.focus_restore_candidate(&work, None),
        Some(crate::PanelId::from("editor"))
    );
    assert!(host.record_focus(&work, 1, "scratch".into()).is_err());
}

#[test]
fn document_host_requires_registered_documents_and_rejects_inactive_observations() {
    let work = WorkspaceId::from("work");
    let research = WorkspaceId::from("research");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    catalog.create(research.clone(), "Research").unwrap();
    assert!(
        WorkspaceDocumentHost::new(catalog.clone(), [workspace_document("work", "editor")], 4,)
            .unwrap()
            .activate(&work, &research)
            .is_err()
    );

    let mut host = WorkspaceDocumentHost::new(
        catalog,
        [
            workspace_document("work", "editor"),
            workspace_document("research", "editor"),
        ],
        4,
    )
    .unwrap();
    assert!(
        host.observe_host_event(
            &research,
            0,
            "inactive-focus".into(),
            crate::HostObservation::PanelFocused {
                panel: "editor".into(),
                floating_window: None,
            },
        )
        .is_err()
    );
}

#[test]
fn document_host_replacement_is_revision_bound_workspace_local_and_resets_history() {
    let work = WorkspaceId::from("work");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    let mut host =
        WorkspaceDocumentHost::new(catalog, [workspace_document("work", "editor")], 4).unwrap();
    host.transact(
        &work,
        0,
        "pin-editor".into(),
        [crate::Operation::SetTabPinned {
            panel: "editor".into(),
            pinned: true,
        }],
    )
    .unwrap();
    assert!(
        host.replace_active_document(&work, 0, workspace_document("work", "new-editor"), 4)
            .is_err()
    );
    assert!(
        host.replace_active_document(&work, 1, workspace_document("other", "new-editor"), 4)
            .is_err()
    );
    let snapshot = host
        .replace_active_document(&work, 1, workspace_document("work", "new-editor"), 4)
        .unwrap();
    assert_eq!(snapshot.revision, 2);
    assert_eq!(snapshot.undo_depth, 0);
    assert!(snapshot.document.descriptor(&"new-editor".into()).is_some());
}

#[test]
fn document_host_apply_layout_is_active_workspace_bound_and_undoable() {
    let work = WorkspaceId::from("work");
    let other = WorkspaceId::from("other");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    catalog.create(other, "Other").unwrap();
    let mut work_document = workspace_document("work", "editor");
    std::sync::Arc::make_mut(&mut work_document.panels)
        .push(crate::PanelDescriptor::new("notes", "notes"));
    work_document.root = Some(crate::Node::tabs(
        "work-tabs",
        vec![
            crate::Node::panel("editor-node", "editor"),
            crate::Node::panel("notes-node", "notes"),
        ],
        0,
    ));
    let mut host = WorkspaceDocumentHost::new(
        catalog,
        [work_document.clone(), workspace_document("other", "notes")],
        4,
    )
    .unwrap();
    let mut target = work_document;
    target.root = Some(crate::Node::tabs(
        "work-tabs",
        vec![
            crate::Node::panel("editor-node", "editor"),
            crate::Node::panel("notes-node", "notes"),
        ],
        1,
    ));
    host.apply_layout(0, &target).unwrap();
    assert_eq!(host.snapshot().document.root, target.root);
    assert_eq!(host.snapshot().undo_depth, 1);
    host.undo(&work, 1).unwrap();
    assert_eq!(
        host.snapshot().document.root,
        Some(crate::Node::tabs(
            "work-tabs",
            vec![
                crate::Node::panel("editor-node", "editor"),
                crate::Node::panel("notes-node", "notes"),
            ],
            0,
        ))
    );

    let other_target = workspace_document("other", "notes");
    assert!(host.apply_layout(2, &other_target).is_err());
    assert_eq!(
        host.snapshot().document.workspace,
        WorkspaceId::from("work")
    );
}

#[test]
fn document_host_creates_an_empty_workspace_and_rejects_stale_creation() {
    let work = WorkspaceId::from("work");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    let mut host =
        WorkspaceDocumentHost::new(catalog, [workspace_document("work", "editor")], 4).unwrap();
    assert!(
        host.create_workspace(
            &WorkspaceId::from("stale"),
            WorkspaceId::from("new-room"),
            "New room"
        )
        .is_err()
    );
    let activation = host
        .create_workspace(&work, WorkspaceId::from("new-room"), "New room")
        .unwrap();
    assert_eq!(activation.active_workspace, WorkspaceId::from("new-room"));
    assert_eq!(
        activation.snapshot.document.workspace,
        activation.active_workspace
    );
    assert!(activation.snapshot.document.panels.is_empty());
    assert!(activation.snapshot.document.root.is_none());
    assert_eq!(activation.snapshot.undo_depth, 0);
    host.rename_workspace(&activation.active_workspace, "Research room")
        .unwrap();
    assert_eq!(
        host.catalog().workspaces[&activation.active_workspace].title,
        "Research room"
    );
}

#[test]
fn document_host_archive_switches_to_loaded_workspace_and_can_restore() {
    let work = WorkspaceId::from("work");
    let research = WorkspaceId::from("research");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    catalog.create(research.clone(), "Research").unwrap();
    let mut host = WorkspaceDocumentHost::new(
        catalog,
        [
            workspace_document("work", "editor"),
            workspace_document("research", "notes"),
        ],
        4,
    )
    .unwrap();
    let activation = host.archive_active_workspace(&work).unwrap();
    assert_eq!(activation.active_workspace, research);
    assert!(host.catalog().workspaces[&work].archived);
    assert!(host.archive_active_workspace(&work).is_err());
    assert!(host.restore_workspace(&work).unwrap());
    assert!(!host.catalog().workspaces[&work].archived);
    assert!(!host.restore_workspace(&work).unwrap());
}

#[test]
fn document_host_deletes_only_an_inactive_empty_workspace() {
    let work = WorkspaceId::from("work");
    let mut catalog = WorkspaceCatalog::default();
    catalog.create(work.clone(), "Work").unwrap();
    let mut host =
        WorkspaceDocumentHost::new(catalog, [workspace_document("work", "editor")], 4).unwrap();
    let created = host
        .create_workspace(&work, WorkspaceId::from("empty"), "Empty")
        .unwrap();
    assert!(host.delete_workspace(&created.active_workspace).is_err());
    let activation = host
        .archive_active_workspace(&created.active_workspace)
        .unwrap();
    assert_eq!(activation.active_workspace, work);
    host.delete_workspace(&WorkspaceId::from("empty")).unwrap();
    assert!(
        !host
            .catalog()
            .workspaces
            .contains_key(&WorkspaceId::from("empty"))
    );
    assert!(host.snapshots().contains_key(&WorkspaceId::from("work")));
}

#[test]
fn workspace_catalog_lifecycle_is_atomic_ordered_and_template_aware() {
    let mut catalog = WorkspaceCatalog::default();
    let work = WorkspaceId::from("work");
    let research = WorkspaceId::from("research");
    catalog.create(work.clone(), "Work").unwrap();
    catalog
        .duplicate_layout_template(&work, research.clone(), "Research")
        .unwrap();
    assert_eq!(catalog.active, Some(work.clone()));
    assert_eq!(
        catalog.workspaces[&research].template_source,
        Some(work.clone())
    );
    assert!(catalog.activate(&research).unwrap());
    assert!(catalog.reorder(&research, 0).unwrap());
    catalog.rename(&research, "Research and notes").unwrap();
    catalog.archive(&research).unwrap();
    assert_eq!(catalog.active, Some(work.clone()));
    assert!(catalog.workspaces[&research].archived);
    assert!(catalog.restore(&research).unwrap());

    let before = catalog.clone();
    assert!(catalog.reorder(&research, 99).is_err());
    assert_eq!(catalog, before, "invalid catalog changes are atomic");
    assert!(catalog.to_json().is_ok());
}

#[test]
fn workspace_delete_requires_matching_empty_document_and_persistence_roundtrips() {
    let mut catalog = WorkspaceCatalog::default();
    let work = WorkspaceId::from("work");
    let research = WorkspaceId::from("research");
    catalog.create(work.clone(), "Work").unwrap();
    catalog
        .duplicate_layout_template(&work, research.clone(), "Research")
        .unwrap();
    let occupied = LayoutDocument::new("research-layout", research.clone());
    let mut occupied = occupied;
    occupied.panels = vec![crate::PanelDescriptor::new("editor", "Editor")].into();
    let before = catalog.clone();
    assert!(catalog.delete(&research, &occupied).is_err());
    assert_eq!(catalog, before);

    let empty = LayoutDocument::new("research-layout", research.clone());
    catalog.delete(&research, &empty).unwrap();
    assert_eq!(catalog.order, vec![work.clone()]);
    assert_eq!(catalog.workspaces[&work].template_source, None);

    let directory = std::env::temp_dir().join(format!(
        "doofusdock-workspace-catalog-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    let store = WorkspacePreferencesStore::new(directory.clone(), Default::default());
    save_workspace_catalog(&store, &WorkspaceId::from("application"), &catalog).unwrap();
    assert_eq!(
        load_workspace_catalog(&store, &WorkspaceId::from("application"), 1024 * 1024).unwrap(),
        catalog
    );
    std::fs::remove_dir_all(directory).unwrap();
}
