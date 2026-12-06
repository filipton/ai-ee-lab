//! The spectrum analyzer: sweeps with peaks and noise floor, and its own screen.

use super::{button, fact, pump, read_csv, scratch, status_line, tab_button, Screen};
use crate::backend::{Event, Worker};
use crate::plot::{xy_plot, Axis, Trace, XyPlot};
use crate::style::{self, card, caption, parse_si, si};
use gpui_kit::component::button::ButtonVariants;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::Disableable;
use gpui_kit::*;
use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Spectrum,
    Screen,
}

pub struct TinysaPanel {
    worker: Worker,
    tab: Tab,
    start: Entity<InputState>,
    stop: Entity<InputState>,
    trace: Vec<(f64, f64)>,
    summary: Option<Value>,
    repeat: bool,
    screen: Screen,
    busy: Option<String>,
    error: Option<String>,
}

impl TinysaPanel {
    pub fn new(name: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (worker, events) = Worker::new(name.to_string());
        pump(events, cx, Self::on_event);
        TinysaPanel {
            worker,
            tab: Tab::Spectrum,
            start: cx.new(|cx| InputState::new(window, cx).default_value("1M")),
            stop: cx.new(|cx| InputState::new(window, cx).default_value("350M")),
            trace: vec![],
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

    /// The last sweep, for the overview card.
    pub fn summary(&self) -> Option<String> {
        let s = self.summary.as_ref()?;
        Some(format!("last sweep: peak {:.1} dBm at {}", s["peak_level"].as_f64()?, si(s["peak_hz"].as_f64()?, "Hz", 6)))
    }

    fn scan(&mut self, cx: &mut Context<Self>) {
        let start = self.start.read(cx).value().to_string();
        let stop = self.stop.read(cx).value().to_string();
        if parse_si(&start).is_none() || parse_si(&stop).is_none() {
            self.error = Some("start and stop are frequencies such as 1M, 433.92M, 2.4G".into());
            return;
        }
        self.busy = Some("sweeping".into());
        let path = scratch("tinysa-scan.csv");
        self.worker.run_owned(
            "scan",
            vec!["scan".into(), start, stop, "-N".into(), "290".into(), "-o".into(), path.to_string_lossy().into(), "-q".into()],
        );
    }

    fn on_event(&mut self, ev: Event, cx: &mut Context<Self>) {
        match ev {
            Event::Done { tag: "scan", result } => {
                self.busy = None;
                match result {
                    Ok(v) => {
                        let cols = read_csv(&scratch("tinysa-scan.csv"));
                        let f = cols.get("freq_hz").cloned().unwrap_or_default();
                        let l = cols.get("level_dBm").cloned().unwrap_or_default();
                        self.trace = f.into_iter().zip(l).collect();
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

    fn spectrum(&mut self, cx: &mut Context<Self>) -> Div {
        let s = self.summary.clone().unwrap_or(Value::Null);
        let peaks: Vec<(f64, f64)> = s["peaks"]
            .as_array()
            .map(|a| a.iter().filter_map(|p| Some((p["freq_hz"].as_f64()?, p["level"].as_f64()?))).collect())
            .unwrap_or_default();
        let accent = style::kind_color(crate::bench::Kind::Spectrum);
        let plot = XyPlot {
            x: Axis { unit: "Hz".into(), range: None, log: false },
            y: Axis { unit: "dBm".into(), range: Some((-110.0, 0.0)), log: false },
            traces: vec![Trace { name: "level".into(), color: accent, points: self.trace.clone() }],
            markers: peaks.iter().take(3).map(|(f, l)| (*f, format!("{} {l:.1} dBm", si(*f, "Hz", 5)))).collect(),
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
                    .child(caption("start"))
                    .child(div().w(px(110.)).child(Input::new(&self.start)))
                    .child(caption("stop"))
                    .child(div().w(px(110.)).child(Input::new(&self.stop)))
                    .child(button("scan", "Sweep").primary().disabled(self.busy.is_some()).on_click(cx.listener(|this, _, _, cx| {
                        this.scan(cx);
                        cx.notify();
                    })))
                    .child(tab_button("rep", if self.repeat { "Repeat: on" } else { "Repeat: off" }, self.repeat).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.repeat = !this.repeat;
                            if this.repeat && this.busy.is_none() {
                                this.scan(cx);
                            }
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .flex_1()
                    .child(card().p_4().flex_1().child(xy_plot(plot)))
                    .child(
                        card()
                            .p_4()
                            .w(px(240.))
                            .flex()
                            .flex_col()
                            .gap_2()
                            .text_sm()
                            .child(caption("Sweep"))
                            .child(fact("peak", s["peak_level"].as_f64().map(|l| format!("{l:.1} dBm")).unwrap_or("--".into())))
                            .child(fact("at", s["peak_hz"].as_f64().map(|f| si(f, "Hz", 6)).unwrap_or("--".into())))
                            .child(fact("noise floor", s["noise_floor"].as_f64().map(|l| format!("{l:.1} dBm")).unwrap_or("--".into())))
                            .child(fact("step", s["step_hz"].as_f64().map(|f| si(f, "Hz", 4)).unwrap_or("--".into())))
                            .child(caption("Peaks").mt_2())
                            .children(peaks.iter().map(|(f, l)| fact(&si(*f, "Hz", 6), format!("{l:.1} dBm")))),
                    ),
            )
    }
}

impl Render for TinysaPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = div()
            .flex()
            .gap_1()
            .child(tab_button("t-sp", "Spectrum", self.tab == Tab::Spectrum).on_click(cx.listener(|this, _, _, cx| {
                this.tab = Tab::Spectrum;
                this.screen.auto = false;
                cx.notify();
            })))
            .child(tab_button("t-screen", "Screen", self.tab == Tab::Screen).on_click(cx.listener(|this, _, _, cx| {
                this.tab = Tab::Screen;
                this.repeat = false;
                this.screen.request(&this.worker);
                cx.notify();
            })));
        let body = match self.tab {
            Tab::Spectrum => self.spectrum(cx),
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
