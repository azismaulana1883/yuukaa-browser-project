use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Light,
    Dark,
    #[default]
    System,
}

impl ThemeMode {
    pub fn from_id(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" | "white" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }

    /// Resolves effective dark/light state using the live OS theme when set to `System`.
    pub fn resolve_dark(self, system_dark: bool) -> bool {
        match self {
            Self::Light => false,
            Self::Dark => true,
            Self::System => system_dark,
        }
    }
}

/// Raycast-inspired restrained accents over Void Black / Ink (Dark) and Paper-Key (Light).
/// Legacy IDs remain deserializable via aliases for seamless upgrades.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AccentPreset {
    #[default]
    Coral,
    #[serde(alias = "aurora_violet", alias = "abyssal_teal")]
    Blue,
    #[serde(alias = "pure_oled")]
    Graphite,
    #[serde(alias = "sakura_dusk")]
    Sage,
    #[serde(alias = "solar_amber")]
    Amber,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccentPalette {
    pub id: &'static str,
    pub label: &'static str,
    pub primary_light: &'static str,
    pub primary_dark: &'static str,
    pub bg_light: &'static str,
    pub bg_dark: &'static str,
}

impl AccentPreset {
    pub fn id(self) -> &'static str {
        match self {
            Self::Coral => "coral",
            Self::Blue => "blue",
            Self::Graphite => "graphite",
            Self::Sage => "sage",
            Self::Amber => "amber",
        }
    }

    pub fn palette(self) -> AccentPalette {
        match self {
            Self::Coral => AccentPalette {
                id: "coral",
                label: "Coral",
                primary_light: "#C02E2E",
                primary_dark: "#FF6363",
                bg_light: "#F5F5F7",
                bg_dark: "#040506",
            },
            Self::Blue => AccentPalette {
                id: "blue",
                label: "Cobalt",
                primary_light: "#1D4ED8",
                primary_dark: "#7AA2F7",
                bg_light: "#F5F5F7",
                bg_dark: "#040506",
            },
            Self::Graphite => AccentPalette {
                id: "graphite",
                label: "Graphite",
                primary_light: "#27272A",
                primary_dark: "#E6E6E6",
                bg_light: "#F5F5F7",
                bg_dark: "#040506",
            },
            Self::Sage => AccentPalette {
                id: "sage",
                label: "Teal",
                primary_light: "#0F766E",
                primary_dark: "#5EBAB0",
                bg_light: "#F5F5F7",
                bg_dark: "#040506",
            },
            Self::Amber => AccentPalette {
                id: "amber",
                label: "Amber",
                primary_light: "#A14B0B",
                primary_dark: "#E5A952",
                bg_light: "#F5F5F7",
                bg_dark: "#040506",
            },
        }
    }
}

pub fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some((r, g, b))
}

pub fn relative_luminance(rgb: (u8, u8, u8)) -> f64 {
    let ch = |v: u8| {
        let s = v as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(rgb.0) + 0.7152 * ch(rgb.1) + 0.0722 * ch(rgb.2)
}

pub fn contrast_ratio(fg_hex: &str, bg_hex: &str) -> Option<f64> {
    let l1 = relative_luminance(parse_hex_rgb(fg_hex)?);
    let l2 = relative_luminance(parse_hex_rgb(bg_hex)?);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    Some((hi + 0.05) / (lo + 0.05))
}

/// Picks a balanced, readable accent hex from sampled RGB wallpaper pixels (100% offline).
pub fn extract_accent_from_rgb_samples(samples: &[(u8, u8, u8)]) -> String {
    if samples.is_empty() {
        return AccentPreset::Coral.palette().primary_dark.to_string();
    }
    let mut best = (96u8, 165u8, 250u8);
    let mut best_score = -1.0f64;
    for &(r, g, b) in samples {
        let max = r.max(g).max(b) as f64;
        let min = r.min(g).min(b) as f64;
        let sat = if max == 0.0 { 0.0 } else { (max - min) / max };
        let lum = relative_luminance((r, g, b));
        let lum_score = 1.0 - (lum - 0.35).abs();
        let score = sat * 0.7 + lum_score * 0.3;
        if score > best_score {
            best_score = score;
            best = (r, g, b);
        }
    }
    format!("#{:02X}{:02X}{:02X}", best.0, best.1, best.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_mode_resolves_light_dark_and_system() {
        assert!(!ThemeMode::Light.resolve_dark(true));
        assert!(ThemeMode::Dark.resolve_dark(false));
        assert!(ThemeMode::System.resolve_dark(true));
        assert!(!ThemeMode::System.resolve_dark(false));
        assert_eq!(ThemeMode::from_id("white"), ThemeMode::Light);
        assert_eq!(ThemeMode::from_id("system"), ThemeMode::System);
        assert_eq!(ThemeMode::default(), ThemeMode::System);
    }

    #[test]
    fn all_neutral_accents_pass_wcag_aa_on_light_and_dark() {
        for preset in [
            AccentPreset::Coral,
            AccentPreset::Blue,
            AccentPreset::Graphite,
            AccentPreset::Sage,
            AccentPreset::Amber,
        ] {
            let p = preset.palette();
            let text_dark = contrast_ratio("#FFFFFF", p.bg_dark).unwrap();
            let text_light = contrast_ratio("#111214", p.bg_light).unwrap();
            assert!(text_dark >= 12.0, "{} dark text contrast: {text_dark}", p.label);
            assert!(text_light >= 12.0, "{} light text contrast: {text_light}", p.label);

            let acc_dark = contrast_ratio(p.primary_dark, p.bg_dark).unwrap();
            let acc_light = contrast_ratio(p.primary_light, p.bg_light).unwrap();
            assert!(acc_dark >= 4.5, "{} dark accent contrast: {acc_dark}", p.label);
            assert!(acc_light >= 4.5, "{} light accent contrast: {acc_light}", p.label);
        }
    }

    #[test]
    fn legacy_accent_ids_migrate_cleanly() {
        let a: AccentPreset = serde_json::from_str("\"aurora_violet\"").unwrap();
        assert_eq!(a, AccentPreset::Blue);
        let b: AccentPreset = serde_json::from_str("\"pure_oled\"").unwrap();
        assert_eq!(b, AccentPreset::Graphite);
    }

    #[test]
    fn adaptive_accent_picks_vibrant_pixel_and_falls_back_to_blue() {
        assert_eq!(extract_accent_from_rgb_samples(&[]), "#FF6363");
        let picked = extract_accent_from_rgb_samples(&[(20, 20, 20), (40, 210, 190), (240, 240, 240)]);
        assert_eq!(picked, "#28D2BE");
    }
}
