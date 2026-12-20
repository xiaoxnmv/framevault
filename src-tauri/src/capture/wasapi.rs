use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WasapiSource {
    /// Captures selected render (speaker/headphone) device output via loopback.
    SystemLoopback,
    /// Captures selected capture (microphone) device input.
    Microphone,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceList {
    pub outputs: Vec<AudioDeviceInfo>,
    pub inputs: Vec<AudioDeviceInfo>,
}

pub struct WasapiCaptureHandle {
    stop_flag: Arc<AtomicBool>,
    join: Option<JoinHandle<Result<u64, String>>>,
    pub output_wav: PathBuf,
    pub level_bits: Arc<std::sync::atomic::AtomicU32>,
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

#[cfg(windows)]
pub fn enumerate_audio_devices() -> AudioDeviceList {
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eRender, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
        DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED, STGM_READ,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

    // PKEY_Device_FriendlyName = {a45c254e-df1c-4efd-8020-67d146a850e0}, pid = 14
    const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
        fmtid: windows::core::GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid: 14,
    };

    unsafe fn device_id(dev: &IMMDevice) -> Option<String> {
        let pwstr = dev.GetId().ok()?;
        let id = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0 as *const _));
        id
    }

    unsafe fn device_friendly_name(dev: &IMMDevice, fallback: &str) -> String {
        let Ok(store) = dev.OpenPropertyStore(STGM_READ) else {
            return fallback.to_string();
        };
        let Ok(val) = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME) else {
            return fallback.to_string();
        };
        let name = val.to_string();
        if name.trim().is_empty() {
            fallback.to_string()
        } else {
            name
        }
    }

    unsafe fn list_flow(
        enumerator: &IMMDeviceEnumerator,
        flow: windows::Win32::Media::Audio::EDataFlow,
        fallback_prefix: &str,
    ) -> Vec<AudioDeviceInfo> {
        let default_id = enumerator
            .GetDefaultAudioEndpoint(flow, eConsole)
            .ok()
            .and_then(|d| device_id(&d));

        let Ok(collection) = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) else {
            return Vec::new();
        };
        let count = collection.GetCount().unwrap_or(0);
        let mut items = Vec::with_capacity(count as usize);
        for i in 0..count {
            let Ok(dev) = collection.Item(i) else {
                continue;
            };
            let Some(id) = device_id(&dev) else {
                continue;
            };
            let is_default = default_id.as_deref() == Some(id.as_str());
            let name = device_friendly_name(&dev, &format!("{fallback_prefix} {}", i + 1));
            items.push(AudioDeviceInfo {
                id,
                name,
                is_default,
            });
        }
        items.sort_by(|a, b| b.is_default.cmp(&a.is_default).then_with(|| a.name.cmp(&b.name)));
        items
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let enumerator: Result<IMMDeviceEnumerator, _> =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL);
        let result = match enumerator {
            Ok(en) => AudioDeviceList {
                outputs: list_flow(&en, eRender, "扬声器"),
                inputs: list_flow(&en, eCapture, "麦克风"),
            },
            Err(_) => AudioDeviceList {
                outputs: Vec::new(),
                inputs: Vec::new(),
            },
        };
        CoUninitialize();
        result
    }
}

#[cfg(not(windows))]
pub fn enumerate_audio_devices() -> AudioDeviceList {
    AudioDeviceList {
        outputs: Vec::new(),
        inputs: Vec::new(),
    }
}

/// Start real Windows WASAPI audio capture writing standard 16-bit PCM WAV.
#[cfg(windows)]
pub fn start_wasapi_capture(
    source: WasapiSource,
    device_id: Option<String>,
    output_wav: PathBuf,
    muted: Option<Arc<AtomicBool>>,
    gain_pct: u32,
    ptt_active: Option<Arc<AtomicBool>>,
) -> Result<WasapiCaptureHandle, String> {
    if let Some(parent) = output_wav.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建音频目录失败: {e}"))?;
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let level_bits = Arc::new(std::sync::atomic::AtomicU32::new(0.0f32.to_bits()));
    let thread_stop = Arc::clone(&stop_flag);
    let thread_level = Arc::clone(&level_bits);
    let thread_path = output_wav.clone();

    let join = std::thread::Builder::new()
        .name(format!("wasapi-{source:?}"))
        .spawn(move || {
            run_wasapi_loop(
                source,
                device_id,
                thread_path,
                thread_stop,
                muted,
                gain_pct,
                ptt_active,
                thread_level,
            )
        })
        .map_err(|e| format!("启动音频采集线程失败: {e}"))?;

    Ok(WasapiCaptureHandle {
        stop_flag,
        join: Some(join),
        output_wav,
        level_bits,
    })
}

#[cfg(not(windows))]
pub fn start_wasapi_capture(
    _source: WasapiSource,
    _device_id: Option<String>,
    _output_wav: PathBuf,
    _muted: Option<Arc<AtomicBool>>,
    _gain_pct: u32,
    _ptt_active: Option<Arc<AtomicBool>>,
) -> Result<WasapiCaptureHandle, String> {
    Err("仅支持 Windows WASAPI 音频捕获".to_string())
}

#[cfg(windows)]
fn run_wasapi_loop(
    source: WasapiSource,
    preferred_device_id: Option<String>,
    output_wav: PathBuf,
    stop_flag: Arc<AtomicBool>,
    muted: Option<Arc<AtomicBool>>,
    gain_pct: u32,
    ptt_active: Option<Arc<AtomicBool>>,
    level_bits: Arc<std::sync::atomic::AtomicU32>,
) -> Result<u64, String> {
    use std::fs::File;
    use std::io::{Seek, SeekFrom, Write};
    use std::time::Duration;
    use windows::core::{GUID, PCWSTR};
    use windows::Win32::Media::Audio::{
        eCapture, eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDevice,
        IMMDeviceEnumerator, MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK, WAVEFORMATEX, WAVEFORMATEXTENSIBLE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED,
    };

    // KSDATAFORMAT_SUBTYPE_IEEE_FLOAT = {00000003-0000-0010-8000-00aa00389b71}
    const SUBTYPE_IEEE_FLOAT: GUID =
        GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);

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

        let device: IMMDevice = if let Some(ref dev_id) = preferred_device_id {
            let trimmed = dev_id.trim();
            if !trimmed.is_empty() {
                let wide: Vec<u16> = trimmed.encode_utf16().chain(std::iter::once(0)).collect();
                enumerator
                    .GetDevice(PCWSTR(wide.as_ptr()))
                    .or_else(|_| enumerator.GetDefaultAudioEndpoint(data_flow, eConsole))
                    .map_err(|e| format!("获取指定音频设备失败: {e}"))?
            } else {
                enumerator
                    .GetDefaultAudioEndpoint(data_flow, eConsole)
                    .map_err(|e| format!("获取默认音频设备失败: {e}"))?
            }
        } else {
            enumerator
                .GetDefaultAudioEndpoint(data_flow, eConsole)
                .map_err(|e| format!("获取默认音频设备失败: {e}"))?
        };

        let client: IAudioClient = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("激活 IAudioClient 失败: {e}"))?;

        let mix_fmt_ptr = client
            .GetMixFormat()
            .map_err(|e| format!("获取音频混音格式失败: {e}"))?;
        let mix_fmt: WAVEFORMATEX = *mix_fmt_ptr;
        let sample_rate = mix_fmt.nSamplesPerSec.max(44_100);
        let src_channels = mix_fmt.nChannels.max(1) as usize;
        let out_channels = mix_fmt.nChannels.clamp(1, 2);
        let src_bits = mix_fmt.wBitsPerSample;

        // Correctly detect IEEE float for both WAVE_FORMAT_IEEE_FLOAT (3) and WAVE_FORMAT_EXTENSIBLE (0xFFFE).
        let is_float = if mix_fmt.wFormatTag == 3 && src_bits == 32 {
            true
        } else if mix_fmt.wFormatTag == 0xFFFE && src_bits == 32 {
            let ext = &*(mix_fmt_ptr as *const WAVEFORMATEXTENSIBLE);
            let sub = ext.SubFormat;
            sub == SUBTYPE_IEEE_FLOAT
        } else {
            false
        };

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

        // Write a valid RIFF WAVE header immediately so concurrent readers (e.g. Save Replay)
        // can always decode the live growing WAV file without hitting a zeroed header.
        let mut file = File::create(&output_wav).map_err(|e| format!("创建 WAV 失败: {e}"))?;
        let byte_rate = sample_rate * (out_channels as u32) * 2;
        let block_align = out_channels * 2;
        let write_wav_header = |f: &mut File, data_len: u32| {
            let riff_size = 36u32.saturating_add(data_len);
            let _ = f.seek(SeekFrom::Start(0));
            let _ = f.write_all(b"RIFF");
            let _ = f.write_all(&riff_size.to_le_bytes());
            let _ = f.write_all(b"WAVE");
            let _ = f.write_all(b"fmt ");
            let _ = f.write_all(&16u32.to_le_bytes());
            let _ = f.write_all(&1u16.to_le_bytes()); // PCM
            let _ = f.write_all(&out_channels.to_le_bytes());
            let _ = f.write_all(&sample_rate.to_le_bytes());
            let _ = f.write_all(&byte_rate.to_le_bytes());
            let _ = f.write_all(&block_align.to_le_bytes());
            let _ = f.write_all(&16u16.to_le_bytes());
            let _ = f.write_all(b"data");
            let _ = f.write_all(&data_len.to_le_bytes());
        };
        write_wav_header(&mut file, 0);
        let _ = file.flush();

        client
            .Start()
            .map_err(|e| format!("启动 WASAPI 捕获失败: {e}"))?;

        let mut total_pcm_bytes = 0u64;
        let mut written_frames = 0u64;
        let capture_start = std::time::Instant::now();
        let mut last_header_flush = std::time::Instant::now();
        let mut pcm_scratch: Vec<u8> = Vec::with_capacity(16384);

        let gain_mult = (gain_pct.clamp(0, 200) as f32) / 100.0;

        while !stop_flag.load(Ordering::Relaxed) {
            let mut packet_frames = capture.GetNextPacketSize().unwrap_or(0);
            if packet_frames == 0 {
                // Windows WASAPI loopback emits 0 packets when no audio is playing.
                // Pad silence to keep the WAV timeline 1:1 with wall-clock / video PTS!
                let expected_frames =
                    (capture_start.elapsed().as_secs_f64() * (sample_rate as f64)) as u64;
                if expected_frames > written_frames + (sample_rate as u64 / 50) {
                    let gap_frames = (expected_frames - written_frames) as usize;
                    let silence_bytes = gap_frames * (out_channels as usize) * 2;
                    pcm_scratch.clear();
                    pcm_scratch.resize(silence_bytes, 0u8);
                    if file.write_all(&pcm_scratch).is_ok() {
                        total_pcm_bytes += silence_bytes as u64;
                        written_frames += gap_frames as u64;
                    }
                    level_bits.store(0.0f32.to_bits(), Ordering::Relaxed);
                }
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

                let ptt_muted = ptt_active
                    .as_ref()
                    .map(|p| !p.load(Ordering::Relaxed))
                    .unwrap_or(false);
                let is_silent = (flags & 0x2) != 0
                    || ptt_muted
                    || muted
                        .as_ref()
                        .map(|m| m.load(Ordering::Relaxed))
                        .unwrap_or(false);

                pcm_scratch.clear();
                let frames = num_frames as usize;
                let out_ch = out_channels as usize;
                let mut peak = 0.0f32;

                if is_silent || data_ptr.is_null() {
                    pcm_scratch.resize(frames * out_ch * 2, 0u8);
                } else if is_float {
                    let floats = std::slice::from_raw_parts(
                        data_ptr as *const f32,
                        frames * src_channels,
                    );
                    for f in 0..frames {
                        for c in 0..out_ch {
                            let sample = (floats[f * src_channels + c.min(src_channels - 1)]
                                * gain_mult)
                                .clamp(-1.0, 1.0);
                            let abs = sample.abs();
                            if abs > peak {
                                peak = abs;
                            }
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
                            let raw_f = (samples[f * src_channels + c.min(src_channels - 1)]
                                as f32)
                                / 32768.0;
                            let scaled = (raw_f * gain_mult).clamp(-1.0, 1.0);
                            let abs = scaled.abs();
                            if abs > peak {
                                peak = abs;
                            }
                            let s16 = (scaled * 32767.0) as i16;
                            pcm_scratch.extend_from_slice(&s16.to_le_bytes());
                        }
                    }
                } else {
                    pcm_scratch.resize(frames * out_ch * 2, 0u8);
                }

                level_bits.store(peak.to_bits(), Ordering::Relaxed);

                let _ = capture.ReleaseBuffer(num_frames);
                if file.write_all(&pcm_scratch).is_ok() {
                    total_pcm_bytes += pcm_scratch.len() as u64;
                    written_frames += frames as u64;
                }

                packet_frames = capture.GetNextPacketSize().unwrap_or(0);
            }

            // Periodically patch header + flush so Save Replay can read live audio safely.
            if last_header_flush.elapsed() >= Duration::from_millis(500) {
                let end_pos = file.seek(SeekFrom::End(0)).unwrap_or(44 + total_pcm_bytes);
                let live_len = total_pcm_bytes.min(u32::MAX as u64) as u32;
                write_wav_header(&mut file, live_len);
                let _ = file.seek(SeekFrom::Start(end_pos));
                let _ = file.flush();
                last_header_flush = std::time::Instant::now();
            }
        }

        let _ = client.Stop();
        level_bits.store(0.0f32.to_bits(), Ordering::Relaxed);

        // Patch final RIFF WAVE header.
        let data_len = total_pcm_bytes.min(u32::MAX as u64) as u32;
        write_wav_header(&mut file, data_len);
        let _ = file.flush();

        Ok(total_pcm_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn enumerates_real_audio_devices_and_captures_mic_or_loopback() {
        let list = enumerate_audio_devices();
        assert!(
            !list.outputs.is_empty() || !list.inputs.is_empty(),
            "expected at least one audio device on Windows"
        );
        if let Some(dev) = list.inputs.first() {
            let tmp = tempfile::tempdir().unwrap();
            let wav = tmp.path().join("probe_mic.wav");
            let handle = start_wasapi_capture(
                WasapiSource::Microphone,
                Some(dev.id.clone()),
                wav.clone(),
                None,
                100,
                None,
            )
                    .expect("start mic capture");
            std::thread::sleep(std::time::Duration::from_millis(450));
            let bytes = handle.stop().expect("stop mic capture");
            assert!(bytes > 0, "expected real PCM bytes from microphone");
            assert!(wav.is_file());
        }
    }
}
