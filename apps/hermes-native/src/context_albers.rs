//! Pure, bounded preview of the original Doofus Albers color checks.
//! Source: robertheadley/Hermes-Doofus at 0278571393b0ae98fd016b67cfd32f66cee986ee,
//! doofus_hermes/domain/albers.py and doofus_hermes/services/albers.py.

use serde::{Deserialize, Serialize};

const NORMAL_TEXT_MIN_RATIO: f64 = 4.5;
const LARGE_TEXT_MIN_RATIO: f64 = 3.0;
const NON_TEXT_UI_MIN_RATIO: f64 = 3.0;
const DOOFUS_STATE_MIN_DELTA_E_OK: f64 = 0.08;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AlbersInput {
    pub(crate) foreground: String,
    pub(crate) background: String,
    #[serde(default)]
    pub(crate) distinguish_from: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct AlbersReport {
    foreground: String,
    background: String,
    foreground_oklch: Oklch,
    background_oklch: Oklch,
    wcag_contrast: ContrastCheck,
    #[serde(skip_serializing_if = "Option::is_none")]
    state_distinguishability: Option<StateCheck>,
}

#[derive(Debug, Serialize)]
struct ContrastCheck {
    ratio: f64,
    normal_text_aa: ContrastThreshold,
    large_text_aa: ContrastThreshold,
    non_text_ui_aa: ContrastThreshold,
}

#[derive(Debug, Serialize)]
struct ContrastThreshold {
    minimum_ratio: f64,
    meets_minimum: bool,
    success_criterion: &'static str,
}

#[derive(Debug, Serialize)]
struct StateCheck {
    distinguish_from: String,
    delta_e_ok: f64,
    minimum_delta_e_ok: f64,
    meets_minimum: bool,
    authority: &'static str,
}

#[derive(Clone, Copy, Debug)]
struct Rgb(u8, u8, u8);

#[derive(Clone, Copy, Debug)]
struct Oklab {
    l: f64,
    a: f64,
    b: f64,
}

#[derive(Debug, Serialize)]
struct Oklch {
    l: f64,
    c: f64,
    h: f64,
}

impl Rgb {
    fn parse(input: &str) -> Result<Self, &'static str> {
        const INVALID_COLOR: &str = "Albers requires opaque sRGB in #RGB or #RRGGBB form; resolve CSS tokens and composite alpha first";
        let hex = input.strip_prefix('#').ok_or(INVALID_COLOR)?.as_bytes();
        if !matches!(hex.len(), 3 | 6) {
            return Err(INVALID_COLOR);
        }
        let mut nibble = [0; 6];
        for (digit, slot) in hex.iter().zip(&mut nibble) {
            *slot = match digit {
                b'0'..=b'9' => digit - b'0',
                b'a'..=b'f' => digit - b'a' + 10,
                b'A'..=b'F' => digit - b'A' + 10,
                _ => return Err(INVALID_COLOR),
            };
        }
        let channel = |index| {
            if hex.len() == 3 {
                17 * nibble[index]
            } else {
                16 * nibble[2 * index] + nibble[2 * index + 1]
            }
        };
        Ok(Self(channel(0), channel(1), channel(2)))
    }

    fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    fn linear(self) -> [f64; 3] {
        [self.0, self.1, self.2].map(|channel| {
            let c = f64::from(channel) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
    }

    fn luminance(self) -> f64 {
        let [r, g, b] = self.linear();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    fn oklab(self) -> Oklab {
        let [r, g, b] = self.linear();
        // Björn Ottosson's published sRGB -> OKLab transform.
        let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
        let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
        let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
        Oklab {
            l: 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            a: 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            b: 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
        }
    }
}

impl Oklab {
    fn oklch(self) -> Oklch {
        let c = self.a.hypot(self.b);
        Oklch {
            l: self.l,
            c,
            h: if c > 1e-9 {
                self.b.atan2(self.a).to_degrees().rem_euclid(360.0)
            } else {
                0.0
            },
        }
    }

    fn distance(self, other: Self) -> f64 {
        let dl = self.l - other.l;
        let da = self.a - other.a;
        let db = self.b - other.b;
        (dl * dl + da * da + db * db).sqrt()
    }
}

pub(crate) fn analyze(input: AlbersInput) -> Result<AlbersReport, &'static str> {
    let foreground = Rgb::parse(&input.foreground)?;
    let background = Rgb::parse(&input.background)?;
    let distinguish_from = input
        .distinguish_from
        .as_deref()
        .map(Rgb::parse)
        .transpose()?;
    let fg_luminance = foreground.luminance();
    let bg_luminance = background.luminance();
    let ratio = (fg_luminance.max(bg_luminance) + 0.05) / (fg_luminance.min(bg_luminance) + 0.05);
    let fg_lab = foreground.oklab();
    // Compare full precision, without rounding a failing value upward.
    let threshold = |minimum_ratio, success_criterion| ContrastThreshold {
        minimum_ratio,
        meets_minimum: ratio >= minimum_ratio,
        success_criterion,
    };
    Ok(AlbersReport {
        foreground: foreground.hex(),
        background: background.hex(),
        foreground_oklch: fg_lab.oklch(),
        background_oklch: background.oklab().oklch(),
        wcag_contrast: ContrastCheck {
            ratio,
            normal_text_aa: threshold(NORMAL_TEXT_MIN_RATIO, "WCAG 2.2 SC 1.4.3"),
            large_text_aa: threshold(LARGE_TEXT_MIN_RATIO, "WCAG 2.2 SC 1.4.3"),
            non_text_ui_aa: threshold(NON_TEXT_UI_MIN_RATIO, "WCAG 2.2 SC 1.4.11"),
        },
        state_distinguishability: distinguish_from.map(|reference| {
            let delta_e_ok = fg_lab.distance(reference.oklab());
            StateCheck {
                distinguish_from: reference.hex(),
                delta_e_ok,
                minimum_delta_e_ok: DOOFUS_STATE_MIN_DELTA_E_OK,
                meets_minimum: delta_e_ok >= DOOFUS_STATE_MIN_DELTA_E_OK,
                authority: "Doofus Albers state separation policy",
            }
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure(foreground: &str, background: &str, distinguish_from: Option<&str>) -> AlbersReport {
        analyze(AlbersInput {
            foreground: foreground.into(),
            background: background.into(),
            distinguish_from: distinguish_from.map(str::to_owned),
        })
        .unwrap()
    }

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-10, "{actual} != {expected}");
    }

    #[test]
    fn contrast_references_and_full_precision_checks() {
        let white_black = measure("#FFF", "#000", None);
        assert_eq!(white_black.foreground, "#ffffff");
        close(white_black.wcag_contrast.ratio, 21.0);
        close(
            measure("#000", "#FFF", None).wcag_contrast.ratio,
            white_black.wcag_contrast.ratio,
        );
        assert!(
            measure("#767676", "#FFF", None)
                .wcag_contrast
                .normal_text_aa
                .meets_minimum
        );
        assert!(
            !measure("#777", "#FFF", None)
                .wcag_contrast
                .normal_text_aa
                .meets_minimum
        );
        let same = measure("#FFF", "#FFF", None);
        assert!(!same.wcag_contrast.large_text_aa.meets_minimum);
        assert!(!same.wcag_contrast.non_text_ui_aa.meets_minimum);
    }

    #[test]
    fn agrees_with_pinned_python_reference_for_oklch_and_separation() {
        // Directly evaluated with the pinned Python domain, not rounded display values.
        let far = measure("#3b82f6", "#fff", Some("#f97316"));
        close(far.wcag_contrast.ratio, 3.6779011537825332);
        assert!(far.wcag_contrast.large_text_aa.meets_minimum);
        assert!(far.wcag_contrast.non_text_ui_aa.meets_minimum);
        assert!(!far.wcag_contrast.normal_text_aa.meets_minimum);
        close(far.foreground_oklch.l, 0.6230830295087604);
        close(far.foreground_oklch.c, 0.18801471201981484);
        close(far.foreground_oklch.h, 259.8145266738871);
        let far_check = far.state_distinguishability.unwrap();
        close(far_check.delta_e_ok, 0.36920244998432933);
        assert!(far_check.meets_minimum);
        let near = measure("#3b82f6", "#fff", Some("#3b82f7"));
        let near_check = near.state_distinguishability.unwrap();
        close(near_check.delta_e_ok, 0.0015030094104356803);
        assert!(!near_check.meets_minimum);
        close(
            measure("#3b82f6", "#fff", Some("#3b82f6"))
                .state_distinguishability
                .unwrap()
                .delta_e_ok,
            0.0,
        );
    }

    #[test]
    fn rejects_ambiguous_inputs_instead_of_ignoring_alpha_or_guessing() {
        for color in [
            "#abcd",
            "#123456ff",
            "#12345678",
            "rgba(0,0,0,0)",
            "transparent",
            "var(--accent)",
            "white",
            "#ffé",
            " #fff",
            "#fff\n",
            "",
        ] {
            for (fg, bg, reference) in [
                (color, "#fff", None),
                ("#fff", color, None),
                ("#fff", "#000", Some(color)),
            ] {
                assert!(
                    analyze(AlbersInput {
                        foreground: fg.into(),
                        background: bg.into(),
                        distinguish_from: reference.map(str::to_owned),
                    })
                    .is_err(),
                    "accepted {color:?}"
                );
            }
        }
    }
}
