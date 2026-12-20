use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasapiSource {
    /// Captures default system render device output via loopback.
    SystemLoopback,
    /// Captures default microphone / capture device input.
    Microphone,
}

pub struct WasapiCaptureHandle {
    stop_flag: Arc<AtomicBool>,
    join: Option<JoinHandle<Result<u64, String>>>,
    pub output_wav: PathBuf,
}

impl WasapiCaptureHandle {
    pub fn stop(mut self) -> Result<u64, String> {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(handle) = self.join.take() {
            handle
                .join()
                .map_err(|_| "WASAPI 音频采集线程异常退出".to_string())?
        } else {
            Ok(0)
        }
    }
}

impl Drop for WasapiCaptureHandle {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
    }
}

/// Start real Windows WASAPI audio capture writing standard 16-bit PCM WAV.
#[cfg(windows)]
pub fn start_wasapi_capture(
    source: WasapiSource,
    output_wav: PathBuf,
    muted: Option<Arc<AtomicBool>>,
) -> Result<WasapiCaptureHandle, String> {
    if let Some(parent) = output_wav.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建音频目录失败: {e}"))?;
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop_flag);
    let thread_path = output_wav.clone();

    let join = std::thread::Builder::new()
        .name(format!("wasapi-{source:?}"))
        .spawn(move || run_wasapi_loop(source, thread_path, thread_stop, muted))
        .map_err(|e| format!("启动音频采集线程失败: {e}"))?;

    Ok(WasapiCaptureHandle {
        stop_flag,
        join: Some(join),
        output_wav,
    })
}

#[cfg(not(windows))]
pub fn start_wasapi_capture(
    _source: WasapiSource,
    output_wav: PathBuf,
    _muted: Option<Arc<AtomicBool>>,
) -> Result<WasapiCaptureHandle, String> {
    Err("仅支持 Windows WASAPI 音频捕获".to_string())
}

#[cfg(windows)]
fn run_wasapi_loop(
    source: WasapiSource,
    output_wav: PathBuf,
    stop_flag: Arc<AtomicBool>,
    muted: Option<Arc<AtomicBool>>,
) -> Result<u64, String> {
    use std::fs::File;
    use std::io::{Seek, SeekFrom, Write};
    use std::time::Duration;
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
        MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
        WAVEFORMATEX,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };

    struct ComGuard;
    impl Drop for ComGuard {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _com = ComGuard;

        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("创建 MMDeviceEnumerator 失败: {e}"))?;

        let (data_flow, stream_flags) = match source {
            WasapiSource::SystemLoopback => (eRender, AUDCLNT_STREAMFLAGS_LOOPBACK),
            WasapiSource::Microphone => (eCapture, 0),
        };

        let device = enumerator
            .GetDefaultAudioEndpoint(data_flow, eConsole)
            .map_err(|e| format!("获取默认音频设备失败: {e}"))?;

        let client: IAudioClient = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("激活 IAudioClient 失败: {e}"))?;

        let mix_fmt_ptr = client
            .GetMixFormat()
            .map_err(|e| format!("获取音频混音格式失败: {e}"))?;
        let mix_fmt: WAVEFORMATEX = *mix_fmt_ptr;
        let sample_rate = mix_fmt.nSamplesPerSec.max(44_100);
        let channels = mix_fmt.nChannels.clamp(1, 2);
        let src_channels = mix_fmt.nChannels.max(1) as usize;
        let src_bits = mix_fmt.wBitsPerSample;
        let is_float = src_bits == 32 && (mix_fmt.wFormatTag == 3 || mix_fmt.wFormatTag == 0xFFFE);

        // 200ms shared buffer
        let hns_duration = 2_000_000i64;
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                stream_flags,
                hns_duration,
                0,
                mix_fmt_ptr,
                None,
            )
            .map_err(|e| {
                CoTaskMemFree(Some(mix_fmt_ptr as *const _));
                format!("初始化 IAudioClient 失败: {e}")
            })?;
        CoTaskMemFree(Some(mix_fmt_ptr as *const _));

        let capture: IAudioCaptureClient = client
            .GetService()
            .map_err(|e| format!("获取 IAudioCaptureClient 失败: {e}"))?;

        // Create WAV with placeholder header; patch sizes on stop.
        let mut file = File::create(&output_wav).map_err(|e| format!("创建 WAV 失败: {e}"))?;
        file.write_all(&[0u8; 44]).map_err(|e| e.to_string())?;

        client
            .Start()
            .map_err(|e| format!("启动 WASAPI 捕获失败: {e}"))?;

        let mut total_pcm_bytes = 0u64;
        let mut pcm_scratch: Vec<u8> = Vec::with_capacity(16384);

        while !stop_flag.load(Ordering::Relaxed) {
            let mut packet_frames = capture.GetNextPacketSize().unwrap_or(0);
            if packet_frames == 0 {
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }

            while packet_frames > 0 {
                let mut data_ptr = std::ptr::null_mut();
                let mut num_frames = 0u32;
                let mut flags = 0u32;
                if capture
                    .GetBuffer(&mut data_ptr, &mut num_frames, &mut flags, None, None)
                    .is_err()
                {
                    break;
                }

                let is_silent = (flags & 0x2) != 0
                    || muted
                        .as_ref()
                        .map(|m| m.load(Ordering::Relaxed))
                        .unwrap_or(false);

                pcm_scratch.clear();
                let frames = num_frames as usize;
                let out_ch = channels as usize;

                if is_silent || data_ptr.is_null() {
                    pcm_scratch.resize(frames * out_ch * 2, 0u8);
                } else if is_float {
                    let floats = std::slice::from_raw_parts(
                        data_ptr as *const f32,
                        frames * src_channels,
                    );
                    for f in 0..frames {
                        for c in 0..out_ch {
                            let sample = floats[f * src_channels + c.min(src_channels - 1)]
                                .clamp(-1.0, 1.0);
                            let s16 = (sample * 32767.0) as i16;
                            pcm_scratch.extend_from_slice(&s16.to_le_bytes());
                        }
                    }
                } else if src_bits == 16 {
                    let samples = std::slice::from_raw_parts(
                        data_ptr as *const i16,
                        frames * src_channels,
                    );
                    for f in 0..frames {
                        for c in 0..out_ch {
                            let s16 = samples[f * src_channels + c.min(src_channels - 1)];
                            pcm_scratch.extend_from_slice(&s16.to_le_bytes());
                        }
                    }
                } else {
                    pcm_scratch.resize(frames * out_ch * 2, 0u8);
                }

                let _ = capture.ReleaseBuffer(num_frames);
                if file.write_all(&pcm_scratch).is_ok() {
                    total_pcm_bytes += pcm_scratch.len() as u64;
                }

                packet_frames = capture.GetNextPacketSize().unwrap_or(0);
            }
        }

        let _ = client.Stop();

        // Patch final RIFF WAVE header.
        let byte_rate = sample_rate * (channels as u32) * 2;
        let block_align = channels * 2;
        let data_len = total_pcm_bytes.min(u32::MAX as u64) as u32;
        let riff_size = 36u32.saturating_add(data_len);

        let _ = file.seek(SeekFrom::Start(0));
        let _ = file.write_all(b"RIFF");
        let _ = file.write_all(&riff_size.to_le_bytes());
        let _ = file.write_all(b"WAVE");
        let _ = file.write_all(b"fmt ");
        let _ = file.write_all(&16u32.to_le_bytes());
        let _ = file.write_all(&1u16.to_le_bytes()); // PCM
        let _ = file.write_all(&channels.to_le_bytes());
        let _ = file.write_all(&sample_rate.to_le_bytes());
        let _ = file.write_all(&byte_rate.to_le_bytes());
        let _ = file.write_all(&block_align.to_le_bytes());
        let _ = file.write_all(&16u16.to_le_bytes());
        let _ = file.write_all(b"data");
        let _ = file.write_all(&data_len.to_le_bytes());
        let _ = file.flush();

        Ok(total_pcm_bytes)
    }
}
