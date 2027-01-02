//! Core domain types and state transitions for ZynkN.

pub mod qr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WorkspaceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TabGroupId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TabId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GroupColor {
    Iris,
    Cyan,
    Emerald,
    Amber,
    Rose,
    Slate,
}

impl GroupColor {
    pub fn hex(self) -> u32 {
        match self {
            Self::Iris => 0x8B7CFF,
            Self::Cyan => 0x22D3EE,
            Self::Emerald => 0x34D399,
            Self::Amber => 0xFBBF24,
            Self::Rose => 0xE06C75,
            Self::Slate => 0x94A3B8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TabStatus {
    Idle,
    Loading,
    Sleeping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SleepPolicy {
    pub sleep_on_group_collapse: bool,
    pub idle_timeout_secs: u64,
}

impl Default for SleepPolicy {
    fn default() -> Self {
        Self {
            sleep_on_group_collapse: true,
            idle_timeout_secs: 600,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DohProvider {
    #[default]
    Auto,
    Cloudflare,
    CloudflareSecurity,
    Quad9,
    AdGuard,
}

impl DohProvider {
    pub const ALL: &[Self] = &[
        Self::Auto,
        Self::Cloudflare,
        Self::CloudflareSecurity,
        Self::Quad9,
        Self::AdGuard,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automático (Sistema)",
            Self::Cloudflare => "Cloudflare (1.1.1.1)",
            Self::CloudflareSecurity => "Cloudflare Seguridad (1.1.1.2)",
            Self::Quad9 => "Quad9 (Seguridad)",
            Self::AdGuard => "AdGuard DNS (Anti-ads)",
        }
    }

    pub fn template(self) -> Option<&'static str> {
        match self {
            Self::Auto => None,
            Self::Cloudflare => Some("https://cloudflare-dns.com/dns-query"),
            Self::CloudflareSecurity => Some("https://security.cloudflare-dns.com/dns-query"),
            Self::Quad9 => Some("https://dns.quad9.net/dns-query"),
            Self::AdGuard => Some("https://dns.adguard-dns.com/dns-query"),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    #[default]
    MidnightCosmic,
    ObsidianOled,
    NordAurora,
    CatppuccinMocha,
    SolarizedDaylight,
    CyberViolet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemePalette {
    pub bg_root: u32,
    pub bg_tab_strip: u32,
    pub bg_address_bar: u32,
    pub bg_bookmarks: u32,
    pub bg_panel: u32,
    pub bg_pill: u32,
    pub bg_pill_hover: u32,
    pub border_subtle: u32,
    pub border_strong: u32,
    pub text_primary: u32,
    pub text_muted: u32,
    pub text_dim: u32,
    pub is_light: bool,
}

impl ThemePreset {
    pub const ALL: &[Self] = &[
        Self::MidnightCosmic,
        Self::ObsidianOled,
        Self::NordAurora,
        Self::CatppuccinMocha,
        Self::SolarizedDaylight,
        Self::CyberViolet,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MidnightCosmic => "Midnight Cosmic",
            Self::ObsidianOled => "Obsidian OLED",
            Self::NordAurora => "Nord Aurora",
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::SolarizedDaylight => "Daylight (Claro)",
            Self::CyberViolet => "Cyber Violet",
        }
    }

    pub fn palette(self) -> ThemePalette {
        match self {
            Self::MidnightCosmic => ThemePalette {
                bg_root: 0x0E0F12,
                bg_tab_strip: 0x111215,
                bg_address_bar: 0x1B1C20,
                bg_bookmarks: 0x17181C,
                bg_panel: 0x16181D,
                bg_pill: 0x23252B,
                bg_pill_hover: 0x2E313A,
                border_subtle: 0x262830,
                border_strong: 0x353844,
                text_primary: 0xF3F4F6,
                text_muted: 0x9CA3AF,
                text_dim: 0x6B7280,
                is_light: false,
            },
            Self::ObsidianOled => ThemePalette {
                bg_root: 0x000000,
                bg_tab_strip: 0x040406,
                bg_address_bar: 0x0B0C0F,
                bg_bookmarks: 0x07080A,
                bg_panel: 0x0A0B0E,
                bg_pill: 0x17191F,
                bg_pill_hover: 0x242730,
                border_subtle: 0x1D2028,
                border_strong: 0x2F3340,
                text_primary: 0xF9FAFB,
                text_muted: 0xA1A7B3,
                text_dim: 0x686F7E,
                is_light: false,
            },
            Self::NordAurora => ThemePalette {
                bg_root: 0x242933,
                bg_tab_strip: 0x2E3440,
                bg_address_bar: 0x343B48,
                bg_bookmarks: 0x2B313C,
                bg_panel: 0x2E3440,
                bg_pill: 0x3B4252,
                bg_pill_hover: 0x434C5E,
                border_subtle: 0x3E4656,
                border_strong: 0x4C566A,
                text_primary: 0xECEFF4,
                text_muted: 0xBCC5D6,
                text_dim: 0x8894A8,
                is_light: false,
            },
            Self::CatppuccinMocha => ThemePalette {
                bg_root: 0x11111B,
                bg_tab_strip: 0x181825,
                bg_address_bar: 0x1E1E2E,
                bg_bookmarks: 0x1B1B29,
                bg_panel: 0x1E1E2E,
                bg_pill: 0x313244,
                bg_pill_hover: 0x45475A,
                border_subtle: 0x2E2F42,
                border_strong: 0x45475A,
                text_primary: 0xCDD6F4,
                text_muted: 0xA6ADC8,
                text_dim: 0x7F849C,
                is_light: false,
            },
            Self::SolarizedDaylight => ThemePalette {
                bg_root: 0xF3F4F6,
                bg_tab_strip: 0xE5E7EB,
                bg_address_bar: 0xFFFFFF,
                bg_bookmarks: 0xEEF0F4,
                bg_panel: 0xFFFFFF,
                bg_pill: 0xE5E7EB,
                bg_pill_hover: 0xD1D5DB,
                border_subtle: 0xD1D5DB,
                border_strong: 0x9CA3AF,
                text_primary: 0x111827,
                text_muted: 0x4B5563,
                text_dim: 0x6B7280,
                is_light: true,
            },
            Self::CyberViolet => ThemePalette {
                bg_root: 0x0C0716,
                bg_tab_strip: 0x120B21,
                bg_address_bar: 0x1A102E,
                bg_bookmarks: 0x150D26,
                bg_panel: 0x160E28,
                bg_pill: 0x261A42,
                bg_pill_hover: 0x342459,
                border_subtle: 0x2E1F4F,
                border_strong: 0x4A327A,
                text_primary: 0xF5F3FF,
                text_muted: 0xC4B5FD,
                text_dim: 0x8B7BB8,
                is_light: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PageThemeMode {
    #[default]
    Auto,
    Dark,
    Light,
}

impl PageThemeMode {
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Dark,
            Self::Dark => Self::Light,
            Self::Light => Self::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Dark => "Oscuro",
            Self::Light => "Claro",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tab {
    pub id: TabId,
    pub workspace_id: WorkspaceId,
    pub group_id: Option<TabGroupId>,
    pub title: String,
    pub url: String,
    pub status: TabStatus,
    pub pinned: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_playing_audio: bool,
    pub is_muted: bool,
    pub volume: f32,
    pub media: MediaInfo,
    pub theme_mode: PageThemeMode,
    pub estimated_ram_mb: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TabGroup {
    pub id: TabGroupId,
    pub workspace_id: WorkspaceId,
    pub name: String,
    pub color: GroupColor,
    pub collapsed: bool,
    pub sleep_policy: SleepPolicy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
    pub accent: GroupColor,
    pub incognito: bool,
    /// Optional isolated container profile slug (e.g. `"trabajo"`, `"personal"`, `"gaming"`).
    /// Empty string uses the default shared `UserDataFolder`.
    #[serde(default)]
    pub container: String,
}

/// Sanitizes a workspace container slug to `[a-z0-9_-]{1,28}` (empty means default profile).
pub fn sanitize_container_slug(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
            if out.len() >= 28 {
                break;
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BookmarkFolderId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BookmarkId(pub u64);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookmarkFolder {
    pub id: BookmarkFolderId,
    pub name: String,
    pub color: GroupColor,
    pub expanded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bookmark {
    pub id: BookmarkId,
    pub folder_id: Option<BookmarkFolderId>,
    pub label: String,
    pub url: String,
    pub color: GroupColor,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MediaInfo {
    pub playing: bool,
    pub paused: bool,
    pub is_live: bool,
    pub current_secs: f64,
    pub duration_secs: f64,
    pub has_media: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct PerfSnapshot {
    pub startup_ms: u64,
    pub ui_process_ram_mb: f64,
    pub total_process_tree_ram_mb: f64,
    pub process_count: usize,
    pub saved_by_sleep_mb: u32,
    pub blocked_requests: u64,
}

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("tab {0:?} not found")]
    TabNotFound(TabId),
    #[error("group {0:?} not found")]
    GroupNotFound(TabGroupId),
    #[error("workspace {0:?} not found")]
    WorkspaceNotFound(WorkspaceId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SearchEngine {
    Google,
    #[default]
    DuckDuckGo,
    Brave,
    Bing,
    Startpage,
    Perplexity,
}

impl SearchEngine {
    pub const ALL: &[Self] = &[
        Self::DuckDuckGo,
        Self::Google,
        Self::Brave,
        Self::Bing,
        Self::Startpage,
        Self::Perplexity,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Brave => "Brave",
            Self::Bing => "Bing",
            Self::Startpage => "Startpage",
            Self::Perplexity => "Perplexity",
        }
    }

    pub fn home_url(self) -> &'static str {
        match self {
            Self::Google => "https://www.google.com",
            Self::DuckDuckGo => "https://duckduckgo.com",
            Self::Brave => "https://search.brave.com",
            Self::Bing => "https://www.bing.com",
            Self::Startpage => "https://www.startpage.com",
            Self::Perplexity => "https://www.perplexity.ai",
        }
    }

    pub fn search_prefix(self) -> &'static str {
        match self {
            Self::Google => "https://www.google.com/search?q=",
            Self::DuckDuckGo => "https://duckduckgo.com/?q=",
            Self::Brave => "https://search.brave.com/search?q=",
            Self::Bing => "https://www.bing.com/search?q=",
            Self::Startpage => "https://www.startpage.com/sp/search?query=",
            Self::Perplexity => "https://www.perplexity.ai/search?q=",
        }
    }

    pub fn search_url(self, encoded_query: &str) -> String {
        format!("{}{}", self.search_prefix(), encoded_query)
    }
}

/// Normalizes user input from the omnibox into a navigable URL using DuckDuckGo.
pub fn normalize_omnibox_input(raw: &str) -> String {
    normalize_omnibox_input_with_engine(raw, SearchEngine::DuckDuckGo)
}

/// Rejects dangerous executable/script URI schemes (`javascript:`, `vbscript:`, `blob:`).
pub fn is_safe_navigation_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    !(lower.starts_with("javascript:")
        || lower.starts_with("vbscript:")
        || lower.starts_with("blob:"))
}

/// Validates a Chromium `--proxy-server` value strictly to prevent CLI argument injection.
pub fn validate_proxy_url(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() || s.len() > 256 {
        return None;
    }
    if s.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | ';' | '`'))
        || s.starts_with('-')
    {
        return None;
    }
    let (scheme, rest) = s.split_once("://")?;
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https" | "socks4" | "socks5") {
        return None;
    }
    if rest.is_empty() || rest.contains('/') || rest.contains('@') {
        return None;
    }
    let host_ok = rest.chars().all(|c| {
        c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '[' | ']')
    });
    host_ok.then(|| s.to_string())
}

/// Requires `https://` for remote sync/AI endpoints; allows `http://` only for loopback hosts.
pub fn validate_https_or_local_url(raw: &str) -> Result<String, String> {
    let s = raw.trim().trim_end_matches('/');
    if s.is_empty() {
        return Err("La URL no puede estar vacía.".to_string());
    }
    if s.starts_with("https://") {
        return Ok(s.to_string());
    }
    if let Some(rest) = s.strip_prefix("http://") {
        let host = rest.split('/').next().unwrap_or("");
        let h = if host.starts_with('[') {
            host.split(']').next().unwrap_or("").trim_start_matches('[')
        } else {
            host.split(':').next().unwrap_or(host)
        }
        .to_ascii_lowercase();
        if h == "localhost" || h == "127.0.0.1" || h == "::1" {
            return Ok(s.to_string());
        }
        return Err("Por seguridad, los servidores remotos deben usar https:// (http:// solo en localhost).".to_string());
    }
    Err("La URL debe comenzar por https:// (o http://localhost).".to_string())
}

/// Validates a strict `MAJOR.MINOR.PATCH` version string to prevent updater path traversal.
pub fn is_valid_semver(version: &str) -> bool {
    let v = version.trim().strip_prefix('v').unwrap_or(version.trim());
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Validates that an update download URL belongs strictly to ZynkN's official HTTPS hosts.
pub fn is_allowed_update_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("https://github.com/yeosinn/zynkn/releases/")
        || lower.starts_with("https://n.zynkapp.es/")
}

/// Validates a 64-character hexadecimal SHA-256 digest.
pub fn is_valid_sha256_hex(hex: &str) -> bool {
    let h = hex.trim();
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Normalizes user input from the omnibox using the selected `SearchEngine`.
pub fn normalize_omnibox_input_with_engine(raw: &str, engine: SearchEngine) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return engine.home_url().to_string();
    }
    if !is_safe_navigation_url(trimmed) {
        return engine.home_url().to_string();
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("about:")
        || trimmed.starts_with("data:")
        || trimmed.starts_with("file://")
    {
        return trimmed.to_string();
    }
    let looks_like_url = !trimmed.contains(' ')
        && (trimmed.contains('.') || trimmed.starts_with("localhost"));
    if looks_like_url {
        let scheme = if trimmed.starts_with("localhost") || trimmed.starts_with("127.0.0.1") {
            "http://"
        } else {
            "https://"
        };
        format!("{scheme}{trimmed}")
    } else {
        let query = trimmed
            .bytes()
            .flat_map(|b| match b {
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    vec![b as char]
                }
                b' ' => vec!['+'],
                _ => format!("%{b:02X}").chars().collect(),
            })
            .collect::<String>();
        engine.search_url(&query)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserState {
    next_id: u64,
    pub workspaces: Vec<Workspace>,
    pub groups: Vec<TabGroup>,
    pub tabs: Vec<Tab>,
    pub bookmark_folders: Vec<BookmarkFolder>,
    pub bookmarks: Vec<Bookmark>,
    pub active_workspace: WorkspaceId,
    pub active_tab: Option<TabId>,
    #[serde(skip)]
    pub perf: PerfSnapshot,
}

impl BrowserState {
    pub fn new_demo() -> Self {
        let mut state = Self {
            next_id: 1,
            workspaces: Vec::new(),
            groups: Vec::new(),
            tabs: Vec::new(),
            bookmark_folders: Vec::new(),
            bookmarks: Vec::new(),
            active_workspace: WorkspaceId(0),
            active_tab: None,
            perf: PerfSnapshot::default(),
        };

        let f_dev = state.create_bookmark_folder("Dev", GroupColor::Iris);
        let f_media = state.create_bookmark_folder("Streaming", GroupColor::Rose);

        state.add_bookmark(None, "Rust", "https://www.rust-lang.org/", GroupColor::Amber);
        state.add_bookmark(None, "GitHub", "https://github.com/", GroupColor::Slate);
        state.add_bookmark(Some(f_dev), "GPUI", "https://www.gpui.rs/", GroupColor::Iris);
        state.add_bookmark(
            Some(f_dev),
            "CEF",
            "https://bitbucket.org/chromiumembedded/cef",
            GroupColor::Cyan,
        );
        state.add_bookmark(
            Some(f_dev),
            "MDN",
            "https://developer.mozilla.org/",
            GroupColor::Emerald,
        );
        state.add_bookmark(
            Some(f_media),
            "YouTube",
            "https://www.youtube.com/",
            GroupColor::Rose,
        );
        state.add_bookmark(
            Some(f_media),
            "Twitch",
            "https://www.twitch.tv/",
            GroupColor::Iris,
        );

        let dev = state.create_workspace("Dev", GroupColor::Rose, false);
        let research = state.create_workspace("Investigación", GroupColor::Cyan, false);
        state.active_workspace = dev;

        let g_core = state.create_group(dev, "ZynkN", GroupColor::Rose);
        let _g_ai = state.create_group(research, "IA & Docs", GroupColor::Cyan);

        let first = state.create_tab(
            dev,
            Some(g_core),
            "Rust Language",
            "https://www.rust-lang.org/",
        );
        state.create_tab(dev, Some(g_core), "GitHub", "https://github.com/");
        state.create_tab(dev, Some(g_core), "GPUI", "https://www.gpui.rs/");
        state.create_tab(
            dev,
            None,
            "CEF Repo",
            "https://bitbucket.org/chromiumembedded/cef",
        );
        state.create_tab(
            research,
            Some(_g_ai),
            "MDN Web Docs",
            "https://developer.mozilla.org/",
        );

        state.active_tab = Some(first);
        state
    }

    pub fn create_bookmark_folder(&mut self, name: &str, color: GroupColor) -> BookmarkFolderId {
        let id = BookmarkFolderId(self.alloc_id());
        self.bookmark_folders.push(BookmarkFolder {
            id,
            name: name.to_string(),
            color,
            expanded: true,
        });
        id
    }

    pub fn toggle_bookmark_folder(&mut self, id: BookmarkFolderId) {
        if let Some(f) = self.bookmark_folders.iter_mut().find(|f| f.id == id) {
            f.expanded = !f.expanded;
        }
    }

    pub fn delete_bookmark_folder(&mut self, id: BookmarkFolderId) {
        self.bookmark_folders.retain(|f| f.id != id);
        for bm in &mut self.bookmarks {
            if bm.folder_id == Some(id) {
                bm.folder_id = None;
            }
        }
    }

    pub fn add_bookmark(
        &mut self,
        folder_id: Option<BookmarkFolderId>,
        label: &str,
        url: &str,
        color: GroupColor,
    ) -> BookmarkId {
        let id = BookmarkId(self.alloc_id());
        self.bookmarks.push(Bookmark {
            id,
            folder_id,
            label: label.to_string(),
            url: url.to_string(),
            color,
        });
        id
    }

    pub fn delete_bookmark(&mut self, id: BookmarkId) {
        self.bookmarks.retain(|b| b.id != id);
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn create_workspace(&mut self, name: &str, accent: GroupColor, incognito: bool) -> WorkspaceId {
        let id = WorkspaceId(self.alloc_id());
        self.workspaces.push(Workspace {
            id,
            name: name.to_string(),
            accent,
            incognito,
            container: String::new(),
        });
        id
    }

    pub fn set_workspace_container(&mut self, id: WorkspaceId, container: &str) {
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == id) {
            ws.container = sanitize_container_slug(container);
        }
    }

    pub fn create_group(&mut self, workspace_id: WorkspaceId, name: &str, color: GroupColor) -> TabGroupId {
        let id = TabGroupId(self.alloc_id());
        self.groups.push(TabGroup {
            id,
            workspace_id,
            name: name.to_string(),
            color,
            collapsed: false,
            sleep_policy: SleepPolicy::default(),
        });
        id
    }

    pub fn create_tab(
        &mut self,
        workspace_id: WorkspaceId,
        group_id: Option<TabGroupId>,
        title: &str,
        url: &str,
    ) -> TabId {
        let id = TabId(self.alloc_id());
        self.tabs.push(Tab {
            id,
            workspace_id,
            group_id,
            title: title.to_string(),
            url: url.to_string(),
            status: TabStatus::Idle,
            pinned: false,
            can_go_back: false,
            can_go_forward: false,
            is_playing_audio: false,
            is_muted: false,
            volume: 1.0,
            media: MediaInfo::default(),
            theme_mode: PageThemeMode::Auto,
            estimated_ram_mb: 0,
        });
        id
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        let id = self.active_tab?;
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        let id = self.active_tab?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn select_tab(&mut self, id: TabId) -> Result<(), CoreError> {
        let tab = self
            .tabs
            .iter_mut()
            .find(|t| t.id == id)
            .ok_or(CoreError::TabNotFound(id))?;
        let ws = tab.workspace_id;
        if tab.status == TabStatus::Sleeping {
            tab.status = TabStatus::Idle;
        }
        self.active_workspace = ws;
        self.active_tab = Some(id);
        Ok(())
    }

    pub fn toggle_group_collapsed(&mut self, group_id: TabGroupId) -> Result<bool, CoreError> {
        let (collapsed, sleep_on_collapse) = {
            let group = self
                .groups
                .iter_mut()
                .find(|g| g.id == group_id)
                .ok_or(CoreError::GroupNotFound(group_id))?;
            group.collapsed = !group.collapsed;
            (group.collapsed, group.sleep_policy.sleep_on_group_collapse)
        };

        if collapsed && sleep_on_collapse {
            let active = self.active_tab;
            for tab in &mut self.tabs {
                if tab.group_id == Some(group_id) && Some(tab.id) != active {
                    tab.status = TabStatus::Sleeping;
                }
            }
        }
        Ok(collapsed)
    }

    pub fn switch_workspace(&mut self, workspace_id: WorkspaceId) -> Result<(), CoreError> {
        if !self.workspaces.iter().any(|w| w.id == workspace_id) {
            return Err(CoreError::WorkspaceNotFound(workspace_id));
        }
        self.active_workspace = workspace_id;
        self.active_tab = self
            .tabs
            .iter()
            .find(|t| t.workspace_id == workspace_id)
            .map(|t| t.id);
        Ok(())
    }

    pub fn delete_workspace(&mut self, workspace_id: WorkspaceId) -> Result<Vec<TabId>, CoreError> {
        if self.workspaces.len() <= 1 {
            return Ok(Vec::new());
        }
        let Some(idx) = self.workspaces.iter().position(|w| w.id == workspace_id) else {
            return Err(CoreError::WorkspaceNotFound(workspace_id));
        };
        self.workspaces.remove(idx);
        let removed_tabs: Vec<TabId> = self
            .tabs
            .iter()
            .filter(|t| t.workspace_id == workspace_id)
            .map(|t| t.id)
            .collect();
        self.tabs.retain(|t| t.workspace_id != workspace_id);
        self.groups.retain(|g| g.workspace_id != workspace_id);
        if self.active_workspace == workspace_id {
            let next_ws = self.workspaces[idx.min(self.workspaces.len() - 1)].id;
            self.active_workspace = next_ws;
            self.active_tab = self
                .tabs
                .iter()
                .find(|t| t.workspace_id == next_ws)
                .map(|t| t.id);
        }
        Ok(removed_tabs)
    }

    pub fn workspace_groups(&self, workspace_id: WorkspaceId) -> Vec<&TabGroup> {
        self.groups
            .iter()
            .filter(|g| g.workspace_id == workspace_id)
            .collect()
    }

    pub fn group_tabs(&self, group_id: TabGroupId) -> Vec<&Tab> {
        self.tabs
            .iter()
            .filter(|t| t.group_id == Some(group_id))
            .collect()
    }

    pub fn ungrouped_tabs(&self, workspace_id: WorkspaceId) -> Vec<&Tab> {
        self.tabs
            .iter()
            .filter(|t| t.workspace_id == workspace_id && t.group_id.is_none())
            .collect()
    }

    pub fn close_tab(&mut self, id: TabId) -> Result<(), CoreError> {
        let idx = self
            .tabs
            .iter()
            .position(|t| t.id == id)
            .ok_or(CoreError::TabNotFound(id))?;
        let removed_ws = self.tabs.remove(idx).workspace_id;
        if self.active_tab == Some(id) {
            self.active_tab = self
                .tabs
                .iter()
                .find(|t| t.workspace_id == removed_ws)
                .map(|t| t.id);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omnibox_normalizes_urls_and_queries() {
        assert_eq!(normalize_omnibox_input("rust-lang.org"), "https://rust-lang.org");
        assert_eq!(normalize_omnibox_input("http://example.com"), "http://example.com");
        assert_eq!(normalize_omnibox_input("localhost:3000"), "http://localhost:3000");
        assert_eq!(
            normalize_omnibox_input("gpui cef rust"),
            "https://duckduckgo.com/?q=gpui+cef+rust"
        );
    }

    #[test]
    fn collapse_group_sleeps_inactive_tabs() {
        let mut state = BrowserState::new_demo();
        let active = state.active_tab.unwrap();
        let group_id = state.active_tab().unwrap().group_id.unwrap();
        let collapsed = state.toggle_group_collapsed(group_id).unwrap();
        assert!(collapsed);
        for tab in state.group_tabs(group_id) {
            if tab.id == active {
                assert_ne!(tab.status, TabStatus::Sleeping);
            } else {
                assert_eq!(tab.status, TabStatus::Sleeping);
            }
        }
    }

    #[test]
    fn delete_workspace_removes_tabs_and_preserves_last() {
        let mut state = BrowserState::new_demo();
        assert_eq!(state.workspaces.len(), 2);
        let ws1 = state.workspaces[0].id;
        let ws2 = state.workspaces[1].id;
        let removed = state.delete_workspace(ws1).unwrap();
        assert!(!removed.is_empty());
        assert_eq!(state.workspaces.len(), 1);
        assert_eq!(state.active_workspace, ws2);
        let none = state.delete_workspace(ws2).unwrap();
        assert!(none.is_empty());
        assert_eq!(state.workspaces.len(), 1);
    }

    #[test]
    fn theme_presets_and_doh_templates_valid() {
        assert_eq!(ThemePreset::ALL.len(), 6);
        assert!(ThemePreset::SolarizedDaylight.palette().is_light);
        assert!(!ThemePreset::ObsidianOled.palette().is_light);
        assert!(DohProvider::Auto.template().is_none());
        assert!(DohProvider::Cloudflare.template().unwrap().starts_with("https://"));
        assert!(DohProvider::CloudflareSecurity.template().unwrap().contains("security.cloudflare-dns.com"));
        assert!(!is_safe_navigation_url("javascript:alert(1)"));
        assert!(!is_safe_navigation_url("vbscript:msgbox(1)"));
        assert!(is_safe_navigation_url("https://github.com/yeosinn/zynkn"));
        assert!(validate_proxy_url("socks5://127.0.0.1:9050").is_some());
        assert!(validate_proxy_url("http://127.0.0.1:8080 --no-sandbox").is_none());
        assert!(validate_proxy_url("--disable-web-security").is_none());
        assert!(validate_https_or_local_url("https://n.zynkapp.es").is_ok());
        assert!(validate_https_or_local_url("http://127.0.0.1:11434").is_ok());
        assert!(validate_https_or_local_url("http://evil.example").is_err());
        assert!(is_valid_semver("0.6.4"));
        assert!(!is_valid_semver("..\\evil"));
        assert!(is_allowed_update_url("https://github.com/yeosinn/zynkn/releases/latest/download/ZynkN-Setup-v0.6.4-win64.exe"));
        assert!(!is_allowed_update_url("https://evil.example/setup.exe"));
        assert!(is_valid_sha256_hex("d13ac90fd96b77e7d0cda4fc72a2b9b1dcb53831afc3641dc73e691682cbb727"));
        assert!(!is_valid_sha256_hex("deadbeef"));
    }
}
