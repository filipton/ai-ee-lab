//! The scopemeter: multimeter, scope waveforms with measurements, and its own screen.

use super::{button, pump, read_csv, scratch, status_line, tab_button, Screen};
use crate::backend::{Event, Worker};
use crate::plot::{xy_plot, Axis, Trace, XyPlot};
use crate::style::{self, card, caption, si};
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::Disableable;
use gpui_kit::*;
use serde_json::Value;

const FUNCS: [(&str, &str); 10] = [
    ("vdc", "V DC"),
    ("vac", "V AC"),
    ("mvdc", "mV DC"),
    ("adc", "A DC"),
    ("madc", "mA DC"),
    ("res", "Ω"),
    ("cap", "F"),
    ("cont", "Beep"),
    ("diode", "Diode"),
    ("temp", "Temp"),
];
const HISTORY: usize = 300;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Dmm,
    Scope,
    Screen,
}

pub struct MeterPanel {
    worker: Worker,
    tab: Tab,
    active: bool,
    func: &'static str,
    reading: Option<Value>,
    history: Vec<f64>,
    wave: Vec<Trace>,
    meas: Option<Value>,
    scope_auto: bool,
    screen: Screen,
    busy: Option<String>,
    error: Option<String>,
}

impl MeterPanel {
    pub fn new(name: &str, cx: &mut Context<Self>) -> Self {
        let (worker, events) = Worker::new(name.to_string());
        pump(events, cx, Self::on_event);
        MeterPanel {
            worker,
            tab: Tab::Dmm,
            active: false,
            func: "vdc",
            reading: None,
            history: vec![],
            wave: vec![],
            meas: None,
            scope_auto: false,
            screen: Screen::new(name),
            busy: None,
            error: None,
        }
    }

    pub fn activate(&mut self, on: bool) {
        self.active = on;
        self.restart_live();
    }

    fn restart_live(&mut self) {
        if self.active && self.tab == Tab::Dmm {
            self.worker.live(Some(&["log", "-f", self.func, "-i", "0.3"]));
        } else {
            self.worker.live(None);
        }
    }

    fn set_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.scope_auto = false;
        self.screen.auto = false;
        self.restart_live();
    }

    fn set_func(&mut self, func: &'static str) {
        self.func = func;
        self.history.clear();
        self.reading = None;
        self.restart_live();
    }

    fn capture(&mut self) {
        self.busy = Some("capturing".into());
        let path = scratch("meter-wave.csv");
        self.worker.run_owned("wave", vec!["wave".into(), "-o".into(), path.to_string_lossy().into()]);
        self.worker.run("meas", &["meas"]);
    }

    fn on_event(&mut self, ev: Event, _cx: &mut Context<Self>) {
        match ev {
            Event::Line(v) => {
                if let Some(x) = v["value"].as_f64() {
                    self.history.push(x);
                    if self.history.len() > HISTORY {
                        self.history.remove(0);
                    }
                }
                self.reading = Some(v);
                self.error = None;
            }
            Event::Done { tag: "wave", result } => match result {
                Ok(_) => {
                    let cols = read_csv(&scratch("meter-wave.csv"));
                    let t = cols.get("t_s").cloned().unwrap_or_default();
                    self.wave = [("ch1_v", "CH1", 0xfacc15), ("ch2_v", "CH2", 0x22d3ee)]
                        .iter()
                        .filter_map(|(k, n, c)| {
                            cols.get(*k).map(|v| Trace {
                                name: n.to_string(),
                                color: *c,
                                points: t.iter().copied().zip(v.iter().copied()).collect(),
                            })
                        })
                        .collect();
                    self.error = None;
                }
                Err(e) => {
                    self.error = Some(e);
                    self.scope_auto = false;
                }
            },
            Event::Done { tag: "meas", result } => {
                self.busy = None;
                match result {
                    Ok(v) => self.meas = Some(v),
                    Err(e) => self.error = Some(e),
                }
                if self.scope_auto && self.tab == Tab::Scope {
                    self.capture();
                }
            }
            Event::Done { tag: "shot", result } => {
                if let Err(e) = &result {
                    self.error = Some(e.clone());
                }
                if self.screen.done(&result) && self.tab == Tab::Screen {
                    self.screen.request(&self.worker);
                }
            }
            Event::Done { result, .. } => {
                self.busy = None;
                self.error = result.err();
            }
            Event::LiveError(e) => self.error = Some(e),
        }
    }

    fn dmm(&mut self, cx: &mut Context<Self>) -> Div {
        let r = self.reading.clone().unwrap_or(Value::Null);
        let unit = match r["unit"].as_str().unwrap_or("") {
            "Ohm" => "Ω",
            "degC" => "°C",
            u => u,
        }
        .to_string();
        let value = r["value"].as_f64();
        let big = match (value, r["status"].as_str()) {
            (_, Some("overload")) | (_, Some("ol")) => "OL".to_string(),
            (Some(v), _) => si(v, &unit, 5),
            _ => "--".to_string(),
        };
        let finite: Vec<f64> = self.history.iter().copied().filter(|v| v.is_finite()).collect();
        let stat = |f: fn(&[f64]) -> f64| if finite.is_empty() { "--".to_string() } else { si(f(&finite), &unit, 5) };
        let accent = style::kind_color(crate::bench::Kind::Meter);
        let mut funcs = div().flex().flex_wrap().gap_1();
        for (f, label) in FUNCS {
            funcs = funcs.child(
                tab_button(SharedString::from(format!("f-{f}")), label, self.func == f)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_func(f);
                        cx.notify();
                    })),
            );
        }
        let trend = XyPlot {
            x: Axis { unit: "".into(), range: Some((0.0, HISTORY as f64)) },
            y: Axis { unit: unit.clone(), range: None },
            traces: vec![Trace {
                name: "reading".into(),
                color: accent,
                points: self.history.iter().enumerate().map(|(i, v)| (i as f64, *v)).collect(),
            }],
            markers: vec![],
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .size_full()
            .child(funcs)
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(
                        card()
                            .flex_1()
                            .p_6()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(caption(FUNCS.iter().find(|x| x.0 == self.func).map(|x| x.1).unwrap_or("")))
                            .child(
                                div()
                                    .text_size(px(64.))
                                    .line_height(px(72.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(accent))
                                    .child(big),
                            )
                            .child(caption(format!(
                                "range {}{}{}",
                                r["range"].as_i64().map(|x| x.to_string()).unwrap_or("-".into()),
                                if r["auto_range"].as_bool() == Some(true) { " auto" } else { "" },
                                if r["hold"].as_bool() == Some(true) { "  HOLD" } else { "" },
                            ))),
                    )
                    .child(
                        card()
                            .w(px(220.))
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(caption(format!("last {} readings", finite.len())))
                            .child(div().child(format!("min  {}", stat(|v| v.iter().cloned().fold(f64::INFINITY, f64::min)))))
                            .child(div().child(format!("max  {}", stat(|v| v.iter().cloned().fold(f64::NEG_INFINITY, f64::max)))))
                            .child(div().child(format!("mean {}", stat(|v| v.iter().sum::<f64>() / v.len() as f64)))),
                    ),
            )
            .child(card().p_4().flex_1().min_h(px(200.)).child(xy_plot(trend)))
    }

    fn scope(&mut self, cx: &mut Context<Self>) -> Div {
        let plot = XyPlot {
            x: Axis { unit: "s".into(), range: None },
            y: Axis { unit: "V".into(), range: None },
            traces: self.wave.clone(),
            markers: vec![],
        };
        let mut table = div().flex().flex_col().gap_1().text_sm();
        for ch in ["ch1", "ch2"] {
            let m = self.meas.as_ref().map(|v| v[ch].clone()).unwrap_or(Value::Null);
            if m.is_null() {
                continue;
            }
            let f = |k: &str, u: &str| m[k].as_f64().map(|x| si(x, u, 4)).unwrap_or("--".into());
            table = table
                .child(div().mt_2().text_color(rgb(if ch == "ch1" { 0xfacc15 } else { 0x22d3ee })).child(ch.to_uppercase()))
                .child(format!("Vpp   {}", f("vpp", "V")))
                .child(format!("RMS   {}", f("rms", "V")))
                .child(format!("mean  {}", f("mean", "V")))
                .child(format!("freq  {}", f("freq_hz", "Hz")))
                .child(format!("duty  {}", m["duty_pct"].as_f64().map(|x| format!("{x:.1} %")).unwrap_or("--".into())));
        }
        div()
            .flex()
            .flex_col()
            .gap_3()
            .size_full()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(button("cap", "Capture").primary().disabled(self.busy.is_some()).on_click(cx.listener(|this, _, _, cx| {
                        this.capture();
                        cx.notify();
                    })))
                    .child(
                        tab_button("auto", if self.scope_auto { "Repeat: on" } else { "Repeat: off" }, self.scope_auto).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.scope_auto = !this.scope_auto;
                                if this.scope_auto && this.busy.is_none() {
                                    this.capture();
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(caption("waveform as the meter shows it (zt wave), measurements from zt meas")),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .flex_1()
                    .child(card().p_4().flex_1().child(xy_plot(plot)))
                    .child(card().p_4().w(px(200.)).child(caption("Measurements")).child(table)),
            )
    }
}

impl Render for MeterPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = div()
            .flex()
            .gap_1()
            .child(tab_button("t-dmm", "Multimeter", self.tab == Tab::Dmm).on_click(cx.listener(|this, _, _, cx| {
                this.set_tab(Tab::Dmm);
                cx.notify();
            })))
            .child(tab_button("t-scope", "Scope", self.tab == Tab::Scope).on_click(cx.listener(|this, _, _, cx| {
                this.set_tab(Tab::Scope);
                cx.notify();
            })))
            .child(tab_button("t-screen", "Screen", self.tab == Tab::Screen).on_click(cx.listener(|this, _, _, cx| {
                this.set_tab(Tab::Screen);
                this.screen.request(&this.worker);
                cx.notify();
            })));
        let body = match self.tab {
            Tab::Dmm => self.dmm(cx),
            Tab::Scope => self.scope(cx),
            Tab::Screen => self.screen.view(
                cx,
                |this: &mut Self, cx| {
                    this.screen.request(&this.worker);
                    cx.notify();
                },
                |this: &mut Self, cx| {
                    this.screen.auto = !this.screen.auto;
                    if this.screen.auto {
                        this.screen.request(&this.worker);
                    }
                    cx.notify();
                },
            ),
        };
        div().flex().flex_col().gap_3().size_full().child(tabs).child(status_line(&self.busy, &self.error)).child(body)
    }
}
