//! Demonstrate non-audio automation through Application IR and its runtime binding.

use doofusdock_core::ucm::{
    ApplicationDomain, CapabilityResolutionPlan, EvidenceLedger, SemanticApplicationSpec,
    SemanticUnit,
};
use doofusdock_core::{
    APPLICATION_IR_SCHEMA_VERSION, ApplicationIr, ApplicationRuntimeCore, AutomationInterpolation,
    ControlBindingSpec, LayoutIr, LayoutNodeSpec, LayoutSlotKind, NumericAutomationKeyframe,
    NumericAutomationLane, NumericControlMappingSpec, NumericMappingCurve, NumericValueMappingSpec,
    ResponsivePolicy, StateFieldSpec, StateValue, StateValueType, StreamClock,
};

fn main() -> Result<(), String> {
    let app_id = "display-settings";
    let ir = ApplicationIr {
        schema_version: APPLICATION_IR_SCHEMA_VERSION,
        app_id: app_id.into(),
        name: "Display Settings".into(),
        version: "1.0.0".into(),
        theme_id: "doofusdock-default".into(),
        layout_ir: LayoutIr {
            schema_version: 1,
            layout_id: "display-settings-layout".into(),
            workspace_title: "Display Settings".into(),
            reference_dimensions: [480, 320],
            source_sha256: String::new(),
            evidence: vec![],
            root: LayoutNodeSpec {
                id: "display-settings-root".into(),
                kind: LayoutSlotKind::Panel,
                orientation: None,
                weights: vec![],
                title: Some("Display Settings".into()),
                panel_id: Some("display-settings-main".into()),
                semantic_region_id: None,
                responsive: ResponsivePolicy::default(),
                children: vec![],
            },
        },
        semantic_spec: SemanticApplicationSpec {
            schema_version: 1,
            app_id: app_id.into(),
            inferred_domain: ApplicationDomain::Utility,
            declared_domain: None,
            subdomain: None,
            secondary_domains: vec![],
            domain_confidence: 1.0,
            purpose: "Demonstrate an application-owned display brightness setting.".into(),
            regions: vec![],
            components: vec![],
            actions: vec![],
            workflows: vec![],
            ambiguities: vec![],
            evidence_ledger: EvidenceLedger::default(),
        },
        capability_plan: CapabilityResolutionPlan {
            app_id: app_id.into(),
            target_toolkit: "egui".into(),
            resolutions: vec![],
            ordered_steps: vec![],
            unresolved_gaps: vec![],
            restricted_requirements: vec![],
        },
        state_fields: vec![StateFieldSpec {
            id: "display.brightness_percent".into(),
            value_type: StateValueType::Float,
            unit: SemanticUnit::Percent,
            default_value: StateValue::Float(20.0),
            min_value: Some(0.0),
            max_value: Some(100.0),
            persistent: true,
            read_only: false,
        }],
        state_machines: vec![],
        commands: vec![],
        events: vec![],
        data_flow_nodes: vec![],
        data_flow_edges: vec![],
        bindings: vec![ControlBindingSpec {
            control_id: "display.brightness".into(),
            panel_id: "display-settings-main".into(),
            component_kind: "horizontal_fader".into(),
            label: "Brightness".into(),
            state_field_id: Some("display.brightness_percent".into()),
            on_trigger_command: None,
            on_change_command: None,
            two_way: true,
            loop_guard_max_depth: 1,
        }],
        permissions: vec![],
        provenance: vec![],
        screenshot_ir: None,
    };
    let mapping = NumericControlMappingSpec {
        control_id: "display.brightness".into(),
        mapping: NumericValueMappingSpec {
            unit: SemanticUnit::Percent,
            output_min: 0.0,
            output_max: 100.0,
            curve: NumericMappingCurve::Linear,
        },
    };
    let lane = NumericAutomationLane::new(
        "display.brightness",
        vec![
            NumericAutomationKeyframe {
                clock: StreamClock::Frames {
                    index: 0,
                    rate_hz: 60.0,
                },
                normalized_value: 0.2,
                interpolation_to_next: AutomationInterpolation::Linear,
            },
            NumericAutomationKeyframe {
                clock: StreamClock::Frames {
                    index: 600,
                    rate_hz: 60.0,
                },
                normalized_value: 0.8,
                interpolation_to_next: AutomationInterpolation::Hold,
            },
        ],
    )?;
    let mut runtime = ApplicationRuntimeCore::from_ir(ir)?;
    let updated = runtime
        .apply_numeric_automation(
            std::slice::from_ref(&mapping),
            std::slice::from_ref(&lane),
            StreamClock::Frames {
                index: 300,
                rate_hz: 60.0,
            },
            false,
        )
        .map_err(|error| error.to_string())?;
    let brightness = match runtime.get_state("display.brightness_percent") {
        Some(StateValue::Float(value)) => *value,
        other => {
            return Err(format!(
                "Brightness runtime state had unexpected value: {other:?}"
            ));
        }
    };
    if updated != ["display.brightness_percent"] || (brightness - 50.0).abs() > 1e-12 {
        return Err(format!(
            "Expected one brightness field update to 50%, got {updated:?} and {brightness}%.",
        ));
    }
    println!("brightness_percent={brightness:.1}");
    Ok(())
}
