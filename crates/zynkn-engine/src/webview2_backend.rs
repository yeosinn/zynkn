//! Microsoft Edge WebView2 backend for ZynkN on Windows.
//! Gives native H.264 / AAC / HEVC / AV1 / Widevine DRM playback (Twitch, X, Instagram,
//! Netflix, Spotify), hardware GPU decoding, automatic security updates, and a ~12-18 MB
//! installer while sharing a single `CoreWebView2Environment` across all tabs and windows.

#![cfg(target_os = "windows")]

use crate::error_pages::{ErrorPageKind, build_error_page_html, build_http_error_overlay_js};
use crate::phishing::PhishingDb;
use crate::extensions::{
    LoadedExtension, build_injection_script, ensure_extensions_dir, load_extensions,
    url_matches_pattern,
};
use crate::shared::{
    CLEAR_FIND_JS, COSMETIC_SHIELD_CSS, DownloadRisk, EXTRACT_PAGE_TEXT_JS, GPU_HEALTH_PROBE_JS,
    PIP_JS, PermissionDecision, SitePermissionsConfig, WV2_INIT_WATCHER_JS, build_find_js,
    build_theme_js, build_translate_start_js, classify_download_filename, default_downloads_dir,
    detect_suspicious_idn, extract_domain_raw, extract_trusted_ext_id, is_oauth_popup_url,
    is_tracker_url, is_trusted_welcome_source, sanitize_domain, sanitize_download_name,
    should_upgrade_https, unique_download_path,
};
use crate::{ContextMenuInfo, DownloadInfo, EngineEvent, NativeParentHandle, SurfaceBounds};
use anyhow::{Context, Result};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_BROWSING_DATA_KINDS, COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
    COREWEBVIEW2_COLOR, COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED,
    COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED, COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN,
    COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC,
    COREWEBVIEW2_PERMISSION_KIND_CAMERA, COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ,
    COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
    COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
    COREWEBVIEW2_PERMISSION_STATE_DENY, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
    COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
    COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL,
    COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID,
    COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED,
    COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS,
    COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED,
    COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET,
    COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED,
    COREWEBVIEW2_WEB_ERROR_STATUS_ERROR_HTTP_INVALID_SERVER_RESPONSE,
    COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED,
    COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED,
    COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED,
    COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE, COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2, ICoreWebView2_2, ICoreWebView2_3,
    ICoreWebView2_4, ICoreWebView2_7, ICoreWebView2_8, ICoreWebView2_11, ICoreWebView2_13,
    ICoreWebView2_14, ICoreWebView2_15, ICoreWebView2_19, ICoreWebView2Controller,
    ICoreWebView2Controller2, ICoreWebView2Environment, ICoreWebView2Environment10,
    ICoreWebView2EnvironmentOptions, ICoreWebView2DownloadOperation,
    ICoreWebView2NavigationCompletedEventArgs2, ICoreWebView2Profile2, ICoreWebView2Profile7,
    ICoreWebView2Settings4,
};
use webview2_com::{
    AcceleratorKeyPressedEventHandler, BrowserExtensionEnableCompletedHandler,
    BrowserExtensionRemoveCompletedHandler, BytesReceivedChangedEventHandler,
    CapturePreviewCompletedHandler, ClearBrowsingDataCompletedHandler,
    ContextMenuRequestedEventHandler, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, DocumentTitleChangedEventHandler,
    DownloadStartingEventHandler, FaviconChangedEventHandler, FocusChangedEventHandler,
    GetCookiesCompletedHandler, IsDocumentPlayingAudioChangedEventHandler,
    NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PermissionRequestedEventHandler, PrintToPdfCompletedHandler,
    ProcessFailedEventHandler, ProfileAddBrowserExtensionCompletedHandler,
    ProfileGetBrowserExtensionsCompletedHandler, ServerCertificateErrorDetectedEventHandler,
    SourceChangedEventHandler, StateChangedEventHandler, TrySuspendCompletedHandler,
    WebMessageReceivedEventHandler, WebResourceRequestedEventHandler,
    WebResourceResponseReceivedEventHandler, ZoomFactorChangedEventHandler, take_pwstr,
    wait_with_pump,
};
use windows::Win32::Foundation::{HGLOBAL, HWND, POINT, RECT};
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, IStream, STATFLAG_NONAME, STATSTG,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_TOP, IsWindow, SW_HIDE, SW_SHOW, SWP_NOACTIVATE,
    SWP_NOZORDER, SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WS_CHILD, WS_CLIPCHILDREN,
    WS_CLIPSIBLINGS, WS_VISIBLE,
};
use windows::core::{BOOL, HSTRING, Interface, PWSTR, w};
use zynkn_core::{PageThemeMode, TabId};

static NEXT_DL_ID: AtomicU32 = AtomicU32::new(1);

struct TabEntry {
    controller: ICoreWebView2Controller,
    webview: ICoreWebView2,
    overlay_host: Option<HWND>,
}

// WebView2 COM pointers are only ever touched on the STA UI thread.
unsafe impl Send for TabEntry {}

struct SharedState {
    env: Option<ICoreWebView2Environment>,
    container_envs: HashMap<String, ICoreWebView2Environment>,
    tab_containers: HashMap<TabId, String>,
    user_data_root: PathBuf,
    net_cfg_snapshot: crate::NetworkPrivacyConfig,
    tabs: HashMap<TabId, TabEntry>,
    creating_tabs: HashSet<TabId>,
    closing_tabs: HashSet<TabId>,
    detached_tabs: HashSet<TabId>,
    suspended_tabs: HashSet<TabId>,
    incognito_tabs: HashSet<TabId>,
    tab_volumes: HashMap<TabId, f32>,
    tab_muted: HashMap<TabId, bool>,
    tab_themes: HashMap<TabId, PageThemeMode>,
    tab_zooms: HashMap<TabId, f64>,
    favicon_cache_dir: PathBuf,
    fetched_favicon_domains: HashSet<String>,
    pending_visible: Option<TabId>,
    pending_split: Option<(TabId, SurfaceBounds)>,
    pending_overlay: Option<(TabId, SurfaceBounds)>,
    pending_bounds: SurfaceBounds,
    shutting_down: bool,
    canceled_downloads: Arc<Mutex<HashSet<u32>>>,
    dl_last_emit: Arc<Mutex<HashMap<u32, Instant>>>,
    downloads_dir: PathBuf,
    extensions_dir: PathBuf,
    chrome_extensions_dir: PathBuf,
    extensions: Vec<LoadedExtension>,
    disabled_extensions: HashSet<String>,
    shield_enabled: Arc<AtomicBool>,
    phishing_shield_enabled: Arc<AtomicBool>,
    phishing_db: Arc<Mutex<PhishingDb>>,
    https_only_enabled: Arc<AtomicBool>,
    block_third_party_cookies: Arc<AtomicBool>,
    blocked_requests: Arc<AtomicU64>,
    blocked_by_domain: Arc<Mutex<HashMap<String, u64>>>,
    pruned_3pc_by_domain: Arc<Mutex<HashMap<String, u64>>>,
    process_failed_count: Arc<AtomicU64>,
    site_permissions: Arc<Mutex<SitePermissionsConfig>>,
    boot_hardware_accel: bool,
    boot_chrome_extensions_enabled: bool,
    app_icon_png: Option<Vec<u8>>,
}

unsafe impl Send for SharedState {}

pub struct WebView2Engine {
    shared: Arc<Mutex<SharedState>>,
    event_tx: Sender<EngineEvent>,
    event_rx: Receiver<EngineEvent>,
    active_tab: Option<TabId>,
    last_bounds: SurfaceBounds,
    last_secondary_tab: Option<TabId>,
    last_secondary_bounds: Option<SurfaceBounds>,
    last_overlay_tab: Option<TabId>,
    last_overlay_bounds: Option<SurfaceBounds>,
    shut_down: bool,
}

impl WebView2Engine {
    pub fn initialize(cache_dir: &Path) -> Result<Self> {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        std::fs::create_dir_all(cache_dir)
            .with_context(|| format!("failed to create profile dir {}", cache_dir.display()))?;
        let user_data_dir = cache_dir.join("WebView2");
        let _ = std::fs::create_dir_all(&user_data_dir);
        let favicon_cache_dir = cache_dir.join("favicons");
        let _ = std::fs::create_dir_all(&favicon_cache_dir);
        let extensions_dir = ensure_extensions_dir(cache_dir);
        let chrome_extensions_dir = cache_dir.join("chrome_extensions");
        let _ = std::fs::create_dir_all(&chrome_extensions_dir);
        let extensions = load_extensions(&extensions_dir);
        tracing::info!(
            "WebView2 backend initialized ({} ZynkN extension(s) from {})",
            extensions.len(),
            extensions_dir.display()
        );

        let net_cfg = crate::NetworkPrivacyConfig::load(cache_dir);
        let phishing_db = PhishingDb::load(cache_dir);
        let site_perms = SitePermissionsConfig::load(cache_dir);
        let env = create_shared_environment(&user_data_dir, &net_cfg)?;
        let (event_tx, event_rx) = mpsc::channel();
        Ok(Self {
            shared: Arc::new(Mutex::new(SharedState {
                env: Some(env),
                container_envs: HashMap::new(),
                tab_containers: HashMap::new(),
                user_data_root: user_data_dir,
                net_cfg_snapshot: net_cfg.clone(),
                tabs: HashMap::new(),
                creating_tabs: HashSet::new(),
                closing_tabs: HashSet::new(),
                detached_tabs: HashSet::new(),
                suspended_tabs: HashSet::new(),
                incognito_tabs: HashSet::new(),
                tab_volumes: HashMap::new(),
                tab_muted: HashMap::new(),
                tab_themes: HashMap::new(),
                tab_zooms: HashMap::new(),
                favicon_cache_dir,
                fetched_favicon_domains: HashSet::new(),
                pending_visible: None,
                pending_split: None,
                pending_overlay: None,
                pending_bounds: SurfaceBounds::new(0, 112, 1360, 728),
                shutting_down: false,
                canceled_downloads: Arc::new(Mutex::new(HashSet::new())),
                dl_last_emit: Arc::new(Mutex::new(HashMap::new())),
                downloads_dir: default_downloads_dir(),
                extensions_dir,
                chrome_extensions_dir,
                extensions,
                disabled_extensions: HashSet::new(),
                shield_enabled: Arc::new(AtomicBool::new(true)),
                phishing_shield_enabled: Arc::new(AtomicBool::new(net_cfg.phishing_shield_enabled)),
                phishing_db: Arc::new(Mutex::new(phishing_db)),
                https_only_enabled: Arc::new(AtomicBool::new(false)),
                block_third_party_cookies: Arc::new(AtomicBool::new(
                    net_cfg.block_third_party_cookies,
                )),
                blocked_requests: Arc::new(AtomicU64::new(0)),
                blocked_by_domain: Arc::new(Mutex::new(HashMap::new())),
                pruned_3pc_by_domain: Arc::new(Mutex::new(HashMap::new())),
                process_failed_count: Arc::new(AtomicU64::new(0)),
                site_permissions: Arc::new(Mutex::new(site_perms)),
                boot_hardware_accel: net_cfg.hardware_acceleration,
                boot_chrome_extensions_enabled: net_cfg.chrome_extensions_enabled,
                app_icon_png: None,
            })),
            event_tx,
            event_rx,
            active_tab: None,
            last_bounds: SurfaceBounds::new(0, 112, 1360, 728),
            last_secondary_tab: None,
            last_secondary_bounds: None,
            last_overlay_tab: None,
            last_overlay_bounds: None,
            shut_down: false,
        })
    }

    pub fn drain_events(&self) -> Vec<EngineEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.event_rx.try_recv() {
            out.push(ev);
        }
        out
    }

    pub fn has_live_browser(&self, tab_id: TabId) -> bool {
        self.shared
            .lock()
            .map(|s| {
                !s.closing_tabs.contains(&tab_id)
                    && (s.tabs.contains_key(&tab_id) || s.creating_tabs.contains(&tab_id))
            })
            .unwrap_or(false)
    }

    pub fn activate_tab(
        &mut self,
        tab_id: TabId,
        parent: NativeParentHandle,
        bounds: SurfaceBounds,
        url: &str,
    ) {
        if self.active_tab != Some(tab_id) {
            if let Some(prev) = self.active_tab {
                self.capture_tab_snapshot(prev);
                self.set_tab_visibility(prev, false, self.last_bounds, false);
            }
            self.active_tab = Some(tab_id);
        }
        self.last_bounds = bounds;
        let need_create = if let Ok(mut s) = self.shared.lock() {
            s.pending_visible = Some(tab_id);
            s.pending_bounds = bounds;
            if s.tabs.contains_key(&tab_id) {
                false
            } else {
                s.creating_tabs.insert(tab_id)
            }
        } else {
            false
        };
        if need_create {
            create_tab_controller(
                self.shared.clone(),
                self.event_tx.clone(),
                tab_id,
                parent,
                bounds,
                url,
                false,
            );
        } else {
            self.set_tab_visibility(tab_id, true, bounds, false);
        }
    }

    pub fn set_app_icon_png(&mut self, png_bytes: Vec<u8>) {
        if let Ok(mut s) = self.shared.lock() {
            s.app_icon_png = Some(png_bytes);
        }
    }

    /// Assigns an isolated WebView2 `UserDataFolder` container slug to `tab_id` before its
    /// controller is created (`""` keeps the default shared environment).
    pub fn set_tab_container(&mut self, tab_id: TabId, container: &str) {
        let slug = zynkn_core::sanitize_container_slug(container);
        if let Ok(mut s) = self.shared.lock() {
            if slug.is_empty() {
                s.tab_containers.remove(&tab_id);
            } else {
                s.tab_containers.insert(tab_id, slug);
            }
        }
    }

    pub fn set_active_bounds(&mut self, bounds: SurfaceBounds) {
        if self.last_bounds == bounds {
            return;
        }
        self.last_bounds = bounds;
        if let Ok(mut s) = self.shared.lock() {
            s.pending_bounds = bounds;
        }
        if let Some(tab_id) = self.active_tab {
            self.set_tab_visibility(tab_id, true, bounds, false);
        }
    }

    pub fn layout_panes(
        &mut self,
        primary: TabId,
        primary_url: &str,
        primary_bounds: SurfaceBounds,
        secondary: Option<(TabId, &str, SurfaceBounds)>,
        overlay: Option<(TabId, &str, SurfaceBounds)>,
        parent: NativeParentHandle,
    ) {
        let prev_pri = self.active_tab;
        let prev_sec = self.last_secondary_tab;
        let prev_ov = self.last_overlay_tab;
        let new_sec = secondary.map(|(id, _, _)| id);
        let new_ov = overlay.map(|(id, _, _)| id);

        let pri_changed = prev_pri != Some(primary) || self.last_bounds != primary_bounds;
        let sec_changed =
            prev_sec != new_sec || self.last_secondary_bounds != secondary.map(|(_, _, b)| b);
        let ov_changed =
            prev_ov != new_ov || self.last_overlay_bounds != overlay.map(|(_, _, b)| b);

        if let Some(id) = prev_pri {
            if id != primary && Some(id) != new_sec && Some(id) != new_ov {
                self.capture_tab_snapshot(id);
                self.set_tab_visibility(id, false, self.last_bounds, false);
            }
        }
        if let Some(id) = prev_sec {
            if id != primary && Some(id) != new_sec && Some(id) != new_ov {
                self.capture_tab_snapshot(id);
                self.set_tab_visibility(id, false, primary_bounds, false);
            }
        }
        if let Some(id) = prev_ov {
            if id != primary && Some(id) != new_sec && Some(id) != new_ov {
                self.set_tab_visibility(id, false, primary_bounds, true);
            }
        }

        self.active_tab = Some(primary);
        self.last_bounds = primary_bounds;
        self.last_secondary_tab = new_sec;
        self.last_secondary_bounds = secondary.map(|(_, _, b)| b);
        self.last_overlay_tab = new_ov;
        self.last_overlay_bounds = overlay.map(|(_, _, b)| b);

        if let Ok(mut s) = self.shared.lock() {
            s.pending_visible = Some(primary);
            s.pending_bounds = primary_bounds;
            s.pending_split = secondary.map(|(id, _, b)| (id, b));
            s.pending_overlay = overlay.map(|(id, _, b)| (id, b));
        }

        self.ensure_tab_shown(primary, primary_url, primary_bounds, parent, false, pri_changed || ov_changed);
        if let Some((sec_id, sec_url, sec_b)) = secondary {
            self.ensure_tab_shown(sec_id, sec_url, sec_b, parent, false, sec_changed || ov_changed);
        }
        if let Some((ov_id, ov_url, ov_b)) = overlay {
            self.ensure_tab_shown(ov_id, ov_url, ov_b, parent, true, ov_changed || pri_changed);
        }
    }

    fn ensure_tab_shown(
        &self,
        tab_id: TabId,
        url: &str,
        bounds: SurfaceBounds,
        parent: NativeParentHandle,
        is_overlay: bool,
        force_apply: bool,
    ) {
        let need_create = if let Ok(mut s) = self.shared.lock() {
            if s.tabs.contains_key(&tab_id) {
                false
            } else {
                s.creating_tabs.insert(tab_id)
            }
        } else {
            false
        };
        if need_create {
            create_tab_controller(
                self.shared.clone(),
                self.event_tx.clone(),
                tab_id,
                parent,
                bounds,
                url,
                is_overlay,
            );
        } else if force_apply {
            self.set_tab_visibility(tab_id, true, bounds, is_overlay);
        }
    }

    fn set_tab_visibility(
        &self,
        tab_id: TabId,
        visible: bool,
        bounds: SurfaceBounds,
        raise_top: bool,
    ) {
        let entry = self
            .shared
            .lock()
            .ok()
            .and_then(|mut s| {
                if s.closing_tabs.contains(&tab_id) {
                    return None;
                }
                let was_suspended = if visible {
                    s.suspended_tabs.remove(&tab_id)
                } else {
                    false
                };
                let e = s.tabs.get(&tab_id)?;
                Some((
                    e.controller.clone(),
                    e.webview.clone(),
                    e.overlay_host,
                    was_suspended,
                ))
            });
        let Some((controller, webview, overlay_host, was_suspended)) = entry else {
            return;
        };
        if visible && was_suspended {
            if let Ok(wv3) = webview.cast::<ICoreWebView2_3>() {
                unsafe {
                    let _ = wv3.Resume();
                }
            }
        }
        apply_controller_state(&controller, &webview, overlay_host, visible, bounds, raise_top);
    }

    pub fn detached_launcher(&self) -> DetachedLauncher {
        DetachedLauncher {
            shared: self.shared.clone(),
        }
    }

    pub fn open_detached_tab(&self, _url: &str) {}

    /// Creates an independent `WebView2Engine` for a fresh full ZynkN window sharing the exact
    /// same `CoreWebView2Environment` (cookies, logins, cache, extensions, shield, downloads dir).
    pub fn spawn_sibling_engine(&self) -> Option<Self> {
        let s = self.shared.lock().ok()?;
        let env = s.env.clone()?;
        let (event_tx, event_rx) = mpsc::channel();
        Some(Self {
            shared: Arc::new(Mutex::new(SharedState {
                env: Some(env),
                container_envs: s.container_envs.clone(),
                tab_containers: HashMap::new(),
                user_data_root: s.user_data_root.clone(),
                net_cfg_snapshot: s.net_cfg_snapshot.clone(),
                tabs: HashMap::new(),
                creating_tabs: HashSet::new(),
                closing_tabs: HashSet::new(),
                detached_tabs: HashSet::new(),
                suspended_tabs: HashSet::new(),
                incognito_tabs: HashSet::new(),
                tab_volumes: HashMap::new(),
                tab_muted: HashMap::new(),
                tab_themes: HashMap::new(),
                tab_zooms: HashMap::new(),
                favicon_cache_dir: s.favicon_cache_dir.clone(),
                fetched_favicon_domains: HashSet::new(),
                pending_visible: None,
                pending_split: None,
                pending_overlay: None,
                pending_bounds: SurfaceBounds::new(0, 112, 1280, 720),
                shutting_down: false,
                canceled_downloads: s.canceled_downloads.clone(),
                dl_last_emit: Arc::new(Mutex::new(HashMap::new())),
                downloads_dir: s.downloads_dir.clone(),
                extensions_dir: s.extensions_dir.clone(),
                chrome_extensions_dir: s.chrome_extensions_dir.clone(),
                extensions: s.extensions.clone(),
                disabled_extensions: s.disabled_extensions.clone(),
                shield_enabled: s.shield_enabled.clone(),
                phishing_shield_enabled: s.phishing_shield_enabled.clone(),
                phishing_db: s.phishing_db.clone(),
                https_only_enabled: s.https_only_enabled.clone(),
                block_third_party_cookies: s.block_third_party_cookies.clone(),
                blocked_requests: s.blocked_requests.clone(),
                blocked_by_domain: s.blocked_by_domain.clone(),
                pruned_3pc_by_domain: s.pruned_3pc_by_domain.clone(),
                process_failed_count: s.process_failed_count.clone(),
                site_permissions: s.site_permissions.clone(),
                boot_hardware_accel: s.boot_hardware_accel,
                boot_chrome_extensions_enabled: s.boot_chrome_extensions_enabled,
                app_icon_png: s.app_icon_png.clone(),
            })),
            event_tx,
            event_rx,
            active_tab: None,
            last_bounds: SurfaceBounds::new(0, 112, 1280, 720),
            last_secondary_tab: None,
            last_secondary_bounds: None,
            last_overlay_tab: None,
            last_overlay_bounds: None,
            shut_down: false,
        })
    }

    pub fn hide_active(&mut self) {
        if let Some(id) = self.active_tab.take() {
            self.set_tab_visibility(id, false, self.last_bounds, false);
        }
        if let Some(id) = self.last_secondary_tab.take() {
            self.set_tab_visibility(id, false, self.last_bounds, false);
        }
        if let Some(id) = self.last_overlay_tab.take() {
            self.set_tab_visibility(id, false, self.last_bounds, true);
        }
        self.last_secondary_bounds = None;
        self.last_overlay_bounds = None;
        if let Ok(mut s) = self.shared.lock() {
            s.pending_visible = None;
            s.pending_split = None;
            s.pending_overlay = None;
        }
    }

    pub fn set_zoom_factor(&self, tab_id: TabId, factor: f64) {
        let clamped = factor.clamp(0.25, 5.0);
        if let Ok(mut s) = self.shared.lock() {
            s.tab_zooms.insert(tab_id, clamped);
        }
        if let Some(ctrl) = self.controller_for(tab_id) {
            unsafe {
                let _ = ctrl.SetZoomFactor(clamped);
            }
        }
    }

    pub fn set_block_third_party_cookies(&self, enabled: bool) {
        if let Ok(s) = self.shared.lock() {
            s.block_third_party_cookies.store(enabled, Ordering::Relaxed);
        }
    }

    pub fn boot_hardware_acceleration(&self) -> bool {
        self.shared
            .lock()
            .map(|s| s.boot_hardware_accel)
            .unwrap_or(true)
    }

    pub fn boot_doh_provider(&self) -> zynkn_core::DohProvider {
        self.shared
            .lock()
            .map(|s| s.net_cfg_snapshot.doh_provider)
            .unwrap_or_default()
    }

    pub fn boot_proxy_url(&self) -> String {
        self.shared
            .lock()
            .map(|s| s.net_cfg_snapshot.proxy_url.clone())
            .unwrap_or_default()
    }

    pub fn boot_chrome_extensions_enabled(&self) -> bool {
        self.shared
            .lock()
            .map(|s| s.boot_chrome_extensions_enabled)
            .unwrap_or(false)
    }

    pub fn chrome_extensions_dir(&self) -> PathBuf {
        self.shared
            .lock()
            .map(|s| s.chrome_extensions_dir.clone())
            .unwrap_or_else(|_| PathBuf::from(".zynkn-profile/chrome_extensions"))
    }

    fn chrome_profile7(&self) -> Option<(ICoreWebView2Profile7, PathBuf)> {
        let s = self.shared.lock().ok()?;
        let root = s.chrome_extensions_dir.clone();
        let entry = s
            .tabs
            .iter()
            .find(|(id, _)| !s.incognito_tabs.contains(id))
            .map(|(_, e)| e.webview.clone())?;
        drop(s);
        let wv13 = entry.cast::<ICoreWebView2_13>().ok()?;
        let prof = unsafe { wv13.Profile().ok()? };
        let prof7 = prof.cast::<ICoreWebView2Profile7>().ok()?;
        Some((prof7, root))
    }

    pub fn refresh_chrome_extensions(&self) {
        if !self.boot_chrome_extensions_enabled() {
            let _ = self.event_tx.send(EngineEvent::ChromeExtensionsChanged { list: Vec::new() });
            return;
        }
        let Some((prof7, root)) = self.chrome_profile7() else {
            return;
        };
        let tx = self.event_tx.clone();
        let reg = load_chrome_ext_registry(&root);
        let h = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |hr, list_opt| {
            let mut out = Vec::new();
            if hr.is_ok() {
                if let Some(list) = list_opt {
                    let mut count = 0u32;
                    if unsafe { list.Count(&mut count) }.is_ok() {
                        for i in 0..count {
                            if let Ok(ext) = unsafe { list.GetValueAtIndex(i) } {
                                let mut id_p = PWSTR::null();
                                let mut name_p = PWSTR::null();
                                let mut en_b = BOOL::default();
                                let id = if unsafe { ext.Id(&mut id_p) }.is_ok() {
                                    take_pwstr(id_p)
                                } else {
                                    String::new()
                                };
                                let name = if unsafe { ext.Name(&mut name_p) }.is_ok() {
                                    take_pwstr(name_p)
                                } else {
                                    String::new()
                                };
                                let enabled = unsafe { ext.IsEnabled(&mut en_b) }.is_ok()
                                    && en_b.as_bool();
                                let (version, action_page) = reg
                                    .get(&id)
                                    .and_then(|dir| crate::extensions::parse_chrome_manifest(Path::new(dir)))
                                    .map(|(_, v, p)| (v, p))
                                    .unwrap_or_else(|| ("—".to_string(), String::new()));
                                out.push(crate::BrowserExtInfo {
                                    id,
                                    name,
                                    enabled,
                                    version,
                                    action_page,
                                });
                            }
                        }
                    }
                }
            }
            let _ = tx.send(EngineEvent::ChromeExtensionsChanged { list: out });
            Ok(())
        }));
        unsafe {
            let _ = prof7.GetBrowserExtensions(&h);
        }
    }

    pub fn add_chrome_extension(&self, folder: &Path) {
        if !self.boot_chrome_extensions_enabled() {
            let _ = self.event_tx.send(EngineEvent::ChromeExtensionActionDone {
                message: "Activa las extensiones de Chrome en Ajustes y reinicia ZynkN.".to_string(),
                ok: false,
            });
            return;
        }
        let Some((prof7, root)) = self.chrome_profile7() else {
            let _ = self.event_tx.send(EngineEvent::ChromeExtensionActionDone {
                message: "Abre primero una pestaña normal para registrar la extensión.".to_string(),
                ok: false,
            });
            return;
        };
        let folder_str = folder.to_string_lossy().into_owned();
        let folder_h = HSTRING::from(folder_str.as_str());
        let folder_saved = folder_str.clone();
        let tx = self.event_tx.clone();
        let shared = self.shared.clone();
        let h = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |hr, ext_opt| {
            if hr.is_ok() {
                if let Some(ext) = ext_opt {
                    let mut id_p = PWSTR::null();
                    let mut name_p = PWSTR::null();
                    let id = if unsafe { ext.Id(&mut id_p) }.is_ok() {
                        take_pwstr(id_p)
                    } else {
                        String::new()
                    };
                    let name = if unsafe { ext.Name(&mut name_p) }.is_ok() {
                        take_pwstr(name_p)
                    } else {
                        "Extensión".to_string()
                    };
                    if !id.is_empty() {
                        let mut reg = load_chrome_ext_registry(&root);
                        reg.insert(id, folder_saved.clone());
                        save_chrome_ext_registry(&root, &reg);
                    }
                    let _ = tx.send(EngineEvent::ChromeExtensionActionDone {
                        message: format!("«{name}» instalada en WebView2."),
                        ok: true,
                    });
                    // Trigger an immediate refresh using the first non-incognito tab.
                    let wv_opt = shared.lock().ok().and_then(|s| {
                        s.tabs
                            .iter()
                            .find(|(tid, _)| !s.incognito_tabs.contains(tid))
                            .map(|(_, e)| e.webview.clone())
                    });
                    if let Some(wv) = wv_opt {
                        if let Ok(wv13) = wv.cast::<ICoreWebView2_13>() {
                            if let Ok(prof) = unsafe { wv13.Profile() } {
                                if let Ok(p7) = prof.cast::<ICoreWebView2Profile7>() {
                                    emit_chrome_ext_list(&p7, &root, tx.clone());
                                }
                            }
                        }
                    }
                    return Ok(());
                }
            }
            let _ = tx.send(EngineEvent::ChromeExtensionActionDone {
                message: format!("WebView2 rechazó la extensión ({hr:?})."),
                ok: false,
            });
            Ok(())
        }));
        unsafe {
            let _ = prof7.AddBrowserExtension(&folder_h, &h);
        }
    }

    pub fn set_chrome_extension_enabled(&self, ext_id: &str, enabled: bool) {
        let Some((prof7, root)) = self.chrome_profile7() else {
            return;
        };
        let target = ext_id.to_string();
        let tx = self.event_tx.clone();
        let prof7_ref = prof7.clone();
        let h = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |hr, list_opt| {
            if hr.is_ok() {
                if let Some(list) = list_opt {
                    let mut count = 0u32;
                    if unsafe { list.Count(&mut count) }.is_ok() {
                        for i in 0..count {
                            if let Ok(ext) = unsafe { list.GetValueAtIndex(i) } {
                                let mut id_p = PWSTR::null();
                                let id = if unsafe { ext.Id(&mut id_p) }.is_ok() {
                                    take_pwstr(id_p)
                                } else {
                                    String::new()
                                };
                                if id == target {
                                    let tx2 = tx.clone();
                                    let root2 = root.clone();
                                    let p7 = prof7_ref.clone();
                                    let eh = BrowserExtensionEnableCompletedHandler::create(
                                        Box::new(move |_| {
                                            emit_chrome_ext_list(&p7, &root2, tx2.clone());
                                            Ok(())
                                        }),
                                    );
                                    unsafe {
                                        let _ = ext.Enable(enabled, &eh);
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = prof7.GetBrowserExtensions(&h);
        }
    }

    pub fn remove_chrome_extension(&self, ext_id: &str) {
        let Some((prof7, root)) = self.chrome_profile7() else {
            return;
        };
        let target = ext_id.to_string();
        let tx = self.event_tx.clone();
        let prof7_ref = prof7.clone();
        let h = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |hr, list_opt| {
            if hr.is_ok() {
                if let Some(list) = list_opt {
                    let mut count = 0u32;
                    if unsafe { list.Count(&mut count) }.is_ok() {
                        for i in 0..count {
                            if let Ok(ext) = unsafe { list.GetValueAtIndex(i) } {
                                let mut id_p = PWSTR::null();
                                let id = if unsafe { ext.Id(&mut id_p) }.is_ok() {
                                    take_pwstr(id_p)
                                } else {
                                    String::new()
                                };
                                if id == target {
                                    let tx2 = tx.clone();
                                    let root2 = root.clone();
                                    let p7 = prof7_ref.clone();
                                    let rm_id = target.clone();
                                    let rh = BrowserExtensionRemoveCompletedHandler::create(
                                        Box::new(move |rhr| {
                                            if rhr.is_ok() {
                                                let mut reg = load_chrome_ext_registry(&root2);
                                                if let Some(dir_str) = reg.remove(&rm_id) {
                                                    let p = PathBuf::from(dir_str);
                                                    if p.starts_with(&root2) {
                                                        let _ = std::fs::remove_dir_all(&p);
                                                    }
                                                }
                                                save_chrome_ext_registry(&root2, &reg);
                                                let _ = tx2.send(
                                                    EngineEvent::ChromeExtensionActionDone {
                                                        message: "Extensión eliminada.".to_string(),
                                                        ok: true,
                                                    },
                                                );
                                            }
                                            emit_chrome_ext_list(&p7, &root2, tx2.clone());
                                            Ok(())
                                        }),
                                    );
                                    unsafe {
                                        let _ = ext.Remove(&rh);
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = prof7.GetBrowserExtensions(&h);
        }
    }

    /// Suspends a hidden tab via `ICoreWebView2_3::TrySuspend()` so JS timers freeze and memory
    /// can be paged out without losing DOM/scroll state or requiring a reload on switch.
    pub fn suspend_tab(&self, tab_id: TabId) {
        let wv = self.shared.lock().ok().and_then(|s| {
            if s.closing_tabs.contains(&tab_id) || s.suspended_tabs.contains(&tab_id) {
                return None;
            }
            s.tabs.get(&tab_id).map(|e| e.webview.clone())
        });
        let Some(wv) = wv else {
            return;
        };
        if let Ok(wv3) = wv.cast::<ICoreWebView2_3>() {
            let sh = self.shared.clone();
            let h = TrySuspendCompletedHandler::create(Box::new(move |hr, ok| {
                if hr.is_ok() && ok {
                    if let Ok(mut s) = sh.lock() {
                        if !s.closing_tabs.contains(&tab_id) {
                            s.suspended_tabs.insert(tab_id);
                        }
                    }
                }
                Ok(())
            }));
            unsafe {
                let _ = wv3.TrySuspend(&h);
            }
        }
    }

    pub fn resume_tab(&self, tab_id: TabId) {
        let wv = self.shared.lock().ok().and_then(|mut s| {
            s.suspended_tabs.remove(&tab_id);
            s.tabs.get(&tab_id).map(|e| e.webview.clone())
        });
        if let Some(wv) = wv {
            if let Ok(wv3) = wv.cast::<ICoreWebView2_3>() {
                unsafe {
                    let _ = wv3.Resume();
                }
            }
        }
    }

    pub fn set_tab_incognito(&self, tab_id: TabId, incognito: bool) {
        if let Ok(mut s) = self.shared.lock() {
            if incognito {
                s.incognito_tabs.insert(tab_id);
            } else {
                s.incognito_tabs.remove(&tab_id);
            }
        }
    }

    pub fn find_in_page(&self, tab_id: TabId, query: &str, case_sensitive: bool, delta: i32) {
        if let Some(wv) = self.webview_for(tab_id) {
            exec_js(&wv, &build_find_js(query, case_sensitive, delta));
        }
    }

    pub fn clear_find_highlights(&self, tab_id: TabId) {
        if let Some(wv) = self.webview_for(tab_id) {
            exec_js(&wv, CLEAR_FIND_JS);
        }
    }

    pub fn extract_page_text(&self, tab_id: TabId) {
        if let Some(wv) = self.webview_for(tab_id) {
            exec_js(&wv, EXTRACT_PAGE_TEXT_JS);
        }
    }

    pub fn capture_page_png(&self, tab_id: TabId, dest: PathBuf) {
        let Some(wv) = self.webview_for(tab_id) else {
            return;
        };
        let Ok(stream) = (unsafe { CreateStreamOnHGlobal(HGLOBAL::default(), true) }) else {
            let _ = self.event_tx.send(EngineEvent::CaptureCompleted {
                tab_id,
                path: String::new(),
                error: Some("No se pudo crear stream en memoria".to_string()),
            });
            return;
        };
        let tx = self.event_tx.clone();
        let stream_for_read = stream.clone();
        let h = CapturePreviewCompletedHandler::create(Box::new(move |hr| {
            if hr.is_err() {
                let _ = tx.send(EngineEvent::CaptureCompleted {
                    tab_id,
                    path: String::new(),
                    error: Some(format!("Error al capturar pantalla: {hr:?}")),
                });
                return Ok(());
            }
            if let Some(bytes) = read_com_stream(&stream_for_read) {
                if let Some(parent) = dest.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match std::fs::write(&dest, &bytes) {
                    Ok(()) => {
                        let _ = tx.send(EngineEvent::CaptureCompleted {
                            tab_id,
                            path: dest.to_string_lossy().into_owned(),
                            error: None,
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(EngineEvent::CaptureCompleted {
                            tab_id,
                            path: String::new(),
                            error: Some(e.to_string()),
                        });
                    }
                }
            }
            Ok(())
        }));
        unsafe {
            let _ = wv.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &h);
        }
    }

    pub fn export_page_pdf(&self, tab_id: TabId, dest: PathBuf) {
        let Some(wv) = self.webview_for(tab_id) else {
            return;
        };
        let Ok(wv7) = wv.cast::<ICoreWebView2_7>() else {
            let _ = self.event_tx.send(EngineEvent::PdfExportCompleted {
                tab_id,
                path: String::new(),
                error: Some("Exportación PDF no disponible en este runtime WebView2".to_string()),
            });
            return;
        };
        if let Some(parent) = dest.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let dest_str = dest.to_string_lossy().into_owned();
        let tx = self.event_tx.clone();
        let dest_ret = dest_str.clone();
        let h = PrintToPdfCompletedHandler::create(Box::new(move |hr, ok| {
            let error = if hr.is_err() || !ok {
                Some("No se pudo exportar la página a PDF".to_string())
            } else {
                None
            };
            let _ = tx.send(EngineEvent::PdfExportCompleted {
                tab_id,
                path: if error.is_none() { dest_ret.clone() } else { String::new() },
                error,
            });
            Ok(())
        }));
        unsafe {
            let _ = wv7.PrintToPdf(&HSTRING::from(dest_str.as_str()), None, &h);
        }
    }

    /// Clears WebView2 browsing data (`kind_mask` matches `COREWEBVIEW2_BROWSING_DATA_KINDS`).
    /// `hours_back == 0` clears everything.
    pub fn clear_browsing_data(&self, kind_mask: u32, hours_back: u32) {
        self.clear_browsing_data_minutes(kind_mask, hours_back.saturating_mul(60));
    }

    pub fn clear_browsing_data_minutes(&self, kind_mask: u32, mins_back: u32) {
        let wv_opt = self
            .shared
            .lock()
            .ok()
            .and_then(|s| s.tabs.values().next().map(|e| e.webview.clone()));
        let Some(wv) = wv_opt else {
            let _ = self.event_tx.send(EngineEvent::BrowsingDataCleared {
                error: Some("Abre al menos una pestaña para limpiar datos del motor".to_string()),
            });
            return;
        };
        let profile = wv
            .cast::<ICoreWebView2_13>()
            .ok()
            .and_then(|w13| unsafe { w13.Profile().ok() })
            .and_then(|p| p.cast::<ICoreWebView2Profile2>().ok());
        let Some(prof2) = profile else {
            let _ = self.event_tx.send(EngineEvent::BrowsingDataCleared {
                error: Some("ICoreWebView2Profile2 no disponible".to_string()),
            });
            return;
        };
        let tx = self.event_tx.clone();
        let h = ClearBrowsingDataCompletedHandler::create(Box::new(move |hr| {
            let error = if hr.is_err() {
                Some(format!("Error limpiando datos: {hr:?}"))
            } else {
                None
            };
            let _ = tx.send(EngineEvent::BrowsingDataCleared { error });
            Ok(())
        }));
        unsafe {
            if mins_back == 0 {
                let _ = prof2.ClearBrowsingData(COREWEBVIEW2_BROWSING_DATA_KINDS(kind_mask as i32), &h);
            } else {
                let now_secs = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs_f64())
                    .unwrap_or(0.0);
                let start = (now_secs - (mins_back as f64) * 60.0).max(0.0);
                let _ = prof2.ClearBrowsingDataInTimeRange(
                    COREWEBVIEW2_BROWSING_DATA_KINDS(kind_mask as i32),
                    start,
                    now_secs + 60.0,
                    &h,
                );
            }
        }
    }

    pub fn set_site_permissions(&self, cfg: SitePermissionsConfig) {
        if let Ok(s) = self.shared.lock() {
            if let Ok(mut guard) = s.site_permissions.lock() {
                *guard = cfg;
            }
        }
    }

    pub fn reply_userscript_xhr(
        &self,
        tab_id: TabId,
        req_id: u64,
        status: u32,
        body: &str,
        error: Option<&str>,
    ) {
        if let Some(wv) = self.webview_for(tab_id) {
            let body_json = serde_json::to_string(body).unwrap_or_else(|_| "\"\"".to_string());
            let err_json = match error {
                Some(e) => serde_json::to_string(e).unwrap_or_else(|_| "\"err\"".to_string()),
                None => "null".to_string(),
            };
            let js = format!("window.__zkXhrResolve&&window.__zkXhrResolve({req_id},{status},{body_json},{err_json});");
            exec_js(&wv, &js);
        }
    }

    pub fn process_failed_count(&self) -> u64 {
        self.shared
            .lock()
            .map(|s| s.process_failed_count.load(Ordering::Relaxed))
            .unwrap_or(0)
    }

    pub fn execute_js(&self, tab_id: TabId, js: &str) {
        if let Some(wv) = self.webview_for(tab_id) {
            exec_js(&wv, js);
        }
    }

    pub fn close_tab(&mut self, tab_id: TabId) {
        let removed = if let Ok(mut s) = self.shared.lock() {
            s.creating_tabs.remove(&tab_id);
            s.closing_tabs.insert(tab_id);
            s.detached_tabs.remove(&tab_id);
            s.suspended_tabs.remove(&tab_id);
            s.tab_volumes.remove(&tab_id);
            s.tab_muted.remove(&tab_id);
            s.tab_themes.remove(&tab_id);
            s.tabs.remove(&tab_id)
        } else {
            None
        };
        if let Some(entry) = removed {
            unsafe {
                let _ = entry.controller.Close();
                if let Some(h) = entry.overlay_host {
                    let _ = DestroyWindow(h);
                }
            }
        }
        if let Ok(mut s) = self.shared.lock() {
            s.closing_tabs.remove(&tab_id);
        }
        if self.active_tab == Some(tab_id) {
            self.active_tab = None;
        }
        if self.last_secondary_tab == Some(tab_id) {
            self.last_secondary_tab = None;
            self.last_secondary_bounds = None;
        }
        if self.last_overlay_tab == Some(tab_id) {
            self.last_overlay_tab = None;
            self.last_overlay_bounds = None;
        }
        let _ = self.event_tx.send(EngineEvent::TabClosed { tab_id });
    }

    fn webview_for(&self, tab_id: TabId) -> Option<ICoreWebView2> {
        self.shared
            .lock()
            .ok()
            .and_then(|s| s.tabs.get(&tab_id).map(|e| e.webview.clone()))
    }

    fn controller_for(&self, tab_id: TabId) -> Option<ICoreWebView2Controller> {
        self.shared
            .lock()
            .ok()
            .and_then(|s| s.tabs.get(&tab_id).map(|e| e.controller.clone()))
    }

    pub fn navigate(&self, tab_id: TabId, url: &str) {
        if let Some(wv) = self.webview_for(tab_id) {
            unsafe {
                let _ = wv.Navigate(&HSTRING::from(url));
            }
        }
    }

    pub fn go_back(&self, tab_id: TabId) {
        if let Some(wv) = self.webview_for(tab_id) {
            unsafe {
                let _ = wv.GoBack();
            }
        }
    }

    pub fn go_forward(&self, tab_id: TabId) {
        if let Some(wv) = self.webview_for(tab_id) {
            unsafe {
                let _ = wv.GoForward();
            }
        }
    }

    pub fn reload(&self, tab_id: TabId) {
        if let Some(wv) = self.webview_for(tab_id) {
            unsafe {
                let _ = wv.Reload();
            }
        }
    }

    pub fn stop(&self, tab_id: TabId) {
        if let Some(wv) = self.webview_for(tab_id) {
            unsafe {
                let _ = wv.Stop();
            }
        }
    }

    pub fn set_browser_focus(&self, tab_id: TabId, focused: bool) {
        if focused {
            if let Some(ctrl) = self.controller_for(tab_id) {
                unsafe {
                    let _ = ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
            }
        }
    }

    pub fn set_tab_audio(&mut self, tab_id: TabId, volume: f32, muted: bool) {
        let clamped = volume.clamp(0.0, 1.0);
        if let Ok(mut s) = self.shared.lock() {
            s.tab_volumes.insert(tab_id, clamped);
            s.tab_muted.insert(tab_id, muted);
        }
        if let Some(wv) = self.webview_for(tab_id) {
            if let Ok(wv8) = wv.cast::<ICoreWebView2_8>() {
                unsafe {
                    let _ = wv8.SetIsMuted(muted);
                }
            }
            let js = format!("window.__zynknVol = {clamped:.3}; if(window.__zynknApplyVol) window.__zynknApplyVol();");
            exec_js(&wv, &js);
        }
    }

    pub fn toggle_media_play_pause(&self, tab_id: TabId) {
        if let Some(wv) = self.webview_for(tab_id) {
            exec_js(
                &wv,
                "(function(){const m=[...document.querySelectorAll('video,audio')].find(x=>!x.paused&&x.readyState>0)||document.querySelector('video,audio');if(!m)return;if(m.paused)m.play().catch(()=>{});else m.pause();if(window.__zynknEmitMedia)setTimeout(window.__zynknEmitMedia,80);})();",
            );
        }
    }

    pub fn seek_media_by(&self, tab_id: TabId, delta_secs: f64) {
        if let Some(wv) = self.webview_for(tab_id) {
            exec_js(
                &wv,
                &format!(
                    "(function(){{const m=[...document.querySelectorAll('video,audio')].find(x=>x.readyState>0);if(!m)return;try{{m.currentTime=Math.max(0,(m.currentTime||0)+({delta_secs}));}}catch(_){{}}if(window.__zynknEmitMedia)setTimeout(window.__zynknEmitMedia,80);}})();"
                ),
            );
        }
    }

    pub fn set_page_theme(&mut self, tab_id: TabId, mode: PageThemeMode) {
        if let Ok(mut s) = self.shared.lock() {
            s.tab_themes.insert(tab_id, mode);
        }
        if let Some(wv) = self.webview_for(tab_id) {
            exec_js(&wv, &build_theme_js(mode));
        }
    }

    pub fn translate_tab(&self, tab_id: TabId, current_url: &str, target_lang: &str) {
        if !(current_url.starts_with("http://") || current_url.starts_with("https://")) {
            return;
        }
        let encoded = url_encode(current_url);
        let translate_url = format!(
            "https://translate.google.com/translate?sl=auto&tl={target_lang}&u={encoded}"
        );
        self.navigate(tab_id, &translate_url);
    }

    pub fn start_in_place_translate(&self, tab_id: TabId, target_lang: &str) {
        if let Some(wv) = self.webview_for(tab_id) {
            exec_js(&wv, &build_translate_start_js(target_lang, true));
        }
    }

    pub fn apply_translation_batch(&self, tab_id: TabId, offset: usize, translated: &[String]) {
        if let Some(wv) = self.webview_for(tab_id) {
            if let Ok(arr_json) = serde_json::to_string(translated) {
                exec_js(
                    &wv,
                    &format!("if (window.__zynknApplyTrBatch) window.__zynknApplyTrBatch({offset}, {arr_json});"),
                );
            }
        }
    }

    pub fn restore_original_page(&self, tab_id: TabId) {
        if let Some(wv) = self.webview_for(tab_id) {
            exec_js(&wv, "if (window.__zynknRestoreOrig) window.__zynknRestoreOrig();");
        }
    }

    pub fn edit_command(&self, tab_id: TabId, cmd: &str) {
        if let Some(wv) = self.webview_for(tab_id) {
            let js = match cmd {
                "copy" => "document.execCommand('copy');",
                "cut" => "document.execCommand('cut');",
                "paste" => "navigator.clipboard?.readText?.().then(t=>document.execCommand('insertText',false,t)).catch(()=>{});",
                "select_all" => "document.execCommand('selectAll');",
                "undo" => "document.execCommand('undo');",
                "redo" => "document.execCommand('redo');",
                _ => return,
            };
            exec_js(&wv, js);
        }
    }

    pub fn inspect_element_at(&self, tab_id: TabId, _x: i32, _y: i32) {
        if let Some(wv) = self.webview_for(tab_id) {
            unsafe {
                let _ = wv.OpenDevToolsWindow();
            }
        }
    }

    pub fn toggle_dev_tools(&self, tab_id: TabId, _parent: NativeParentHandle) -> bool {
        if let Some(wv) = self.webview_for(tab_id) {
            unsafe {
                let _ = wv.OpenDevToolsWindow();
            }
            return true;
        }
        false
    }

    pub fn capture_tab_snapshot(&self, tab_id: TabId) {
        let Some(wv) = self.webview_for(tab_id) else {
            return;
        };
        let tx = self.event_tx.clone();
        unsafe {
            // Capture lightweight JPEG preview directly into an in-memory COM stream.
            if let Ok(stream) = windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal(
                windows::Win32::Foundation::HGLOBAL::default(),
                true,
            ) {
                let stream_cb = stream.clone();
                let handler = CapturePreviewCompletedHandler::create(Box::new(move |hr| {
                    if hr.is_ok() {
                        if let Some(bytes) = read_com_stream(&stream_cb) {
                            if !bytes.is_empty() {
                                let _ = tx.send(EngineEvent::TabThumbnailReady {
                                    tab_id,
                                    jpeg_bytes: bytes,
                                });
                            }
                        }
                    }
                    Ok(())
                }));
                let _ = wv.CapturePreview(
                    webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG,
                    &stream,
                    &handler,
                );
            }
        }
    }

    pub fn reset_favicon_cache_flags(&self) {
        if let Ok(mut s) = self.shared.lock() {
            s.fetched_favicon_domains.clear();
        }
    }

    pub fn cancel_download(&self, id: u32) {
        if let Ok(s) = self.shared.lock() {
            if let Ok(mut c) = s.canceled_downloads.lock() {
                c.insert(id);
            }
        }
    }

    pub fn set_downloads_dir(&self, dir: PathBuf) {
        if let Ok(mut s) = self.shared.lock() {
            s.downloads_dir = dir;
        }
    }

    pub fn request_pip(&self, tab_id: TabId) {
        if let Some(wv) = self.webview_for(tab_id) {
            exec_js(&wv, PIP_JS);
        }
    }

    pub fn force_resize_active(&self) {
        if let Some(id) = self.active_tab {
            self.set_tab_visibility(id, true, self.last_bounds, false);
        }
        if let (Some(sec), Some(b)) = (self.last_secondary_tab, self.last_secondary_bounds) {
            self.set_tab_visibility(sec, true, b, false);
        }
        if let (Some(ov), Some(b)) = (self.last_overlay_tab, self.last_overlay_bounds) {
            self.set_tab_visibility(ov, true, b, true);
        }
    }

    pub fn set_shield_enabled(&self, enabled: bool) {
        if let Ok(s) = self.shared.lock() {
            s.shield_enabled.store(enabled, Ordering::Relaxed);
        }
    }

    pub fn set_phishing_shield_enabled(&self, enabled: bool) {
        if let Ok(s) = self.shared.lock() {
            s.phishing_shield_enabled.store(enabled, Ordering::Relaxed);
        }
    }

    pub fn phishing_db_count(&self) -> usize {
        self.shared
            .lock()
            .ok()
            .and_then(|s| s.phishing_db.lock().ok().map(|d| d.len()))
            .unwrap_or(0)
    }

    pub fn reload_phishing_db(&self, profile_dir: &Path) -> usize {
        let fresh = PhishingDb::load(profile_dir);
        let count = fresh.len();
        if let Ok(s) = self.shared.lock() {
            if let Ok(mut db) = s.phishing_db.lock() {
                *db = fresh;
            }
        }
        count
    }

    pub fn get_site_security_stats(&self, domain: &str) -> (u64, u64) {
        let dom = domain.trim().to_ascii_lowercase();
        let Ok(s) = self.shared.lock() else {
            return (0, 0);
        };
        let blocked = s
            .blocked_by_domain
            .lock()
            .ok()
            .and_then(|m| m.get(&dom).copied())
            .unwrap_or(0);
        let pruned = s
            .pruned_3pc_by_domain
            .lock()
            .ok()
            .and_then(|m| m.get(&dom).copied())
            .unwrap_or(0);
        (blocked, pruned)
    }

    pub fn allow_phishing_domain(&self, domain: &str, profile_dir: &Path) {
        if let Ok(s) = self.shared.lock() {
            if let Ok(mut db) = s.phishing_db.lock() {
                db.allow_domain(domain, profile_dir);
            }
        }
    }

    /// Forgetful Browsing: deletes cookies on exit for every domain not matching `allowlist`.
    pub fn clear_forgetful_cookies_except(&self, allowlist: &[String]) {
        let wv = self
            .shared
            .lock()
            .ok()
            .and_then(|s| s.tabs.values().next().map(|e| e.webview.clone()));
        let Some(wv) = wv else {
            return;
        };
        let Ok(wv2) = wv.cast::<ICoreWebView2_2>() else {
            return;
        };
        let Ok(cm) = (unsafe { wv2.CookieManager() }) else {
            return;
        };
        let allow: Vec<String> = allowlist
            .iter()
            .map(|d| d.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|d| !d.is_empty())
            .collect();
        let (done_tx, done_rx) = mpsc::channel::<()>();
        let done_tx_timeout = done_tx.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(600));
            let _ = done_tx_timeout.send(());
        });
        let cm_cb = cm.clone();
        let handler = GetCookiesCompletedHandler::create(Box::new(move |hr, list| {
            if hr.is_ok() {
                if let Some(list) = list {
                    let mut count = 0u32;
                    let _ = unsafe { list.Count(&mut count) };
                    for i in 0..count {
                        if let Ok(cookie) = unsafe { list.GetValueAtIndex(i) } {
                            let mut dom_pw = PWSTR::null();
                            let dom = if unsafe { cookie.Domain(&mut dom_pw) }.is_ok() {
                                take_pwstr(dom_pw)
                                    .trim()
                                    .trim_start_matches('.')
                                    .to_ascii_lowercase()
                            } else {
                                String::new()
                            };
                            let keep = allow
                                .iter()
                                .any(|a| dom == *a || dom.ends_with(&format!(".{a}")));
                            if !keep {
                                unsafe {
                                    let _ = cm_cb.DeleteCookie(&cookie);
                                }
                            }
                        }
                    }
                }
            }
            let _ = done_tx.send(());
            Ok(())
        }));
        unsafe {
            let _ = cm.GetCookies(w!(""), &handler);
        }
        let _ = wait_with_pump(done_rx);
    }

    pub fn set_https_only_enabled(&self, enabled: bool) {
        if let Ok(s) = self.shared.lock() {
            s.https_only_enabled.store(enabled, Ordering::Relaxed);
        }
    }

    pub fn blocked_requests_count(&self) -> u64 {
        self.shared
            .lock()
            .map(|s| s.blocked_requests.load(Ordering::Relaxed))
            .unwrap_or(0)
    }

    pub fn set_disabled_extensions(&self, disabled: HashSet<String>) {
        if let Ok(mut s) = self.shared.lock() {
            s.disabled_extensions = disabled;
        }
    }

    pub fn reload_extensions(&self) -> Vec<LoadedExtension> {
        if let Ok(mut s) = self.shared.lock() {
            let exts = load_extensions(&s.extensions_dir);
            s.extensions = exts.clone();
            exts
        } else {
            Vec::new()
        }
    }

    pub fn extensions_dir(&self) -> PathBuf {
        self.shared
            .lock()
            .map(|s| s.extensions_dir.clone())
            .unwrap_or_else(|_| PathBuf::from(".zynkn-profile/extensions"))
    }

    pub fn begin_shutdown(&mut self) {
        let entries: Vec<TabEntry> = if let Ok(mut s) = self.shared.lock() {
            s.shutting_down = true;
            s.tabs.drain().map(|(_, v)| v).collect()
        } else {
            Vec::new()
        };
        for entry in entries {
            unsafe {
                let _ = entry.controller.Close();
                if let Some(h) = entry.overlay_host {
                    if IsWindow(Some(h)).as_bool() {
                        let _ = DestroyWindow(h);
                    }
                }
            }
        }
    }

    pub fn is_shutdown_ready(&self) -> bool {
        self.shared
            .lock()
            .map(|s| s.tabs.is_empty())
            .unwrap_or(true)
    }

    pub fn finish_shutdown(&mut self, _force: bool) {
        self.shut_down = true;
    }

    pub fn shutdown(&mut self) {
        if self.shut_down {
            return;
        }
        self.begin_shutdown();
        self.finish_shutdown(false);
    }
}

impl Drop for WebView2Engine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Shared handle for spawning detached ZynkN windows sharing cookies & GPU runtime.
#[derive(Clone)]
pub struct DetachedLauncher {
    shared: Arc<Mutex<SharedState>>,
}

impl DetachedLauncher {
    pub fn attach(
        &self,
        tab_id: TabId,
        parent: NativeParentHandle,
        bounds: SurfaceBounds,
        url: &str,
    ) -> (DetachedBrowser, Receiver<EngineEvent>) {
        let (tx, rx) = mpsc::channel();
        if let Ok(mut s) = self.shared.lock() {
            s.detached_tabs.insert(tab_id);
            s.creating_tabs.insert(tab_id);
        }
        create_tab_controller(self.shared.clone(), tx, tab_id, parent, bounds, url, false);
        (
            DetachedBrowser {
                tab_id,
                shared: self.shared.clone(),
            },
            rx,
        )
    }
}

#[derive(Clone)]
pub struct DetachedBrowser {
    pub tab_id: TabId,
    shared: Arc<Mutex<SharedState>>,
}

impl DetachedBrowser {
    fn get_pair(&self) -> Option<(ICoreWebView2Controller, ICoreWebView2)> {
        self.shared
            .lock()
            .ok()
            .and_then(|s| s.tabs.get(&self.tab_id).map(|e| (e.controller.clone(), e.webview.clone())))
    }

    pub fn resize(&self, bounds: SurfaceBounds) {
        if let Some((ctrl, wv)) = self.get_pair() {
            apply_controller_state(&ctrl, &wv, None, true, bounds, false);
        }
    }

    pub fn navigate(&self, url: &str) {
        if let Some((_, wv)) = self.get_pair() {
            unsafe {
                let _ = wv.Navigate(&HSTRING::from(url));
            }
        }
    }

    pub fn go_back(&self) {
        if let Some((_, wv)) = self.get_pair() {
            unsafe {
                let _ = wv.GoBack();
            }
        }
    }

    pub fn go_forward(&self) {
        if let Some((_, wv)) = self.get_pair() {
            unsafe {
                let _ = wv.GoForward();
            }
        }
    }

    pub fn reload(&self) {
        if let Some((_, wv)) = self.get_pair() {
            unsafe {
                let _ = wv.Reload();
            }
        }
    }

    pub fn stop(&self) {
        if let Some((_, wv)) = self.get_pair() {
            unsafe {
                let _ = wv.Stop();
            }
        }
    }

    pub fn set_focus(&self, focused: bool) {
        if focused {
            if let Some((ctrl, _)) = self.get_pair() {
                unsafe {
                    let _ = ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
            }
        }
    }

    pub fn set_theme(&self, mode: PageThemeMode) {
        if let Some((_, wv)) = self.get_pair() {
            exec_js(&wv, &build_theme_js(mode));
        }
    }

    pub fn set_muted(&self, muted: bool) {
        if let Some((_, wv)) = self.get_pair() {
            if let Ok(wv8) = wv.cast::<ICoreWebView2_8>() {
                unsafe {
                    let _ = wv8.SetIsMuted(muted);
                }
            }
        }
    }

    pub fn toggle_dev_tools(&self) {
        if let Some((_, wv)) = self.get_pair() {
            unsafe {
                let _ = wv.OpenDevToolsWindow();
            }
        }
    }

    pub fn close(&self) {
        let removed = if let Ok(mut s) = self.shared.lock() {
            s.creating_tabs.remove(&self.tab_id);
            s.detached_tabs.remove(&self.tab_id);
            s.tabs.remove(&self.tab_id)
        } else {
            None
        };
        if let Some(entry) = removed {
            unsafe {
                let _ = entry.controller.Close();
            }
        }
    }
}

/// Persists ZynkN's DoH configuration directly inside `<user_data_dir>/EBWebView/Local State`
/// because Edge WebView2 ignores `--dns-over-https-mode` / `--dns-over-https-templates` CLI flags.
/// Scoped strictly to ZynkN's own `UserDataFolder` (never touches system Edge policies).
fn apply_doh_to_local_state(user_data_dir: &Path, provider: zynkn_core::DohProvider) {
    let eb_dir = user_data_dir.join("EBWebView");
    let _ = std::fs::create_dir_all(&eb_dir);
    let ls_path = eb_dir.join("Local State");
    let mut root: serde_json::Value = std::fs::read_to_string(&ls_path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .filter(|v: &serde_json::Value| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}));

    let doh_obj = match provider.template() {
        Some(tpl) => serde_json::json!({
            "mode": "secure",
            "templates": tpl
        }),
        None => serde_json::json!({
            "mode": "automatic",
            "templates": ""
        }),
    };
    if let Some(map) = root.as_object_mut() {
        map.insert("dns_over_https".to_string(), doh_obj);
    }
    if let Ok(serialized) = serde_json::to_string(&root) {
        let tmp = eb_dir.join("Local State.zynkn.tmp");
        if std::fs::write(&tmp, serialized).is_ok() {
            let _ = std::fs::rename(&tmp, &ls_path);
        }
    }
}

fn create_shared_environment(
    user_data_dir: &Path,
    net_cfg: &crate::NetworkPrivacyConfig,
) -> Result<ICoreWebView2Environment> {
    apply_doh_to_local_state(user_data_dir, net_cfg.doh_provider);
    let options = webview2_com::CoreWebView2EnvironmentOptions::default();
    let mut features = vec!["HighEfficiencyModeAvailable"];
    if net_cfg.block_third_party_cookies {
        features.push("ThirdPartyStoragePartitioning");
        features.push("TrackingProtection3pcd");
    }
    let mut args = vec![
        "--lang=es".to_string(),
        "--disable-background-networking".to_string(),
        format!("--enable-features={}", features.join(",")),
    ];
    if !net_cfg.hardware_acceleration {
        args.push("--disable-gpu".to_string());
        args.push("--disable-gpu-compositing".to_string());
    }
    if let Some(valid_proxy) = zynkn_core::validate_proxy_url(&net_cfg.proxy_url) {
        args.push(format!("--proxy-server={valid_proxy}"));
    } else if !net_cfg.proxy_url.trim().is_empty() {
        tracing::warn!("Ignoring invalid proxy_url to prevent Chromium CLI flag injection");
    }
    unsafe {
        options.set_additional_browser_arguments(args.join(" "));
        options.set_language("es".to_string());
        options.set_are_browser_extensions_enabled(net_cfg.chrome_extensions_enabled);
    }
    let opts_iface: ICoreWebView2EnvironmentOptions = options.into();
    let (tx, rx) = mpsc::channel::<Result<ICoreWebView2Environment>>();
    let handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |hr, env| {
        if hr.is_ok() {
            if let Some(e) = env {
                let _ = tx.send(Ok(e));
                return Ok(());
            }
        }
        let _ = tx.send(Err(anyhow::anyhow!("CreateCoreWebView2Environment failed: {:?}", hr)));
        Ok(())
    }));
    let data_dir_h = HSTRING::from(user_data_dir.to_string_lossy().as_ref());
    unsafe {
        CreateCoreWebView2EnvironmentWithOptions(None, &data_dir_h, &opts_iface, &handler)
            .context("CreateCoreWebView2EnvironmentWithOptions failed")?;
    }
    wait_with_pump(rx)
        .map_err(|e| anyhow::anyhow!("WebView2 environment wait failed: {e}"))?
}

fn create_tab_controller(
    shared: Arc<Mutex<SharedState>>,
    event_tx: Sender<EngineEvent>,
    tab_id: TabId,
    parent: NativeParentHandle,
    bounds: SurfaceBounds,
    initial_url: &str,
    is_overlay: bool,
) {
    let env_lookup = shared.lock().ok().map(|s| {
        let slug = s.tab_containers.get(&tab_id).cloned().unwrap_or_default();
        if slug.is_empty() {
            (slug, s.env.clone(), None, None)
        } else if let Some(cached) = s.container_envs.get(&slug) {
            (slug, Some(cached.clone()), None, None)
        } else {
            (
                slug.clone(),
                None,
                Some(s.user_data_root.join("containers").join(&slug)),
                Some(s.net_cfg_snapshot.clone()),
            )
        }
    });
    let env = match env_lookup {
        Some((_, Some(e), _, _)) => e,
        Some((slug, None, Some(dir), Some(cfg))) => {
            let _ = std::fs::create_dir_all(&dir);
            match create_shared_environment(&dir, &cfg) {
                Ok(created) => {
                    if let Ok(mut s) = shared.lock() {
                        s.container_envs.insert(slug, created.clone());
                    }
                    created
                }
                Err(err) => {
                    tracing::warn!("Container env '{slug}' failed ({err}), falling back to default");
                    match shared.lock().ok().and_then(|s| s.env.clone()) {
                        Some(e) => e,
                        None => return,
                    }
                }
            }
        }
        _ => return,
    };
    let parent_hwnd = HWND(parent.0 as *mut _);
    // Overlay tabs (Glance / Dock Side Panel) get a dedicated child HWND so HWND_TOP always works!
    let overlay_host = if is_overlay {
        unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
                bounds.x,
                bounds.y,
                bounds.width.max(1),
                bounds.height.max(1),
                Some(parent_hwnd),
                None,
                None,
                None,
            )
            .ok()
        }
    } else {
        None
    };
    let host_hwnd = overlay_host.unwrap_or(parent_hwnd);
    let url_owned = initial_url.to_string();
    let is_incognito = shared
        .lock()
        .map(|s| s.incognito_tabs.contains(&tab_id))
        .unwrap_or(false);

    let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |hr, ctrl| {
        if hr.is_err() {
            if let Ok(mut s) = shared.lock() {
                s.creating_tabs.remove(&tab_id);
            }
            if let Some(h) = overlay_host {
                unsafe { let _ = DestroyWindow(h); }
            }
            tracing::warn!("WebView2 controller creation failed for {:?}: {:?}", tab_id, hr);
            return Ok(());
        }
        let Some(controller) = ctrl else {
            return Ok(());
        };
        let Ok(webview) = (unsafe { controller.CoreWebView2() }) else {
            return Ok(());
        };

        // Check if tab was already closed or app is shutting down.
        let cancel_now = shared
            .lock()
            .map(|s| s.shutting_down || s.closing_tabs.contains(&tab_id))
            .unwrap_or(false);
        if cancel_now {
            unsafe {
                let _ = controller.Close();
                if let Some(h) = overlay_host {
                    let _ = DestroyWindow(h);
                }
            }
            return Ok(());
        }

        // Settings & dark background (no white flash!)
        unsafe {
            if let Ok(settings) = webview.Settings() {
                let _ = settings.SetIsStatusBarEnabled(false);
                let _ = settings.SetAreDefaultContextMenusEnabled(true);
                let _ = settings.SetAreDevToolsEnabled(true);
                let _ = settings.SetIsBuiltInErrorPageEnabled(false);
                if let Ok(settings4) = settings.cast::<ICoreWebView2Settings4>() {
                    let _ = settings4.SetIsPasswordAutosaveEnabled(false);
                    let _ = settings4.SetIsGeneralAutofillEnabled(false);
                }
            }
            if let Ok(ctrl2) = controller.cast::<ICoreWebView2Controller2>() {
                let _ = ctrl2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                    A: 255,
                    R: 14,
                    G: 16,
                    B: 21,
                });
            }
            if let Ok(wv13) = webview.cast::<ICoreWebView2_13>() {
                if let Ok(profile) = wv13.Profile() {
                    let _ = profile.SetPreferredColorScheme(COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK);
                }
            }
            let _ = webview.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(WV2_INIT_WATCHER_JS),
                None,
            );
            let gpu_on = shared
                .lock()
                .map(|s| s.boot_hardware_accel)
                .unwrap_or(true);
            if !gpu_on {
                let _ = webview.AddScriptToExecuteOnDocumentCreated(
                    &HSTRING::from(GPU_HEALTH_PROBE_JS),
                    None,
                );
            }
        }

        wire_webview_events(&shared, &event_tx, tab_id, &controller, &webview);

        let (visible, target_bounds) = if let Ok(mut s) = shared.lock() {
            s.creating_tabs.remove(&tab_id);
            let is_det = s.detached_tabs.contains(&tab_id);
            let (vis, b) = if is_det {
                (true, bounds)
            } else if is_overlay && s.pending_overlay.is_some_and(|(id, _)| id == tab_id) {
                (true, s.pending_overlay.unwrap().1)
            } else if s.pending_visible == Some(tab_id) {
                (true, s.pending_bounds)
            } else if let Some((sid, sb)) = s.pending_split {
                if sid == tab_id {
                    (true, sb)
                } else {
                    (false, s.pending_bounds)
                }
            } else {
                (false, s.pending_bounds)
            };
            s.tabs.insert(
                tab_id,
                TabEntry {
                    controller: controller.clone(),
                    webview: webview.clone(),
                    overlay_host,
                },
            );
            (vis, b)
        } else {
            (true, bounds)
        };

        apply_controller_state(&controller, &webview, overlay_host, visible, target_bounds, is_overlay);
        if !url_owned.is_empty() {
            unsafe {
                let _ = webview.Navigate(&HSTRING::from(url_owned.as_str()));
            }
        }
        let _ = event_tx.send(EngineEvent::TabCreated { tab_id });
        Ok(())
    }));

    if is_incognito {
        if let Ok(env10) = env.cast::<ICoreWebView2Environment10>() {
            if let Ok(opts) = unsafe { env10.CreateCoreWebView2ControllerOptions() } {
                unsafe {
                    let _ = opts.SetIsInPrivateModeEnabled(true);
                    let _ = env10.CreateCoreWebView2ControllerWithOptions(host_hwnd, &opts, &handler);
                }
                return;
            }
        }
    }
    unsafe {
        let _ = env.CreateCoreWebView2Controller(host_hwnd, &handler);
    }
}

fn wire_webview_events(
    shared: &Arc<Mutex<SharedState>>,
    event_tx: &Sender<EngineEvent>,
    tab_id: TabId,
    controller: &ICoreWebView2Controller,
    webview: &ICoreWebView2,
) {
    let mut token = 0i64;

    // SourceChanged -> AddressChanged
    {
        let tx = event_tx.clone();
        let h = SourceChangedEventHandler::create(Box::new(move |wv, _| {
            if let Some(wv) = wv {
                let mut uri = PWSTR::null();
                if unsafe { wv.Source(&mut uri) }.is_ok() {
                    let s = take_pwstr(uri);
                    let _ = tx.send(EngineEvent::AddressChanged { tab_id, url: s });
                }
            }
            Ok(())
        }));
        unsafe { let _ = webview.add_SourceChanged(&h, &mut token); }
    }

    // DocumentTitleChanged -> TitleChanged
    {
        let tx = event_tx.clone();
        let h = DocumentTitleChangedEventHandler::create(Box::new(move |wv, _| {
            if let Some(wv) = wv {
                let mut title = PWSTR::null();
                if unsafe { wv.DocumentTitle(&mut title) }.is_ok() {
                    let s = take_pwstr(title);
                    if !s.is_empty() {
                        let _ = tx.send(EngineEvent::TitleChanged { tab_id, title: s });
                    }
                }
            }
            Ok(())
        }));
        unsafe { let _ = webview.add_DocumentTitleChanged(&h, &mut token); }
    }

    // Track the most recent top-level navigation URL so error pages show the true failed URL.
    let last_nav_url: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));

    // NavigationStarting -> Loading + HTTPS upgrade + IDN warning
    {
        let tx = event_tx.clone();
        let sh = shared.clone();
        let nav_url_slot = last_nav_url.clone();
        let h = NavigationStartingEventHandler::create(Box::new(move |wv, args| {
            let (Some(wv), Some(args)) = (wv, args) else {
                return Ok(());
            };
            let mut uri = PWSTR::null();
            let url = if unsafe { args.Uri(&mut uri) }.is_ok() {
                take_pwstr(uri)
            } else {
                String::new()
            };
            if url.starts_with("http://") || url.starts_with("https://") {
                if let Ok(mut slot) = nav_url_slot.lock() {
                    *slot = url.clone();
                }
            }
            let https_on = sh
                .lock()
                .map(|s| s.https_only_enabled.load(Ordering::Relaxed))
                .unwrap_or(false);
            if https_on && should_upgrade_https(&url) {
                let upgraded = format!("https://{}", &url["http://".len()..]);
                unsafe {
                    let _ = args.SetCancel(true);
                    let _ = wv.Navigate(&HSTRING::from(upgraded.as_str()));
                }
                return Ok(());
            }
            if url.starts_with("http://") || url.starts_with("https://") {
                let phishing_on = sh
                    .lock()
                    .map(|s| s.phishing_shield_enabled.load(Ordering::Relaxed))
                    .unwrap_or(true);
                if phishing_on {
                    let verdict = sh
                        .lock()
                        .ok()
                        .and_then(|s| s.phishing_db.lock().ok().map(|db| db.check_url(&url)));
                    if let Some(v) = verdict.filter(|v| v.is_blocked()) {
                        let reason = v.reason().unwrap_or_default();
                        let html = build_error_page_html(
                            ErrorPageKind::PhishingBlocked,
                            &url,
                            &reason,
                        );
                        unsafe {
                            let _ = args.SetCancel(true);
                            let _ = wv.NavigateToString(&HSTRING::from(html.as_str()));
                        }
                        let _ = tx.send(EngineEvent::SecurityWarning {
                            tab_id,
                            kind: "phishing".to_string(),
                            domain: extract_domain_raw(&url),
                            detail: reason,
                        });
                        return Ok(());
                    }
                }
            }
            if !zynkn_core::is_safe_navigation_url(&url) {
                unsafe {
                    let _ = args.SetCancel(true);
                }
                return Ok(());
            }
            if let Some(idn_detail) = detect_suspicious_idn(&url) {
                let _ = tx.send(EngineEvent::SecurityWarning {
                    tab_id,
                    kind: "idn".to_string(),
                    domain: extract_domain_raw(&url),
                    detail: idn_detail,
                });
            }
            let mut can_back_b = BOOL::default();
            let mut can_fwd_b = BOOL::default();
            let can_back = unsafe { wv.CanGoBack(&mut can_back_b) }.is_ok() && can_back_b.as_bool();
            let can_fwd = unsafe { wv.CanGoForward(&mut can_fwd_b) }.is_ok() && can_fwd_b.as_bool();
            let _ = tx.send(EngineEvent::LoadingStateChanged {
                tab_id,
                is_loading: true,
                can_go_back: can_back,
                can_go_forward: can_fwd,
            });
            Ok(())
        }));
        unsafe { let _ = webview.add_NavigationStarting(&h, &mut token); }
    }

    // NavigationCompleted -> Loading false + cosmic error pages (offline/DNS/TLS/404/5xx) + theme + extensions
    {
        let tx = event_tx.clone();
        let sh = shared.clone();
        let nav_url_slot = last_nav_url.clone();
        let h = NavigationCompletedEventHandler::create(Box::new(move |wv, args| {
            let Some(wv) = wv else { return Ok(()) };
            let mut can_back_b = BOOL::default();
            let mut can_fwd_b = BOOL::default();
            let can_back = unsafe { wv.CanGoBack(&mut can_back_b) }.is_ok() && can_back_b.as_bool();
            let can_fwd = unsafe { wv.CanGoForward(&mut can_fwd_b) }.is_ok() && can_fwd_b.as_bool();
            let _ = tx.send(EngineEvent::LoadingStateChanged {
                tab_id,
                is_loading: false,
                can_go_back: can_back,
                can_go_forward: can_fwd,
            });
            let mut uri = PWSTR::null();
            let page_url = if unsafe { wv.Source(&mut uri) }.is_ok() {
                take_pwstr(uri)
            } else {
                String::new()
            };

            // 1. Network / DNS / Offline / Timeout / TLS failures -> custom self-contained ZynkN page
            if let Some(args) = args.as_ref() {
                let mut ok_b = BOOL::from(true);
                let _ = unsafe { args.IsSuccess(&mut ok_b) };
                if !ok_b.as_bool() {
                    let mut err_status = webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_WEB_ERROR_STATUS::default();
                    let _ = unsafe { args.WebErrorStatus(&mut err_status) };
                    if err_status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                        let failed_url = nav_url_slot
                            .lock()
                            .ok()
                            .map(|s| s.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| page_url.clone());
                        if failed_url.starts_with("http://") || failed_url.starts_with("https://") {
                            let (kind, code_lbl) = if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED
                                || err_status == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED
                            {
                                (ErrorPageKind::Offline, "ERR_INTERNET_DISCONNECTED")
                            } else if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED {
                                (ErrorPageKind::DnsNotFound, "ERR_NAME_NOT_RESOLVED")
                            } else if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT {
                                (ErrorPageKind::Timeout, "ERR_CONNECTION_TIMED_OUT")
                            } else if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_REDIRECT_FAILED {
                                (ErrorPageKind::RedirectLoop, "ERR_TOO_MANY_REDIRECTS")
                            } else if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT {
                                (ErrorPageKind::CannotConnect, "ERR_CONNECTION_REFUSED")
                            } else if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_RESET {
                                (ErrorPageKind::CannotConnect, "ERR_CONNECTION_RESET")
                            } else if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE {
                                (ErrorPageKind::CannotConnect, "ERR_ADDRESS_UNREACHABLE")
                            } else if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_ERROR_HTTP_INVALID_SERVER_RESPONSE {
                                (ErrorPageKind::CannotConnect, "ERR_INVALID_HTTP_RESPONSE")
                            } else if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT {
                                (ErrorPageKind::TlsBlocked, "ERR_CERT_COMMON_NAME_INVALID")
                            } else if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED {
                                (ErrorPageKind::TlsBlocked, "ERR_CERT_DATE_INVALID")
                            } else if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED {
                                (ErrorPageKind::TlsBlocked, "ERR_CERT_REVOKED")
                            } else if err_status == COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID
                                || err_status == COREWEBVIEW2_WEB_ERROR_STATUS_CLIENT_CERTIFICATE_CONTAINS_ERRORS
                            {
                                (ErrorPageKind::TlsBlocked, "ERR_CERT_INVALID")
                            } else {
                                (ErrorPageKind::Generic(err_status.0), "ERR_NETWORK_ERROR")
                            };
                            let html = build_error_page_html(kind, &failed_url, code_lbl);
                            unsafe {
                                let _ = wv.NavigateToString(&HSTRING::from(html.as_str()));
                            }
                            return Ok(());
                        }
                    }
                } else if page_url.starts_with("http://") || page_url.starts_with("https://") {
                    // 2. HTTP 404 / 403 / 401 / 429 / 5xx -> sleek Shadow DOM overlay (bare-only on 4xx, with "Ver original")
                    if let Ok(args2) = args.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                        let mut status_code: i32 = 200;
                        if unsafe { args2.HttpStatusCode(&mut status_code) }.is_ok()
                            && matches!(status_code, 400 | 401 | 403 | 404 | 429 | 500..=599)
                        {
                            let js = build_http_error_overlay_js(status_code as u16, &page_url);
                            exec_js(&wv, &js);
                        }
                    }
                }
            }

            if let Ok(s) = sh.lock() {
                let vol = s.tab_volumes.get(&tab_id).copied().unwrap_or(1.0);
                let theme = s.tab_themes.get(&tab_id).copied().unwrap_or(PageThemeMode::Auto);
                exec_js(&wv, &format!("window.__zynknVol = {vol:.3}; if(window.__zynknApplyVol) window.__zynknApplyVol();"));
                if theme != PageThemeMode::Auto {
                    exec_js(&wv, &build_theme_js(theme));
                }
                if page_url.starts_with("http://") || page_url.starts_with("https://") {
                    if s.shield_enabled.load(Ordering::Relaxed) {
                        let css_json = serde_json::to_string(COSMETIC_SHIELD_CSS).unwrap_or_default();
                        exec_js(&wv, &format!("(function(){{try{{if(!document.getElementById('__zk_shield_css')){{const s=document.createElement('style');s.id='__zk_shield_css';s.textContent={css_json};(document.head||document.documentElement).appendChild(s);}}}}catch(_){{}}}})();"));
                    }
                    if let Some(script) = build_injection_script(&s.extensions, &s.disabled_extensions, &page_url) {
                        exec_js(&wv, &script);
                    }
                }
            }
            Ok(())
        }));
        unsafe { let _ = webview.add_NavigationCompleted(&h, &mut token); }
    }

    // GotFocus -> BrowserFocused
    {
        let tx = event_tx.clone();
        let h = FocusChangedEventHandler::create(Box::new(move |_, _| {
            let _ = tx.send(EngineEvent::BrowserFocused { tab_id });
            Ok(())
        }));
        unsafe { let _ = controller.add_GotFocus(&h, &mut token); }
    }

    // ZoomFactorChanged -> sync Ctrl+Wheel zoom live back to ZynkN's omnibox zoom pill!
    {
        let tx = event_tx.clone();
        let sh = shared.clone();
        let h = ZoomFactorChangedEventHandler::create(Box::new(move |ctrl, _| {
            if let Some(c) = ctrl {
                let mut z = 1.0f64;
                if unsafe { c.ZoomFactor(&mut z) }.is_ok() {
                    if let Ok(mut s) = sh.lock() {
                        s.tab_zooms.insert(tab_id, z);
                    }
                    let _ = tx.send(EngineEvent::ZoomChanged { tab_id, factor: z });
                }
            }
            Ok(())
        }));
        unsafe { let _ = controller.add_ZoomFactorChanged(&h, &mut token); }
    }

    // NewWindowRequested -> OpenUrlInNewTab (except OAuth popups!)
    {
        let tx = event_tx.clone();
        let h = NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut uri = PWSTR::null();
            let url = if unsafe { args.Uri(&mut uri) }.is_ok() {
                take_pwstr(uri)
            } else {
                String::new()
            };
            if (url.starts_with("http://") || url.starts_with("https://")) && !is_oauth_popup_url(&url) {
                unsafe { let _ = args.SetHandled(true); }
                let _ = tx.send(EngineEvent::OpenUrlInNewTab { url });
            }
            Ok(())
        }));
        unsafe { let _ = webview.add_NewWindowRequested(&h, &mut token); }
    }

    // WebMessageReceived -> Origin-gated IPC (blocks UXSS from untrusted web origins!)
    {
        static ACTIVE_TR_THREADS: AtomicUsize = AtomicUsize::new(0);
        const MAX_TR_THREADS: usize = 4;
        const MAX_TR_ITEMS: usize = 256;

        struct TrGuard;
        impl Drop for TrGuard {
            fn drop(&mut self) {
                ACTIVE_TR_THREADS.fetch_sub(1, Ordering::AcqRel);
            }
        }

        let tx = event_tx.clone();
        let sh = shared.clone();
        let h = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut src_pw = PWSTR::null();
            let source_url = if unsafe { args.Source(&mut src_pw) }.is_ok() {
                take_pwstr(src_pw)
            } else {
                String::new()
            };
            let mut raw = PWSTR::null();
            if unsafe { args.TryGetWebMessageAsString(&mut raw) }.is_err() {
                return Ok(());
            }
            let text = take_pwstr(raw);
            if text.len() > 256 * 1024 {
                return Ok(());
            }

            if let Some(url) = text.strip_prefix("__ZYNKN_GLANCE__:") {
                let clean = url.trim().to_string();
                if clean.len() <= 2048
                    && (clean.starts_with("https://") || clean.starts_with("http://"))
                {
                    let _ = tx.send(EngineEvent::GlanceRequested { url: clean });
                }
            } else if let Some(payload) = text.strip_prefix("__ZYNKN_MEDIA__:") {
                if payload.len() <= 128 {
                    let parts: Vec<&str> = payload.split('|').collect();
                    if parts.len() == 6 {
                        let has_media = parts[0] == "1";
                        let playing = parts[1] == "1";
                        let paused = parts[2] == "1";
                        let is_live = parts[3] == "1";
                        let current_secs = parts[4].parse::<f64>().unwrap_or(0.0);
                        let duration_secs = parts[5].parse::<f64>().unwrap_or(0.0);
                        let _ = tx.send(EngineEvent::MediaStateChanged {
                            tab_id,
                            has_media,
                            playing,
                            paused,
                            is_live,
                            current_secs,
                            duration_secs,
                        });
                        let _ = tx.send(EngineEvent::AudioPlayingChanged { tab_id, playing });
                    }
                }
            } else if let Some(json_str) = text.strip_prefix("__ZYNKN_ONB__:") {
                // Privileged: ONLY accepted from the exact local `<profile_dir>/welcome.html`.
                let allowed = sh
                    .lock()
                    .ok()
                    .and_then(|s| s.extensions_dir.parent().map(|p| p.to_path_buf()))
                    .is_some_and(|prof| is_trusted_welcome_source(&source_url, &prof));
                if allowed && json_str.len() <= 8192 {
                    let _ = tx.send(EngineEvent::OnboardingAction {
                        tab_id,
                        json: json_str.to_string(),
                    });
                } else {
                    tracing::warn!(
                        "Blocked untrusted __ZYNKN_ONB__ message from source: {}",
                        extract_domain_raw(&source_url)
                    );
                }
            } else if let Some(ext_msg) = text.strip_prefix("__ZYNKN_EXT__:") {
                // Privileged: ONLY accepted from `<profile_dir>/extensions/<ext_id>/*` matching an
                // installed & enabled extension whose folder ID equals `ext_id`.
                if let Some((ext_id, payload)) = ext_msg.split_once(':') {
                    let trusted = sh.lock().ok().and_then(|s| {
                        let src_ext = extract_trusted_ext_id(&source_url, &s.extensions_dir)?;
                        if src_ext != ext_id.to_ascii_lowercase() {
                            return None;
                        }
                        if s.disabled_extensions.contains(ext_id) {
                            return None;
                        }
                        let exists = s
                            .extensions
                            .iter()
                            .any(|e| e.manifest.id.eq_ignore_ascii_case(ext_id));
                        exists.then_some(())
                    });
                    if trusted.is_some() && payload.len() <= 32 * 1024 {
                        let _ = tx.send(EngineEvent::ExtensionAction {
                            ext_id: ext_id.to_string(),
                            json: payload.to_string(),
                        });
                    } else {
                        tracing::warn!(
                            "Blocked untrusted __ZYNKN_EXT__ message (ext={ext_id}) from source: {source_url}"
                        );
                    }
                }
            } else if let Some(xhr_json) = text.strip_prefix("__ZYNKN_EXT_XHR__:") {
                if xhr_json.len() <= 64 * 1024 {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(xhr_json) {
                        let ext_id = val
                            .get("ext_id")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let req_id = val.get("req_id").and_then(|v| v.as_u64()).unwrap_or(0);
                        let method = val
                            .get("method")
                            .and_then(|v| v.as_str())
                            .unwrap_or("GET")
                            .to_string();
                        let url = val
                            .get("url")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        let body = val
                            .get("body")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string();
                        // Enforce that the calling page actually matches the extension's `@match` rules!
                        let source_allowed = !ext_id.is_empty()
                            && sh.lock().ok().is_some_and(|s| {
                                !s.disabled_extensions.contains(&ext_id)
                                    && s.extensions.iter().any(|e| {
                                        e.manifest.id == ext_id
                                            && e.manifest
                                                .matches
                                                .iter()
                                                .any(|m| url_matches_pattern(&source_url, m))
                                    })
                            });
                        if source_allowed && req_id > 0 && !url.is_empty() {
                            let _ = tx.send(EngineEvent::UserscriptXhrRequest {
                                tab_id,
                                ext_id,
                                req_id,
                                method,
                                url,
                                body,
                            });
                        }
                    }
                }
            } else if let Some(find_msg) = text.strip_prefix("__ZYNKN_FIND__:") {
                if find_msg.len() <= 64 {
                    if let Some((a, t)) = find_msg.split_once('|') {
                        let active = a.parse::<usize>().unwrap_or(0);
                        let total = t.parse::<usize>().unwrap_or(0);
                        let _ = tx.send(EngineEvent::FindResult { tab_id, active, total });
                    }
                }
            } else if let Some(heap_msg) = text.strip_prefix("__ZYNKN_HEAP__:") {
                if heap_msg.len() <= 64 {
                    let parts: Vec<&str> = heap_msg.split('|').collect();
                    if parts.len() >= 2 {
                        let mut js_heap_mb = parts[0].parse::<f64>().unwrap_or(0.0);
                        let nodes = parts[1].parse::<u64>().unwrap_or(0);
                        let has_vid = parts.get(2).is_some_and(|v| *v == "1");
                        if has_vid {
                            // Account for realistic video decode / MSE buffer memory on top of JS heap.
                            js_heap_mb += 110.0;
                        }
                        let _ = tx.send(EngineEvent::TabHeapMetrics {
                            tab_id,
                            js_heap_mb,
                            nodes,
                        });
                    }
                }
            } else if let Some(pt_json) = text.strip_prefix("__ZYNKN_PAGE_TEXT__:") {
                if pt_json.len() <= 96 * 1024 {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(pt_json) {
                        let title = val
                            .get("title")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .chars()
                            .take(300)
                            .collect::<String>();
                        let url = val
                            .get("url")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .chars()
                            .take(2048)
                            .collect::<String>();
                        let body = val
                            .get("text")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .chars()
                            .take(64 * 1024)
                            .collect::<String>();
                        let _ = tx.send(EngineEvent::PageTextExtracted {
                            tab_id,
                            title,
                            url,
                            text: body,
                        });
                    }
                }
            } else if let Some(warn_msg) = text.strip_prefix("__ZYNKN_GPU_WARN__:") {
                let gpu_off = sh
                    .lock()
                    .map(|s| !s.boot_hardware_accel)
                    .unwrap_or(false);
                if gpu_off && warn_msg.len() <= 512 {
                    let mut parts = warn_msg.splitn(3, '|');
                    let kind = parts.next().unwrap_or("").trim().to_string();
                    let domain = parts.next().unwrap_or("").trim().to_string();
                    let detail = parts.next().unwrap_or("").trim().to_string();
                    if !kind.is_empty() && !detail.is_empty() {
                        let _ = tx.send(EngineEvent::GpuHealthWarning {
                            tab_id,
                            kind,
                            domain,
                            detail,
                        });
                    }
                }
            } else if let Some(json_str) = text.strip_prefix("__ZYNKN_TR_REQ__:") {
                if json_str.len() <= 128 * 1024 {
                    if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) {
                        let lang = val
                            .get("lang")
                            .and_then(|v| v.as_str())
                            .unwrap_or("es")
                            .chars()
                            .take(16)
                            .collect::<String>();
                        let offset = val.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                        let total = val.get("total").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                        let items: Vec<String> = val
                            .get("items")
                            .and_then(|v| v.as_array())
                            .map(|a| {
                                a.iter()
                                    .take(MAX_TR_ITEMS)
                                    .filter_map(|x| x.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default();
                        let tx_bg = tx.clone();
                        if total == 0 || items.is_empty() {
                            let _ = tx_bg.send(EngineEvent::TranslationProgress {
                                tab_id,
                                lang,
                                done: 0,
                                total: 0,
                                error: Some("Sin texto traducible".to_string()),
                            });
                        } else if ACTIVE_TR_THREADS.fetch_add(1, Ordering::AcqRel) < MAX_TR_THREADS {
                            std::thread::spawn(move || {
                                let _guard = TrGuard;
                                match crate::translate::translate_batch(&items, &lang) {
                                    Ok(translated) => {
                                        let _ = tx_bg.send(EngineEvent::TranslationBatchReady {
                                            tab_id,
                                            lang,
                                            offset,
                                            total,
                                            translated,
                                        });
                                    }
                                    Err(err) => {
                                        let _ = tx_bg.send(EngineEvent::TranslationProgress {
                                            tab_id,
                                            lang,
                                            done: 0,
                                            total,
                                            error: Some(err.to_string()),
                                        });
                                    }
                                }
                            });
                        } else {
                            ACTIVE_TR_THREADS.fetch_sub(1, Ordering::AcqRel);
                        }
                    }
                }
            }
            Ok(())
        }));
        unsafe { let _ = webview.add_WebMessageReceived(&h, &mut token); }
    }

    // AcceleratorKeyPressed -> forward browser shortcuts straight to GPUI shell!
    {
        let tx = event_tx.clone();
        let h = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_KEY_EVENT_KIND::default();
            let _ = unsafe { args.KeyEventKind(&mut kind) };
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
            {
                return Ok(());
            }
            let mut vk = 0u32;
            let _ = unsafe { args.VirtualKey(&mut vk) };
            let ctrl = unsafe { (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0 };
            let shift = unsafe { (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0 };
            let alt = unsafe { (GetKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0 };
            let action: Option<&str> = match vk {
                0x7B => Some("devtools"),
                0x74 => Some("reload"),
                0x49 if ctrl && shift => Some("devtools"),
                0x52 if ctrl => Some("reload"),
                0x4C if ctrl => Some("focus_omnibox"),
                0x4B if ctrl => Some("command_palette"),
                0x46 if ctrl => Some("find_in_page"),
                0x50 if ctrl => Some("export_pdf"),
                0x53 if ctrl && shift => Some("capture_png"),
                0x4E if ctrl && shift => Some("new_incognito"),
                0x41 if ctrl && shift => Some("ai_sidecar"),
                0x2E if ctrl && shift => Some("clear_data"),
                0x44 if alt => Some("focus_omnibox"),
                0x54 if ctrl && shift => Some("reopen_tab"),
                0x54 if ctrl => Some("new_tab"),
                0x4E if ctrl => Some("new_window"),
                0x57 if ctrl => Some("close_tab"),
                0xBB if ctrl => Some("zoom_in"),
                0x6B if ctrl => Some("zoom_in"),
                0xBD if ctrl => Some("zoom_out"),
                0x6D if ctrl => Some("zoom_out"),
                0x30 if ctrl => Some("zoom_reset"),
                0x60 if ctrl => Some("zoom_reset"),
                0x09 if ctrl && shift => Some("prev_tab"),
                0x09 if ctrl => Some("next_tab"),
                0x42 if ctrl && shift => Some("bookmarks_drawer"),
                0x42 if ctrl => Some("bookmarks_bar"),
                0x44 if ctrl && shift => Some("split_view"),
                0x44 if ctrl => Some("bookmark_add"),
                0x4A if ctrl => Some("downloads"),
                0x43 if ctrl && shift => Some("toggle_compact"),
                0xBC if ctrl => Some("settings"),
                0x31 if ctrl => Some("tab_1"),
                0x32 if ctrl => Some("tab_2"),
                0x33 if ctrl => Some("tab_3"),
                0x34 if ctrl => Some("tab_4"),
                0x35 if ctrl => Some("tab_5"),
                0x36 if ctrl => Some("tab_6"),
                0x37 if ctrl => Some("tab_7"),
                0x38 if ctrl => Some("tab_8"),
                0x39 if ctrl => Some("tab_9"),
                _ => None,
            };
            if let Some(act) = action {
                unsafe { let _ = args.SetHandled(true); }
                let _ = tx.send(EngineEvent::ShortcutTriggered { action: act.to_string() });
            }
            Ok(())
        }));
        unsafe { let _ = controller.add_AcceleratorKeyPressed(&h, &mut token); }
    }

    // ContextMenuRequested -> ZynkN native GPU context menu
    if let Ok(wv11) = webview.cast::<ICoreWebView2_11>() {
        let tx = event_tx.clone();
        let h = ContextMenuRequestedEventHandler::create(Box::new(move |wv, args| {
            let Some(args) = args else { return Ok(()) };
            let mut pt = POINT::default();
            let _ = unsafe { args.Location(&mut pt) };
            let mut link_url = String::new();
            let mut image_url = String::new();
            let mut selection_text = String::new();
            let mut is_editable = false;
            if let Ok(target) = unsafe { args.ContextMenuTarget() } {
                let mut tmp = PWSTR::null();
                let mut flag = BOOL::default();
                if unsafe { target.HasLinkUri(&mut flag) }.is_ok()
                    && flag.as_bool()
                    && unsafe { target.LinkUri(&mut tmp) }.is_ok()
                {
                    link_url = take_pwstr(tmp);
                }
                let mut tmp2 = PWSTR::null();
                flag = BOOL::default();
                if unsafe { target.HasSourceUri(&mut flag) }.is_ok()
                    && flag.as_bool()
                    && unsafe { target.SourceUri(&mut tmp2) }.is_ok()
                {
                    image_url = take_pwstr(tmp2);
                }
                let mut tmp3 = PWSTR::null();
                flag = BOOL::default();
                if unsafe { target.HasSelection(&mut flag) }.is_ok()
                    && flag.as_bool()
                    && unsafe { target.SelectionText(&mut tmp3) }.is_ok()
                {
                    selection_text = take_pwstr(tmp3);
                }
                flag = BOOL::default();
                is_editable = unsafe { target.IsEditable(&mut flag) }.is_ok() && flag.as_bool();
            }
            let page_url = wv
                .and_then(|w| {
                    let mut u = PWSTR::null();
                    unsafe { w.Source(&mut u) }.ok().map(|_| take_pwstr(u))
                })
                .unwrap_or_default();
            unsafe { let _ = args.SetHandled(true); }
            let _ = tx.send(EngineEvent::ContextMenuRequested(ContextMenuInfo {
                tab_id,
                x: pt.x,
                y: pt.y,
                link_url,
                image_url,
                selection_text,
                is_editable,
                page_url,
            }));
            Ok(())
        }));
        unsafe { let _ = wv11.add_ContextMenuRequested(&h, &mut token); }
    }

    // DownloadStarting -> custom folder + throttled progress + cancel support
    if let Ok(wv4) = webview.cast::<ICoreWebView2_4>() {
        let tx = event_tx.clone();
        let sh = shared.clone();
        let h = DownloadStartingEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let Ok(op) = (unsafe { args.DownloadOperation() }) else {
                return Ok(());
            };
            let id = NEXT_DL_ID.fetch_add(1, Ordering::Relaxed);
            let mut orig_path_pw = PWSTR::null();
            let orig_path = if unsafe { args.ResultFilePath(&mut orig_path_pw) }.is_ok() {
                take_pwstr(orig_path_pw)
            } else {
                String::new()
            };
            let raw_name = Path::new(&orig_path)
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "descarga".to_string());
            let name = sanitize_download_name(&raw_name);
            let mut dl_uri_pw = PWSTR::null();
            let dl_domain = if unsafe { op.Uri(&mut dl_uri_pw) }.is_ok() {
                extract_domain_raw(&take_pwstr(dl_uri_pw))
            } else {
                String::new()
            };
            match classify_download_filename(&name) {
                DownloadRisk::DoubleExtension(ext) => {
                    unsafe {
                        let _ = args.SetCancel(true);
                        let _ = args.SetHandled(true);
                    }
                    let _ = tx.send(EngineEvent::SecurityWarning {
                        tab_id,
                        kind: "download_blocked".to_string(),
                        domain: dl_domain,
                        detail: format!(
                            "Bloqueada descarga engañosa «{name}» (doble extensión terminada en .{ext})."
                        ),
                    });
                    return Ok(());
                }
                DownloadRisk::Executable(ext) => {
                    let _ = tx.send(EngineEvent::SecurityWarning {
                        tab_id,
                        kind: "download_exe".to_string(),
                        domain: dl_domain,
                        detail: format!(
                            "Descarga ejecutable «{name}» (.{ext}). Ábrela solo si confías en el origen."
                        ),
                    });
                }
                DownloadRisk::Safe => {}
            }
            let dir = sh
                .lock()
                .map(|s| s.downloads_dir.clone())
                .unwrap_or_else(|_| default_downloads_dir());
            let _ = std::fs::create_dir_all(&dir);
            let dest = unique_download_path(&dir, &name);
            let dest_str = dest.to_string_lossy().into_owned();
            unsafe {
                let _ = args.SetResultFilePath(&HSTRING::from(dest_str.as_str()));
                let _ = args.SetHandled(true);
            }
            let (canceled_set, emit_map) = match sh.lock() {
                Ok(s) => (s.canceled_downloads.clone(), s.dl_last_emit.clone()),
                Err(_) => return Ok(()),
            };
            emit_download_op(&op, id, &name, &dest_str, &tx, &canceled_set, &emit_map, true);

            let mut dt = 0i64;
            {
                let tx2 = tx.clone();
                let name2 = name.clone();
                let dest2 = dest_str.clone();
                let c2 = canceled_set.clone();
                let e2 = emit_map.clone();
                let bh = BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
                    if let Some(op) = op {
                        emit_download_op(&op, id, &name2, &dest2, &tx2, &c2, &e2, false);
                    }
                    Ok(())
                }));
                unsafe { let _ = op.add_BytesReceivedChanged(&bh, &mut dt); }
            }
            {
                let tx2 = tx.clone();
                let name2 = name.clone();
                let dest2 = dest_str.clone();
                let c2 = canceled_set.clone();
                let e2 = emit_map.clone();
                let sh_ev = StateChangedEventHandler::create(Box::new(move |op, _| {
                    if let Some(op) = op {
                        emit_download_op(&op, id, &name2, &dest2, &tx2, &c2, &e2, true);
                    }
                    Ok(())
                }));
                unsafe { let _ = op.add_StateChanged(&sh_ev, &mut dt); }
            }
            Ok(())
        }));
        unsafe { let _ = wv4.add_DownloadStarting(&h, &mut token); }
    }

    // ProcessFailed -> detect GPU crashes / hung renderers (especially when GPU accel is off!)
    {
        let tx = event_tx.clone();
        let sh = shared.clone();
        let h = ProcessFailedEventHandler::create(Box::new(move |wv, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            let _ = unsafe { args.ProcessFailedKind(&mut kind) };
            let (kind_str, detail) = if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED {
                ("gpu_crash", "El proceso gráfico de WebView2 se cerró inesperadamente.".to_string())
            } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE {
                ("renderer_hung", "La pestaña dejó de responder (posible saturación de CPU sin GPU).".to_string())
            } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                ("renderer_crash", "El proceso de renderizado de esta pestaña falló.".to_string())
            } else {
                return Ok(());
            };
            if let Ok(s) = sh.lock() {
                let c = s.process_failed_count.fetch_add(1, Ordering::Relaxed) + 1;
                let _ = tx.send(EngineEvent::ProcessFailedCountChanged { count: c });
            }
            let dom = wv
                .and_then(|w| {
                    let mut u = PWSTR::null();
                    unsafe { w.Source(&mut u) }.ok().map(|_| extract_domain_raw(&take_pwstr(u)))
                })
                .unwrap_or_default();
            let _ = tx.send(EngineEvent::GpuHealthWarning {
                tab_id,
                kind: kind_str.to_string(),
                domain: dom,
                detail,
            });
            Ok(())
        }));
        unsafe { let _ = webview.add_ProcessFailed(&h, &mut token); }
    }

    // PermissionRequested -> enforce persistent per-domain site permissions
    {
        let tx = event_tx.clone();
        let sh = shared.clone();
        let h = PermissionRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut uri = PWSTR::null();
            let url = if unsafe { args.Uri(&mut uri) }.is_ok() {
                take_pwstr(uri)
            } else {
                String::new()
            };
            let dom = extract_domain_raw(&url);
            let mut kind = webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PERMISSION_KIND::default();
            let _ = unsafe { args.PermissionKind(&mut kind) };
            let kind_str = if kind == COREWEBVIEW2_PERMISSION_KIND_CAMERA {
                "camera"
            } else if kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE {
                "microphone"
            } else if kind == COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS {
                "notifications"
            } else if kind == COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION {
                "geolocation"
            } else if kind == COREWEBVIEW2_PERMISSION_KIND_CLIPBOARD_READ {
                "clipboard"
            } else {
                return Ok(());
            };
            if !dom.is_empty() {
                let _ = tx.send(EngineEvent::PermissionSeen {
                    domain: dom.clone(),
                    kind: kind_str.to_string(),
                });
                let decision = sh.lock().ok().and_then(|s| {
                    s.site_permissions.lock().ok().and_then(|p| p.get(&dom, kind_str))
                });
                if let Some(d) = decision {
                    let st = match d {
                        PermissionDecision::Allow => COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                        PermissionDecision::Deny => COREWEBVIEW2_PERMISSION_STATE_DENY,
                    };
                    unsafe { let _ = args.SetState(st); }
                }
            }
            Ok(())
        }));
        unsafe { let _ = webview.add_PermissionRequested(&h, &mut token); }
    }

    // Native audio playing state changed
    if let Ok(wv8) = webview.cast::<ICoreWebView2_8>() {
        let tx = event_tx.clone();
        let h = IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |wv, _| {
            if let Some(wv) = wv {
                if let Ok(wv8_inner) = wv.cast::<ICoreWebView2_8>() {
                    let mut playing_b = BOOL::default();
                    let playing = unsafe { wv8_inner.IsDocumentPlayingAudio(&mut playing_b) }.is_ok()
                        && playing_b.as_bool();
                    let _ = tx.send(EngineEvent::AudioPlayingChanged { tab_id, playing });
                }
            }
            Ok(())
        }));
        unsafe { let _ = wv8.add_IsDocumentPlayingAudioChanged(&h, &mut token); }
    }

    // FaviconChanged -> cache PNG & notify UI
    if let Ok(wv15) = webview.cast::<ICoreWebView2_15>() {
        let tx = event_tx.clone();
        let sh = shared.clone();
        let h = FaviconChangedEventHandler::create(Box::new(move |wv, _| {
            let Some(wv) = wv else { return Ok(()) };
            let mut src = PWSTR::null();
            let page_url = if unsafe { wv.Source(&mut src) }.is_ok() {
                take_pwstr(src)
            } else {
                String::new()
            };
            let dom = extract_domain_raw(&page_url);
            if dom.is_empty() || page_url.starts_with("file://") {
                return Ok(());
            }
            let cache_dir = match sh.lock() {
                Ok(mut s) => {
                    if !s.fetched_favicon_domains.insert(dom.clone()) {
                        return Ok(());
                    }
                    s.favicon_cache_dir.clone()
                }
                Err(_) => return Ok(()),
            };
            let tx_fav = tx.clone();
            let dom_fav = dom.clone();
            let handler = webview2_com::GetFaviconCompletedHandler::create(Box::new(move |hr, stream| {
                if hr.is_ok() {
                    if let Some(stream) = stream {
                        if let Some(bytes) = read_com_stream(&stream) {
                            if !bytes.is_empty() {
                                let p = cache_dir.join(format!("{}.png", sanitize_domain(&dom_fav)));
                                let _ = std::fs::write(&p, &bytes);
                                let _ = tx_fav.send(EngineEvent::FaviconReady {
                                    domain: dom_fav.clone(),
                                    png_bytes: bytes,
                                });
                            }
                        }
                    }
                }
                Ok(())
            }));
            if let Ok(wv15_inner) = wv.cast::<ICoreWebView2_15>() {
                unsafe {
                    let _ = wv15_inner.GetFavicon(
                        webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                        &handler,
                    );
                }
            }
            Ok(())
        }));
        unsafe { let _ = wv15.add_FaviconChanged(&h, &mut token); }
    }

    // ServerCertificateErrorDetected -> keep invalid TLS strictly blocked and notify UI
    if let Ok(wv14) = webview.cast::<ICoreWebView2_14>() {
        let tx = event_tx.clone();
        let h = ServerCertificateErrorDetectedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut uri = PWSTR::null();
            let url = if unsafe { args.RequestUri(&mut uri) }.is_ok() {
                take_pwstr(uri)
            } else {
                String::new()
            };
            let mut status = webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_WEB_ERROR_STATUS::default();
            let _ = unsafe { args.ErrorStatus(&mut status) };
            unsafe {
                let _ = args.SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL);
            }
            let dom = extract_domain_raw(&url);
            let _ = tx.send(EngineEvent::SecurityWarning {
                tab_id,
                kind: "tls".to_string(),
                domain: dom.clone(),
                detail: format!("Certificado TLS no válido o caducado en {dom} (código {:?}). Conexión bloqueada.", status.0),
            });
            Ok(())
        }));
        unsafe { let _ = wv14.add_ServerCertificateErrorDetected(&h, &mut token); }
    }

    // Shield tracker blocking, 3P cookie stripping & Global Privacy Control (lock-free fast path!)
    {
        let (shield_flag, block_3pc_flag, blocked_counter, blocked_map, pruned_map, env_opt) =
            match shared.lock() {
                Ok(s) => (
                    s.shield_enabled.clone(),
                    s.block_third_party_cookies.clone(),
                    s.blocked_requests.clone(),
                    s.blocked_by_domain.clone(),
                    s.pruned_3pc_by_domain.clone(),
                    s.env.clone(),
                ),
                Err(_) => return,
            };
        let tx = event_tx.clone();
        let nav_for_req = last_nav_url.clone();
        let block_3pc_resp = block_3pc_flag.clone();
        unsafe {
            let _ = webview.AddWebResourceRequestedFilter(
                w!("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
            );
        }
        let h = WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let shield_on = shield_flag.load(Ordering::Relaxed);
            let block_3pc = block_3pc_flag.load(Ordering::Relaxed);
            let Ok(req) = (unsafe { args.Request() }) else {
                return Ok(());
            };
            let mut uri = PWSTR::null();
            let url = if unsafe { req.Uri(&mut uri) }.is_ok() {
                take_pwstr(uri)
            } else {
                String::new()
            };
            let is_http = url.starts_with("http://") || url.starts_with("https://");
            if is_http && shield_on && is_tracker_url(&url) {
                if let Some(ref env) = env_opt {
                    if let Ok(resp) = unsafe {
                        env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!("Content-Type: text/plain"))
                    } {
                        unsafe { let _ = args.SetResponse(&resp); }
                        let total = blocked_counter.fetch_add(1, Ordering::Relaxed) + 1;
                        let page_dom = nav_for_req
                            .lock()
                            .ok()
                            .map(|u| extract_domain_raw(&u))
                            .filter(|d| !d.is_empty())
                            .unwrap_or_else(|| extract_domain_raw(&url));
                        if !page_dom.is_empty() {
                            if let Ok(mut m) = blocked_map.lock() {
                                *m.entry(page_dom).or_insert(0) += 1;
                            }
                        }
                        let _ = tx.send(EngineEvent::BlockedTracker { total_blocked: total });
                        return Ok(());
                    }
                }
            }
            if is_http {
                if let Ok(headers) = unsafe { req.Headers() } {
                    unsafe {
                        let _ = headers.SetHeader(w!("Sec-GPC"), w!("1"));
                    }
                    if block_3pc {
                        let mut ref_pw = PWSTR::null();
                        if unsafe { headers.GetHeader(w!("Referer"), &mut ref_pw) }.is_ok() {
                            let referer = take_pwstr(ref_pw);
                            let req_dom = extract_domain_raw(&url);
                            let ref_dom = extract_domain_raw(&referer);
                            if !req_dom.is_empty()
                                && !ref_dom.is_empty()
                                && !same_site_domain(&req_dom, &ref_dom)
                            {
                                unsafe {
                                    let _ = headers.RemoveHeader(w!("Cookie"));
                                }
                            }
                        }
                    }
                }
            }
            Ok(())
        }));
        unsafe { let _ = webview.add_WebResourceRequested(&h, &mut token); }

        // WebResourceResponseReceived -> audit & prune cross-site `Set-Cookie` responses!
        if let Ok(wv2) = webview.cast::<ICoreWebView2_2>() {
            let nav_for_resp = last_nav_url.clone();
            let pruned_for_resp = pruned_map.clone();
            let h_resp = WebResourceResponseReceivedEventHandler::create(Box::new(move |wv_sender, args| {
                if !block_3pc_resp.load(Ordering::Relaxed) {
                    return Ok(());
                }
                let Some(args) = args else { return Ok(()) };
                let Ok(req) = (unsafe { args.Request() }) else { return Ok(()) };
                let mut uri_pw = PWSTR::null();
                let resp_url = if unsafe { req.Uri(&mut uri_pw) }.is_ok() {
                    take_pwstr(uri_pw)
                } else {
                    String::new()
                };
                if !(resp_url.starts_with("http://") || resp_url.starts_with("https://")) {
                    return Ok(());
                }
                let page_dom = nav_for_resp
                    .lock()
                    .ok()
                    .map(|u| extract_domain_raw(&u))
                    .unwrap_or_default();
                let resp_dom = extract_domain_raw(&resp_url);
                if page_dom.is_empty() || resp_dom.is_empty() || same_site_domain(&page_dom, &resp_dom) {
                    return Ok(());
                }
                let Ok(resp) = (unsafe { args.Response() }) else { return Ok(()) };
                let Ok(hdrs) = (unsafe { resp.Headers() }) else { return Ok(()) };
                let mut sc_pw = PWSTR::null();
                if unsafe { hdrs.GetHeader(w!("Set-Cookie"), &mut sc_pw) }.is_ok() {
                    let _ = take_pwstr(sc_pw);
                    if let Ok(mut m) = pruned_for_resp.lock() {
                        *m.entry(page_dom).or_insert(0) += 1;
                    }
                    if let Some(wv_s) = wv_sender {
                        if let Ok(wv2_s) = wv_s.cast::<ICoreWebView2_2>() {
                            if let Ok(cm) = unsafe { wv2_s.CookieManager() } {
                                let cm_del = cm.clone();
                                let del_h = GetCookiesCompletedHandler::create(Box::new(move |hr, list| {
                                    if hr.is_ok() {
                                        if let Some(list) = list {
                                            let mut cnt = 0u32;
                                            let _ = unsafe { list.Count(&mut cnt) };
                                            for i in 0..cnt {
                                                if let Ok(ck) = unsafe { list.GetValueAtIndex(i) } {
                                                    unsafe { let _ = cm_del.DeleteCookie(&ck); }
                                                }
                                            }
                                        }
                                    }
                                    Ok(())
                                }));
                                unsafe {
                                    let _ = cm.GetCookies(&HSTRING::from(resp_url.as_str()), &del_h);
                                }
                            }
                        }
                    }
                }
                Ok(())
            }));
            unsafe { let _ = wv2.add_WebResourceResponseReceived(&h_resp, &mut token); }
        }
    }
}

fn same_site_domain(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let tail2 = |s: &str| -> String {
        let parts: Vec<&str> = s.split('.').collect();
        if parts.len() >= 2 {
            format!("{}.{}", parts[parts.len() - 2], parts[parts.len() - 1])
        } else {
            s.to_string()
        }
    };
    tail2(a) == tail2(b)
}

fn emit_download_op(
    op: &ICoreWebView2DownloadOperation,
    id: u32,
    name: &str,
    dest_str: &str,
    tx: &Sender<EngineEvent>,
    canceled_set: &Arc<Mutex<HashSet<u32>>>,
    emit_map: &Arc<Mutex<HashMap<u32, Instant>>>,
    force: bool,
) {
    let mut state = webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_DOWNLOAD_STATE::default();
    let _ = unsafe { op.State(&mut state) };
    let is_complete = state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED;
    let raw_canceled = state == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED;
    let should_cancel = canceled_set
        .lock()
        .map(|mut c| c.remove(&id))
        .unwrap_or(false);
    if should_cancel {
        unsafe { let _ = op.Cancel(); }
    }
    let terminal = is_complete || raw_canceled || should_cancel;
    let emit_now = force
        || terminal
        || emit_map
            .lock()
            .map(|mut m| {
                let now = Instant::now();
                let ok = m
                    .get(&id)
                    .map(|t| now.duration_since(*t) >= Duration::from_millis(120))
                    .unwrap_or(true);
                if ok {
                    m.insert(id, now);
                }
                ok
            })
            .unwrap_or(true);
    if terminal {
        if let Ok(mut m) = emit_map.lock() {
            m.remove(&id);
        }
    }
    if !emit_now {
        return;
    }
    let mut received = 0i64;
    let _ = unsafe { op.BytesReceived(&mut received) };
    let mut total = 0i64;
    let _ = unsafe { op.TotalBytesToReceive(&mut total) };
    let mut uri = PWSTR::null();
    let url = if unsafe { op.Uri(&mut uri) }.is_ok() {
        take_pwstr(uri)
    } else {
        String::new()
    };
    let is_canceled = raw_canceled || should_cancel;
    let is_in_progress = !is_complete && !is_canceled;
    let _ = tx.send(EngineEvent::DownloadUpdated(DownloadInfo {
        id,
        file_name: name.to_string(),
        full_path: dest_str.to_string(),
        url,
        received_bytes: received,
        total_bytes: total,
        speed_bps: 0,
        is_complete,
        is_canceled,
        is_in_progress,
    }));
}

fn apply_controller_state(
    controller: &ICoreWebView2Controller,
    webview: &ICoreWebView2,
    overlay_host: Option<HWND>,
    visible: bool,
    bounds: SurfaceBounds,
    raise_top: bool,
) {
    unsafe {
        if let Some(host) = overlay_host {
            if !IsWindow(Some(host)).as_bool() {
                return;
            }
            if visible {
                let flags = if raise_top {
                    SWP_NOACTIVATE
                } else {
                    SWP_NOZORDER | SWP_NOACTIVATE
                };
                let _ = SetWindowPos(
                    host,
                    Some(HWND_TOP),
                    bounds.x,
                    bounds.y,
                    bounds.width.max(1),
                    bounds.height.max(1),
                    flags,
                );
                let _ = ShowWindow(host, SW_SHOW);
                let _ = controller.SetBounds(RECT {
                    left: 0,
                    top: 0,
                    right: bounds.width.max(1),
                    bottom: bounds.height.max(1),
                });
            } else {
                let _ = ShowWindow(host, SW_HIDE);
            }
        } else if visible {
            let _ = controller.SetBounds(RECT {
                left: bounds.x,
                top: bounds.y,
                right: bounds.x + bounds.width.max(1),
                bottom: bounds.y + bounds.height.max(1),
            });
        }
        let _ = controller.SetIsVisible(visible);
        if let Ok(wv19) = webview.cast::<ICoreWebView2_19>() {
            let level = if visible {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            };
            let _ = wv19.SetMemoryUsageTargetLevel(level);
        }
    }
}

fn exec_js(webview: &ICoreWebView2, js: &str) {
    unsafe {
        let _ = webview.ExecuteScript(&HSTRING::from(js), None);
    }
}

fn read_com_stream(stream: &IStream) -> Option<Vec<u8>> {
    unsafe {
        let mut stat = STATSTG::default();
        stream.Stat(&mut stat, STATFLAG_NONAME).ok()?;
        let size = stat.cbSize as usize;
        if size == 0 || size > 4 * 1024 * 1024 {
            return None;
        }
        stream
            .Seek(0, windows::Win32::System::Com::STREAM_SEEK_SET, None)
            .ok()?;
        let mut buf = vec![0u8; size];
        let mut total_read = 0usize;
        while total_read < size {
            let mut read = 0u32;
            let hr = stream.Read(
                buf[total_read..].as_mut_ptr().cast(),
                (size - total_read) as u32,
                Some(&mut read),
            );
            if hr.is_err() || read == 0 {
                break;
            }
            total_read += read as usize;
        }
        buf.truncate(total_read);
        Some(buf)
    }
}

fn load_chrome_ext_registry(root: &Path) -> HashMap<String, String> {
    let p = root.join("registry.json");
    std::fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_chrome_ext_registry(root: &Path, reg: &HashMap<String, String>) {
    let _ = std::fs::create_dir_all(root);
    if let Ok(raw) = serde_json::to_string_pretty(reg) {
        let _ = std::fs::write(root.join("registry.json"), raw);
    }
}

fn emit_chrome_ext_list(
    prof7: &ICoreWebView2Profile7,
    root: &Path,
    tx: Sender<EngineEvent>,
) {
    let reg = load_chrome_ext_registry(root);
    let h = ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |hr, list_opt| {
        let mut out = Vec::new();
        if hr.is_ok() {
            if let Some(list) = list_opt {
                let mut count = 0u32;
                if unsafe { list.Count(&mut count) }.is_ok() {
                    for i in 0..count {
                        if let Ok(ext) = unsafe { list.GetValueAtIndex(i) } {
                            let mut id_p = PWSTR::null();
                            let mut name_p = PWSTR::null();
                            let mut en_b = BOOL::default();
                            let id = if unsafe { ext.Id(&mut id_p) }.is_ok() {
                                take_pwstr(id_p)
                            } else {
                                String::new()
                            };
                            let name = if unsafe { ext.Name(&mut name_p) }.is_ok() {
                                take_pwstr(name_p)
                            } else {
                                String::new()
                            };
                            let enabled =
                                unsafe { ext.IsEnabled(&mut en_b) }.is_ok() && en_b.as_bool();
                            let (version, action_page) = reg
                                .get(&id)
                                .and_then(|dir| {
                                    crate::extensions::parse_chrome_manifest(Path::new(dir))
                                })
                                .map(|(_, v, p)| (v, p))
                                .unwrap_or_else(|| ("—".to_string(), String::new()));
                            out.push(crate::BrowserExtInfo {
                                id,
                                name,
                                enabled,
                                version,
                                action_page,
                            });
                        }
                    }
                }
            }
        }
        let _ = tx.send(EngineEvent::ChromeExtensionsChanged { list: out });
        Ok(())
    }));
    unsafe {
        let _ = prof7.GetBrowserExtensions(&h);
    }
}

fn url_encode(raw: &str) -> String {
    raw.bytes()
        .flat_map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![b as char]
            }
            _ => format!("%{b:02X}").chars().collect(),
        })
        .collect()
}

#[cfg(test)]
mod doh_tests {
    use super::*;

    #[test]
    fn apply_doh_local_state_writes_and_preserves_keys() {
        let dir = std::env::temp_dir().join(format!("zynkn-doh-ls-{}", std::process::id()));
        let eb = dir.join("EBWebView");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&eb).unwrap();
        std::fs::write(eb.join("Local State"), r#"{"existing_key":42}"#).unwrap();

        apply_doh_to_local_state(&dir, zynkn_core::DohProvider::Cloudflare);
        let raw = std::fs::read_to_string(eb.join("Local State")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(v["existing_key"], 42);
        assert_eq!(v["dns_over_https"]["mode"], "secure");
        assert_eq!(
            v["dns_over_https"]["templates"],
            "https://cloudflare-dns.com/dns-query"
        );

        apply_doh_to_local_state(&dir, zynkn_core::DohProvider::Auto);
        let raw2 = std::fs::read_to_string(eb.join("Local State")).unwrap();
        let v2: serde_json::Value = serde_json::from_str(&raw2).unwrap();
        assert_eq!(v2["existing_key"], 42);
        assert_eq!(v2["dns_over_https"]["mode"], "automatic");
        assert_eq!(v2["dns_over_https"]["templates"], "");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
