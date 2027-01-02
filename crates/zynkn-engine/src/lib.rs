//! Engine traits, shared surface types, and backend exports for ZynkN.

use raw_window_handle::RawWindowHandle;
use zynkn_core::TabId;

pub mod cloud;
pub mod error_pages;
pub mod extensions;
pub mod importer;
pub mod metrics;
pub mod phishing;
pub mod reader_mode;
pub mod shared;
pub mod translate;
pub mod vault;

#[cfg(all(feature = "webview2-backend", target_os = "windows"))]
pub mod webview2_backend;

#[cfg(feature = "cef-backend")]
pub mod cef_backend;

#[cfg(all(feature = "webview2-backend", target_os = "windows"))]
pub use webview2_backend::{DetachedBrowser, DetachedLauncher, WebView2Engine as BrowserEngine};

#[cfg(all(
    feature = "cef-backend",
    not(all(feature = "webview2-backend", target_os = "windows"))
))]
pub use cef_backend::{CefEngine as BrowserEngine, DetachedBrowser, DetachedLauncher};

/// Live state snapshot for a browser file download.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DownloadInfo {
    pub id: u32,
    pub file_name: String,
    pub full_path: String,
    pub url: String,
    pub received_bytes: i64,
    pub total_bytes: i64,
    pub speed_bps: i64,
    pub is_complete: bool,
    pub is_canceled: bool,
    pub is_in_progress: bool,
}

/// Snapshot of a right-click inside a Chromium page, used to render ZynkN's custom GPU menu.
#[derive(Debug, Clone)]
pub struct ContextMenuInfo {
    pub tab_id: TabId,
    /// Mouse position inside the browser viewport (CSS/logical px).
    pub x: i32,
    pub y: i32,
    pub link_url: String,
    pub image_url: String,
    pub selection_text: String,
    pub is_editable: bool,
    pub page_url: String,
}

/// Viewport rectangle in physical pixels relative to the parent native window client area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl SurfaceBounds {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width: width.max(1),
            height: height.max(1),
        }
    }
}

/// Platform-neutral wrapper over a parent native window handle.
#[derive(Debug, Clone, Copy)]
pub struct NativeParentHandle(pub usize);

impl NativeParentHandle {
    pub fn from_raw(handle: RawWindowHandle) -> Option<Self> {
        match handle {
            #[cfg(target_os = "windows")]
            RawWindowHandle::Win32(h) => Some(Self(h.hwnd.get() as usize)),
            #[cfg(target_os = "macos")]
            RawWindowHandle::AppKit(h) => Some(Self(h.ns_view.as_ptr() as usize)),
            #[cfg(any(target_os = "linux", target_os = "freebsd"))]
            RawWindowHandle::Xlib(h) => Some(Self(h.window as usize)),
            _ => None,
        }
    }
}

/// Events emitted asynchronously from the web engine back to the UI shell.
#[derive(Debug, Clone)]
pub enum EngineEvent {
    TabCreated {
        tab_id: TabId,
    },
    TitleChanged {
        tab_id: TabId,
        title: String,
    },
    AddressChanged {
        tab_id: TabId,
        url: String,
    },
    LoadingStateChanged {
        tab_id: TabId,
        is_loading: bool,
        can_go_back: bool,
        can_go_forward: bool,
    },
    AudioPlayingChanged {
        tab_id: TabId,
        playing: bool,
    },
    MediaStateChanged {
        tab_id: TabId,
        has_media: bool,
        playing: bool,
        paused: bool,
        is_live: bool,
        current_secs: f64,
        duration_secs: f64,
    },
    BrowserFocused {
        tab_id: TabId,
    },
    FaviconReady {
        domain: String,
        png_bytes: Vec<u8>,
    },
    TabThumbnailReady {
        tab_id: TabId,
        jpeg_bytes: Vec<u8>,
    },
    TabHeapMetrics {
        tab_id: TabId,
        js_heap_mb: f64,
        nodes: u64,
    },
    ContextMenuRequested(ContextMenuInfo),
    TranslationBatchReady {
        tab_id: TabId,
        lang: String,
        offset: usize,
        total: usize,
        translated: Vec<String>,
    },
    TranslationProgress {
        tab_id: TabId,
        lang: String,
        done: usize,
        total: usize,
        error: Option<String>,
    },
    DownloadUpdated(DownloadInfo),
    BlockedTracker {
        total_blocked: u64,
    },
    OpenUrlInNewTab {
        url: String,
    },
    GlanceRequested {
        url: String,
    },
    ShortcutTriggered {
        action: String,
    },
    OnboardingAction {
        tab_id: TabId,
        json: String,
    },
    ExtensionAction {
        ext_id: String,
        json: String,
    },
    ZoomChanged {
        tab_id: TabId,
        factor: f64,
    },
    TabClosed {
        tab_id: TabId,
    },
    GpuHealthWarning {
        tab_id: TabId,
        kind: String,
        domain: String,
        detail: String,
    },
    SecurityWarning {
        tab_id: TabId,
        kind: String,
        domain: String,
        detail: String,
    },
    FindResult {
        tab_id: TabId,
        active: usize,
        total: usize,
    },
    PageTextExtracted {
        tab_id: TabId,
        title: String,
        url: String,
        text: String,
    },
    CaptureCompleted {
        tab_id: TabId,
        path: String,
        error: Option<String>,
    },
    PdfExportCompleted {
        tab_id: TabId,
        path: String,
        error: Option<String>,
    },
    BrowsingDataCleared {
        error: Option<String>,
    },
    UserscriptXhrRequest {
        tab_id: TabId,
        ext_id: String,
        req_id: u64,
        method: String,
        url: String,
        body: String,
    },
    ProcessFailedCountChanged {
        count: u64,
    },
    PermissionSeen {
        domain: String,
        kind: String,
    },
    ChromeExtensionsChanged {
        list: Vec<BrowserExtInfo>,
    },
    ChromeExtensionActionDone {
        message: String,
        ok: bool,
    },
}

/// Metadata for an unpacked Chrome/Edge extension loaded via WebView2 `AddBrowserExtension`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BrowserExtInfo {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub version: String,
    /// Relative path inside the extension (e.g. `options.html` or `popup.html`) if available.
    pub action_page: String,
}

/// Converts a client-area point inside `parent` into physical screen coordinates.
pub fn client_to_screen(parent: NativeParentHandle, client_x: i32, client_y: i32) -> (i32, i32) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{HWND, POINT};
        use windows::Win32::Graphics::Gdi::ClientToScreen;
        let hwnd = HWND(parent.0 as *mut _);
        let mut pt = POINT {
            x: client_x,
            y: client_y,
        };
        unsafe {
            let _ = ClientToScreen(hwnd, &mut pt);
        }
        (pt.x, pt.y)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = parent;
        (client_x, client_y)
    }
}

/// Positions and sizes a native floating popup window above Chromium without stealing focus.
/// Compensates for Windows' invisible non-client border offset so the *client area* matches
/// `(screen_x, screen_y, width, height)` exactly (eliminating right-edge clipping and shift).
pub fn place_popup_window(
    popup: NativeParentHandle,
    screen_x: i32,
    screen_y: i32,
    width: i32,
    height: i32,
    visible: bool,
) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{HWND, RECT};
        use windows::Win32::UI::WindowsAndMessaging::{
            GetClientRect, GetWindowRect, HWND_TOPMOST, IsWindow, SW_HIDE, SW_SHOWNOACTIVATE,
            SWP_NOACTIVATE, SetWindowPos, ShowWindow,
        };
        let hwnd = HWND(popup.0 as *mut _);
        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                return;
            }
            if visible {
                let mut wr = RECT::default();
                let mut cr = RECT::default();
                let (bw, bh) = if GetWindowRect(hwnd, &mut wr).is_ok()
                    && GetClientRect(hwnd, &mut cr).is_ok()
                {
                    let w_off = ((wr.right - wr.left) - (cr.right - cr.left)).max(0);
                    let h_off = ((wr.bottom - wr.top) - (cr.bottom - cr.top)).max(0);
                    (w_off, h_off)
                } else {
                    (0, 0)
                };
                let left_off = bw / 2;
                let top_off = bh / 2;
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    screen_x - left_off,
                    screen_y - top_off,
                    width.max(1) + bw,
                    height.max(1) + bh,
                    SWP_NOACTIVATE,
                );
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            } else {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (popup, screen_x, screen_y, width, height, visible);
    }
}

/// Applies custom PNG icon bytes to any native Win32 window (main shell or DevTools).
pub fn apply_window_icon_png(handle: NativeParentHandle, png_bytes: &[u8]) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateIconFromResourceEx, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, SendMessageW,
            WM_SETICON,
        };
        let hwnd = HWND(handle.0 as *mut _);
        unsafe {
            if let Ok(hicon) =
                CreateIconFromResourceEx(png_bytes, true, 0x0003_0000, 0, 0, LR_DEFAULTCOLOR)
            {
                let _ = SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_BIG as usize)),
                    Some(LPARAM(hicon.0 as isize)),
                );
                let _ = SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(ICON_SMALL as usize)),
                    Some(LPARAM(hicon.0 as isize)),
                );
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (handle, png_bytes);
    }
}

/// Returns true if the given native top-level window is minimized or hidden.
pub fn is_window_minimized(handle: NativeParentHandle) -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::IsIconic;
        let hwnd = HWND(handle.0 as *mut _);
        unsafe { IsIconic(hwnd).as_bool() }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = handle;
        false
    }
}

/// Returns true when the current OS foreground window belongs to a *different* process and fills
/// its monitor (fullscreen or borderless fullscreen game/media app). Used by Auto Game Mode.
pub fn is_fullscreen_game_running() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::RECT;
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
        };
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                return false;
            }
            let mut fg_pid: u32 = 0;
            GetWindowThreadProcessId(fg, Some(&mut fg_pid));
            if fg_pid == 0 || fg_pid == std::process::id() {
                return false;
            }
            // Ignore desktop shell windows (Progman / WorkerW / Shell_TrayWnd)
            let mut cls = [0u16; 64];
            let len = GetClassNameW(fg, &mut cls);
            if len > 0 {
                let name = String::from_utf16_lossy(&cls[..len as usize]);
                if matches!(name.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                    return false;
                }
            }
            let mut wr = RECT::default();
            if GetWindowRect(fg, &mut wr).is_err() {
                return false;
            }
            let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
            if mon.is_invalid() {
                return false;
            }
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(mon, &mut mi).as_bool() {
                return false;
            }
            let m = mi.rcMonitor;
            wr.left <= m.left && wr.top <= m.top && wr.right >= m.right && wr.bottom >= m.bottom
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Returns true when the current OS foreground window belongs to ZynkN's process.
/// Used to hide floating `HWND_TOPMOST` popups immediately when switching to another app.
pub fn is_app_foreground() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                return false;
            }
            let mut fg_pid: u32 = 0;
            GetWindowThreadProcessId(fg, Some(&mut fg_pid));
            fg_pid == std::process::id()
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        true
    }
}

/// Returns true when the OS foreground window is `parent`, a child HWND (e.g. WebView2), or
/// one of `parent`'s own floating popups. Prevents background ZynkN windows from leaking
/// `HWND_TOPMOST` popups (like the Dock pull-tab) over other ZynkN windows or apps.
pub fn is_shell_foreground(parent: NativeParentHandle, popups: &[NativeParentHandle]) -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            GW_OWNER, GetForegroundWindow, GetWindow, GetWindowThreadProcessId, IsChild,
        };
        unsafe {
            let fg = GetForegroundWindow();
            if fg.0.is_null() {
                return false;
            }
            let mut fg_pid: u32 = 0;
            GetWindowThreadProcessId(fg, Some(&mut fg_pid));
            if fg_pid != std::process::id() {
                return false;
            }
            let parent_hwnd = HWND(parent.0 as *mut _);
            if fg == parent_hwnd || IsChild(parent_hwnd, fg).as_bool() {
                return true;
            }
            if let Ok(owner) = GetWindow(fg, GW_OWNER) {
                if owner == parent_hwnd {
                    return true;
                }
            }
            let fg_raw = fg.0 as usize;
            popups.iter().any(|p| p.0 == fg_raw)
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (parent, popups);
        true
    }
}

/// Immediately hides a native window without blocking or destroying child HWNDs.
pub fn hide_window(handle: NativeParentHandle) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{IsWindow, SW_HIDE, ShowWindow};
        let hwnd = HWND(handle.0 as *mut _);
        unsafe {
            if IsWindow(Some(hwnd)).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = handle;
    }
}

/// Returns true if the native OS window currently has the `WS_VISIBLE` style set.
pub fn is_window_visible(handle: NativeParentHandle) -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{IsWindow, IsWindowVisible};
        let hwnd = HWND(handle.0 as *mut _);
        unsafe { IsWindow(Some(hwnd)).as_bool() && IsWindowVisible(hwnd).as_bool() }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = handle;
        false
    }
}

/// Returns the current screen-space rectangle `(left, top, right, bottom)` of a native window.
pub fn window_rect_screen(handle: NativeParentHandle) -> Option<(i32, i32, i32, i32)> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{HWND, RECT};
        use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsWindow};
        let hwnd = HWND(handle.0 as *mut _);
        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                return None;
            }
            let mut r = RECT::default();
            GetWindowRect(hwnd, &mut r).ok()?;
            Some((r.left, r.top, r.right, r.bottom))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = handle;
        None
    }
}

/// Returns the OS cursor position in physical client coordinates relative to `parent`.
pub fn cursor_client_pos(parent: NativeParentHandle) -> Option<(i32, i32)> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{HWND, POINT};
        use windows::Win32::Graphics::Gdi::ScreenToClient;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut pt = POINT::default();
        unsafe {
            if GetCursorPos(&mut pt).is_ok()
                && ScreenToClient(HWND(parent.0 as *mut _), &mut pt).as_bool()
            {
                return Some((pt.x, pt.y));
            }
        }
        None
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = parent;
        None
    }
}

/// Returns true if the physical left mouse button is currently held down anywhere on the OS.
pub fn is_left_mouse_down() -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
        unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// Returns true when the OS cursor lies outside the screen rectangle of `hwnd`.
pub fn is_cursor_outside_window(handle: NativeParentHandle) -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{HWND, POINT, RECT};
        use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetWindowRect};
        let mut pt = POINT::default();
        let mut wr = RECT::default();
        unsafe {
            if GetCursorPos(&mut pt).is_ok()
                && GetWindowRect(HWND(handle.0 as *mut _), &mut wr).is_ok()
            {
                return pt.x < wr.left || pt.x > wr.right || pt.y < wr.top || pt.y > wr.bottom;
            }
        }
        false
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = handle;
        false
    }
}

/// Returns the OS cursor position in physical screen coordinates.
pub fn cursor_screen_pos() -> Option<(i32, i32)> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut pt = POINT::default();
        unsafe {
            if GetCursorPos(&mut pt).is_ok() {
                return Some((pt.x, pt.y));
            }
        }
        None
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// Restores Win32 OS keyboard focus from a child CEF HWND back to the host GPUI window.
pub fn focus_host_window(parent: NativeParentHandle) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
        use windows::Win32::UI::WindowsAndMessaging::IsWindow;
        let hwnd = HWND(parent.0 as *mut _);
        unsafe {
            if IsWindow(Some(hwnd)).as_bool() {
                let _ = SetFocus(Some(hwnd));
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = parent;
    }
}

/// Waits cleanly for a previous ZynkN PID to exit before opening the shared WebView2 profile.
/// Used by `--relaunch-after <pid>` when restarting after changing GPU acceleration.
pub fn wait_for_pid_exit(pid: u32, timeout_ms: u32) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{
            OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
        };
        if pid == 0 || pid == std::process::id() {
            return;
        }
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
                let _ = WaitForSingleObject(handle, timeout_ms) == WAIT_OBJECT_0;
                let _ = CloseHandle(handle);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (pid, timeout_ms);
    }
}

pub fn active_engine_label() -> &'static str {
    #[cfg(all(feature = "webview2-backend", target_os = "windows"))]
    {
        "WebView2"
    }
    #[cfg(not(all(feature = "webview2-backend", target_os = "windows")))]
    {
        "CEF 158"
    }
}

fn default_hw_accel() -> bool {
    true
}

fn default_restore_last_tab() -> bool {
    true
}

fn default_phishing_shield() -> bool {
    true
}

fn default_chrome_extensions() -> bool {
    true
}

fn default_forgetful_allowlist() -> Vec<String> {
    vec![
        "github.com".to_string(),
        "youtube.com".to_string(),
        "twitch.tv".to_string(),
    ]
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NetworkPrivacyConfig {
    #[serde(default)]
    pub block_third_party_cookies: bool,
    #[serde(default)]
    pub doh_provider: zynkn_core::DohProvider,
    #[serde(default)]
    pub proxy_url: String,
    #[serde(default = "default_hw_accel")]
    pub hardware_acceleration: bool,
    #[serde(default)]
    pub show_close_tab_toast: bool,
    #[serde(default = "default_restore_last_tab")]
    pub restore_last_tab: bool,
    #[serde(default = "default_phishing_shield")]
    pub phishing_shield_enabled: bool,
    #[serde(default)]
    pub forgetful_browsing: bool,
    #[serde(default = "default_forgetful_allowlist")]
    pub forgetful_allowlist: Vec<String>,
    #[serde(default = "default_chrome_extensions")]
    pub chrome_extensions_enabled: bool,
}

impl Default for NetworkPrivacyConfig {
    fn default() -> Self {
        Self {
            block_third_party_cookies: false,
            doh_provider: zynkn_core::DohProvider::Auto,
            proxy_url: String::new(),
            hardware_acceleration: true,
            show_close_tab_toast: false,
            restore_last_tab: true,
            phishing_shield_enabled: true,
            forgetful_browsing: false,
            forgetful_allowlist: default_forgetful_allowlist(),
            chrome_extensions_enabled: true,
        }
    }
}

impl NetworkPrivacyConfig {
    pub fn config_path(profile_dir: &std::path::Path) -> std::path::PathBuf {
        profile_dir.join("network_config.json")
    }

    pub fn load(profile_dir: &std::path::Path) -> Self {
        let p = Self::config_path(profile_dir);
        std::fs::read_to_string(p)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, profile_dir: &std::path::Path) {
        let _ = std::fs::create_dir_all(profile_dir);
        if let Ok(raw) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::config_path(profile_dir), raw);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarpStatus {
    NotInstalled,
    InstalledDisconnected,
    Connected,
}

impl WarpStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::NotInstalled => "No instalado",
            Self::InstalledDisconnected => "Instalado (desconectado)",
            Self::Connected => "Activo y protegiendo",
        }
    }
}

/// Non-invasive check whether Cloudflare WARP is installed or connected on Windows.
pub fn detect_cloudflare_warp() -> WarpStatus {
    #[cfg(target_os = "windows")]
    {
        let candidates = [
            r"C:\Program Files\Cloudflare\Cloudflare WARP\warp-cli.exe",
            r"C:\Program Files (x86)\Cloudflare\Cloudflare WARP\warp-cli.exe",
        ];
        let Some(cli) = candidates.iter().find(|p| std::path::Path::new(p).exists()) else {
            return WarpStatus::NotInstalled;
        };
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(out) = std::process::Command::new(cli)
            .args(["status"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let txt = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
            if txt.contains("connected") && !txt.contains("disconnected") {
                return WarpStatus::Connected;
            }
        }
        WarpStatus::InstalledDisconnected
    }
    #[cfg(not(target_os = "windows"))]
    {
        WarpStatus::NotInstalled
    }
}

/// Initiates a native OS window drag on Windows asynchronously via `PostMessageW` so GPUI's
/// `App` RefCell is released BEFORE Windows enters the modal move loop (preventing re-entrant panics!).
pub fn begin_native_window_drag(handle: NativeParentHandle) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
        use windows::Win32::UI::WindowsAndMessaging::{HTCAPTION, PostMessageW, WM_NCLBUTTONDOWN};
        let hwnd = HWND(handle.0 as *mut _);
        unsafe {
            let _ = ReleaseCapture();
            let _ = PostMessageW(
                Some(hwnd),
                WM_NCLBUTTONDOWN,
                WPARAM(HTCAPTION as usize),
                LPARAM(0),
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = handle;
    }
}

/// Asynchronous Win32 maximize/restore toggle + forced repaint (fixes both GPUI stuck maximize
/// AND half-white unrepainted frames right after maximizing!).
pub fn toggle_native_maximize(handle: NativeParentHandle) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            IsZoomed, PostMessageW, SC_MAXIMIZE, SC_RESTORE, WM_SYSCOMMAND,
        };
        let hwnd = HWND(handle.0 as *mut _);
        unsafe {
            let cmd = if IsZoomed(hwnd).as_bool() {
                SC_RESTORE
            } else {
                SC_MAXIMIZE
            };
            let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(cmd as usize), LPARAM(0));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = handle;
    }
}

/// Forces Windows to invalidate and redraw the client area cleanly after maximize/restore.
pub fn force_window_repaint(handle: NativeParentHandle) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::Graphics::Gdi::{
            RDW_ALLCHILDREN, RDW_FRAME, RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow,
        };
        use windows::Win32::UI::WindowsAndMessaging::IsWindow;
        let hwnd = HWND(handle.0 as *mut _);
        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                return;
            }
            let _ = RedrawWindow(
                Some(hwnd),
                None,
                None,
                RDW_INVALIDATE | RDW_UPDATENOW | RDW_FRAME | RDW_ALLCHILDREN,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = handle;
    }
}

/// Sets or clears always-on-top (`HWND_TOPMOST`) on a native window (used by Mini-Player mode).
pub fn set_window_always_on_top(handle: NativeParentHandle, on_top: bool) {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            HWND_NOTOPMOST, HWND_TOPMOST, IsWindow, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
            SetWindowPos,
        };
        let hwnd = HWND(handle.0 as *mut _);
        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                return;
            }
            let insert_after = if on_top { HWND_TOPMOST } else { HWND_NOTOPMOST };
            let _ = SetWindowPos(
                hwnd,
                Some(insert_after),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (handle, on_top);
    }
}

/// Returns true if the native OS window is currently maximized.
pub fn is_native_window_maximized(handle: NativeParentHandle) -> bool {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{IsWindow, IsZoomed};
        let hwnd = HWND(handle.0 as *mut _);
        unsafe { IsWindow(Some(hwnd)).as_bool() && IsZoomed(hwnd).as_bool() }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = handle;
        false
    }
}

/// Executes a Chromium/CEF helper subprocess if invoked with CEF switches.
/// Must be called at the very start of `main()` before creating the GUI.
pub fn execute_subprocess_if_needed() -> Option<i32> {
    #[cfg(all(
        feature = "cef-backend",
        not(all(feature = "webview2-backend", target_os = "windows"))
    ))]
    {
        cef_backend::execute_subprocess_if_needed()
    }
    #[cfg(not(all(
        feature = "cef-backend",
        not(all(feature = "webview2-backend", target_os = "windows"))
    )))]
    {
        None
    }
}
