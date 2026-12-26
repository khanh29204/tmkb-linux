//! TMKB keyboard settings, drawn with gpui-kit.

mod assets;
mod backend;
mod hid_names;
mod i18n;
mod pages;
mod shell;
mod theme;
mod widgets;

use gpui_kit::{px, size, AppContext as _, Bounds, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions};

fn main() {
    gpui_kit::application().with_assets(assets::AppAssets).run(|cx| {
        gpui_kit::init(cx);
        theme::install(cx);
        // One window: closing it ends the app (and music mode with it).
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some("TMKB".into()), ..Default::default() }),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1180.0), px(760.0)), cx))),
            window_min_size: Some(size(px(960.0), px(620.0))),
            app_id: Some("io.github.khanh29204.tmkb".into()),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| shell::Shell::new(window, cx)))
            .detach_and_log_err(cx);
    });
}
