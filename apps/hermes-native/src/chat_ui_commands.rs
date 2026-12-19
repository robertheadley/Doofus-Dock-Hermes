//! Explicit chat commands for the existing declarative widget and appearance APIs.
//! Commands prepare untrusted model proposals. They never apply changes directly.

use crate::ui_patch::{UiPatchParameters, UiPatchProposal, workspace_edit_prompt};
use crate::widget_compiler::{MAX_WIDGET_ID_BYTES, WidgetPackageRegistry};

const ENVELOPE: &str = "Doofus Code workspace command:\n";

#[derive(Debug, PartialEq, Eq)]
pub enum ChatUiCommand<'a> {
    AppearanceInspect,
    Appearance(&'a str),
    WidgetList,
    WidgetInspect(&'a str),
    WidgetCreate(&'a str),
    WidgetEdit { id: &'a str, request: &'a str },
}

/// The operation requested by the user for the current assistant turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WidgetRequestTarget {
    Unspecified,
    Create,
    Edit(String),
}

/// Only a recognized, complete command envelope can constrain a response.
pub fn widget_request_target(text: &str) -> WidgetRequestTarget {
    let Some(command) = display_command(text) else {
        return WidgetRequestTarget::Unspecified;
    };
    match parse(&command) {
        Ok(Some(ChatUiCommand::WidgetCreate(_))) => WidgetRequestTarget::Create,
        Ok(Some(ChatUiCommand::WidgetEdit { id, .. })) => WidgetRequestTarget::Edit(id.into()),
        _ => WidgetRequestTarget::Unspecified,
    }
}

/// A read-only appearance request cannot authorize a patch card.
pub fn is_appearance_inspection(text: &str) -> bool {
    display_command(text).is_some_and(|command| {
        matches!(parse(&command), Ok(Some(ChatUiCommand::AppearanceInspect)))
    })
}

pub fn guard_appearance_inspection(
    read_only: bool,
    proposal: Option<Result<UiPatchProposal, String>>,
) -> Option<Result<UiPatchProposal, String>> {
    if read_only && proposal.is_some() {
        Some(Err(
            "Appearance inspection is read-only. Use /doofus-ui <request> to propose a change."
                .into(),
        ))
    } else {
        proposal
    }
}

/// Check the candidate against the explicit request before showing install controls.
pub fn check_widget_target(
    target: &WidgetRequestTarget,
    candidate_id: &str,
    installed: bool,
) -> Result<(), String> {
    match target {
        WidgetRequestTarget::Create if installed => {
            Err("The request was to create a new widget, but this ID is already installed.".into())
        }
        WidgetRequestTarget::Edit(id) if id != candidate_id || !installed => {
            Err("The candidate does not match the installed widget requested for editing.".into())
        }
        _ => Ok(()),
    }
}

pub fn parse(text: &str) -> Result<Option<ChatUiCommand<'_>>, String> {
    let text = text.trim();
    let (root, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    if root != "/doofus-ui" && root != "/doofus-widget" {
        return Ok(None);
    }
    if text.chars().count() > 8_100
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(
            "Workspace command is too long or contains unsupported control characters.".into(),
        );
    }
    let rest = rest.trim();
    if root == "/doofus-ui" {
        return if rest.is_empty() {
            Err("Use /doofus-ui <appearance request>.".into())
        } else if rest == "inspect" {
            Ok(Some(ChatUiCommand::AppearanceInspect))
        } else if rest.chars().count() > 2_048 {
            Err("Appearance request must contain at most 2048 characters.".into())
        } else {
            Ok(Some(ChatUiCommand::Appearance(rest)))
        };
    }
    let (operation, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    let args = args.trim();
    let usage = "Use /doofus-widget list, inspect <id>, create <request>, or edit <id> <request>.";
    match operation {
        "list" if args.is_empty() => Ok(Some(ChatUiCommand::WidgetList)),
        "inspect" if valid_widget_id(args) => Ok(Some(ChatUiCommand::WidgetInspect(args))),
        "create" if !args.is_empty() && args.chars().count() <= 8_000 => {
            Ok(Some(ChatUiCommand::WidgetCreate(args)))
        }
        "edit" => {
            let (id, request) = args.split_once(char::is_whitespace).unwrap_or((args, ""));
            let request = request.trim();
            if valid_widget_id(id) && !request.is_empty() && request.chars().count() <= 8_000 {
                Ok(Some(ChatUiCommand::WidgetEdit { id, request }))
            } else {
                Err(usage.into())
            }
        }
        _ => Err(usage.into()),
    }
}

fn valid_widget_id(id: &str) -> bool {
    id.starts_with("user.widget.")
        && id.len() <= MAX_WIDGET_ID_BYTES
        && id.len() > "user.widget.".len()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/' | b':'))
}

/// Ground the request in current canonical declarations. Saved interaction values
/// never enter the prompt. Returned text is retained in normal Hermes history.
pub fn prepare(
    text: &str,
    registry: Option<&WidgetPackageRegistry>,
    appearance: Option<UiPatchParameters>,
    appearance_revision: u64,
) -> Result<Option<String>, String> {
    let Some(command) = parse(text)? else {
        return Ok(None);
    };
    let widget_registry =
        || registry.ok_or_else(|| "The profile widget registry is unavailable.".to_owned());
    let instructions = match command {
        ChatUiCommand::AppearanceInspect => {
            let current = serde_json::to_string(&appearance).map_err(|e| e.to_string())?;
            format!(
                "Inspect the saved workspace appearance using this read-only snapshot. UI revision {appearance_revision}: {current}. \
                 Null means no saved override. Explain the supported spacing, radius, accent, task panel width and sidebar visibility settings. \
                 Do not propose or apply changes. Recovery controls and session state are outside the editable appearance."
            )
        }
        ChatUiCommand::Appearance(request) => {
            workspace_edit_prompt(request, appearance, appearance_revision)?
        }
        ChatUiCommand::WidgetCreate(request) => widget_registry()?.generation_prompt(request)?,
        ChatUiCommand::WidgetEdit { id, request } => {
            widget_registry()?.update_generation_prompt(request, id)?
        }
        ChatUiCommand::WidgetList => {
            let page = widget_registry()?.widget_discovery_page(None, 50, None)?;
            let data = serde_json::to_string(&page)
                .map_err(|e| format!("Encode widget discovery: {e}"))?;
            format!(
                "Describe the installed widgets from this read-only canonical discovery page. Report the registry revision and whether more entries exist. Do not claim changes or emit a widget package.\n{data}"
            )
        }
        ChatUiCommand::WidgetInspect(id) => {
            let inspection = widget_registry()?.inspect_widget(id)?;
            let data = serde_json::to_string(&inspection)
                .map_err(|e| format!("Encode widget inspection: {e}"))?;
            format!(
                "Inspect this installed widget using the read-only canonical declaration below. Explain its structure and bindings. The data values are declared defaults, not current user values. Do not emit a widget package or claim changes.\n{data}"
            )
        }
    };
    let original = serde_json::to_string(text.trim()).map_err(|e| e.to_string())?;
    Ok(Some(format!("{ENVELOPE}{original}\n\n{instructions}")))
}

/// Recover the concise command for display only when the complete generated
/// envelope is present. The full text remains in the persisted conversation.
pub fn display_command(text: &str) -> Option<String> {
    let (raw, instructions) = text.strip_prefix(ENVELOPE)?.split_once("\n\n")?;
    let command: String = serde_json::from_str(raw).ok()?;
    parse(&command).ok()??;
    let known = instructions.starts_with("Prepare a workspace appearance edit for this request:")
        || instructions
            .starts_with("Inspect the saved workspace appearance using this read-only snapshot.")
        || instructions
            .starts_with("Create one reusable declarative widget package for this request:")
        || instructions.starts_with("UPDATE MODE: Modify the installed widget JSON")
        || instructions.starts_with(
            "Describe the installed widgets from this read-only canonical discovery page.",
        )
        || instructions.starts_with(
            "Inspect this installed widget using the read-only canonical declaration below.",
        );
    known.then_some(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_requests_bind_candidates_to_the_requested_identity() {
        let create = prepare("/doofus-ui compact", None, None, 0)
            .unwrap()
            .unwrap();
        assert_eq!(
            widget_request_target(&create),
            WidgetRequestTarget::Unspecified
        );
        assert_eq!(
            widget_request_target("/doofus-widget edit user.widget.a change"),
            WidgetRequestTarget::Unspecified
        );
        let edit = WidgetRequestTarget::Edit("user.widget.a".into());
        assert!(check_widget_target(&edit, "user.widget.a", true).is_ok());
        assert!(check_widget_target(&edit, "user.widget.b", true).is_err());
        assert!(check_widget_target(&edit, "user.widget.a", false).is_err());
        assert!(check_widget_target(&WidgetRequestTarget::Create, "user.widget.a", true).is_err());
        assert!(check_widget_target(&WidgetRequestTarget::Create, "user.widget.a", false).is_ok());
        let envelope = format!(
            "{ENVELOPE}\"/doofus-widget edit user.widget.a change\"\n\nUPDATE MODE: Modify the installed widget JSON"
        );
        assert_eq!(widget_request_target(&envelope), edit);
    }

    #[test]
    fn commands_are_explicit_bounded_and_targeted() {
        assert_eq!(parse("ordinary chat").unwrap(), None);
        assert_eq!(
            parse("/doofus-widget list").unwrap(),
            Some(ChatUiCommand::WidgetList)
        );
        assert_eq!(
            parse("/doofus-widget inspect user.widget.gpu").unwrap(),
            Some(ChatUiCommand::WidgetInspect("user.widget.gpu"))
        );
        assert_eq!(
            parse("/doofus-widget edit user.widget.gpu Add a slider").unwrap(),
            Some(ChatUiCommand::WidgetEdit {
                id: "user.widget.gpu",
                request: "Add a slider"
            })
        );
        assert!(parse("/doofus-widget edit ../../file change").is_err());
        let long_id = format!("user.widget.{}-GPU/Memory:1", "a".repeat(150));
        assert_eq!(
            parse(&format!("/doofus-widget inspect {long_id}")).unwrap(),
            Some(ChatUiCommand::WidgetInspect(&long_id))
        );
        assert!(
            parse(&format!(
                "/doofus-widget inspect user.widget.{}",
                "a".repeat(MAX_WIDGET_ID_BYTES)
            ))
            .is_err()
        );
        assert!(parse("/doofus-widget inspect user.widget.gpu extra").is_err());
        assert!(parse("/doofus-ui").is_err());
        assert!(parse(&format!("/doofus-ui {}", "x".repeat(2049))).is_err());
        assert!(parse("/doofus-ui hello\u{0000}").is_err());
    }

    #[test]
    fn appearance_envelope_is_reviewable_and_preserves_multiline_command() {
        let command = "/doofus-ui Compact spacing\nwith rounded bars";
        let prepared = prepare(command, None, None, 7).unwrap().unwrap();
        assert_eq!(display_command(&prepared).as_deref(), Some(command));
        assert!(prepared.contains("UI revision 7"));
        assert!(prepared.contains("doofus-ui-patch-json"));
        assert!(prepare("/doofus-widget list", None, None, 0).is_err());
        assert!(
            display_command("Doofus Code workspace command:\n\"/doofus-ui hello\"\n\nunknown")
                .is_none()
        );
    }

    #[test]
    fn appearance_inspection_uses_current_revision_without_requesting_a_patch() {
        let prepared = prepare("/doofus-ui inspect", None, None, 19)
            .unwrap()
            .unwrap();
        assert!(prepared.contains("UI revision 19: null"));
        assert!(!prepared.contains("doofus-ui-patch-json"));
        assert_eq!(
            display_command(&prepared).as_deref(),
            Some("/doofus-ui inspect")
        );
        assert_eq!(
            parse("/doofus-ui inspect").unwrap(),
            Some(ChatUiCommand::AppearanceInspect)
        );
        assert!(is_appearance_inspection(&prepared));
        assert!(!is_appearance_inspection("/doofus-ui inspect"));
        assert!(!is_appearance_inspection(
            &prepare("/doofus-ui compact", None, None, 19)
                .unwrap()
                .unwrap()
        ));
        let patch = UiPatchProposal::parse_json(r#"{"schema_version":1,"title":"Compact","summary":"Reduce spacing.","parameters":{"compact_spacing_px":4,"widget_radius_px":6}}"#).unwrap();
        assert!(
            guard_appearance_inspection(true, Some(Ok(patch.clone())))
                .unwrap()
                .is_err()
        );
        assert_eq!(
            guard_appearance_inspection(false, Some(Ok(patch.clone()))),
            Some(Ok(patch))
        );
    }
}
