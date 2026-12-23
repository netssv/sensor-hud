//! Matte, non-neon, non-blue color palettes following ui-design-principles.

use crate::theme_glass::GLASS_THEMES;

pub type Rgb = (f64, f64, f64);
pub type Rgba = (f64, f64, f64, f64);

#[derive(Clone, Copy, Debug)]
pub struct ThemePalette {
    pub id: &'static str,
    pub name: &'static str,
    pub is_light: bool,
    pub bg: Rgba,
    pub card_bg: Rgba,
    pub well_bg: Rgba,
    pub border: Rgba,
    pub divider: Rgba,
    pub track: Rgba,
    pub text_hi: Rgb,
    pub text_mid: Rgb,
    pub text_lo: Rgb,
    pub primary: Rgb,
    pub secondary: Rgb,
    pub tertiary: Rgb,
    pub danger: Rgb,
    pub dot: Rgb,
}

impl ThemePalette {
    pub fn is_transparent(&self) -> bool {
        self.bg.3 < 0.75
    }
}

pub const THEMES: &[ThemePalette] = &[
    ThemePalette {
        id: "graphite",
        name: "Grafito Mate",
        is_light: false,
        bg: (0.102, 0.098, 0.090, 0.94),
        card_bg: (0.137, 0.129, 0.118, 0.92),
        well_bg: (0.082, 0.078, 0.072, 0.96),
        border: (1.00, 0.973, 0.933, 0.11),
        divider: (1.00, 0.973, 0.933, 0.08),
        track: (1.00, 0.973, 0.933, 0.11),
        text_hi: (0.949, 0.933, 0.902),
        text_mid: (0.835, 0.808, 0.768),
        text_lo: (0.710, 0.682, 0.642),
        primary: (0.851, 0.420, 0.220),
        secondary: (0.435, 0.659, 0.478),
        tertiary: (0.788, 0.596, 0.275),
        danger: (0.812, 0.322, 0.275),
        dot: (0.435, 0.659, 0.478),
    },
    ThemePalette {
        id: "alabaster",
        name: "Papel Editorial",
        is_light: true,
        bg: (0.957, 0.941, 0.910, 0.96),
        card_bg: (0.910, 0.886, 0.835, 0.95),
        well_bg: (0.875, 0.847, 0.792, 0.96),
        border: (0.110, 0.102, 0.090, 0.13),
        divider: (0.110, 0.102, 0.090, 0.10),
        track: (0.110, 0.102, 0.090, 0.11),
        text_hi: (0.110, 0.102, 0.090),
        text_mid: (0.215, 0.198, 0.176),
        text_lo: (0.320, 0.298, 0.268),
        primary: (0.780, 0.294, 0.161),
        secondary: (0.204, 0.451, 0.314),
        tertiary: (0.722, 0.518, 0.157),
        danger: (0.761, 0.235, 0.196),
        dot: (0.204, 0.451, 0.314),
    },
    ThemePalette {
        id: "braun",
        name: "Instrumento Braun",
        is_light: false,
        bg: (0.129, 0.129, 0.122, 0.95),
        card_bg: (0.094, 0.094, 0.086, 0.95),
        well_bg: (0.075, 0.075, 0.070, 0.96),
        border: (0.96, 0.95, 0.93, 0.12),
        divider: (0.96, 0.95, 0.93, 0.09),
        track: (0.96, 0.95, 0.93, 0.12),
        text_hi: (0.957, 0.953, 0.937),
        text_mid: (0.830, 0.822, 0.798),
        text_lo: (0.695, 0.686, 0.660),
        primary: (0.878, 0.482, 0.141),
        secondary: (0.486, 0.604, 0.404),
        tertiary: (0.812, 0.659, 0.298),
        danger: (0.820, 0.318, 0.255),
        dot: (0.878, 0.482, 0.141),
    },
    ThemePalette {
        id: "forest",
        name: "Bosque Cálido",
        is_light: false,
        bg: (0.090, 0.110, 0.094, 0.94),
        card_bg: (0.125, 0.153, 0.129, 0.94),
        well_bg: (0.071, 0.086, 0.075, 0.96),
        border: (0.937, 0.945, 0.922, 0.11),
        divider: (0.937, 0.945, 0.922, 0.08),
        track: (0.937, 0.945, 0.922, 0.11),
        text_hi: (0.937, 0.945, 0.922),
        text_mid: (0.815, 0.840, 0.808),
        text_lo: (0.680, 0.712, 0.676),
        primary: (0.482, 0.702, 0.541),
        secondary: (0.784, 0.635, 0.337),
        tertiary: (0.812, 0.416, 0.267),
        danger: (0.820, 0.340, 0.290),
        dot: (0.482, 0.702, 0.541),
    },
    ThemePalette {
        id: "monochrome",
        name: "Tinta Monocromo",
        is_light: false,
        bg: (0.086, 0.086, 0.086, 0.94),
        card_bg: (0.125, 0.125, 0.125, 0.94),
        well_bg: (0.065, 0.065, 0.065, 0.96),
        border: (1.00, 1.00, 1.00, 0.12),
        divider: (1.00, 1.00, 1.00, 0.08),
        track: (1.00, 1.00, 1.00, 0.12),
        text_hi: (0.957, 0.957, 0.949),
        text_mid: (0.835, 0.835, 0.820),
        text_lo: (0.695, 0.695, 0.678),
        primary: (0.878, 0.878, 0.863),
        secondary: (0.760, 0.760, 0.745),
        tertiary: (0.660, 0.660, 0.645),
        danger: (0.812, 0.322, 0.275),
        dot: (0.878, 0.878, 0.863),
    },
];

pub fn all_themes() -> Vec<&'static ThemePalette> {
    THEMES.iter().chain(GLASS_THEMES.iter()).collect()
}

pub fn is_valid_theme(id: &str) -> bool {
    THEMES.iter().chain(GLASS_THEMES.iter()).any(|t| t.id == id)
}

pub fn theme_by_id(id: &str) -> &'static ThemePalette {
    THEMES
        .iter()
        .chain(GLASS_THEMES.iter())
        .find(|t| t.id == id)
        .unwrap_or(&THEMES[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_themes_exist_and_fallback_works() {
        assert_eq!(all_themes().len(), 8);
        assert!(is_valid_theme("graphite"));
        assert!(is_valid_theme("alabaster"));
        assert!(is_valid_theme("smoked-glass"));
        assert!(is_valid_theme("clear-hud"));
        assert!(is_valid_theme("frosted-linen"));
        assert!(theme_by_id("clear-hud").is_transparent());
        assert!(!theme_by_id("graphite").is_transparent());
        assert!(!is_valid_theme("obsidian"));
        assert_eq!(theme_by_id("unknown").id, "graphite");
    }
}
