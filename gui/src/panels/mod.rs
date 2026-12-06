//! One panel per instrument, built on a component worker (backend.rs).

pub mod meter;
pub mod nanovna;
pub mod supply;
pub mod switch;
pub mod tinysa;

use crate::backend::{Event, Worker};
use crate::style::{self, card, caption};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{Disableable, Selectable};
use gpui_kit::*;
use std::path::PathBuf;

/// Forwards a worker's events to the panel that owns it.
pub fn pump<T: 'static>(events: flume::Receiver<Event>, cx: &mut Context<T>, on: fn(&mut T, Event, &mut Context<T>)) {
    cx.spawn(async move |this, cx| {
        while let Ok(ev) = events.recv_async().await {
            if this
                .update(cx, |panel, cx| {
                    on(panel, ev, cx);
                    cx.notify();
                })
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
}

/// Scratch files (screenshots, scans) of the GUI.
pub fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join("lab-gui");
    std::fs::create_dir_all(&dir).ok();
    dir.join(name)
}

/// A CSV file of numbers with a header line: column name -> values.
pub fn read_csv(path: &PathBuf) -> std::collections::HashMap<String, Vec<f64>> {
    let mut cols = std::collections::HashMap::new();
    let Ok(text) = std::fs::read_to_string(path) else { return cols };
    let mut lines = text.lines();
    let header: Vec<String> = lines.next().unwrap_or("").split(',').map(str::to_string).collect();
    for line in lines {
        for (h, v) in header.iter().zip(line.split(',')) {
            cols.entry(h.clone()).or_insert_with(Vec::new).push(v.parse::<f64>().unwrap_or(f64::NAN));
        }
    }
    cols
}

pub fn button(id: impl Into<ElementId>, label: &str) -> Button {
    Button::new(id).label(label.to_string())
}

pub fn tab_button(id: impl Into<ElementId>, label: &str, selected: bool) -> Button {
    let b = Button::new(id).label(label.to_string()).selected(selected);
    if selected { b.primary() } else { b.ghost() }
}

/// A large live value: label above, number, unit.
pub fn readout(label: &str, value: String, color: u32) -> Div {
    card()
        .p_4()
        .flex()
        .flex_col()
        .gap_1()
        .child(caption(label.to_string()))
        .child(div().text_3xl().font_weight(FontWeight::SEMIBOLD).text_color(rgb(color)).child(value))
}

/// A label and its value on one row.
pub fn fact(label: &str, text: String) -> Div {
    div().flex().justify_between().child(caption(label.to_string())).child(text)
}

/// The bar under a panel's header: what the panel is doing or what failed.
pub fn status_line(busy: &Option<String>, error: &Option<String>) -> Div {
    let (text, color) = match (busy, error) {
        (_, Some(e)) => (e.clone(), style::BAD),
        (Some(b), None) => (format!("{b} ..."), style::MUTED),
        _ => (String::new(), style::MUTED),
    };
    div().h(px(18.)).text_xs().text_color(rgb(color)).overflow_hidden().child(text)
}

/// The device's own screen, refreshed with its tool's shot command.
pub struct Screen {
    pub file: Option<PathBuf>,
    pub auto: bool,
    pub waiting: bool,
    frame: u64,
    name: String,
}

impl Screen {
    pub fn new(name: &str) -> Self {
        Screen { file: None, auto: false, waiting: false, frame: 0, name: name.to_string() }
    }

    pub fn request(&mut self, worker: &Worker) {
        if self.waiting {
            return;
        }
        self.frame += 1;
        let path = scratch(&format!("{}-screen-{}.png", self.name, self.frame));
        self.waiting = true;
        worker.run_owned("shot", vec!["shot".into(), path.to_string_lossy().into()]);
    }

    /// The reply to a shot; returns true when the next frame should be asked for.
    pub fn done(&mut self, result: &Result<serde_json::Value, String>) -> bool {
        self.waiting = false;
        if let Ok(v) = result {
            if let Some(f) = v["file"].as_str() {
                if let Some(old) = self.file.replace(PathBuf::from(f)) {
                    std::fs::remove_file(old).ok();
                }
            }
        }
        self.auto
    }

    pub fn view<T: 'static>(&self, cx: &mut Context<T>, on_shot: fn(&mut T, &mut Context<T>), on_auto: fn(&mut T, &mut Context<T>)) -> Div {
        let shot = cx.listener(move |this: &mut T, _: &ClickEvent, _, cx| on_shot(this, cx));
        let auto = cx.listener(move |this: &mut T, _: &ClickEvent, _, cx| on_auto(this, cx));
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
                    .child(button("shot", "Refresh").disabled(self.waiting).on_click(shot))
                    .child(tab_button("auto", if self.auto { "Live: on" } else { "Live: off" }, self.auto).on_click(auto))
                    .child(caption("the instrument's own display, read over USB (about 1 frame per second)")),
            )
            .child(
                card().flex_1().flex().items_center().justify_center().p_4().child(match &self.file {
                    // 320x240 displays keep their 4:3 aspect; the image scales to the space
                    Some(f) => div()
                        .w_full()
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(img(f.clone()).size_full().object_fit(ObjectFit::Contain).rounded_md()),
                    None => div().text_color(rgb(style::MUTED)).child("press Refresh to read the screen"),
                }),
            )
    }
}
