//! Shared shell state models, popup planning types, and session persistence for ZynkN.

use crate::popups::SIDE_PANEL_WIDTH;
use crate::shell_helpers::resolve_profile_dir;
use gpui::AnyWindowHandle;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use zynkn_core::{BrowserState, SearchEngine, TabId, TabStatus, ThemePreset};
use zynkn_engine::{DownloadInfo, NativeParentHandle};
#[derive(Clone)]
pub(crate) enum SuggestionAction {
    SwitchTab(TabId),
    Navigate(String),
}

#[derive(Clone)]
pub(crate) struct SuggestionItem {
    pub(crate) label: String,
    pub(crate) subtitle: String,
    pub(crate) badge: &'static str,
    pub(crate) is_search: bool,
    pub(crate) color: u32,
    pub(crate) action: SuggestionAction,
}

pub(crate) const KNOWN_SITES: &[(&str, &str, u32)] = &[
    ("YouTube", "https://www.youtube.com/", 0xFF4E45),
    ("Twitch", "https://www.twitch.tv/", 0x9146FF),
    ("GitHub", "https://github.com/", 0xC9D1D9),
    ("Google", "https://www.google.com/", 0x4285F4),
    ("Reddit", "https://www.reddit.com/", 0xFF4500),
    ("X / Twitter", "https://x.com/", 0xE2E8F0),
    ("TikTok", "https://www.tiktok.com/", 0x25F4EE),
    ("Instagram", "https://www.instagram.com/", 0xE1306C),
    ("Netflix", "https://www.netflix.com/", 0xE50914),
    ("Prime Video", "https://www.primevideo.com/", 0x00A8E1),
    ("Spotify", "https://open.spotify.com/", 0x1DB954),
    ("Discord", "https://discord.com/app", 0x5865F2),
    ("WhatsApp Web", "https://web.whatsapp.com/", 0x25D366),
    ("Gmail", "https://mail.google.com/", 0xEA4335),
    ("Wikipedia", "https://es.wikipedia.org/", 0xCBD5E1),
    ("Stack Overflow", "https://stackoverflow.com/", 0xF48024),
    ("MDN Web Docs", "https://developer.mozilla.org/", 0x34D399),
    ("Rust Language", "https://www.rust-lang.org/", 0xFBBF24),
    ("GPUI", "https://www.gpui.rs/", 0x8B7CFF),
    ("CEF", "https://bitbucket.org/chromiumembedded/cef", 0x22D3EE),
    ("ChatGPT", "https://chatgpt.com/", 0x10A37F),
    ("Claude", "https://claude.ai/", 0xD97757),
    ("Gemini", "https://gemini.google.com/", 0x60A5FA),
    ("Perplexity", "https://www.perplexity.ai/", 0x22B8CF),
    ("Amazon", "https://www.amazon.es/", 0xFF9900),
    ("Notion", "https://www.notion.so/", 0xE5E7EB),
    ("Linear", "https://linear.app/", 0x8B7CFF),
    ("Figma", "https://www.figma.com/", 0xA259FF),
];

#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct PopupPlan {
    pub(crate) visible: bool,
    pub(crate) sx: i32,
    pub(crate) sy: i32,
    pub(crate) phys_w: i32,
    pub(crate) phys_h: i32,
    pub(crate) logical_w: f32,
    pub(crate) logical_h: f32,
    pub(crate) scale: f32,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct AllPopupPlans {
    pub(crate) sug: PopupPlan,
    pub(crate) med: PopupPlan,
    pub(crate) prev: PopupPlan,
    pub(crate) set: PopupPlan,
    pub(crate) bm: PopupPlan,
    pub(crate) ram: PopupPlan,
    pub(crate) ws: PopupPlan,
    pub(crate) tr: PopupPlan,
    pub(crate) ctx: PopupPlan,
    pub(crate) dl: PopupPlan,
    pub(crate) ext: PopupPlan,
    pub(crate) dock: PopupPlan,
    pub(crate) dock_edge: PopupPlan,
    pub(crate) sph: PopupPlan,
    pub(crate) tip: PopupPlan,
    pub(crate) toast: PopupPlan,
    pub(crate) cmd: PopupPlan,
    pub(crate) find: PopupPlan,
    pub(crate) site_info: PopupPlan,
}

#[derive(Clone, Copy)]
pub(crate) enum PopupKind {
    Sug,
    Med,
    Prev,
    Set,
    Bm,
    Ram,
    Ws,
    Tr,
    Ctx,
    Dl,
    Ext,
    Dock,
    DockEdge,
    Sph,
    Tip,
    Toast,
    Cmd,
    Find,
    SiteInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SessionSnapshot {
    pub(crate) name: String,
    pub(crate) created_at: String,
    pub(crate) tabs: Vec<(String, String, bool)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ToastSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) enum ToastAction {
    RestartNow,
    EnableGpuAndRestart,
    ReloadTab(TabId),
    UndoCloseTab,
    OpenPath(String),
    OpenUpdates,
}

impl ToastAction {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::RestartNow => "Reiniciar ahora",
            Self::EnableGpuAndRestart => "Reactivar GPU y reiniciar",
            Self::ReloadTab(_) => "Recargar pestaña",
            Self::UndoCloseTab => "Deshacer",
            Self::OpenPath(_) => "Abrir archivo",
            Self::OpenUpdates => "Ver actualización",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ToastItem {
    pub(crate) id: u64,
    pub(crate) severity: ToastSeverity,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) action: Option<ToastAction>,
    pub(crate) expires_at: Option<Instant>,
    pub(crate) ttl_secs: f32,
}

pub(crate) struct TooltipState {
    pub(crate) text: String,
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) since: Instant,
}

pub(crate) struct PopupSlot {
    pub(crate) handle: Option<AnyWindowHandle>,
    pub(crate) hwnd: Option<NativeParentHandle>,
    pub(crate) opening: bool,
    pub(crate) visible: bool,
    pub(crate) last_plan: PopupPlan,
}

impl PopupSlot {
    pub(crate) fn new() -> Self {
        Self {
            handle: None,
            hwnd: None,
            opening: false,
            visible: false,
            last_plan: PopupPlan::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct DockApp {
    pub(crate) label: String,
    pub(crate) url: String,
    pub(crate) color: u32,
}

pub(crate) fn default_dock_apps() -> Vec<DockApp> {
    vec![
        DockApp {
            label: "Instagram".to_string(),
            url: "https://www.instagram.com/".to_string(),
            color: 0xE1306C,
        },
        DockApp {
            label: "WhatsApp".to_string(),
            url: "https://web.whatsapp.com/".to_string(),
            color: 0x25D366,
        },
        DockApp {
            label: "Twitch".to_string(),
            url: "https://www.twitch.tv/".to_string(),
            color: 0x9146FF,
        },
        DockApp {
            label: "YouTube".to_string(),
            url: "https://www.youtube.com/".to_string(),
            color: 0xFF4E45,
        },
        DockApp {
            label: "X".to_string(),
            url: "https://x.com/".to_string(),
            color: 0xE2E8F0,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SavedHistoryItem {
    pub(crate) url: String,
    pub(crate) title: String,
    #[serde(default)]
    pub(crate) visited_at: u64,
}

pub(crate) fn now_unix_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Serialize, Deserialize)]
pub(crate) struct SavedSession {
    pub(crate) state: BrowserState,
    pub(crate) auto_sleep_enabled: bool,
    pub(crate) max_live_bg_tabs: usize,
    pub(crate) bookmarks_open: bool,
    pub(crate) show_ram_pill: bool,
    pub(crate) translate_lang: String,
    #[serde(default)]
    pub(crate) auto_translate_domains: HashMap<String, String>,
    #[serde(default)]
    pub(crate) split_tab: Option<TabId>,
    #[serde(default = "default_true")]
    pub(crate) shield_enabled: bool,
    #[serde(default)]
    pub(crate) https_only_enabled: bool,
    #[serde(default = "default_disabled_exts")]
    pub(crate) disabled_extensions: Vec<String>,
    #[serde(default)]
    pub(crate) downloads: Vec<DownloadInfo>,
    #[serde(default)]
    pub(crate) downloads_dir: String,
    #[serde(default = "default_sync_url")]
    pub(crate) sync_server_url: String,
    #[serde(default)]
    pub(crate) sync_email: String,
    #[serde(default)]
    pub(crate) sync_token: String,
    #[serde(default)]
    pub(crate) sync_revision: i64,
    #[serde(default = "default_true")]
    pub(crate) dock_enabled: bool,
    #[serde(default = "default_dock_apps")]
    pub(crate) dock_apps: Vec<DockApp>,
    #[serde(default)]
    pub(crate) search_engine: SearchEngine,
    #[serde(default)]
    pub(crate) compact_mode: bool,
    #[serde(default = "default_essentials")]
    pub(crate) essentials: Vec<DockApp>,
    #[serde(default)]
    pub(crate) history: Vec<SavedHistoryItem>,
    #[serde(default)]
    pub(crate) onboarding_version: u32,
    #[serde(default)]
    pub(crate) theme_preset: ThemePreset,
    #[serde(default = "default_side_panel_w")]
    pub(crate) side_panel_width: f32,
    #[serde(default = "default_true")]
    pub(crate) side_panel_sleep_on_close: bool,
    #[serde(default)]
    pub(crate) zoom_by_domain: HashMap<String, f64>,
    #[serde(default)]
    pub(crate) auto_sleep_other_workspace: bool,
}

fn default_side_panel_w() -> f32 {
    SIDE_PANEL_WIDTH
}

fn default_true() -> bool {
    true
}

fn default_disabled_exts() -> Vec<String> {
    vec!["clean-focus".to_string()]
}

pub(crate) fn default_sync_url() -> String {
    "https://n.zynkapp.es".to_string()
}

pub(crate) fn default_essentials() -> Vec<DockApp> {
    vec![
        DockApp {
            label: "GitHub".to_string(),
            url: "https://github.com/".to_string(),
            color: 0xC9D1D9,
        },
        DockApp {
            label: "YouTube".to_string(),
            url: "https://www.youtube.com/".to_string(),
            color: 0xFF4E45,
        },
        DockApp {
            label: "Gmail".to_string(),
            url: "https://mail.google.com/".to_string(),
            color: 0xEA4335,
        },
        DockApp {
            label: "ChatGPT".to_string(),
            url: "https://chatgpt.com/".to_string(),
            color: 0x10A37F,
        },
    ]
}

pub(crate) const KNOWN_TRANSLATE_CODES: &[&str] = &["es", "en", "fr", "de", "pt", "it"];

pub(crate) fn session_file_path() -> PathBuf {
    resolve_profile_dir().join("session.json")
}

pub(crate) fn load_saved_session() -> Option<SavedSession> {
    let raw = std::fs::read_to_string(session_file_path()).ok()?;
    let mut sess: SavedSession = serde_json::from_str(&raw).ok()?;
    for tab in &mut sess.state.tabs {
        if tab.status == TabStatus::Loading {
            tab.status = TabStatus::Idle;
        }
        tab.is_playing_audio = false;
        tab.media = Default::default();
    }
    Some(sess)
}

pub(crate) fn write_saved_session(sess: &SavedSession) {
    let path = session_file_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(sess) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}
