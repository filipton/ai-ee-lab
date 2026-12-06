//! The bench supply: live readback, setpoints, output and mains.

use super::{button, pump, readout, status_line};
use crate::backend::{lab_json, Event, Worker};
use crate::plot::{xy_plot, Axis, Trace, XyPlot};
use crate::style::{self, card, caption, si};
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Disableable, Sizable};
use gpui_kit::*;
use serde_json::Value;
use std::time::Instant;

const TREND_S: f64 = 120.0;

pub struct SupplyPanel {
    name: String,
    worker: Worker,
    reading: Option<Value>,
    trend: Vec<(f64, f64, f64)>,
    start: Instant,
    volts: Entity<InputState>,
    amps: Entity<InputState>,
    ovp: Entity<InputState>,
    ocp: Entity<InputState>,
    busy: Option<String>,
    error: Option<String>,
    mains: Option<String>,
    /// OVP/OCP thresholds set from this panel since the last power cycle, as (name, threshold
    /// text): the supply does not report them.
    protection: Vec<(&'static str, String)>,
}

impl SupplyPanel {
    pub fn new(name: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (worker, events) = Worker::new(name.to_string());
        pump(events, cx, Self::on_event);
        let volts = cx.new(|cx| InputState::new(window, cx).placeholder("5.0"));
        let amps = cx.new(|cx| InputState::new(window, cx).placeholder("0.1"));
        let ovp = cx.new(|cx| InputState::new(window, cx).placeholder("OVP V"));
        let ocp = cx.new(|cx| InputState::new(window, cx).placeholder("OCP A"));
        let mut p = SupplyPanel {
            name: name.to_string(),
            worker,
            reading: None,
            trend: vec![],
            start: Instant::now(),
            volts,
            amps,
            ovp,
            ocp,
            busy: None,
            error: None,
            mains: None,
            protection: vec![],
        };
        p.refresh_mains(cx);
        p
    }

    pub fn activate(&mut self, on: bool) {
        self.worker.live(on.then_some(&["log", "-i", "0.5"][..]));
    }

    /// The live reading, for the overview card.
    pub fn summary(&self) -> Option<String> {
        let r = self.reading.as_ref()?;
        Some(format!(
            "{}  {}  output {}",
            si(r["voltage"].as_f64()?, "V", 4),
            si(r["current"].as_f64()?, "A", 4),
            r["status"].as_str().unwrap_or("-")
        ))
    }

    fn on_event(&mut self, ev: Event, _cx: &mut Context<Self>) {
        match ev {
            Event::Line(v) => {
                let t = self.start.elapsed().as_secs_f64();
                self.trend.push((t, v["voltage"].as_f64().unwrap_or(f64::NAN), v["current"].as_f64().unwrap_or(f64::NAN)));
                self.trend.retain(|p| p.0 > t - TREND_S);
                self.reading = Some(v);
                self.error = None;
            }
            Event::Done { tag: tag @ ("ovp" | "ocp"), result } => {
                self.busy = None;
                match result {
                    Ok(v) => {
                        let text = format!("{} {}", v["threshold"], if tag == "ovp" { "V" } else { "A" });
                        self.protection.retain(|p| p.0 != tag);
                        self.protection.push((tag, text));
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            Event::Done { result, .. } => {
                self.busy = None;
                self.error = result.err();
            }
            Event::LiveError(e) => self.error = Some(e),
        }
    }

    fn refresh_mains(&mut self, cx: &mut Context<Self>) {
        let name = self.name.clone();
        let task = cx.background_spawn(async move { lab_json(&["power".into(), name, "status".into()]) });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |p, cx| {
                p.mains = Some(match r {
                    Ok(v) => v["mains"].as_str().unwrap_or("unknown").to_string(),
                    Err(e) => format!("unknown ({e})"),
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// lab power NAME on|off|cycle: the live stream pauses, since power on waits for the supply
    /// to answer on the port the stream holds.
    fn power(&mut self, action: &'static str, cx: &mut Context<Self>) {
        self.worker.live(None);
        self.busy = Some(format!("mains {action}"));
        let name = self.name.clone();
        let task = cx.background_spawn(async move {
            lab_json(&["power".into(), name, action.into(), "--yes".into()])
        });
        cx.spawn(async move |this, cx| {
            let r = task.await;
            this.update(cx, |p, cx| {
                p.busy = None;
                match r {
                    // a mains off switches OVP and OCP off
                    Ok(_) if action != "on" => p.protection.clear(),
                    Ok(_) => {}
                    Err(e) => p.error = Some(e),
                }
                p.activate(true);
                p.refresh_mains(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        let v = self.volts.read(cx).value().to_string();
        let i = self.amps.read(cx).value().to_string();
        let mut args = vec!["set".to_string()];
        if !v.trim().is_empty() {
            args.extend(["-V".into(), v.trim().into()]);
        }
        if !i.trim().is_empty() {
            args.extend(["-I".into(), i.trim().into()]);
        }
        if args.len() == 1 {
            self.error = Some("type a voltage and/or a current limit".into());
            return;
        }
        args.push("--yes".into());
        self.busy = Some("setting".into());
        self.worker.run_owned("set", args);
    }

    /// kq ovp|ocp THRESHOLD: switches the protection on; only a power cycle switches it off.
    fn protect(&mut self, which: &'static str, cx: &mut Context<Self>) {
        let input = if which == "ovp" { &self.ovp } else { &self.ocp };
        let v = input.read(cx).value().trim().to_string();
        if v.is_empty() {
            self.error = Some(format!("type a {} threshold", which.to_uppercase()));
            return;
        }
        self.busy = Some(format!("{which} {v}"));
        self.worker.run_owned(which, vec![which.into(), v, "--yes".into()]);
    }

    fn output(&mut self, on: bool) {
        self.busy = Some(format!("output {}", if on { "on" } else { "off" }));
        self.worker.run("output", &["output", if on { "on" } else { "off" }, "--yes"]);
    }
}

impl Render for SupplyPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let r = self.reading.clone().unwrap_or(Value::Null);
        let num = |k: &str| r[k].as_f64().unwrap_or(f64::NAN);
        let status = r["status"].as_str().unwrap_or("");
        let on = matches!(status, "on" | "cc");
        let trip = status == "trip";
        let mode = r["mode"].as_str().unwrap_or("-").to_uppercase();
        let accent = style::kind_color(crate::bench::Kind::Supply);
        let now = self.start.elapsed().as_secs_f64();
        let trend = |name: &str, unit: &str, color: u32, pick: fn(&(f64, f64, f64)) -> f64| XyPlot {
            x: Axis { unit: "s".into(), range: Some((-TREND_S, 0.0)), log: false },
            y: Axis { unit: unit.into(), range: None, log: false },
            traces: vec![Trace { name: name.into(), color, points: self.trend.iter().map(|p| (p.0 - now, pick(p))).collect() }],
            markers: vec![],
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .size_full()
            .child(status_line(&self.busy, &self.error))
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(readout("Voltage", si(num("voltage"), "V", 4), accent).flex_1())
                    .child(readout("Current", si(num("current"), "A", 4), 0x22d3ee).flex_1())
                    .child(readout("Power", si(num("power"), "W", 4), style::TEXT).flex_1())
                    .child(
                        card()
                            .p_4()
                            .w(px(170.))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(caption("Output"))
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(if trip { style::BAD } else if on { style::GOOD } else { style::OFF }))
                                    .child(match (self.reading.is_some(), trip, on) {
                                        (false, _, _) => "--",
                                        (_, true, _) => "TRIP",
                                        (_, _, true) => "ON",
                                        _ => "OFF",
                                    }),
                            )
                            .child(if trip {
                                button("clear-trip", "Clear")
                                    .small()
                                    .danger()
                                    .disabled(self.busy.is_some())
                                    .on_click(cx.listener(|this, _, _, cx| this.power("cycle", cx)))
                                    .into_any_element()
                            } else {
                                caption(format!("mode {mode}")).into_any_element()
                            }),
                    ),
            )
            .child(
                card()
                    .p_4()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .flex_1()
                    .min_h(px(220.))
                    .child(caption("Last 2 minutes"))
                    .child(div().flex_1().child(xy_plot(trend("voltage", "V", accent, |p| p.1))))
                    .child(div().flex_1().child(xy_plot(trend("current", "A", 0x22d3ee, |p| p.2)))),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(
                        card()
                            .p_4()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(caption("Setpoints (V, A; 500mV works). With the output off the output stays off."))
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .items_center()
                                    .child(div().w(px(120.)).child(Input::new(&self.volts)))
                                    .child(div().w(px(120.)).child(Input::new(&self.amps)))
                                    .child(
                                        button("apply", "Apply")
                                            .primary()
                                            .disabled(self.busy.is_some())
                                            .on_click(cx.listener(|this, _, _, cx| this.apply(cx))),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .items_center()
                                    .child(div().w(px(120.)).child(Input::new(&self.ovp)))
                                    .child(button("set-ovp", "Set OVP").warning().disabled(self.busy.is_some()).on_click(cx.listener(|this, _, _, cx| this.protect("ovp", cx))))
                                    .child(div().w(px(120.)).child(Input::new(&self.ocp)))
                                    .child(button("set-ocp", "Set OCP").warning().disabled(self.busy.is_some()).on_click(cx.listener(|this, _, _, cx| this.protect("ocp", cx)))),
                            )
                            .child(caption(if self.protection.is_empty() {
                                "OVP/OCP: none set from here since the last power cycle".to_string()
                            } else {
                                format!(
                                    "on: {} (set from here; the supply does not report it)",
                                    self.protection.iter().map(|(n, t)| format!("{} {t}", n.to_uppercase())).collect::<Vec<_>>().join(", ")
                                )
                            }))
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        button("out-on", "Output on")
                                            .success()
                                            .disabled(self.busy.is_some())
                                            .on_click(cx.listener(|this, _, _, _| this.output(true))),
                                    )
                                    .child(
                                        button("out-off", "Output off")
                                            .danger()
                                            .disabled(self.busy.is_some())
                                            .on_click(cx.listener(|this, _, _, _| this.output(false))),
                                    ),
                            ),
                    )
                    .child(
                        card()
                            .p_4()
                            .w(px(320.))
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(caption("Mains (lab power, through the switch wired to it). A power cycle clears a trip and switches OVP/OCP off; the supply comes back with its stored setpoints."))
                            .child(div().text_lg().child(format!("mains {}", self.mains.clone().unwrap_or("...".into()))))
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(button("m-on", "On").disabled(self.busy.is_some()).on_click(cx.listener(|this, _, _, cx| this.power("on", cx))))
                                    .child(button("m-off", "Off").disabled(self.busy.is_some()).on_click(cx.listener(|this, _, _, cx| this.power("off", cx))))
                                    .child(
                                        button("m-cycle", "Cycle: clear, protection off")
                                            .warning()
                                            .disabled(self.busy.is_some())
                                            .on_click(cx.listener(|this, _, _, cx| this.power("cycle", cx))),
                                    ),
                            ),
                    ),
            )
    }
}
