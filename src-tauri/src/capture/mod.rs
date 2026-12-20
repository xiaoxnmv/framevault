pub mod encoder;
pub mod monitor;
pub mod muxer;
pub mod recorder;
pub mod ring_buffer;
pub mod wasapi;

use chrono::Local;
use std::fs;
use std::path::Path;

/// Capture a real lossless PNG screenshot of the primary display using Win32 GDI.
/// Falls back cleanly on non-Windows targets.
#[cfg(windows)]
pub fn capture_screenshot_png(output_dir: &str, game_name: &str) -> Result<String, String> {
    use windows::Win32::Graphics::Gdi::{
        BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
        SRCCOPY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
    };

    let folder = Path::new(output_dir)
        .join(muxer::sanitize_folder_name(game_name))
        .join("Screenshots");
    fs::create_dir_all(&folder).map_err(|e| format!("创建截图目录失败: {e}"))?;

    let stamp = Local::now().format("%Y-%m-%d_%H-%M-%S-%3f").to_string();
    let out_path = folder.join(format!("shot_{stamp}.png"));

    unsafe {
        let width = GetSystemMetrics(SM_CXSCREEN);
        let height = GetSystemMetrics(SM_CYSCREEN);
        if width <= 0 || height <= 0 {
            return Err("无法获取屏幕分辨率".to_string());
        }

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
            0,
            0,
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

        let mut bgra = vec![0u8; (width as usize) * (height as usize) * 4];
        let lines = GetDIBits(
            hdc_mem,
            hbitmap,
            0,
            height as u32,
            Some(bgra.as_mut_ptr() as *mut _),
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

        // Convert BGRA -> RGBA for PNG output.
        for px in bgra.chunks_exact_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }

        let img = image::RgbaImage::from_raw(width as u32, height as u32, bgra)
            .ok_or_else(|| "构造截图图像缓冲失败".to_string())?;
        img.save(&out_path)
            .map_err(|e| format!("保存 PNG 截图失败: {e}"))?;
    }

    Ok(out_path.to_string_lossy().to_string())
}

#[cfg(not(windows))]
pub fn capture_screenshot_png(_output_dir: &str, _game_name: &str) -> Result<String, String> {
    Err("仅支持 Windows 平台截图".to_string())
}
