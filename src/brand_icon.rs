//! Custom FerriLSP geometric brand icon:
//! - Generates a 64x64 RGBA `egui::IconData` for the native OS window/taskbar icon.
//! - Draws a crisp vector FerriLSP badge (terracotta hexagon + `</>` code glyph) in the top bar.

use eframe::egui::{self, Color32, Pos2, Stroke, Vec2};

pub const RUST_ORANGE: Color32 = Color32::from_rgb(224, 98, 44);
pub const RUST_SIDEBAR: Color32 = Color32::from_rgb(132, 52, 22);
pub const RUST_SIDEBAR_ACTIVE: Color32 = Color32::from_rgb(168, 70, 30);
pub const RUST_ACCENT_BORDER: Color32 = Color32::from_rgb(232, 109, 56);
pub const RUST_CARD_FILL: Color32 = Color32::from_rgb(112, 44, 18);

/// Generates a `size x size` RGBA pixel buffer for the FerriLSP hexagon icon.
pub fn generate_icon_rgba(size: u32) -> Vec<u8> {
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let cx = size as f32 * 0.5;
    let cy = size as f32 * 0.5;
    let scale = size as f32 / 64.0;

    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 + 0.5 - cx) / scale;
            let dy = (y as f32 + 0.5 - cy) / scale;
            let ax = dx.abs();
            let ay = dy.abs();
            let hex_dist = (ax * 0.866_025_4 + ay * 0.5).max(ay);
            let idx = ((y * size + x) * 4) as usize;

            if hex_dist <= 28.0 {
                let is_border = hex_dist > 24.5;
                let in_left = (dx + 10.0).abs() < 6.5
                    && ((dy.abs() - (dx + 16.0).abs()).abs() < 2.4)
                    && dx < -3.0
                    && dy.abs() < 11.0;
                let in_right = (dx - 10.0).abs() < 6.5
                    && ((dy.abs() - (16.0 - dx).abs()).abs() < 2.4)
                    && dx > 3.0
                    && dy.abs() < 11.0;
                let in_slash = (dx * 2.2 + dy).abs() < 3.6 && dy.abs() < 12.5;

                let (r, g, b, a) = if in_left || in_right || in_slash {
                    (250, 240, 232, 255)
                } else if is_border {
                    (244, 130, 74, 255)
                } else {
                    (196, 76, 28, 255)
                };
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = a;
            }
        }
    }
    rgba
}

/// Generates a 64x64 RGBA window icon for `ViewportBuilder::with_icon`.
pub fn generate_window_icon() -> egui::IconData {
    egui::IconData {
        rgba: generate_icon_rgba(64),
        width: 64,
        height: 64,
    }
}

/// Installs the Wayland/freedesktop `.desktop` entry and 256x256 PNG icon into `~/.local/share/`
/// so Linux Wayland docks and taskbars display the FerriLSP icon instead of the generic Wayland icon.
pub fn install_wayland_desktop_icon() -> Result<String, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME environment variable not set".to_string())?;
    let icon_dir = std::path::PathBuf::from(&home).join(".local/share/icons/hicolor/256x256/apps");
    let app_dir = std::path::PathBuf::from(&home).join(".local/share/applications");
    std::fs::create_dir_all(&icon_dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&app_dir).map_err(|e| e.to_string())?;

    let icon_path = icon_dir.join("ferrilsp.png");
    let rgba = generate_icon_rgba(256);
    let img = image::RgbaImage::from_raw(256, 256, rgba)
        .ok_or_else(|| "Failed to construct icon image".to_string())?;
    img.save(&icon_path).map_err(|e| e.to_string())?;

    let exe_path = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "ferrilsp".to_string());
    let desktop_content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=FerriLSP\n\
         Comment=Rust Language Server Suite & Interactive Studio\n\
         Exec=\"{}\"\n\
         Icon={}\n\
         Terminal=false\n\
         Categories=Development;IDE;\n\
         StartupWMClass=ferrilsp\n",
        exe_path,
        icon_path.display()
    );
    let desktop_path = app_dir.join("ferrilsp.desktop");
    std::fs::write(&desktop_path, desktop_content).map_err(|e| e.to_string())?;
    Ok(desktop_path.display().to_string())
}

/// Paints the vector FerriLSP hexagon + `</>` mark inside the UI.
pub fn paint_brand_mark(ui: &mut egui::Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let r = size * 0.46;

    let mut hex_pts = Vec::with_capacity(6);
    for i in 0..6 {
        let angle = std::f32::consts::FRAC_PI_3 * (i as f32) - std::f32::consts::FRAC_PI_2;
        hex_pts.push(Pos2::new(c.x + r * angle.cos(), c.y + r * angle.sin()));
    }
    p.add(egui::Shape::convex_polygon(
        hex_pts,
        RUST_ORANGE,
        Stroke::new(1.2_f32, Color32::from_rgb(255, 168, 120)),
    ));

    let glyph_stroke = Stroke::new((size * 0.09).max(1.5), Color32::from_rgb(252, 244, 238));
    let w = size * 0.16;
    let h = size * 0.16;
    // Left `<`
    p.line_segment([Pos2::new(c.x - w * 0.6, c.y - h), Pos2::new(c.x - w * 1.5, c.y)], glyph_stroke);
    p.line_segment([Pos2::new(c.x - w * 1.5, c.y), Pos2::new(c.x - w * 0.6, c.y + h)], glyph_stroke);
    // Right `>`
    p.line_segment([Pos2::new(c.x + w * 0.6, c.y - h), Pos2::new(c.x + w * 1.5, c.y)], glyph_stroke);
    p.line_segment([Pos2::new(c.x + w * 1.5, c.y), Pos2::new(c.x + w * 0.6, c.y + h)], glyph_stroke);
    // Center `/`
    p.line_segment(
        [Pos2::new(c.x + w * 0.25, c.y - h * 1.05), Pos2::new(c.x - w * 0.25, c.y + h * 1.05)],
        glyph_stroke,
    );
}
