//! Optional command labels, placements, and shortcut metadata for existing Application IR IDs.
//!
//! These declarations contain presentation only. Command behavior remains in `CommandSpec`,
//! and executable capability handlers remain owned by the host.

use crate::{ApplicationRuntimeCore, CommandSpec};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_COMMAND_PRESENTATIONS: usize = 4096;
pub const MAX_SHORTCUTS_PER_COMMAND: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandPresentationPlacement {
    Menu,
    Toolbar,
    Palette,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandShortcutModifier {
    Ctrl,
    Alt,
    Shift,
    Meta,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case", deny_unknown_fields)]
pub enum CommandShortcutScope {
    Application,
    Window { window_id: String },
    Panel { panel_id: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandShortcutSpec {
    /// Single character or a supported named key such as `Enter`, `Escape`, or `F5`.
    pub key: String,
    #[serde(default)]
    pub modifiers: Vec<CommandShortcutModifier>,
    pub scope: CommandShortcutScope,
}

/// Explicit, presentation-only metadata attached to an existing command ID.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandPresentationSpec {
    pub command_id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    #[serde(default)]
    pub order: i32,
    pub placements: BTreeSet<CommandPresentationPlacement>,
    #[serde(default)]
    pub shortcuts: Vec<CommandShortcutSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandPresentationsFile {
    pub schema_version: u32,
    pub commands: Vec<CommandPresentationSpec>,
}

pub const COMMAND_PRESENTATIONS_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandPresentationAvailability {
    Enabled,
    DisabledPermissionRequired { permission_id: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresentedCommand {
    pub presentation: CommandPresentationSpec,
    pub availability: CommandPresentationAvailability,
}

/// Explicit host observation used to resolve a shortcut without reading UI or OS state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveCommandContext {
    pub app_id: String,
    pub window_id: Option<String>,
    pub panel_id: Option<String>,
}

/// Permission-aware result of resolving a shortcut. This is presentation metadata only;
/// consumers must still dispatch the existing command through the validated runtime path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedCommandShortcut {
    pub command_id: String,
    pub matched_scope: CommandShortcutScope,
    pub availability: CommandPresentationAvailability,
}

/// Validate explicit presentation declarations against existing command IDs.
pub fn validate_command_presentations(
    commands: &[CommandSpec],
    presentations: &[CommandPresentationSpec],
) -> Result<(), String> {
    if presentations.len() > MAX_COMMAND_PRESENTATIONS {
        return Err(format!(
            "Command presentations exceed the {MAX_COMMAND_PRESENTATIONS}-entry limit."
        ));
    }
    let command_ids: BTreeSet<&str> = commands.iter().map(|command| command.id.as_str()).collect();
    let mut seen_commands = BTreeSet::new();
    let mut seen_shortcuts = BTreeSet::new();
    for presentation in presentations {
        if presentation.command_id.trim().is_empty()
            || !seen_commands.insert(presentation.command_id.as_str())
        {
            return Err(format!(
                "Invalid or duplicate command presentation '{}'.",
                presentation.command_id
            ));
        }
        if !command_ids.contains(presentation.command_id.as_str()) {
            return Err(format!(
                "Command presentation references unknown command '{}'.",
                presentation.command_id
            ));
        }
        validate_short_text(&presentation.label, 128, "command label")?;
        if let Some(group) = &presentation.group {
            validate_short_text(group, 128, "command group")?;
        }
        if presentation.placements.is_empty() {
            return Err(format!(
                "Command presentation '{}' must declare at least one placement.",
                presentation.command_id
            ));
        }
        if presentation.shortcuts.len() > MAX_SHORTCUTS_PER_COMMAND {
            return Err(format!(
                "Command '{}' exceeds the {MAX_SHORTCUTS_PER_COMMAND}-shortcut limit.",
                presentation.command_id
            ));
        }
        for shortcut in &presentation.shortcuts {
            let key = canonical_key(&shortcut.key)?;
            validate_shortcut_scope(&shortcut.scope)?;
            let modifiers = canonical_modifiers(&shortcut.modifiers).map_err(|()| {
                format!(
                    "Command '{}' repeats a shortcut modifier.",
                    presentation.command_id
                )
            })?;
            if !seen_shortcuts.insert((shortcut.scope.clone(), modifiers, key.clone())) {
                return Err(format!(
                    "Shortcut '{}' conflicts within its declared scope.",
                    shortcut.key
                ));
            }
        }
    }
    Ok(())
}

/// Build one stable, permission-aware projection for menu, toolbar, or palette consumers.
pub fn project_command_presentations(
    runtime: &ApplicationRuntimeCore,
    presentations: &[CommandPresentationSpec],
    placement: CommandPresentationPlacement,
) -> Result<Vec<PresentedCommand>, String> {
    validate_command_presentations(&runtime.ir.commands, presentations)?;
    let mut result = presentations
        .iter()
        .filter(|presentation| presentation.placements.contains(&placement))
        .map(|presentation| {
            let command = runtime
                .ir
                .commands
                .iter()
                .find(|command| command.id == presentation.command_id)
                .expect("presentation validator requires a declared command");
            let availability = match command.required_permission.as_deref() {
                Some(permission_id) if !runtime.is_permission_authorized(permission_id) => {
                    CommandPresentationAvailability::DisabledPermissionRequired {
                        permission_id: permission_id.to_owned(),
                    }
                }
                _ => CommandPresentationAvailability::Enabled,
            };
            PresentedCommand {
                presentation: presentation.clone(),
                availability,
            }
        })
        .collect::<Vec<_>>();
    result.sort_by(|left, right| {
        left.presentation
            .order
            .cmp(&right.presentation.order)
            .then_with(|| left.presentation.group.cmp(&right.presentation.group))
            .then_with(|| {
                left.presentation
                    .command_id
                    .cmp(&right.presentation.command_id)
            })
    });
    Ok(result)
}

/// Resolve a key chord against explicit active app/window/panel identity.
///
/// The most specific matching scope wins in this order: panel, window, application. A
/// disabled permission-gated command is still returned with its availability so a consumer
/// can present that state; this function never executes a command or supplies its parameters.
pub fn resolve_command_shortcut(
    runtime: &ApplicationRuntimeCore,
    presentations: &[CommandPresentationSpec],
    key: &str,
    modifiers: &[CommandShortcutModifier],
    context: &ActiveCommandContext,
) -> Result<Option<ResolvedCommandShortcut>, String> {
    validate_command_presentations(&runtime.ir.commands, presentations)?;
    validate_short_text(&context.app_id, 128, "active application scope")?;
    if context.app_id != runtime.ir.app_id {
        return Err(format!(
            "Active application '{}' does not match runtime application '{}'.",
            context.app_id, runtime.ir.app_id
        ));
    }
    if let Some(window_id) = &context.window_id {
        validate_short_text(window_id, 128, "active window scope")?;
    }
    if let Some(panel_id) = &context.panel_id {
        validate_short_text(panel_id, 128, "active panel scope")?;
    }
    let key = canonical_key(key)?;
    let modifiers = canonical_modifiers(modifiers)
        .map_err(|()| "Shortcut chord repeats a modifier.".to_owned())?;

    let mut selected: Option<(&CommandPresentationSpec, &CommandShortcutScope, u8)> = None;
    for presentation in presentations {
        for shortcut in &presentation.shortcuts {
            if canonical_key(&shortcut.key)? != key
                || canonical_modifiers(&shortcut.modifiers)
                    .map_err(|()| "Stored shortcut repeats a modifier.".to_owned())?
                    != modifiers
            {
                continue;
            }
            let specificity = match &shortcut.scope {
                CommandShortcutScope::Panel { panel_id }
                    if context.panel_id.as_deref() == Some(panel_id.as_str()) =>
                {
                    3
                }
                CommandShortcutScope::Window { window_id }
                    if context.window_id.as_deref() == Some(window_id.as_str()) =>
                {
                    2
                }
                CommandShortcutScope::Application if context.app_id == runtime.ir.app_id => 1,
                _ => continue,
            };
            if selected.is_none_or(|(_, _, current)| specificity > current) {
                selected = Some((presentation, &shortcut.scope, specificity));
            } else if selected.is_some_and(|(_, _, current)| specificity == current) {
                // Validated declarations make this unreachable for a chord in one scope.
                return Err("Shortcut resolution found an ambiguous matching scope.".into());
            }
        }
    }

    Ok(selected.map(|(presentation, scope, _)| {
        let command = runtime
            .ir
            .commands
            .iter()
            .find(|command| command.id == presentation.command_id)
            .expect("presentation validator requires a declared command");
        let availability = match command.required_permission.as_deref() {
            Some(permission_id) if !runtime.is_permission_authorized(permission_id) => {
                CommandPresentationAvailability::DisabledPermissionRequired {
                    permission_id: permission_id.to_owned(),
                }
            }
            _ => CommandPresentationAvailability::Enabled,
        };
        ResolvedCommandShortcut {
            command_id: presentation.command_id.clone(),
            matched_scope: scope.clone(),
            availability,
        }
    }))
}

fn canonical_modifiers(
    modifiers: &[CommandShortcutModifier],
) -> Result<Vec<CommandShortcutModifier>, ()> {
    let normalized: BTreeSet<_> = modifiers.iter().copied().collect();
    if normalized.len() != modifiers.len() {
        return Err(());
    }
    Ok(normalized.into_iter().collect())
}

fn validate_shortcut_scope(scope: &CommandShortcutScope) -> Result<(), String> {
    match scope {
        CommandShortcutScope::Application => Ok(()),
        CommandShortcutScope::Window { window_id } => {
            validate_short_text(window_id, 128, "shortcut window scope")
        }
        CommandShortcutScope::Panel { panel_id } => {
            validate_short_text(panel_id, 128, "shortcut panel scope")
        }
    }
}

fn validate_short_text(value: &str, max_len: usize, field: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.trim() != value || value.chars().count() > max_len {
        return Err(format!(
            "{field} must be non-empty, trimmed, and at most {max_len} characters."
        ));
    }
    Ok(())
}

fn canonical_key(key: &str) -> Result<String, String> {
    let canonical = key.trim().to_ascii_uppercase();
    if canonical.is_empty() || canonical.len() > 24 || !canonical.is_ascii() {
        return Err("Shortcut key must be a bounded ASCII key name.".into());
    }
    let single = canonical.len() == 1 && canonical.as_bytes()[0].is_ascii_alphanumeric();
    let named = matches!(
        canonical.as_str(),
        "ENTER"
            | "ESCAPE"
            | "SPACE"
            | "TAB"
            | "BACKSPACE"
            | "DELETE"
            | "INSERT"
            | "HOME"
            | "END"
            | "PAGEUP"
            | "PAGEDOWN"
            | "ARROWUP"
            | "ARROWDOWN"
            | "ARROWLEFT"
            | "ARROWRIGHT"
            | "F1"
            | "F2"
            | "F3"
            | "F4"
            | "F5"
            | "F6"
            | "F7"
            | "F8"
            | "F9"
            | "F10"
            | "F11"
            | "F12"
            | "F13"
            | "F14"
            | "F15"
            | "F16"
            | "F17"
            | "F18"
            | "F19"
            | "F20"
            | "F21"
            | "F22"
            | "F23"
            | "F24"
    );
    if !single && !named {
        return Err(format!("Unsupported shortcut key '{key}'."));
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ApplicationIr, CommandSpec, ErrorRecoveryPolicy, LayoutIr, LayoutNodeSpec, LayoutSlotKind,
        PermissionManifestEntry, PermissionPolicy, ResponsivePolicy, StateValueType,
    };
    use doofus_ucm::{
        ApplicationDomain, CapabilityResolutionPlan, EvidenceLedger, SemanticApplicationSpec,
        SensitivityClass,
    };

    fn app_ir() -> ApplicationIr {
        ApplicationIr {
            schema_version: crate::APPLICATION_IR_SCHEMA_VERSION,
            app_id: "commands".into(),
            name: "Commands".into(),
            version: "1".into(),
            theme_id: "default".into(),
            layout_ir: LayoutIr {
                schema_version: 1,
                layout_id: "layout".into(),
                workspace_title: "Commands".into(),
                reference_dimensions: [640, 480],
                source_sha256: String::new(),
                evidence: vec![],
                root: LayoutNodeSpec {
                    id: "main".into(),
                    kind: LayoutSlotKind::Panel,
                    orientation: None,
                    weights: vec![],
                    title: Some("Main".into()),
                    panel_id: Some("main".into()),
                    semantic_region_id: None,
                    responsive: ResponsivePolicy::default(),
                    children: vec![],
                },
            },
            semantic_spec: SemanticApplicationSpec {
                schema_version: 1,
                app_id: "commands".into(),
                inferred_domain: ApplicationDomain::Utility,
                declared_domain: None,
                subdomain: None,
                secondary_domains: vec![],
                domain_confidence: 1.0,
                purpose: "Command presentation tests".into(),
                regions: vec![],
                components: vec![],
                actions: vec![],
                workflows: vec![],
                ambiguities: vec![],
                evidence_ledger: EvidenceLedger::default(),
            },
            capability_plan: CapabilityResolutionPlan {
                app_id: "commands".into(),
                target_toolkit: "egui".into(),
                resolutions: vec![],
                ordered_steps: vec![],
                unresolved_gaps: vec![],
                restricted_requirements: vec![],
            },
            state_fields: vec![],
            state_machines: vec![],
            commands: vec![
                CommandSpec {
                    id: "cmd.open".into(),
                    target_capability_id: None,
                    parameter_type: None,
                    required_permission: None,
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::FailVisible,
                },
                CommandSpec {
                    id: "cmd.delete".into(),
                    target_capability_id: None,
                    parameter_type: Some(StateValueType::String),
                    required_permission: Some("delete".into()),
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::FailVisible,
                },
            ],
            events: vec![],
            data_flow_nodes: vec![],
            data_flow_edges: vec![],
            bindings: vec![],
            permissions: vec![PermissionManifestEntry {
                permission_id: "delete".into(),
                sensitivity: SensitivityClass::Destructive,
                policy: PermissionPolicy::PromptRequired,
                justification: "Delete a resource".into(),
            }],
            provenance: vec![],
            screenshot_ir: None,
        }
    }

    fn presentation(command_id: &str, order: i32, key: &str) -> CommandPresentationSpec {
        CommandPresentationSpec {
            command_id: command_id.into(),
            label: command_id.into(),
            group: Some("File".into()),
            order,
            placements: BTreeSet::from([
                CommandPresentationPlacement::Menu,
                CommandPresentationPlacement::Palette,
            ]),
            shortcuts: vec![CommandShortcutSpec {
                key: key.into(),
                modifiers: vec![CommandShortcutModifier::Ctrl],
                scope: CommandShortcutScope::Application,
            }],
        }
    }

    #[test]
    fn presentation_validation_rejects_unknown_and_duplicate_commands_or_shortcuts() {
        let ir = app_ir();
        let mut unknown = presentation("cmd.missing", 0, "O");
        assert!(validate_command_presentations(&ir.commands, &[unknown.clone()]).is_err());
        unknown.command_id = "cmd.open".into();
        assert!(
            validate_command_presentations(&ir.commands, &[unknown.clone(), unknown.clone()])
                .is_err()
        );
        let conflict = presentation("cmd.delete", 1, "o");
        assert!(validate_command_presentations(&ir.commands, &[unknown, conflict]).is_err());
    }

    #[test]
    fn shortcut_scope_and_modifiers_are_validated_deterministically() {
        let ir = app_ir();
        let open = presentation("cmd.open", 0, "O");
        let mut delete = presentation("cmd.delete", 1, "o");
        delete.shortcuts[0].scope = CommandShortcutScope::Window {
            window_id: "window-1".into(),
        };
        assert!(validate_command_presentations(&ir.commands, &[open.clone(), delete]).is_ok());
        let mut duplicated_modifier = open;
        duplicated_modifier.shortcuts[0]
            .modifiers
            .push(CommandShortcutModifier::Ctrl);
        assert!(validate_command_presentations(&ir.commands, &[duplicated_modifier]).is_err());
    }

    #[test]
    fn projection_sorts_and_disables_ungranted_permission_commands() {
        let runtime = ApplicationRuntimeCore::from_ir(app_ir()).unwrap();
        let open = presentation("cmd.open", 2, "O");
        let delete = presentation("cmd.delete", 1, "D");
        let projected = project_command_presentations(
            &runtime,
            &[open, delete],
            CommandPresentationPlacement::Menu,
        )
        .unwrap();
        assert_eq!(projected[0].presentation.command_id, "cmd.delete");
        assert_eq!(
            projected[0].availability,
            CommandPresentationAvailability::DisabledPermissionRequired {
                permission_id: "delete".into()
            }
        );
        assert_eq!(
            projected[1].availability,
            CommandPresentationAvailability::Enabled
        );
        assert!(
            project_command_presentations(&runtime, &[], CommandPresentationPlacement::Toolbar)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn shortcut_resolution_prefers_panel_then_window_then_application() {
        let mut ir = app_ir();
        ir.commands.push(CommandSpec {
            id: "cmd.panel".into(),
            target_capability_id: None,
            parameter_type: None,
            required_permission: None,
            async_execution: false,
            cancellable: false,
            error_recovery: ErrorRecoveryPolicy::FailVisible,
        });
        let runtime = ApplicationRuntimeCore::from_ir(ir).unwrap();
        let app = presentation("cmd.open", 0, "k");
        let mut window = presentation("cmd.delete", 0, "K");
        let mut panel = presentation("cmd.panel", 0, "k");
        window.shortcuts[0].scope = CommandShortcutScope::Window {
            window_id: "window-1".into(),
        };
        panel.shortcuts[0].scope = CommandShortcutScope::Panel {
            panel_id: "panel-1".into(),
        };
        let mut context = ActiveCommandContext {
            app_id: "commands".into(),
            window_id: Some("window-1".into()),
            panel_id: Some("panel-1".into()),
        };
        let chord = [CommandShortcutModifier::Ctrl];
        let presentations = vec![app.clone(), window.clone(), panel.clone()];
        let resolved = resolve_command_shortcut(&runtime, &presentations, "K", &chord, &context)
            .unwrap()
            .unwrap();
        assert_eq!(resolved.command_id, "cmd.panel");
        assert_eq!(
            resolved.matched_scope,
            CommandShortcutScope::Panel {
                panel_id: "panel-1".into()
            }
        );

        context.panel_id = None;
        let resolved = resolve_command_shortcut(
            &runtime,
            &presentations,
            "k",
            &[CommandShortcutModifier::Ctrl],
            &context,
        )
        .unwrap()
        .unwrap();
        assert_eq!(resolved.command_id, "cmd.delete");
        assert_eq!(
            resolved.matched_scope,
            CommandShortcutScope::Window {
                window_id: "window-1".into()
            }
        );

        context.window_id = None;
        let resolved = resolve_command_shortcut(
            &runtime,
            &presentations,
            "k",
            &[CommandShortcutModifier::Ctrl],
            &context,
        )
        .unwrap()
        .unwrap();
        assert_eq!(resolved.command_id, "cmd.open");
        assert_eq!(resolved.matched_scope, CommandShortcutScope::Application);

        assert!(
            resolve_command_shortcut(&runtime, &[], "k", &chord, &context)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn shortcut_resolution_returns_permission_state_and_rejects_wrong_app_context() {
        let runtime = ApplicationRuntimeCore::from_ir(app_ir()).unwrap();
        let mut delete = presentation("cmd.delete", 0, "D");
        delete.shortcuts[0].scope = CommandShortcutScope::Panel {
            panel_id: "details".into(),
        };
        let context = ActiveCommandContext {
            app_id: "commands".into(),
            window_id: Some("main-window".into()),
            panel_id: Some("details".into()),
        };
        let resolved = resolve_command_shortcut(
            &runtime,
            &[delete.clone()],
            "d",
            &[CommandShortcutModifier::Ctrl],
            &context,
        )
        .unwrap()
        .unwrap();
        assert_eq!(resolved.command_id, "cmd.delete");
        assert_eq!(
            resolved.availability,
            CommandPresentationAvailability::DisabledPermissionRequired {
                permission_id: "delete".into()
            }
        );
        assert!(
            resolve_command_shortcut(
                &runtime,
                &[delete],
                "d",
                &[CommandShortcutModifier::Ctrl],
                &ActiveCommandContext {
                    app_id: "another-app".into(),
                    window_id: None,
                    panel_id: None,
                },
            )
            .is_err()
        );
        assert!(
            resolve_command_shortcut(
                &runtime,
                &[],
                "d",
                &[CommandShortcutModifier::Ctrl, CommandShortcutModifier::Ctrl],
                &context,
            )
            .is_err()
        );
    }
}
