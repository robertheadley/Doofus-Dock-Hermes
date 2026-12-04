//! The chat composer's model button owns the entire picker. Gateway policy
//! and draft ownership stay in the app; this widget only returns a choice.

use crate::gateway::ModelOptionProvider;
use egui::{
    PopupCloseBehavior, Response, RichText, Ui,
    containers::menu::{MenuButton, MenuConfig},
};
use std::collections::BTreeSet;

pub(crate) struct Picker<'a> {
    pub model: &'a str,
    pub provider: &'a str,
    pub providers: &'a [ModelOptionProvider],
    pub loading: bool,
    pub error: Option<&'a str>,
    pub profile_default_selected: Option<bool>,
    pub reasoning: Option<Reasoning<'a>>,
    pub confirmation: Option<&'a str>,
}

pub(crate) struct Reasoning<'a> {
    pub effort: &'a str,
    pub label: &'a str,
    pub can_disable: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    Model {
        model: String,
        provider: String,
        custom: bool,
    },
    Reasoning(String),
    UseDefault,
    Retry,
    Confirm,
    Cancel,
}

impl Picker<'_> {
    pub(crate) fn show(
        &self,
        ui: &mut Ui,
        custom_input: &mut String,
    ) -> (Response, Option<Choice>) {
        let label = if self.provider.is_empty() {
            self.model.to_owned()
        } else {
            format!("{} · {}", self.model, self.provider)
        };
        let accessible = if self.profile_default_selected.is_some() {
            "Choose model for the new Hermes chat".into()
        } else {
            format!("Choose model for this chat session · {label}")
        };
        let (response, menu) = MenuButton::new(format!("Model · {label}"))
            .config(
                MenuConfig::new()
                    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                    .style(|style: &mut egui::Style| {
                        if let Some(theme) = crate::workbench_theme::active() {
                            theme.apply_paper(style);
                        }
                    }),
            )
            .ui(ui, |ui| self.contents(ui, custom_input));
        (
            response.accessible_name(accessible),
            menu.and_then(|menu| menu.inner),
        )
    }

    fn contents(&self, ui: &mut Ui, custom_input: &mut String) -> Option<Choice> {
        let width = (ui.ctx().content_rect().width() - 24.0).clamp(120.0, 380.0);
        ui.set_max_width(width);
        ui.set_min_width(width.min(260.0));

        if let Some(theme) = crate::workbench_theme::active() {
            egui::Frame::new()
                .fill(theme.title)
                .stroke(egui::Stroke::new(1.0, theme.border))
                .inner_margin(egui::Margin::symmetric(7, 4))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(
                        RichText::new("Model Selector")
                            .monospace()
                            .strong()
                            .color(theme.title_text),
                    );
                });
        }
        if let Some(message) = self.confirmation {
            ui.colored_label(ui.visuals().warn_fg_color, message);
            if ui
                .button("Confirm model switch")
                .accessible_name("Confirm guarded model switch")
                .clicked()
            {
                ui.close();
                return Some(Choice::Confirm);
            }
            if ui.small_button("Cancel").clicked() {
                ui.close();
                return Some(Choice::Cancel);
            }
            return None;
        }

        if self.loading {
            ui.label("Loading configured models…");
        }
        if let Some(error) = self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
            if ui.button("Retry model list").clicked() {
                return Some(Choice::Retry);
            }
        }

        let choice = (|| {
            if let Some(selected) = self.profile_default_selected
                && ui
                    .selectable_label(selected, "Use Hermes default")
                    .clicked()
            {
                return Some(Choice::UseDefault);
            }

            let height = (ui.ctx().content_rect().height() * 0.4).clamp(80.0, 260.0);
            let models = egui::ScrollArea::vertical()
                .max_height(height)
                .show(ui, |ui| {
                    let mut seen = BTreeSet::new();
                    let duplicate_ids: BTreeSet<_> = self
                        .providers
                        .iter()
                        .flat_map(|provider| &provider.models)
                        .filter(|model| !seen.insert(model.as_str()))
                        .map(String::as_str)
                        .collect();
                    for provider in self.providers {
                        ui.label(RichText::new(&provider.name).strong());
                        for model in &provider.models {
                            let active = model == self.model
                                && (provider.slug == self.provider
                                    || provider.name == self.provider);
                            let pick = ui.selectable_label(active, model);
                            let pick = if self.profile_default_selected.is_some()
                                || duplicate_ids.contains(model.as_str())
                            {
                                pick.accessible_name(format!(
                                    "Select model {model} from provider {}",
                                    provider.slug
                                ))
                            } else {
                                pick
                            };
                            if pick
                                .on_hover_text(format!("Use {model} from {}", provider.name))
                                .clicked()
                            {
                                return Some(Choice::Model {
                                    model: model.clone(),
                                    provider: provider.slug.clone(),
                                    custom: false,
                                });
                            }
                        }
                    }

                    None
                })
                .inner;
            if models.is_some() {
                return models;
            }

            if !self.providers.is_empty() || self.reasoning.is_some() {
                ui.separator();
            }
            if !self.providers.is_empty() {
                let section = ui.collapsing("Add custom model…", |ui| {
                    ui.label("Enter a model ID supported by a configured provider");
                    ui.text_edit_singleline(custom_input)
                        .accessible_name("Custom model ID");
                    let candidate = custom_model_candidate_native(custom_input, self.providers)?;
                    let mut providers: Vec<_> = self
                        .providers
                        .iter()
                        .filter(|provider| !provider.models.is_empty())
                        .collect();
                    providers.sort_by_key(|provider| {
                        provider.slug != self.provider && provider.name != self.provider
                    });
                    for provider in providers {
                        if ui
                            .button(format!("Use {candidate} · {}", provider.name))
                            .clicked()
                        {
                            return Some(Choice::Model {
                                model: candidate,
                                provider: provider.slug.clone(),
                                custom: true,
                            });
                        }
                    }
                    None
                });
                if let Some(choice) = section.body_returned.flatten() {
                    return Some(choice);
                }
            }

            if let Some(reasoning) = &self.reasoning {
                let section = ui.collapsing(format!("Reasoning · {}", reasoning.label), |ui| {
                    let is_new_chat = self.profile_default_selected.is_some();
                    let mut picked = None;
                    ui.horizontal_wrapped(|ui| {
                        for (effort, label) in [
                            ("default", "Hermes default"),
                            ("none", "Off"),
                            ("minimal", "Minimal"),
                            ("low", "Low"),
                            ("medium", "Medium"),
                            ("high", "High"),
                            ("xhigh", "Extra high"),
                            ("max", "Max"),
                            ("ultra", "Ultra"),
                        ] {
                            if (effort == "default" && !is_new_chat)
                                || (effort == "none" && !reasoning.can_disable)
                            {
                                continue;
                            }
                            let accessible = if is_new_chat {
                                format!("Set new chat reasoning to {label}")
                            } else {
                                format!("Set reasoning effort to {label}")
                            };
                            if ui
                                .selectable_label(reasoning.effort == effort, label)
                                .accessible_name(accessible)
                                .clicked()
                            {
                                picked = Some(Choice::Reasoning(effort.into()));
                            }
                        }
                    });
                    picked
                });
                if let Some(choice) = section.body_returned.flatten() {
                    return Some(choice);
                }
            }
            None
        })();
        if choice.is_some() {
            ui.close();
        }
        choice
    }
}

fn custom_model_slug_native(value: &str) -> Option<String> {
    let slug = value.trim();
    if slug.is_empty()
        || slug.len() > 1024
        || slug.chars().any(char::is_whitespace)
        || slug.chars().any(char::is_control)
    {
        return None;
    }
    Some(slug.to_owned())
}

pub(crate) fn custom_model_candidate_native(
    value: &str,
    providers: &[crate::gateway::ModelOptionProvider],
) -> Option<String> {
    let slug = custom_model_slug_native(value)?;
    if providers.iter().any(|provider| {
        provider
            .models
            .iter()
            .any(|model| model.eq_ignore_ascii_case(&slug))
    }) {
        None
    } else {
        Some(slug)
    }
}

#[cfg(all(test, feature = "agent-automation"))]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use std::{cell::RefCell, collections::BTreeMap};

    #[test]
    fn composer_picker_keeps_custom_models_and_reasoning_inside_one_menu() {
        let provider = ModelOptionProvider {
            slug: "example".into(),
            name: "Example".into(),
            api_url: None,
            authenticated: Some(true),
            models: vec!["example-model".into(), "other-model".into()],
            capabilities: BTreeMap::new(),
        };
        let picker = Picker {
            model: "example-model",
            provider: "example",
            providers: &[provider],
            loading: false,
            error: None,
            profile_default_selected: None,
            reasoning: Some(Reasoning {
                effort: "high",
                label: "High",
                can_disable: false,
            }),
            confirmation: None,
        };
        let chosen = RefCell::new(None);
        let mut input = "team/custom".to_owned();
        let mut ui = egui_kittest::Harness::builder()
            .with_size(egui::vec2(700.0, 650.0))
            .build_ui(|ui| {
                let (_, choice) = picker.show(ui, &mut input);
                if choice.is_some() {
                    *chosen.borrow_mut() = choice;
                }
            });
        ui.run();
        let model = "Choose model for this chat session · example-model · example";
        assert!(ui.query_by_label("Add custom model…").is_none());
        assert!(ui.query_by_label("Reasoning · High").is_none());
        ui.get_by_label(model).click();
        ui.run();
        assert!(ui.query_by_label("Model Selector").is_some());
        assert!(ui.query_by_label("other-model").is_some());
        ui.get_by_label("Add custom model…").click();
        ui.run_steps(15);
        assert!(ui.query_by_label("Custom model ID").is_some());
        assert!(ui.query_by_label("other-model").is_some());
        ui.get_by_label("Use team/custom · Example").click();
        ui.run();
        assert_eq!(
            chosen.borrow_mut().take(),
            Some(Choice::Model {
                model: "team/custom".into(),
                provider: "example".into(),
                custom: true,
            })
        );
        ui.get_by_label(model).click();
        ui.run();
        ui.get_by_label("Reasoning · High").click();
        ui.run_steps(15);
        assert!(ui.query_by_label("Set reasoning effort to Off").is_none());
        ui.get_by_label("Set reasoning effort to Low").click();
        ui.run();
        assert_eq!(
            chosen.borrow_mut().take(),
            Some(Choice::Reasoning("low".into()))
        );
    }

    #[test]
    fn confirmation_uses_the_same_model_button_and_blocks_other_picker_choices() {
        let picker = Picker {
            model: "current",
            provider: "example",
            providers: &[],
            loading: false,
            error: None,
            profile_default_selected: None,
            reasoning: None,
            confirmation: Some("Review this switch"),
        };
        let chosen = RefCell::new(None);
        let mut input = String::new();
        let mut ui = egui_kittest::Harness::builder().build_ui(|ui| {
            let (_, choice) = picker.show(ui, &mut input);
            if choice.is_some() {
                *chosen.borrow_mut() = choice;
            }
        });
        ui.run();
        assert!(ui.query_by_label("Confirm guarded model switch").is_none());
        ui.get_by_label("Choose model for this chat session · current · example")
            .click();
        ui.run();
        assert!(ui.query_by_label("Review this switch").is_some());
        assert!(ui.query_by_label("Add custom model…").is_none());
        ui.get_by_label("Confirm guarded model switch").click();
        ui.run();
        assert_eq!(chosen.borrow_mut().take(), Some(Choice::Confirm));
    }
}
