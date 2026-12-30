use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Instant;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::{DynamicImage, GenericImageView, ImageFormat, ImageReader, Rgb, RgbImage};
use rayon::prelude::*;
use walkdir::WalkDir;

use crate::models::{
    calculate_target_dimensions_post_rotation, BatchItem, BatchSummary, ConflictPolicy, DestinationMode,
    ItemStatus, OutputFormat, PngCompression, ResizeMode, ResizeSettings, RotationChoice,
};

pub const SUPPORTED_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff", "gif", "ico", "tga", "qoi", "pnm",
];

pub enum WorkerEvent {
    ItemFinished {
        index: usize,
        status: ItemStatus,
        output_dir: Option<PathBuf>,
    },
    BatchComplete(BatchSummary),
}

pub struct ThumbnailPayload {
    pub path: PathBuf,
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

pub fn is_supported_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn collect_images_from_paths(paths: &[PathBuf]) -> Vec<BatchItem> {
    let mut result = Vec::new();
    for path in paths {
        if path.is_dir() {
            for entry in WalkDir::new(path).into_iter().filter_map(Result::ok) {
                let p = entry.path();
                if p.is_file() && is_supported_image(p) {
                    result.push(inspect_file(p));
                }
            }
        } else if path.is_file() && is_supported_image(path) {
            result.push(inspect_file(path));
        }
    }
    result
}

pub fn inspect_file(path: &Path) -> BatchItem {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unnamed")
        .to_string();
    let file_size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let orig_dims = image::image_dimensions(path).ok();

    BatchItem {
        path: path.to_path_buf(),
        file_name,
        file_size,
        orig_dims,
        status: ItemStatus::Pending,
    }
}

pub fn load_thumbnail(path: &Path, max_dim: u32) -> Option<ThumbnailPayload> {
    let img = ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let thumb = img.thumbnail(max_dim, max_dim);
    let rgba = thumb.to_rgba8();
    let (w, h) = rgba.dimensions();
    Some(ThumbnailPayload {
        path: path.to_path_buf(),
        width: w as usize,
        height: h as usize,
        rgba: rgba.into_raw(),
    })
}

pub fn run_batch_async(
    items: Vec<BatchItem>,
    settings: ResizeSettings,
    cancel_flag: Arc<AtomicBool>,
    tx: Sender<WorkerEvent>,
) {
    std::thread::spawn(move || {
        let started = Instant::now();
        let indexed: Vec<(usize, BatchItem)> = items.into_iter().enumerate().collect();

        let results: Vec<(usize, ItemStatus, u64, Option<PathBuf>)> = indexed
            .into_par_iter()
            .map(|(idx, item)| {
                if cancel_flag.load(Ordering::Relaxed) {
                    let st = ItemStatus::Skipped("Cancelled".into());
                    let _ = tx.send(WorkerEvent::ItemFinished {
                        index: idx,
                        status: st.clone(),
                        output_dir: None,
                    });
                    return (idx, st, item.file_size, None);
                }

                let (status, out_dir) = process_single_image(&item.path, idx, &settings);
                let _ = tx.send(WorkerEvent::ItemFinished {
                    index: idx,
                    status: status.clone(),
                    output_dir: out_dir.clone(),
                });
                (idx, status, item.file_size, out_dir)
            })
            .collect();

        let mut summary = BatchSummary {
            elapsed_ms: started.elapsed().as_millis(),
            ..Default::default()
        };

        for (_, status, in_bytes, out_dir) in results {
            match status {
                ItemStatus::Done { output_bytes, .. } => {
                    summary.completed += 1;
                    summary.total_input_bytes += in_bytes;
                    summary.total_output_bytes += output_bytes;
                    if summary.last_output_dir.is_none() {
                        summary.last_output_dir = out_dir;
                    }
                }
                ItemStatus::Skipped(_) => summary.skipped += 1,
                ItemStatus::Error(_) => summary.failed += 1,
                ItemStatus::Pending => {}
            }
        }

        let _ = tx.send(WorkerEvent::BatchComplete(summary));
    });
}

fn process_single_image(
    src_path: &Path,
    index: usize,
    settings: &ResizeSettings,
) -> (ItemStatus, Option<PathBuf>) {
    let reader = match ImageReader::open(src_path) {
        Ok(r) => r,
        Err(e) => return (ItemStatus::Error(format!("Open failed: {}", e)), None),
    };
    let reader = match reader.with_guessed_format() {
        Ok(r) => r,
        Err(e) => return (ItemStatus::Error(format!("Format detect failed: {}", e)), None),
    };
    let detected_format = reader.format();
    let mut img = match reader.decode() {
        Ok(i) => i,
        Err(e) => return (ItemStatus::Error(format!("Decode failed: {}", e)), None),
    };

    // 1. Optional geometric transforms
    img = match settings.rotation {
        RotationChoice::None => img,
        RotationChoice::Cw90 => img.rotate90(),
        RotationChoice::Cw180 => img.rotate180(),
        RotationChoice::Ccw90 => img.rotate270(),
    };
    if settings.flip_horizontal {
        img = img.fliph();
    }
    if settings.flip_vertical {
        img = img.flipv();
    }
    if settings.grayscale {
        img = img.grayscale();
    }

    // 2. Resize calculation & resampling
    let (src_w, src_h) = img.dimensions();
    let (target_w, target_h) = calculate_target_dimensions_post_rotation(src_w, src_h, settings);
    let filter = settings.filter.to_image_filter();

    let resized = if target_w == src_w && target_h == src_h {
        img
    } else {
        match settings.mode {
            ResizeMode::FillCrop => img.resize_to_fill(target_w, target_h, filter),
            ResizeMode::Stretch => img.resize_exact(target_w, target_h, filter),
            _ => img.resize_exact(target_w, target_h, filter),
        }
    };

    let (final_w, final_h) = resized.dimensions();

    // 3. Resolve output directory & filename
    let out_dir = match resolve_output_dir(src_path, settings) {
        Ok(d) => d,
        Err(e) => return (ItemStatus::Error(e), None),
    };

    let (out_format, ext) = resolve_output_format(src_path, detected_format, settings.output_format);
    let stem = src_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");

    let rendered_name = render_filename(&settings.filename_template, stem, final_w, final_h, index + 1);
    let base_dest = out_dir.join(format!("{}.{}", rendered_name, ext));

    let dest_path = match resolve_conflict(&base_dest, settings.conflict_policy) {
        Some(p) => p,
        None => return (ItemStatus::Skipped("File exists".into()), Some(out_dir)),
    };

    // 4. Encode and write file
    if let Err(e) = save_encoded(&resized, &dest_path, out_format, settings) {
        return (ItemStatus::Error(format!("Save failed: {}", e)), Some(out_dir));
    }

    let output_bytes = fs::metadata(&dest_path).map(|m| m.len()).unwrap_or(0);
    (
        ItemStatus::Done {
            output_bytes,
            out_w: final_w,
            out_h: final_h,
        },
        Some(out_dir),
    )
}

fn resolve_output_dir(src_path: &Path, settings: &ResizeSettings) -> Result<PathBuf, String> {
    let dir = match settings.destination_mode {
        DestinationMode::SubfolderInSource => {
            let parent = src_path
                .parent()
                .ok_or_else(|| "Cannot determine source parent directory".to_string())?;
            let sub = settings.subfolder_name.trim();
            if sub.is_empty() {
                parent.to_path_buf()
            } else {
                parent.join(sub)
            }
        }
        DestinationMode::CustomFolder => settings
            .custom_output_dir
            .clone()
            .ok_or_else(|| "Please choose a custom output folder".to_string())?,
    };

    fs::create_dir_all(&dir).map_err(|e| format!("Cannot create output folder: {}", e))?;
    Ok(dir)
}

fn resolve_output_format(
    src_path: &Path,
    detected: Option<ImageFormat>,
    requested: OutputFormat,
) -> (ImageFormat, String) {
    match requested {
        OutputFormat::Jpeg => (ImageFormat::Jpeg, "jpg".into()),
        OutputFormat::Png => (ImageFormat::Png, "png".into()),
        OutputFormat::WebP => (ImageFormat::WebP, "webp".into()),
        OutputFormat::Bmp => (ImageFormat::Bmp, "bmp".into()),
        OutputFormat::Tiff => (ImageFormat::Tiff, "tif".into()),
        OutputFormat::Gif => (ImageFormat::Gif, "gif".into()),
        OutputFormat::Ico => (ImageFormat::Ico, "ico".into()),
        OutputFormat::KeepOriginal => {
            let fmt = detected
                .or_else(|| ImageFormat::from_path(src_path).ok())
                .unwrap_or(ImageFormat::Png);
            let ext = match fmt {
                ImageFormat::Jpeg => "jpg",
                ImageFormat::Png => "png",
                ImageFormat::WebP => "webp",
                ImageFormat::Bmp => "bmp",
                ImageFormat::Tiff => "tif",
                ImageFormat::Gif => "gif",
                ImageFormat::Ico => "ico",
                ImageFormat::Tga => "tga",
                ImageFormat::Qoi => "qoi",
                _ => "png",
            };
            (fmt, ext.into())
        }
    }
}

pub fn render_filename(template: &str, stem: &str, w: u32, h: u32, index: usize) -> String {
    let raw = if template.trim().is_empty() {
        "{name}".to_string()
    } else {
        template
            .replace("{name}", stem)
            .replace("{w}", &w.to_string())
            .replace("{h}", &h.to_string())
            .replace("{index}", &format!("{:03}", index))
    };

    // Strip characters illegal in Windows filenames
    raw.chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect()
}

fn resolve_conflict(path: &Path, policy: ConflictPolicy) -> Option<PathBuf> {
    if !path.exists() {
        return Some(path.to_path_buf());
    }
    match policy {
        ConflictPolicy::Overwrite => Some(path.to_path_buf()),
        ConflictPolicy::Skip => None,
        ConflictPolicy::AutoRename => {
            let parent = path.parent().unwrap_or_else(|| Path::new("."));
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("png");
            for n in 1..10_000 {
                let candidate = parent.join(format!("{}_{}.{}", stem, n, ext));
                if !candidate.exists() {
                    return Some(candidate);
                }
            }
            Some(path.to_path_buf())
        }
    }
}

fn save_encoded(
    img: &DynamicImage,
    dest_path: &Path,
    format: ImageFormat,
    settings: &ResizeSettings,
) -> Result<(), String> {
    match format {
        ImageFormat::Jpeg => {
            let rgb = flatten_alpha_white(img);
            let file = File::create(dest_path).map_err(|e| e.to_string())?;
            let mut writer = BufWriter::new(file);
            let encoder = JpegEncoder::new_with_quality(&mut writer, settings.jpeg_quality);
            DynamicImage::ImageRgb8(rgb)
                .write_with_encoder(encoder)
                .map_err(|e| e.to_string())
        }
        ImageFormat::Png => {
            let file = File::create(dest_path).map_err(|e| e.to_string())?;
            let writer = BufWriter::new(file);
            let comp = match settings.png_compression {
                PngCompression::Fast => CompressionType::Fast,
                PngCompression::Balanced => CompressionType::Default,
                PngCompression::Best => CompressionType::Best,
            };
            let encoder = PngEncoder::new_with_quality(writer, comp, PngFilterType::Adaptive);
            img.write_with_encoder(encoder).map_err(|e| e.to_string())
        }
        ImageFormat::Bmp => {
            let rgb = flatten_alpha_white(img);
            DynamicImage::ImageRgb8(rgb)
                .save_with_format(dest_path, ImageFormat::Bmp)
                .map_err(|e| e.to_string())
        }
        _ => img
            .save_with_format(dest_path, format)
            .map_err(|e| e.to_string()),
    }
}

/// Composites semi-transparent pixels over a crisp white background for formats without alpha.
fn flatten_alpha_white(img: &DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut out = RgbImage::new(w, h);
    for (x, y, px) in rgba.enumerate_pixels() {
        let a = px[3] as f32 / 255.0;
        let inv = 1.0 - a;
        let r = (px[0] as f32 * a + 255.0 * inv).round() as u8;
        let g = (px[1] as f32 * a + 255.0 * inv).round() as u8;
        let b = (px[2] as f32 * a + 255.0 * inv).round() as u8;
        out.put_pixel(x, y, Rgb([r, g, b]));
    }
    out
}
