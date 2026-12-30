use std::path::PathBuf;
use image::imageops::FilterType;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResizeMode {
    LongestSide,
    FitBox,
    FillCrop,
    ExactWidth,
    ExactHeight,
    Stretch,
    Percentage,
}

impl ResizeMode {
    pub const ALL: [ResizeMode; 7] = [
        ResizeMode::LongestSide,
        ResizeMode::FitBox,
        ResizeMode::FillCrop,
        ResizeMode::ExactWidth,
        ResizeMode::ExactHeight,
        ResizeMode::Stretch,
        ResizeMode::Percentage,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ResizeMode::LongestSide => "Longest Side",
            ResizeMode::FitBox => "Fit Within Box",
            ResizeMode::FillCrop => "Fill & Center Crop",
            ResizeMode::ExactWidth => "Fixed Width",
            ResizeMode::ExactHeight => "Fixed Height",
            ResizeMode::Stretch => "Exact Stretch",
            ResizeMode::Percentage => "Percentage (%)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ResizeMode::LongestSide => "Scales the longest edge to the target size, keeping proportions.",
            ResizeMode::FitBox => "Fits the image inside Width × Height without cropping or distortion.",
            ResizeMode::FillCrop => "Fills Width × Height completely and center-crops any overflow.",
            ResizeMode::ExactWidth => "Sets exact width and calculates height automatically.",
            ResizeMode::ExactHeight => "Sets exact height and calculates width automatically.",
            ResizeMode::Stretch => "Forces exact Width × Height (ignores aspect ratio).",
            ResizeMode::Percentage => "Scales both width and height by a percentage.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterChoice {
    Lanczos3,
    CatmullRom,
    Triangle,
    Gaussian,
    Nearest,
}

impl FilterChoice {
    pub const ALL: [FilterChoice; 5] = [
        FilterChoice::Lanczos3,
        FilterChoice::CatmullRom,
        FilterChoice::Triangle,
        FilterChoice::Gaussian,
        FilterChoice::Nearest,
    ];

    pub fn label(self) -> &'static str {
        match self {
            FilterChoice::Lanczos3 => "Lanczos3 (Sharpest — Best)",
            FilterChoice::CatmullRom => "Catmull-Rom (Balanced)",
            FilterChoice::Triangle => "Bilinear / Triangle (Fast)",
            FilterChoice::Gaussian => "Gaussian (Smooth)",
            FilterChoice::Nearest => "Nearest Neighbor (Pixel Art)",
        }
    }

    pub fn to_image_filter(self) -> FilterType {
        match self {
            FilterChoice::Lanczos3 => FilterType::Lanczos3,
            FilterChoice::CatmullRom => FilterType::CatmullRom,
            FilterChoice::Triangle => FilterType::Triangle,
            FilterChoice::Gaussian => FilterType::Gaussian,
            FilterChoice::Nearest => FilterType::Nearest,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputFormat {
    KeepOriginal,
    Jpeg,
    Png,
    WebP,
    Bmp,
    Tiff,
    Gif,
    Ico,
}

impl OutputFormat {
    pub const ALL: [OutputFormat; 8] = [
        OutputFormat::KeepOriginal,
        OutputFormat::Jpeg,
        OutputFormat::Png,
        OutputFormat::WebP,
        OutputFormat::Bmp,
        OutputFormat::Tiff,
        OutputFormat::Gif,
        OutputFormat::Ico,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OutputFormat::KeepOriginal => "Keep Original Format",
            OutputFormat::Jpeg => "JPEG (.jpg)",
            OutputFormat::Png => "PNG (.png)",
            OutputFormat::WebP => "WebP Lossless (.webp)",
            OutputFormat::Bmp => "BMP (.bmp)",
            OutputFormat::Tiff => "TIFF (.tif)",
            OutputFormat::Gif => "GIF (.gif)",
            OutputFormat::Ico => "Windows Icon (.ico)",
        }
    }

    pub fn extension(self) -> Option<&'static str> {
        match self {
            OutputFormat::KeepOriginal => None,
            OutputFormat::Jpeg => Some("jpg"),
            OutputFormat::Png => Some("png"),
            OutputFormat::WebP => Some("webp"),
            OutputFormat::Bmp => Some("bmp"),
            OutputFormat::Tiff => Some("tif"),
            OutputFormat::Gif => Some("gif"),
            OutputFormat::Ico => Some("ico"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PngCompression {
    Fast,
    Balanced,
    Best,
}

impl PngCompression {
    pub const ALL: [PngCompression; 3] = [
        PngCompression::Fast,
        PngCompression::Balanced,
        PngCompression::Best,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PngCompression::Fast => "Fast (Larger file)",
            PngCompression::Balanced => "Balanced",
            PngCompression::Best => "Best (Smallest file)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictPolicy {
    AutoRename,
    Skip,
    Overwrite,
}

impl ConflictPolicy {
    pub const ALL: [ConflictPolicy; 3] = [
        ConflictPolicy::AutoRename,
        ConflictPolicy::Skip,
        ConflictPolicy::Overwrite,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ConflictPolicy::AutoRename => "Auto-rename (_1, _2)",
            ConflictPolicy::Skip => "Skip existing file",
            ConflictPolicy::Overwrite => "Overwrite existing",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RotationChoice {
    None,
    Cw90,
    Cw180,
    Ccw90,
}

impl RotationChoice {
    pub const ALL: [RotationChoice; 4] = [
        RotationChoice::None,
        RotationChoice::Cw90,
        RotationChoice::Cw180,
        RotationChoice::Ccw90,
    ];

    pub fn label(self) -> &'static str {
        match self {
            RotationChoice::None => "No rotation",
            RotationChoice::Cw90 => "Rotate 90° CW",
            RotationChoice::Cw180 => "Rotate 180°",
            RotationChoice::Ccw90 => "Rotate 90° CCW",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DestinationMode {
    SubfolderInSource,
    CustomFolder,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResizeSettings {
    pub mode: ResizeMode,
    pub width: u32,
    pub height: u32,
    pub longest_side: u32,
    pub percentage: f32,
    pub no_upscale: bool,
    pub follow_orientation: bool,
    pub filter: FilterChoice,

    pub rotation: RotationChoice,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
    pub grayscale: bool,

    pub output_format: OutputFormat,
    pub jpeg_quality: u8,
    pub png_compression: PngCompression,
    pub destination_mode: DestinationMode,
    pub subfolder_name: String,
    pub custom_output_dir: Option<PathBuf>,
    pub filename_template: String,
    pub conflict_policy: ConflictPolicy,
}

impl Default for ResizeSettings {
    fn default() -> Self {
        Self {
            mode: ResizeMode::LongestSide,
            width: 1920,
            height: 1080,
            longest_side: 1920,
            percentage: 50.0,
            no_upscale: true,
            follow_orientation: true,
            filter: FilterChoice::Lanczos3,

            rotation: RotationChoice::None,
            flip_horizontal: false,
            flip_vertical: false,
            grayscale: false,

            output_format: OutputFormat::KeepOriginal,
            jpeg_quality: 88,
            png_compression: PngCompression::Balanced,
            destination_mode: DestinationMode::SubfolderInSource,
            subfolder_name: "resized".to_string(),
            custom_output_dir: None,
            filename_template: "{name}".to_string(),
            conflict_policy: ConflictPolicy::AutoRename,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub settings: ResizeSettings,
}

impl Preset {
    pub fn built_in_presets() -> Vec<Preset> {
        let base = ResizeSettings::default();
        vec![
            Preset {
                name: "Full HD — Longest Side (1920 px)".into(),
                settings: ResizeSettings {
                    mode: ResizeMode::LongestSide,
                    longest_side: 1920,
                    output_format: OutputFormat::Jpeg,
                    jpeg_quality: 88,
                    ..base.clone()
                },
            },
            Preset {
                name: "4K UHD — Longest Side (3840 px)".into(),
                settings: ResizeSettings {
                    mode: ResizeMode::LongestSide,
                    longest_side: 3840,
                    ..base.clone()
                },
            },
            Preset {
                name: "Instagram Portrait 4:5 (1080 × 1350)".into(),
                settings: ResizeSettings {
                    mode: ResizeMode::FillCrop,
                    width: 1080,
                    height: 1350,
                    follow_orientation: false,
                    no_upscale: false,
                    output_format: OutputFormat::Jpeg,
                    jpeg_quality: 90,
                    ..base.clone()
                },
            },
            Preset {
                name: "Instagram Square (1080 × 1080)".into(),
                settings: ResizeSettings {
                    mode: ResizeMode::FillCrop,
                    width: 1080,
                    height: 1080,
                    follow_orientation: false,
                    no_upscale: false,
                    output_format: OutputFormat::Jpeg,
                    jpeg_quality: 90,
                    ..base.clone()
                },
            },
            Preset {
                name: "Stories / Reels 9:16 (1080 × 1920)".into(),
                settings: ResizeSettings {
                    mode: ResizeMode::FillCrop,
                    width: 1080,
                    height: 1920,
                    follow_orientation: false,
                    no_upscale: false,
                    output_format: OutputFormat::Jpeg,
                    jpeg_quality: 90,
                    ..base.clone()
                },
            },
            Preset {
                name: "Web / Blog Optimized (1200 px WebP)".into(),
                settings: ResizeSettings {
                    mode: ResizeMode::LongestSide,
                    longest_side: 1200,
                    output_format: OutputFormat::WebP,
                    ..base.clone()
                },
            },
            Preset {
                name: "Half Size (50%)".into(),
                settings: ResizeSettings {
                    mode: ResizeMode::Percentage,
                    percentage: 50.0,
                    ..base
                },
            },
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemStatus {
    Pending,
    Done { output_bytes: u64, out_w: u32, out_h: u32 },
    Skipped(String),
    Error(String),
}

#[derive(Debug, Clone)]
pub struct BatchItem {
    pub path: PathBuf,
    pub file_name: String,
    pub file_size: u64,
    pub orig_dims: Option<(u32, u32)>,
    pub status: ItemStatus,
}

#[derive(Debug, Clone, Default)]
pub struct BatchSummary {
    pub completed: usize,
    pub skipped: usize,
    pub failed: usize,
    pub total_input_bytes: u64,
    pub total_output_bytes: u64,
    pub elapsed_ms: u128,
    pub last_output_dir: Option<PathBuf>,
}

/// Computes expected output dimensions (width, height) from original pre-rotation dimensions.
pub fn calculate_target_dimensions(orig_w: u32, orig_h: u32, s: &ResizeSettings) -> (u32, u32) {
    if orig_w == 0 || orig_h == 0 {
        return (1, 1);
    }
    let (rot_w, rot_h) = match s.rotation {
        RotationChoice::Cw90 | RotationChoice::Ccw90 => (orig_h, orig_w),
        RotationChoice::None | RotationChoice::Cw180 => (orig_w, orig_h),
    };
    calculate_target_dimensions_post_rotation(rot_w, rot_h, s)
}

/// Computes output dimensions from dimensions that have already been rotated.
pub fn calculate_target_dimensions_post_rotation(
    src_w: u32,
    src_h: u32,
    s: &ResizeSettings,
) -> (u32, u32) {
    if src_w == 0 || src_h == 0 {
        return (1, 1);
    }

    let (mut req_w, mut req_h) = (s.width.max(1), s.height.max(1));
    if s.follow_orientation
        && matches!(s.mode, ResizeMode::FitBox | ResizeMode::FillCrop | ResizeMode::Stretch)
    {
        let src_is_portrait = src_h > src_w;
        let req_is_portrait = req_h > req_w;
        if src_is_portrait != req_is_portrait {
            std::mem::swap(&mut req_w, &mut req_h);
        }
    }

    let (mut out_w, mut out_h) = match s.mode {
        ResizeMode::LongestSide => {
            let max_edge = s.longest_side.max(1);
            let current_max = src_w.max(src_h);
            if s.no_upscale && current_max <= max_edge {
                (src_w, src_h)
            } else {
                let scale = max_edge as f64 / current_max as f64;
                (
                    ((src_w as f64 * scale).round() as u32).max(1),
                    ((src_h as f64 * scale).round() as u32).max(1),
                )
            }
        }
        ResizeMode::FitBox => {
            let scale_w = req_w as f64 / src_w as f64;
            let scale_h = req_h as f64 / src_h as f64;
            let mut scale = scale_w.min(scale_h);
            if s.no_upscale {
                scale = scale.min(1.0);
            }
            (
                ((src_w as f64 * scale).round() as u32).max(1),
                ((src_h as f64 * scale).round() as u32).max(1),
            )
        }
        ResizeMode::FillCrop => {
            if s.no_upscale && (src_w < req_w || src_h < req_h) {
                let scale = (src_w as f64 / req_w as f64).min(src_h as f64 / req_h as f64);
                (
                    ((req_w as f64 * scale).round() as u32).max(1),
                    ((req_h as f64 * scale).round() as u32).max(1),
                )
            } else {
                (req_w, req_h)
            }
        }
        ResizeMode::ExactWidth => {
            let target_w = if s.no_upscale { req_w.min(src_w) } else { req_w };
            let scale = target_w as f64 / src_w as f64;
            (target_w.max(1), ((src_h as f64 * scale).round() as u32).max(1))
        }
        ResizeMode::ExactHeight => {
            let target_h = if s.no_upscale { req_h.min(src_h) } else { req_h };
            let scale = target_h as f64 / src_h as f64;
            (((src_w as f64 * scale).round() as u32).max(1), target_h.max(1))
        }
        ResizeMode::Stretch => {
            if s.no_upscale {
                (req_w.min(src_w).max(1), req_h.min(src_h).max(1))
            } else {
                (req_w, req_h)
            }
        }
        ResizeMode::Percentage => {
            let mut pct = s.percentage.clamp(1.0, 1000.0) as f64 / 100.0;
            if s.no_upscale {
                pct = pct.min(1.0);
            }
            (
                ((src_w as f64 * pct).round() as u32).max(1),
                ((src_h as f64 * pct).round() as u32).max(1),
            )
        }
    };

    // Windows .ico files support a maximum of 256x256
    if s.output_format == OutputFormat::Ico && (out_w > 256 || out_h > 256) {
        let scale = 256.0 / out_w.max(out_h) as f64;
        out_w = ((out_w as f64 * scale).round() as u32).max(1);
        out_h = ((out_h as f64 * scale).round() as u32).max(1);
    }

    (out_w, out_h)
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{} B", bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longest_side_respects_no_upscale() {
        let s = ResizeSettings {
            mode: ResizeMode::LongestSide,
            longest_side: 1920,
            no_upscale: true,
            ..Default::default()
        };
        assert_eq!(calculate_target_dimensions(800, 600, &s), (800, 600));
        assert_eq!(calculate_target_dimensions(4000, 3000, &s), (1920, 1440));
    }

    #[test]
    fn orientation_swap_works_for_fit_box() {
        let s = ResizeSettings {
            mode: ResizeMode::FitBox,
            width: 1920,
            height: 1080,
            follow_orientation: true,
            no_upscale: true,
            ..Default::default()
        };
        assert_eq!(calculate_target_dimensions(2000, 4000, &s), (960, 1920));
    }
}
