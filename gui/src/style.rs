//! Colors, sizes and number formatting shared by the views.

use crate::bench::Kind;
use gpui_kit::*;

pub const BG: u32 = 0x0e1014;
pub const SURFACE: u32 = 0x161920;
pub const SURFACE_2: u32 = 0x1d212a;
pub const BORDER: u32 = 0x2a2f3a;
pub const TEXT: u32 = 0xe7e9ee;
pub const MUTED: u32 = 0x8b93a5;
pub const FAINT: u32 = 0x5b6375;
pub const GOOD: u32 = 0x34d399;
pub const WARN: u32 = 0xfbbf24;
pub const BAD: u32 = 0xf87171;
pub const OFF: u32 = 0x6b7280;

pub fn kind_color(kind: Kind) -> u32 {
    match kind {
        Kind::Supply => 0xf59e0b,
        Kind::Meter => 0x34d399,
        Kind::Spectrum => 0x22d3ee,
        Kind::Vna => 0xa78bfa,
        Kind::Switch => 0xf87171,
        Kind::Adapter => 0x60a5fa,
    }
}

pub fn wire_color(kind: &str) -> u32 {
    match kind {
        "mains" => 0xef4444,
        "dc" => 0xf59e0b,
        "uart-ttl" => 0x60a5fa,
        "usb" => 0x6b7280,
        "probe" => 0x34d399,
        "rf" => 0xa78bfa,
        _ => 0x9ca3af,
    }
}

/// Short name of a port kind for labels.
pub fn kind_label(kind: &str) -> &str {
    match kind {
        "dc" => "DC",
        "uart-ttl" => "UART",
        "rf" => "RF",
        "usb" => "USB",
        k => k,
    }
}

/// A color with an alpha byte, for tints of the palette.
pub fn tint(color: u32, alpha: u8) -> Rgba {
    rgba((color << 8) | alpha as u32)
}

pub fn state_color(state: &str) -> u32 {
    match state {
        "connected" | "on" => GOOD,
        "off" | "disconnected" => OFF,
        "not answering" | "ambiguous" => WARN,
        _ => BAD,
    }
}

pub fn kind_glyph(kind: Kind) -> &'static str {
    match kind {
        Kind::Supply => "PSU",
        Kind::Meter => "DMM",
        Kind::Spectrum => "SA",
        Kind::Vna => "VNA",
        Kind::Switch => "SW",
        Kind::Adapter => "IO",
    }
}

/// 0.0123 V -> "12.30 mV"; digits is the number of significant digits.
pub fn si(value: f64, unit: &str, digits: usize) -> String {
    if !value.is_finite() {
        return format!("-- {unit}");
    }
    let (scale, prefix) = match value.abs() {
        v if v == 0.0 => (1.0, ""),
        v if v >= 1e9 => (1e-9, "G"),
        v if v >= 1e6 => (1e-6, "M"),
        v if v >= 1e3 => (1e-3, "k"),
        v if v >= 1.0 => (1.0, ""),
        v if v >= 1e-3 => (1e3, "m"),
        v if v >= 1e-6 => (1e6, "µ"),
        v if v >= 1e-9 => (1e9, "n"),
        _ => (1e12, "p"),
    };
    let v = value * scale;
    let int_digits = if v.abs() < 1.0 { 1 } else { v.abs().log10().floor() as usize + 1 };
    let decimals = digits.saturating_sub(int_digits);
    format!("{:.*} {prefix}{unit}", decimals, v)
}

/// "433.92M" style text for frequencies typed by the user -> Hz.
pub fn parse_si(text: &str) -> Option<f64> {
    let t = text.trim();
    let (num, mult) = match t.chars().last()? {
        'G' | 'g' => (&t[..t.len() - 1], 1e9),
        'M' => (&t[..t.len() - 1], 1e6),
        'k' | 'K' => (&t[..t.len() - 1], 1e3),
        'm' => (&t[..t.len() - 1], 1e-3),
        'u' => (&t[..t.len() - 1], 1e-6),
        _ => (t, 1.0),
    };
    num.trim().parse::<f64>().ok().map(|v| v * mult)
}

pub fn card() -> Div {
    div().bg(rgb(SURFACE)).border_1().border_color(rgb(BORDER)).rounded_lg()
}

pub fn caption(text: impl Into<SharedString>) -> Div {
    div().text_xs().text_color(rgb(MUTED)).child(text.into())
}

/// A caption kept on one line, cut with an ellipsis.
pub fn caption_line(text: impl Into<SharedString>) -> Div {
    caption(text).whitespace_nowrap().overflow_hidden().text_ellipsis()
}

pub fn dot(color: u32) -> Div {
    div().size(px(8.)).rounded_full().bg(rgb(color))
}

/// The kind's glyph on a tinted square.
pub fn glyph_tile(kind: Kind, size: f32) -> Div {
    let color = kind_color(kind);
    div()
        .size(px(size))
        .flex_none()
        .rounded_lg()
        .flex()
        .items_center()
        .justify_center()
        .bg(tint(color, 0x26))
        .border_1()
        .border_color(tint(color, 0x60))
        .text_size(px(size * 0.28))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(color))
        .child(kind_glyph(kind))
}

/// A rounded label with a state dot: "connected", "on".
pub fn state_pill(state: &str) -> Div {
    let color = state_color(state);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .px_2()
        .py(px(1.))
        .rounded_full()
        .bg(tint(color, 0x1c))
        .text_xs()
        .text_color(rgb(color))
        .child(div().size(px(6.)).rounded_full().bg(rgb(color)))
        .child(state.to_string())
}

#[cfg(test)]
mod tests {
    use super::{parse_si, si};

    #[test]
    fn si_formats() {
        assert_eq!(si(0.0123, "V", 4), "12.30 mV");
        assert_eq!(si(433.92e6, "Hz", 5), "433.92 MHz");
        assert_eq!(si(5.0, "V", 4), "5.000 V");
        assert_eq!(parse_si("14.2M"), Some(14.2e6));
    }
}
