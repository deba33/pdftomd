//! Colour tokens from the approved design (`.design/ui_design.figcraft`),
//! in light and dark, and their mapping onto the component library's theme.

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    pub fn toggled(self) -> Self {
        match self {
            Appearance::Light => Appearance::Dark,
            Appearance::Dark => Appearance::Light,
        }
    }

    pub fn is_dark(self) -> bool {
        self == Appearance::Dark
    }
}

/// Every colour the UI uses. Names follow their role, not their hue.
#[derive(Debug, Clone)]
pub struct Palette {
    /// Panels, cards, inputs.
    pub surface: Hsla,
    /// Title bar, status bar, start-screen backdrop.
    pub chrome: Hsla,
    pub sidebar: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub text_subtle: Hsla,
    pub text_faint: Hsla,
    /// Segmented control track and the PDF viewer backdrop.
    pub track: Hsla,
    pub segment_selected: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    /// Accent used for text, readable on `surface`.
    pub accent_text: Hsla,
    pub accent_soft: Hsla,
    pub on_accent: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub warning_soft: Hsla,
    pub danger: Hsla,
    pub danger_soft: Hsla,
    pub log_bg: Hsla,
    pub drop_border: Hsla,
    pub row_hover: Hsla,
    pub hover: Hsla,
    pub placeholder: Hsla,
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

impl Palette {
    pub fn light() -> Self {
        Self {
            surface: hex(0xFFFFFF),
            chrome: hex(0xF3F4F7),
            sidebar: hex(0xF8F9FB),
            border: hex(0xE3E6EB),
            border_strong: hex(0xD5D9E0),
            text: hex(0x16181D),
            text_secondary: hex(0x3F4451),
            text_muted: hex(0x5B6170),
            text_subtle: hex(0x8A90A0),
            text_faint: hex(0xB4B9C4),
            track: hex(0xE9EBF0),
            segment_selected: hex(0xFFFFFF),
            accent: hex(0x1F7A50),
            accent_hover: hex(0x18633F),
            accent_text: hex(0x1F7A50),
            accent_soft: hex(0xE8F3ED),
            on_accent: hex(0xFFFFFF),
            success: hex(0x16A34A),
            warning: hex(0xB45309),
            warning_soft: hex(0xFEF3C7),
            danger: hex(0xD92D20),
            danger_soft: hex(0xFDECEC),
            log_bg: hex(0xFBFBFC),
            drop_border: hex(0xB9D6C6),
            row_hover: hex(0xFFFFFF),
            hover: hex(0xEDEFF3),
            placeholder: hex(0xEEF0F3),
        }
    }

    pub fn dark() -> Self {
        Self {
            surface: hex(0x1B1D22),
            chrome: hex(0x131418),
            sidebar: hex(0x16171B),
            border: hex(0x2A2D35),
            border_strong: hex(0x343844),
            text: hex(0xECEDF1),
            text_secondary: hex(0xC9CDD6),
            text_muted: hex(0xA1A7B5),
            text_subtle: hex(0x7D8392),
            text_faint: hex(0x4A4F5C),
            track: hex(0x0F1013),
            segment_selected: hex(0x2C2F38),
            accent: hex(0x2A9461),
            accent_hover: hex(0x31A86F),
            accent_text: hex(0x5CC994),
            accent_soft: hex(0x1E3A2C),
            on_accent: hex(0xFFFFFF),
            success: hex(0x22C55E),
            warning: hex(0xF59E0B),
            warning_soft: hex(0x3D2E0A),
            danger: hex(0xF97066),
            danger_soft: hex(0x3A1F22),
            log_bg: hex(0x141519),
            drop_border: hex(0x2F5A44),
            row_hover: hex(0x22252B),
            hover: hex(0x24272E),
            placeholder: hex(0x262930),
        }
    }

    pub fn for_appearance(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Light => Self::light(),
            Appearance::Dark => Self::dark(),
        }
    }
}

impl Global for Palette {}

pub const UI_FONT: &str = "Segoe UI";
pub const MONO_FONT: &str = "Consolas";

/// Installs the palette and points the component library's theme at it.
pub fn apply(appearance: Appearance, window: Option<&mut Window>, cx: &mut App) {
    let palette = Palette::for_appearance(appearance);
    let mode = if appearance.is_dark() { ThemeMode::Dark } else { ThemeMode::Light };
    Theme::change(mode, window, cx);
    let p = palette.clone();
    Theme::update(cx, move |theme| {
        theme.background = p.surface;
        theme.foreground = p.text;
        theme.border = p.border;
        theme.input = p.border_strong;
        theme.ring = p.accent;
        theme.primary = p.accent;
        theme.primary_hover = p.accent_hover;
        theme.primary_foreground = p.on_accent;
        theme.caret = p.accent_text;
        theme.selection = p.accent.opacity(0.25);
        theme.muted = p.track;
        theme.muted_foreground = p.text_subtle;
        theme.accent = p.hover;
        theme.accent_foreground = p.text;
        theme.link = p.accent_text;
        theme.link_hover = p.accent_hover;
        theme.font_family = UI_FONT.into();
        theme.mono_font_family = MONO_FONT.into();
    });
    cx.set_global(palette);
}

pub fn palette(cx: &App) -> &Palette {
    cx.global::<Palette>()
}
