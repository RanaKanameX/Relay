//! 设计令牌：与原前端 `ui/assets/app.css` 的 :root / [data-theme] 一一对应。

use gpui::{px, Font, FontFallbacks, FontStyle, FontWeight, Hsla, Pixels, SharedString};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeMode {
    System,
    Light,
    Dark,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn parse(s: &str) -> ThemeMode {
        match s {
            "light" => ThemeMode::Light,
            "dark" => ThemeMode::Dark,
            _ => ThemeMode::System,
        }
    }

    pub fn next(self) -> ThemeMode {
        match self {
            ThemeMode::System => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
            ThemeMode::Dark => ThemeMode::System,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub backdrop: Hsla,
    pub paper: Hsla,
    pub side: Hsla,
    pub card: Hsla,
    pub raised: Hsla,
    pub line: Hsla,
    pub line_soft: Hsla,
    pub ink: Hsla,
    pub ink2: Hsla,
    pub ink3: Hsla,
    pub accent: Hsla,
    pub accent_ink: Hsla,
    pub accent_soft: Hsla,
    pub good: Hsla,
    pub good_soft: Hsla,
    pub bad: Hsla,
    pub qr_bg: Hsla,
    pub qr_ink: Hsla,
    pub nav_hover: Hsla,
    pub close_hover: Hsla,
}

fn h(rgb: u32) -> Hsla {
    gpui::rgb(rgb).into()
}

fn ha(rgba: u32) -> Hsla {
    gpui::rgba(rgba).into()
}

pub fn theme(dark: bool) -> Theme {
    if dark {
        Theme {
            dark,
            backdrop: h(0x0F0E0D),
            paper: h(0x22211E),
            side: h(0x1B1A18),
            card: h(0x2A2825),
            raised: h(0x34312C),
            line: ha(0xF5F1E81C),
            line_soft: ha(0xF5F1E80F),
            ink: h(0xF3EFE6),
            ink2: h(0xB9B4A8),
            ink3: h(0x918C7F),
            accent: h(0xE08A6A),
            accent_ink: h(0xEDA98E),
            accent_soft: ha(0xE08A6A29),
            good: h(0x7CBE94),
            good_soft: ha(0x7CBE9424),
            bad: h(0xE0726A),
            qr_bg: h(0xF7F4EC),
            qr_ink: h(0x141311),
            nav_hover: ha(0xF5F1E80F),
            close_hover: h(0xC0392B),
        }
    } else {
        Theme {
            dark,
            backdrop: h(0xE7E3D9),
            paper: h(0xFAF9F5),
            side: h(0xF4F1E9),
            card: h(0xFFFDFA),
            raised: h(0xF1EEE5),
            line: ha(0x1A19171A),
            line_soft: ha(0x1A19170E),
            ink: h(0x1A1917),
            ink2: h(0x5C5A52),
            ink3: h(0x6F6D64),
            accent: h(0xC15F3C),
            accent_ink: h(0xA94A28),
            accent_soft: h(0xF4E4DB),
            good: h(0x3D7A52),
            good_soft: h(0xE7EFE8),
            bad: h(0xB03A34),
            qr_bg: h(0xFFFFFF),
            qr_ink: h(0x171614),
            nav_hover: ha(0x80786912),
            close_hover: h(0xC0392B),
        }
    }
}

pub const SANS: &str = "Space Grotesk";
pub const SERIF: &str = "Lora";
pub const MONO: &str = "JetBrains Mono";
pub const SANS_SC: &str = "Noto Sans SC";
pub const SERIF_SC: &str = "Noto Serif SC";

fn fallbacks(list: &[&str]) -> Option<FontFallbacks> {
    Some(FontFallbacks::from_fonts(
        list.iter().map(|s| s.to_string()).collect(),
    ))
}

pub fn sans(weight: FontWeight) -> Font {
    Font {
        family: SharedString::from(SANS),
        features: Default::default(),
        fallbacks: fallbacks(&[SANS_SC]),
        weight,
        style: FontStyle::Normal,
    }
}

pub fn serif(weight: FontWeight) -> Font {
    Font {
        family: SharedString::from(SERIF),
        features: Default::default(),
        fallbacks: fallbacks(&[SERIF_SC, SANS_SC]),
        weight,
        style: FontStyle::Normal,
    }
}

pub fn mono(weight: FontWeight) -> Font {
    Font {
        family: SharedString::from(MONO),
        features: Default::default(),
        fallbacks: fallbacks(&[SANS_SC]),
        weight,
        style: FontStyle::Normal,
    }
}

pub const FS_BASE: f32 = 13.0;

pub fn lh(size: f32, factor: f32) -> Pixels {
    px(size * factor)
}
