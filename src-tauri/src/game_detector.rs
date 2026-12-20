use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunningWindowInfo {
    #[serde(default)]
    pub hwnd: isize,
    pub pid: u32,
    pub exe_name: String,
    pub title: String,
    pub is_foreground: bool,
    pub is_fullscreen_like: bool,
    #[serde(default)]
    pub monitor_device_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedAppFile {
    pub display_name: String,
    pub exe_name: String,
    pub resolved_path: String,
    pub from_shortcut: bool,
}

/// Resolve a `.lnk` shortcut or `.exe` file path into a clean `(display_name, exe_name)`.
pub fn resolve_app_file(raw_path: &str) -> Result<ResolvedAppFile, String> {
    let trimmed = raw_path.trim().trim_matches('"');
    let path = std::path::Path::new(trimmed);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "exe" {
        let exe_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| "无法读取可执行文件名".to_string())?
            .to_string();
        let display_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&exe_name)
            .to_string();
        return Ok(ResolvedAppFile {
            display_name,
            exe_name,
            resolved_path: trimmed.to_string(),
            from_shortcut: false,
        });
    }

    if ext == "lnk" {
        #[cfg(windows)]
        {
            let target = resolve_lnk_target_windows(trimmed)?;
            let target_path = std::path::Path::new(&target);
            let exe_name = target_path
                .file_name()
                .and_then(|s| s.to_str())
                .ok_or_else(|| "快捷方式目标不是有效的可执行文件".to_string())?
                .to_string();
            let display_name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(&exe_name)
                .to_string();
            return Ok(ResolvedAppFile {
                display_name,
                exe_name,
                resolved_path: target,
                from_shortcut: true,
            });
        }
        #[cfg(not(windows))]
        {
            return Err("仅支持在 Windows 上解析 .lnk 快捷方式".to_string());
        }
    }

    Err("仅支持 .exe 可执行文件或 .lnk 快捷方式".to_string())
}

#[cfg(windows)]
fn resolve_lnk_target_windows(lnk_path: &str) -> Result<String, String> {
    use windows::core::{Interface, PCWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, STGM_READ,
    };
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("初始化快捷方式解析器失败: {e}"))?;
        let persist: IPersistFile = link
            .cast()
            .map_err(|e| format!("获取 IPersistFile 失败: {e}"))?;

        let wide: Vec<u16> = lnk_path.encode_utf16().chain(std::iter::once(0)).collect();
        persist
            .Load(PCWSTR(wide.as_ptr()), STGM_READ)
            .map_err(|e| format!("读取快捷方式失败: {e}"))?;

        let mut target_buf = vec![0u16; 1024];
        link.GetPath(&mut target_buf, std::ptr::null_mut(), 0)
            .map_err(|e| format!("解析快捷方式目标路径失败: {e}"))?;

        let len = target_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(target_buf.len());
        let resolved = String::from_utf16_lossy(&target_buf[..len]).trim().to_string();
        if resolved.is_empty() {
            return Err("快捷方式未指向本地可执行文件（可能是 URL 或应用商店快捷方式）".to_string());
        }
        Ok(resolved)
    }
}

#[cfg(windows)]
fn process_exe_name(pid: u32) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 512];
        let mut size = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        if !ok || size == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..size as usize]);
        std::path::Path::new(&full)
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.to_string())
    }
}

#[cfg(windows)]
pub fn enumerate_running_windows() -> Vec<RunningWindowInfo> {
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetSystemMetrics, GetWindowRect, GetWindowTextLengthW,
        GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, SM_CXSCREEN, SM_CYSCREEN,
    };

    struct Ctx {
        fg: HWND,
        sw: i32,
        sh: i32,
        list: Vec<RunningWindowInfo>,
        seen_pids: std::collections::HashSet<u32>,
    }

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &mut *(lparam.0 as *mut Ctx);
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return BOOL(1);
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut buf);
        if copied <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&buf[..copied as usize]).trim().to_string();
        if title.is_empty() {
            return BOOL(1);
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || ctx.seen_pids.contains(&pid) {
            return BOOL(1);
        }

        let Some(exe_name) = process_exe_name(pid) else {
            return BOOL(1);
        };

        // Skip common shell noise
        let lower = exe_name.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "explorer.exe" | "searchhost.exe" | "shellexperiencehost.exe" | "applicationframehost.exe"
        ) {
            return BOOL(1);
        }

        let mut rect = RECT::default();
        let is_fullscreen_like = if GetWindowRect(hwnd, &mut rect).is_ok() {
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            w >= ctx.sw - 4 && h >= ctx.sh - 4
        } else {
            false
        };

        let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut minfo = MONITORINFOEXW::default();
        minfo.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        let monitor_device_name = if GetMonitorInfoW(hmon, &mut minfo.monitorInfo as *mut _ as *mut _).as_bool() {
            let dlen = minfo
                .szDevice
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(minfo.szDevice.len());
            let s = String::from_utf16_lossy(&minfo.szDevice[..dlen]);
            if s.is_empty() { None } else { Some(s) }
        } else {
            None
        };

        ctx.seen_pids.insert(pid);
        ctx.list.push(RunningWindowInfo {
            hwnd: hwnd.0 as isize,
            pid,
            exe_name,
            title,
            is_foreground: hwnd == ctx.fg,
            is_fullscreen_like,
            monitor_device_name,
        });
        BOOL(1)
    }

    let mut ctx = Ctx {
        fg: unsafe { GetForegroundWindow() },
        sw: unsafe { GetSystemMetrics(SM_CXSCREEN) },
        sh: unsafe { GetSystemMetrics(SM_CYSCREEN) },
        list: Vec::new(),
        seen_pids: std::collections::HashSet::new(),
    };

    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut _ as isize));
    }

    ctx.list.sort_by(|a, b| {
        b.is_foreground
            .cmp(&a.is_foreground)
            .then_with(|| b.is_fullscreen_like.cmp(&a.is_fullscreen_like))
            .then_with(|| a.exe_name.cmp(&b.exe_name))
    });
    ctx.list
}

#[cfg(not(windows))]
pub fn enumerate_running_windows() -> Vec<RunningWindowInfo> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_app_file_handles_exe_and_rejects_other_extensions() {
        let exe = resolve_app_file("C:\\Games\\Valorant\\VALORANT-Win64-Shipping.exe").unwrap();
        assert_eq!(exe.exe_name, "VALORANT-Win64-Shipping.exe");
        assert_eq!(exe.display_name, "VALORANT-Win64-Shipping");
        assert!(!exe.from_shortcut);

        assert!(resolve_app_file("C:\\Users\\test\\notes.txt").is_err());
    }
}
