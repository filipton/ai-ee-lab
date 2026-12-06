//! A switch or adapter as one card: what it connects, the mains it switches and its relay. Shown
//! inside the instrument it is attached to, or on its own when it is wired to no instrument.

use super::{button, status_line};
use crate::backend::lab_json;
use crate::bench::{Bench, Component, Kind};
use crate::style::{self, card, caption, caption_line, glyph_tile, state_pill};
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::{Disableable, Sizable};
use gpui_kit::*;

pub struct SwitchPanel {
    component: Component,
    /// The components whose mains this switch feeds (lab power targets).
    targets: Vec<String>,
    state: String,
    power_w: Option<f64>,
    reply: Option<String>,
    busy: Option<String>,
    error: Option<String>,
}

impl SwitchPanel {
    /// `except`: a target whose own panel already switches its mains.
    pub fn new(component: Component, bench: &Bench, except: Option<&str>) -> Self {
        let targets = component
            .ports
            .iter()
            .filter(|p| p.kind.as_deref() == Some("mains") && p.dir.as_deref() == Some("out"))
            .flat_map(|p| p.wired_to.iter().map(|w| Bench::owner(w).to_string()))
            .filter(|n| bench.component(n).is_some() && Some(n.as_str()) != except)
            .collect();
        let mut p = SwitchPanel { component, targets, state: String::new(), power_w: None, reply: None, busy: None, error: None };
        p.status(bench);
        p
    }

    pub fn status(&mut self, bench: &Bench) {
        let st = bench.status.get(&self.component.name);
        self.state = st.map(|s| s.state.clone()).unwrap_or_else(|| "unknown".into());
        self.power_w = st.and_then(|s| s.power_w);
    }

    fn lab(&mut self, args: Vec<String>, what: String, cx: &mut Context<Self>) {
        self.busy = Some(what);
        let task = cx.background_spawn(async move { lab_json(&args) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |p, cx| {
                p.busy = None;
                match r {
                    Ok(v) => {
                        p.reply = Some(v["mains"].as_str().map(|m| format!("mains {m}")).unwrap_or_else(|| v.to_string()));
                        p.error = None;
                    }
                    Err(e) => p.error = Some(e),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for SwitchPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = &self.component;
        let mut ports = div().flex().flex_col().gap_1();
        for p in c.ports.iter().filter(|p| p.kind.as_deref() != Some("usb")) {
            ports = ports.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .text_sm()
                    .child(div().w(px(12.)).h(px(3.)).rounded_full().bg(rgb(style::wire_color(p.kind.as_deref().unwrap_or("")))))
                    .child(div().w(px(70.)).child(p.port.clone()))
                    .child(caption(if p.wired_to.is_empty() { "not wired".to_string() } else { format!("to {}", p.wired_to.join(", ")) })),
            );
        }
        let mut actions = div().flex().flex_col().gap_2();
        for t in self.targets.clone() {
            actions = actions.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().w(px(120.)).text_sm().child(format!("mains of {t}")))
                    .children(["status", "on", "off", "cycle"].map(|a| {
                        let t2 = t.clone();
                        let b = button(SharedString::from(format!("{}-{t}-{a}", c.name)), a).small().disabled(self.busy.is_some());
                        let b = if a == "cycle" { b.warning() } else { b };
                        b.on_click(cx.listener(move |this, _, _, cx| {
                            let mut args = vec!["power".to_string(), t2.clone(), a.to_string()];
                            if a != "status" {
                                args.push("--yes".into());
                            }
                            this.lab(args, format!("{t2} {a}"), cx);
                        }))
                    })),
            );
        }
        if c.kind() == Kind::Adapter && c.tool.as_deref() == Some("kq") {
            let name = c.name.clone();
            actions = actions.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().w(px(120.)).text_sm().child("relay (D0)"))
                    .children([("read", None), ("energize", Some("1")), ("release", Some("0"))].map(|(label, level)| {
                        let n = name.clone();
                        button(SharedString::from(format!("{name}-relay-{label}")), label).small().disabled(self.busy.is_some()).on_click(
                            cx.listener(move |this, _, _, cx| {
                                let mut args = vec!["run".into(), n.clone(), "-j".into(), "relay".into()];
                                if let Some(l) = level {
                                    args.extend([l.to_string(), "--yes".into()]);
                                }
                                this.lab(args, format!("relay {label}"), cx);
                            }),
                        )
                    })),
            );
        }
        card()
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(glyph_tile(c.kind(), 34.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .overflow_hidden()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(c.name.clone()))
                            .child(caption_line(c.title())),
                    )
                    .children(self.power_w.map(|w| div().text_sm().text_color(rgb(style::MUTED)).child(format!("{w:.1} W"))))
                    .child(state_pill(&self.state)),
            )
            .children(c.note.clone().map(|n| div().text_xs().text_color(rgb(style::MUTED)).child(n)))
            .child(ports)
            .child(actions)
            .child(status_line(&self.busy, &self.error))
            .children(self.reply.clone().map(|r| div().text_sm().child(r)))
    }
}
