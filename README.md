# RustResize — Standalone Windows 11 Batch Image Resizer

A clean-room, modern Rust replacement for XnResize designed for Windows 11. Compiles into a **single portable `.exe`** (~6–10 MB, zero external DLLs) compared to 176 files / 127 MB in Qt-based bundles.

## Highlights
- **Single-workspace Windows 11 Fluent UI**: Dark & Light themes, drag-and-drop overlay for files and entire folders, live thumbnail previews, and real-time output dimension previews per image.
- **Multi-threaded Batch Engine (`rayon`)**: Resizes dozens or hundreds of images concurrently across all CPU cores without freezing the UI, with instant cancellation.
- **Full Resize Controls**: Longest Side, Fit Within Box, Fill & Center Crop, Fixed Width, Fixed Height, Exact Stretch, Percentage, *Do not enlarge smaller images*, and *Auto-swap W/H for portrait vs. landscape*.
- **Resampling Filters**: Lanczos3, Catmull-Rom, Bilinear/Triangle, Gaussian, Nearest Neighbor.
- **Quick Adjustments**: 90°/180°/270° rotation, horizontal/vertical flip, grayscale.
- **Pure-Rust Formats**: JPEG (with quality slider + alpha flattening), PNG (compression levels), WebP (lossless), BMP, TIFF, GIF, ICO, TGA, QOI.
- **Smart Output & Presets**: Built-in social & web presets + custom saved presets (`%APPDATA%\RustResize\presets.json`), filename templates (`{name}`, `{w}`, `{h}`, `{index}`), conflict handling, and one-click *Open Output Folder*.

## Build on Windows 11
1. Install Rust via [rustup.rs](https://rustup.rs) (choose the default `x86_64-pc-windows-msvc` toolchain).
2. Extract this folder and double-click **`build-windows.bat`** — or run:
   ```powershell
   cargo build --release
   ```
3. Your standalone executable is created at `dist\RustResize.exe` (or `target\release\RustResize.exe`). It links the Windows CRT statically (`.cargo/config.toml`) and hides the console window in release builds, so you can copy and run `RustResize.exe` anywhere on Windows 11 with no installer or DLLs.
