//! Native Windows Graphics Capture (WGC) window feeder into FFmpeg rawvideo stdin.
//! Captures a specific HWND directly from DWM composition, so overlapping windows
//! (like the FrameVault UI or desktop) are never recorded and DX12/EAC games work.

#[cfg(windows)]
mod imp {
    use std::io::Write;
    use std::process::ChildStdin;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};
    use std::time::{Duration, Instant};
    use windows::core::{Interface, Result as WinResult};
    use windows::Graphics::Capture::{
        Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
    };
    use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
    use windows::Graphics::DirectX::DirectXPixelFormat;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
    use windows::Win32::Graphics::Direct3D11::{
        D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_BOX,
        D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
        D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
    };
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::Graphics::Dxgi::IDXGIDevice;
    use windows::Win32::System::WinRT::Direct3D11::{
        CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
    };
    use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
    use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

    pub struct WgcSessionPrep {
        item: GraphicsCaptureItem,
        d3d_device: ID3D11Device,
        d3d_ctx: ID3D11DeviceContext,
        winrt_device: IDirect3DDevice,
        pub width: u32,
        pub height: u32,
    }

    pub struct WgcCaptureHandle {
        stop: Arc<AtomicBool>,
        join: Option<JoinHandle<()>>,
    }

    /// Prepare a WGC capture item for `hwnd` and return its exact pixel dimensions
    /// before spawning FFmpeg.
    pub fn prepare_window_capture(hwnd: isize) -> Result<WgcSessionPrep, String> {
        if hwnd == 0 {
            return Err("无效的窗口句柄".to_string());
        }
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }

        let mut d3d_device: Option<ID3D11Device> = None;
        let mut d3d_ctx: Option<ID3D11DeviceContext> = None;
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                Some(&mut d3d_ctx),
            )
            .map_err(|e| format!("创建 D3D11 设备失败: {e}"))?;
        }
        let d3d_device = d3d_device.ok_or_else(|| "D3D11 设备为空".to_string())?;
        let d3d_ctx = d3d_ctx.ok_or_else(|| "D3D11 上下文为空".to_string())?;

        let dxgi_device: IDXGIDevice = d3d_device
            .cast()
            .map_err(|e| format!("获取 DXGI 设备失败: {e}"))?;
        let inspectable = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi_device) }
            .map_err(|e| format!("创建 WinRT D3D 设备失败: {e}"))?;
        let winrt_device: IDirect3DDevice = inspectable
            .cast()
            .map_err(|e| format!("转换 IDirect3DDevice 失败: {e}"))?;

        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
            .map_err(|e| format!("获取 WGC Interop 工厂失败: {e}"))?;
        let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(HWND(hwnd as *mut _)) }
            .map_err(|e| format!("WGC 绑定窗口失败: {e}"))?;

        let size = item
            .Size()
            .map_err(|e| format!("读取窗口尺寸失败: {e}"))?;
        if size.Width <= 1 || size.Height <= 1 {
            return Err("目标窗口当前已最小化或尺寸无效".to_string());
        }

        Ok(WgcSessionPrep {
            item,
            d3d_device,
            d3d_ctx,
            winrt_device,
            width: size.Width as u32,
            height: size.Height as u32,
        })
    }

    impl WgcSessionPrep {
        pub fn start(
            self,
            fps: u32,
            draw_mouse: bool,
            mut ffmpeg_stdin: ChildStdin,
        ) -> Result<WgcCaptureHandle, String> {
            let src_w = self.width;
            let src_h = self.height;
            let size = windows::Graphics::SizeInt32 {
                Width: src_w as i32,
                Height: src_h as i32,
            };

            let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
                &self.winrt_device,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                size,
            )
            .map_err(|e| format!("创建 WGC 帧池失败: {e}"))?;

            let session: GraphicsCaptureSession = pool
                .CreateCaptureSession(&self.item)
                .map_err(|e| format!("创建 WGC 会话失败: {e}"))?;
            let _ = session.SetIsCursorCaptureEnabled(draw_mouse);
            let _ = session.SetIsBorderRequired(false);

            let staging_desc = D3D11_TEXTURE2D_DESC {
                Width: src_w,
                Height: src_h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut staging: Option<ID3D11Texture2D> = None;
            unsafe {
                self.d3d_device
                    .CreateTexture2D(&staging_desc, None, Some(&mut staging))
                    .map_err(|e| format!("创建 Staging 纹理失败: {e}"))?;
            }
            let staging = staging.ok_or_else(|| "Staging 纹理为空".to_string())?;

            session
                .StartCapture()
                .map_err(|e| format!("启动 WGC 捕获失败: {e}"))?;

            let stop = Arc::new(AtomicBool::new(false));
            let stop_flag = Arc::clone(&stop);
            let d3d_ctx = self.d3d_ctx;
            let _d3d_device = self.d3d_device;
            let _item = self.item;

            let (ready, first_frame) = std::sync::mpsc::channel();
            let join = thread::Builder::new()
                .name("wgc-pump".into())
                .spawn(move || {
                    unsafe {
                        let _ = RoInitialize(RO_INIT_MULTITHREADED);
                    }
                    let frame_interval =
                        Duration::from_nanos(1_000_000_000u64 / (fps.clamp(15, 120) as u64));
                    let row_bytes = (src_w * 4) as usize;
                    let mut frame_buf = vec![0u8; row_bytes * (src_h as usize)];
                    let mut has_frame = false;


                    // Wait briefly (up to 1.5s) for the very first frame from DWM.
                    let wait_start = Instant::now();
                    while !stop_flag.load(Ordering::Relaxed) && !has_frame {
                        if let Ok(frame) = pool.TryGetNextFrame() {
                            if copy_frame_to_buf(&d3d_ctx, &staging, &frame, src_w, src_h, &mut frame_buf).is_ok() {
                                has_frame = true;
                                break;
                            }
                        }
                        if wait_start.elapsed() > Duration::from_millis(1500) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(5));
                    }

                    if !has_frame || ready.send(()).is_err() {
                        let _ = session.Close();
                        let _ = pool.Close();
                        return;
                    }
                    let mut next_tick = Instant::now();
                    while !stop_flag.load(Ordering::Relaxed) {
                        // Drain queued frames to always encode the newest frame.
                        for _ in 0..2 {
                            let Ok(frame) = pool.TryGetNextFrame() else { break };
                            if copy_frame_to_buf(&d3d_ctx, &staging, &frame, src_w, src_h, &mut frame_buf).is_ok() {
                                has_frame = true;
                            }
                        }

                        if has_frame && ffmpeg_stdin.write_all(&frame_buf).is_err() {
                            break;
                        }

                        next_tick += frame_interval;
                        let now = Instant::now();
                        if next_tick > now {
                            thread::sleep(next_tick - now);
                        } else if now - next_tick > frame_interval * 4 {
                            next_tick = now;
                        }
                    }

                    drop(ffmpeg_stdin);
                    let _ = session.Close();
                    let _ = pool.Close();
                })
                .map_err(|e| format!("启动 WGC 线程失败: {e}"))?;

            if first_frame.recv_timeout(Duration::from_secs(3)).is_err() {
                stop.store(true, Ordering::Relaxed);
                return Err("窗口没有返回画面，请恢复游戏窗口后重试".into());
            }
            Ok(WgcCaptureHandle {
                stop,
                join: Some(join),
            })
        }
    }

    fn copy_frame_to_buf(
        ctx: &ID3D11DeviceContext,
        staging: &ID3D11Texture2D,
        frame: &windows::Graphics::Capture::Direct3D11CaptureFrame,
        src_w: u32,
        src_h: u32,
        out: &mut [u8],
    ) -> WinResult<()> {
        let surface = frame.Surface()?;
        let access: IDirect3DDxgiInterfaceAccess = surface.cast()?;
        let tex: ID3D11Texture2D = unsafe { access.GetInterface()? };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe { tex.GetDesc(&mut desc) };

        if desc.Width == src_w && desc.Height == src_h {
            unsafe { ctx.CopyResource(staging, &tex) };
        } else {
            let cw = desc.Width.min(src_w);
            let ch = desc.Height.min(src_h);
            let box_rect = D3D11_BOX {
                left: 0,
                top: 0,
                front: 0,
                right: cw,
                bottom: ch,
                back: 1,
            };
            unsafe { ctx.CopySubresourceRegion(staging, 0, 0, 0, 0, &tex, 0, Some(&box_rect)) };
        }

        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            ctx.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let pitch = mapped.RowPitch as usize;
            let row_bytes = (src_w * 4) as usize;
            let src_ptr = mapped.pData as *const u8;
            for y in 0..(src_h as usize) {
                std::ptr::copy_nonoverlapping(
                    src_ptr.add(y * pitch),
                    out.as_mut_ptr().add(y * row_bytes),
                    row_bytes,
                );
            }
            ctx.Unmap(staging, 0);
        }
        Ok(())
    }

    impl WgcCaptureHandle {
        pub fn stop(mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(j) = self.join.take() {
                let _ = j.join();
            }
        }
    }

    impl Drop for WgcCaptureHandle {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(j) = self.join.take() {
                let _ = j.join();
            }
        }
    }
}

#[cfg(windows)]
pub use imp::{prepare_window_capture, WgcCaptureHandle};

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn wgc_rejects_null_hwnd_and_captures_live_window() {
        assert!(prepare_window_capture(0).is_err());
        let wins = crate::game_detector::enumerate_running_windows();
        let mut verified = false;
        for w in &wins {
            match prepare_window_capture(w.hwnd) {
                Ok(prep) => {
                    assert!(prep.width > 1 && prep.height > 1);
                    eprintln!(
                        "WGC verified live window: {} ({}) => {}x{}",
                        w.exe_name, w.title, prep.width, prep.height
                    );
                    verified = true;
                    break;
                }
                Err(err) => {
                    eprintln!(
                        "WGC skipped protected/minimized window {} ({}): {}",
                        w.exe_name, w.title, err
                    );
                }
            }
        }
        assert!(
            wins.is_empty() || verified,
            "at least one live desktop window should be capturable via WGC"
        );
    }
}
