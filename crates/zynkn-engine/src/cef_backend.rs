//! Chromium Embedded Framework (`cef-rs`) backend — Fase A (native child window).

use crate::extensions::{LoadedExtension, build_injection_script, ensure_extensions_dir, load_extensions};
use crate::{ContextMenuInfo, DownloadInfo, EngineEvent, NativeParentHandle, SurfaceBounds};
use anyhow::{Context, Result, bail};
use cef::args::Args;
use cef::rc::Rc as _;
use cef::{
    App, BeforeDownloadCallback, Browser, BrowserSettings, Callback, CefString, CefStringList,
    Client, CommandLine, ContextMenuHandler, ContextMenuParams, DevToolsMessageObserver,
    DictionaryValue, DisplayHandler, DownloadHandler, DownloadItem, DownloadItemCallback,
    DownloadImageCallback, FocusHandler, Frame, Image, ImplApp, ImplBeforeDownloadCallback,
    ImplBinaryValue, ImplBrowser, ImplBrowserHost, ImplClient, ImplCommandLine,
    ImplContextMenuHandler, ImplContextMenuParams, ImplDevToolsMessageObserver, ImplDisplayHandler,
    ImplDownloadHandler, ImplDownloadItem, ImplDownloadItemCallback, ImplDownloadImageCallback,
    ImplFocusHandler, ImplFrame, ImplImage, ImplKeyboardHandler, ImplLifeSpanHandler,
    ImplLoadHandler, ImplRequest, ImplRequestHandler, ImplResourceRequestHandler,
    ImplRunContextMenuCallback, KeyEvent, KeyboardHandler, LifeSpanHandler, LoadHandler,
    LogSeverity, MenuModel, Point, PopupFeatures, Rect, Registration, Request, RequestHandler,
    ResourceRequestHandler, ReturnValue, RunContextMenuCallback, RuntimeStyle, Settings,
    WindowInfo, WindowOpenDisposition, WrapApp, WrapClient, WrapContextMenuHandler,
    WrapDevToolsMessageObserver, WrapDisplayHandler, WrapDownloadHandler,
    WrapDownloadImageCallback, WrapFocusHandler, WrapKeyboardHandler, WrapLifeSpanHandler,
    WrapLoadHandler, WrapRequestHandler, WrapResourceRequestHandler, api_hash,
    browser_host_create_browser, execute_process, initialize, shutdown, wrap_app, wrap_client,
    wrap_context_menu_handler, wrap_dev_tools_message_observer, wrap_display_handler,
    wrap_download_handler, wrap_download_image_callback, wrap_focus_handler, wrap_keyboard_handler,
    wrap_life_span_handler, wrap_load_handler, wrap_request_handler, wrap_resource_request_handler,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zynkn_core::{PageThemeMode, TabId};

#[cfg(target_os = "windows")]
use windows::Win32::Foundation::HWND;
#[cfg(target_os = "windows")]
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyWindow, HWND_TOP, SW_HIDE, SW_SHOW, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOZORDER,
    SetWindowPos, ShowWindow,
};

/// Checks if the current executable invocation is a CEF subprocess (renderer/gpu/utility).
/// Returns `Some(exit_code)` when a subprocess ran and the caller must exit immediately.
pub fn execute_subprocess_if_needed() -> Option<i32> {
    let _ = api_hash(cef::sys::CEF_API_VERSION_LAST, 0);
    let args = Args::new();
    let mut app = ZynknApp::new();
    let exit_code = execute_process(Some(args.as_main_args()), Some(&mut app), std::ptr::null_mut());
    if exit_code >= 0 {
        Some(exit_code)
    } else {
        None
    }
}

struct SharedBrowsers {
    by_tab: HashMap<TabId, Browser>,
    observers: HashMap<TabId, Registration>,
    fetched_favicon_urls: HashSet<String>,
    succeeded_favicon_domains: HashSet<String>,
    favicon_cache_dir: PathBuf,
    creating_tabs: HashSet<TabId>,
    closing_tabs: HashSet<TabId>,
    detached_tabs: HashSet<TabId>,
    tab_by_browser_id: HashMap<i32, TabId>,
    tab_volumes: HashMap<TabId, f32>,
    tab_muted: HashMap<TabId, bool>,
    tab_themes: HashMap<TabId, PageThemeMode>,
    app_icon_png: Option<Vec<u8>>,
    pending_visible: Option<TabId>,
    pending_split: Option<(TabId, SurfaceBounds)>,
    pending_overlay: Option<(TabId, SurfaceBounds)>,
    pending_bounds: SurfaceBounds,
    shutting_down: bool,
    canceled_downloads: HashSet<u32>,
    dl_last_emit: HashMap<u32, Instant>,
    dl_meta: HashMap<u32, (String, String)>,
    downloads_dir: PathBuf,
    extensions_dir: PathBuf,
    extensions: Vec<LoadedExtension>,
    disabled_extensions: HashSet<String>,
    shield_enabled: Arc<AtomicBool>,
    https_only_enabled: Arc<AtomicBool>,
    blocked_requests: Arc<AtomicU64>,
}

pub struct CefEngine {
    shared: Arc<Mutex<SharedBrowsers>>,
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

impl CefEngine {
    pub fn initialize(cache_dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(cache_dir)
            .with_context(|| format!("failed to create CEF cache dir {}", cache_dir.display()))?;

        let args = Args::new();
        let cache_str = cache_dir.to_string_lossy().into_owned();
        let default_profile_dir = cache_dir.join("Default");
        let _ = std::fs::create_dir_all(&default_profile_dir);
        let default_profile_str = default_profile_dir.to_string_lossy().into_owned();
        let settings = Settings {
            size: std::mem::size_of::<Settings>(),
            // Fase A spike on Windows runs Chromium UI on its own thread so GPUI keeps 120 FPS.
            multi_threaded_message_loop: if cfg!(target_os = "windows") { 1 } else { 0 },
            // Sandbox hardening is deferred to post-spike packaging once helper binaries are split.
            no_sandbox: 1,
            log_severity: LogSeverity::WARNING,
            root_cache_path: CefString::from(cache_str.as_str()),
            cache_path: CefString::from(default_profile_str.as_str()),
            persist_session_cookies: 1,
            locale: CefString::from("es"),
            accept_language_list: CefString::from("es-ES,es;q=0.9,en;q=0.8"),
            ..Default::default()
        };

        let _ = api_hash(cef::sys::CEF_API_VERSION_LAST, 0);
        let mut app = ZynknApp::new();
        let ok = initialize(
            Some(args.as_main_args()),
            Some(&settings),
            Some(&mut app),
            std::ptr::null_mut(),
        );
        if ok == 0 {
            bail!("cef::initialize failed");
        }

        let favicon_cache_dir = cache_dir.join("favicons");
        let _ = std::fs::create_dir_all(&favicon_cache_dir);
        let extensions_dir = ensure_extensions_dir(cache_dir);
        let extensions = load_extensions(&extensions_dir);
        tracing::info!("Loaded {} ZynkN extension(s) from {}", extensions.len(), extensions_dir.display());

        let (event_tx, event_rx) = mpsc::channel();
        Ok(Self {
            shared: Arc::new(Mutex::new(SharedBrowsers {
                by_tab: HashMap::new(),
                observers: HashMap::new(),
                fetched_favicon_urls: HashSet::new(),
                succeeded_favicon_domains: HashSet::new(),
                favicon_cache_dir,
                creating_tabs: HashSet::new(),
                closing_tabs: HashSet::new(),
                detached_tabs: HashSet::new(),
                tab_by_browser_id: HashMap::new(),
                tab_volumes: HashMap::new(),
                tab_muted: HashMap::new(),
                tab_themes: HashMap::new(),
                app_icon_png: None,
                pending_visible: None,
                pending_split: None,
                pending_overlay: None,
                pending_bounds: SurfaceBounds::new(0, 112, 1360, 728),
                shutting_down: false,
                canceled_downloads: HashSet::new(),
                dl_last_emit: HashMap::new(),
                dl_meta: HashMap::new(),
                downloads_dir: default_downloads_dir(),
                extensions_dir,
                extensions,
                disabled_extensions: HashSet::new(),
                shield_enabled: Arc::new(AtomicBool::new(true)),
                https_only_enabled: Arc::new(AtomicBool::new(false)),
                blocked_requests: Arc::new(AtomicU64::new(0)),
            })),
            event_tx,
            event_rx,
            active_tab: None,
            last_bounds: SurfaceBounds::new(248, 48, 1024, 680),
            last_secondary_tab: None,
            last_secondary_bounds: None,
            last_overlay_tab: None,
            last_overlay_bounds: None,
            shut_down: false,
        })
    }

    pub fn drain_events(&self) -> Vec<EngineEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.event_rx.try_recv() {
            events.push(ev);
        }
        events
    }

    pub fn has_live_browser(&self, tab_id: TabId) -> bool {
        self.shared
            .lock()
            .map(|s| {
                !s.closing_tabs.contains(&tab_id)
                    && (s.by_tab.contains_key(&tab_id) || s.creating_tabs.contains(&tab_id))
            })
            .unwrap_or(false)
    }

    /// Shows an existing live browser for `tab_id`, or creates a new Chromium child viewport.
    pub fn activate_tab(
        &mut self,
        tab_id: TabId,
        parent: NativeParentHandle,
        bounds: SurfaceBounds,
        url: &str,
    ) {
        if self.active_tab != Some(tab_id) {
            if let Some(prev) = self.active_tab {
                // Capture a fresh preview thumbnail & heap metrics before hiding the previous tab!
                self.capture_tab_snapshot(prev);
                self.set_tab_visibility(prev, false, self.last_bounds);
            }
            self.active_tab = Some(tab_id);
        }

        self.last_bounds = bounds;
        if let Ok(mut shared) = self.shared.lock() {
            shared.pending_visible = Some(tab_id);
            shared.pending_bounds = bounds;
            if shared.by_tab.contains_key(&tab_id) {
                drop(shared);
                self.set_tab_visibility(tab_id, true, bounds);
                return;
            }
            if !shared.creating_tabs.insert(tab_id) {
                // Browser creation is already in flight on the CEF UI thread.
                return;
            }
        }

        self.create_child_browser(tab_id, parent, bounds, url);
    }

    pub fn set_app_icon_png(&mut self, png_bytes: Vec<u8>) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.app_icon_png = Some(png_bytes);
        }
    }

    pub fn set_tab_container(&mut self, _tab_id: TabId, _container: &str) {}

    pub fn set_active_bounds(&mut self, bounds: SurfaceBounds) {
        if self.last_bounds == bounds {
            return;
        }
        self.last_bounds = bounds;
        if let Ok(mut shared) = self.shared.lock() {
            shared.pending_bounds = bounds;
        }
        if let Some(tab_id) = self.active_tab {
            self.set_tab_visibility(tab_id, true, bounds);
        }
    }

    /// Synchronizes primary, optional 50/50 split-view, and optional floating overlay web-panel HWNDs.
    pub fn layout_panes(
        &mut self,
        primary: TabId,
        primary_url: &str,
        primary_bounds: SurfaceBounds,
        secondary: Option<(TabId, &str, SurfaceBounds)>,
        overlay: Option<(TabId, &str, SurfaceBounds)>,
        parent: NativeParentHandle,
    ) {
        let keep_secondary = secondary.map(|(id, _, _)| id);
        let next_sec_bounds = secondary.map(|(_, _, b)| b);
        let keep_overlay = overlay.map(|(id, _, _)| id);
        let next_ov_bounds = overlay.map(|(_, _, b)| b);
        let primary_changed = self.active_tab != Some(primary) || self.last_bounds != primary_bounds;
        let secondary_changed =
            self.last_secondary_tab != keep_secondary || self.last_secondary_bounds != next_sec_bounds;
        let overlay_changed =
            self.last_overlay_tab != keep_overlay || self.last_overlay_bounds != next_ov_bounds;

        if !primary_changed && !secondary_changed && !overlay_changed {
            return;
        }

        let all_ids: Vec<TabId> = self
            .shared
            .lock()
            .map(|s| {
                s.by_tab
                    .keys()
                    .copied()
                    .filter(|id| !s.detached_tabs.contains(id))
                    .collect()
            })
            .unwrap_or_default();

        for id in all_ids {
            if id != primary && Some(id) != keep_secondary && Some(id) != keep_overlay {
                if self.active_tab == Some(id) {
                    self.capture_tab_snapshot(id);
                }
                self.set_tab_visibility(id, false, self.last_bounds);
            }
        }

        self.active_tab = Some(primary);
        self.last_bounds = primary_bounds;
        self.last_secondary_tab = keep_secondary;
        self.last_secondary_bounds = next_sec_bounds;
        self.last_overlay_tab = keep_overlay;
        self.last_overlay_bounds = next_ov_bounds;
        let need_create_primary = if let Ok(mut shared) = self.shared.lock() {
            if shared.closing_tabs.contains(&primary) {
                false
            } else {
                shared.pending_visible = Some(primary);
                shared.pending_bounds = primary_bounds;
                shared.pending_split = secondary.map(|(id, _, b)| (id, b));
                shared.pending_overlay = overlay.map(|(id, _, b)| (id, b));
                if shared.by_tab.contains_key(&primary) {
                    false
                } else {
                    shared.creating_tabs.insert(primary)
                }
            }
        } else {
            false
        };

        if need_create_primary {
            self.create_child_browser(primary, parent, primary_bounds, primary_url);
        } else if (primary_changed || overlay_changed) && !self.is_closing(primary) {
            self.set_tab_visibility(primary, true, primary_bounds);
        }

        if let Some((sec_id, sec_url, sec_bounds)) = secondary {
            let need_create_sec = if let Ok(mut shared) = self.shared.lock() {
                if shared.by_tab.contains_key(&sec_id) {
                    false
                } else {
                    shared.creating_tabs.insert(sec_id)
                }
            } else {
                false
            };
            if need_create_sec {
                self.create_child_browser(sec_id, parent, sec_bounds, sec_url);
            } else if secondary_changed || overlay_changed {
                self.set_tab_visibility(sec_id, true, sec_bounds);
            }
        }

        // Floating side web-panel sits strictly ABOVE the background webpage (`HWND_TOP`).
        if let Some((ov_id, ov_url, ov_bounds)) = overlay {
            let need_create_ov = if let Ok(mut shared) = self.shared.lock() {
                if shared.by_tab.contains_key(&ov_id) {
                    false
                } else {
                    shared.creating_tabs.insert(ov_id)
                }
            } else {
                false
            };
            if need_create_ov {
                self.create_child_browser(ov_id, parent, ov_bounds, ov_url);
            } else {
                self.set_tab_visibility_top(ov_id, true, ov_bounds);
            }
        }
    }

    /// Returns a lightweight shared handle capable of mounting detached real ZynkN GPUI windows
    /// inside the same Chromium process (sharing cookies, logins, shield, and extensions!).
    pub fn detached_launcher(&self) -> DetachedLauncher {
        DetachedLauncher {
            shared: self.shared.clone(),
        }
    }

    /// Opens a torn-off tab URL in a detached standalone browser window sharing all cookies/logins.
    pub fn open_detached_tab(&self, url: &str) {
        let icon_png = self
            .shared
            .lock()
            .ok()
            .and_then(|s| s.app_icon_png.clone());
        let mut dt_client = DevToolsClient::new(icon_png);
        #[cfg(target_os = "windows")]
        let mut window_info = WindowInfo::default().set_as_popup(
            cef::sys::HWND(std::ptr::null_mut()),
            "ZynkN",
        );
        #[cfg(not(target_os = "windows"))]
        let mut window_info = WindowInfo::default();
        window_info.runtime_style = RuntimeStyle::ALLOY;
        window_info.bounds = Rect {
            x: 160,
            y: 100,
            width: 1120,
            height: 740,
        };
        let settings = BrowserSettings {
            background_color: 0xFF0E1015,
            ..Default::default()
        };
        let url_cef = CefString::from(url);
        let _ = browser_host_create_browser(
            Some(&window_info),
            Some(&mut dt_client),
            Some(&url_cef),
            Some(&settings),
            None,
            None,
        );
    }

    pub fn hide_active(&mut self) {
        if let Some(tab_id) = self.active_tab.take() {
            self.set_tab_visibility(tab_id, false, self.last_bounds);
        }
        if let Some(sec_id) = self.last_secondary_tab.take() {
            self.set_tab_visibility(sec_id, false, self.last_bounds);
        }
        if let Some(ov_id) = self.last_overlay_tab.take() {
            self.set_tab_visibility(ov_id, false, self.last_bounds);
        }
        self.last_secondary_bounds = None;
        self.last_overlay_bounds = None;
        if let Ok(mut shared) = self.shared.lock() {
            shared.pending_visible = None;
            shared.pending_split = None;
            shared.pending_overlay = None;
        }
    }

    /// Closes a tab's CEF browser ONCE so Chromium tears down the renderer and frees real RAM.
    /// Guards against repeated `host.close_browser(1)` calls on every 120 FPS frame while the
    /// child browser is already tearing down (which caused `0xc0000005` in `libcef.dll+0x2f134c`).
    pub fn close_tab(&mut self, tab_id: TabId) {
        let browser = if let Ok(mut s) = self.shared.lock() {
            if !s.closing_tabs.insert(tab_id) {
                None
            } else {
                s.by_tab.get(&tab_id).cloned()
            }
        } else {
            None
        };
        if let Some(browser) = browser {
            if let Some(host) = browser.host() {
                host.close_browser(1);
            }
        }
        if self.active_tab == Some(tab_id) {
            self.active_tab = None;
        }
        if self.last_secondary_tab == Some(tab_id) {
            self.last_secondary_tab = None;
            self.last_secondary_bounds = None;
        }
    }

    pub fn navigate(&self, tab_id: TabId, url: &str) {
        if let Some(browser) = self.browser_for(tab_id) {
            if let Some(frame) = browser.main_frame() {
                frame.load_url(Some(&CefString::from(url)));
            }
        }
    }

    pub fn go_back(&self, tab_id: TabId) {
        if let Some(browser) = self.browser_for(tab_id) {
            browser.go_back();
        }
    }

    pub fn go_forward(&self, tab_id: TabId) {
        if let Some(browser) = self.browser_for(tab_id) {
            browser.go_forward();
        }
    }

    pub fn reload(&self, tab_id: TabId) {
        if let Some(browser) = self.browser_for(tab_id) {
            browser.reload();
        }
    }

    pub fn stop(&self, tab_id: TabId) {
        if let Some(browser) = self.browser_for(tab_id) {
            browser.stop_load();
        }
    }

    /// Moves OS keyboard focus into (or out of) the Chromium browser viewport.
    pub fn set_browser_focus(&self, tab_id: TabId, focused: bool) {
        if let Some(browser) = self.browser_for(tab_id) {
            if let Some(host) = browser.host() {
                host.set_focus(if focused { 1 } else { 0 });
            }
        }
    }

    /// Applies real per-tab Chromium mute state and media element volume (0.0..=1.0).
    pub fn set_tab_audio(&mut self, tab_id: TabId, volume: f32, muted: bool) {
        let clamped = volume.clamp(0.0, 1.0);
        if let Ok(mut shared) = self.shared.lock() {
            shared.tab_volumes.insert(tab_id, clamped);
            shared.tab_muted.insert(tab_id, muted);
        }
        if let Some(browser) = self.browser_for(tab_id) {
            if let Some(host) = browser.host() {
                host.set_audio_muted(if muted || clamped <= 0.001 { 1 } else { 0 });
            }
            if let Some(frame) = browser.main_frame() {
                let js = format!(
                    "window.__zynknVol = {clamped:.3}; if (window.__zynknApplyVol) window.__zynknApplyVol();"
                );
                frame.execute_java_script(Some(&CefString::from(js.as_str())), None, 0);
            }
        }
    }

    pub fn toggle_media_play_pause(&self, tab_id: TabId) {
        if let Some(browser) = self.browser_for(tab_id) {
            if let Some(frame) = browser.main_frame() {
                let js = "(function(){const els=[...document.querySelectorAll('video,audio')];const target=els.find(e=>!e.paused&&!e.ended)||els.find(e=>e.readyState>0);if(!target)return;if(target.paused){target.play().catch(()=>{});}else{target.pause();}if(window.__zynknEmitMedia)window.__zynknEmitMedia();})();";
                frame.execute_java_script(Some(&CefString::from(js)), None, 0);
            }
        }
    }

    pub fn seek_media_by(&self, tab_id: TabId, delta_secs: f64) {
        if let Some(browser) = self.browser_for(tab_id) {
            if let Some(frame) = browser.main_frame() {
                let js = format!(
                    "(function(){{const els=[...document.querySelectorAll('video,audio')];const t=els.find(e=>!e.paused&&!e.ended)||els.find(e=>e.readyState>0);if(!t||!isFinite(t.duration)||t.duration<=0)return;t.currentTime=Math.max(0,Math.min(t.duration,t.currentTime+({delta_secs:.1})));if(window.__zynknEmitMedia)window.__zynknEmitMedia();}})();"
                );
                frame.execute_java_script(Some(&CefString::from(js.as_str())), None, 0);
            }
        }
    }

    /// Applies per-tab Dark / Light / Auto mode by injecting or removing smart CSS.
    pub fn set_page_theme(&mut self, tab_id: TabId, mode: PageThemeMode) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.tab_themes.insert(tab_id, mode);
        }
        if let Some(browser) = self.browser_for(tab_id) {
            if let Some(frame) = browser.main_frame() {
                let js = page_theme_js(mode);
                frame.execute_java_script(Some(&CefString::from(js.as_str())), None, 0);
            }
        }
    }

    /// Opens Google Translate proxy as a fallback mode for sites that block DOM translation.
    pub fn translate_tab(&self, tab_id: TabId, current_url: &str, target_lang: &str) {
        if !current_url.starts_with("http://") && !current_url.starts_with("https://") {
            return;
        }
        if current_url.contains("translate.google.com/translate") {
            return;
        }
        let encoded = crate::translate::url_encode(current_url);
        let translate_url =
            format!("https://translate.google.com/translate?sl=auto&tl={target_lang}&u={encoded}");
        self.navigate(tab_id, &translate_url);
    }

    /// Starts fast CSP/CORS-free in-place DOM translation without leaving the current page.
    pub fn start_in_place_translate(&self, tab_id: TabId, target_lang: &str) {
        let Some(browser) = self.browser_for(tab_id) else {
            return;
        };
        let Some(frame) = browser.main_frame() else {
            return;
        };
        let lang_json = serde_json::to_string(target_lang).unwrap_or_else(|_| "\"es\"".to_string());
        let js = format!(
            r#"(function(){{
  const targetLang = {lang_json};
  const SKIP = new Set(['SCRIPT','STYLE','NOSCRIPT','CODE','PRE','KBD','SAMP','TEXTAREA','INPUT','SELECT','SVG','MATH']);
  if (!window.__zynknOrigNodes) {{
    const walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT, {{
      acceptNode(n) {{
        const p = n.parentElement;
        if (!p || SKIP.has(p.tagName) || p.isContentEditable) return NodeFilter.FILTER_REJECT;
        const txt = (n.nodeValue || '').trim();
        if (txt.length < 2 || !/[a-zA-Z\u00C0-\u024F\u0400-\u04FF\u4E00-\u9FFF\u3040-\u30FF]/.test(txt)) return NodeFilter.FILTER_REJECT;
        const st = getComputedStyle(p);
        if (st.display === 'none' || st.visibility === 'hidden') return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      }}
    }});
    const nodes = [];
    const origs = [];
    let node;
    while ((node = walker.nextNode()) && nodes.length < 400) {{
      nodes.push(node);
      origs.push(node.nodeValue);
    }}
    window.__zynknOrigNodes = nodes;
    window.__zynknOrigTexts = origs;
  }}
  const origs = window.__zynknOrigTexts || [];
  const total = origs.length;
  if (total === 0) {{
    console.debug('__ZYNKN_TR_REQ__:' + JSON.stringify({{ lang: targetLang, total: 0, offset: 0, items: [] }}));
    return;
  }}
  window.__zynknApplyTrBatch = function(offset, arr) {{
    const nodes = window.__zynknOrigNodes || [];
    for (let i = 0; i < arr.length; i++) {{
      const n = nodes[offset + i];
      if (n && n.isConnected && typeof arr[i] === 'string') {{
        n.nodeValue = arr[i];
      }}
    }}
  }};
  window.__zynknRestoreOrig = function() {{
    const nodes = window.__zynknOrigNodes || [];
    const texts = window.__zynknOrigTexts || [];
    for (let i = 0; i < nodes.length; i++) {{
      if (nodes[i] && nodes[i].isConnected) nodes[i].nodeValue = texts[i];
    }}
    delete window.__zynknOrigNodes;
    delete window.__zynknOrigTexts;
  }};
  const CHUNK = 20;
  for (let off = 0; off < total; off += CHUNK) {{
    const slice = origs.slice(off, off + CHUNK).map(s => s.length > 600 ? s.slice(0, 600) : s);
    console.debug('__ZYNKN_TR_REQ__:' + JSON.stringify({{ lang: targetLang, total, offset: off, items: slice }}));
  }}
}})();"#
        );
        frame.execute_java_script(Some(&CefString::from(js.as_str())), None, 0);
    }

    /// Injects a completed background translation batch safely on the main thread.
    pub fn apply_translation_batch(&self, tab_id: TabId, offset: usize, translated: &[String]) {
        let Some(browser) = self.browser_for(tab_id) else {
            return;
        };
        let Some(frame) = browser.main_frame() else {
            return;
        };
        if let Ok(arr_json) = serde_json::to_string(translated) {
            let js = format!(
                "if (window.__zynknApplyTrBatch) window.__zynknApplyTrBatch({offset}, {arr_json});"
            );
            frame.execute_java_script(Some(&CefString::from(js.as_str())), None, 0);
        }
    }

    /// Instantly restores the original untranslated text nodes on `tab_id`.
    pub fn restore_original_page(&self, tab_id: TabId) {
        if let Some(browser) = self.browser_for(tab_id) {
            if let Some(frame) = browser.main_frame() {
                let js = "if (window.__zynknRestoreOrig) window.__zynknRestoreOrig();";
                frame.execute_java_script(Some(&CefString::from(js)), None, 0);
            }
        }
        let _ = self.event_tx.send(EngineEvent::TranslationProgress {
            tab_id,
            lang: String::new(),
            done: 0,
            total: 0,
            error: None,
        });
    }

    pub fn edit_command(&self, tab_id: TabId, cmd: &str) {
        let Some(browser) = self.browser_for(tab_id) else {
            return;
        };
        let Some(frame) = browser.focused_frame().or_else(|| browser.main_frame()) else {
            return;
        };
        match cmd {
            "copy" => frame.copy(),
            "cut" => frame.cut(),
            "paste" => frame.paste(),
            "undo" => frame.undo(),
            "redo" => frame.redo(),
            "select_all" => frame.select_all(),
            _ => {}
        }
    }

    pub fn inspect_element_at(&self, tab_id: TabId, x: i32, y: i32) {
        let Some(browser) = self.browser_for(tab_id) else {
            return;
        };
        let Some(host) = browser.host() else {
            return;
        };
        let icon_png = self
            .shared
            .lock()
            .ok()
            .and_then(|s| s.app_icon_png.clone());
        let mut dt_client = DevToolsClient::new(icon_png);
        #[cfg(target_os = "windows")]
        let mut window_info = WindowInfo::default().set_as_popup(
            cef::sys::HWND(std::ptr::null_mut()),
            "ZynkN DevTools",
        );
        #[cfg(not(target_os = "windows"))]
        let mut window_info = WindowInfo::default();
        window_info.runtime_style = RuntimeStyle::ALLOY;
        window_info.bounds = Rect {
            x: 120,
            y: 90,
            width: 1080,
            height: 720,
        };
        let settings = BrowserSettings::default();
        let pt = Point { x, y };
        host.show_dev_tools(
            Some(&window_info),
            Some(&mut dt_client),
            Some(&settings),
            Some(&pt),
        );
    }

    /// Toggles Chromium DevTools for `tab_id` in a clean standalone window with the ZynkN icon.
    pub fn toggle_dev_tools(&self, tab_id: TabId, _parent: NativeParentHandle) -> bool {
        let Some(browser) = self.browser_for(tab_id) else {
            return false;
        };
        let Some(host) = browser.host() else {
            return false;
        };
        if host.has_dev_tools() != 0 {
            host.close_dev_tools();
            return false;
        }
        let icon_png = self
            .shared
            .lock()
            .ok()
            .and_then(|s| s.app_icon_png.clone());
        let mut dt_client = DevToolsClient::new(icon_png);
        #[cfg(target_os = "windows")]
        let mut window_info = WindowInfo::default().set_as_popup(
            cef::sys::HWND(std::ptr::null_mut()),
            "ZynkN DevTools",
        );
        #[cfg(not(target_os = "windows"))]
        let mut window_info = WindowInfo::default();
        window_info.runtime_style = RuntimeStyle::ALLOY;
        window_info.bounds = Rect {
            x: 120,
            y: 90,
            width: 1080,
            height: 720,
        };
        let settings = BrowserSettings::default();
        host.show_dev_tools(Some(&window_info), Some(&mut dt_client), Some(&settings), None);
        true
    }

    /// Requests a live JPEG preview thumbnail + CDP heap metrics for `tab_id`.
    pub fn capture_tab_snapshot(&self, tab_id: TabId) {
        if let Some(browser) = self.browser_for(tab_id) {
            send_cdp_snapshot_requests(&browser);
        }
    }

    /// Clears the in-memory fetched set so domains can refetch favicons if cache was cleared.
    pub fn reset_favicon_cache_flags(&self) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.fetched_favicon_urls.clear();
            shared.succeeded_favicon_domains.clear();
        }
    }

    pub fn cancel_download(&self, id: u32) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.canceled_downloads.insert(id);
        }
    }

    pub fn set_downloads_dir(&self, dir: PathBuf) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.downloads_dir = dir;
        }
    }

    /// Requests Chromium's native always-on-top Picture-in-Picture floating window for the primary video.
    pub fn request_pip(&self, tab_id: TabId) {
        let Some(browser) = self.browser_for(tab_id) else {
            return;
        };
        let Some(frame) = browser.main_frame() else {
            return;
        };
        let js = r#"(function(){const v=[...document.querySelectorAll('video')].find(x=>!x.paused&&x.readyState>0)||document.querySelector('video');if(!v)return;if(document.pictureInPictureElement){document.exitPictureInPicture().catch(()=>{});}else if(v.requestPictureInPicture){v.requestPictureInPicture().catch(()=>{});}})();"#;
        frame.execute_java_script(Some(&CefString::from(js)), None, 0);
    }

    /// Forces a fresh `SetWindowPos` on the active CEF pane (e.g. after Win11 maximize/restore).
    pub fn force_resize_active(&self) {
        if let Some(id) = self.active_tab {
            self.set_tab_visibility(id, true, self.last_bounds);
        }
        if let (Some(sec), Some(b)) = (self.last_secondary_tab, self.last_secondary_bounds) {
            self.set_tab_visibility(sec, true, b);
        }
    }

    pub fn set_shield_enabled(&self, enabled: bool) {
        if let Ok(shared) = self.shared.lock() {
            shared.shield_enabled.store(enabled, Ordering::Relaxed);
        }
    }

    pub fn set_phishing_shield_enabled(&self, _enabled: bool) {}

    pub fn phishing_db_count(&self) -> usize {
        0
    }

    pub fn reload_phishing_db(&self, _profile_dir: &Path) -> usize {
        0
    }

    pub fn get_site_security_stats(&self, _domain: &str) -> (u64, u64) {
        (0, 0)
    }

    pub fn allow_phishing_domain(&self, _domain: &str, _profile_dir: &Path) {}

    pub fn clear_forgetful_cookies_except(&self, _allowlist: &[String]) {}

    pub fn set_https_only_enabled(&self, enabled: bool) {
        if let Ok(shared) = self.shared.lock() {
            shared.https_only_enabled.store(enabled, Ordering::Relaxed);
        }
    }

    pub fn spawn_sibling_engine(&self) -> Option<Self> {
        None
    }

    pub fn set_zoom_factor(&self, tab_id: TabId, factor: f64) {
        let Some(browser) = self.browser_for(tab_id) else {
            return;
        };
        if let Some(host) = browser.host() {
            // Chromium zoom level uses 1.2^level == factor
            let level = factor.clamp(0.25, 5.0).ln() / 1.2f64.ln();
            host.set_zoom_level(level);
        }
    }

    pub fn set_block_third_party_cookies(&self, _enabled: bool) {}

    pub fn boot_hardware_acceleration(&self) -> bool {
        true
    }

    pub fn boot_doh_provider(&self) -> zynkn_core::DohProvider {
        zynkn_core::DohProvider::Auto
    }

    pub fn boot_proxy_url(&self) -> String {
        String::new()
    }

    pub fn boot_chrome_extensions_enabled(&self) -> bool {
        false
    }

    pub fn chrome_extensions_dir(&self) -> PathBuf {
        PathBuf::new()
    }

    pub fn refresh_chrome_extensions(&self) {}

    pub fn add_chrome_extension(&self, _folder: &Path) {}

    pub fn set_chrome_extension_enabled(&self, _ext_id: &str, _enabled: bool) {}

    pub fn remove_chrome_extension(&self, _ext_id: &str) {}

    pub fn suspend_tab(&self, _tab_id: TabId) {}

    pub fn resume_tab(&self, _tab_id: TabId) {}

    pub fn set_tab_incognito(&self, _tab_id: TabId, _incognito: bool) {}

    pub fn find_in_page(&self, _tab_id: TabId, _query: &str, _case_sensitive: bool, _delta: i32) {}

    pub fn clear_find_highlights(&self, _tab_id: TabId) {}

    pub fn extract_page_text(&self, _tab_id: TabId) {}

    pub fn capture_page_png(&self, _tab_id: TabId, _dest: PathBuf) {}

    pub fn export_page_pdf(&self, _tab_id: TabId, _dest: PathBuf) {}

    pub fn clear_browsing_data(&self, _kind_mask: u32, _hours_back: u32) {}

    pub fn clear_browsing_data_minutes(&self, _kind_mask: u32, _mins_back: u32) {}

    pub fn set_site_permissions(&self, _cfg: crate::shared::SitePermissionsConfig) {}

    pub fn reply_userscript_xhr(&self, _tab_id: TabId, _req_id: u64, _status: u32, _body: &str, _error: Option<&str>) {}

    pub fn process_failed_count(&self) -> u64 {
        0
    }

    pub fn execute_js(&self, tab_id: TabId, js: &str) {
        let Some(browser) = self.browser_for(tab_id) else {
            return;
        };
        if let Some(frame) = browser.main_frame() {
            frame.execute_java_script(Some(&CefString::from(js)), None, 0);
        }
    }

    pub fn blocked_requests_count(&self) -> u64 {
        self.shared
            .lock()
            .map(|s| s.blocked_requests.load(Ordering::Relaxed))
            .unwrap_or(0)
    }

    pub fn set_disabled_extensions(&self, disabled: HashSet<String>) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.disabled_extensions = disabled;
        }
    }

    pub fn reload_extensions(&self) -> Vec<LoadedExtension> {
        if let Ok(mut shared) = self.shared.lock() {
            let exts = load_extensions(&shared.extensions_dir);
            shared.extensions = exts.clone();
            exts
        } else {
            Vec::new()
        }
    }

    pub fn extensions_dir(&self) -> PathBuf {
        self.shared
            .lock()
            .map(|s| s.extensions_dir.clone())
            .unwrap_or_else(|_| PathBuf::from("extensions"))
    }

    /// Initiates non-blocking browser teardown so the GPUI Win32 message loop keeps pumping.
    /// This prevents cross-thread `DestroyWindow` deadlocks when `multi_threaded_message_loop = 1`.
    pub fn begin_shutdown(&mut self) {
        if self.shut_down {
            return;
        }
        let browsers: Vec<Browser> = if let Ok(mut shared) = self.shared.lock() {
            shared.shutting_down = true;
            shared.pending_visible = None;
            shared.pending_split = None;
            shared.pending_overlay = None;
            let mut list = Vec::new();
            for (&id, browser) in &shared.by_tab {
                if !shared.closing_tabs.contains(&id) {
                    list.push((id, browser.clone()));
                }
            }
            let mut out = Vec::with_capacity(list.len());
            for (id, browser) in list {
                shared.closing_tabs.insert(id);
                out.push(browser);
            }
            out
        } else {
            Vec::new()
        };
        self.active_tab = None;
        self.last_secondary_tab = None;
        self.last_secondary_bounds = None;

        for browser in browsers {
            apply_browser_window_state(&browser, false, self.last_bounds, false);
            if let Some(host) = browser.host() {
                if host.has_dev_tools() != 0 {
                    host.close_dev_tools();
                }
                host.close_browser(1);
            }
        }
    }

    /// Returns true when all CEF child browsers have finished tearing down.
    pub fn is_shutdown_ready(&self) -> bool {
        self.shared
            .lock()
            .map(|s| s.by_tab.is_empty() && s.creating_tabs.is_empty())
            .unwrap_or(true)
    }

    /// Finalizes CEF shutdown once all child browsers are closed (safe to call once).
    pub fn finish_shutdown(&mut self, force_skip_cef_shutdown: bool) {
        if self.shut_down {
            return;
        }
        self.shut_down = true;
        if force_skip_cef_shutdown {
            tracing::warn!("CEF shutdown timed out waiting for child browsers; skipping blocking cef::shutdown()");
            return;
        }
        tracing::info!("All CEF browsers closed cleanly; calling cef::shutdown()");
        shutdown();
    }

    pub fn shutdown(&mut self) {
        if self.shut_down {
            return;
        }
        self.begin_shutdown();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if self.is_shutdown_ready() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let timed_out = !self.is_shutdown_ready();
        self.finish_shutdown(timed_out);
    }

    fn browser_for(&self, tab_id: TabId) -> Option<Browser> {
        self.shared
            .lock()
            .ok()
            .and_then(|s| s.by_tab.get(&tab_id).cloned())
    }

    fn create_child_browser(
        &self,
        tab_id: TabId,
        parent: NativeParentHandle,
        bounds: SurfaceBounds,
        url: &str,
    ) {
        let cef_rect = Rect {
            x: bounds.x,
            y: bounds.y,
            width: bounds.width.max(1),
            height: bounds.height.max(1),
        };

        #[cfg(target_os = "windows")]
        let parent_handle = cef::sys::HWND(parent.0 as *mut _);
        #[cfg(not(target_os = "windows"))]
        let parent_handle = parent.0 as cef::sys::cef_window_handle_t;

        tracing::info!("Creating CEF child browser for {:?} url={} bounds={:?}", tab_id, url, bounds);
        let mut window_info = WindowInfo::default().set_as_child(parent_handle, &cef_rect);
        window_info.runtime_style = RuntimeStyle::ALLOY;
        let browser_settings = BrowserSettings {
            background_color: 0xFF0E1015,
            ..Default::default()
        };

        let mut client = ZynknClient::new(tab_id, self.shared.clone(), self.event_tx.clone());
        let url_cef = CefString::from(url);

        let created = browser_host_create_browser(
            Some(&window_info),
            Some(&mut client),
            Some(&url_cef),
            Some(&browser_settings),
            None,
            None,
        );
        if created == 0 {
            if let Ok(mut shared) = self.shared.lock() {
                shared.creating_tabs.remove(&tab_id);
            }
            tracing::warn!("browser_host_create_browser returned 0 for {:?}", tab_id);
        }
    }

    fn is_closing(&self, tab_id: TabId) -> bool {
        self.shared
            .lock()
            .map(|s| s.closing_tabs.contains(&tab_id))
            .unwrap_or(false)
    }

    fn set_tab_visibility(&self, tab_id: TabId, visible: bool, bounds: SurfaceBounds) {
        if self.is_closing(tab_id) {
            return;
        }
        let Some(browser) = self.browser_for(tab_id) else {
            return;
        };
        apply_browser_window_state(&browser, visible, bounds, false);
    }

    fn set_tab_visibility_top(&self, tab_id: TabId, visible: bool, bounds: SurfaceBounds) {
        let Some(browser) = self.browser_for(tab_id) else {
            return;
        };
        apply_browser_window_state(&browser, visible, bounds, true);
    }
}

impl Drop for CefEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Thread-safe handle used by secondary GPUI ZynkN windows to create/control their own CEF child HWND.
#[derive(Clone)]
pub struct DetachedLauncher {
    shared: Arc<Mutex<SharedBrowsers>>,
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
        if let Ok(mut shared) = self.shared.lock() {
            shared.detached_tabs.insert(tab_id);
            shared.creating_tabs.insert(tab_id);
        }
        let cef_rect = Rect {
            x: bounds.x,
            y: bounds.y,
            width: bounds.width.max(1),
            height: bounds.height.max(1),
        };
        #[cfg(target_os = "windows")]
        let parent_handle = cef::sys::HWND(parent.0 as *mut _);
        #[cfg(not(target_os = "windows"))]
        let parent_handle = parent.0 as cef::sys::cef_window_handle_t;
        let mut window_info = WindowInfo::default().set_as_child(parent_handle, &cef_rect);
        window_info.runtime_style = RuntimeStyle::ALLOY;
        let browser_settings = BrowserSettings {
            background_color: 0xFF0E1015,
            ..Default::default()
        };
        let mut client = ZynknClient::new(tab_id, self.shared.clone(), tx);
        let url_cef = CefString::from(url);
        let _ = browser_host_create_browser(
            Some(&window_info),
            Some(&mut client),
            Some(&url_cef),
            Some(&browser_settings),
            None,
            None,
        );
        (
            DetachedBrowser {
                tab_id,
                shared: self.shared.clone(),
            },
            rx,
        )
    }
}

/// Controller for a single CEF child browser mounted inside a detached ZynkN GPUI window.
#[derive(Clone)]
pub struct DetachedBrowser {
    pub tab_id: TabId,
    shared: Arc<Mutex<SharedBrowsers>>,
}

impl DetachedBrowser {
    fn browser(&self) -> Option<Browser> {
        self.shared
            .lock()
            .ok()
            .and_then(|s| s.by_tab.get(&self.tab_id).cloned())
    }

    pub fn resize(&self, bounds: SurfaceBounds) {
        if let Some(b) = self.browser() {
            apply_browser_window_state(&b, true, bounds, false);
        }
    }

    pub fn navigate(&self, url: &str) {
        if let Some(b) = self.browser() {
            if let Some(frame) = b.main_frame() {
                let u = CefString::from(url);
                frame.load_url(Some(&u));
            }
        }
    }

    pub fn go_back(&self) {
        if let Some(b) = self.browser() {
            b.go_back();
        }
    }

    pub fn go_forward(&self) {
        if let Some(b) = self.browser() {
            b.go_forward();
        }
    }

    pub fn reload(&self) {
        if let Some(b) = self.browser() {
            b.reload();
        }
    }

    pub fn stop(&self) {
        if let Some(b) = self.browser() {
            b.stop_load();
        }
    }

    pub fn set_focus(&self, focused: bool) {
        if let Some(host) = self.browser().and_then(|b| b.host()) {
            host.set_focus(if focused { 1 } else { 0 });
        }
    }

    pub fn set_muted(&self, muted: bool) {
        if let Some(host) = self.browser().and_then(|b| b.host()) {
            host.set_audio_muted(if muted { 1 } else { 0 });
        }
    }

    pub fn set_theme(&self, mode: PageThemeMode) {
        if let Ok(mut s) = self.shared.lock() {
            s.tab_themes.insert(self.tab_id, mode);
        }
        if let Some(b) = self.browser() {
            if let Some(frame) = b.main_frame() {
                let js = page_theme_js(mode);
                frame.execute_java_script(Some(&CefString::from(js.as_str())), None, 0);
            }
        }
    }

    pub fn toggle_dev_tools(&self) {
        if let Some(host) = self.browser().and_then(|b| b.host()) {
            if host.has_dev_tools() != 0 {
                host.close_dev_tools();
            } else {
                let icon_png = self.shared.lock().ok().and_then(|s| s.app_icon_png.clone());
                let mut dt_client = DevToolsClient::new(icon_png);
                #[cfg(target_os = "windows")]
                let mut wi = WindowInfo::default()
                    .set_as_popup(cef::sys::HWND(std::ptr::null_mut()), "ZynkN DevTools");
                #[cfg(not(target_os = "windows"))]
                let mut wi = WindowInfo::default();
                wi.runtime_style = RuntimeStyle::ALLOY;
                wi.bounds = Rect {
                    x: 120,
                    y: 120,
                    width: 980,
                    height: 660,
                };
                let settings = BrowserSettings::default();
                host.show_dev_tools(Some(&wi), Some(&mut dt_client), Some(&settings), None);
            }
        }
    }

    pub fn close(&self) {
        let browser = if let Ok(mut s) = self.shared.lock() {
            if !s.closing_tabs.insert(self.tab_id) {
                None
            } else {
                s.detached_tabs.remove(&self.tab_id);
                s.by_tab.get(&self.tab_id).cloned()
            }
        } else {
            None
        };
        if let Some(b) = browser {
            if let Some(host) = b.host() {
                host.close_browser(1);
            }
        }
    }
}

fn apply_browser_window_state(
    browser: &Browser,
    visible: bool,
    bounds: SurfaceBounds,
    raise_top: bool,
) {
    #[cfg(target_os = "windows")]
    {
        let Some(host) = browser.host() else {
            return;
        };
        let raw_hwnd = host.window_handle().0;
        if raw_hwnd.is_null() {
            return;
        }
        let hwnd = HWND(raw_hwnd.cast());
        unsafe {
            if visible {
                let _ = ShowWindow(hwnd, SW_SHOW);
                let flags = if raise_top {
                    SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE
                } else {
                    SWP_ASYNCWINDOWPOS | SWP_NOZORDER | SWP_NOACTIVATE
                };
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_TOP),
                    bounds.x,
                    bounds.y,
                    bounds.width.max(1),
                    bounds.height.max(1),
                    flags,
                );
            } else {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (browser, visible, bounds, raise_top);
    }
}

wrap_app! {
    struct ZynknApp;

    impl App {
        fn on_before_command_line_processing(
            &self,
            _process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            let Some(cmd) = command_line else {
                return;
            };
            // Keep real site isolation while capping redundant renderer processes.
            cmd.append_switch_with_value(
                Some(&CefString::from("renderer-process-limit")),
                Some(&CefString::from("6")),
            );
            cmd.append_switch_with_value(
                Some(&CefString::from("enable-features")),
                Some(&CefString::from("HighEfficiencyModeAvailable")),
            );
            cmd.append_switch_with_value(
                Some(&CefString::from("lang")),
                Some(&CefString::from("es")),
            );
        }
    }
}

wrap_client! {
    struct ZynknClient {
        tab_id: TabId,
        shared: Arc<Mutex<SharedBrowsers>>,
        event_tx: Sender<EngineEvent>,
    }

    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(ZynknLifeSpanHandler::new(
                self.tab_id,
                self.shared.clone(),
                self.event_tx.clone(),
            ))
        }

        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(ZynknDisplayHandler::new(
                self.tab_id,
                self.shared.clone(),
                self.event_tx.clone(),
            ))
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(ZynknLoadHandler::new(
                self.tab_id,
                self.shared.clone(),
                self.event_tx.clone(),
            ))
        }

        fn focus_handler(&self) -> Option<FocusHandler> {
            Some(ZynknFocusHandler::new(
                self.tab_id,
                self.event_tx.clone(),
            ))
        }

        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(ZynknContextMenuHandler::new(
                self.tab_id,
                self.event_tx.clone(),
            ))
        }

        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(ZynknDownloadHandler::new(
                self.shared.clone(),
                self.event_tx.clone(),
            ))
        }

        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(ZynknKeyboardHandler::new(self.event_tx.clone()))
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            let (shield, https_only, blocked) = self
                .shared
                .lock()
                .ok()
                .map(|s| {
                    (
                        s.shield_enabled.clone(),
                        s.https_only_enabled.clone(),
                        s.blocked_requests.clone(),
                    )
                })?;
            Some(ZynknRequestHandler::new(
                shield,
                https_only,
                blocked,
                self.event_tx.clone(),
            ))
        }
    }
}

wrap_keyboard_handler! {
    struct ZynknKeyboardHandler {
        event_tx: Sender<EngineEvent>,
    }

    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: Option<&mut cef::sys::MSG>,
            _is_keyboard_shortcut: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let Some(ev) = event else {
                return 0;
            };
            if ev.type_ != cef::KeyEventType::RAWKEYDOWN {
                return 0;
            }
            const FLAG_SHIFT: u32 = 1 << 1;
            const FLAG_CTRL: u32 = 1 << 2;
            const FLAG_ALT: u32 = 1 << 3;
            let ctrl = (ev.modifiers & FLAG_CTRL) != 0;
            let shift = (ev.modifiers & FLAG_SHIFT) != 0;
            let alt = (ev.modifiers & FLAG_ALT) != 0;
            let vk = ev.windows_key_code;

            let action: Option<&str> = match vk {
                0x7B => Some("devtools"),                          // F12
                0x74 => Some("reload"),                            // F5
                0x49 if ctrl && shift => Some("devtools"),         // Ctrl+Shift+I
                0x52 if ctrl => Some("reload"),                    // Ctrl+R
                0x4C if ctrl => Some("focus_omnibox"),             // Ctrl+L
                0x44 if alt => Some("focus_omnibox"),              // Alt+D
                0x54 if ctrl && shift => Some("reopen_tab"),       // Ctrl+Shift+T
                0x54 if ctrl => Some("new_tab"),                   // Ctrl+T
                0x57 if ctrl => Some("close_tab"),                 // Ctrl+W
                0x09 if ctrl && shift => Some("prev_tab"),         // Ctrl+Shift+Tab
                0x09 if ctrl => Some("next_tab"),                  // Ctrl+Tab
                0x42 if ctrl && shift => Some("bookmarks_drawer"), // Ctrl+Shift+B
                0x42 if ctrl => Some("bookmarks_bar"),             // Ctrl+B
                0x44 if ctrl && shift => Some("split_view"),       // Ctrl+Shift+D
                0x44 if ctrl => Some("bookmark_add"),              // Ctrl+D
                0x4A if ctrl => Some("downloads"),                 // Ctrl+J
                0x43 if ctrl && shift => Some("toggle_compact"),   // Ctrl+Shift+C
                0xBC if ctrl => Some("settings"),                  // Ctrl+,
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
                let _ = self.event_tx.send(EngineEvent::ShortcutTriggered {
                    action: act.to_string(),
                });
                return 1;
            }
            0
        }
    }
}

wrap_download_handler! {
    struct ZynknDownloadHandler {
        shared: Arc<Mutex<SharedBrowsers>>,
        event_tx: Sender<EngineEvent>,
    }

    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _url: Option<&CefString>,
            _request_method: Option<&CefString>,
        ) -> ::std::os::raw::c_int {
            1
        }

        fn on_before_download(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> ::std::os::raw::c_int {
            let Some(cb) = callback else {
                return 0;
            };
            let name = suggested_name
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "descarga".to_string());
            let dir = self
                .shared
                .lock()
                .map(|s| s.downloads_dir.clone())
                .unwrap_or_else(|_| default_downloads_dir());
            let _ = std::fs::create_dir_all(&dir);
            let target = unique_download_path(&dir, &name);
            let target_str = target.to_string_lossy().into_owned();
            if let Some(item) = download_item {
                let id = item.id();
                if let Ok(mut s) = self.shared.lock() {
                    s.dl_meta.insert(id, (name.clone(), target_str.clone()));
                    s.dl_last_emit.insert(id, Instant::now());
                }
                let _ = self.event_tx.send(EngineEvent::DownloadUpdated(DownloadInfo {
                    id,
                    file_name: name,
                    full_path: target_str.clone(),
                    url: CefString::from(&item.url()).to_string(),
                    received_bytes: item.received_bytes(),
                    total_bytes: item.total_bytes(),
                    speed_bps: item.current_speed(),
                    is_complete: false,
                    is_canceled: false,
                    is_in_progress: true,
                }));
            }
            cb.cont(Some(&CefString::from(target_str.as_str())), 0);
            1
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            let Some(item) = download_item else {
                return;
            };
            let id = item.id();
            let is_complete = item.is_complete() != 0;
            let raw_canceled = item.is_canceled() != 0;

            let (should_cancel, emit_now, cached_meta) = if let Ok(mut s) = self.shared.lock() {
                let cancel = s.canceled_downloads.remove(&id);
                let terminal = is_complete || raw_canceled || cancel;
                let now = Instant::now();
                let should_emit = terminal
                    || s.dl_last_emit
                        .get(&id)
                        .map(|t| now.duration_since(*t) >= Duration::from_millis(120))
                        .unwrap_or(true);
                if should_emit {
                    s.dl_last_emit.insert(id, now);
                }
                let meta = s.dl_meta.get(&id).cloned();
                if terminal {
                    s.dl_last_emit.remove(&id);
                    s.dl_meta.remove(&id);
                }
                (cancel, should_emit, meta)
            } else {
                (false, true, None)
            };

            if should_cancel {
                if let Some(cb) = callback {
                    cb.cancel();
                }
            }
            if !emit_now {
                return;
            }
            let raw_path = CefString::from(&item.full_path()).to_string();
            let raw_suggested = CefString::from(&item.suggested_file_name()).to_string();
            let (cached_name, cached_path) = cached_meta.unwrap_or_default();
            let full_path = if !raw_path.is_empty() {
                raw_path
            } else {
                cached_path
            };
            let file_name = Path::new(&full_path)
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .filter(|s| !s.is_empty())
                .or_else(|| (!raw_suggested.is_empty()).then_some(raw_suggested))
                .unwrap_or(cached_name);
            let is_canceled = raw_canceled || should_cancel;
            let is_in_progress = item.is_in_progress() != 0 && !is_complete && !is_canceled;
            let _ = self.event_tx.send(EngineEvent::DownloadUpdated(DownloadInfo {
                id,
                file_name,
                full_path,
                url: CefString::from(&item.url()).to_string(),
                received_bytes: item.received_bytes(),
                total_bytes: item.total_bytes(),
                speed_bps: if is_in_progress {
                    item.current_speed()
                } else {
                    0
                },
                is_complete,
                is_canceled,
                is_in_progress,
            }));
        }
    }
}

wrap_request_handler! {
    struct ZynknRequestHandler {
        shield_enabled: Arc<AtomicBool>,
        https_only_enabled: Arc<AtomicBool>,
        blocked_requests: Arc<AtomicU64>,
        event_tx: Sender<EngineEvent>,
    }

    impl RequestHandler {
        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            _is_navigation: ::std::os::raw::c_int,
            _is_download: ::std::os::raw::c_int,
            _request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut ::std::os::raw::c_int>,
        ) -> Option<ResourceRequestHandler> {
            Some(ZynknResourceRequestHandler::new(
                self.shield_enabled.clone(),
                self.https_only_enabled.clone(),
                self.blocked_requests.clone(),
                self.event_tx.clone(),
            ))
        }
    }
}

wrap_resource_request_handler! {
    struct ZynknResourceRequestHandler {
        shield_enabled: Arc<AtomicBool>,
        https_only_enabled: Arc<AtomicBool>,
        blocked_requests: Arc<AtomicU64>,
        event_tx: Sender<EngineEvent>,
    }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let Some(request) = request else {
                return ReturnValue::CONTINUE;
            };
            let url = CefString::from(&request.url()).to_string();
            if self.shield_enabled.load(Ordering::Relaxed) && is_tracker_url(&url) {
                let total = self.blocked_requests.fetch_add(1, Ordering::Relaxed) + 1;
                let _ = self.event_tx.send(EngineEvent::BlockedTracker {
                    total_blocked: total,
                });
                return ReturnValue::CANCEL;
            }
            if self.https_only_enabled.load(Ordering::Relaxed) && should_upgrade_https(&url) {
                let upgraded = format!("https://{}", &url["http://".len()..]);
                request.set_url(Some(&CefString::from(upgraded.as_str())));
            }
            ReturnValue::CONTINUE
        }
    }
}

const TRACKER_DOMAINS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "google-analytics.com",
    "googletagmanager.com",
    "adservice.google.com",
    "pagead2.googlesyndication.com",
    "adnxs.com",
    "criteo.com",
    "criteo.net",
    "outbrain.com",
    "taboola.com",
    "pubmatic.com",
    "scorecardresearch.com",
    "hotjar.com",
    "mixpanel.com",
    "analytics.tiktok.com",
    "ads.twitter.com",
    "pixel.advertising.com",
    "quantserve.com",
    "moatads.com",
];

fn is_tracker_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    if lower.contains("connect.facebook.net/") && lower.contains("fbevents.js") {
        return true;
    }
    let host = extract_domain_raw(&lower);
    TRACKER_DOMAINS
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

fn should_upgrade_https(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    let host_only = host.split(':').next().unwrap_or(host);
    !(host_only == "localhost"
        || host_only == "127.0.0.1"
        || host_only == "[::1]"
        || host_only.starts_with("192.168.")
        || host_only.starts_with("10."))
}

fn default_downloads_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        PathBuf::from(profile).join("Downloads")
    } else {
        PathBuf::from("Downloads")
    }
}

fn unique_download_path(dir: &Path, name: &str) -> PathBuf {
    let clean: String = name
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    let candidate = dir.join(&clean);
    if !candidate.exists() {
        return candidate;
    }
    let p = Path::new(&clean);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("descarga");
    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("");
    for i in 1..999 {
        let next = if ext.is_empty() {
            dir.join(format!("{stem} ({i})"))
        } else {
            dir.join(format!("{stem} ({i}).{ext}"))
        };
        if !next.exists() {
            return next;
        }
    }
    candidate
}

wrap_context_menu_handler! {
    struct ZynknContextMenuHandler {
        tab_id: TabId,
        event_tx: Sender<EngineEvent>,
    }

    impl ContextMenuHandler {
        fn run_context_menu(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            _model: Option<&mut MenuModel>,
            callback: Option<&mut RunContextMenuCallback>,
        ) -> ::std::os::raw::c_int {
            if let Some(cb) = callback {
                cb.cancel();
            }
            let Some(params) = params else {
                return 0;
            };
            let page_url = frame
                .map(|f| CefString::from(&f.url()).to_string())
                .unwrap_or_else(|| CefString::from(&params.page_url()).to_string());
            let info = ContextMenuInfo {
                tab_id: self.tab_id,
                x: params.xcoord(),
                y: params.ycoord(),
                link_url: CefString::from(&params.link_url()).to_string(),
                image_url: if params.has_image_contents() != 0 {
                    CefString::from(&params.source_url()).to_string()
                } else {
                    String::new()
                },
                selection_text: CefString::from(&params.selection_text()).to_string(),
                is_editable: params.is_editable() != 0,
                page_url,
            };
            let _ = self.event_tx.send(EngineEvent::ContextMenuRequested(info));
            // Suppress Chromium's plain gray Win32 context menu so GPUI draws ZynkN's GPU menu.
            1
        }
    }
}

wrap_focus_handler! {
    struct ZynknFocusHandler {
        tab_id: TabId,
        event_tx: Sender<EngineEvent>,
    }

    impl FocusHandler {
        fn on_got_focus(&self, _browser: Option<&mut Browser>) {
            let _ = self.event_tx.send(EngineEvent::BrowserFocused {
                tab_id: self.tab_id,
            });
        }
    }
}

wrap_life_span_handler! {
    struct ZynknLifeSpanHandler {
        tab_id: TabId,
        shared: Arc<Mutex<SharedBrowsers>>,
        event_tx: Sender<EngineEvent>,
    }

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let url = target_url.map(|u| u.to_string()).unwrap_or_default();
            if url.starts_with("http://") || url.starts_with("https://") {
                let lower = url.to_ascii_lowercase();
                // Keep window.opener intact ONLY for OAuth login popups that need postMessage.
                let is_oauth = [
                    "accounts.google.",
                    "github.com/login/oauth",
                    "login.microsoftonline.",
                    "login.live.",
                    "appleid.apple.",
                    "discord.com/oauth2",
                    "api.twitter.com/oauth",
                    "facebook.com/v",
                ]
                .iter()
                .any(|pat| lower.contains(pat));
                if !is_oauth {
                    let _ = self.event_tx.send(EngineEvent::OpenUrlInNewTab { url });
                    return 1;
                }
            }
            0
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else {
                return;
            };
        let should_close = self
            .shared
            .lock()
            .map(|s| s.shutting_down || s.closing_tabs.contains(&self.tab_id))
            .unwrap_or(false);
        if should_close {
            if let Ok(mut shared) = self.shared.lock() {
                shared.creating_tabs.remove(&self.tab_id);
                shared.closing_tabs.insert(self.tab_id);
                shared.by_tab.insert(self.tab_id, browser.clone());
            }
            if let Some(host) = browser.host() {
                host.close_browser(1);
            }
            return;
        }
            let reg = browser.host().and_then(|host| {
                let mut observer =
                    ZynknDevToolsObserver::new(self.tab_id, self.event_tx.clone());
                host.add_dev_tools_message_observer(Some(&mut observer))
            });
            let (visible, bounds) = if let Ok(mut shared) = self.shared.lock() {
                shared.creating_tabs.remove(&self.tab_id);
                shared.by_tab.insert(self.tab_id, browser.clone());
                if let Some(reg) = reg {
                    shared.observers.insert(self.tab_id, reg);
                }
                shared
                    .tab_by_browser_id
                    .insert(browser.identifier(), self.tab_id);
                if shared.pending_visible == Some(self.tab_id) {
                    (true, shared.pending_bounds)
                } else if let Some((sec_id, sec_bounds)) = shared.pending_split {
                    if sec_id == self.tab_id {
                        (true, sec_bounds)
                    } else if let Some((ov_id, ov_bounds)) = shared.pending_overlay {
                        if ov_id == self.tab_id {
                            (true, ov_bounds)
                        } else {
                            (false, shared.pending_bounds)
                        }
                    } else {
                        (false, shared.pending_bounds)
                    }
                } else if let Some((ov_id, ov_bounds)) = shared.pending_overlay {
                    if ov_id == self.tab_id {
                        (true, ov_bounds)
                    } else {
                        (false, shared.pending_bounds)
                    }
                } else {
                    (false, shared.pending_bounds)
                }
            } else {
                (false, SurfaceBounds::new(0, 0, 800, 600))
            };
            let is_overlay = self
                .shared
                .lock()
                .ok()
                .and_then(|s| s.pending_overlay)
                .is_some_and(|(ov_id, _)| ov_id == self.tab_id);
            apply_browser_window_state(browser, visible, bounds, is_overlay);
            let _ = self.event_tx.send(EngineEvent::TabCreated {
                tab_id: self.tab_id,
            });
        }

        fn do_close(&self, browser: Option<&mut Browser>) -> ::std::os::raw::c_int {
            // Returning 0 from a child browser on Windows causes CEF to post WM_CLOSE to our
            // top-level GPUI window, exiting the entire app when a tab sleeps or group collapses!
            // Destroy only this child HWND and return 1 so the main browser window stays open.
            #[cfg(target_os = "windows")]
            if let Some(browser) = browser {
                if let Some(host) = browser.host() {
                    let raw = host.window_handle().0;
                    if !raw.is_null() {
                        unsafe {
                            let _ = DestroyWindow(HWND(raw.cast()));
                        }
                    }
                }
            }
            let _ = browser;
            1
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Ok(mut shared) = self.shared.lock() {
                shared.creating_tabs.remove(&self.tab_id);
                shared.closing_tabs.remove(&self.tab_id);
                shared.detached_tabs.remove(&self.tab_id);
                shared.by_tab.remove(&self.tab_id);
                shared.observers.remove(&self.tab_id);
                if let Some(browser) = browser {
                    shared.tab_by_browser_id.remove(&browser.identifier());
                }
            }
            let _ = self.event_tx.send(EngineEvent::TabClosed {
                tab_id: self.tab_id,
            });
        }
    }
}

wrap_display_handler! {
    struct ZynknDisplayHandler {
        tab_id: TabId,
        shared: Arc<Mutex<SharedBrowsers>>,
        event_tx: Sender<EngineEvent>,
    }

    impl DisplayHandler {
        fn on_title_change(&self, _browser: Option<&mut Browser>, title: Option<&CefString>) {
            let Some(title) = title else {
                return;
            };
            let _ = self.event_tx.send(EngineEvent::TitleChanged {
                tab_id: self.tab_id,
                title: title.to_string(),
            });
        }

        fn on_favicon_urlchange(
            &self,
            browser: Option<&mut Browser>,
            icon_urls: Option<&mut CefStringList>,
        ) {
            let (Some(browser), Some(icon_urls)) = (browser, icon_urls) else {
                return;
            };
            let page_url = browser
                .main_frame()
                .map(|f| CefString::from(&f.url()).to_string())
                .unwrap_or_default();
            let domain = extract_domain_raw(&page_url);
            if domain.is_empty() {
                return;
            }
            let urls = read_cef_string_list(icon_urls);
            let Some(best_url) = pick_best_favicon_url(&urls) else {
                return;
            };
            tracing::info!("Favicon candidate for {domain}: {best_url}");
            let cache_dir = {
                let Ok(mut shared) = self.shared.lock() else {
                    return;
                };
                if shared.succeeded_favicon_domains.contains(&domain)
                    || !shared.fetched_favicon_urls.insert(best_url.clone())
                {
                    return;
                }
                shared.favicon_cache_dir.clone()
            };
            if let Some(host) = browser.host() {
                let mut cb = ZynknFaviconCallback::new(
                    domain,
                    cache_dir,
                    self.shared.clone(),
                    self.event_tx.clone(),
                );
                host.download_image(Some(&CefString::from(best_url.as_str())), 1, 64, 0, Some(&mut cb));
            }
        }

        fn on_address_change(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            url: Option<&CefString>,
        ) {
            if let Some(frame) = frame {
                if frame.is_main() == 0 {
                    return;
                }
            }
            let Some(url) = url else {
                return;
            };
            let _ = self.event_tx.send(EngineEvent::AddressChanged {
                tab_id: self.tab_id,
                url: url.to_string(),
            });
        }

        fn on_console_message(
            &self,
            _browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let Some(message) = message else {
                return 0;
            };
            let text = message.to_string();
            if let Some(json_str) = text.strip_prefix("__ZYNKN_TR_REQ__:") {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(json_str) {
                    let lang = val
                        .get("lang")
                        .and_then(|v| v.as_str())
                        .unwrap_or("es")
                        .to_string();
                    let total = val.get("total").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let offset = val.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let items: Vec<String> = val
                        .get("items")
                        .and_then(|v| v.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str().map(str::to_string))
                                .collect()
                        })
                        .unwrap_or_default();
                    let tab_id = self.tab_id;
                    let tx = self.event_tx.clone();
                    if items.is_empty() || total == 0 {
                        let _ = tx.send(EngineEvent::TranslationProgress {
                            tab_id,
                            lang,
                            done: 0,
                            total: 0,
                            error: Some("Sin texto traducible".to_string()),
                        });
                        return 1;
                    }
                    std::thread::spawn(move || {
                        match crate::translate::translate_batch(&items, &lang) {
                            Ok(translated) => {
                                let _ = tx.send(EngineEvent::TranslationBatchReady {
                                    tab_id,
                                    lang,
                                    offset,
                                    total,
                                    translated,
                                });
                            }
                            Err(err) => {
                                let _ = tx.send(EngineEvent::TranslationProgress {
                                    tab_id,
                                    lang,
                                    done: 0,
                                    total,
                                    error: Some(err.to_string()),
                                });
                            }
                        }
                    });
                }
                return 1;
            }
            if let Some(json_str) = text.strip_prefix("__ZYNKN_ONB__:") {
                let _ = self.event_tx.send(EngineEvent::OnboardingAction {
                    tab_id: self.tab_id,
                    json: json_str.to_string(),
                });
                return 1;
            }
            if let Some(url) = text.strip_prefix("__ZYNKN_GLANCE__:") {
                let clean = url.trim().to_string();
                if clean.starts_with("http://") || clean.starts_with("https://") {
                    let _ = self.event_tx.send(EngineEvent::GlanceRequested { url: clean });
                }
                return 1;
            }
            if let Some(payload) = text.strip_prefix("__ZYNKN_MEDIA__:") {
                let parts: Vec<&str> = payload.split('|').collect();
                if parts.len() == 6 {
                    let has_media = parts[0] == "1";
                    let playing = parts[1] == "1";
                    let paused = parts[2] == "1";
                    let is_live = parts[3] == "1";
                    let current_secs = parts[4].parse::<f64>().unwrap_or(0.0);
                    let duration_secs = parts[5].parse::<f64>().unwrap_or(0.0);
                    let _ = self.event_tx.send(EngineEvent::MediaStateChanged {
                        tab_id: self.tab_id,
                        has_media,
                        playing,
                        paused,
                        is_live,
                        current_secs,
                        duration_secs,
                    });
                    let _ = self.event_tx.send(EngineEvent::AudioPlayingChanged {
                        tab_id: self.tab_id,
                        playing,
                    });
                }
                return 1;
            }
            0
        }
    }
}

const GLANCE_WATCHER_JS: &str = r#"
(function() {
  if (window.__zynknGlanceHooked) return;
  window.__zynknGlanceHooked = true;
  window.addEventListener('click', function(e) {
    if (!e.altKey || e.button !== 0 || e.ctrlKey || e.metaKey) return;
    const a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
    if (a && /^https?:\/\//i.test(a.href)) {
      e.preventDefault();
      e.stopPropagation();
      console.debug('__ZYNKN_GLANCE__:' + a.href);
    }
  }, true);
})();
"#;

const AUDIO_WATCHER_JS: &str = r#"
(function() {
  if (window.__zynknAudioHooked) {
    if (window.__zynknApplyVol) window.__zynknApplyVol();
    return;
  }
  window.__zynknAudioHooked = true;
  if (typeof window.__zynknVol !== 'number') window.__zynknVol = 1.0;
  let lastPayload = '';
  const audibleSet = new WeakSet();
  function mediaElements() {
    return [...document.querySelectorAll('video, audio')];
  }
  function isLikelyAudible(el) {
    // Ignore silent ambient/hero autoplay loops like GitHub's background video!
    if (el.tagName === 'AUDIO') return true;
    if (el.muted || el.defaultMuted) return false;
    if (el.volume <= 0.005) return false;
    if (el.loop && el.autoplay && !el.controls) return false;
    if (el.mozHasAudio === false) return false;
    if (typeof el.webkitAudioDecodedByteCount === 'number' && el.currentTime > 1.0 && el.webkitAudioDecodedByteCount === 0) {
      return false;
    }
    if (el.audioTracks && el.audioTracks.length === 0) return false;
    return true;
  }
  function pickPrimary() {
    const els = mediaElements();
    for (const e of els) {
      if (!e.paused && !e.ended && e.readyState > 1 && isLikelyAudible(e)) {
        audibleSet.add(e);
        return e;
      }
    }
    for (const e of els) {
      if (audibleSet.has(e) && e.readyState > 0 && !e.ended) {
        return e;
      }
    }
    return null;
  }
  function emitState() {
    const target = pickPrimary();
    let payload = '0|0|0|0|0|0';
    if (target) {
      const playing = !target.paused && !target.ended && target.readyState > 1 && !target.muted && target.volume > 0.005;
      const paused = target.paused;
      const dur = Number(target.duration);
      const isLive = !isFinite(dur) || dur <= 0 || dur > 86400;
      const cur = Math.max(0, Number(target.currentTime || 0));
      const safeDur = isLive ? 0 : dur;
      payload = `1|${playing ? 1 : 0}|${paused ? 1 : 0}|${isLive ? 1 : 0}|${cur.toFixed(1)}|${safeDur.toFixed(1)}`;
    }
    if (payload !== lastPayload) {
      lastPayload = payload;
      console.debug('__ZYNKN_MEDIA__:' + payload);
    }
  }
  window.__zynknEmitMedia = emitState;
  function applyVol() {
    const v = Math.max(0, Math.min(1, Number(window.__zynknVol ?? 1)));
    for (const el of mediaElements()) {
      try {
        if (!el.muted && Math.abs(el.volume - v) > 0.005) el.volume = v;
      } catch (_) {}
    }
    emitState();
  }
  window.__zynknApplyVol = applyVol;
  function hook(el) {
    if (el.__zynknBound) return;
    el.__zynknBound = true;
    ['play', 'playing', 'pause', 'ended', 'volumechange', 'loadedmetadata', 'seeked'].forEach(ev => {
      el.addEventListener(ev, () => {
        if ((ev === 'play' || ev === 'playing' || ev === 'loadedmetadata') && !el.muted) {
          const v = Math.max(0, Math.min(1, Number(window.__zynknVol ?? 1)));
          if (Math.abs(el.volume - v) > 0.005) { try { el.volume = v; } catch (_) {} }
        }
        emitState();
      }, { passive: true });
    });
  }
  function scan() {
    for (const el of mediaElements()) hook(el);
    applyVol();
  }
  scan();
  const obs = new MutationObserver(() => scan());
  if (document.documentElement) {
    obs.observe(document.documentElement, { childList: true, subtree: true });
  }
  setInterval(scan, 1000);
})();
"#;

wrap_load_handler! {
    struct ZynknLoadHandler {
        tab_id: TabId,
        shared: Arc<Mutex<SharedBrowsers>>,
        event_tx: Sender<EngineEvent>,
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: ::std::os::raw::c_int,
            can_go_back: ::std::os::raw::c_int,
            can_go_forward: ::std::os::raw::c_int,
        ) {
            let _ = self.event_tx.send(EngineEvent::LoadingStateChanged {
                tab_id: self.tab_id,
                is_loading: is_loading != 0,
                can_go_back: can_go_back != 0,
                can_go_forward: can_go_forward != 0,
            });
        }

        fn on_load_end(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _http_status_code: ::std::os::raw::c_int,
        ) {
            let Some(frame) = frame else {
                return;
            };
            if frame.is_main() == 0 {
                return;
            }
            let (vol, muted, theme) = self
                .shared
                .lock()
                .map(|s| {
                    (
                        *s.tab_volumes.get(&self.tab_id).unwrap_or(&1.0),
                        *s.tab_muted.get(&self.tab_id).unwrap_or(&false),
                        *s.tab_themes.get(&self.tab_id).unwrap_or(&PageThemeMode::Auto),
                    )
                })
                .unwrap_or((1.0, false, PageThemeMode::Auto));
            if let Some(ref browser) = browser {
                if let Some(host) = browser.host() {
                    if muted || vol <= 0.001 {
                        host.set_audio_muted(1);
                    }
                }
            }
            let init_js = format!(
                "window.__zynknVol = {vol:.3};\n{AUDIO_WATCHER_JS}\n{GLANCE_WATCHER_JS}"
            );
            frame.execute_java_script(Some(&CefString::from(init_js.as_str())), None, 0);
            if theme != PageThemeMode::Auto {
                let tjs = page_theme_js(theme);
                frame.execute_java_script(Some(&CefString::from(tjs.as_str())), None, 0);
            }
            let page_url = CefString::from(&frame.url()).to_string();
            let ext_js = self.shared.lock().ok().and_then(|s| {
                build_injection_script(&s.extensions, &s.disabled_extensions, &page_url)
            });
            if let Some(script) = ext_js {
                frame.execute_java_script(Some(&CefString::from(script.as_str())), None, 0);
            }
            if let Some(ref browser) = browser {
                send_cdp_snapshot_requests(browser);
                let domain = extract_domain_raw(&page_url);
                if !domain.is_empty() && page_url.starts_with("http") {
                    if let Some(origin) = extract_origin(&page_url) {
                        let fallback_url = format!("{origin}/favicon.ico");
                        let cache_dir = self.shared.lock().ok().and_then(|mut s| {
                            if s.succeeded_favicon_domains.contains(&domain)
                                || !s.fetched_favicon_urls.insert(fallback_url.clone())
                            {
                                None
                            } else {
                                Some(s.favicon_cache_dir.clone())
                            }
                        });
                        if let (Some(cache_dir), Some(host)) = (cache_dir, browser.host()) {
                            let mut cb = ZynknFaviconCallback::new(
                                domain,
                                cache_dir,
                                self.shared.clone(),
                                self.event_tx.clone(),
                            );
                            host.download_image(
                                Some(&CefString::from(fallback_url.as_str())),
                                1,
                                64,
                                0,
                                Some(&mut cb),
                            );
                        }
                    }
                }
            }
        }
    }
}

const CDP_ID_PERF_ENABLE: i32 = 1001;
const CDP_ID_PERF_METRICS: i32 = 1002;
const CDP_ID_SCREENSHOT: i32 = 1003;

fn send_cdp_snapshot_requests(browser: &Browser) {
    let Some(host) = browser.host() else {
        return;
    };
    let enable = format!(r#"{{"id":{CDP_ID_PERF_ENABLE},"method":"Performance.enable"}}"#);
    let _ = host.send_dev_tools_message(Some(enable.as_bytes()));
    let metrics = format!(r#"{{"id":{CDP_ID_PERF_METRICS},"method":"Performance.getMetrics"}}"#);
    let _ = host.send_dev_tools_message(Some(metrics.as_bytes()));
    let shot = format!(
        r#"{{"id":{CDP_ID_SCREENSHOT},"method":"Page.captureScreenshot","params":{{"format":"jpeg","quality":55,"optimizeForSpeed":true}}}}"#
    );
    let _ = host.send_dev_tools_message(Some(shot.as_bytes()));
}

wrap_dev_tools_message_observer! {
    struct ZynknDevToolsObserver {
        tab_id: TabId,
        event_tx: Sender<EngineEvent>,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            if success == 0 {
                return;
            }
            let Some(bytes) = result else {
                return;
            };
            match message_id {
                CDP_ID_SCREENSHOT => {
                    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(bytes) {
                        if let Some(b64) = val.get("data").and_then(|v| v.as_str()) {
                            let jpeg_bytes = decode_base64(b64);
                            if !jpeg_bytes.is_empty() {
                                let _ = self.event_tx.send(EngineEvent::TabThumbnailReady {
                                    tab_id: self.tab_id,
                                    jpeg_bytes,
                                });
                            }
                        }
                    }
                }
                CDP_ID_PERF_METRICS => {
                    if let Ok(val) = serde_json::from_slice::<serde_json::Value>(bytes) {
                        let mut heap_bytes = 0.0_f64;
                        let mut nodes = 0_u64;
                        if let Some(arr) = val.get("metrics").and_then(|v| v.as_array()) {
                            for m in arr {
                                let name = m.get("name").and_then(|v| v.as_str()).unwrap_or("");
                                let value = m.get("value").and_then(|v| v.as_f64()).unwrap_or(0.0);
                                if name == "JSHeapTotalSize" {
                                    heap_bytes = value;
                                } else if name == "Nodes" {
                                    nodes = value.max(0.0) as u64;
                                }
                            }
                        }
                        let _ = self.event_tx.send(EngineEvent::TabHeapMetrics {
                            tab_id: self.tab_id,
                            js_heap_mb: heap_bytes / (1024.0 * 1024.0),
                            nodes,
                        });
                    }
                }
                _ => {}
            }
        }
    }
}

wrap_download_image_callback! {
    struct ZynknFaviconCallback {
        domain: String,
        cache_dir: PathBuf,
        shared: Arc<Mutex<SharedBrowsers>>,
        event_tx: Sender<EngineEvent>,
    }

    impl DownloadImageCallback {
        fn on_download_image_finished(
            &self,
            image_url: Option<&CefString>,
            http_status_code: ::std::os::raw::c_int,
            image: Option<&mut Image>,
        ) {
            let url_dbg = image_url.map(|u| u.to_string()).unwrap_or_default();
            if http_status_code >= 400 {
                tracing::info!("Favicon HTTP {http_status_code} for {} ({url_dbg})", self.domain);
                return;
            }
            let Some(image) = image else {
                tracing::info!("Favicon empty image for {} ({url_dbg})", self.domain);
                return;
            };
            let mut pw = 0;
            let mut ph = 0;
            let Some(bin) = image.as_png(1.0, 1, Some(&mut pw), Some(&mut ph)) else {
                tracing::info!("Favicon as_png returned None for {} ({url_dbg})", self.domain);
                return;
            };
            let size = bin.size();
            if size == 0 || size > 512 * 1024 {
                tracing::info!("Favicon invalid size {size} for {}", self.domain);
                return;
            }
            let mut buf = vec![0u8; size];
            let copied = bin.data(Some(&mut buf), 0);
            buf.truncate(copied);
            if buf.is_empty() {
                return;
            }
            if let Ok(mut shared) = self.shared.lock() {
                shared.succeeded_favicon_domains.insert(self.domain.clone());
            }
            let path = self.cache_dir.join(format!("{}.png", sanitize_domain(&self.domain)));
            let _ = std::fs::write(&path, &buf);
            tracing::info!("Saved favicon for {} ({} bytes)", self.domain, buf.len());
            let _ = self.event_tx.send(EngineEvent::FaviconReady {
                domain: self.domain.clone(),
                png_bytes: buf,
            });
        }
    }
}

fn extract_origin(url: &str) -> Option<String> {
    let scheme_end = url.find("://")? + 3;
    let rest = &url[scheme_end..];
    let host_end = rest.find('/').unwrap_or(rest.len());
    Some(url[..scheme_end + host_end].to_string())
}

fn page_theme_js(mode: PageThemeMode) -> String {
    match mode {
        PageThemeMode::Auto => {
            "(function(){const s=document.getElementById('__zynkn-theme-style');if(s)s.remove();const m=document.getElementById('__zynkn-color-scheme');if(m)m.remove();document.documentElement.style.removeProperty('color-scheme');})();".to_string()
        }
        PageThemeMode::Dark => {
            "(function(){const sid='__zynkn-theme-style';const mid='__zynkn-color-scheme';const old=document.getElementById(sid);if(old)old.remove();let meta=document.getElementById(mid);if(!meta){meta=document.createElement('meta');meta.id=mid;meta.name='color-scheme';(document.head||document.documentElement).appendChild(meta);}meta.content='dark';document.documentElement.style.colorScheme='dark';const parseLum=el=>{if(!el)return null;const bg=getComputedStyle(el).backgroundColor;const m=bg&&bg.match(/rgba?\\((\\d+),\\s*(\\d+),\\s*(\\d+)(?:,\\s*([\\d.]+))?\\)/);if(!m)return null;if(m[4]!==undefined&&parseFloat(m[4])<=0.1)return null;return 0.2126*m[1]+0.7152*m[2]+0.0722*m[3];};const lum=parseLum(document.body)??parseLum(document.documentElement)??255;if(lum<138)return;const s=document.createElement('style');s.id=sid;s.textContent='html{transition:filter 180ms ease,background-color 180ms ease !important;filter:invert(0.90) hue-rotate(180deg) brightness(0.96) contrast(0.96) !important;background:#121318 !important;}img,video,picture,canvas,iframe,[role=\"img\"],[style*=\"background-image\"],.emoji{filter:invert(1) hue-rotate(180deg) brightness(1.04) contrast(1.02) !important;}img img,video *,picture *,iframe *{filter:none !important;}';(document.head||document.documentElement).appendChild(s);})();".to_string()
        }
        PageThemeMode::Light => {
            "(function(){const sid='__zynkn-theme-style';const mid='__zynkn-color-scheme';const old=document.getElementById(sid);if(old)old.remove();let meta=document.getElementById(mid);if(!meta){meta=document.createElement('meta');meta.id=mid;meta.name='color-scheme';(document.head||document.documentElement).appendChild(meta);}meta.content='light';document.documentElement.style.colorScheme='light';const parseLum=el=>{if(!el)return null;const bg=getComputedStyle(el).backgroundColor;const m=bg&&bg.match(/rgba?\\((\\d+),\\s*(\\d+),\\s*(\\d+)(?:,\\s*([\\d.]+))?\\)/);if(!m)return null;if(m[4]!==undefined&&parseFloat(m[4])<=0.1)return null;return 0.2126*m[1]+0.7152*m[2]+0.0722*m[3];};const lum=parseLum(document.body)??parseLum(document.documentElement)??255;if(lum>=138)return;const s=document.createElement('style');s.id=sid;s.textContent='html{transition:filter 180ms ease,background-color 180ms ease !important;filter:invert(0.94) hue-rotate(180deg) brightness(1.02) contrast(0.95) !important;background:#fafafa !important;}img,video,picture,canvas,iframe,[role=\"img\"],[style*=\"background-image\"],.emoji{filter:invert(1) hue-rotate(180deg) !important;}img img,video *,picture *,iframe *{filter:none !important;}';(document.head||document.documentElement).appendChild(s);})();".to_string()
        }
    }
}

wrap_client! {
    struct DevToolsClient {
        icon_png: Option<Vec<u8>>,
    }

    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(DevToolsLifeSpanHandler::new(self.icon_png.clone()))
        }
    }
}

wrap_life_span_handler! {
    struct DevToolsLifeSpanHandler {
        icon_png: Option<Vec<u8>>,
    }

    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let (Some(browser), Some(png)) = (browser, self.icon_png.as_ref()) else {
                return;
            };
            #[cfg(target_os = "windows")]
            if let Some(host) = browser.host() {
                let raw = host.window_handle().0;
                if !raw.is_null() {
                    crate::apply_window_icon_png(NativeParentHandle(raw as usize), png);
                }
            }
            let _ = (browser, png);
        }
    }
}

fn read_cef_string_list(list: &mut CefStringList) -> Vec<String> {
    let raw: *mut cef::sys::_cef_string_list_t = list.into();
    if raw.is_null() {
        return Vec::new();
    }
    let count = unsafe { cef::sys::cef_string_list_size(raw) };
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let mut s = unsafe { std::mem::zeroed::<cef::sys::cef_string_t>() };
        let ok = unsafe { cef::sys::cef_string_list_value(raw, i, &mut s) };
        if ok != 0 {
            let cs = CefString::from(&s as *const _);
            let text = cs.to_string();
            unsafe {
                cef::sys::cef_string_utf16_clear(&mut s);
            }
            if !text.is_empty() {
                out.push(text);
            }
        }
    }
    out
}

fn pick_best_favicon_url(urls: &[String]) -> Option<String> {
    urls.iter()
        .find(|u| u.ends_with(".png") || u.contains("favicon-32") || u.contains("32x32"))
        .or_else(|| urls.iter().find(|u| !u.ends_with(".svg")))
        .or_else(|| urls.first())
        .cloned()
}

fn extract_domain_raw(url: &str) -> String {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let host = rest.split('/').next().unwrap_or("");
    let clean = host.split(':').next().unwrap_or(host);
    clean.strip_prefix("www.").unwrap_or(clean).to_lowercase()
}

fn sanitize_domain(domain: &str) -> String {
    domain
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn decode_base64(input: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u32;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => continue,
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    out
}
