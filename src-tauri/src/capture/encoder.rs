use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuAdapterInfo {
    pub name: String,
    pub vendor_id: u32,
    pub dedicated_vram_mb: u64,
    pub is_hardware: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncoderCapabilities {
    pub h264: bool,
    pub hevc: bool,
    pub av1: bool,
    pub preferred_backend: String,
    pub adapters: Vec<GpuAdapterInfo>,
}

#[cfg(windows)]
pub fn probe_encoder_capabilities() -> EncoderCapabilities {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};

    let mut adapters = Vec::new();
    let mut has_nvidia = false;
    let mut has_intel = false;
    let mut has_amd = false;
    let mut likely_av1_encode = false;

    if let Ok(factory) = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() } {
        let mut idx = 0u32;
        while let Ok(adapter) = unsafe { factory.EnumAdapters1(idx) } {
            idx += 1;
            if let Ok(desc) = unsafe { adapter.GetDesc1() } {
                let len = desc
                    .Description
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(desc.Description.len());
                let name = String::from_utf16_lossy(&desc.Description[..len]);
                let is_hw = (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) == 0;
                let lower = name.to_ascii_lowercase();

                if is_hw {
                    if desc.VendorId == 0x10DE {
                        has_nvidia = true;
                        // RTX 40xx / 50xx support hardware AV1 encode; GTX 16xx / RTX 20xx / 30xx do not.
                        if lower.contains("rtx 40") || lower.contains("rtx 50") {
                            likely_av1_encode = true;
                        }
                    } else if desc.VendorId == 0x8086 {
                        has_intel = true;
                        if lower.contains("arc") {
                            likely_av1_encode = true;
                        }
                    } else if desc.VendorId == 0x1002 {
                        has_amd = true;
                        if lower.contains("rx 7") || lower.contains("rx 8") || lower.contains("rx 9") {
                            likely_av1_encode = true;
                        }
                    }
                }

                adapters.push(GpuAdapterInfo {
                    name,
                    vendor_id: desc.VendorId,
                    dedicated_vram_mb: desc.DedicatedVideoMemory as u64 / (1024 * 1024),
                    is_hardware: is_hw,
                });
            }
        }
    }

    let preferred_backend = if has_nvidia {
        "NVENC (NVIDIA Hardware)".to_string()
    } else if has_amd {
        "AMF (AMD Hardware)".to_string()
    } else if has_intel {
        "QSV (Intel Quick Sync)".to_string()
    } else {
        "Media Foundation Software Fallback".to_string()
    };

    EncoderCapabilities {
        h264: true,
        hevc: has_nvidia || has_amd || has_intel,
        av1: likely_av1_encode,
        preferred_backend,
        adapters,
    }
}

#[cfg(not(windows))]
pub fn probe_encoder_capabilities() -> EncoderCapabilities {
    EncoderCapabilities {
        h264: true,
        hevc: false,
        av1: false,
        preferred_backend: "Non-Windows Fallback".to_string(),
        adapters: Vec::new(),
    }
}
