//! The v2 colour palette (FigCraft page "v2 — Dark"): one dark theme tinted
//! with the brand green, and its mapping onto the component library's theme.

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::*;

/// Every colour the UI uses, named by role.
#[derive(Debug, Clone)]
pub struct Palette {
    /// Window background.
    pub bg: Hsla,
    /// Title bar, log panel and PDF backdrop.
    pub chrome: Hsla,
    /// Cards, dialogs, list rows.
    pub card: Hsla,
    /// Raised controls on cards: secondary buttons, selected segments.
    pub raised: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    /// Row separators inside cards.
    pub divider: Hsla,
    pub text: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub text_subtle: Hsla,
    pub text_faint: Hsla,
    pub accent: Hsla,
    pub accent_hover: Hsla,
    /// Green readable as text on dark surfaces.
    pub accent_text: Hsla,
    pub accent_soft: Hsla,
    pub brand: Hsla,
    pub on_accent: Hsla,
    pub warning: Hsla,
    pub warning_soft: Hsla,
    pub danger: Hsla,
    pub danger_soft: Hsla,
    pub drop_border: Hsla,
    pub hover: Hsla,
    // Markdown source colours (Done screen).
    pub md_heading: Hsla,
    pub md_table: Hsla,
    pub md_math: Hsla,
    pub md_link: Hsla,
    pub md_text: Hsla,
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            bg: hex(0x0F1412),
            chrome: hex(0x0B0F0D),
            card: hex(0x151C19),
            raised: hex(0x1B2420),
            border: hex(0x24302A),
            border_strong: hex(0x2F3D36),
            divider: hex(0x1F2924),
            text: hex(0xE6EDE9),
            text_secondary: hex(0xB8C4BD),
            text_muted: hex(0x8A988F),
            text_subtle: hex(0x5F6D66),
            text_faint: hex(0x3A4740),
            accent: hex(0x2A9461),
            accent_hover: hex(0x31A86F),
            accent_text: hex(0x5CC994),
            accent_soft: hex(0x173326),
            brand: hex(0x1F7A50),
            on_accent: hex(0xFFFFFF),
            warning: hex(0xF59E0B),
            warning_soft: hex(0x3D2E0A),
            danger: hex(0xF97066),
            danger_soft: hex(0x3A1F22),
            drop_border: hex(0x2C5A43),
            hover: hex(0x222C27),
            md_heading: hex(0x5CC994),
            md_table: hex(0x8FC9B0),
            md_math: hex(0xE0B062),
            md_link: hex(0xB9A3E8),
            md_text: hex(0xC9D3CD),
        }
    }
}

impl Global for Palette {}

pub const UI_FONT: &str = "Segoe UI";
pub const MONO_FONT: &str = "Consolas";

/// Installs the palette and points the component library's theme at it.
pub fn apply(cx: &mut App) {
    let p = Palette::dark();
    Theme::change(ThemeMode::Dark, None, cx);
    let t = p.clone();
    Theme::update(cx, move |theme| {
        theme.background = t.bg;
        theme.foreground = t.text;
        theme.border = t.border;
        theme.input = t.border_strong;
        theme.ring = t.accent;
        theme.primary = t.accent;
        theme.primary_hover = t.accent_hover;
        theme.primary_foreground = t.on_accent;
        theme.caret = t.accent_text;
        theme.selection = t.accent.opacity(0.3);
        theme.muted = t.raised;
        theme.muted_foreground = t.text_subtle;
        theme.accent = t.hover;
        theme.accent_foreground = t.text;
        theme.link = t.accent_text;
        theme.link_hover = t.accent_hover;
        theme.font_family = UI_FONT.into();
        theme.mono_font_family = MONO_FONT.into();
    });
    cx.set_global(p);
}

pub fn palette(cx: &App) -> &Palette {
    cx.global::<Palette>()
}
