//! The scopemeter: multimeter, scope waveforms with measurements, FFT, frequency counter, signal
//! generator, Bode sweeps, and its own screen.

use super::{button, fact, pump, read_csv, scratch, status_line, tab_button, Screen};
use crate::backend::{Event, Worker};
use crate::plot::{xy_plot, Axis, Trace, XyPlot};
use crate::style::{self, card, caption, parse_si, si};
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Disableable, Sizable};
use gpui_kit::prelude::FluentBuilder as _;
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
const GEN_FUNCS: [&str; 6] = ["SIN", "SQU", "TRI", "HALF", "POS", "RAMP"];
const HISTORY: usize = 300;
const CH1: u32 = 0xfacc15;
const CH2: u32 = 0x22d3ee;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Dmm,
    Scope,
    Fft,
    Counter,
    Gen,
    Bode,
    Screen,
}

const TABS: [(Tab, &str); 7] = [
    (Tab::Dmm, "Multimeter"),
    (Tab::Scope, "Scope"),
    (Tab::Fft, "FFT"),
    (Tab::Counter, "Counter"),
    (Tab::Gen, "Generator"),
    (Tab::Bode, "Bode"),
    (Tab::Screen, "Screen"),
];

pub struct MeterPanel {
    worker: Worker,
    tab: Tab,
    active: bool,
    func: &'static str,
    reading: Option<Value>,
    history: Vec<f64>,
    wave: Vec<Trace>,
    meas: Option<Value>,
    scope_status: Option<Value>,
    scope_auto: bool,
    fft: Vec<(f64, f64)>,
    fft_top: Vec<(f64, f64)>,
    fft_auto: bool,
    counter: Option<Value>,
    generator: Option<Value>,
    gen_freq: Entity<InputState>,
    gen_duty: Entity<InputState>,
    bode_status: Option<Value>,
    bode_rows: Vec<Value>,
    bode: Vec<(f64, Option<f64>, Option<f64>)>,
    bode_running: bool,
    screen: Screen,
    busy: Option<String>,
    error: Option<String>,
}

impl MeterPanel {
    pub fn new(name: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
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
            scope_status: None,
            scope_auto: false,
            fft: vec![],
            fft_top: vec![],
            fft_auto: false,
            counter: None,
            generator: None,
            gen_freq: cx.new(|cx| InputState::new(window, cx).default_value("1k")),
            gen_duty: cx.new(|cx| InputState::new(window, cx).default_value("50")),
            bode_status: None,
            bode_rows: vec![],
            bode: vec![],
            bode_running: false,
            screen: Screen::new(name),
            busy: None,
            error: None,
        }
    }

    pub fn activate(&mut self, on: bool) {
        self.active = on;
        if !on {
            self.scope_auto = false;
            self.fft_auto = false;
            self.screen.auto = false;
        } else if self.tab == Tab::Counter {
            self.worker.run("counter", &["counter"]);
        }
        self.restart_live();
    }

    /// The last multimeter reading, for the overview card.
    pub fn summary(&self) -> Option<String> {
        let r = self.reading.as_ref()?;
        Some(format!("last reading {}", si(r["value"].as_f64()?, &unit_text(r), 5)))
    }

    fn restart_live(&mut self) {
        if self.active && self.tab == Tab::Dmm {
            self.worker.live(Some(&["log", "-f", self.func, "-i", "0.3"]));
        } else {
            self.worker.live(None);
        }
    }

    fn set_tab(&mut self, tab: Tab) {
        if tab == self.tab {
            return;
        }
        // views on the meter that only this tab uses go back off
        match self.tab {
            Tab::Fft => self.worker.run("fft-off", &["menu", "display", "FFTSOURCE", "Off"]),
            Tab::Bode => self.worker.run("bode-exit", &["bode", "exit"]),
            _ => {}
        }
        self.tab = tab;
        self.scope_auto = false;
        self.fft_auto = false;
        self.screen.auto = false;
        self.error = None;
        self.restart_live();
        match tab {
            Tab::Scope => self.worker.run("scope", &["scope", "status"]),
            Tab::Fft => {
                self.busy = Some("FFT view on".into());
                self.worker.run("fft-on", &["menu", "display", "FFTSOURCE", "CH1"]);
            }
            Tab::Counter => self.worker.run("counter", &["counter"]),
            Tab::Gen => self.worker.run("gen", &["gen"]),
            Tab::Bode => self.bode_open(),
            Tab::Screen => self.screen.request(&self.worker),
            Tab::Dmm => {}
        }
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

    fn scope_action(&mut self, action: &'static str) {
        self.busy = Some(format!("scope {action}"));
        self.worker.run("scope", &["scope", action]);
    }

    /// AUTO, NORM or SING, then a new acquisition with it.
    fn scope_sweep(&mut self, sweep: &'static str) {
        self.busy = Some(format!("sweep {sweep}"));
        self.worker.run("scope-set", &["scope", "set", "--trig-sweep", sweep]);
        self.worker.run("scope", &["scope", "run"]);
    }

    fn fft_capture(&mut self) {
        self.busy = Some("reading the FFT".into());
        let path = scratch("meter-fft.csv");
        self.worker.run_owned("fft", vec!["fft".into(), "-o".into(), path.to_string_lossy().into(), "--top".into(), "5".into()]);
    }

    fn gen_set(&mut self, args: &[&str]) {
        self.busy = Some("setting the generator".into());
        self.worker.run("gen", args);
    }

    fn gen_apply(&mut self, cx: &mut Context<Self>) {
        let freq = self.gen_freq.read(cx).value().to_string();
        let duty = self.gen_duty.read(cx).value().to_string();
        if parse_si(&freq).is_none() {
            self.error = Some("frequency such as 1k, 50, 2.5k".into());
            return;
        }
        let mut args = vec!["gen".to_string(), "--freq".into(), freq];
        if self.square() {
            if duty.parse::<f64>().is_err() {
                self.error = Some("duty in percent, such as 25".into());
                return;
            }
            args.extend(["--duty".into(), duty]);
        }
        self.busy = Some("setting the generator".into());
        self.worker.run_owned("gen", args);
    }

    fn square(&self) -> bool {
        self.generator.as_ref().and_then(|g| g["func"].as_str()).is_some_and(|f| f.to_uppercase().starts_with("SQU"))
    }

    fn bode_open(&mut self) {
        self.busy = Some("opening the Bode panel".into());
        self.worker.run("bode-open", &["bode", "open"]);
    }

    fn bode_row(&mut self, row: &str, index: i64) {
        self.busy = Some(format!("setting {row}"));
        self.worker.run_owned("bode-row", vec!["menu".into(), "bode".into(), row.into(), index.to_string()]);
    }

    fn bode_load(&mut self) {
        self.busy = Some("reading the sweep".into());
        let path = scratch("meter-bode.csv");
        self.worker.run_owned("bode-data", vec!["bode".into(), "data".into(), "-o".into(), path.to_string_lossy().into()]);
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
                    self.wave = [("ch1_v", "CH1", CH1), ("ch2_v", "CH2", CH2)]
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
            Event::Done { tag: "scope-set", result } => {
                if let Err(e) = result {
                    self.error = Some(e);
                }
            }
            Event::Done { tag: "scope", result } => {
                self.busy = None;
                match result {
                    Ok(v) => self.scope_status = Some(v),
                    Err(e) => self.error = Some(e),
                }
            }
            Event::Done { tag: "fft-on", result } => match result {
                Ok(_) => self.fft_capture(),
                Err(e) => {
                    self.busy = None;
                    self.error = Some(e);
                }
            },
            Event::Done { tag: "fft", result } => {
                self.busy = None;
                match result {
                    Ok(v) => {
                        let cols = read_csv(&scratch("meter-fft.csv"));
                        let f = cols.get("freq_hz").cloned().unwrap_or_default();
                        let db = cols.get("mag_dbv").cloned().unwrap_or_default();
                        self.fft = f.into_iter().zip(db).collect();
                        self.fft_top = v["top"]
                            .as_array()
                            .map(|a| a.iter().filter_map(|p| Some((p["freq_hz"].as_f64()?, p["mag_v"].as_f64()?))).collect())
                            .unwrap_or_default();
                        self.error = None;
                        if self.fft_auto && self.tab == Tab::Fft {
                            self.fft_capture();
                        }
                    }
                    Err(e) => {
                        self.error = Some(e);
                        self.fft_auto = false;
                    }
                }
            }
            Event::Done { tag: "counter", result } => {
                match result {
                    Ok(v) => {
                        self.counter = Some(v);
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
                if self.active && self.tab == Tab::Counter && self.error.is_none() {
                    self.worker.run("counter", &["counter"]);
                }
            }
            Event::Done { tag: "gen", result } => {
                self.busy = None;
                match result {
                    Ok(v) => {
                        self.generator = Some(v);
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            Event::Done { tag: "bode-open", result } => match result {
                Ok(v) => {
                    self.error = None;
                    self.bode_status = Some(v);
                    self.worker.run("bode-rows", &["menu", "bode"]);
                }
                Err(e) => {
                    self.busy = None;
                    self.error = Some(e);
                }
            },
            Event::Done { tag: "bode-rows", result } => {
                self.busy = None;
                match result {
                    Ok(v) => self.bode_rows = v["rows"].as_array().cloned().unwrap_or_default(),
                    Err(e) => self.error = Some(e),
                }
            }
            Event::Done { tag: "bode-row", result } => {
                self.busy = None;
                match result {
                    Ok(v) => {
                        if let Some(r) = self.bode_rows.iter_mut().find(|r| r["row"] == v["row"]) {
                            *r = v;
                        }
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            Event::Done { tag: "bode-status", result } => {
                self.busy = None;
                match result {
                    Ok(v) => {
                        let state = v["state"].as_str().unwrap_or("").to_string();
                        self.bode_status = Some(v);
                        if self.bode_running {
                            if matches!(state.as_str(), "DONE" | "STOPPED" | "FAILED" | "IDLE") {
                                self.bode_running = false;
                                self.bode_load();
                            } else if self.tab == Tab::Bode {
                                self.worker.run("bode-status", &["bode", "status"]);
                            }
                        }
                    }
                    Err(e) => {
                        self.bode_running = false;
                        self.error = Some(e);
                    }
                }
            }
            Event::Done { tag: "bode-data", result } => {
                self.busy = None;
                match result {
                    Ok(v) => {
                        let cols = read_csv(&scratch("meter-bode.csv"));
                        let f = cols.get("freq_hz").cloned().unwrap_or_default();
                        let g = cols.get("gain_db").cloned().unwrap_or_default();
                        let p = cols.get("phase_deg").cloned().unwrap_or_default();
                        let some = |x: Option<&f64>| x.copied().filter(|x| x.is_finite());
                        self.bode = f.iter().enumerate().map(|(i, f)| (*f, some(g.get(i)), some(p.get(i)))).collect();
                        self.bode_status = Some(v);
                        self.error = None;
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            Event::Done { tag: "ch2-on", result } => match result {
                Ok(_) => self.bode_open(),
                Err(e) => {
                    self.busy = None;
                    self.error = Some(e);
                }
            },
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
        let unit = unit_text(&r);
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
            x: Axis { unit: "".into(), range: Some((0.0, HISTORY as f64)), log: false },
            y: Axis { unit: unit.clone(), range: None, log: false },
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
            x: Axis { unit: "s".into(), range: None, log: false },
            y: Axis { unit: "V".into(), range: None, log: false },
            traces: self.wave.clone(),
            markers: vec![],
        };
        let mut table = div().flex().flex_col().gap_1().text_sm();
        for ch in ["ch1", "ch2"] {
            let m = self.meas.as_ref().map(|v| v[ch].clone()).unwrap_or(Value::Null);
            let head = div().mt_2().text_color(rgb(if ch == "ch1" { CH1 } else { CH2 })).child(ch.to_uppercase());
            if m.is_null() {
                if self.meas.is_some() {
                    table = table.child(head).child(caption("off"));
                }
                continue;
            }
            let f = |k: &str, u: &str| m[k].as_f64().map(|x| si(x, u, 4)).unwrap_or("--".into());
            table = table
                .child(head)
                .child(fact("Vpp", f("vpp", "V")))
                .child(fact("RMS", f("rms", "V")))
                .child(fact("mean", f("mean", "V")))
                .child(fact("min", f("min", "V")))
                .child(fact("max", f("max", "V")))
                .child(fact("freq", f("freq_hz", "Hz")))
                .child(fact("duty", m["duty_pct"].as_f64().map(|x| format!("{x:.1} %")).unwrap_or("--".into())))
                .when(m["clipped"].as_i64() == Some(1), |d| d.child(div().text_xs().text_color(rgb(style::WARN)).child("clipped: off screen")));
        }
        let st = self.scope_status.clone().unwrap_or(Value::Null);
        let state = format!(
            "trigger {}{}",
            st["trig_state"].as_str().unwrap_or("-"),
            st["srate"].as_f64().map(|r| format!("  ·  {}", si(r, "S/s", 4))).unwrap_or_default()
        );
        let busy = self.busy.is_some();
        let mut actions = div().flex().gap_1();
        for (a, label) in [("run", "Run"), ("stop", "Stop"), ("auto", "Autoscale")] {
            actions = actions.child(button(SharedString::from(format!("sc-{a}")), label).ghost().disabled(busy).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.scope_action(a);
                    cx.notify();
                },
            )));
        }
        let sweep_now = st["trig_sweep"].as_str().unwrap_or("");
        let mut sweeps = div().flex().gap_1();
        for (sw, label) in [("AUTO", "Auto"), ("NORM", "Normal"), ("SING", "Single")] {
            sweeps = sweeps.child(tab_button(SharedString::from(format!("sw-{sw}")), label, sweep_now == sw).disabled(busy).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.scope_sweep(sw);
                    cx.notify();
                },
            )));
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
                    .child(button("cap", "Capture").primary().disabled(busy).on_click(cx.listener(|this, _, _, cx| {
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
                    .child(div().w(px(1.)).h(px(22.)).bg(rgb(style::BORDER)))
                    .child(actions)
                    .child(div().w(px(1.)).h(px(22.)).bg(rgb(style::BORDER)))
                    .child(caption("sweep"))
                    .child(sweeps)
                    .child(caption(state)),
            )
            .child(caption("the waveform the meter shows (zt wave); stopped, or a single sweep after its trigger, keeps the last capture"))
            .child(
                div()
                    .flex()
                    .gap_4()
                    .flex_1()
                    .child(card().p_4().flex_1().child(xy_plot(plot)))
                    .child(card().p_4().w(px(220.)).child(caption("Measurements")).child(table)),
            )
    }

    fn fft_view(&mut self, cx: &mut Context<Self>) -> Div {
        let plot = XyPlot {
            x: Axis { unit: "Hz".into(), range: None, log: false },
            y: Axis { unit: "dBV".into(), range: None, log: false },
            traces: vec![Trace { name: "CH1".into(), color: CH1, points: self.fft.clone() }],
            markers: self.fft_top.iter().take(1).map(|(f, _)| (*f, si(*f, "Hz", 4))).collect(),
        };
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
                    .child(button("fft", "Read").primary().disabled(self.busy.is_some()).on_click(cx.listener(|this, _, _, cx| {
                        this.fft_capture();
                        cx.notify();
                    })))
                    .child(tab_button("fft-auto", if self.fft_auto { "Repeat: on" } else { "Repeat: off" }, self.fft_auto).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.fft_auto = !this.fft_auto;
                            if this.fft_auto && this.busy.is_none() {
                                this.fft_capture();
                            }
                            cx.notify();
                        }),
                    ))
                    .child(caption("CH1 spectrum from the meter's FFT view (on while this tab is open); the span follows the timebase")),
            )
            .child(
                div().flex().gap_4().flex_1().child(card().p_4().flex_1().child(xy_plot(plot))).child(
                    card()
                        .p_4()
                        .w(px(220.))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .text_sm()
                        .child(caption("Strongest bins"))
                        .children(self.fft_top.iter().map(|(f, v)| fact(&si(*f, "Hz", 5), si(*v, "V", 4)))),
                ),
            )
    }

    fn counter_view(&mut self) -> Div {
        let c = self.counter.clone().unwrap_or(Value::Null);
        let big = |label: &str, v: &Value, color: u32| {
            card()
                .flex_1()
                .p_6()
                .flex()
                .flex_col()
                .gap_2()
                .child(caption(label.to_string()))
                .child(
                    div()
                        .text_size(px(56.))
                        .line_height(px(64.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(color))
                        .child(match v.as_f64() {
                            Some(f) if f > 0.0 => si(f, "Hz", 7),
                            Some(_) => "no signal".into(),
                            None => "--".into(),
                        }),
                )
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .size_full()
            .child(caption("hardware frequency counter, read continuously while this tab is open"))
            .child(div().flex().gap_4().child(big("CH1", &c["ch1_hz"], CH1)).child(big("CH2", &c["ch2_hz"], CH2)))
            .child(caption(format!("quality {}", c["quality"].as_str().unwrap_or("-"))))
    }

    fn gen_view(&mut self, cx: &mut Context<Self>) -> Div {
        let g = self.generator.clone().unwrap_or(Value::Null);
        let on = g["output"].as_bool() == Some(true);
        let func = g["func"].as_str().unwrap_or("").to_uppercase();
        let busy = self.busy.is_some();
        let mut funcs = div().flex().gap_1();
        for f in GEN_FUNCS {
            funcs = funcs.child(tab_button(SharedString::from(format!("g-{f}")), f, func.starts_with(f)).disabled(busy).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.gen_set(&["gen", "--func", f]);
                    cx.notify();
                },
            )));
        }
        div()
            .flex()
            .flex_col()
            .gap_4()
            .size_full()
            .child(
                card()
                    .p_6()
                    .flex()
                    .items_center()
                    .gap_6()
                    .child(
                        div().flex().flex_col().gap_1().child(caption("Output")).child(
                            div()
                                .text_3xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if on { style::GOOD } else { style::OFF }))
                                .child(if on { "ON" } else { "off" }),
                        ),
                    )
                    .child(
                        div().flex().flex_col().gap_1().child(caption("Signal")).child(div().text_xl().child(format!(
                            "{} {}{}",
                            if func.is_empty() { "-".to_string() } else { func.clone() },
                            g["freq_hz"].as_f64().map(|f| si(f, "Hz", 5)).unwrap_or_default(),
                            g["duty_pct"].as_f64().map(|d| format!("  duty {d:.0} %")).unwrap_or_default()
                        ))),
                    )
                    .child(caption(format!("level {}  ·  {}", g["level"].as_str().unwrap_or("-"), g["path"].as_str().unwrap_or("-"))))
                    .child(div().flex_1())
                    .child(button("g-on", "Output on").primary().disabled(busy || on).on_click(cx.listener(|this, _, _, cx| {
                        this.gen_set(&["gen", "--on"]);
                        cx.notify();
                    })))
                    .child(button("g-off", "Output off").disabled(busy || !on).on_click(cx.listener(|this, _, _, cx| {
                        this.gen_set(&["gen", "--off"]);
                        cx.notify();
                    }))),
            )
            .child(caption("Waveform"))
            .child(funcs)
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(caption("frequency"))
                    .child(div().w(px(110.)).child(Input::new(&self.gen_freq)))
                    .when(self.square(), |d| d.child(caption("duty %")).child(div().w(px(70.)).child(Input::new(&self.gen_duty))))
                    .child(button("g-apply", "Apply").disabled(busy).on_click(cx.listener(|this, _, _, cx| {
                        this.gen_apply(cx);
                        cx.notify();
                    }))),
            )
            .child(caption("the output is the meter's GEN jack; it stays off until Output on"))
    }

    fn bode_view(&mut self, cx: &mut Context<Self>) -> Div {
        let st = self.bode_status.clone().unwrap_or(Value::Null);
        let busy = self.busy.is_some();
        let mut rows = div().flex().flex_col().gap_1().text_sm();
        for r in self.bode_rows.iter().filter(|r| r["kind"] == "choice") {
            let name = r["row"].as_str().unwrap_or("").to_string();
            let index = r["value"].as_i64().unwrap_or(0);
            let (down, up) = (name.clone(), name.clone());
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().w(px(80.)).child(caption(name.clone())))
                    .child(button(SharedString::from(format!("b-{name}-dn")), "<").ghost().small().disabled(busy || index == 0).on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.bode_row(&down, index - 1);
                            cx.notify();
                        }),
                    ))
                    .child(div().flex_1().child(r["text"].as_str().unwrap_or("").to_string()))
                    .child(button(SharedString::from(format!("b-{name}-up")), ">").ghost().small().disabled(busy).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.bode_row(&up, index + 1);
                            cx.notify();
                        },
                    ))),
            );
        }
        let gain: Vec<(f64, f64)> = self.bode.iter().filter_map(|(f, g, _)| Some((*f, (*g)?))).collect();
        let phase: Vec<(f64, f64)> = self.bode.iter().filter_map(|(f, _, p)| Some((*f, (*p)?))).collect();
        let plot = |unit: &str, color: u32, points: Vec<(f64, f64)>| {
            xy_plot(XyPlot {
                x: Axis { unit: "Hz".into(), range: None, log: true },
                y: Axis { unit: unit.into(), range: None, log: false },
                traces: vec![Trace { name: unit.into(), color, points }],
                markers: vec![],
            })
        };
        let ch2_off = self.error.as_deref().is_some_and(|e| e.contains("needs CH2 on"));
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
                    .child(button("b-run", "Run sweep").primary().disabled(busy || self.bode_running || self.bode_rows.is_empty()).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.busy = Some("starting the sweep".into());
                            this.bode_running = true;
                            this.worker.run("bode-status", &["bode", "run", "--yes"]);
                            cx.notify();
                        },
                    )))
                    .child(button("b-stop", "Stop").disabled(!self.bode_running).on_click(cx.listener(|this, _, _, cx| {
                        this.worker.run("bode-status", &["bode", "stop"]);
                        cx.notify();
                    })))
                    .child(button("b-load", "Load last sweep").ghost().disabled(busy || self.bode_running).on_click(cx.listener(|this, _, _, cx| {
                        this.bode_load();
                        cx.notify();
                    })))
                    .when(ch2_off, |d| {
                        d.child(button("b-ch2", "Turn CH2 on").on_click(cx.listener(|this, _, _, cx| {
                            this.busy = Some("CH2 on".into());
                            this.worker.run("ch2-on", &["scope", "set", "--on2", "on"]);
                            cx.notify();
                        })))
                    })
                    .child(caption(format!(
                        "{}  ·  {} of {} points",
                        st["state"].as_str().unwrap_or("-"),
                        st["measured"].as_i64().unwrap_or(0),
                        st["points"].as_i64().unwrap_or(0)
                    ))),
            )
            .child(caption("a sweep drives the GEN jack into the circuit; CH1 is the input, CH2 the output"))
            .child(
                div()
                    .flex()
                    .gap_4()
                    .flex_1()
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(card().p_4().flex_1().flex().flex_col().child(caption("Gain")).child(plot("dB", CH2, gain)))
                            .child(card().p_4().flex_1().flex().flex_col().child(caption("Phase")).child(plot("°", CH1, phase))),
                    )
                    .child(card().p_4().w(px(270.)).flex().flex_col().gap_2().child(caption("Setup (on the meter)")).child(rows)),
            )
    }
}

fn unit_text(r: &Value) -> String {
    match r["unit"].as_str().unwrap_or("") {
        "Ohm" => "Ω",
        "degC" => "°C",
        u => u,
    }
    .to_string()
}

impl Render for MeterPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tabs = div().flex().gap_1();
        for (tab, label) in TABS {
            tabs = tabs.child(tab_button(SharedString::from(format!("t-{label}")), label, self.tab == tab).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.set_tab(tab);
                    cx.notify();
                },
            )));
        }
        let body = match self.tab {
            Tab::Dmm => self.dmm(cx),
            Tab::Scope => self.scope(cx),
            Tab::Fft => self.fft_view(cx),
            Tab::Counter => self.counter_view(),
            Tab::Gen => self.gen_view(cx),
            Tab::Bode => self.bode_view(cx),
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
