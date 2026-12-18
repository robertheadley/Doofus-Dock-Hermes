//! Test-only AUD-13 and AUD-17 experiments using the pinned Dock implementations.
use doofusdock_core::{
    LayoutDocument, Node, Operation, Orientation, PanelDescriptor, WorkspaceCatalog,
    WorkspaceDocumentHost, WorkspaceId,
};
use doofusdock_presentation::{
    InverseLayoutConfig, ObservedBoundsNode, infer_box_layout_from_bounds,
};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    hint::black_box,
    sync::Arc,
    time::Instant,
};

#[cfg(windows)]
fn memory() -> Option<(usize, usize)> {
    #[repr(C)]
    struct Counters {
        cb: u32,
        faults: u32,
        peak_working: usize,
        working: usize,
        peak_paged: usize,
        paged: usize,
        peak_nonpaged: usize,
        nonpaged: usize,
        pagefile: usize,
        peak_pagefile: usize,
        private: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut std::ffi::c_void;
    }
    #[link(name = "psapi")]
    unsafe extern "system" {
        fn GetProcessMemoryInfo(
            process: *mut std::ffi::c_void,
            counters: *mut Counters,
            size: u32,
        ) -> i32;
    }
    let mut counters: Counters = unsafe { std::mem::zeroed() };
    counters.cb = std::mem::size_of::<Counters>() as u32;
    let size = counters.cb;
    let ok = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
    (ok != 0).then_some((counters.working, counters.private))
}
#[cfg(not(windows))]
fn memory() -> Option<(usize, usize)> {
    None
}

fn document(workspace: &str, count: usize) -> LayoutDocument {
    let mut doc = LayoutDocument::new(format!("{workspace}-layout"), workspace);
    let mut groups = Vec::new();
    for start in (0..count).step_by(8) {
        let mut panels = Vec::new();
        for i in start..(start + 8).min(count) {
            let id = format!("{workspace}-panel-{i}");
            Arc::make_mut(&mut doc.panels).push(PanelDescriptor::new(id.as_str(), id.as_str()));
            panels.push(Node::panel(format!("{id}-node"), id));
        }
        groups.push(Node::tabs(format!("{workspace}-tabs-{start}"), panels, 0));
    }
    doc.root = Some(if groups.len() == 1 {
        groups.pop().unwrap()
    } else {
        Node::split(
            format!("{workspace}-split"),
            Orientation::Horizontal,
            groups,
            vec![],
        )
    });
    doc
}
fn host(workspaces: usize, panels: usize) -> WorkspaceDocumentHost {
    let mut catalog = WorkspaceCatalog::default();
    let mut docs = Vec::new();
    for i in 0..workspaces {
        let id = format!("workspace-{i}");
        catalog.create(WorkspaceId::from(id.as_str()), &id).unwrap();
        docs.push(document(&id, panels));
    }
    WorkspaceDocumentHost::new(catalog, docs, 32).unwrap()
}
fn median(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[samples.len() / 2]
}
fn percentile95(mut samples: Vec<f64>) -> f64 {
    samples.sort_by(f64::total_cmp);
    samples[((samples.len() * 95).div_ceil(100)).saturating_sub(1)]
}
fn snapshot_time(host: &WorkspaceDocumentHost, all: bool) -> f64 {
    let t = Instant::now();
    for _ in 0..200 {
        if all {
            black_box(host.snapshots());
        } else {
            black_box(host.snapshot());
        }
    }
    t.elapsed().as_secs_f64() * 1000.0 / 200.0
}

#[test]
fn workspace_snapshot_and_replay_preserve_ownership() {
    let mut h = host(2, 16);
    let active = h.active_workspace().clone();
    let before = h.snapshot().document;
    let result = h
        .transact(
            &active,
            0,
            "pin".into(),
            [Operation::SetTabPinned {
                panel: "workspace-0-panel-0".into(),
                pinned: true,
            }],
        )
        .unwrap();
    let pinned = result.document;
    let undone = h.undo(&active, h.snapshot().revision).unwrap().document;
    assert_eq!(undone.root, before.root);
    assert_eq!(undone.pinned_panels, before.pinned_panels);
    let redone = h.redo(&active, h.snapshot().revision).unwrap().document;
    assert_eq!(redone.root, pinned.root);
    assert_eq!(redone.pinned_panels, pinned.pinned_panels);
    assert_eq!(h.snapshots().len(), 2);
    assert!(
        h.transact(
            &WorkspaceId::from("workspace-1"),
            h.snapshot().revision,
            "wrong-owner".into(),
            []
        )
        .is_err()
    );
}

#[test]
#[ignore = "bounded synthetic benchmark; run explicitly"]
fn measure_workspace_and_inverse_layout() {
    let mut workspaces = Vec::new();
    for (count, panels) in [(1, 8), (1, 64), (8, 8), (8, 64)] {
        let mut h = host(count, panels);
        let active = h.active_workspace().clone();
        let mut active_ms = Vec::new();
        let mut all_ms = Vec::new();
        for i in 0..5 {
            let (a, b) = if i % 2 == 0 {
                (snapshot_time(&h, false), snapshot_time(&h, true))
            } else {
                let b = snapshot_time(&h, true);
                let a = snapshot_time(&h, false);
                (a, b)
            };
            active_ms.push(a);
            all_ms.push(b);
        }
        let before = memory();
        let retained: Vec<_> = (0..100).map(|_| h.snapshots()).collect();
        let after = memory();
        let serialized = serde_json::to_vec(&h.snapshot().document).unwrap().len();
        let mut unique_panel_vectors = BTreeSet::new();
        let mut unique_roots = BTreeSet::new();
        for group in &retained {
            for snap in group.values() {
                unique_panel_vectors.insert(Arc::as_ptr(&snap.document.panels) as usize);
                if let Some(root) = &snap.document.root {
                    unique_roots.insert(Arc::as_ptr(root) as usize);
                }
            }
        }
        drop(retained);
        for i in 0..20 {
            h.transact(
                &active,
                h.snapshot().revision,
                format!("pin-{i}").into(),
                [Operation::SetTabPinned {
                    panel: format!("{}-panel-0", active.0).into(),
                    pinned: i % 2 == 0,
                }],
            )
            .unwrap();
        }
        let mut undo = Vec::new();
        let mut redo = Vec::new();
        for _ in 0..20 {
            let t = Instant::now();
            h.undo(&active, h.snapshot().revision).unwrap();
            undo.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        for _ in 0..20 {
            let t = Instant::now();
            h.redo(&active, h.snapshot().revision).unwrap();
            redo.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        workspaces.push(json!({"workspaces":count,"panels_per_workspace":panels,
            "active_snapshot_ms":median(active_ms),"all_snapshots_ms":median(all_ms),
            "retained_snapshot_sets":100,"unique_panel_vectors":unique_panel_vectors.len(),
            "unique_roots":unique_roots.len(),"one_document_serialized_bytes":serialized,
            "process_memory_before_working_private":before,"process_memory_after_working_private":after,
            "undo_p95_ms":percentile95(undo),"redo_p95_ms":percentile95(redo)}));
    }
    let mut geometry = Vec::new();
    for n in [4usize, 16, 64] {
        for scenario in ["clean", "noisy", "rotated_aabb", "degenerate"] {
            let width = (n * 28 + 20) as f32;
            let mut root = ObservedBoundsNode {
                id: "root".into(),
                bounds_px: [0., 0., width, 60.],
                text_block_id: None,
                children: Vec::new(),
            };
            for i in 0..n {
                let (mut x, mut y, mut w, mut h) = (10. + i as f32 * 28., 20., 16., 20.);
                match scenario {
                    "noisy" => {
                        x += ((i * 7 % 5) as f32 - 2.) * 0.35;
                        y += ((i * 3 % 5) as f32 - 2.) * 0.35;
                    }
                    "rotated_aabb" => {
                        let a = 15.0_f32.to_radians();
                        let nw = w * a.cos().abs() + h * a.sin().abs();
                        let nh = w * a.sin().abs() + h * a.cos().abs();
                        x -= (nw - w) / 2.;
                        y -= (nh - h) / 2.;
                        w = nw;
                        h = nh;
                    }
                    "degenerate" if i % 3 == 0 => {
                        w = 0.;
                        h = 0.001;
                    }
                    _ => {}
                }
                root.children.push(ObservedBoundsNode {
                    id: format!("child-{i}"),
                    bounds_px: [x, y, w, h],
                    text_block_id: None,
                    children: Vec::new(),
                });
            }
            for tolerance in [0.1, 2.5] {
                let config = InverseLayoutConfig {
                    axis_tolerance_px: tolerance,
                    gap_tolerance_px: tolerance,
                    padding_tolerance_px: tolerance,
                    ..Default::default()
                };
                let start = Instant::now();
                let result = infer_box_layout_from_bounds("fixture", [width, 60.], &root, &config);
                let elapsed = start.elapsed().as_secs_f64() * 1000.;
                match result {
                    Ok(report) => {
                        let mut max_edges = 0.0_f32;
                        let mut max_components = 0.0_f32;
                        for node in std::iter::once(&root).chain(root.children.iter()) {
                            let r = &report.verified_solution.rects[&node.id];
                            let [x, y, w, h] = node.bounds_px;
                            max_components = max_components
                                .max((r.x - x).abs())
                                .max((r.y - y).abs())
                                .max((r.width - w).abs())
                                .max((r.height - h).abs());
                            max_edges = max_edges
                                .max((r.x - x).abs())
                                .max((r.y - y).abs())
                                .max((r.x + r.width - x - w).abs())
                                .max((r.y + r.height - y - h).abs());
                        }
                        assert!((max_components - report.max_position_error_px).abs() < 0.01);
                        let mut kinds = BTreeMap::new();
                        for note in &report.ambiguities {
                            *kinds.entry(format!("{:?}", note.kind)).or_insert(0usize) += 1;
                        }
                        geometry.push(json!({"children":n,"scenario":scenario,"tolerance_px":tolerance,
                            "status":"ok","elapsed_ms":elapsed,"reported_max_component_error_px":max_components,
                            "independent_max_edge_error_px":max_edges,"mean_component_error_px":report.mean_position_error_px,
                            "ambiguities":kinds}));
                    }
                    Err(e) => geometry.push(
                        json!({"children":n,"scenario":scenario,"tolerance_px":tolerance,
                        "status":"rejected","error":e,"elapsed_ms":elapsed}),
                    ),
                }
            }
        }
    }
    let invalid = ObservedBoundsNode {
        id: "bad".into(),
        bounds_px: [0., 0., f32::NAN, 1.],
        text_block_id: None,
        children: vec![],
    };
    assert!(
        infer_box_layout_from_bounds("invalid", [10., 10.], &invalid, &Default::default()).is_err()
    );
    println!(
        "AUDIT_LAYOUT_BENCH={}",
        json!({"schema_version":1,"workspace":workspaces,"geometry":geometry,
        "method":"Debug build, synthetic nested workspaces; 5 alternating snapshot samples of 200 calls. Undo/redo measured individually. Geometry uses the actual inverse and forward solvers.",
        "limitations":["Windows process working set and private commit include other process allocations and allocator retention.",
            "Snapshot methods have different contracts. Logical serialization size is not retained memory.",
            "Rotations are represented as axis-aligned bounds and cannot recover orientation from a single frame.",
            "Geometry timings are single exploratory samples per fixture. No GPU or physical UI was measured."]})
    );
}
