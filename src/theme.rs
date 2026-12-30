use eframe::egui::{self, Color32, Rounding, Stroke, Visuals};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_canvas: Color32,
    pub bg_card: Color32,
    pub bg_elevated: Color32,
    pub border: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        // Windows 11 Fluent Dark / Mica-inspired palette
        Self {
            bg_canvas: Color32::from_rgb(24, 24, 28),
            bg_card: Color32::from_rgb(33, 34, 40),
            bg_elevated: Color32::from_rgb(42, 44, 52),
            border: Color32::from_rgb(56, 58, 68),
            accent: Color32::from_rgb(96, 205, 255),
            accent_text: Color32::from_rgb(12, 16, 22),
            text_primary: Color32::from_rgb(243, 245, 249),
            text_muted: Color32::from_rgb(154, 160, 174),
            success: Color32::from_rgb(108, 203, 95),
            warning: Color32::from_rgb(252, 225, 0),
            danger: Color32::from_rgb(255, 153, 164),
        }
    }

    pub fn light() -> Self {
        // Windows 11 Fluent Light / Mica-inspired palette
        Self {
            bg_canvas: Color32::from_rgb(243, 245, 249),
            bg_card: Color32::from_rgb(255, 255, 255),
            bg_elevated: Color32::from_rgb(236, 240, 247),
            border: Color32::from_rgb(220, 225, 234),
            accent: Color32::from_rgb(0, 103, 192),
            accent_text: Color32::from_rgb(255, 255, 255),
            text_primary: Color32::from_rgb(24, 28, 36),
            text_muted: Color32::from_rgb(96, 104, 118),
            success: Color32::from_rgb(15, 123, 15),
            warning: Color32::from_rgb(157, 93, 0),
            danger: Color32::from_rgb(196, 43, 28),
        }
    }
}

pub fn apply_fluent_theme(ctx: &egui::Context, dark_mode: bool) -> Palette {
    let pal = if dark_mode {
        Palette::dark()
    } else {
        Palette::light()
    };

    let mut visuals = if dark_mode {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.panel_fill = pal.bg_canvas;
    visuals.window_fill = pal.bg_card;
    visuals.extreme_bg_color = pal.bg_elevated;
    visuals.faint_bg_color = pal.bg_elevated;

    visuals.window_rounding = Rounding::same(12.0);
    visuals.menu_rounding = Rounding::same(8.0);
    visuals.window_stroke = Stroke::new(1.0, pal.border);

    visuals.selection.bg_fill = pal.accent;
    visuals.selection.stroke = Stroke::new(1.0, pal.accent_text);

    let rounding = Rounding::same(7.0);
    visuals.widgets.noninteractive.rounding = rounding;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);

    visuals.widgets.inactive.rounding = rounding;
    visuals.widgets.inactive.bg_fill = pal.bg_elevated;
    visuals.widgets.inactive.weak_bg_fill = pal.bg_elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);

    visuals.widgets.hovered.rounding = rounding;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.accent);

    visuals.widgets.active.rounding = rounding;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, pal.accent);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.slider_width = 160.0;
    ctx.set_style(style);

    pal
}

pub fn card_frame(pal: &Palette) -> egui::Frame {
    egui::Frame::none()
        .fill(pal.bg_card)
        .stroke(Stroke::new(1.0, pal.border))
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::same(14.0))
}
