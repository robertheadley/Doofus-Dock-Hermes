//! Capability-driven semantic and visual verification harness (P7).
//!
//! Validates rendered `egui` / `AccessKit` outputs against `doofus-ucm`
//! `CapabilitySpec` contracts and emits `Verified` `EvidenceClaim` records.

use accesskit::{Role, TreeUpdate};
use doofus_ucm::{
    CapabilitySpec, EvidenceClaim, EvidenceRecord, EvidenceSourceKind, EvidenceStatus,
};

/// Verify that an emitted AccessKit `TreeUpdate` satisfies a `CapabilitySpec`'s
/// accessibility role, non-empty label, and minimum hit-target bounds.
pub fn verify_accesskit_component_contract(
    spec: &CapabilitySpec,
    update: &TreeUpdate,
    expected_label_substring: &str,
) -> Result<EvidenceClaim, String> {
    spec.validate()?;
    let expected_role = spec
        .contracts
        .accessibility
        .role
        .as_deref()
        .ok_or_else(|| format!("Capability '{}' declares no accessibility role.", spec.id))?;
    let target_role = parse_accesskit_role(expected_role)?;

    let matching = update
        .nodes
        .iter()
        .find(|(_, node)| {
            node.role() == target_role
                && node
                    .label()
                    .is_some_and(|l| l.contains(expected_label_substring))
        })
        .ok_or_else(|| {
            format!(
                "No AccessKit node found for '{}' with role '{expected_role}' and label containing '{expected_label_substring}'.",
                spec.id
            )
        })?;

    if let Some([min_w, min_h]) = spec.contracts.constraints.min_hit_target_px
        && let Some(bounds) = matching.1.bounds()
    {
        let w = bounds.x1 - bounds.x0;
        let h = bounds.y1 - bounds.y0;
        if w < min_w || h < min_h {
            return Err(format!(
                "Component '{}' hit target ({w:.1}x{h:.1}) is smaller than minimum ({min_w:.1}x{min_h:.1}).",
                spec.id
            ));
        }
    }

    Ok(EvidenceClaim {
        claim: spec.id.clone(),
        status: EvidenceStatus::Verified,
        confidence: Some(1.0),
        evidence: vec![EvidenceRecord {
            kind: EvidenceSourceKind::ImplementationTest,
            asset_digest: spec.content_sha256().ok(),
            bounds: matching
                .1
                .bounds()
                .map(|b| [b.x0, b.y0, b.x1 - b.x0, b.y1 - b.y0]),
            detector: Some("doofusdock-render-egui::ucm_contract".into()),
            detector_version: Some(env!("CARGO_PKG_VERSION").into()),
            license: Some("MIT".into()),
            detail: format!(
                "Verified AccessKit role={expected_role} label={expected_label_substring}"
            ),
        }],
    })
}

fn parse_accesskit_role(role: &str) -> Result<Role, String> {
    match role {
        "tab" => Ok(Role::Tab),
        "tablist" => Ok(Role::TabList),
        "button" => Ok(Role::Button),
        "splitter" => Ok(Role::Splitter),
        "group" => Ok(Role::Group),
        "window" => Ok(Role::Window),
        other => Err(format!("Unsupported UCM accessibility role '{other}'.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chrome::PanelChromeStyle;
    use crate::tabs::{TabStripItem, TabStripState, tab_strip};
    use doofusdock_core::discover_doofusdock_capabilities;
    use egui::{Color32, FontId, Rect, Vec2};

    #[test]
    fn tab_strip_satisfies_ucm_docking_tab_contract() {
        let lib = discover_doofusdock_capabilities().unwrap();
        let tab_spec = lib.get("ui.docking.tab").unwrap();

        let context = egui::Context::default();
        context.enable_accesskit();
        let items = [TabStripItem {
            title: "Project A",
            accessible_label: "Project A",
            icon: None,
            modified: false,
            pinned: false,
            closable: true,
            multi_selected: false,
        }];
        let mut state = TabStripState::default();
        let style = PanelChromeStyle {
            titlebar: Color32::DARK_GRAY,
            title: Color32::WHITE,
            control: Color32::GRAY,
            control_hover: Color32::LIGHT_BLUE,
            control_text: Color32::WHITE,
            control_border: Color32::BLACK,
            focus: Color32::YELLOW,
            corner_radius: 3.0,
            font: FontId::proportional(14.0),
        };
        let mut output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    Vec2::new(320.0, 36.0),
                )),
                ..Default::default()
            },
            &mut |ui: &mut egui::Ui| {
                let id = ui.scope_id().with("ucm-contract-tabs");
                tab_strip(
                    ui,
                    id,
                    Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(320.0, 32.0)),
                    &items,
                    0,
                    &mut state,
                    &style,
                );
            },
        );
        let update = output
            .platform_output
            .accesskit_update
            .take()
            .expect("tab_strip emits AccessKit update");
        let claim = verify_accesskit_component_contract(tab_spec, &update, "Project A").unwrap();
        assert_eq!(claim.status, EvidenceStatus::Verified);
        output.textures_delta.clear();
    }
}
