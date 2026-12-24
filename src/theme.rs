//! Color schemes and metrics.
//!
//! Token names follow Win32 `SystemColors` exactly, so a scheme is the same
//! table Windows itself used. Values are ported from Classic.Avalonia
//! (MIT, BAndysc), with two corrections back to real Windows 98 for the
//! Classic scheme: `control_light` is `#dfdfdf` (COLOR_3DLIGHT) and
//! `desktop` is the teal `#008080`.

use gpui_kit::{Background, Fill, Hsla, Rgba, rgb};

/// A 24-bit color, stored as `0xRRGGBB` so schemes stay `const`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb(pub u32);

impl Rgb {
    pub const fn r(self) -> u8 {
        (self.0 >> 16) as u8
    }
    pub const fn g(self) -> u8 {
        (self.0 >> 8) as u8
    }
    pub const fn b(self) -> u8 {
        self.0 as u8
    }
}

impl From<Rgb> for Rgba {
    fn from(c: Rgb) -> Self {
        rgb(c.0)
    }
}

impl From<Rgb> for Background {
    fn from(c: Rgb) -> Self {
        Rgba::from(c).into()
    }
}

impl From<Rgb> for Fill {
    fn from(c: Rgb) -> Self {
        Rgba::from(c).into()
    }
}

impl From<Rgb> for Hsla {
    fn from(c: Rgb) -> Self {
        Rgba::from(c).into()
    }
}

/// One classic color scheme: the full Win32 system-color table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scheme {
    pub name: &'static str,
    pub active_border: Rgb,
    pub active_caption: Rgb,
    pub active_caption_text: Rgb,
    pub app_workspace: Rgb,
    pub control: Rgb,
    pub control_dark: Rgb,
    pub control_dark_dark: Rgb,
    pub control_light: Rgb,
    pub control_light_light: Rgb,
    pub control_text: Rgb,
    pub desktop: Rgb,
    pub gradient_active_caption: Rgb,
    pub gradient_inactive_caption: Rgb,
    pub gray_text: Rgb,
    pub highlight: Rgb,
    pub highlight_text: Rgb,
    pub hot_track: Rgb,
    pub inactive_border: Rgb,
    pub inactive_caption: Rgb,
    pub inactive_caption_text: Rgb,
    pub info: Rgb,
    pub info_text: Rgb,
    pub menu: Rgb,
    pub menu_bar: Rgb,
    pub menu_highlight: Rgb,
    pub menu_text: Rgb,
    pub scroll_bar: Rgb,
    pub window: Rgb,
    pub window_frame: Rgb,
    pub window_text: Rgb,
}

impl Scheme {
    pub const CLASSIC: Scheme = Scheme {
        name: "Classic",
        active_border: Rgb(0xc0c0c0),
        active_caption: Rgb(0x000080),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0x808080),
        control: Rgb(0xc0c0c0),
        control_dark: Rgb(0x808080),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0xdfdfdf),
        control_light_light: Rgb(0xffffff),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x008080),
        gradient_active_caption: Rgb(0x1084d0),
        gradient_inactive_caption: Rgb(0xb5b5b5),
        gray_text: Rgb(0x808080),
        highlight: Rgb(0x000080),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0x000080),
        inactive_border: Rgb(0xc0c0c0),
        inactive_caption: Rgb(0x808080),
        inactive_caption_text: Rgb(0xc0c0c0),
        info: Rgb(0xffffe1),
        info_text: Rgb(0x000000),
        menu: Rgb(0xc0c0c0),
        menu_bar: Rgb(0xc0c0c0),
        menu_highlight: Rgb(0x000080),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xc0c0c0),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const STANDARD: Scheme = Scheme {
        name: "Standard",
        active_border: Rgb(0xd4d0c8),
        active_caption: Rgb(0x0a246a),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0x808080),
        control: Rgb(0xd4d0c8),
        control_dark: Rgb(0x808080),
        control_dark_dark: Rgb(0x404040),
        control_light: Rgb(0xd4d0c8),
        control_light_light: Rgb(0xffffff),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x3a6ea5),
        gradient_active_caption: Rgb(0xa6caf0),
        gradient_inactive_caption: Rgb(0xc0c0c0),
        gray_text: Rgb(0x808080),
        highlight: Rgb(0x0a246a),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0x000080),
        inactive_border: Rgb(0xd4d0c8),
        inactive_caption: Rgb(0x808080),
        inactive_caption_text: Rgb(0xd4d0c8),
        info: Rgb(0xffffe1),
        info_text: Rgb(0x000000),
        menu: Rgb(0xd4d0c8),
        menu_bar: Rgb(0xece9d8),
        menu_highlight: Rgb(0x316ac5),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xd4d0c8),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const BRICK: Scheme = Scheme {
        name: "Brick",
        active_border: Rgb(0xc2bfa5),
        active_caption: Rgb(0x800000),
        active_caption_text: Rgb(0xe1e0d2),
        app_workspace: Rgb(0xe1e0d2),
        control: Rgb(0xc2bfa5),
        control_dark: Rgb(0x8d8961),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0xc2bfa5),
        control_light_light: Rgb(0xe1e0d2),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x420000),
        gradient_active_caption: Rgb(0xb07440),
        gradient_inactive_caption: Rgb(0xc8b870),
        gray_text: Rgb(0x8d8961),
        highlight: Rgb(0x8d8961),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0x800000),
        inactive_border: Rgb(0xc2bfa5),
        inactive_caption: Rgb(0x8d8961),
        inactive_caption_text: Rgb(0xe1e0d2),
        info: Rgb(0xe1e0d2),
        info_text: Rgb(0x800000),
        menu: Rgb(0xc2bfa5),
        menu_bar: Rgb(0xc2bfa5),
        menu_highlight: Rgb(0x8d8961),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xe1e0d2),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const WHEAT: Scheme = Scheme {
        name: "Wheat",
        active_border: Rgb(0xdedea0),
        active_caption: Rgb(0x808000),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0xbcbc41),
        control: Rgb(0xdedea0),
        control_dark: Rgb(0xbcbc41),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0xdedea0),
        control_light_light: Rgb(0xeeeed0),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x00401d),
        gradient_active_caption: Rgb(0xc8b048),
        gradient_inactive_caption: Rgb(0xb8b880),
        gray_text: Rgb(0xbcbc41),
        highlight: Rgb(0x808000),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0x808000),
        inactive_border: Rgb(0xdedea0),
        inactive_caption: Rgb(0xbcbc41),
        inactive_caption_text: Rgb(0xffffff),
        info: Rgb(0xffffff),
        info_text: Rgb(0x000000),
        menu: Rgb(0xdedea0),
        menu_bar: Rgb(0xdedea0),
        menu_highlight: Rgb(0x808000),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xeeeed0),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const MARINE: Scheme = Scheme {
        name: "Marine",
        active_border: Rgb(0x88c0b8),
        active_caption: Rgb(0x000080),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0x4b8d84),
        control: Rgb(0x88c0b8),
        control_dark: Rgb(0x489088),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0x88c0b8),
        control_light_light: Rgb(0xc8e0d8),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x2c4e47),
        gradient_active_caption: Rgb(0x18b4c0),
        gradient_inactive_caption: Rgb(0x78ccd8),
        gray_text: Rgb(0x489088),
        highlight: Rgb(0x000080),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0x000080),
        inactive_border: Rgb(0x88c0b8),
        inactive_caption: Rgb(0x489088),
        inactive_caption_text: Rgb(0xc0c0c0),
        info: Rgb(0xc8e0d8),
        info_text: Rgb(0x000000),
        menu: Rgb(0x88c0b8),
        menu_bar: Rgb(0x88c0b8),
        menu_highlight: Rgb(0x000080),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xc8e0d8),
        window: Rgb(0xc8e0d8),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const SPROUCE: Scheme = Scheme {
        name: "Sprouce",
        active_border: Rgb(0xa2c8a9),
        active_caption: Rgb(0x599764),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0xd0e3d3),
        control: Rgb(0xa2c8a9),
        control_dark: Rgb(0x599764),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0xa2c8a9),
        control_light_light: Rgb(0xd0e3d3),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x213f21),
        gradient_active_caption: Rgb(0x98c8e8),
        gradient_inactive_caption: Rgb(0xa8ccb0),
        gray_text: Rgb(0x599764),
        highlight: Rgb(0x599764),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0x599764),
        inactive_border: Rgb(0xa2c8a9),
        inactive_caption: Rgb(0x808080),
        inactive_caption_text: Rgb(0xd0e3d3),
        info: Rgb(0xffffff),
        info_text: Rgb(0x000000),
        menu: Rgb(0xa2c8a9),
        menu_bar: Rgb(0xa2c8a9),
        menu_highlight: Rgb(0x599764),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xd0e3d3),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const PLUM: Scheme = Scheme {
        name: "Plum",
        active_border: Rgb(0xa89890),
        active_caption: Rgb(0x484060),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0x74635a),
        control: Rgb(0xa89890),
        control_dark: Rgb(0x786058),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0xa89890),
        control_light_light: Rgb(0xd8d0c8),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x402840),
        gradient_active_caption: Rgb(0xa084b8),
        gradient_inactive_caption: Rgb(0xa89878),
        gray_text: Rgb(0x786058),
        highlight: Rgb(0x008080),
        highlight_text: Rgb(0xd8d0c8),
        hot_track: Rgb(0x484060),
        inactive_border: Rgb(0xa89890),
        inactive_caption: Rgb(0x786058),
        inactive_caption_text: Rgb(0xa89890),
        info: Rgb(0xd5ccc8),
        info_text: Rgb(0x300058),
        menu: Rgb(0xa89890),
        menu_bar: Rgb(0xa89890),
        menu_highlight: Rgb(0x008080),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xd8d0c8),
        window: Rgb(0xd8d0c8),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const ROSE: Scheme = Scheme {
        name: "Rose",
        active_border: Rgb(0xcfafb7),
        active_caption: Rgb(0x9f6070),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0x9f6070),
        control: Rgb(0xcfafb7),
        control_dark: Rgb(0x9f6070),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0xcfafb7),
        control_light_light: Rgb(0xe7d8dc),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x808080),
        gradient_active_caption: Rgb(0xd8ccd0),
        gradient_inactive_caption: Rgb(0xd0d4d0),
        gray_text: Rgb(0x9f6070),
        highlight: Rgb(0x9f6070),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0x9f6070),
        inactive_border: Rgb(0xcfafb7),
        inactive_caption: Rgb(0xa0a0a4),
        inactive_caption_text: Rgb(0x7d7d7d),
        info: Rgb(0xffffff),
        info_text: Rgb(0x000000),
        menu: Rgb(0xcfafb7),
        menu_bar: Rgb(0xcfafb7),
        menu_highlight: Rgb(0x9f6070),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xcfafb7),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const STORM: Scheme = Scheme {
        name: "Storm",
        active_border: Rgb(0xc0c0c0),
        active_caption: Rgb(0x800080),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0x808080),
        control: Rgb(0xc0c0c0),
        control_dark: Rgb(0x808080),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0xc0c0c0),
        control_light_light: Rgb(0xffffff),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x000000),
        gradient_active_caption: Rgb(0x388cb0),
        gradient_inactive_caption: Rgb(0xa8aca8),
        gray_text: Rgb(0x808080),
        highlight: Rgb(0x800080),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0x800080),
        inactive_border: Rgb(0xc0c0c0),
        inactive_caption: Rgb(0x808080),
        inactive_caption_text: Rgb(0xc0c0c0),
        info: Rgb(0xffffff),
        info_text: Rgb(0x800080),
        menu: Rgb(0xc0c0c0),
        menu_bar: Rgb(0xc0c0c0),
        menu_highlight: Rgb(0x800080),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xc0c0c0),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const DESERT: Scheme = Scheme {
        name: "Desert",
        active_border: Rgb(0xd5ccbb),
        active_caption: Rgb(0x008080),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0xa28d68),
        control: Rgb(0xd5ccbb),
        control_dark: Rgb(0xa28d68),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0xd5ccbb),
        control_light_light: Rgb(0xeae6dd),
        control_text: Rgb(0x000000),
        desktop: Rgb(0xa28d68),
        gradient_active_caption: Rgb(0x84bdaa),
        gradient_inactive_caption: Rgb(0xe8d080),
        gray_text: Rgb(0xa28d68),
        highlight: Rgb(0x008080),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0x008080),
        inactive_border: Rgb(0xd5ccbb),
        inactive_caption: Rgb(0xa28d68),
        inactive_caption_text: Rgb(0xffffff),
        info: Rgb(0xffffff),
        info_text: Rgb(0x000000),
        menu: Rgb(0xd5ccbb),
        menu_bar: Rgb(0xd5ccbb),
        menu_highlight: Rgb(0x008080),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xeae6dd),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const EGGPLANT: Scheme = Scheme {
        name: "Eggplant",
        active_border: Rgb(0x90b0a8),
        active_caption: Rgb(0x588078),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0x808080),
        control: Rgb(0x90b0a8),
        control_dark: Rgb(0x588078),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0x90b0a8),
        control_light_light: Rgb(0xc8d8d8),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x400040),
        gradient_active_caption: Rgb(0x834b83),
        gradient_inactive_caption: Rgb(0xcbbdd2),
        gray_text: Rgb(0x588078),
        highlight: Rgb(0x588078),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0x588078),
        inactive_border: Rgb(0x90b0a8),
        inactive_caption: Rgb(0x90b0a8),
        inactive_caption_text: Rgb(0x588078),
        info: Rgb(0xffffff),
        info_text: Rgb(0x800080),
        menu: Rgb(0x90b0a8),
        menu_bar: Rgb(0x90b0a8),
        menu_highlight: Rgb(0x588078),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0x90b0a8),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const STARS_AND_STRIPES: Scheme = Scheme {
        name: "StarsAndStripes",
        active_border: Rgb(0xc0c0c0),
        active_caption: Rgb(0x800000),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0xffffff),
        control: Rgb(0xc0c0c0),
        control_dark: Rgb(0x808080),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0xc0c0c0),
        control_light_light: Rgb(0xffffff),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x000042),
        gradient_active_caption: Rgb(0x0010a8),
        gradient_inactive_caption: Rgb(0xbabec9),
        gray_text: Rgb(0x808080),
        highlight: Rgb(0x800000),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0x800000),
        inactive_border: Rgb(0xc0c0c0),
        inactive_caption: Rgb(0x808080),
        inactive_caption_text: Rgb(0xc0c0c0),
        info: Rgb(0xffffff),
        info_text: Rgb(0x000080),
        menu: Rgb(0xc0c0c0),
        menu_bar: Rgb(0xc0c0c0),
        menu_highlight: Rgb(0x800000),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xc0c0c0),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const PUMPKIN: Scheme = Scheme {
        name: "Pumpkin",
        active_border: Rgb(0xecd59d),
        active_caption: Rgb(0xd7a52f),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0xf5eacf),
        control: Rgb(0xecd59d),
        control_dark: Rgb(0xd7a52f),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0xecd59d),
        control_light_light: Rgb(0xf5eacf),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x420042),
        gradient_active_caption: Rgb(0xe0cc88),
        gradient_inactive_caption: Rgb(0xd0cc90),
        gray_text: Rgb(0xd7a52f),
        highlight: Rgb(0x800080),
        highlight_text: Rgb(0xffffff),
        hot_track: Rgb(0xd7a52f),
        inactive_border: Rgb(0xecd59d),
        inactive_caption: Rgb(0xa0a0a4),
        inactive_caption_text: Rgb(0xf5eacf),
        info: Rgb(0xffffff),
        info_text: Rgb(0x800080),
        menu: Rgb(0xecd59d),
        menu_bar: Rgb(0xecd59d),
        menu_highlight: Rgb(0x800080),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xf5eacf),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };

    pub const MAPLE: Scheme = Scheme {
        name: "Maple",
        active_border: Rgb(0xe6d8ae),
        active_caption: Rgb(0x800000),
        active_caption_text: Rgb(0xffffff),
        app_workspace: Rgb(0xc6a646),
        control: Rgb(0xe6d8ae),
        control_dark: Rgb(0xc6a646),
        control_dark_dark: Rgb(0x000000),
        control_light: Rgb(0xe6d8ae),
        control_light_light: Rgb(0xf2ecd7),
        control_text: Rgb(0x000000),
        desktop: Rgb(0x000000),
        gradient_active_caption: Rgb(0xc09c38),
        gradient_inactive_caption: Rgb(0xe0c888),
        gray_text: Rgb(0xc6a646),
        highlight: Rgb(0xc6a646),
        highlight_text: Rgb(0x000000),
        hot_track: Rgb(0xc6a646),
        inactive_border: Rgb(0xe6d8ae),
        inactive_caption: Rgb(0xc6a646),
        inactive_caption_text: Rgb(0xf2ecd7),
        info: Rgb(0xffffff),
        info_text: Rgb(0x000000),
        menu: Rgb(0xe6d8ae),
        menu_bar: Rgb(0xe6d8ae),
        menu_highlight: Rgb(0xc6a646),
        menu_text: Rgb(0x000000),
        scroll_bar: Rgb(0xf2ecd7),
        window: Rgb(0xffffff),
        window_frame: Rgb(0x000000),
        window_text: Rgb(0x000000),
    };
    /// Every bundled scheme, Classic first.
    pub const ALL: &'static [Scheme] = &[
        Scheme::CLASSIC,
        Scheme::STANDARD,
        Scheme::BRICK,
        Scheme::WHEAT,
        Scheme::MARINE,
        Scheme::SPROUCE,
        Scheme::PLUM,
        Scheme::ROSE,
        Scheme::STORM,
        Scheme::DESERT,
        Scheme::EGGPLANT,
        Scheme::STARS_AND_STRIPES,
        Scheme::PUMPKIN,
        Scheme::MAPLE,
    ];
}

impl Default for Scheme {
    fn default() -> Self {
        Scheme::CLASSIC
    }
}

/// Font stack: Tahoma first (the closest scalable match to MS Sans Serif),
/// then the Japanese/Korean UI fonts of the era, then system sans.
/// No Microsoft font is bundled.
pub const FONT_FAMILY: &str = "Tahoma";
pub const FONT_FALLBACKS: &[&str] = &["MS UI Gothic", "Gulim", "sans-serif"];

/// The classic UI font with its fallback stack applied, so Japanese
/// text resolves to MS UI Gothic and Korean text to Gulim on Windows
/// instead of whatever the platform fallback picks.
pub(crate) fn classic_font() -> gpui_kit::Font {
    gpui_kit::Font {
        family: FONT_FAMILY.into(),
        features: gpui_kit::FontFeatures::default(),
        fallbacks: Some(gpui_kit::FontFallbacks::from_fonts(
            FONT_FALLBACKS.iter().map(|s| s.to_string()).collect(),
        )),
        weight: gpui_kit::FontWeight::NORMAL,
        style: gpui_kit::FontStyle::Normal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_is_windows_98() {
        let s = Scheme::CLASSIC;
        assert_eq!(s.control, Rgb(0xc0c0c0));
        assert_eq!(s.control_light, Rgb(0xdfdfdf));
        assert_eq!(s.control_light_light, Rgb(0xffffff));
        assert_eq!(s.control_dark, Rgb(0x808080));
        assert_eq!(s.control_dark_dark, Rgb(0x000000));
        assert_eq!(s.active_caption, Rgb(0x000080));
        assert_eq!(s.gradient_active_caption, Rgb(0x1084d0));
        assert_eq!(s.desktop, Rgb(0x008080));
        assert_eq!(s.highlight, Rgb(0x000080));
        assert_eq!(s.info, Rgb(0xffffe1));
    }

    #[test]
    fn standard_is_windows_2000() {
        let s = Scheme::STANDARD;
        assert_eq!(s.control, Rgb(0xd4d0c8));
        assert_eq!(s.active_caption, Rgb(0x0a246a));
        assert_eq!(s.gradient_active_caption, Rgb(0xa6caf0));
        assert_eq!(s.control_dark_dark, Rgb(0x404040));
    }

    #[test]
    fn all_schemes_present_and_named() {
        assert_eq!(Scheme::ALL.len(), 14);
        for s in Scheme::ALL {
            assert!(!s.name.is_empty());
        }
    }

    #[test]
    fn rgb_channels() {
        let c = Rgb(0x1084d0);
        assert_eq!((c.r(), c.g(), c.b()), (0x10, 0x84, 0xd0));
    }
}
