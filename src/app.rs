use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;

use eframe::egui::{self, Align, Color32, Layout, RichText, Rounding, Stroke, Vec2};

use crate::models::{
    calculate_target_dimensions, format_bytes, BatchItem, BatchSummary, ConflictPolicy,
    DestinationMode, FilterChoice, ItemStatus, OutputFormat, PngCompression, Preset, ResizeMode,
    ResizeSettings, RotationChoice,
};
use crate::processor::{
    collect_images_from_paths, load_thumbnail, render_filename, run_batch_async, ThumbnailPayload,
    WorkerEvent, SUPPORTED_EXTENSIONS,
};
use crate::theme::{apply_fluent_theme, card_frame, Palette};

pub struct RustResizeApp {
    dark_mode: bool,
    settings: ResizeSettings,
    presets: Vec<Preset>,
    selected_preset_name: String,
    new_preset_name: String,
    show_save_preset_bar: bool,

    items: Vec<BatchItem>,
    thumbnails: HashMap<PathBuf, egui::TextureHandle>,
    thumb_requested: HashSet<PathBuf>,
    thumb_tx: Sender<ThumbnailPayload>,
    thumb_rx: Receiver<ThumbnailPayload>,

    is_processing: bool,
    processed_count: usize,
    total_to_process: usize,
    cancel_flag: Arc<AtomicBool>,
    worker_rx: Option<Receiver<WorkerEvent>>,
    last_summary: Option<BatchSummary>,
    toast_message: Option<String>,
}

impl RustResizeApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let dark_mode = true;
        apply_fluent_theme(&cc.egui_ctx, dark_mode);

        let (thumb_tx, thumb_rx) = mpsc::channel();
        let presets = load_all_presets();

        Self {
            dark_mode,
            settings: ResizeSettings::default(),
            presets,
            selected_preset_name: "Custom".into(),
            new_preset_name: String::new(),
            show_save_preset_bar: false,

            items: Vec::new(),
            thumbnails: HashMap::new(),
            thumb_requested: HashSet::new(),
            thumb_tx,
            thumb_rx,

            is_processing: false,
            processed_count: 0,
            total_to_process: 0,
            cancel_flag: Arc::new(AtomicBool::new(false)),
            worker_rx: None,
            last_summary: None,
            toast_message: None,
        }
    }

    fn add_paths(&mut self, paths: &[PathBuf]) {
        let discovered = collect_images_from_paths(paths);
        let existing: HashSet<PathBuf> = self.items.iter().map(|i| i.path.clone()).collect();
        let mut added = 0usize;

        for item in discovered {
            if !existing.contains(&item.path) {
                self.items.push(item);
                added += 1;
            }
        }

        if added > 0 {
            self.last_summary = None;
            self.toast_message = Some(format!(
                "Added {} image{} to the queue.",
                added,
                if added == 1 { "" } else { "s" }
            ));
            self.spawn_thumbnail_jobs();
        }
    }

    fn spawn_thumbnail_jobs(&mut self) {
        let mut pending_paths = Vec::new();
        for item in &self.items {
            if !self.thumb_requested.contains(&item.path) {
                self.thumb_requested.insert(item.path.clone());
                pending_paths.push(item.path.clone());
            }
        }

        if pending_paths.is_empty() {
            return;
        }

        let tx = self.thumb_tx.clone();
        std::thread::spawn(move || {
            for path in pending_paths {
                if let Some(payload) = load_thumbnail(&path, 96) {
                    if tx.send(payload).is_err() {
                        break;
                    }
                }
            }
        });
    }

    fn poll_background_channels(&mut self, ctx: &egui::Context) {
        // Upload ready thumbnails to GPU textures (cap per frame to keep UI silky smooth)
        let mut uploaded = 0;
        while uploaded < 6 {
            match self.thumb_rx.try_recv() {
                Ok(payload) => {
                    let color_img = egui::ColorImage::from_rgba_unmultiplied(
                        [payload.width, payload.height],
                        &payload.rgba,
                    );
                    let key = format!("thumb_{}", payload.path.display());
                    let handle =
                        ctx.load_texture(key, color_img, egui::TextureOptions::LINEAR);
                    self.thumbnails.insert(payload.path, handle);
                    uploaded += 1;
                    ctx.request_repaint();
                }
                Err(_) => break,
            }
        }

        // Poll batch processing progress
        let mut finished_batch = false;
        if let Some(rx) = &self.worker_rx {
            while let Ok(ev) = rx.try_recv() {
                match ev {
                    WorkerEvent::ItemFinished {
                        index,
                        status,
                        output_dir: _,
                    } => {
                        if let Some(item) = self.items.get_mut(index) {
                            item.status = status;
                        }
                        self.processed_count += 1;
                        ctx.request_repaint();
                    }
                    WorkerEvent::BatchComplete(summary) => {
                        self.last_summary = Some(summary);
                        self.is_processing = false;
                        finished_batch = true;
                        ctx.request_repaint();
                    }
                }
            }
        }

        if finished_batch {
            self.worker_rx = None;
        }
    }

    fn start_batch(&mut self) {
        if self.items.is_empty() || self.is_processing {
            return;
        }

        if self.settings.destination_mode == DestinationMode::CustomFolder
            && self.settings.custom_output_dir.is_none()
        {
            self.toast_message = Some("Please select a custom output folder first.".into());
            return;
        }

        for item in &mut self.items {
            item.status = ItemStatus::Pending;
        }

        self.is_processing = true;
        self.processed_count = 0;
        self.total_to_process = self.items.len();
        self.last_summary = None;
        self.toast_message = None;
        self.cancel_flag = Arc::new(AtomicBool::new(false));

        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        run_batch_async(
            self.items.clone(),
            self.settings.clone(),
            Arc::clone(&self.cancel_flag),
            tx,
        );
    }

    fn save_custom_preset(&mut self) {
        let name = self.new_preset_name.trim().to_string();
        if name.is_empty() {
            return;
        }
        let preset = Preset {
            name: name.clone(),
            settings: self.settings.clone(),
        };
        self.presets.retain(|p| p.name != name);
        self.presets.push(preset);
        self.selected_preset_name = name;
        self.new_preset_name.clear();
        self.show_save_preset_bar = false;
        save_user_presets(&self.presets);
        self.toast_message = Some("Preset saved.".into());
    }

    fn render_top_bar(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::TopBottomPanel::top("top_command_bar")
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_card)
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::symmetric(18.0, 10.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Brand title
                    ui.label(
                        RichText::new("RustResize")
                            .size(19.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                    egui::Frame::none()
                        .fill(pal.bg_elevated)
                        .rounding(Rounding::same(5.0))
                        .inner_margin(egui::Margin::symmetric(6.0, 2.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new("v1.0 • Win11")
                                    .size(11.0)
                                    .color(pal.accent),
                            );
                        });

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(8.0);

                    // Quick file/folder actions
                    if ui
                        .add_enabled(!self.is_processing, egui::Button::new("+ Add Images"))
                        .clicked()
                    {
                        if let Some(files) = rfd::FileDialog::new()
                            .add_filter("Images", SUPPORTED_EXTENSIONS)
                            .pick_files()
                        {
                            self.add_paths(&files);
                        }
                    }

                    if ui
                        .add_enabled(!self.is_processing, egui::Button::new("+ Add Folder"))
                        .clicked()
                    {
                        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                            self.add_paths(&[folder]);
                        }
                    }

                    if ui
                        .add_enabled(
                            !self.is_processing && !self.items.is_empty(),
                            egui::Button::new("Clear Queue"),
                        )
                        .clicked()
                    {
                        self.items.clear();
                        self.thumbnails.clear();
                        self.thumb_requested.clear();
                        self.last_summary = None;
                        self.toast_message = None;
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let theme_label = if self.dark_mode { "Light" } else { "Dark" };
                        if ui.button(theme_label).on_hover_text("Toggle Windows 11 Dark/Light theme").clicked() {
                            self.dark_mode = !self.dark_mode;
                        }

                        ui.add_space(6.0);

                        if ui.button("Save Preset").clicked() {
                            self.show_save_preset_bar = !self.show_save_preset_bar;
                        }

                        let presets_snapshot = self.presets.clone();
                        egui::ComboBox::from_id_salt("preset_selector")
                            .width(230.0)
                            .selected_text(&self.selected_preset_name)
                            .show_ui(ui, |ui| {
                                for preset in &presets_snapshot {
                                    let selected = self.selected_preset_name == preset.name;
                                    if ui.selectable_label(selected, &preset.name).clicked() {
                                        self.settings = preset.settings.clone();
                                        self.selected_preset_name = preset.name.clone();
                                    }
                                }
                            });

                        ui.label(RichText::new("Preset:").color(pal.text_muted));
                    });
                });

                if self.show_save_preset_bar {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("New preset name:").color(pal.text_muted));
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.new_preset_name)
                                .desired_width(240.0)
                                .hint_text("e.g., Pinterest Vertical (1000×1500)"),
                        );
                        if ui.button("Save").clicked()
                            || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                        {
                            self.save_custom_preset();
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_save_preset_bar = false;
                        }
                    });
                }
            });
    }

    fn render_bottom_bar(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::TopBottomPanel::bottom("bottom_action_dock")
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_card)
                    .stroke(Stroke::new(1.0, pal.border))
                    .inner_margin(egui::Margin::symmetric(18.0, 12.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Left: Progress bar or summary stats
                    if self.is_processing {
                        let frac = if self.total_to_process == 0 {
                            0.0
                        } else {
                            self.processed_count as f32 / self.total_to_process as f32
                        };
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_width(340.0)
                                .text(format!(
                                    "Processing {} / {} images...",
                                    self.processed_count, self.total_to_process
                                ))
                                .animate(true),
                        );
                        if ui.button("Cancel").clicked() {
                            self.cancel_flag.store(true, Ordering::Relaxed);
                        }
                    } else if let Some(summary) = &self.last_summary {
                        let saved_pct = if summary.total_input_bytes > 0 {
                            let diff = summary.total_input_bytes as f64
                                - summary.total_output_bytes as f64;
                            (diff / summary.total_input_bytes as f64) * 100.0
                        } else {
                            0.0
                        };

                        ui.label(
                            RichText::new(format!(
                                "Done: {} resized",
                                summary.completed
                            ))
                            .strong()
                            .color(pal.success),
                        );
                        if summary.skipped > 0 {
                            ui.label(
                                RichText::new(format!("• {} skipped", summary.skipped))
                                    .color(pal.warning),
                            );
                        }
                        if summary.failed > 0 {
                            ui.label(
                                RichText::new(format!("• {} failed", summary.failed))
                                    .color(pal.danger),
                            );
                        }
                        ui.label(
                            RichText::new(format!(
                                "• {} → {} ({:+.1}%) in {} ms",
                                format_bytes(summary.total_input_bytes),
                                format_bytes(summary.total_output_bytes),
                                -saved_pct,
                                summary.elapsed_ms
                            ))
                            .color(pal.text_muted),
                        );

                        if let Some(out_dir) = summary.last_output_dir.clone() {
                            ui.add_space(6.0);
                            if ui.button("Open Output Folder").clicked() {
                                open_in_explorer(&out_dir);
                            }
                        }
                    } else if let Some(msg) = &self.toast_message {
                        ui.label(RichText::new(msg).color(pal.text_muted));
                    } else {
                        let total_bytes: u64 = self.items.iter().map(|i| i.file_size).sum();
                        ui.label(
                            RichText::new(format!(
                                "{} image{} queued • {}",
                                self.items.len(),
                                if self.items.len() == 1 { "" } else { "s" },
                                format_bytes(total_bytes)
                            ))
                            .color(pal.text_muted),
                        );
                    }

                    // Right: Primary Fluent Accent CTA button
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let can_run = !self.items.is_empty() && !self.is_processing;
                        let label = if self.is_processing {
                            "Resizing...".to_string()
                        } else if self.items.is_empty() {
                            "Resize Images".to_string()
                        } else {
                            format!(
                                "Resize {} Image{}",
                                self.items.len(),
                                if self.items.len() == 1 { "" } else { "s" }
                            )
                        };

                        let btn = egui::Button::new(
                            RichText::new(label)
                                .size(14.5)
                                .strong()
                                .color(if can_run { pal.accent_text } else { pal.text_muted }),
                        )
                        .fill(if can_run { pal.accent } else { pal.bg_elevated })
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(170.0, 36.0));

                        if ui.add_enabled(can_run, btn).clicked() {
                            self.start_batch();
                        }
                    });
                });
            });
    }

    fn render_inspector_panel(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::SidePanel::right("settings_inspector")
            .resizable(true)
            .default_width(370.0)
            .min_width(330.0)
            .max_width(470.0)
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_canvas)
                    .inner_margin(egui::Margin::same(14.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_enabled_ui(!self.is_processing, |ui| {
                            self.render_resize_card(ui, pal);
                            ui.add_space(12.0);
                            self.render_adjustments_card(ui, pal);
                            ui.add_space(12.0);
                            self.render_output_card(ui, pal);
                        });
                    });
            });
    }

    fn render_resize_card(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        card_frame(pal).show(ui, |ui| {
            ui.label(
                RichText::new("Resize & Quality")
                    .size(15.0)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Mode").color(pal.text_muted));
                egui::ComboBox::from_id_salt("resize_mode_combo")
                    .width(210.0)
                    .selected_text(self.settings.mode.label())
                    .show_ui(ui, |ui| {
                        for mode in ResizeMode::ALL {
                            if ui
                                .selectable_value(&mut self.settings.mode, mode, mode.label())
                                .changed()
                            {
                                self.selected_preset_name = "Custom".into();
                            }
                        }
                    });
            });

            ui.label(
                RichText::new(self.settings.mode.description())
                    .size(11.5)
                    .color(pal.text_muted),
            );
            ui.add_space(6.0);

            match self.settings.mode {
                ResizeMode::LongestSide => {
                    ui.horizontal(|ui| {
                        ui.label("Max edge (px):");
                        if ui
                            .add(
                                egui::DragValue::new(&mut self.settings.longest_side)
                                    .range(16..=20000)
                                    .speed(10),
                            )
                            .changed()
                        {
                            self.selected_preset_name = "Custom".into();
                        }
                    });
                }
                ResizeMode::ExactWidth => {
                    ui.horizontal(|ui| {
                        ui.label("Width (px):");
                        if ui
                            .add(
                                egui::DragValue::new(&mut self.settings.width)
                                    .range(16..=20000)
                                    .speed(10),
                            )
                            .changed()
                        {
                            self.selected_preset_name = "Custom".into();
                        }
                    });
                }
                ResizeMode::ExactHeight => {
                    ui.horizontal(|ui| {
                        ui.label("Height (px):");
                        if ui
                            .add(
                                egui::DragValue::new(&mut self.settings.height)
                                    .range(16..=20000)
                                    .speed(10),
                            )
                            .changed()
                        {
                            self.selected_preset_name = "Custom".into();
                        }
                    });
                }
                ResizeMode::FitBox | ResizeMode::FillCrop | ResizeMode::Stretch => {
                    ui.horizontal(|ui| {
                        ui.label("W:");
                        if ui
                            .add(
                                egui::DragValue::new(&mut self.settings.width)
                                    .range(16..=20000)
                                    .speed(10)
                                    .suffix(" px"),
                            )
                            .changed()
                        {
                            self.selected_preset_name = "Custom".into();
                        }
                        ui.label("×  H:");
                        if ui
                            .add(
                                egui::DragValue::new(&mut self.settings.height)
                                    .range(16..=20000)
                                    .speed(10)
                                    .suffix(" px"),
                            )
                            .changed()
                        {
                            self.selected_preset_name = "Custom".into();
                        }
                        if ui.button("Swap").on_hover_text("Swap width and height").clicked() {
                            std::mem::swap(&mut self.settings.width, &mut self.settings.height);
                            self.selected_preset_name = "Custom".into();
                        }
                    });
                }
                ResizeMode::Percentage => {
                    ui.horizontal(|ui| {
                        ui.label("Scale:");
                        if ui
                            .add(
                                egui::Slider::new(&mut self.settings.percentage, 5.0..=300.0)
                                    .suffix("%")
                                    .fixed_decimals(0),
                            )
                            .changed()
                        {
                            self.selected_preset_name = "Custom".into();
                        }
                    });
                }
            }

            ui.add_space(6.0);
            if ui
                .checkbox(
                    &mut self.settings.no_upscale,
                    "Do not enlarge smaller images",
                )
                .changed()
            {
                self.selected_preset_name = "Custom".into();
            }

            if matches!(
                self.settings.mode,
                ResizeMode::FitBox | ResizeMode::FillCrop | ResizeMode::Stretch
            ) {
                if ui
                    .checkbox(
                        &mut self.settings.follow_orientation,
                        "Auto-swap W/H to match portrait/landscape",
                    )
                    .changed()
                {
                    self.selected_preset_name = "Custom".into();
                }
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Filter").color(pal.text_muted));
                egui::ComboBox::from_id_salt("filter_combo")
                    .width(220.0)
                    .selected_text(self.settings.filter.label())
                    .show_ui(ui, |ui| {
                        for filter in FilterChoice::ALL {
                            ui.selectable_value(&mut self.settings.filter, filter, filter.label());
                        }
                    });
            });
        });
    }

    fn render_adjustments_card(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        card_frame(pal).show(ui, |ui| {
            ui.label(
                RichText::new("Quick Adjustments")
                    .size(15.0)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Rotate").color(pal.text_muted));
                egui::ComboBox::from_id_salt("rotation_combo")
                    .width(180.0)
                    .selected_text(self.settings.rotation.label())
                    .show_ui(ui, |ui| {
                        for rot in RotationChoice::ALL {
                            ui.selectable_value(&mut self.settings.rotation, rot, rot.label());
                        }
                    });
            });

            ui.horizontal(|ui| {
                ui.checkbox(&mut self.settings.flip_horizontal, "Flip H");
                ui.checkbox(&mut self.settings.flip_vertical, "Flip V");
                ui.checkbox(&mut self.settings.grayscale, "Grayscale");
            });
        });
    }

    fn render_output_card(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        card_frame(pal).show(ui, |ui| {
            ui.label(
                RichText::new("Output & Format")
                    .size(15.0)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                ui.label(RichText::new("Format").color(pal.text_muted));
                egui::ComboBox::from_id_salt("format_combo")
                    .width(210.0)
                    .selected_text(self.settings.output_format.label())
                    .show_ui(ui, |ui| {
                        for fmt in OutputFormat::ALL {
                            ui.selectable_value(
                                &mut self.settings.output_format,
                                fmt,
                                fmt.label(),
                            );
                        }
                    });
            });

            if matches!(
                self.settings.output_format,
                OutputFormat::Jpeg | OutputFormat::KeepOriginal
            ) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("JPEG Quality").color(pal.text_muted));
                    ui.add(egui::Slider::new(&mut self.settings.jpeg_quality, 10..=100).suffix("%"));
                });
            }

            if matches!(
                self.settings.output_format,
                OutputFormat::Png | OutputFormat::KeepOriginal
            ) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("PNG Level").color(pal.text_muted));
                    egui::ComboBox::from_id_salt("png_comp_combo")
                        .width(190.0)
                        .selected_text(self.settings.png_compression.label())
                        .show_ui(ui, |ui| {
                            for lvl in PngCompression::ALL {
                                ui.selectable_value(
                                    &mut self.settings.png_compression,
                                    lvl,
                                    lvl.label(),
                                );
                            }
                        });
                });
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);

            ui.label(RichText::new("Destination").color(pal.text_muted));
            ui.radio_value(
                &mut self.settings.destination_mode,
                DestinationMode::SubfolderInSource,
                "Subfolder inside each source folder",
            );
            if self.settings.destination_mode == DestinationMode::SubfolderInSource {
                ui.horizontal(|ui| {
                    ui.add_space(20.0);
                    ui.label("Folder:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.settings.subfolder_name)
                            .desired_width(170.0)
                            .hint_text("resized"),
                    );
                });
            }

            ui.radio_value(
                &mut self.settings.destination_mode,
                DestinationMode::CustomFolder,
                "Custom output folder",
            );
            if self.settings.destination_mode == DestinationMode::CustomFolder {
                ui.horizontal(|ui| {
                    ui.add_space(20.0);
                    let display = self
                        .settings
                        .custom_output_dir
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "Not selected...".into());
                    ui.label(
                        RichText::new(truncate_middle(&display, 26))
                            .size(12.0)
                            .color(pal.text_muted),
                    );
                    if ui.button("Browse...").clicked() {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            self.settings.custom_output_dir = Some(dir);
                        }
                    }
                });
            }

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Filename").color(pal.text_muted));
                ui.add(
                    egui::TextEdit::singleline(&mut self.settings.filename_template)
                        .desired_width(205.0)
                        .hint_text("{name}_{w}x{h}"),
                );
            });

            let sample_ext = self.settings.output_format.extension().unwrap_or("jpg");
            let preview_name = format!(
                "{}.{}",
                render_filename(&self.settings.filename_template, "photo", 1920, 1080, 1),
                sample_ext
            );
            ui.label(
                RichText::new(format!(
                    "Preview: {}   (tokens: {{name}}, {{w}}, {{h}}, {{index}})",
                    preview_name
                ))
                .size(11.0)
                .color(pal.text_muted),
            );

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("If exists").color(pal.text_muted));
                egui::ComboBox::from_id_salt("conflict_combo")
                    .width(205.0)
                    .selected_text(self.settings.conflict_policy.label())
                    .show_ui(ui, |ui| {
                        for pol in ConflictPolicy::ALL {
                            ui.selectable_value(
                                &mut self.settings.conflict_policy,
                                pol,
                                pol.label(),
                            );
                        }
                    });
            });
        });
    }

    fn render_queue_workspace(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(pal.bg_canvas)
                    .inner_margin(egui::Margin::same(16.0)),
            )
            .show(ctx, |ui| {
                if self.items.is_empty() {
                    self.render_empty_dropzone(ui, pal);
                } else {
                    self.render_file_queue(ui, pal);
                }
            });
    }

    fn render_empty_dropzone(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        let avail = ui.available_size();
        egui::Frame::none()
            .fill(pal.bg_card)
            .stroke(Stroke::new(1.5, pal.border))
            .rounding(Rounding::same(14.0))
            .show(ui, |ui| {
                ui.set_min_size(avail);
                ui.vertical_centered(|ui| {
                    ui.add_space((avail.y * 0.30).max(40.0));

                    ui.label(
                        RichText::new("Drop images or folders here")
                            .size(22.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Supports JPEG, PNG, WebP, BMP, TIFF, GIF, ICO, TGA, and QOI • 100% offline & multi-threaded",
                        )
                        .size(13.0)
                        .color(pal.text_muted),
                    );
                    ui.add_space(20.0);

                    ui.horizontal(|ui| {
                        let btn_w = 148.0;
                        let total_w = btn_w * 2.0 + 12.0;
                        ui.add_space(((ui.available_width() - total_w) * 0.5).max(0.0));

                        let primary = egui::Button::new(
                            RichText::new("Browse Images")
                                .strong()
                                .color(pal.accent_text),
                        )
                        .fill(pal.accent)
                        .min_size(Vec2::new(btn_w, 36.0));
                        if ui.add(primary).clicked() {
                            if let Some(files) = rfd::FileDialog::new()
                                .add_filter("Images", SUPPORTED_EXTENSIONS)
                                .pick_files()
                            {
                                self.add_paths(&files);
                            }
                        }

                        let secondary = egui::Button::new("Browse Folder")
                            .min_size(Vec2::new(btn_w, 36.0));
                        if ui.add(secondary).clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                self.add_paths(&[folder]);
                            }
                        }
                    });
                });
            });
    }

    fn render_file_queue(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Batch Queue")
                    .size(16.0)
                    .strong()
                    .color(pal.text_primary),
            );
            ui.label(
                RichText::new("(Drop more files or folders anywhere to append)")
                    .size(12.0)
                    .color(pal.text_muted),
            );
        });
        ui.add_space(8.0);

        let mut remove_idx: Option<usize> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (idx, item) in self.items.iter().enumerate() {
                    card_frame(pal)
                        .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                // Thumbnail slot (46x46)
                                if let Some(tex) = self.thumbnails.get(&item.path) {
                                    ui.add(
                                        egui::Image::from_texture(tex)
                                            .fit_to_exact_size(Vec2::splat(46.0))
                                            .rounding(Rounding::same(6.0)),
                                    );
                                } else {
                                    egui::Frame::none()
                                        .fill(pal.bg_elevated)
                                        .rounding(Rounding::same(6.0))
                                        .show(ui, |ui| {
                                            ui.set_min_size(Vec2::splat(46.0));
                                            ui.centered_and_justified(|ui| {
                                                ui.label(
                                                    RichText::new("IMG")
                                                        .size(10.0)
                                                        .color(pal.text_muted),
                                                );
                                            });
                                        });
                                }

                                ui.add_space(8.0);

                                // Filename & live dimension preview
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&item.file_name)
                                            .size(13.5)
                                            .strong()
                                            .color(pal.text_primary),
                                    );

                                    let dims_line = if let Some((ow, oh)) = item.orig_dims {
                                        let (tw, th) =
                                            calculate_target_dimensions(ow, oh, &self.settings);
                                        format!(
                                            "{} × {} px  →  {} × {} px   •   {}",
                                            ow,
                                            oh,
                                            tw,
                                            th,
                                            format_bytes(item.file_size)
                                        )
                                    } else {
                                        format!(
                                            "Dimensions pending   •   {}",
                                            format_bytes(item.file_size)
                                        )
                                    };

                                    ui.label(
                                        RichText::new(dims_line)
                                            .size(12.0)
                                            .color(pal.text_muted),
                                    );
                                });

                                // Right-aligned status pill & remove button
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if !self.is_processing {
                                        if ui
                                            .small_button("×")
                                            .on_hover_text("Remove from queue")
                                            .clicked()
                                        {
                                            remove_idx = Some(idx);
                                        }
                                    }

                                    ui.add_space(6.0);

                                    match &item.status {
                                        ItemStatus::Pending => {
                                            status_pill(ui, "Ready", pal.bg_elevated, pal.text_muted);
                                        }
                                        ItemStatus::Done {
                                            output_bytes,
                                            out_w,
                                            out_h,
                                        } => {
                                            let txt = format!(
                                                "Saved {} ({}×{})",
                                                format_bytes(*output_bytes),
                                                out_w,
                                                out_h
                                            );
                                            status_pill(ui, &txt, pal.bg_elevated, pal.success);
                                        }
                                        ItemStatus::Skipped(reason) => {
                                            status_pill(
                                                ui,
                                                &format!("Skipped: {}", reason),
                                                pal.bg_elevated,
                                                pal.warning,
                                            );
                                        }
                                        ItemStatus::Error(err) => {
                                            status_pill(
                                                ui,
                                                &format!("Error: {}", truncate_middle(err, 28)),
                                                pal.bg_elevated,
                                                pal.danger,
                                            );
                                        }
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);
                }
            });

        if let Some(idx) = remove_idx {
            let removed = self.items.remove(idx);
            self.thumbnails.remove(&removed.path);
            self.thumb_requested.remove(&removed.path);
        }
    }

    fn handle_drag_and_drop(&mut self, ctx: &egui::Context, pal: &Palette) {
        if self.is_processing {
            return;
        }

        let is_hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if is_hovering {
            let screen_rect = ctx.screen_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("drop_overlay"),
            ));
            painter.rect_filled(
                screen_rect,
                0.0,
                Color32::from_rgba_unmultiplied(12, 18, 28, 195),
            );
            painter.rect_stroke(
                screen_rect.shrink(24.0),
                Rounding::same(16.0),
                Stroke::new(2.5, pal.accent),
            );
            painter.text(
                screen_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Drop images or folders to add them to RustResize",
                egui::FontId::proportional(24.0),
                pal.accent,
            );
        }

        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            self.add_paths(&dropped);
        }
    }
}

impl eframe::App for RustResizeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let pal = apply_fluent_theme(ctx, self.dark_mode);
        self.poll_background_channels(ctx);

        self.render_top_bar(ctx, &pal);
        self.render_bottom_bar(ctx, &pal);
        self.render_inspector_panel(ctx, &pal);
        self.render_queue_workspace(ctx, &pal);
        self.handle_drag_and_drop(ctx, &pal);
    }
}

fn status_pill(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::none()
        .fill(bg)
        .rounding(Rounding::same(6.0))
        .inner_margin(egui::Margin::symmetric(8.0, 3.0))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).strong().color(fg));
        });
}

fn truncate_middle(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars || max_chars < 6 {
        return s.to_string();
    }
    let keep = (max_chars - 3) / 2;
    let start: String = chars[..keep].iter().collect();
    let end: String = chars[chars.len() - keep..].iter().collect();
    format!("{}...{}", start, end)
}

fn presets_file_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("RustResize").join("presets.json"))
}

fn load_all_presets() -> Vec<Preset> {
    let mut presets = Preset::built_in_presets();
    if let Some(path) = presets_file_path() {
        if let Ok(raw) = fs::read_to_string(path) {
            if let Ok(custom) = serde_json::from_str::<Vec<Preset>>(&raw) {
                for p in custom {
                    if !presets.iter().any(|existing| existing.name == p.name) {
                        presets.push(p);
                    }
                }
            }
        }
    }
    presets
}

fn save_user_presets(all: &[Preset]) {
    let built_in_names: HashSet<String> = Preset::built_in_presets()
        .into_iter()
        .map(|p| p.name)
        .collect();
    let custom: Vec<&Preset> = all
        .iter()
        .filter(|p| !built_in_names.contains(&p.name))
        .collect();

    if let Some(path) = presets_file_path() {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(&custom) {
            let _ = fs::write(path, json);
        }
    }
}

fn open_in_explorer(dir: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(dir).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(dir).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}
