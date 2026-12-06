//! The vector network analyzer: S11 return loss and SWR, Smith chart, S21, and its own screen.

use super::{button, fact, pump, read_csv, scratch, status_line, tab_button, Screen};
use crate::backend::{Event, Worker};
use crate::plot::{smith, xy_plot, Axis, Trace, XyPlot};
use crate::style::{self, card, caption, parse_si, si};
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::Disableable;
use gpui_kit::*;
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    S11,
    Smith,
    S21,
    Screen,
}

pub struct NanovnaPanel {
    worker: Worker,
    tab: Tab,
    start: Entity<InputState>,
    stop: Entity<InputState>,
    cols: HashMap<String, Vec<f64>>,
    summary: Option<Value>,
    repeat: bool,
    screen: Screen,
    busy: Option<String>,
    error: Option<String>,
}

impl NanovnaPanel {
    pub fn new(name: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (worker, events) = Worker::new(name.to_string());
        pump(events, cx, Self::on_event);
        NanovnaPanel {
            worker,
            tab: Tab::S11,
            start: cx.new(|cx| InputState::new(window, cx).default_value("1M")),
            stop: cx.new(|cx| InputState::new(window, cx).default_value("900M")),
            cols: HashMap::new(),
            summary: None,
            repeat: false,
            screen: Screen::new(name),
            busy: None,
            error: None,
        }
    }

    pub fn activate(&mut self, on: bool) {
        if !on {
            self.repeat = false;
            self.screen.auto = false;
        }
    }

    fn scan(&mut self, cx: &mut Context<Self>) {
        let start = self.start.read(cx).value().to_string();
        let stop = self.stop.read(cx).value().to_string();
        if parse_si(&start).is_none() || parse_si(&stop).is_none() {
            self.error = Some("start and stop are frequencies such as 1M, 144M, 1.5G".into());
            return;
        }
        self.busy = Some("sweeping".into());
        let path = scratch("nanovna-scan.csv");
        self.worker.run_owned(
            "scan",
            vec!["scan".into(), start, stop, "-N".into(), "101".into(), "-o".into(), path.to_string_lossy().into(), "-q".into()],
        );
    }

    fn on_event(&mut self, ev: Event, cx: &mut Context<Self>) {
        match ev {
            Event::Done { tag: "scan", result } => {
                self.busy = None;
                match result {
                    Ok(v) => {
                        self.cols = read_csv(&scratch("nanovna-scan.csv"));
                        self.summary = Some(v["summary"].clone());
                        self.error = None;
                        if self.repeat {
                            self.scan(cx);
                        }
                    }
                    Err(e) => {
                        self.error = Some(e);
                        self.repeat = false;
                    }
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
            Event::Line(_) => {}
            Event::LiveError(e) => self.error = Some(e),
        }
    }

    fn series(&self, key: &str) -> Vec<(f64, f64)> {
        let f = self.cols.get("freq_hz").cloned().unwrap_or_default();
        let v = self.cols.get(key).cloned().unwrap_or_default();
        f.into_iter().zip(v).collect()
    }

    fn sweep_bar(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .gap_2()
            .items_center()
            .child(caption("start"))
            .child(div().w(px(110.)).child(Input::new(&self.start)))
            .child(caption("stop"))
            .child(div().w(px(110.)).child(Input::new(&self.stop)))
            .child(button("scan", "Sweep").primary().disabled(self.busy.is_some()).on_click(cx.listener(|this, _, _, cx| {
                this.scan(cx);
                cx.notify();
            })))
            .child(tab_button("rep", if self.repeat { "Repeat: on" } else { "Repeat: off" }, self.repeat).on_click(cx.listener(
                |this, _, _, cx| {
                    this.repeat = !this.repeat;
                    if this.repeat && this.busy.is_none() {
                        this.scan(cx);
                    }
                    cx.notify();
                },
            )))
            .child(caption("calibrated range and age: lab calibration nanovna"))
    }

    /// The last sweep, for the overview card.
    pub fn summary(&self) -> Option<String> {
        let s = self.summary.as_ref()?;
        Some(format!("last sweep: best SWR {:.2} at {}", s["swr_min"].as_f64()?, si(s["s11_min_hz"].as_f64()?, "Hz", 6)))
    }

    fn facts(&self) -> Div {
        let s = self.summary.clone().unwrap_or(Value::Null);
        card()
            .p_4()
            .w(px(240.))
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(caption("Sweep"))
            .child(fact("best S11", s["s11_min_db"].as_f64().map(|v| format!("{v:.2} dB")).unwrap_or("--".into())))
            .child(fact("at", s["s11_min_hz"].as_f64().map(|f| si(f, "Hz", 6)).unwrap_or("--".into())))
            .child(fact("best SWR", s["swr_min"].as_f64().map(|v| format!("{v:.3}")).unwrap_or("--".into())))
            .child(fact("R", s["r_ohm"].as_f64().map(|v| si(v, "Ω", 4)).unwrap_or("--".into())))
            .child(fact("X", s["x_ohm"].as_f64().map(|v| si(v, "Ω", 4)).unwrap_or("--".into())))
            .child(fact("S21 max", s["s21_max_db"].as_f64().map(|v| format!("{v:.2} dB")).unwrap_or("--".into())))
    }
}

impl Render for NanovnaPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut tabs = div().flex().gap_1();
        for (tab, label, id) in [(Tab::S11, "S11 / SWR", "t-s11"), (Tab::Smith, "Smith", "t-smith"), (Tab::S21, "S21", "t-s21"), (Tab::Screen, "Screen", "t-screen")] {
            tabs = tabs.child(tab_button(id, label, self.tab == tab).on_click(cx.listener(move |this, _, _, cx| {
                this.tab = tab;
                this.screen.auto = false;
                if tab == Tab::Screen {
                    this.repeat = false;
                    this.screen.request(&this.worker);
                }
                cx.notify();
            })));
        }
        let accent = style::kind_color(crate::bench::Kind::Vna);
        let chart: AnyElement = match self.tab {
            Tab::S11 => div()
                .flex()
                .flex_col()
                .gap_3()
                .size_full()
                .child(caption("S11 return loss"))
                .child(div().flex_1().child(xy_plot(XyPlot {
                    x: Axis { unit: "Hz".into(), range: None, log: false },
                    y: Axis { unit: "dB".into(), range: None, log: false },
                    traces: vec![Trace { name: "S11".into(), color: accent, points: self.series("s11_db") }],
                    markers: vec![],
                })))
                .child(caption("SWR (capped at 10)"))
                .child(div().flex_1().child(xy_plot(XyPlot {
                    x: Axis { unit: "Hz".into(), range: None, log: false },
                    y: Axis { unit: "".into(), range: Some((1.0, 10.0)), log: false },
                    traces: vec![Trace {
                        name: "SWR".into(),
                        color: 0xfacc15,
                        points: self.series("swr").into_iter().map(|(f, s)| (f, if s.is_finite() { s.min(10.0) } else { 10.0 })).collect(),
                    }],
                    markers: vec![],
                })))
                .into_any_element(),
            Tab::Smith => {
                let re = self.cols.get("s11_re").cloned().unwrap_or_default();
                let im = self.cols.get("s11_im").cloned().unwrap_or_default();
                // a square area, so the chart stays round
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().size(px(560.)).child(smith(re.into_iter().zip(im).collect(), accent)))
                    .into_any_element()
            }
            Tab::S21 => div()
                .size_full()
                .child(xy_plot(XyPlot {
                    x: Axis { unit: "Hz".into(), range: None, log: false },
                    y: Axis { unit: "dB".into(), range: None, log: false },
                    traces: vec![Trace { name: "S21".into(), color: 0x22d3ee, points: self.series("s21_db") }],
                    markers: vec![],
                }))
                .into_any_element(),
            Tab::Screen => div().into_any_element(),
        };
        let body = if self.tab == Tab::Screen {
            self.screen.view(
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
            )
        } else {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .size_full()
                .child(self.sweep_bar(cx))
                .child(div().flex().gap_4().flex_1().child(card().p_4().flex_1().child(chart)).child(self.facts()))
        };
        div().flex().flex_col().gap_3().size_full().child(tabs).child(status_line(&self.busy, &self.error)).child(body)
    }
}
