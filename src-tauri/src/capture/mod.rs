pub mod encoder;
pub mod monitor;
pub mod muxer;
pub mod recorder;
pub mod ring_buffer;
pub mod wasapi;
pub mod wgc;

use crate::capture::monitor::MonitorInfo;
use crate::config::{ScreenshotConfig, ScreenshotFormat, ScreenshotMode};
use chrono::Local;
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ScreenshotResult {
    pub path: Option<String>,
    pub copied_to_clipboard: bool,
}

/// Zero-overhead native Windows chime for save/screenshot/bookmark confirmation.
#[cfg(windows)]
pub fn play_feedback_chime(enabled: bool) {
    if !enabled {
        return;
    }
    #[link(name = "user32")]
    extern "system" {
        fn MessageBeep(u_type: u32) -> i32;
    }
    unsafe {
        let _ = MessageBeep(0); // MB_OK
    }
}

#[cfg(not(windows))]
pub fn play_feedback_chime(_enabled: bool) {}

/// Capture a screenshot of the selected monitor with 3 switchable modes:
/// `SaveAndCopy` (default), `ClipboardOnly` (no file written), `SaveOnly` (no clipboard overwrite).
#[cfg(windows)]
pub fn capture_screenshot(
    output_dir: &str,
    game_name: &str,
    monitor: Option<&MonitorInfo>,
    cfg: &ScreenshotConfig,
) -> Result<ScreenshotResult, String> {
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
    };

    let (left, top, width, height) = unsafe {
        if let Some(m) = monitor {
            (m.left, m.top, m.width as i32, m.height as i32)
        } else {
            (0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN))
        }
    };
    if width <= 0 || height <= 0 {
        return Err("无法获取屏幕分辨率".to_string());
    }

    let bgra = unsafe {
        let hdc_screen = GetDC(None);
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        let hbitmap = CreateCompatibleBitmap(hdc_screen, width, height);
        let old = SelectObject(hdc_mem, hbitmap);

        let blt_ok = BitBlt(
            hdc_mem,
            0,
            0,
            width,
            height,
            hdc_screen,
            left,
            top,
            SRCCOPY,
        )
        .is_ok();

        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = width;
        bi.bmiHeader.biHeight = -height; // top-down
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB.0;

        let mut pixels = vec![0u8; (width as usize) * (height as usize) * 4];
        let lines = GetDIBits(
            hdc_mem,
            hbitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr() as *mut _),
            &mut bi,
            DIB_RGB_COLORS,
        );

        SelectObject(hdc_mem, old);
        let _ = DeleteObject(hbitmap);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(None, hdc_screen);

        if !blt_ok || lines == 0 {
            return Err("GDI 截屏失败".to_string());
        }
        pixels
    };

    let should_save = matches!(
        cfg.mode,
        ScreenshotMode::SaveAndCopy | ScreenshotMode::SaveOnly
    );
    let should_copy = matches!(
        cfg.mode,
        ScreenshotMode::SaveAndCopy | ScreenshotMode::ClipboardOnly
    );

    let copied_to_clipboard = if should_copy {
        copy_bgra_to_clipboard(&bgra, width, height).unwrap_or(false)
    } else {
        false
    };

    let saved_path = if should_save {
        let folder = Path::new(output_dir)
            .join(muxer::sanitize_folder_name(game_name))
            .join("Screenshots");
        fs::create_dir_all(&folder).map_err(|e| format!("创建截图目录失败: {e}"))?;

        let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S-%3f").to_string();
        let ext = match cfg.format {
            ScreenshotFormat::Png => "png",
            ScreenshotFormat::Jpg => "jpg",
        };
        let out_path = folder.join(format!("shot_{stamp}.{ext}"));

        let mut rgba = bgra;
        for px in rgba.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        let img = image::RgbaImage::from_raw(width as u32, height as u32, rgba)
            .ok_or_else(|| "构造截图图像缓冲失败".to_string())?;

        match cfg.format {
            ScreenshotFormat::Png => {
                img.save(&out_path)
                    .map_err(|e| format!("保存 PNG 截图失败: {e}"))?;
            }
            ScreenshotFormat::Jpg => {
                let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
                let file = File::create(&out_path)
                    .map_err(|e| format!("创建 JPG 截图失败: {e}"))?;
                let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
                    BufWriter::new(file),
                    cfg.jpg_quality.clamp(50, 100),
                );
                encoder
                    .encode(
                        rgb.as_raw(),
                        rgb.width(),
                        rgb.height(),
                        image::ExtendedColorType::Rgb8,
                    )
                    .map_err(|e| format!("编码 JPG 截图失败: {e}"))?;
            }
        }
        Some(out_path.to_string_lossy().to_string())
    } else {
        None
    };

    Ok(ScreenshotResult {
        path: saved_path,
        copied_to_clipboard,
    })
}

/// Copy raw top-down BGRA image pixels to the Windows clipboard as CF_DIB (32-bit BI_RGB).
/// Never fails the caller's screenshot save if another app temporarily locks the clipboard.
#[cfg(windows)]
fn copy_bgra_to_clipboard(bgra: &[u8], width: i32, height: i32) -> Result<bool, String> {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::Graphics::Gdi::{BITMAPINFOHEADER, BI_RGB};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    const CF_DIB: u32 = 8;

    let header_size = std::mem::size_of::<BITMAPINFOHEADER>();
    let total_size = header_size + bgra.len();

    unsafe {
        if OpenClipboard(None).is_err() {
            return Ok(false);
        }
        let _ = EmptyClipboard();

        let Ok(hmem): Result<HGLOBAL, _> = GlobalAlloc(GMEM_MOVEABLE, total_size) else {
            let _ = CloseClipboard();
            return Ok(false);
        };
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            let _ = CloseClipboard();
            return Ok(false);
        }

        // Write bottom-up DIB header & rows for universal Windows app paste compatibility.
        let bih = BITMAPINFOHEADER {
            biSize: header_size as u32,
            biWidth: width,
            biHeight: height, // positive = bottom-up
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: bgra.len() as u32,
            ..Default::default()
        };
        std::ptr::copy_nonoverlapping(
            &bih as *const BITMAPINFOHEADER as *const u8,
            ptr,
            header_size,
        );

        let row_bytes = (width as usize) * 4;
        let dst = ptr.add(header_size);
        for y in 0..(height as usize) {
            let src_y = (height as usize - 1) - y;
            std::ptr::copy_nonoverlapping(
                bgra.as_ptr().add(src_y * row_bytes),
                dst.add(y * row_bytes),
                row_bytes,
            );
        }

        let _ = GlobalUnlock(hmem);
        let ok = SetClipboardData(CF_DIB, HANDLE(hmem.0)).is_ok();
        let _ = CloseClipboard();
        Ok(ok)
    }
}

pub fn capture_screenshot_png(output_dir: &str, game_name: &str) -> Result<String, String> {
    let res = capture_screenshot(output_dir, game_name, None, &ScreenshotConfig::default())?;
    res.path.ok_or_else(|| "未保存截图文件".to_string())
}

#[cfg(not(windows))]
pub fn capture_screenshot(
    _output_dir: &str,
    _game_name: &str,
    _monitor: Option<&MonitorInfo>,
    _cfg: &ScreenshotConfig,
) -> Result<ScreenshotResult, String> {
    Err("仅支持 Windows 平台截图".to_string())
}
