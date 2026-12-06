//! lab-gui: the bench of ai-ee-lab in a window. It reads the bench with `lab` and drives each
//! instrument through its tool (`lab run NAME ...`).

mod app;
mod backend;
mod bench;
mod diagram;
mod panels;
mod plot;
mod style;

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::*;

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        let bounds = Bounds::centered(None, size(px(1480.), px(940.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("lab".into()), ..Default::default() }),
            app_id: Some("ai-ee-lab".into()),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |_, cx| cx.new(app::LabApp::new)).expect("failed to open the window");
    });
}
