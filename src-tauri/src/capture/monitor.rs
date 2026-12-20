use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub device_name: String,
    pub is_primary: bool,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
    pub left: i32,
    pub top: i32,
    pub adapter_hint: Option<String>,
    pub is_virtual: bool,
}

#[cfg(windows)]
pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayDevicesW, EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW,
        DEVMODEW, DISPLAY_DEVICEW, ENUM_CURRENT_SETTINGS, HDC, HMONITOR, MONITORINFOEXW,
    };

    unsafe extern "system" fn monitor_cb(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = &mut *(data.0 as *mut Vec<MonitorInfo>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmonitor, &mut info.monitorInfo as *mut _ as *mut _).as_bool() {
            let dev_len = info
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(info.szDevice.len());
            let device_name = String::from_utf16_lossy(&info.szDevice[..dev_len]);

            let mut dm = DEVMODEW::default();
            dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            let has_dm = EnumDisplaySettingsW(
                PCWSTR(info.szDevice.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut dm,
            )
            .as_bool();

            let rc = info.monitorInfo.rcMonitor;
            let width = if has_dm && dm.dmPelsWidth > 0 {
                dm.dmPelsWidth
            } else {
                (rc.right - rc.left).unsigned_abs()
            };
            let height = if has_dm && dm.dmPelsHeight > 0 {
                dm.dmPelsHeight
            } else {
                (rc.bottom - rc.top).unsigned_abs()
            };
            let refresh_hz = if has_dm && dm.dmDisplayFrequency > 0 {
                dm.dmDisplayFrequency
            } else {
                60
            };

            let mut dd = DISPLAY_DEVICEW::default();
            dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
            let adapter_hint = if EnumDisplayDevicesW(
                PCWSTR(info.szDevice.as_ptr()),
                0,
                &mut dd,
                0,
            )
            .as_bool()
            {
                let len = dd
                    .DeviceString
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(dd.DeviceString.len());
                let s = String::from_utf16_lossy(&dd.DeviceString[..len]);
                if s.is_empty() { None } else { Some(s) }
            } else {
                None
            };

            let lower_hint = adapter_hint.as_deref().unwrap_or("").to_ascii_lowercase();
            let is_virtual = lower_hint.contains("virtual")
                || lower_hint.contains("oray")
                || lower_hint.contains("asklink")
                || lower_hint.contains("gameviewer")
                || lower_hint.contains("parsec");

            let is_primary = (info.monitorInfo.dwFlags & 1) != 0;
            let display_idx = list.len() + 1;
            let name = if is_primary {
                format!("主显示器 {} ({}×{} {}Hz)", display_idx, width, height, refresh_hz)
            } else if is_virtual {
                format!("虚拟屏 {} ({}×{} {}Hz)", display_idx, width, height, refresh_hz)
            } else {
                format!("显示器 {} ({}×{} {}Hz)", display_idx, width, height, refresh_hz)
            };

            list.push(MonitorInfo {
                id: if is_primary {
                    "primary".to_string()
                } else {
                    device_name.clone()
                },
                name,
                device_name,
                is_primary,
                width,
                height,
                refresh_hz,
                left: rc.left,
                top: rc.top,
                adapter_hint,
                is_virtual,
            });
        }
        BOOL(1)
    }

    let mut monitors: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(monitor_cb),
            LPARAM(&mut monitors as *mut _ as isize),
        );
    }
    monitors
}

#[cfg(not(windows))]
pub fn enumerate_monitors() -> Vec<MonitorInfo> {
    Vec::new()
}
