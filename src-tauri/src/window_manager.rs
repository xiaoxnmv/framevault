use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const MAIN_WINDOW_LABEL: &str = "main";

/// Lazily create or cleanly restore/focus the WebView2 window from tray or hotkey.
/// When running in background mode, no WebView2 instance exists at all.
pub fn open_or_focus_main_window(app: &AppHandle) -> tauri::Result<()> {
    if let Some(win) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        if win.is_minimized().unwrap_or(false) {
            let _ = win.unminimize();
        }
        let _ = win.show();
        // Brief topmost pulse ensures Windows actually transfers foreground focus cleanly.
        let _ = win.set_always_on_top(true);
        let _ = win.set_focus();
        let _ = win.set_always_on_top(false);
        return Ok(());
    }

    let win = WebviewWindowBuilder::new(app, MAIN_WINDOW_LABEL, WebviewUrl::App("index.html".into()))
        .title("LoveOp Replay")
        .inner_size(1200.0, 760.0)
        .min_inner_size(860.0, 560.0)
        .center()
        .visible(true)
        .build()?;

    let _ = win.set_focus();
    Ok(())
}

/// Destroy the WebView2 window so its renderer process tree exits and frees RAM.
pub fn destroy_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = win.hide();
        let _ = win.destroy();
    }
}
