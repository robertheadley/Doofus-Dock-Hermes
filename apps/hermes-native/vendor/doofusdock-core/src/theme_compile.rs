//! Automatic `ThemeManifest` v3 synthesis with WCAG contrast enforcement (P11).

use crate::{
    THEME_SCHEMA_VERSION, ThemeComponent, ThemeContrastPair, ThemeContrastTarget, ThemeError,
    ThemeManifest, ThemeMetric, ThemeMetricUnit, ThemePackageMetadata, ThemeProvenance,
    ThemeProvenanceKind, ThemeValue, ThemeVariant,
};
use std::collections::BTreeMap;

/// Input parameters for deterministic theme compilation.
#[derive(Clone, Debug, PartialEq)]
pub struct CompiledThemeInput {
    pub id: String,
    pub name: String,
    pub description: String,
    pub surface_base: String,
    pub surface_panel: String,
    pub surface_raised: String,
    pub accent: String,
    pub text_primary: String,
    pub text_on_accent: String,
    pub border: String,
    pub corner_radius_px: f64,
    pub source_reference: String,
    pub source_sha256: String,
}

/// Compile a validated schema-v3 `ThemeManifest` with `light`, `dark`, and
/// `high_contrast` variants and verified WCAG contrast pairs.
pub fn compile_theme_manifest(input: &CompiledThemeInput) -> Result<ThemeManifest, ThemeError> {
    let base_tokens = build_token_map(
        &input.surface_base,
        &input.surface_panel,
        &input.surface_raised,
        &input.accent,
        &input.accent,
        &input.text_primary,
        &input.text_on_accent,
        &input.border,
        input.corner_radius_px,
    );

    let light_focus = ensure_contrast(&input.accent, &input.surface_panel, 3.2)?;
    let light_text = ensure_contrast(&input.text_primary, &input.surface_panel, 4.6)?;
    let light_on_accent = ensure_contrast(&input.text_on_accent, &input.accent, 4.6)?;
    let light_tokens = build_token_map(
        &input.surface_base,
        &input.surface_panel,
        &input.surface_raised,
        &input.accent,
        &light_focus,
        &light_text,
        &light_on_accent,
        &input.border,
        input.corner_radius_px,
    );

    let dark_panel = "#1E2228";
    let dark_accent = ensure_contrast(&input.accent, dark_panel, 4.6)?;
    let dark_on_accent = best_text_for(&dark_accent);
    let dark_tokens = build_token_map(
        "#14161A",
        dark_panel,
        "#2A2F38",
        &dark_accent,
        &dark_accent,
        "#F0F2F5",
        dark_on_accent,
        "#484E5C",
        input.corner_radius_px,
    );
    let hc_tokens = build_token_map(
        "#000000",
        "#0A0A0A",
        "#1A1A1A",
        "#FFFF00",
        "#FFFF00",
        "#FFFFFF",
        "#000000",
        "#FFFFFF",
        input.corner_radius_px,
    );

    let variants = BTreeMap::from([
        (
            "light".into(),
            ThemeVariant {
                label: format!("{} Light", input.name),
                extends: None,
                tokens: light_tokens,
                components: BTreeMap::new(),
            },
        ),
        (
            "dark".into(),
            ThemeVariant {
                label: format!("{} Dark", input.name),
                extends: None,
                tokens: dark_tokens,
                components: BTreeMap::new(),
            },
        ),
        (
            "high_contrast".into(),
            ThemeVariant {
                label: format!("{} High Contrast", input.name),
                extends: None,
                tokens: hc_tokens,
                components: BTreeMap::new(),
            },
        ),
    ]);

    let manifest = ThemeManifest {
        schema_version: THEME_SCHEMA_VERSION,
        id: input.id.clone(),
        metadata: ThemePackageMetadata {
            name: input.name.clone(),
            version: "1.0.0".into(),
            description: input.description.clone(),
            license: "MIT".into(),
            authors: vec!["DoofusDock Theme Compiler".into()],
            homepage: None,
        },
        tokens: base_tokens,
        variants,
        components: BTreeMap::<String, ThemeComponent>::new(),
        parameters: BTreeMap::new(),
        assets: Vec::new(),
        dependencies: Vec::new(),
        contrast_pairs: vec![
            ThemeContrastPair {
                id: "primary-text-panel".into(),
                foreground: "color.text.primary".into(),
                background: "color.surface.panel".into(),
                target: ThemeContrastTarget::NormalTextAa,
                component: None,
                state: None,
            },
            ThemeContrastPair {
                id: "accent-text".into(),
                foreground: "color.text.on_accent".into(),
                background: "color.accent".into(),
                target: ThemeContrastTarget::NormalTextAa,
                component: None,
                state: None,
            },
            ThemeContrastPair {
                id: "focus-boundary-panel".into(),
                foreground: "color.focus".into(),
                background: "color.surface.panel".into(),
                target: ThemeContrastTarget::NonTextAa,
                component: None,
                state: None,
            },
        ],
        provenance: ThemeProvenance {
            kind: ThemeProvenanceKind::GeneratedAssets,
            source: input.source_reference.clone(),
            generator: Some("doofusdock-core::theme_compile".into()),
            prompt: None,
            inputs: BTreeMap::from([("source_sha256".into(), input.source_sha256.clone())]),
        },
    };
    manifest.validate()?;
    Ok(manifest)
}

#[allow(clippy::too_many_arguments)]
fn build_token_map(
    surface_base: &str,
    surface_panel: &str,
    surface_raised: &str,
    accent: &str,
    focus: &str,
    text_primary: &str,
    text_on_accent: &str,
    border: &str,
    corner_radius_px: f64,
) -> BTreeMap<String, ThemeValue> {
    BTreeMap::from([
        (
            "color.surface.base".into(),
            ThemeValue::Color(surface_base.into()),
        ),
        (
            "color.surface.panel".into(),
            ThemeValue::Color(surface_panel.into()),
        ),
        (
            "color.surface.raised".into(),
            ThemeValue::Color(surface_raised.into()),
        ),
        ("color.accent".into(), ThemeValue::Color(accent.into())),
        ("color.focus".into(), ThemeValue::Color(focus.into())),
        (
            "color.text.primary".into(),
            ThemeValue::Color(text_primary.into()),
        ),
        (
            "color.text.on_accent".into(),
            ThemeValue::Color(text_on_accent.into()),
        ),
        ("color.border".into(), ThemeValue::Color(border.into())),
        (
            "color.chrome.titlebar".into(),
            ThemeValue::Color(accent.into()),
        ),
        (
            "color.chrome.titlebar_text".into(),
            ThemeValue::Color(text_on_accent.into()),
        ),
        (
            "metric.corner.radius".into(),
            ThemeValue::Metric(ThemeMetric {
                amount: corner_radius_px,
                unit: ThemeMetricUnit::LogicalPx,
            }),
        ),
    ])
}

fn parse_hex_rgb(hex: &str) -> Result<[u8; 3], ThemeError> {
    let raw = hex.strip_prefix('#').unwrap_or(hex);
    if raw.len() < 6 {
        return Err(ThemeError::new(
            crate::ThemeErrorCode::InvalidParameter,
            "Color must be #RRGGBB.",
            hex,
        ));
    }
    let parse_byte = |s: &str| {
        u8::from_str_radix(s, 16).map_err(|_| {
            ThemeError::new(
                crate::ThemeErrorCode::InvalidParameter,
                "Invalid hex color channel.",
                hex,
            )
        })
    };
    Ok([
        parse_byte(&raw[0..2])?,
        parse_byte(&raw[2..4])?,
        parse_byte(&raw[4..6])?,
    ])
}

fn rel_luminance(rgb: [u8; 3]) -> f64 {
    let ch = |v: u8| {
        let s = f64::from(v) / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(rgb[0]) + 0.7152 * ch(rgb[1]) + 0.0722 * ch(rgb[2])
}

fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
    let l1 = rel_luminance(a);
    let l2 = rel_luminance(b);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}

fn ensure_contrast(fg_hex: &str, bg_hex: &str, min_ratio: f64) -> Result<String, ThemeError> {
    let fg = parse_hex_rgb(fg_hex)?;
    let bg = parse_hex_rgb(bg_hex)?;
    if contrast_ratio(fg, bg) >= min_ratio {
        return Ok(format!("#{:02X}{:02X}{:02X}", fg[0], fg[1], fg[2]));
    }
    let white = [255u8, 255, 255];
    let black = [0u8, 0, 0];
    let target = if contrast_ratio(white, bg) >= contrast_ratio(black, bg) {
        white
    } else {
        black
    };
    for step in 1..=20 {
        let t = f64::from(step) / 20.0;
        let cand = [
            (f64::from(fg[0]) + (f64::from(target[0]) - f64::from(fg[0])) * t).round() as u8,
            (f64::from(fg[1]) + (f64::from(target[1]) - f64::from(fg[1])) * t).round() as u8,
            (f64::from(fg[2]) + (f64::from(target[2]) - f64::from(fg[2])) * t).round() as u8,
        ];
        if contrast_ratio(cand, bg) >= min_ratio {
            return Ok(format!("#{:02X}{:02X}{:02X}", cand[0], cand[1], cand[2]));
        }
    }
    Ok(format!(
        "#{:02X}{:02X}{:02X}",
        target[0], target[1], target[2]
    ))
}

fn best_text_for(bg_hex: &str) -> &'static str {
    let Ok(bg) = parse_hex_rgb(bg_hex) else {
        return "#FFFFFF";
    };
    if contrast_ratio([255, 255, 255], bg) >= contrast_ratio([17, 17, 17], bg) {
        "#FFFFFF"
    } else {
        "#111111"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ThemeAdapterCapabilities, resolve_theme};

    #[test]
    fn compiled_theme_manifest_resolves_and_passes_contrast_across_all_variants() {
        let manifest = compile_theme_manifest(&CompiledThemeInput {
            id: "doofusdock-compiled-sample".into(),
            name: "Compiled Sample".into(),
            description: "Generated from reference mockup".into(),
            surface_base: "#FFFFFF".into(),
            surface_panel: "#C0C0C0".into(),
            surface_raised: "#D4D4D4".into(),
            accent: "#000080".into(),
            text_primary: "#111111".into(),
            text_on_accent: "#FFFFFF".into(),
            border: "#404040".into(),
            corner_radius_px: 0.0,
            source_reference: "mockup.png".into(),
            source_sha256: "0".repeat(64),
        })
        .unwrap();

        let json = manifest.to_json().unwrap();
        let reparsed = ThemeManifest::parse_json(&json).unwrap();
        for variant in ["light", "dark", "high_contrast"] {
            let resolved = resolve_theme(
                &reparsed,
                variant,
                &BTreeMap::new(),
                &ThemeAdapterCapabilities::default(),
                None,
            )
            .unwrap();
            assert!(
                resolved.contrast.iter().all(|c| c.passed),
                "variant {variant} contrast failed"
            );
        }
    }
}
