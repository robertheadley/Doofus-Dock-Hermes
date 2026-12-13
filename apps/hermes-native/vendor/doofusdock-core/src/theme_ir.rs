//! Toolkit-independent Theme Compilation Intermediate Representation (IR),
//! reusable Material abstraction, hybrid Graphical Layer stack, and declarative
//! Visual Design Specification (`VisualDesignSpec`) (P11).
//!
//! Pure data contracts with zero GUI, GPU, or image-decoding dependencies.

use crate::LayoutIr;
use crate::box_layout::BoxLayoutSpec;
use crate::effect_action::{EffectActionSpec, MAX_EFFECT_ACTIONS, find_builtin_effect_action};
use crate::lighting::{LightingEnvironment, ProceduralMaterialSpec, ProceduralShadowSpec};
use crate::sdf::{SdfLibrary, SdfNode};
use crate::widget_anatomy::WidgetAnatomySpec;
use doofus_ucm::{EvidenceClaim, ProvenanceRecord};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const THEME_IR_SCHEMA_VERSION: u32 = 2;
pub const VISUAL_DESIGN_SPEC_VERSION: u32 = 1;

/// Compilation mode controlling how fidelity, transfer, and accessibility interact.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeCompilationMode {
    #[default]
    FidelityFirst,
    StyleTransfer,
    AssetAssisted,
    AccessibilityAdaptation,
    Hybrid,
    Incremental,
}

/// Supported rendering techniques evaluated during strategy selection.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum RenderingMethod {
    #[default]
    CssStyle,
    ProceduralGeometry,
    ProceduralBevel,
    RasterSprite,
    NineSlice,
    RepeatableTile,
    Svg,
    Shader,
    HybridLayered,
}

/// Bevel lighting direction for procedural pixel-era and tactile controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BevelKind {
    #[default]
    Flat,
    Raised,
    Recessed,
    DoubleRaised,
    DoubleRecessed,
}

/// Coordinate space for vector polygons and vector path commands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContourCoordSpace {
    #[default]
    Normalized,
    LocalPx,
}

/// Vector command inside an arbitrary `ContourSpec::VectorPath`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case", deny_unknown_fields)]
pub enum ContourPathCommand {
    MoveTo {
        point: [f32; 2],
    },
    LineTo {
        point: [f32; 2],
    },
    QuadTo {
        control: [f32; 2],
        point: [f32; 2],
    },
    CubicTo {
        control1: [f32; 2],
        control2: [f32; 2],
        point: [f32; 2],
    },
    Close,
}

/// Arbitrary geometry contour for a graphical layer (chamfers, asymmetric tabs,
/// circles/dials, arched vector contours, rounded rects).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum ContourSpec {
    Rect {
        #[serde(default)]
        corner_radii_px: [f32; 4],
    },
    /// Eight-point chamfered octagon with independent corner cuts `[TL, TR, BR, BL]`.
    ChamferedRect {
        chamfers_px: [f32; 4],
    },
    Polygon {
        #[serde(default)]
        space: ContourCoordSpace,
        points: Vec<[f32; 2]>,
    },
    Ellipse,
    VectorPath {
        #[serde(default)]
        space: ContourCoordSpace,
        commands: Vec<ContourPathCommand>,
    },
    /// Resolution-independent Signed Distance Field expression tree.
    Sdf {
        tree: Box<SdfNode>,
    },
}

/// Stroke alignment relative to a layer contour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeAlignment {
    #[default]
    Inside,
    Center,
    Outside,
}

/// Stroke specification along any arbitrary contour (solid or gradient metallic stroke).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContourStrokeSpec {
    pub color: String,
    pub width_px: f32,
    #[serde(default)]
    pub alignment: StrokeAlignment,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gradient_stops: Vec<(f32, String)>,
    #[serde(default)]
    pub gradient_angle_deg: f32,
}

/// Inner or outer shadow / luminous glow effect attached to a layer contour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShadowSpec {
    #[serde(default)]
    pub inset: bool,
    #[serde(default)]
    pub offset_px: [f32; 2],
    pub blur_px: f32,
    #[serde(default)]
    pub spread_px: f32,
    pub color: String,
}

/// 2D affine layer transformation relative to a pivot (`[0.5, 0.5]` = center).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerTransformSpec {
    #[serde(default)]
    pub translate_px: [f32; 2],
    #[serde(default = "default_scale")]
    pub scale: [f32; 2],
    #[serde(default)]
    pub rotate_deg: f32,
    #[serde(default = "default_pivot")]
    pub pivot: [f32; 2],
}

impl Default for LayerTransformSpec {
    fn default() -> Self {
        Self {
            translate_px: [0.0, 0.0],
            scale: default_scale(),
            rotate_deg: 0.0,
            pivot: default_pivot(),
        }
    }
}

/// Compositing blend mode for layer fills and luminous glows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    #[default]
    Normal,
    Additive,
    Multiply,
    Screen,
}

/// Embedded label or indicator text slot inside a decorative/component layer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextSlotSpec {
    pub text: String,
    pub color: String,
    pub font_size_px: f32,
    #[serde(default = "default_pivot")]
    pub align: [f32; 2],
}

/// Independent four-edge border specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EdgeBorderSpec {
    pub top_color: String,
    pub right_color: String,
    pub bottom_color: String,
    pub left_color: String,
    pub width_px: f32,
}

/// Procedural multilayer bevel geometry specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BevelSpec {
    pub kind: BevelKind,
    pub outer_highlight: String,
    pub inner_highlight: String,
    pub inner_shadow: String,
    pub outer_shadow: String,
    pub depth_px: f32,
    pub content_offset_px: [f32; 2],
}

/// Reusable toolkit-independent surface material definition (P11.10).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MaterialKind {
    Flat {
        color: String,
    },
    LinearGradient {
        angle_deg: f32,
        stops: Vec<(f32, String)>,
    },
    RadialGradient {
        center: [f32; 2],
        radius: f32,
        stops: Vec<(f32, String)>,
    },
    ProceduralPattern {
        pattern: String,
        primary_color: String,
        secondary_color: String,
        cell_size_px: u32,
        #[serde(default)]
        angle_deg: f32,
        #[serde(default = "default_pattern_intensity")]
        intensity: f32,
    },
    Texture {
        asset_id: String,
        nearest_neighbor: bool,
        tiled: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nine_slice: Option<[u32; 4]>,
    },
    Shader {
        shader_id: String,
        uniforms: BTreeMap<String, f64>,
        fallback_color: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wgsl_source: Option<String>,
    },
    /// Parameterized 2.5D procedural surface material driven by active lighting.
    ProceduralSurface {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        preset_id: Option<String>,
        spec: Box<ProceduralMaterialSpec>,
    },
}

/// Anchor corner/center edge for resolution-independent fixed-size ornaments.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorEdge {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
    Center,
}

/// Fixed pixel-size ornament placement anchored relative to an edge or corner.
/// Prevents corner accents (e.g., screws, rivets, badges) from stretching on resize.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedAnchorSpec {
    pub edge: AnchorEdge,
    #[serde(default)]
    pub offset_px: [f32; 2],
    pub size_px: [f32; 2],
}

/// Named typography style role (titlebar, tab_label, panel_heading, monospace_readout, etc.).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypographyRoleSpec {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    pub font_size_px: f32,
    #[serde(default = "default_font_weight")]
    pub font_weight: u16,
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow_color: Option<String>,
    #[serde(default)]
    pub shadow_offset_px: [f32; 2],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glow_color: Option<String>,
    #[serde(default)]
    pub letter_spacing_px: f32,
}

impl Default for TypographyRoleSpec {
    fn default() -> Self {
        Self {
            font_family: None,
            font_size_px: 13.0,
            font_weight: default_font_weight(),
            color: "#FFFFFF".into(),
            shadow_color: None,
            shadow_offset_px: [0.0, 1.0],
            glow_color: None,
            letter_spacing_px: 0.0,
        }
    }
}

/// Cache/update cadence policy for reusable materials and shaders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialUpdatePolicy {
    #[default]
    Static,
    OnAnimationTick,
    Continuous,
}

/// Crop region on the source reference image mapped to a compiled component.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReferenceRegionMapping {
    pub bounds_px: [u32; 4],
    #[serde(default = "default_region_weight")]
    pub weight: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// Named, reusable material with capability requirements and fallback.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialSpec {
    pub id: String,
    pub material: MaterialKind,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_material_id: Option<String>,
    #[serde(default)]
    pub update_policy: MaterialUpdatePolicy,
}

impl Default for MaterialSpec {
    fn default() -> Self {
        Self {
            id: String::new(),
            material: MaterialKind::Flat {
                color: "#000000".into(),
            },
            required_capabilities: Vec::new(),
            fallback_material_id: None,
            update_policy: MaterialUpdatePolicy::Static,
        }
    }
}

/// One ordered graphical layer in a component's hybrid visual stack (P11.11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphicalLayer {
    pub id: String,
    pub anatomy_slot: String,
    pub method: RenderingMethod,
    pub z_order: i32,
    #[serde(default)]
    pub inset_px: [f32; 4],
    #[serde(default)]
    pub corner_radius_px: f32,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<EdgeBorderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bevel: Option<BevelSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asset_id: Option<String>,
    #[serde(default)]
    pub state_predicates: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contour: Option<ContourSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke: Option<ContourStrokeSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shadows: Vec<ShadowSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip_contour: Option<ContourSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask_contour: Option<ContourSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<LayerTransformSpec>,
    #[serde(default)]
    pub blend_mode: BlendMode,
    /// Normalized anchor rectangle `[x, y, width, height]` within the parent component bounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor_rect: Option<[f32; 4]>,
    /// Fixed pixel-size ornament placement relative to an edge or corner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixed_anchor: Option<FixedAnchorSpec>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub svg_style_overrides: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_slot: Option<TextSlotSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_action_id: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub effect_action_params: BTreeMap<String, f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procedural_shadow: Option<ProceduralShadowSpec>,
}

impl Default for GraphicalLayer {
    fn default() -> Self {
        Self {
            id: String::new(),
            anatomy_slot: "background".into(),
            method: RenderingMethod::CssStyle,
            z_order: 0,
            inset_px: [0.0; 4],
            corner_radius_px: 0.0,
            opacity: default_opacity(),
            material_id: None,
            border: None,
            bevel: None,
            asset_id: None,
            state_predicates: Vec::new(),
            contour: None,
            stroke: None,
            shadows: Vec::new(),
            clip_contour: None,
            mask_contour: None,
            transform: None,
            blend_mode: BlendMode::Normal,
            anchor_rect: None,
            fixed_anchor: None,
            svg_style_overrides: BTreeMap::new(),
            text_slot: None,
            effect_action_id: None,
            effect_action_params: BTreeMap::new(),
            procedural_shadow: None,
        }
    }
}

fn default_opacity() -> f32 {
    1.0
}

fn default_scale() -> [f32; 2] {
    [1.0, 1.0]
}

fn default_pivot() -> [f32; 2] {
    [0.5, 0.5]
}

fn default_pattern_intensity() -> f32 {
    0.25
}

fn default_font_weight() -> u16 {
    500
}

fn default_region_weight() -> f32 {
    1.0
}

/// Recorded decision explaining why one rendering strategy was chosen over alternatives.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrategyDecision {
    pub component_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anatomy_slot: Option<String>,
    pub selected: RenderingMethod,
    pub rationale: String,
    #[serde(default)]
    pub rejected: Vec<(RenderingMethod, String)>,
}

/// Per-component visual specification bound to a UCM component identity.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompiledComponentSpec {
    pub component_id: String,
    pub ucm_id: String,
    pub role: String,
    pub min_size_px: [f32; 2],
    pub padding_px: [f32; 4],
    pub layers: Vec<GraphicalLayer>,
    /// State-specific layer overrides keyed by state name (`hover`, `pressed`, `focused`, `disabled`, `selected`).
    #[serde(default)]
    pub state_layers: BTreeMap<String, Vec<GraphicalLayer>>,
    #[serde(default)]
    pub evidence: Vec<EvidenceClaim>,
    /// Optional crop `[x, y, width, height]` in the source reference for visual comparison.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_bounds: Option<[u32; 4]>,
    /// Optional multi-region mappings in the source reference for weighted comparison & optimization.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reference_regions: Vec<ReferenceRegionMapping>,
}

/// Palette & typography input inside a declarative `VisualDesignSpec`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesignPaletteSpec {
    pub surface_base: String,
    pub surface_panel: String,
    pub surface_raised: String,
    pub accent: String,
    pub text_primary: String,
    pub text_on_accent: String,
    pub border: String,
    pub corner_radius_px: f64,
    #[serde(default = "default_font_family")]
    pub typography_family: String,
    #[serde(default = "default_title_size")]
    pub title_size_px: f64,
    #[serde(default = "default_caption_size")]
    pub caption_size_px: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chrome_titlebar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chrome_titlebar_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub typography_roles: BTreeMap<String, TypographyRoleSpec>,
}

fn default_font_family() -> String {
    "Segoe UI, sans-serif".into()
}

fn default_title_size() -> f64 {
    14.0
}

fn default_caption_size() -> f64 {
    11.0
}

/// Inline asset specification inside a `VisualDesignSpec` compiled deterministically to disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum InlineAssetSpec {
    Svg {
        id: String,
        svg_source: String,
        width: u32,
        height: u32,
    },
    ProceduralTexture {
        id: String,
        pattern: String,
        primary_color: String,
        secondary_color: String,
        width: u32,
        height: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        nine_slice: Option<[u32; 4]>,
    },
}

/// Custom shader specification inside a `VisualDesignSpec` compiled deterministically to WGSL + manifest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomShaderSpec {
    pub id: String,
    pub wgsl_source: String,
    #[serde(default)]
    pub uniforms: BTreeMap<String, f64>,
    pub fallback_color: String,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
}

/// Relative surface elevation tier inside a docked composition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceElevation {
    Recessed,
    #[default]
    Base,
    Raised,
    Floating,
    Overlay,
}

/// Intentional visual hierarchy weight preventing loud uniform border saturation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualEmphasis {
    Quiet,
    #[default]
    Standard,
    Prominent,
    Accent,
}

/// Border ownership model between parent container, sibling panels, and controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorderOwnership {
    #[default]
    ComponentOwned,
    ParentOwned,
    SharedSeam,
    OuterFrameOnly,
}

/// Placement policy for fixed-size decorative corner hardware (screws, rivets, brackets).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CornerOrnamentPolicy {
    #[default]
    AllCorners,
    ExteriorCornersOnly,
    PrimaryFrameOnly,
    None,
}

/// Shared directional lighting context synchronizing bevel highlights, shadows,
/// and metallic sheen across all components.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightingContext {
    #[serde(default = "default_light_angle_deg")]
    pub light_angle_deg: f32,
    #[serde(default = "default_ambient_strength")]
    pub ambient_strength: f32,
    #[serde(default = "default_specular_strength")]
    pub specular_strength: f32,
    #[serde(default = "default_highlight_tint")]
    pub highlight_tint: String,
    #[serde(default = "default_shadow_tint")]
    pub shadow_tint: String,
}

fn default_light_angle_deg() -> f32 {
    315.0
}
fn default_ambient_strength() -> f32 {
    0.35
}
fn default_specular_strength() -> f32 {
    0.65
}
fn default_highlight_tint() -> String {
    "#FFFFFF".into()
}
fn default_shadow_tint() -> String {
    "#000000".into()
}

impl Default for LightingContext {
    fn default() -> Self {
        Self {
            light_angle_deg: default_light_angle_deg(),
            ambient_strength: default_ambient_strength(),
            specular_strength: default_specular_strength(),
            highlight_tint: default_highlight_tint(),
            shadow_tint: default_shadow_tint(),
        }
    }
}

/// Context-Aware Theme Composition rules governing shared seams, nested border suppression,
/// corner ornament restraint, accent area budget, and spatial rhythm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositionRules {
    #[serde(default)]
    pub shared_edge_collapse: bool,
    #[serde(default)]
    pub nested_border_suppression: bool,
    #[serde(default)]
    pub corner_ornament_policy: CornerOrnamentPolicy,
    #[serde(default = "default_accent_budget")]
    pub accent_budget_max_ratio: f32,
    #[serde(default = "default_panel_gap_px")]
    pub panel_gap_px: f32,
    #[serde(default = "default_control_group_gap_px")]
    pub control_group_gap_px: f32,
    #[serde(default)]
    pub border_ownership: BorderOwnership,
}

fn default_accent_budget() -> f32 {
    0.15
}
fn default_panel_gap_px() -> f32 {
    4.0
}
fn default_control_group_gap_px() -> f32 {
    10.0
}

impl Default for CompositionRules {
    fn default() -> Self {
        Self {
            shared_edge_collapse: false,
            nested_border_suppression: false,
            corner_ornament_policy: CornerOrnamentPolicy::default(),
            accent_budget_max_ratio: default_accent_budget(),
            panel_gap_px: default_panel_gap_px(),
            control_group_gap_px: default_control_group_gap_px(),
            border_ownership: BorderOwnership::default(),
        }
    }
}

/// Typographic size/scale ladder across UI structural roles.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypographyHierarchySpec {
    pub display_px: f32,
    pub title_px: f32,
    pub section_header_px: f32,
    pub tab_active_px: f32,
    pub tab_inactive_px: f32,
    pub body_px: f32,
    pub control_px: f32,
    pub caption_px: f32,
    pub monospace_px: f32,
}

impl Default for TypographyHierarchySpec {
    fn default() -> Self {
        Self {
            display_px: 18.0,
            title_px: 14.0,
            section_header_px: 12.5,
            tab_active_px: 12.5,
            tab_inactive_px: 12.0,
            body_px: 12.0,
            control_px: 12.0,
            caption_px: 10.5,
            monospace_px: 12.0,
        }
    }
}

/// Optional freeform layout blueprint carried by `VisualDesignSpec` and `ThemeIr`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeLayoutBlueprint {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_ir: Option<LayoutIr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub box_layout: Option<BoxLayoutSpec>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub region_bounds_px: BTreeMap<String, [f32; 4]>,
}

/// Expressive visual design specification separating AI/designer interpretation
/// from deterministic compilation (P11 Corrective Architecture).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualDesignSpec {
    pub schema_version: u32,
    pub palette: DesignPaletteSpec,
    pub materials: BTreeMap<String, MaterialSpec>,
    pub components: BTreeMap<String, CompiledComponentSpec>,
    #[serde(default)]
    pub inline_assets: Vec<InlineAssetSpec>,
    #[serde(default)]
    pub custom_shaders: Vec<CustomShaderSpec>,
    #[serde(default)]
    pub strategy_decisions: Vec<StrategyDecision>,
    #[serde(default)]
    pub lighting: LightingContext,
    #[serde(default)]
    pub composition: CompositionRules,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typography_hierarchy: Option<TypographyHierarchySpec>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub effect_actions: BTreeMap<String, EffectActionSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<ThemeLayoutBlueprint>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sdf_library: SdfLibrary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procedural_lighting: Option<LightingEnvironment>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub procedural_materials: BTreeMap<String, ProceduralMaterialSpec>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub widget_anatomies: BTreeMap<String, WidgetAnatomySpec>,
}

impl VisualDesignSpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != VISUAL_DESIGN_SPEC_VERSION {
            return Err(format!(
                "Unsupported VisualDesignSpec schema_version {}; expected {VISUAL_DESIGN_SPEC_VERSION}.",
                self.schema_version
            ));
        }
        if self.components.is_empty() {
            return Err("VisualDesignSpec must define at least one component.".into());
        }
        let mut materials = self.materials.clone();
        for shader in &self.custom_shaders {
            let mat_id = format!("mat.shader.{}", shader.id);
            materials
                .entry(mat_id.clone())
                .or_insert_with(|| MaterialSpec {
                    id: mat_id,
                    material: MaterialKind::Shader {
                        shader_id: shader.id.clone(),
                        uniforms: shader.uniforms.clone(),
                        fallback_color: shader.fallback_color.clone(),
                        wgsl_source: Some(shader.wgsl_source.clone()),
                    },
                    required_capabilities: shader.required_capabilities.clone(),
                    fallback_material_id: None,
                    update_policy: MaterialUpdatePolicy::Static,
                });
        }
        for (role_name, role_spec) in &self.palette.typography_roles {
            validate_typography_role(role_name, role_spec)?;
        }
        validate_lighting_and_composition(&self.lighting, &self.composition)?;
        validate_materials_and_components(&materials, &self.components, &self.sdf_library)?;
        validate_effect_actions(&self.effect_actions, &self.components)?;
        validate_procedural_extensions(
            &self.sdf_library,
            self.procedural_lighting.as_ref(),
            &self.procedural_materials,
            &self.widget_anatomies,
        )?;
        validate_theme_layout(self.layout.as_ref())
    }
}

/// Toolkit-independent Intermediate Representation bridging visual analysis
/// and executable DoofusDock theme packages (P11.1).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeIr {
    pub schema_version: u32,
    pub theme_id: String,
    pub name: String,
    pub mode: ThemeCompilationMode,
    pub source_sha256: String,
    pub reference_dimensions: [u32; 2],
    pub materials: BTreeMap<String, MaterialSpec>,
    pub components: BTreeMap<String, CompiledComponentSpec>,
    pub strategy_decisions: Vec<StrategyDecision>,
    #[serde(default)]
    pub unresolved_capabilities: Vec<String>,
    #[serde(default)]
    pub provenance: Vec<ProvenanceRecord>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub typography_roles: BTreeMap<String, TypographyRoleSpec>,
    #[serde(default)]
    pub lighting: LightingContext,
    #[serde(default)]
    pub composition: CompositionRules,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typography_hierarchy: Option<TypographyHierarchySpec>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub effect_actions: BTreeMap<String, EffectActionSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<ThemeLayoutBlueprint>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sdf_library: SdfLibrary,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procedural_lighting: Option<LightingEnvironment>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub procedural_materials: BTreeMap<String, ProceduralMaterialSpec>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub widget_anatomies: BTreeMap<String, WidgetAnatomySpec>,
}

impl ThemeIr {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=THEME_IR_SCHEMA_VERSION).contains(&self.schema_version) {
            return Err(format!(
                "Unsupported ThemeIr schema_version {}; expected 1..={THEME_IR_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.theme_id.trim().is_empty() || self.name.trim().is_empty() {
            return Err("ThemeIr requires non-empty theme_id and name.".into());
        }
        if self.components.is_empty() {
            return Err("ThemeIr must contain at least one compiled component.".into());
        }
        for (role_name, role_spec) in &self.typography_roles {
            validate_typography_role(role_name, role_spec)?;
        }
        validate_lighting_and_composition(&self.lighting, &self.composition)?;
        validate_materials_and_components(&self.materials, &self.components, &self.sdf_library)?;
        validate_effect_actions(&self.effect_actions, &self.components)?;
        validate_procedural_extensions(
            &self.sdf_library,
            self.procedural_lighting.as_ref(),
            &self.procedural_materials,
            &self.widget_anatomies,
        )?;
        validate_theme_layout(self.layout.as_ref())
    }
}

fn validate_theme_layout(layout: Option<&ThemeLayoutBlueprint>) -> Result<(), String> {
    let Some(bp) = layout else {
        return Ok(());
    };
    if let Some(ref ir) = bp.layout_ir {
        ir.validate()?;
    }
    if let Some(ref box_layout) = bp.box_layout {
        box_layout.validate()?;
    }
    for (region_id, bounds) in &bp.region_bounds_px {
        if region_id.trim().is_empty() {
            return Err("ThemeLayoutBlueprint region_bounds_px key cannot be empty.".into());
        }
        if !bounds.iter().all(|v| v.is_finite()) || bounds[2] <= 0.0 || bounds[3] <= 0.0 {
            return Err(format!(
                "ThemeLayoutBlueprint region '{region_id}' bounds must be finite with positive width and height."
            ));
        }
    }
    Ok(())
}

fn validate_lighting_and_composition(
    lighting: &LightingContext,
    composition: &CompositionRules,
) -> Result<(), String> {
    if !lighting.light_angle_deg.is_finite() || !(0.0..=360.0).contains(&lighting.light_angle_deg) {
        return Err("LightingContext light_angle_deg must be finite in 0..=360.".into());
    }
    if !lighting.ambient_strength.is_finite() || !(0.0..=1.0).contains(&lighting.ambient_strength) {
        return Err("LightingContext ambient_strength must be finite in 0..=1.".into());
    }
    if !lighting.specular_strength.is_finite() || !(0.0..=1.0).contains(&lighting.specular_strength)
    {
        return Err("LightingContext specular_strength must be finite in 0..=1.".into());
    }
    if !composition.accent_budget_max_ratio.is_finite()
        || !(0.0..=1.0).contains(&composition.accent_budget_max_ratio)
    {
        return Err("CompositionRules accent_budget_max_ratio must be finite in 0..=1.".into());
    }
    if !composition.panel_gap_px.is_finite()
        || composition.panel_gap_px < 0.0
        || !composition.control_group_gap_px.is_finite()
        || composition.control_group_gap_px < 0.0
    {
        return Err("CompositionRules gap values must be finite and non-negative.".into());
    }
    Ok(())
}

fn validate_typography_role(role_name: &str, role: &TypographyRoleSpec) -> Result<(), String> {
    if !role.font_size_px.is_finite() || role.font_size_px <= 0.0 {
        return Err(format!(
            "Typography role '{role_name}' requires positive finite font_size_px."
        ));
    }
    if role.color.trim().is_empty() {
        return Err(format!(
            "Typography role '{role_name}' requires non-empty color."
        ));
    }
    Ok(())
}

fn validate_materials_and_components(
    materials: &BTreeMap<String, MaterialSpec>,
    components: &BTreeMap<String, CompiledComponentSpec>,
    sdf_library: &SdfLibrary,
) -> Result<(), String> {
    for (mat_id, mat) in materials {
        match &mat.material {
            MaterialKind::LinearGradient { angle_deg, stops } => {
                if !angle_deg.is_finite() || stops.len() < 2 {
                    return Err(format!(
                        "LinearGradient material '{mat_id}' requires finite angle and >= 2 stops."
                    ));
                }
            }
            MaterialKind::RadialGradient {
                center,
                radius,
                stops,
            } => {
                if !center.iter().all(|v| v.is_finite())
                    || !radius.is_finite()
                    || *radius <= 0.0
                    || stops.len() < 2
                {
                    return Err(format!(
                        "RadialGradient material '{mat_id}' requires finite center, positive radius, and >= 2 stops."
                    ));
                }
            }
            MaterialKind::Shader {
                shader_id,
                fallback_color,
                ..
            } => {
                if shader_id.trim().is_empty() || fallback_color.trim().is_empty() {
                    return Err(format!(
                        "Shader material '{mat_id}' requires non-empty shader_id and fallback_color."
                    ));
                }
            }
            MaterialKind::ProceduralSurface { spec, .. } => {
                spec.validate()?;
            }
            MaterialKind::Flat { .. }
            | MaterialKind::ProceduralPattern { .. }
            | MaterialKind::Texture { .. } => {}
        }
    }

    for (id, comp) in components {
        if comp.layers.is_empty() {
            return Err(format!(
                "Component '{id}' has an empty graphical layer stack."
            ));
        }
        for layer in comp
            .layers
            .iter()
            .chain(comp.state_layers.values().flatten())
        {
            if !(0.0..=1.0).contains(&layer.opacity) || !layer.opacity.is_finite() {
                return Err(format!(
                    "Layer '{}' in component '{id}' has invalid opacity.",
                    layer.id
                ));
            }
            if let Some(mat_id) = &layer.material_id
                && !materials.contains_key(mat_id)
            {
                return Err(format!(
                    "Layer '{}' in component '{id}' references unknown material '{mat_id}'.",
                    layer.id
                ));
            }
            for contour in [&layer.contour, &layer.clip_contour, &layer.mask_contour]
                .into_iter()
                .flatten()
            {
                validate_contour(contour, id, &layer.id, sdf_library)?;
            }
            if let Some(anchor) = layer.anchor_rect
                && (!anchor.iter().all(|v| v.is_finite()) || anchor[2] <= 0.0 || anchor[3] <= 0.0)
            {
                return Err(format!(
                    "Layer '{}' in component '{id}' has invalid anchor_rect.",
                    layer.id
                ));
            }
            if let Some(fixed) = &layer.fixed_anchor
                && (!fixed.offset_px.iter().all(|v| v.is_finite())
                    || !fixed.size_px.iter().all(|v| v.is_finite())
                    || fixed.size_px[0] <= 0.0
                    || fixed.size_px[1] <= 0.0)
            {
                return Err(format!(
                    "Layer '{}' in component '{id}' has invalid fixed_anchor.",
                    layer.id
                ));
            }
        }
        for region in &comp.reference_regions {
            if region.bounds_px[2] == 0
                || region.bounds_px[3] == 0
                || !region.weight.is_finite()
                || region.weight < 0.0
            {
                return Err(format!(
                    "Component '{id}' has invalid reference_region bounds or weight."
                ));
            }
        }
    }
    Ok(())
}

fn validate_effect_actions(
    effect_actions: &BTreeMap<String, EffectActionSpec>,
    components: &BTreeMap<String, CompiledComponentSpec>,
) -> Result<(), String> {
    if effect_actions.len() > MAX_EFFECT_ACTIONS {
        return Err(format!(
            "Theme exceeds MAX_EFFECT_ACTIONS ({MAX_EFFECT_ACTIONS})."
        ));
    }
    for (key, action) in effect_actions {
        if key != &action.id {
            return Err(format!(
                "EffectAction map key '{key}' does not match spec id '{}'.",
                action.id
            ));
        }
        action.validate()?;
    }
    for (id, comp) in components {
        for layer in comp
            .layers
            .iter()
            .chain(comp.state_layers.values().flatten())
        {
            if let Some(action_id) = &layer.effect_action_id
                && !effect_actions.contains_key(action_id)
                && find_builtin_effect_action(action_id).is_none()
            {
                return Err(format!(
                    "Layer '{}' in component '{id}' references unknown effect_action_id '{action_id}'.",
                    layer.id
                ));
            }
            for (param_name, value) in &layer.effect_action_params {
                if !value.is_finite() {
                    return Err(format!(
                        "Layer '{}' in component '{id}' has non-finite effect_action_params['{param_name}'].",
                        layer.id
                    ));
                }
            }
        }
    }
    Ok(())
}

fn validate_contour(
    contour: &ContourSpec,
    component_id: &str,
    layer_id: &str,
    sdf_library: &SdfLibrary,
) -> Result<(), String> {
    match contour {
        ContourSpec::Rect { corner_radii_px } => {
            if !corner_radii_px.iter().all(|r| r.is_finite() && *r >= 0.0) {
                return Err(format!(
                    "Layer '{layer_id}' in '{component_id}' has negative or non-finite corner_radii_px."
                ));
            }
        }
        ContourSpec::ChamferedRect { chamfers_px } => {
            if !chamfers_px.iter().all(|c| c.is_finite() && *c >= 0.0) {
                return Err(format!(
                    "Layer '{layer_id}' in '{component_id}' has negative or non-finite chamfers_px."
                ));
            }
        }
        ContourSpec::Polygon { points, .. } => {
            if points.len() < 3
                || !points
                    .iter()
                    .all(|pt| pt[0].is_finite() && pt[1].is_finite())
            {
                return Err(format!(
                    "Layer '{layer_id}' in '{component_id}' Polygon requires >= 3 finite points."
                ));
            }
        }
        ContourSpec::Ellipse => {}
        ContourSpec::VectorPath { commands, .. } => {
            if commands.is_empty() {
                return Err(format!(
                    "Layer '{layer_id}' in '{component_id}' VectorPath requires at least one command."
                ));
            }
        }
        ContourSpec::Sdf { tree } => {
            tree.validate(sdf_library).map_err(|e| {
                format!("Layer '{layer_id}' in '{component_id}' invalid SDF contour: {e}")
            })?;
        }
    }
    Ok(())
}

fn validate_procedural_extensions(
    sdf_library: &SdfLibrary,
    lighting: Option<&LightingEnvironment>,
    materials: &BTreeMap<String, ProceduralMaterialSpec>,
    anatomies: &BTreeMap<String, WidgetAnatomySpec>,
) -> Result<(), String> {
    if let Some(env) = lighting {
        env.validate()?;
    }
    for (id, node) in sdf_library {
        node.validate(sdf_library)
            .map_err(|e| format!("SDF library entry '{id}' invalid: {e}"))?;
    }
    for (id, mat) in materials {
        if id != &mat.id {
            return Err(format!(
                "ProceduralMaterialSpec key '{id}' does not match spec id '{}'.",
                mat.id
            ));
        }
        mat.validate()?;
    }
    for (id, anatomy) in anatomies {
        if id != &anatomy.id {
            return Err(format!(
                "WidgetAnatomySpec key '{id}' does not match spec id '{}'.",
                anatomy.id
            ));
        }
        anatomy
            .validate(sdf_library)
            .map_err(|e| format!("WidgetAnatomySpec '{id}' invalid: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_ir_validates_materials_and_ordered_hybrid_layers() {
        let mut materials = BTreeMap::new();
        materials.insert(
            "mat.win95.face".into(),
            MaterialSpec {
                id: "mat.win95.face".into(),
                material: MaterialKind::Flat {
                    color: "#C0C0C0".into(),
                },
                required_capabilities: vec!["render.style".into()],
                fallback_material_id: None,
                ..Default::default()
            },
        );
        let mut components = BTreeMap::new();
        components.insert(
            "button".into(),
            CompiledComponentSpec {
                component_id: "button".into(),
                ucm_id: "ui.button".into(),
                role: "button".into(),
                min_size_px: [24.0, 22.0],
                padding_px: [3.0, 6.0, 3.0, 6.0],
                layers: vec![
                    GraphicalLayer {
                        id: "bg".into(),
                        anatomy_slot: "background".into(),
                        method: RenderingMethod::CssStyle,
                        z_order: 0,
                        material_id: Some("mat.win95.face".into()),
                        ..Default::default()
                    },
                    GraphicalLayer {
                        id: "bevel".into(),
                        anatomy_slot: "bevel".into(),
                        method: RenderingMethod::ProceduralBevel,
                        z_order: 1,
                        bevel: Some(BevelSpec {
                            kind: BevelKind::Raised,
                            outer_highlight: "#FFFFFF".into(),
                            inner_highlight: "#DFDFDF".into(),
                            inner_shadow: "#808080".into(),
                            outer_shadow: "#000000".into(),
                            depth_px: 2.0,
                            content_offset_px: [0.0, 0.0],
                        }),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
        );
        let ir = ThemeIr {
            schema_version: THEME_IR_SCHEMA_VERSION,
            theme_id: "doofusdock-winamp-classic".into(),
            name: "Winamp Classic".into(),
            mode: ThemeCompilationMode::FidelityFirst,
            source_sha256: "0".repeat(64),
            reference_dimensions: [550, 700],
            materials,
            components,
            ..Default::default()
        };
        ir.validate().unwrap();
        let json = serde_json::to_string(&ir).unwrap();
        let restored: ThemeIr = serde_json::from_str(&json).unwrap();
        assert_eq!(ir, restored);
    }

    #[test]
    fn expressive_contours_gradients_shadows_and_design_spec_round_trip() {
        let mut materials = BTreeMap::new();
        materials.insert(
            "mat.copper.grad".into(),
            MaterialSpec {
                id: "mat.copper.grad".into(),
                material: MaterialKind::LinearGradient {
                    angle_deg: 135.0,
                    stops: vec![
                        (0.0, "#E3B48B".into()),
                        (0.45, "#C98E62".into()),
                        (1.0, "#754423".into()),
                    ],
                },
                required_capabilities: vec!["render.gradient.multistop".into()],
                fallback_material_id: None,
                ..Default::default()
            },
        );
        materials.insert(
            "mat.dial.cap".into(),
            MaterialSpec {
                id: "mat.dial.cap".into(),
                material: MaterialKind::RadialGradient {
                    center: [0.4, 0.4],
                    radius: 0.6,
                    stops: vec![(0.0, "#F5CFA6".into()), (1.0, "#4F2E18".into())],
                },
                required_capabilities: vec!["render.gradient.radial".into()],
                fallback_material_id: None,
                ..Default::default()
            },
        );

        let mut components = BTreeMap::new();
        components.insert(
            "tab".into(),
            CompiledComponentSpec {
                component_id: "tab".into(),
                ucm_id: "ui.docking.tab".into(),
                role: "tab".into(),
                min_size_px: [64.0, 26.0],
                padding_px: [4.0, 12.0, 4.0, 12.0],
                layers: vec![GraphicalLayer {
                    id: "tab-poly".into(),
                    anatomy_slot: "background".into(),
                    method: RenderingMethod::ProceduralGeometry,
                    z_order: 0,
                    material_id: Some("mat.copper.grad".into()),
                    contour: Some(ContourSpec::Polygon {
                        space: ContourCoordSpace::Normalized,
                        points: vec![[0.06, 0.0], [0.94, 0.0], [1.0, 1.0], [0.0, 1.0]],
                    }),
                    stroke: Some(ContourStrokeSpec {
                        color: "#E3B48B".into(),
                        width_px: 1.5,
                        alignment: StrokeAlignment::Inside,
                        gradient_stops: vec![],
                        gradient_angle_deg: 0.0,
                    }),
                    shadows: vec![ShadowSpec {
                        inset: false,
                        offset_px: [0.0, 0.0],
                        blur_px: 8.0,
                        spread_px: 1.0,
                        color: "#1CE5D8".into(),
                    }],
                    blend_mode: BlendMode::Additive,
                    transform: Some(LayerTransformSpec {
                        translate_px: [0.0, 0.0],
                        scale: [1.0, 1.0],
                        rotate_deg: 0.0,
                        pivot: [0.5, 0.5],
                    }),
                    fixed_anchor: Some(FixedAnchorSpec {
                        edge: AnchorEdge::TopRight,
                        offset_px: [6.0, 6.0],
                        size_px: [8.0, 8.0],
                    }),
                    ..Default::default()
                }],
                state_layers: BTreeMap::new(),
                evidence: vec![],
                reference_bounds: Some([10, 10, 120, 32]),
                reference_regions: vec![ReferenceRegionMapping {
                    bounds_px: [10, 10, 120, 32],
                    weight: 1.0,
                    state: Some("selected".into()),
                    label: Some("primary-tab".into()),
                }],
            },
        );

        let spec = VisualDesignSpec {
            schema_version: VISUAL_DESIGN_SPEC_VERSION,
            palette: DesignPaletteSpec {
                surface_base: "#16171A".into(),
                surface_panel: "#1F2126".into(),
                surface_raised: "#2B2E35".into(),
                accent: "#1CE5D8".into(),
                text_primary: "#F2E6D5".into(),
                text_on_accent: "#0D1A19".into(),
                border: "#C98E62".into(),
                corner_radius_px: 4.0,
                typography_family: "Segoe UI, sans-serif".into(),
                title_size_px: 14.0,
                caption_size_px: 11.0,
                chrome_titlebar: Some("#211E1C".into()),
                chrome_titlebar_text: Some("#F2E6D5".into()),
                focus: Some("#1CE5D8".into()),
                typography_roles: BTreeMap::from([(
                    "titlebar".into(),
                    TypographyRoleSpec {
                        font_family: Some("Segoe UI".into()),
                        font_size_px: 14.0,
                        font_weight: 700,
                        color: "#F2E6D5".into(),
                        glow_color: Some("#1CE5D8".into()),
                        ..Default::default()
                    },
                )]),
            },
            materials,
            components,
            inline_assets: vec![],
            custom_shaders: vec![],
            strategy_decisions: vec![],
            ..Default::default()
        };
        spec.validate().unwrap();
        let json = serde_json::to_string(&spec).unwrap();
        let decoded: VisualDesignSpec = serde_json::from_str(&json).unwrap();
        assert_eq!(spec, decoded);
    }

    #[test]
    fn rejects_invalid_polygon_and_gradient_stops() {
        let mut materials = BTreeMap::new();
        materials.insert(
            "bad.grad".into(),
            MaterialSpec {
                id: "bad.grad".into(),
                material: MaterialKind::LinearGradient {
                    angle_deg: 90.0,
                    stops: vec![(0.0, "#FFFFFF".into())],
                },
                required_capabilities: vec![],
                fallback_material_id: None,
                ..Default::default()
            },
        );
        let components = BTreeMap::from([(
            "tab".into(),
            CompiledComponentSpec {
                component_id: "tab".into(),
                ucm_id: "ui.docking.tab".into(),
                role: "tab".into(),
                min_size_px: [40.0, 20.0],
                padding_px: [2.0; 4],
                layers: vec![GraphicalLayer {
                    id: "bad-poly".into(),
                    contour: Some(ContourSpec::Polygon {
                        space: ContourCoordSpace::Normalized,
                        points: vec![[0.0, 0.0], [1.0, 1.0]],
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            },
        )]);
        assert!(
            validate_materials_and_components(&materials, &components, &SdfLibrary::new()).is_err()
        );
    }

    #[test]
    fn theme_ir_and_design_spec_validate_effect_actions_and_preserve_legacy_json() {
        let mut comp = CompiledComponentSpec {
            component_id: "card".into(),
            ucm_id: "ui.panel".into(),
            role: "panel".into(),
            min_size_px: [80.0, 48.0],
            padding_px: [8.0; 4],
            layers: vec![GraphicalLayer {
                id: "fx".into(),
                effect_action_id: Some("action.cuivre.obsidian_card".into()),
                effect_action_params: BTreeMap::from([("light_angle_deg".into(), 120.0)]),
                ..Default::default()
            }],
            ..Default::default()
        };
        let ir = ThemeIr {
            schema_version: THEME_IR_SCHEMA_VERSION,
            theme_id: "cuivre-test".into(),
            name: "Cuivre Test".into(),
            components: BTreeMap::from([("card".into(), comp.clone())]),
            ..Default::default()
        };
        ir.validate().expect("builtin preset action validates");
        let encoded = serde_json::to_string(&ir).unwrap();
        let decoded: ThemeIr = serde_json::from_str(&encoded).unwrap();
        assert_eq!(ir, decoded);

        comp.layers[0].effect_action_id = Some("action.does_not_exist".into());
        let bad_ir = ThemeIr {
            schema_version: THEME_IR_SCHEMA_VERSION,
            theme_id: "cuivre-bad".into(),
            name: "Cuivre Bad".into(),
            components: BTreeMap::from([("card".into(), comp)]),
            ..Default::default()
        };
        assert!(bad_ir.validate().is_err());
    }

    #[test]
    fn theme_layout_blueprint_validates_and_preserves_legacy_json() {
        use crate::{
            BOX_LAYOUT_SCHEMA_VERSION, BoxLayoutSpec, BoxNodeSpec, LAYOUT_IR_SCHEMA_VERSION,
            LayoutIr, LayoutNodeSpec, LayoutSlotKind, ResponsivePolicy,
        };

        let legacy_json = r#"{
            "schema_version": 2,
            "theme_id": "legacy-theme",
            "name": "Legacy",
            "mode": "hybrid",
            "source_sha256": "0000000000000000000000000000000000000000000000000000000000000000",
            "reference_dimensions": [800, 600],
            "materials": {},
            "components": {
                "panel": {
                    "component_id": "panel",
                    "ucm_id": "ui.panel",
                    "role": "panel",
                    "min_size_px": [80.0, 40.0],
                    "padding_px": [4.0, 4.0, 4.0, 4.0],
                    "layers": [
                        {
                            "id": "bg",
                            "anatomy_slot": "background",
                            "method": "css_style",
                            "z_order": 0
                        }
                    ]
                }
            },
            "strategy_decisions": []
        }"#;
        let legacy: ThemeIr = serde_json::from_str(legacy_json).expect("legacy json parses");
        legacy.validate().expect("legacy json validates");
        assert!(legacy.layout.is_none());

        let mut ir = legacy;
        ir.layout = Some(ThemeLayoutBlueprint {
            layout_ir: Some(LayoutIr {
                schema_version: LAYOUT_IR_SCHEMA_VERSION,
                layout_id: "freeform-layout".into(),
                workspace_title: "Freeform".into(),
                reference_dimensions: [1024, 571],
                source_sha256: "abc".into(),
                evidence: vec![],
                root: LayoutNodeSpec {
                    id: "root".into(),
                    kind: LayoutSlotKind::Panel,
                    orientation: None,
                    weights: vec![],
                    title: Some("Main".into()),
                    panel_id: Some("main".into()),
                    semantic_region_id: Some("main".into()),
                    responsive: ResponsivePolicy::default(),
                    children: vec![],
                },
            }),
            box_layout: Some(BoxLayoutSpec {
                schema_version: BOX_LAYOUT_SCHEMA_VERSION,
                id: "freeform-box".into(),
                root: BoxNodeSpec {
                    id: "root".into(),
                    ..Default::default()
                },
            }),
            region_bounds_px: BTreeMap::from([("main".into(), [0.0, 0.0, 1024.0, 571.0])]),
        });
        ir.validate().expect("layout blueprint validates");
        let encoded = serde_json::to_string(&ir).unwrap();
        let decoded: ThemeIr = serde_json::from_str(&encoded).unwrap();
        assert_eq!(ir, decoded);
    }
}
