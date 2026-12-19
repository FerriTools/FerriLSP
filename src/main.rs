#![forbid(unsafe_code)]

mod blueprint;
mod brand_icon;
mod highlight;
mod i18n;
mod markdown_view;
mod ui;

use std::path::PathBuf;

use eframe::egui;

use ui::LspStudioApp;

fn parse_screenshot_arg() -> Option<PathBuf> {
    let mut iter = std::env::args().skip(1);
    while let Some(arg) = iter.next() {
        if arg == "--screenshot" {
            return iter.next().map(PathBuf::from);
        }
    }
    None
}

fn main() {
    let screenshot_path = parse_screenshot_arg();
    let is_screenshot = screenshot_path.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("ferrilsp")
        .with_decorations(false)
        .with_maximized(!is_screenshot)
        .with_inner_size([1360.0, 840.0])
        .with_min_inner_size([960.0, 640.0])
        .with_title(concat!("FerriLSP ", env!("CARGO_PKG_VERSION")))
        .with_icon(brand_icon::generate_window_icon());

    if is_screenshot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    if let Err(err) = eframe::run_native(
        "FerriLSP",
        options,
        Box::new(move |cc| Ok(Box::new(LspStudioApp::new(cc, screenshot_path)))),
    ) {
        eprintln!("Failed to launch FerriLSP: {}", err);
        std::process::exit(1);
    }
}
