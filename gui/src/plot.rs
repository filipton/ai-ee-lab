//! Plots drawn on a canvas: an XY plot with a grid and SI tick labels, and a Smith chart.

use crate::style::{self, si};
use gpui_kit::*;

#[derive(Clone)]
pub struct Trace {
    pub name: String,
    pub color: u32,
    pub points: Vec<(f64, f64)>,
}

#[derive(Clone)]
pub struct Axis {
    pub unit: String,
    /// Fixed range; None fits the data.
    pub range: Option<(f64, f64)>,
    /// Logarithmic scale (positive values only).
    pub log: bool,
}

#[derive(Clone)]
pub struct XyPlot {
    pub x: Axis,
    pub y: Axis,
    pub traces: Vec<Trace>,
    /// Vertical markers: (x, label).
    pub markers: Vec<(f64, String)>,
}

const LEFT: f32 = 64.;
const BOTTOM: f32 = 26.;
const TOP: f32 = 10.;
const RIGHT: f32 = 14.;

/// 1, 2, 5 x 10^n steps covering lo..hi with about `count` ticks.
pub fn ticks(lo: f64, hi: f64, count: usize) -> Vec<f64> {
    if !(hi > lo) {
        return vec![lo];
    }
    let raw = (hi - lo) / count as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw).unwrap_or(10.0 * mag);
    let mut t = (lo / step).ceil() * step;
    let mut out = vec![];
    while t <= hi + step * 1e-9 {
        out.push(if t.abs() < step * 1e-9 { 0.0 } else { t });
        t += step;
    }
    out
}

/// 1, 2, 5 x 10^n inside lo..hi (decades), for a log axis.
pub fn log_ticks(lo: f64, hi: f64) -> Vec<f64> {
    let mut out = vec![];
    if !(lo > 0.0 && hi > lo) {
        return out;
    }
    let mut d = 10f64.powf(lo.log10().floor());
    while d <= hi {
        for m in [1.0, 2.0, 5.0] {
            let t = d * m;
            if t >= lo * (1.0 - 1e-9) && t <= hi * (1.0 + 1e-9) {
                out.push(t);
            }
        }
        d *= 10.0;
    }
    out
}

/// Tick text without trailing zeros: "500.0 ms" -> "500 ms", "1.000 s" -> "1 s".
fn tick_text(value: f64, unit: &str) -> String {
    let text = si(value, unit, 5);
    let (num, rest) = text.split_once(' ').unwrap_or((&text, ""));
    format!("{} {rest}", trim_zeros(num)).trim_end().to_string()
}

fn trimmed(value: f64, unit: &str) -> String {
    format!("{} {unit}", trim_zeros(&format!("{value:.3}")))
}

fn trim_zeros(num: &str) -> &str {
    if num.contains('.') { num.trim_end_matches('0').trim_end_matches('.') } else { num }
}

fn data_range(traces: &[Trace], pick: impl Fn(&(f64, f64)) -> f64, pad: f64) -> (f64, f64) {
    let vals = traces.iter().flat_map(|t| t.points.iter().map(&pick)).filter(|v| v.is_finite());
    let (lo, hi) = vals.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    if !lo.is_finite() {
        (0.0, 1.0)
    } else if hi - lo < 1e-12 {
        (lo - 0.5_f64.max(lo.abs() * 0.1), hi + 0.5_f64.max(hi.abs() * 0.1))
    } else {
        (lo - (hi - lo) * pad, hi + (hi - lo) * pad)
    }
}

fn label(text: String, at: Point<Pixels>, color: u32, align_right: bool, window: &mut Window, cx: &mut App) {
    let font = window.text_style().font();
    let run = TextRun {
        len: text.len(),
        font,
        color: rgb(color).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let size = px(11.);
    let line = window.text_system().shape_line(text.into(), size, &[run], None);
    let x = if align_right { at.x - line.width } else { at.x };
    line.paint(point(x, at.y), px(14.), TextAlign::Left, None, window, cx).ok();
}

fn stroke(points: &[Point<Pixels>], width: f32, color: u32, dash: Option<&[Pixels]>, window: &mut Window) {
    if points.len() < 2 {
        return;
    }
    let mut b = PathBuilder::stroke(px(width));
    if let Some(d) = dash {
        b = b.dash_array(d);
    }
    b.move_to(points[0]);
    for p in &points[1..] {
        b.line_to(*p);
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, rgb(color));
    }
}

pub fn xy_plot(plot: XyPlot) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            if plot.x.range.is_none() && plot.traces.iter().all(|t| t.points.is_empty()) {
                window.paint_quad(outline(bounds, rgb(style::BORDER), BorderStyle::Dashed));
                label("no data yet".into(), point(bounds.center().x - px(30.), bounds.center().y - px(7.)), style::FAINT, false, window, cx);
                return;
            }
            let log_x = plot.x.log;
            // a log axis is drawn as a linear one over log10(x)
            let tx = move |x: f64| if log_x { x.log10() } else { x };
            let (x0, x1) = plot.x.range.map(|(a, b)| (tx(a), tx(b))).unwrap_or_else(|| data_range(&plot.traces, |p| tx(p.0), 0.0));
            let (y0, y1) = plot.y.range.unwrap_or_else(|| data_range(&plot.traces, |p| p.1, 0.06));
            let ox = bounds.origin.x + px(LEFT);
            let oy = bounds.origin.y + px(TOP);
            let w = bounds.size.width - px(LEFT + RIGHT);
            let h = bounds.size.height - px(TOP + BOTTOM);
            let sx = move |x: f64| ox + w * (((x - x0) / (x1 - x0)) as f32);
            let sy = move |y: f64| oy + h * (1.0 - ((y - y0) / (y1 - y0)) as f32);
            window.paint_quad(fill(Bounds::new(point(ox, oy), size(w, h)), rgb(style::BG)));
            let xticks: Vec<(f64, f64)> = if log_x {
                log_ticks(10f64.powf(x0), 10f64.powf(x1)).into_iter().map(|t| (t.log10(), t)).collect()
            } else {
                ticks(x0, x1, 8).into_iter().map(|t| (t, t)).collect()
            };
            for (at, t) in xticks {
                stroke(&[point(sx(at), oy), point(sx(at), oy + h)], 1., style::BORDER, None, window);
                label(tick_text(t, &plot.x.unit), point(sx(at) - px(18.), oy + h + px(6.)), style::MUTED, false, window, cx);
            }
            for t in ticks(y0, y1, 6) {
                stroke(&[point(ox, sy(t)), point(ox + w, sy(t))], 1., style::BORDER, None, window);
                // dB is logarithmic already: no SI prefix
                let text = if plot.y.unit.starts_with("dB") { trimmed(t, &plot.y.unit) } else { tick_text(t, &plot.y.unit) };
                label(text, point(ox - px(6.), sy(t) - px(7.)), style::MUTED, true, window, cx);
            }
            window.paint_quad(outline(Bounds::new(point(ox, oy), size(w, h)), rgb(style::BORDER), BorderStyle::Solid));
            for (x, text) in &plot.markers {
                let x = tx(*x);
                if x >= x0 && x <= x1 {
                    stroke(&[point(sx(x), oy), point(sx(x), oy + h)], 1., style::WARN, Some(&[px(4.), px(4.)]), window);
                    label(text.clone(), point(sx(x) + px(4.), oy + px(4.)), style::WARN, false, window, cx);
                }
            }
            window.with_content_mask(Some(ContentMask { bounds: Bounds::new(point(ox, oy), size(w, h)) }), |window| {
                for tr in &plot.traces {
                    let pts: Vec<_> = tr
                        .points
                        .iter()
                        .map(|p| (tx(p.0), p.1))
                        .filter(|p| p.0.is_finite() && p.1.is_finite())
                        .map(|p| point(sx(p.0), sy(p.1)))
                        .collect();
                    stroke(&pts, 1.6, tr.color, None, window);
                }
            });
            if plot.traces.len() > 1 {
                for (i, tr) in plot.traces.iter().enumerate() {
                    label(tr.name.clone(), point(ox + w - px(8.), oy + px(6. + 15. * i as f32)), tr.color, true, window, cx);
                }
            }
        },
    )
    .size_full()
}

/// Smith chart of reflection coefficients (re, im).
pub fn smith(points: Vec<(f64, f64)>, color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            let r = bounds.size.width.min(bounds.size.height) * 0.46;
            let c = bounds.center();
            let at = move |re: f64, im: f64| point(c.x + r * re as f32, c.y - r * im as f32);
            let circle = |cx_: f64, cy_: f64, rad: f64, window: &mut Window, color: u32| {
                let pts: Vec<_> = (0..=96)
                    .map(|i| {
                        let a = i as f64 / 96.0 * std::f64::consts::TAU;
                        (cx_ + rad * a.cos(), cy_ + rad * a.sin())
                    })
                    .filter(|(x, y)| x * x + y * y <= 1.0 + 1e-9)
                    .map(|(x, y)| at(x, y))
                    .collect();
                stroke(&pts, 1., color, None, window);
            };
            circle(0.0, 0.0, 1.0, window, style::MUTED);
            for rr in [0.2, 0.5, 1.0, 2.0, 5.0] {
                circle(rr / (1.0 + rr), 0.0, 1.0 / (1.0 + rr), window, style::BORDER);
            }
            for x in [0.2, 0.5, 1.0, 2.0, 5.0] {
                circle(1.0, 1.0 / x, 1.0 / x, window, style::BORDER);
                circle(1.0, -1.0 / x, 1.0 / x, window, style::BORDER);
            }
            stroke(&[at(-1.0, 0.0), at(1.0, 0.0)], 1., style::BORDER, None, window);
            for (rr, text) in [(0.0, "0"), (1.0, "50"), (3.0, "150")] {
                let x = (rr - 1.0) / (rr + 1.0);
                label(text.into(), point(at(x, 0.0).x + px(3.), at(x, 0.0).y + px(2.)), style::FAINT, false, window, cx);
            }
            let pts: Vec<_> = points.iter().map(|p| at(p.0, p.1)).collect();
            stroke(&pts, 1.8, color, None, window);
            if let Some(p) = pts.first() {
                window.paint_quad(fill(Bounds::centered_at(*p, size(px(6.), px(6.))), rgb(style::GOOD)));
            }
        },
    )
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::{log_ticks, tick_text, ticks};

    #[test]
    fn ticks_are_round() {
        assert_eq!(ticks(0.0, 10.0, 5), vec![0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        assert_eq!(ticks(-95.0, -30.0, 6)[0], -80.0);
        assert_eq!(tick_text(0.5, "s"), "500 ms");
        assert_eq!(tick_text(433.92e6, "Hz"), "433.92 MHz");
        assert_eq!(tick_text(0.0, "V"), "0 V");
        assert_eq!(super::trimmed(-0.2, "dB"), "-0.2 dB");
        assert_eq!(log_ticks(100.0, 1000.0), vec![100.0, 200.0, 500.0, 1000.0]);
        assert_eq!(log_ticks(150.0, 4000.0), vec![200.0, 500.0, 1000.0, 2000.0]);
    }
}
