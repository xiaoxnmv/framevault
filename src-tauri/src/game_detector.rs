use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunningWindowInfo {
    pub pid: u32,
    pub exe_name: String,
    pub title: String,
    pub is_foreground: bool,
    pub is_fullscreen_like: bool,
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

        ctx.seen_pids.insert(pid);
        ctx.list.push(RunningWindowInfo {
            pid,
            exe_name,
            title,
            is_foreground: hwnd == ctx.fg,
            is_fullscreen_like,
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
