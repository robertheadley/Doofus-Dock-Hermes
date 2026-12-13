//! The owner's Workbench-inspired palette, compiled once by DoofusDock.

use doofusdock_core::{
    CompiledThemeInput, ResolvedTheme, ThemeAdapterCapabilities, ThemeContrastPair,
    ThemeContrastTarget, ThemeValue, compile_theme_manifest, resolve_theme,
};
use egui::{Color32, CornerRadius, Stroke, Style, Ui, Visuals};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, sync::OnceLock};

const RECIPE: &str = include_str!("workbench_palette.json");
const NAMESPACE: &str = "color.workbench.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    surface_base: String,
    surface_panel: String,
    surface_raised: String,
    accent: String,
    ink: String,
    on_accent: String,
    border: String,
    muted: String,
    user: String,
    agent: String,
    error: String,
    warning: String,
    selection: String,
    hover: String,
    console: String,
    shell_raised: String,
    corner_radius_px: u8,
}

fn resolve_recipe() -> Result<ResolvedTheme, String> {
    let recipe: Recipe = serde_json::from_str(RECIPE).map_err(|error| error.to_string())?;
    let mut manifest = compile_theme_manifest(&CompiledThemeInput {
        id: "doofus-code-workbench".into(),
        name: "Doofus Code Workbench".into(),
        description: "Dark navy workspace, cyan user highlights, and amber agent accents.".into(),
        surface_base: recipe.surface_base,
        surface_panel: recipe.surface_panel.clone(),
        surface_raised: recipe.surface_raised,
        accent: recipe.accent,
        text_primary: recipe.ink,
        text_on_accent: recipe.on_accent,
        border: recipe.border,
        corner_radius_px: f64::from(recipe.corner_radius_px),
        source_reference: "Owner-selected Workbench reference; tracked palette recipe v1".into(),
        source_sha256: format!("{:x}", Sha256::digest(RECIPE.as_bytes())),
    })
    .map_err(|error| error.to_string())?;
    for (key, value) in [
        ("paper", recipe.surface_panel),
        ("muted", recipe.muted),
        ("user", recipe.user),
        ("agent", recipe.agent),
        ("error", recipe.error),
        ("warning", recipe.warning),
        ("selection", recipe.selection),
        ("hover", recipe.hover),
        ("console", recipe.console),
        ("shell_raised", recipe.shell_raised),
    ] {
        manifest
            .tokens
            .insert(format!("{NAMESPACE}{key}"), ThemeValue::Color(value));
    }
    for foreground in ["muted", "user", "agent", "error", "warning"] {
        manifest.contrast_pairs.push(ThemeContrastPair {
            id: format!("workbench-{foreground}-paper"),
            foreground: format!("{NAMESPACE}{foreground}"),
            background: format!("{NAMESPACE}paper"),
            target: ThemeContrastTarget::NormalTextAa,
            component: None,
            state: None,
        });
    }
    for background in ["selection", "hover"] {
        manifest.contrast_pairs.push(ThemeContrastPair {
            id: format!("workbench-ink-{background}"),
            foreground: "color.text.primary".into(),
            background: format!("{NAMESPACE}{background}"),
            target: ThemeContrastTarget::NormalTextAa,
            component: None,
            state: None,
        });
    }
    resolve_theme(
        &manifest,
        "light",
        &BTreeMap::new(),
        &ThemeAdapterCapabilities::default(),
        None,
    )
    .map_err(|error| error.to_string())
}

pub(crate) struct Workbench {
    pub paper: Color32,
    pub cream: Color32,
    pub sand: Color32,
    pub title: Color32,
    pub title_text: Color32,
    pub ink: Color32,
    pub border: Color32,
    pub muted: Color32,
    pub error: Color32,
    pub warning: Color32,
    pub selection: Color32,
    pub hover: Color32,
    pub console: Color32,
    pub shell_raised: Color32,
    user: Color32,
    agent: Color32,
    focus: Color32,
    radius: u8,
}

impl Workbench {
    fn from_resolved(theme: &ResolvedTheme) -> Option<Self> {
        if !theme.contrast.iter().all(|pair| pair.passed) {
            return None;
        }
        let color = |key: &str| match theme.tokens.get(key)? {
            ThemeValue::Color(hex) => Color32::from_hex(hex).ok(),
            _ => None,
        };
        let extra = |key: &str| color(&format!("{NAMESPACE}{key}"));
        let ThemeValue::Metric(metric) = theme.tokens.get("metric.corner.radius")? else {
            return None;
        };
        Some(Self {
            paper: color("color.surface.panel")?,
            cream: color("color.surface.raised")?,
            sand: color("color.surface.base")?,
            title: color("color.chrome.titlebar")?,
            title_text: color("color.chrome.titlebar_text")?,
            ink: color("color.text.primary")?,
            border: color("color.border")?,
            muted: extra("muted")?,
            error: extra("error")?,
            warning: extra("warning")?,
            selection: extra("selection")?,
            hover: extra("hover")?,
            console: extra("console")?,
            shell_raised: extra("shell_raised")?,
            user: extra("user")?,
            agent: extra("agent")?,
            focus: color("color.focus")?,
            radius: metric.amount as u8,
        })
    }

    pub(crate) fn apply_paper(&self, style: &mut Style) {
        let mut v = Visuals::light();
        v.panel_fill = self.paper;
        v.window_fill = self.paper;
        v.extreme_bg_color = self.cream;
        v.faint_bg_color = self.sand;
        v.code_bg_color = self.cream;
        v.hyperlink_color = self.user;
        v.warn_fg_color = self.warning;
        v.error_fg_color = self.error;
        v.window_corner_radius = CornerRadius::same(self.radius);
        v.menu_corner_radius = CornerRadius::same(self.radius);
        v.window_stroke = Stroke::new(1.0, self.border);
        v.selection.bg_fill = self.selection;
        v.selection.stroke = Stroke::new(1.0, self.ink);
        for (widget, fill) in [
            (&mut v.widgets.noninteractive, self.paper),
            (&mut v.widgets.inactive, self.sand),
            (&mut v.widgets.hovered, self.hover),
            (&mut v.widgets.active, self.selection),
            (&mut v.widgets.open, self.hover),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.0, self.border);
            widget.fg_stroke.color = self.ink;
            widget.corner_radius = CornerRadius::same(self.radius);
        }
        v.widgets.active.bg_stroke = Stroke::new(1.0, self.focus);
        style.visuals = v;
    }

    pub(crate) fn speaker(&self, role: Option<&str>) -> Color32 {
        match role {
            Some("user") => self.user,
            Some("assistant") => self.agent,
            _ => self.muted,
        }
    }
}

pub(crate) fn active() -> Option<&'static Workbench> {
    static THEME: OnceLock<Option<Workbench>> = OnceLock::new();
    THEME
        .get_or_init(|| {
            resolve_recipe()
                .ok()
                .and_then(|theme| Workbench::from_resolved(&theme))
        })
        .as_ref()
}

pub(crate) fn paper_surface(ui: &mut Ui) {
    if let Some(theme) = active() {
        theme.apply_paper(ui.style_mut());
        let area = ui
            .clip_rect()
            .intersect(ui.available_rect_before_wrap())
            .shrink(1.0);
        if area.is_positive() {
            ui.painter().rect_filled(area, 0.0, theme.paper);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiler_produces_readable_dark_workspace_and_rounded_chrome_from_the_recipe() {
        let a = resolve_recipe().unwrap();
        let b = resolve_recipe().unwrap();
        assert_eq!(a.fingerprint, b.fingerprint);
        assert!(a.contrast.len() >= 10);
        assert!(
            a.contrast.iter().all(|pair| pair.passed),
            "{:?}",
            a.contrast
        );
        let theme = active().expect("valid compiled built-in Workbench theme");
        assert_eq!(theme.paper, Color32::from_hex("#151F2F").unwrap());
        assert_eq!(theme.title, Color32::from_hex("#F6AB38").unwrap());
        assert_ne!(
            theme.speaker(Some("user")),
            theme.speaker(Some("assistant"))
        );
        let mut style = Style::default();
        theme.apply_paper(&mut style);
        assert_eq!(style.visuals.menu_corner_radius, CornerRadius::same(6));
        assert_eq!(style.visuals.text_color(), theme.ink);
        assert_eq!(style.visuals.selection.bg_fill, theme.selection);
    }
}
