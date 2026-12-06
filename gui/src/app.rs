//! The window: header, component list, and the overview drawing or the selected panel.

use crate::backend::lab_json;
use crate::bench::{load_status, Bench, Kind};
use crate::diagram::{self, Side};
use crate::panels::meter::MeterPanel;
use crate::panels::nanovna::NanovnaPanel;
use crate::panels::supply::SupplyPanel;
use crate::panels::switch::SwitchPanel;
use crate::panels::tinysa::TinysaPanel;
use crate::panels::{button, tab_button};
use crate::style::{self, caption, caption_line, dot, glyph_tile, kind_color, state_color, state_pill, tint};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;
use std::time::Duration;

const STATUS_EVERY: Duration = Duration::from_secs(5);

enum Panel {
    Supply(Entity<SupplyPanel>),
    Meter(Entity<MeterPanel>),
    Tinysa(Entity<TinysaPanel>),
    Nanovna(Entity<NanovnaPanel>),
    Switch(Entity<SwitchPanel>),
}

pub struct LabApp {
    bench: Option<Bench>,
    error: Option<String>,
    selected: Option<String>,
    panels: HashMap<String, Panel>,
    /// Supply panels stream readings while the overview shows them.
    overview_live: bool,
}

impl LabApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let task = cx.background_spawn(async { Bench::load() });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| {
                match r {
                    Ok(b) => app.bench = Some(b),
                    Err(e) => app.error = Some(e),
                }
                cx.notify();
            })
            .ok();
            // USB presence only: probing would open ports that live panels hold
            loop {
                cx.background_executor().timer(STATUS_EVERY).await;
                let s = cx.background_spawn(async { status_no_probe() }).await;
                let alive = this.update(cx, |app, cx| {
                    if let (Some(b), Ok(s)) = (app.bench.as_mut(), s) {
                        for (name, new) in s {
                            let keep = b.status.get(&name).filter(|old| old.state == new.state).cloned();
                            b.status.insert(name, keep.unwrap_or(new));
                        }
                        for p in app.panels.values() {
                            if let Panel::Switch(p) = p {
                                p.update(cx, |p, cx| {
                                    p.status(b);
                                    cx.notify();
                                });
                            }
                        }
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        LabApp { bench: None, error: None, selected: None, panels: HashMap::new(), overview_live: false }
    }

    fn reload(&mut self, cx: &mut Context<Self>) {
        let task = cx.background_spawn(async { load_status() });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |app, cx| {
                match (r, app.bench.as_mut()) {
                    (Ok(s), Some(b)) => b.status = s,
                    (Err(e), _) => app.error = Some(e),
                    _ => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn ensure_panel(&mut self, n: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bench) = &self.bench else { return };
        if self.panels.contains_key(n) {
            return;
        }
        if let Some(c) = bench.component(n).cloned() {
            let panel = match c.kind() {
                Kind::Supply => Panel::Supply(cx.new(|cx| SupplyPanel::new(n, window, cx))),
                Kind::Meter => Panel::Meter(cx.new(|cx| MeterPanel::new(n, window, cx))),
                Kind::Spectrum => Panel::Tinysa(cx.new(|cx| TinysaPanel::new(n, window, cx))),
                Kind::Vna => Panel::Nanovna(cx.new(|cx| NanovnaPanel::new(n, window, cx))),
                Kind::Switch | Kind::Adapter => Panel::Switch(cx.new(|_| SwitchPanel::new(c.clone(), bench, None))),
            };
            self.panels.insert(n.to_string(), panel);
        }
    }

    /// Starts or stops the supplies' live readings shown on the overview cards. Other instruments
    /// are not polled there: a meter reading would switch the meter's screen.
    fn set_overview_live(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.overview_live == on {
            return;
        }
        self.overview_live = on;
        let supplies: Vec<String> = self.bench.iter().flat_map(|b| b.components.iter()).filter(|c| c.kind() == Kind::Supply).map(|c| c.name.clone()).collect();
        for n in supplies {
            self.ensure_panel(&n, window, cx);
            self.set_active(&n, on, cx);
        }
    }

    fn select(&mut self, name: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(old) = self.selected.take() {
            self.set_active(&old, false, cx);
        }
        self.set_overview_live(name.is_none(), window, cx);
        if let Some(n) = &name {
            self.ensure_panel(n, window, cx);
        }
        if let (Some(n), Some(bench)) = (&name, &self.bench) {
            // the supply panel switches its own mains, so its switch cards leave that out
            let except = bench.component(n).filter(|c| c.kind() == Kind::Supply).map(|c| c.name.clone());
            for (_, infra) in bench.attached(n) {
                if let (false, Some(c)) = (self.panels.contains_key(&infra), bench.component(&infra).cloned()) {
                    let p = cx.new(|_| SwitchPanel::new(c, bench, except.as_deref()));
                    self.panels.insert(infra, Panel::Switch(p));
                }
            }
            self.set_active(n, true, cx);
        }
        self.selected = name;
        cx.notify();
    }

    fn set_active(&mut self, name: &str, on: bool, cx: &mut Context<Self>) {
        match self.panels.get(name) {
            Some(Panel::Supply(p)) => p.update(cx, |p, _| p.activate(on)),
            Some(Panel::Meter(p)) => p.update(cx, |p, _| p.activate(on)),
            Some(Panel::Tinysa(p)) => p.update(cx, |p, _| p.activate(on)),
            Some(Panel::Nanovna(p)) => p.update(cx, |p, _| p.activate(on)),
            _ => {}
        }
    }

    fn sidebar(&self, bench: &Bench, cx: &mut Context<Self>) -> Div {
        let row = |c: &crate::bench::Component, selected: bool, cx: &mut Context<Self>| {
            let name = c.name.clone();
            let state = bench.state(&c.name).to_string();
            div()
                .id(SharedString::from(format!("nav-{}", c.name)))
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .py(px(9.))
                .rounded_lg()
                .cursor_pointer()
                .when(selected, |d| d.bg(rgb(style::SURFACE_2)))
                .hover(|d| d.bg(rgb(style::SURFACE_2)))
                .on_click(cx.listener(move |this, _, window, cx| this.select(Some(name.clone()), window, cx)))
                .child(glyph_tile(c.kind(), 34.))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .overflow_hidden()
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(c.name.clone()))
                        .child(caption_line(c.title())),
                )
                .child(dot(state_color(&state)))
        };
        let mut list = div().flex().flex_col().gap_1().p_2();
        list = list.child(div().px_3().pt_2().pb_1().child(caption("INSTRUMENTS")));
        for c in bench.components.iter().filter(|c| c.is_instrument()) {
            list = list.child(row(c, self.selected.as_deref() == Some(&c.name), cx));
        }
        let loose: Vec<_> = bench.components.iter().filter(|c| !c.is_instrument() && bench.host(&c.name).is_none()).collect();
        if !loose.is_empty() {
            list = list.child(div().px_3().pt_4().pb_1().child(caption("NOT WIRED TO AN INSTRUMENT")));
            for c in loose {
                list = list.child(row(c, self.selected.as_deref() == Some(&c.name), cx));
            }
        }
        div().w(px(250.)).flex_none().h_full().bg(rgb(style::SURFACE)).border_r_1().border_color(rgb(style::BORDER)).child(list)
    }

    /// The live or last value a panel has, for the instrument's overview card.
    fn summary(&self, name: &str, cx: &App) -> Option<String> {
        match self.panels.get(name)? {
            Panel::Supply(p) => p.read(cx).summary(),
            Panel::Meter(p) => p.read(cx).summary(),
            Panel::Tinysa(p) => p.read(cx).summary(),
            Panel::Nanovna(p) => p.read(cx).summary(),
            Panel::Switch(_) => None,
        }
    }

    fn card(&self, bench: &Bench, b: &diagram::Placed, wired: &[(String, String)], cx: &mut Context<Self>) -> Stateful<Div> {
        let c = bench.component(&b.name).cloned().expect("placed components exist");
        let st = bench.status.get(&b.name).cloned().unwrap_or_default();
        let color = kind_color(c.kind());
        let name = b.name.clone();
        let base = div()
            .id(SharedString::from(format!("box-{}", b.name)))
            .absolute()
            .left(px(b.x))
            .top(px(b.y))
            .w(px(b.w))
            .h(px(b.h))
            .bg(rgb(style::SURFACE))
            .border_1()
            .border_color(rgb(style::BORDER))
            .rounded_xl()
            .shadow_lg()
            .cursor_pointer()
            .hover(|d| d.border_color(rgb(color)).bg(rgb(style::SURFACE_2)))
            .on_click(cx.listener(move |this, _, window, cx| this.select(Some(name.clone()), window, cx)));
        if b.chip {
            return base
                .flex()
                .items_center()
                .gap_3()
                .px_3()
                .child(glyph_tile(c.kind(), 30.))
                .child(div().flex().flex_col().flex_1().overflow_hidden().child(div().text_sm().child(b.name.clone())).child(caption_line(c.title())))
                .child(dot(state_color(&st.state)));
        }
        let attached = bench.attached(&b.name);
        let usb = c.ports.iter().any(|p| p.kind.as_deref() == Some("usb"));
        let mut pins = div().absolute().top(px(diagram::HEAD_H)).left_0().w_full();
        for side in [Side::Left, Side::Right] {
            for (i, (port, _)) in b.pins.iter().filter(|p| p.1 == side).enumerate() {
                let kind = c.ports.iter().find(|p| &p.port == port).and_then(|p| p.kind.clone()).unwrap_or_default();
                let wc = style::wire_color(&kind);
                let via = attached.iter().find(|(p, _)| p == port).map(|(_, n)| n.clone());
                let used = via.is_some() || wired.iter().any(|(n, p)| *n == b.name && p == port);
                let y = diagram::PIN_H * i as f32;
                let mut label = div()
                    .absolute()
                    .top(px(y))
                    .h(px(diagram::PIN_H))
                    .flex()
                    .items_center()
                    .gap_2()
                    .when(side == Side::Right, |d| d.flex_row_reverse())
                    .child(div().text_sm().child(port.clone()))
                    .when(style::kind_label(&kind) != port, |d| d.child(div().text_xs().text_color(rgb(style::FAINT)).child(style::kind_label(&kind).to_string())));
                if let Some(v) = via {
                    let vs = bench.status.get(&v).cloned().unwrap_or_default();
                    let extra = vs.power_w.map(|w| format!("{w:.1} W"));
                    label = label.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .px_2()
                            .h(px(20.))
                            .rounded_md()
                            .bg(tint(wc, 0x1a))
                            .border_1()
                            .border_color(tint(wc, 0x50))
                            .text_xs()
                            .child(div().size(px(6.)).rounded_full().bg(rgb(state_color(&vs.state))))
                            .child(v)
                            .children(extra.map(|e| div().text_color(rgb(style::MUTED)).child(e))),
                    );
                }
                let socket = div()
                    .absolute()
                    .top(px(y + diagram::PIN_H / 2. - 6.))
                    .size(px(12.))
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(wc))
                    .bg(if used { rgb(wc) } else { rgb(style::SURFACE) });
                pins = if side == Side::Left {
                    pins.child(label.left(px(18.))).child(socket.left(px(-7.)))
                } else {
                    pins.child(label.right(px(18.))).child(socket.right(px(-7.)))
                };
            }
        }
        let facts = [st.model.clone(), st.firmware.clone()].into_iter().flatten().collect::<Vec<_>>().join("  ·  ");
        let live = self.summary(&b.name, cx);
        base.child(
            div()
                .p(px(14.))
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(glyph_tile(c.kind(), 40.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .overflow_hidden()
                                .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(b.name.clone()))
                                .child(caption_line(c.title())),
                        )
                        .child(state_pill(&st.state)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(caption_line(if facts.is_empty() { "-".to_string() } else { facts }).flex_1())
                        .when(usb, |d| {
                            d.child(div().px(px(5.)).rounded_sm().border_1().border_color(rgb(style::BORDER)).text_size(px(10.)).text_color(rgb(style::MUTED)).child("USB"))
                        }),
                )
                .child(
                    div()
                        .h(px(20.))
                        .text_sm()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(if live.is_some() { color } else { style::FAINT }))
                        .overflow_hidden()
                        .child(live.unwrap_or_else(|| "no reading yet".into())),
                ),
        )
        .child(div().absolute().top(px(diagram::HEAD_H - 8.)).left(px(14.)).right(px(14.)).h(px(1.)).bg(rgb(style::BORDER)))
        .child(pins)
    }

    fn overview(&self, bench: &Bench, cx: &mut Context<Self>) -> Div {
        let lay = diagram::layout(bench);
        let wires = lay.wires.clone();
        // instrument ports that have a drawn wire, so their sockets show filled
        let wired: Vec<(String, String)> = bench
            .wires
            .iter()
            .flat_map(|w| [&w.from, &w.to])
            .map(|r| (Bench::owner(r).to_string(), Bench::port_of(r).to_string()))
            .collect();
        let mut area = div().relative().w(px(lay.width)).h(px(lay.height)).child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let o = bounds.origin;
                    let at = |p: (f32, f32)| point(o.x + px(p.0), o.y + px(p.1));
                    for w in &wires {
                        let dx = ((w.b.0 - w.a.0).abs() / 2.).max(48.);
                        let (a, b) = (at(w.a), at(w.b));
                        let (ca, cb) = (at((w.a.0 + dx * w.da, w.a.1)), at((w.b.0 + dx * w.db, w.b.1)));
                        let color = style::wire_color(&w.kind);
                        for (width, paint) in [(8., tint(color, 0x22)), (2.5, rgb(color).into())] {
                            let mut p = PathBuilder::stroke(px(width));
                            if w.temporary {
                                p = p.dash_array(&[px(8.), px(6.)]);
                            }
                            p.move_to(a);
                            p.cubic_bezier_to(b, ca, cb);
                            if let Ok(path) = p.build() {
                                window.paint_path(path, paint);
                            }
                        }
                    }
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        );
        for b in &lay.boxes {
            area = area.child(self.card(bench, b, &wired, cx));
        }
        let mut kinds: Vec<String> = bench.components.iter().filter(|c| c.is_instrument()).flat_map(|c| c.ports.iter().filter_map(|p| p.kind.clone())).collect();
        kinds.retain(|k| k != "usb");
        kinds.sort();
        kinds.dedup();
        let legend = div()
            .flex()
            .items_center()
            .gap_4()
            .children(kinds.iter().map(|k| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().w(px(16.)).h(px(3.)).rounded_full().bg(rgb(style::wire_color(k))))
                    .child(caption(style::kind_label(k).to_string()))
            }))
            .child(div().flex().items_center().gap(px(6.)).child(div().w(px(16.)).h(px(0.)).border_t_2().border_dashed().border_color(rgb(style::MUTED))).child(caption("temporary (lab wire)")));
        let grid = canvas(
            |_, _, _| {},
            |bounds, _, window, _| {
                let step = 22.;
                let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                let mut y = step / 2.;
                while y < h {
                    let mut x = step / 2.;
                    while x < w {
                        window.paint_quad(fill(Bounds::new(point(bounds.origin.x + px(x), bounds.origin.y + px(y)), size(px(1.5), px(1.5))), rgb(0x232833)));
                        x += step;
                    }
                    y += step;
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap_3()
                    .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child("Bench"))
                    .child(caption("click an instrument to open it; switches and adapters show inside the instrument they serve"))
                    .child(div().flex_1())
                    .child(legend),
            )
            .child(
                div()
                    .flex_1()
                    .relative()
                    .rounded_xl()
                    .border_1()
                    .border_color(rgb(style::BORDER))
                    .bg(rgb(0x0b0d11))
                    .overflow_hidden()
                    .child(grid)
                    .child(
                        div()
                            .id("overview-scroll")
                            .size_full()
                            .overflow_scroll()
                            .child(div().min_w(px(lay.width)).w_full().flex().justify_center().child(area)),
                    ),
            )
    }
}

fn status_no_probe() -> Result<HashMap<String, crate::bench::Status>, String> {
    let v = lab_json(&["status".into(), "--no-probe".into()])?;
    let mut out = HashMap::new();
    for c in v["components"].as_array().cloned().unwrap_or_default() {
        if let (Some(n), Ok(s)) = (c["name"].as_str(), serde_json::from_value(c.clone())) {
            out.insert(n.to_string(), s);
        }
    }
    Ok(out)
}

impl Render for LabApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.bench.is_some() && self.selected.is_none() {
            self.set_overview_live(true, window, cx);
        }
        let root = div().size_full().flex().flex_col().bg(rgb(style::BG)).text_color(rgb(style::TEXT));
        let Some(bench) = self.bench.clone() else {
            return root.items_center().justify_center().child(match &self.error {
                Some(e) => div().text_color(rgb(style::BAD)).child(e.clone()),
                None => div().text_color(rgb(style::MUTED)).child("asking the bench (lab status) ..."),
            });
        };
        let counts = bench.status.values().filter(|s| matches!(s.state.as_str(), "connected" | "on")).count();
        let header = div()
            .h(px(52.))
            .flex()
            .items_center()
            .gap_4()
            .px_4()
            .border_b_1()
            .border_color(rgb(style::BORDER))
            .bg(rgb(style::SURFACE))
            .child(div().text_lg().font_weight(FontWeight::BOLD).child("lab"))
            .child(caption(format!("bench {}  ·  {} of {} answering", bench.name(), counts, bench.components.len())))
            .child(div().flex_1())
            .child(tab_button("overview", "Overview", self.selected.is_none()).on_click(cx.listener(|this, _, window, cx| this.select(None, window, cx))))
            .child(button("reload", "Refresh").on_click(cx.listener(|this, _, _, cx| this.reload(cx))));
        let main: AnyElement = match self.selected.as_ref().and_then(|n| self.panels.get(n).map(|p| (n, p))) {
            None => self.overview(&bench, cx).into_any_element(),
            Some((name, panel)) => {
                let c = bench.component(name).cloned();
                let st = bench.status.get(name).cloned().unwrap_or_default();
                let head = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .pb_3()
                    .children(c.as_ref().map(|c| glyph_tile(c.kind(), 36.)))
                    .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(name.clone()))
                    .child(caption(c.as_ref().map(|c| c.title()).unwrap_or_default()))
                    .child(div().flex_1())
                    .child(caption(
                        [st.model, st.firmware, st.via.map(|v| format!("via {v}")), c.as_ref().and_then(|c| c.serial.clone()).map(|s| format!("serial {s}"))]
                            .into_iter()
                            .flatten()
                            .collect::<Vec<_>>()
                            .join("  ·  "),
                    ))
                    .child(state_pill(&st.state));
                let body: AnyElement = match panel {
                    Panel::Supply(p) => p.clone().into_any_element(),
                    Panel::Meter(p) => p.clone().into_any_element(),
                    Panel::Tinysa(p) => p.clone().into_any_element(),
                    Panel::Nanovna(p) => p.clone().into_any_element(),
                    Panel::Switch(p) => p.clone().into_any_element(),
                };
                let attached: Vec<Entity<SwitchPanel>> = bench
                    .attached(name)
                    .iter()
                    .filter_map(|(_, n)| match self.panels.get(n) {
                        Some(Panel::Switch(p)) => Some(p.clone()),
                        _ => None,
                    })
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .size_full()
                    .child(head)
                    .children(st.detail.map(|d| div().pb_2().text_xs().text_color(rgb(style::WARN)).child(d)))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .gap_4()
                            .child(div().flex_1().min_w_0().h_full().child(body))
                            .when(!attached.is_empty(), |d| {
                                d.child(
                                    div()
                                        .id("attached")
                                        .w(px(360.))
                                        .flex_none()
                                        .h_full()
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap_3()
                                        .child(caption("ATTACHED"))
                                        .children(attached),
                                )
                            }),
                    )
                    .into_any_element()
            }
        };
        root.child(header).child(
            div()
                .flex()
                .flex_1()
                .overflow_hidden()
                .child(self.sidebar(&bench, cx))
                .child(div().flex_1().p_5().overflow_hidden().child(main)),
        )
    }
}
