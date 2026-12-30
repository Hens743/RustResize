#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod models;
mod processor;
mod theme;

use std::sync::Arc;
use eframe::egui;

fn main() -> eframe::Result {
    let icon = build_app_icon();

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("RustResize — Batch Image Resizer")
            .with_inner_size([1160.0, 760.0])
            .with_min_inner_size([900.0, 600.0])
            .with_drag_and_drop(true)
            .with_icon(Arc::new(icon)),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "RustResize",
        native_options,
        Box::new(|cc| Ok(Box::new(app::RustResizeApp::new(cc)))),
    )
}

/// Generates a crisp 64x64 Fluent-style rounded-square app icon in RGBA memory.
fn build_app_icon() -> egui::IconData {
    let size = 64u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let radius = 14.0f32;
    let s = size as f32;

    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;

            // Signed distance to rounded rectangle
            let cx = fx - s * 0.5;
            let cy = fy - s * 0.5;
            let half = s * 0.5 - 2.0;
            let qx = cx.abs() - (half - radius);
            let qy = cy.abs() - (half - radius);
            let dist = (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - radius;

            let idx = ((y * size + x) * 4) as usize;
            if dist <= 0.5 {
                let alpha = ((0.5 - dist).clamp(0.0, 1.0) * 255.0) as u8;
                let t = (fx + fy) / (2.0 * s);

                // Modern Windows 11 cobalt-to-cyan gradient
                let mut r = (18.0 + 42.0 * t) as u8;
                let mut g = (108.0 + 96.0 * t) as u8;
                let mut b = (218.0 + 34.0 * t) as u8;

                // Crisp inner resize-frame glyph (outer frame + inner scaled frame)
                let on_outer_box = ((x == 14 || x == 49) && (14..=49).contains(&y))
                    || ((y == 14 || y == 49) && (14..=49).contains(&x))
                    || ((x == 15 || x == 48) && (14..=49).contains(&y))
                    || ((y == 15 || y == 48) && (14..=49).contains(&x));

                let on_inner_box = (24..=42).contains(&x)
                    && (24..=42).contains(&y)
                    && (x <= 26 || x >= 40 || y <= 26 || y >= 40);

                let on_diag = (18..=24).contains(&x)
                    && (18..=24).contains(&y)
                    && ((x as i32 - y as i32).abs() <= 1);

                if on_outer_box || on_inner_box || on_diag {
                    r = 255;
                    g = 255;
                    b = 255;
                }

                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = alpha;
            }
        }
    }

    egui::IconData {
        rgba,
        width: size,
        height: size,
    }
}
