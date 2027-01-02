#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! ZynkN — Native GPU shell (`GPUI`) hosting Chromium via `cef-rs`.
//! Features:
//! - Horizontal capsule tab groups with non-destructive `do_close` sleep fix
//! - Native floating `WindowKind::PopUp` overlays above Chromium (zero page reflow):
//!   Suggestions, Media Hub, Tab Hover Preview, Bookmarks, RAM Inspector, Workspaces, Settings
//! - Real side-by-side Split View (50/50 dual Chromium HWNDs with swap & close)
//! - Exact pixel-aligned tab hover previews via `on_children_prepainted`
//! - Custom star-Z ZynkN icon on main window, exe, taskbar, and DevTools
//! - Interactive starry Comet-style onboarding (`welcome.html`)
//! - Per-tab Dark/Light/Auto page theme & one-click page translation

mod bookmarks_popup;
mod command_palette;
mod shell_helpers;
mod shell_types;
mod detached_window;
mod flagship_views;
mod icons;
mod popups;
mod power_features;
mod settings_view;
mod site_info_popup;
mod system_view;
mod theme_rt;
mod win_dialogs;

use bookmarks_popup::{BOOKMARKS_POPUP_WIDTH, BookmarksPopup};
use shell_helpers::{char_to_byte_idx, ensure_welcome_page, error_log_path, extract_domain, favicon_element, format_onboarding_url, format_welcome_url, is_onboarding_url, is_welcome_url, load_cached_favicons, resolve_profile_dir, svg_icon_btn, window_control_btn, word_bounds_around};
use shell_types::{AllPopupPlans, DockApp, KNOWN_SITES, KNOWN_TRANSLATE_CODES, PopupKind, PopupPlan, PopupSlot, SavedHistoryItem, SavedSession, SessionSnapshot, SuggestionAction, SuggestionItem, ToastAction, ToastItem, ToastSeverity, TooltipState, default_dock_apps, default_essentials, default_sync_url, load_saved_session, write_saved_session};
use site_info_popup::{SITE_INFO_POPUP_WIDTH, SiteInfoPopup, site_info_popup_height};

use command_palette::{
    CMD_PALETTE_HEIGHT, CMD_PALETTE_WIDTH, CommandPalettePopup, FIND_POPUP_HEIGHT,
    FIND_POPUP_WIDTH, FindPopup, PaletteAction,
};
use detached_window::DetachedBrowserWindow;

use gpui::{
    AnyWindowHandle, App, Bounds, ClipboardItem, Context, FocusHandle, FontWeight, Image,
    ImageFormat, ImageSource, KeyDownEvent, MouseButton, MouseMoveEvent, ObjectFit, SharedString,
    SpringConfig, SpringState, TextRun, TitlebarOptions, Window, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, div, img, point, prelude::*, px, rgb, rgba, size,
};
use popups::{
CONTEXT_MENU_WIDTH, ContextMenuPopup,
    DOCK_COLLAPSED_HEIGHT, DOCK_COLLAPSED_WIDTH, DOCK_POPUP_WIDTH, DOWNLOADS_POPUP_WIDTH,
    DockEdgePopup, DockPopup, DownloadsPopup, EXT_POPUP_HEIGHT, EXT_POPUP_WIDTH, ExtensionsPopup,
    MEDIA_CARD_HEIGHT, MEDIA_EMPTY_HEIGHT, MEDIA_PADDING, MEDIA_POPUP_WIDTH, MediaPopup,
    PREVIEW_POPUP_HEIGHT_COMPACT, PREVIEW_POPUP_HEIGHT_WITH_THUMB, PREVIEW_POPUP_WIDTH,
    RAM_POPUP_WIDTH, RamPopup, SETTINGS_POPUP_HEIGHT, SETTINGS_POPUP_WIDTH,
    SETTINGS_SUBMENU_WIDTH, SIDE_PANEL_HEADER_H,
    SIDE_PANEL_WIDTH, SUG_CHROME_PAD, SUG_ROW_HEIGHT, SettingsPopup, SidePanelHeaderPopup,
    SuggestionsPopup, TOAST_ACTION_HEIGHT, TOAST_COMPACT_HEIGHT, TOAST_GAP, TOAST_POPUP_WIDTH, TOOLTIP_HEIGHT,
    TOOLTIP_WIDTH, TRANSLATE_POPUP_HEIGHT, TRANSLATE_POPUP_WIDTH, TabPreviewPopup, ToastPopup,
    TooltipPopup, TranslatePopup, WORKSPACES_POPUP_WIDTH, WorkspacesPopup,
};
use raw_window_handle::HasWindowHandle;
use settings_view::SettingsSection;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use zynkn_ai::{AiConfig, RouteDecision, route_input};
use zynkn_core::{
    BookmarkFolderId, BookmarkId, BrowserState, GroupColor, PageThemeMode, SearchEngine, Tab,
    TabGroupId, TabId, TabStatus, ThemePalette, ThemePreset, WorkspaceId,
    normalize_omnibox_input_with_engine,
};
use zynkn_engine::BrowserEngine;
use zynkn_engine::extensions::LoadedExtension;
use zynkn_engine::metrics::sample_process_tree_memory;
use zynkn_engine::{
    ContextMenuInfo, DownloadInfo, EngineEvent, NativeParentHandle, NetworkPrivacyConfig,
    SurfaceBounds, WarpStatus, apply_window_icon_png, begin_native_window_drag, client_to_screen,
    cursor_client_pos, cursor_screen_pos, detect_cloudflare_warp, execute_subprocess_if_needed,
    focus_host_window, force_window_repaint, hide_window, is_app_foreground,
    is_cursor_outside_window, is_left_mouse_down, is_native_window_maximized,
    is_shell_foreground, is_window_minimized, place_popup_window, toggle_native_maximize,
};
use zynkn_storage::{InMemoryStore, StorageStore};

static OPEN_SHELL_WINDOWS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
const MAX_OPEN_BROWSER_WINDOWS: usize = 8;

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/zynkn-64.png");
const WELCOME_HTML: &str = include_str!("../assets/welcome.html");
const ONBOARDING_HTML: &str = include_str!("../assets/onboarding.html");
const ONBOARDING_VERSION: u32 = 4;

const TAB_STRIP_HEIGHT: f32 = 42.0;
const ADDRESS_BAR_HEIGHT: f32 = 40.0;
const BOOKMARKS_BAR_HEIGHT: f32 = 30.0;
const SPLIT_DIVIDER_PX: f32 = 4.0;
const MAX_SUGGESTIONS: usize = 7;
const MAX_LIVE_BACKGROUND_TABS: usize = 5;

const OMNIBOX_LEFT_X: f32 = 10.0 + 28.0 + 4.0 + 28.0 + 4.0 + 28.0 + 4.0 + 4.0;
const OMNIBOX_TEXT_ORIGIN_X: f32 = OMNIBOX_LEFT_X + 10.0 + 14.0 + 8.0;
const OMNIBOX_FONT_SIZE: f32 = 14.0;

pub(crate) const BG_ROOT: u32 = 0x0E0F12;
const BG_TAB_STRIP: u32 = 0x111215;
const BG_ADDRESS_BAR: u32 = 0x1B1C20;
#[allow(dead_code)]
const BG_BOOKMARKS: u32 = 0x17181C;
pub(crate) const BG_PANEL: u32 = 0x16181D;
pub(crate) const BG_PILL: u32 = 0x23252B;
pub(crate) const BG_PILL_HOVER: u32 = 0x2E313A;
pub(crate) const BORDER_SUBTLE: u32 = 0x262932;
pub(crate) const TEXT_PRIMARY: u32 = 0xECEEF2;
pub(crate) const TEXT_MUTED: u32 = 0x9097A6;
pub(crate) const TEXT_DIM: u32 = 0x646B7A;


pub(crate) struct ZynknShell {
    state: BrowserState,
    pub(crate) engine: BrowserEngine,
    store: InMemoryStore,
    ai_config: AiConfig,
    parent_handle: Option<NativeParentHandle>,
    icon_applied: bool,
    welcome_url: String,
    onboarding_url: String,
    onboarding_version: u32,
    pub(crate) app_icon_image: Arc<Image>,
    // Omnibox text + exact selection range (char indices)
    omnibox_text: String,
    omnibox_anchor: usize,
    omnibox_cursor: usize,
    omnibox_dragging: bool,
    omnibox_editing: bool,
    omnibox_focused_at: Instant,
    omnibox_focus: FocusHandle,
    pub(crate) selected_suggestion: usize,
    // Bars & floating panels
    pub(crate) bookmarks_open: bool,
    bookmarks_spring: SpringState,
    bookmarks_config: SpringConfig,
    pub(crate) bookmarks_drawer_open: bool,
    pub(crate) creating_folder: bool,
    pub(crate) new_folder_name: String,
    pub(crate) selected_bookmark_folder: Option<BookmarkFolderId>,
    // Floating popup states
    pub(crate) media_popup_open: bool,
    pub(crate) settings_popup_open: bool,
    pub(crate) settings_submenu_open: bool,
    pub(crate) ram_popup_open: bool,
    pub(crate) workspaces_popup_open: bool,
    pub(crate) translate_popup_open: bool,
    pub(crate) translation_state: HashMap<TabId, (String, usize, usize, Option<String>)>,
    pub(crate) auto_translate_domains: HashMap<String, String>,
    pub(crate) context_menu: Option<ContextMenuInfo>,
    pub(crate) tab_context_menu: Option<(TabId, f32, f32)>,
    context_menu_opened_at: Option<Instant>,
    dragging_bookmark: Option<(BookmarkId, f32, f32, String, String)>,
    drag_bm_moved: bool,
    pending_detach_bookmark: Option<(String, String, i32, i32, bool)>,
    closed_tabs_stack: Vec<(WorkspaceId, String, String)>,
    bookmark_flash_until: Option<Instant>,
    pending_detach_tab: Option<(TabId, i32, i32)>,
    last_tear_off_at: Option<Instant>,
    pub(crate) downloads_popup_open: bool,
    pub(crate) extensions_popup_open: bool,
    pub(crate) theme_preset: ThemePreset,
    pub(crate) side_panel_width: f32,
    pub(crate) side_panel_sleep_on_close: bool,
    pub(crate) zoom_by_domain: HashMap<String, f64>,
    pub(crate) network_cfg: NetworkPrivacyConfig,
    pub(crate) warp_status: WarpStatus,
    pub(crate) dock_new_label: String,
    pub(crate) dock_new_url: String,
    pub(crate) dock_form_focus: FocusHandle,
    pub(crate) dock_active_field: usize,
    pub(crate) proxy_input: String,
    pub(crate) proxy_focus: FocusHandle,
    pub(crate) is_secondary_window: bool,
    pub(crate) is_incognito_window: bool,
    pending_new_window: Option<(Option<String>, i32, i32)>,
    pending_incognito_window: bool,
    pending_mini_player: Option<(TabId, String, String)>,
    pub(crate) auto_sleep_other_workspace: bool,
    pub(crate) ram_ws_filter: Option<WorkspaceId>,
    ext_popup_active: bool,
    pub(crate) resizing_side_panel: bool,
    side_panel_spring: SpringState,
    pub(crate) downloads: Vec<DownloadInfo>,
    pub(crate) downloads_dir: String,
    pub(crate) extensions: Vec<LoadedExtension>,
    pub(crate) disabled_extensions: HashSet<String>,
    pub(crate) ext_tab: u8,
    pub(crate) ext_search: String,
    pub(crate) ext_category: String,
    pub(crate) ext_import_url: String,
    pub(crate) ext_input_focus: FocusHandle,
    pub(crate) ext_active_field: usize,
    pub(crate) ext_status_msg: Option<(String, bool)>,
    pub(crate) shield_enabled: bool,
    pub(crate) https_only_enabled: bool,
    pub(crate) blocked_requests: u64,
    pub(crate) phishing_status_msg: Option<(String, bool)>,
    pub(crate) phishing_updating: bool,
    pub(crate) settings_page: Option<SettingsSection>,
    pub(crate) sync_server_url: String,
    pub(crate) sync_email: String,
    pub(crate) sync_token: String,
    pub(crate) sync_password_input: String,
    pub(crate) sync_revision: i64,
    pub(crate) sync_active_field: usize,
    pub(crate) sync_form_focus: FocusHandle,
    pub(crate) sync_status_msg: Option<(String, bool)>,
    pub(crate) vault_entries: Vec<zynkn_engine::vault::VaultEntry>,
    pub(crate) vault_corrupt_error: Option<String>,
    pub(crate) vault_revealed_ids: HashSet<u64>,
    pub(crate) vault_site_input: String,
    pub(crate) vault_user_input: String,
    pub(crate) vault_pass_input: String,
    pub(crate) vault_active_field: usize,
    pub(crate) vault_form_focus: FocusHandle,
    pub(crate) vault_status_msg: Option<(String, bool)>,
    pub(crate) vault_master_enabled: bool,
    pub(crate) vault_unlocked: bool,
    pub(crate) vault_master_input: String,
    pub(crate) vault_auto_lock_mins: u64,
    pub(crate) vault_last_activity: Instant,
    pub(crate) vault_lock_focus: FocusHandle,
    pub(crate) pending_userscript: Option<(String, String, zynkn_engine::extensions::UserscriptMeta, bool)>,
    pub(crate) forgetful_allowlist_input: String,
    pub(crate) forgetful_allowlist_focus: FocusHandle,
    pub(crate) detected_browsers: Vec<zynkn_engine::importer::DetectedProfile>,
    pub(crate) import_want_bookmarks: bool,
    pub(crate) import_want_history: bool,
    pub(crate) import_busy: bool,
    pub(crate) import_status_msg: Option<(String, bool)>,
    pub(crate) update_status_msg: Option<(String, bool)>,
    pub(crate) available_update: Option<zynkn_engine::cloud::UpdateManifest>,
    pub(crate) update_downloading: bool,
    pub(crate) search_engine: SearchEngine,
    pub(crate) compact_mode: bool,
    compact_revealed: bool,
    compact_spring: SpringState,
    pub(crate) essentials: Vec<DockApp>,
    glance_active: bool,
    last_is_maximized: bool,
    pending_shortcut_action: Option<String>,
    last_popup_opened_at: Option<Instant>,
    any_popup_was_open: bool,
    pub(crate) dock_enabled: bool,
    pub(crate) dock_expanded: bool,
    pub(crate) dock_apps: Vec<DockApp>,
    pub(crate) side_panel_tab: Option<TabId>,
    side_panel_tabs: HashSet<TabId>,
    pub(crate) tooltip: Option<TooltipState>,
    dragging_tab: Option<(TabId, f32, f32)>,
    drag_last_x: f32,
    drag_last_y: f32,
    drag_moved: bool,
    last_scale: f32,
    app_foreground: bool,
    history_items: Vec<SavedHistoryItem>,
    pub(crate) ram_sort_desc: bool,
    pub(crate) auto_sleep_enabled: bool,
    pub(crate) max_live_bg_tabs: usize,
    pub(crate) show_ram_pill: bool,
    pub(crate) translate_lang: &'static str,
    // Split view (optional second live Chromium pane)
    split_tab: Option<TabId>,
    // Popups
    sug_popup: PopupSlot,
    med_popup: PopupSlot,
    prev_popup: PopupSlot,
    set_popup: PopupSlot,
    bm_popup: PopupSlot,
    ram_popup: PopupSlot,
    ws_popup: PopupSlot,
    tr_popup: PopupSlot,
    ctx_popup: PopupSlot,
    dl_popup: PopupSlot,
    ext_popup: PopupSlot,
    dock_popup: PopupSlot,
    dock_edge_popup: PopupSlot,
    sph_popup: PopupSlot,
    tip_popup: PopupSlot,
    toast_popup: PopupSlot,
    cmd_popup: PopupSlot,
    find_popup: PopupSlot,
    site_info_popup: PopupSlot,
    pub(crate) site_info_popup_open: bool,
    popup_plans: AllPopupPlans,
    boot_hardware_accel: bool,
    pub(crate) boot_doh_provider: zynkn_core::DohProvider,
    pub(crate) boot_proxy_url: String,
    pub(crate) boot_chrome_extensions_enabled: bool,
    pub(crate) chrome_extensions: Vec<zynkn_engine::BrowserExtInfo>,
    pub(crate) chrome_ext_status: Option<(String, bool)>,
    pub(crate) site_info_show_qr: bool,
    pub(crate) ws_editing_container: Option<WorkspaceId>,
    pub(crate) ws_container_input: String,
    pending_restart: bool,
    pub(crate) toasts: Vec<ToastItem>,
    next_toast_id: u64,
    gpu_warned_keys: HashSet<String>,
    tab_hidden_since: HashMap<TabId, Instant>,
    pub(crate) suspended_tabs: HashSet<TabId>,
    // v0.5.0 flagship features
    pub(crate) cmd_palette_open: bool,
    pub(crate) cmd_query: String,
    pub(crate) cmd_selected: usize,
    pub(crate) cmd_focus: FocusHandle,
    pub(crate) find_open: bool,
    pub(crate) find_query: String,
    pub(crate) find_case_sensitive: bool,
    pub(crate) find_active: usize,
    pub(crate) find_total: usize,
    pub(crate) find_focus: FocusHandle,
    pub(crate) eco_mode: bool,
    pub(crate) split_ratio: f32,
    pub(crate) process_failed_count: u64,
    pub(crate) site_permissions: zynkn_engine::shared::SitePermissionsConfig,
    pub(crate) seen_permissions: Vec<(String, String)>,
    pub(crate) clear_hours: u32,
    pub(crate) clear_mins: u32,
    pub(crate) clear_ranges_expanded: bool,
    pub(crate) clear_more_expanded: bool,
    pub(crate) clear_mask_cookies: bool,
    pub(crate) clear_mask_cache: bool,
    pub(crate) clear_mask_storage: bool,
    pub(crate) clear_mask_history: bool,
    pub(crate) clear_mask_downloads: bool,
    pub(crate) clear_mask_perms: bool,
    pub(crate) history_selected: HashSet<usize>,
    pub(crate) session_snapshots: Vec<SessionSnapshot>,
    pub(crate) snapshot_name_input: String,
    pub(crate) active_sys_field: u8,
    pub(crate) settings_input_focus: bool,
    pub(crate) ai_provider: String,
    pub(crate) ai_model: String,
    pub(crate) ai_endpoint: String,
    pub(crate) ai_api_key_input: String,
    pub(crate) ai_keys_saved: HashMap<String, String>,
    pub(crate) ai_prompt_input: String,
    pub(crate) ai_response: String,
    pub(crate) ai_busy: bool,
    pub(crate) ai_status: Option<(String, bool)>,
    pub(crate) ai_pending_mode: Option<String>,
    pub(crate) custom_theme: Option<ThemePalette>,
    pub(crate) custom_bg_root_in: String,
    pub(crate) custom_bg_panel_in: String,
    pub(crate) custom_accent_in: String,
    pub(crate) custom_text_in: String,
    pub(crate) custom_theme_field: u8,
    pub(crate) custom_accent_override: Option<u32>,
    // v0.6.0 exclusive differentiators
    pub(crate) ram_budget_mb: Option<u64>,
    pub(crate) auto_game_mode: bool,
    pub(crate) game_mode_active: bool,
    pub(crate) auto_audio_ducking: bool,
    pub(crate) ducked_tabs: HashMap<TabId, f32>,
    pub(crate) tab_routes: Vec<power_features::TabRouteRule>,
    // v0.8.0 flagship state
    pub(crate) downloads_search: String,
    pub(crate) downloads_filter: flagship_views::DownloadFilter,
    pub(crate) history_search: String,
    pub(crate) settings_search: String,
    pub(crate) ram_history: Vec<(f32, f32)>,
    pub(crate) ultra_lite_domains: HashSet<String>,
    last_budget_action: Instant,
    pub(crate) last_vp_w: f32,
    pub(crate) last_vp_h: f32,
    current_tab_w: f32,
    pub(crate) pending_suggestion_action: Option<SuggestionAction>,
    pub(crate) pending_switch_tab: Option<TabId>,
    pub(crate) pending_switch_workspace: Option<WorkspaceId>,
    // Favicons, live tab thumbnails, heap metrics & pixel-exact tab X positions
    pub(crate) favicon_cache: HashMap<String, Arc<Image>>,
    pub(crate) tab_thumbnails: HashMap<TabId, Arc<Image>>,
    tab_heap_metrics: HashMap<TabId, (f64, u64)>,
    tab_bounds_x: HashMap<TabId, f32>,
    hovered_tab: Option<(TabId, Instant)>,
    // Tabs & housekeeping
    tab_scroll_px: f32,
    tab_scroll_target_px: f32,
    tab_scroll_spring: SpringState,
    mru_tabs: Vec<TabId>,
    last_saved_snapshot: String,
    last_save_check: Instant,
    session_dirty: bool,
    last_mem_snap: (f64, f64, usize),
    pub(crate) last_anim_tick: Instant,
    startup_instant: Instant,
    startup_recorded: bool,
    shutting_down: bool,
    close_ready: bool,
    main_window_handle: Option<AnyWindowHandle>,
}

impl ZynknShell {
    fn new(
        engine: BrowserEngine,
        welcome_url: String,
        onboarding_url: String,
        startup_instant: Instant,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_with_mode(engine, welcome_url, onboarding_url, startup_instant, None, false, cx)
    }

    fn new_secondary(
        engine: BrowserEngine,
        welcome_url: String,
        onboarding_url: String,
        initial_url: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_with_mode(
            engine,
            welcome_url,
            onboarding_url,
            Instant::now(),
            Some(initial_url),
            false,
            cx,
        )
    }

    fn new_incognito(
        engine: BrowserEngine,
        welcome_url: String,
        onboarding_url: String,
        initial_url: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_with_mode(
            engine,
            welcome_url,
            onboarding_url,
            Instant::now(),
            Some(initial_url),
            true,
            cx,
        )
    }

    fn new_with_mode(
        engine: BrowserEngine,
        welcome_url: String,
        onboarding_url: String,
        startup_instant: Instant,
        secondary_initial: Option<Option<String>>,
        force_incognito: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let is_secondary_window = secondary_initial.is_some() || force_incognito;
        let is_incognito_window = force_incognito;
        let boot_hardware_accel = engine.boot_hardware_acceleration();
        let boot_doh_provider = engine.boot_doh_provider();
        let boot_proxy_url = engine.boot_proxy_url();
        let boot_chrome_extensions_enabled = engine.boot_chrome_extensions_enabled();
        let prof_for_v05 = resolve_profile_dir();
        let site_permissions = zynkn_engine::shared::SitePermissionsConfig::load(&prof_for_v05);
        engine.set_site_permissions(site_permissions.clone());
        let vault_lock_cfg = zynkn_engine::vault::load_lock_config(&prof_for_v05);
        let vault_master_enabled = vault_lock_cfg.is_some();
        let vault_auto_lock_mins = vault_lock_cfg
            .as_ref()
            .map(|c| c.auto_lock_mins)
            .unwrap_or(15);
        let ai_keys_saved = zynkn_engine::vault::load_ai_keys(&prof_for_v05);
        let (vault_entries, vault_corrupt_error, vault_status_msg) =
            match zynkn_engine::vault::load_vault_checked(&prof_for_v05) {
                zynkn_engine::vault::VaultLoadResult::Entries(e) => (e, None, None),
                zynkn_engine::vault::VaultLoadResult::Missing => (Vec::new(), None, None),
                zynkn_engine::vault::VaultLoadResult::Corrupt(err) => {
                    let msg = format!(
                        "Bóveda protegida (no se sobrescribirá): {err}. Revisa vault.dpapi.bak."
                    );
                    (Vec::new(), Some(err), Some((msg, false)))
                }
            };
        let session_snapshots: Vec<SessionSnapshot> = std::fs::read_to_string(prof_for_v05.join("session_snapshots.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let custom_theme_file: Option<(ThemePalette, Option<u32>)> = std::fs::read_to_string(prof_for_v05.join("custom_theme.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| {
                let pal: ThemePalette = serde_json::from_value(v.get("palette")?.clone()).ok()?;
                let acc = v.get("accent").and_then(|a| a.as_u64()).map(|a| a as u32);
                Some((pal, acc))
            });
        let (custom_theme, custom_accent_override) = match custom_theme_file {
            Some((p, a)) => (Some(p), a),
            None => (None, None),
        };
        let tab_routes = power_features::load_tab_routes(&prof_for_v05);
        let ultra_lite_domains: HashSet<String> = std::fs::read_to_string(prof_for_v05.join("ultra_lite_domains.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        OPEN_SHELL_WINDOWS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let (
            mut state,
            auto_sleep_enabled,
            max_live_bg_tabs,
            bookmarks_open,
            show_ram_pill,
            translate_lang,
            auto_translate_domains,
            split_tab,
            shield_enabled,
            https_only_enabled,
            disabled_extensions,
            downloads,
            downloads_dir,
            sync_server_url,
            sync_email,
            sync_token,
            sync_revision,
            dock_enabled,
            dock_apps,
            search_engine,
            compact_mode,
            essentials,
            history_items,
            onboarding_version,
            theme_preset,
            side_panel_width,
            side_panel_sleep_on_close,
            zoom_by_domain,
            auto_sleep_other_workspace,
            mut initial_tab_id,
            had_saved_session,
        ) = if let Some(mut saved) = load_saved_session() {
            for dl in &mut saved.downloads {
                if dl.is_in_progress && !dl.is_complete {
                    dl.is_in_progress = false;
                    dl.is_canceled = true;
                    dl.speed_bps = 0;
                }
            }
            let tl = KNOWN_TRANSLATE_CODES
                .iter()
                .copied()
                .find(|&c| c == saved.translate_lang)
                .unwrap_or("es");
            let active_id = saved
                .state
                .active_tab
                .or_else(|| saved.state.tabs.first().map(|t| t.id));
            let disabled_set: HashSet<String> = saved.disabled_extensions.into_iter().collect();
            (
                saved.state,
                saved.auto_sleep_enabled,
                saved.max_live_bg_tabs,
                saved.bookmarks_open,
                saved.show_ram_pill,
                tl,
                saved.auto_translate_domains,
                saved.split_tab,
                saved.shield_enabled,
                saved.https_only_enabled,
                disabled_set,
                saved.downloads,
                if saved.downloads_dir.trim().is_empty() {
                    settings_view::default_downloads_dir_str()
                } else {
                    saved.downloads_dir
                },
                default_sync_url(),
                saved.sync_email,
                saved.sync_token,
                saved.sync_revision,
                saved.dock_enabled,
                saved.dock_apps,
                saved.search_engine,
                saved.compact_mode,
                saved.essentials,
                saved.history,
                saved.onboarding_version,
                saved.theme_preset,
                saved.side_panel_width.clamp(300.0, 820.0),
                saved.side_panel_sleep_on_close,
                saved.zoom_by_domain,
                saved.auto_sleep_other_workspace,
                active_id,
                true,
            )
        } else {
            let mut state = BrowserState::new_demo();
            let dev_ws = state.active_workspace;
            let welcome_id = state.create_tab(dev_ws, None, "Inicio — ZynkN", &welcome_url);
            state.active_tab = Some(welcome_id);
            (
                state,
                true,
                MAX_LIVE_BACKGROUND_TABS,
                true,
                true,
                "es",
                HashMap::new(),
                None,
                true,
                false,
                HashSet::from(["clean-focus".to_string()]),
                Vec::new(),
                settings_view::default_downloads_dir_str(),
                default_sync_url(),
                String::new(),
                String::new(),
                0,
                true,
                default_dock_apps(),
                SearchEngine::DuckDuckGo,
                false,
                default_essentials(),
                Vec::new(),
                0,
                ThemePreset::MidnightCosmic,
                SIDE_PANEL_WIDTH,
                true,
                HashMap::new(),
                false,
                Some(welcome_id),
                false,
            )
        };

        let network_cfg = NetworkPrivacyConfig::load(&resolve_profile_dir());
        let forgetful_allowlist_input = network_cfg.forgetful_allowlist.join(", ");
        let mut split_tab = split_tab;
        if secondary_initial.is_none() && had_saved_session && !network_cfg.restore_last_tab {
            let ws = state.active_workspace;
            let tid = state.create_tab(ws, None, "Inicio — ZynkN", &format_welcome_url(&welcome_url, search_engine, 0, 0));
            state.active_tab = Some(tid);
            initial_tab_id = Some(tid);
        }
        let mut onboarding_version = onboarding_version;
        if let Some(opt_url) = secondary_initial {
            state.tabs.clear();
            state.groups.clear();
            split_tab = None;
            if is_incognito_window {
                state.workspaces.clear();
                let ws = state.create_workspace("Incógnito", GroupColor::Iris, true);
                state.active_workspace = ws;
                let target_url = opt_url.unwrap_or_else(|| "https://duckduckgo.com/".to_string());
                let tid = state.create_tab(ws, None, "Nueva pestaña (Incógnito)", &target_url);
                engine.set_tab_incognito(tid, true);
                state.active_tab = Some(tid);
                initial_tab_id = Some(tid);
            } else {
                let ws = state.active_workspace;
                let target_url = opt_url.unwrap_or_else(|| format_welcome_url(&welcome_url, search_engine, 0, 0));
                let title = if is_welcome_url(&target_url, &welcome_url) {
                    "Inicio — ZynkN"
                } else {
                    "Cargando…"
                };
                let tid = state.create_tab(ws, None, title, &target_url);
                state.active_tab = Some(tid);
                initial_tab_id = Some(tid);
            }
        } else if onboarding_version < ONBOARDING_VERSION {
            // Show onboarding at most ONCE per version — never trap the user in a startup loop
            // if they close the tab or exit without clicking "Saltar".
            onboarding_version = ONBOARDING_VERSION;
            let init_onb_url = format_onboarding_url(
                &onboarding_url,
                theme_preset,
                state
                    .workspaces
                    .iter()
                    .find(|w| w.id == state.active_workspace)
                    .map(|w| w.accent)
                    .unwrap_or(GroupColor::Rose),
                search_engine,
                compact_mode,
                shield_enabled,
                network_cfg.block_third_party_cookies,
                https_only_enabled,
                auto_sleep_enabled,
                network_cfg.doh_provider,
            );
            if let Some(existing) = state.tabs.iter_mut().find(|t| is_onboarding_url(&t.url)) {
                existing.url = init_onb_url;
                existing.title = "Bienvenido a ZynkN".to_string();
                let oid = existing.id;
                state.active_tab = Some(oid);
                initial_tab_id = Some(oid);
            } else if !had_saved_session && state.tabs.len() == 1 {
                if let Some(t) = state.tabs.first_mut() {
                    t.url = init_onb_url;
                    t.title = "Bienvenido a ZynkN".to_string();
                }
            } else {
                let ws = state.active_workspace;
                let oid = state.create_tab(ws, None, "Bienvenido a ZynkN", &init_onb_url);
                state.active_tab = Some(oid);
                initial_tab_id = Some(oid);
            }
        }

        let mut store = InMemoryStore::default();
        for item in &history_items {
            if let Some(tid) = initial_tab_id {
                let _ = store.record_visit(tid, &item.url, &item.title, 0);
            }
        }

        engine.set_shield_enabled(shield_enabled);
        engine.set_https_only_enabled(https_only_enabled);
        engine.set_disabled_extensions(disabled_extensions.clone());
        engine.set_downloads_dir(PathBuf::from(&downloads_dir));
        let extensions = engine.reload_extensions();

        let raw_initial_url = state
            .active_tab()
            .map(|t| t.url.clone())
            .unwrap_or_else(|| welcome_url.clone());
        let initial_url = if is_onboarding_url(&raw_initial_url) {
            "zynkn://bienvenida".to_string()
        } else if is_welcome_url(&raw_initial_url, &welcome_url) {
            "zynkn://inicio".to_string()
        } else {
            raw_initial_url
        };
        let initial_len = initial_url.chars().count();
        let app_icon_image = Arc::new(Image::from_bytes(
            ImageFormat::Png,
            APP_ICON_PNG.to_vec(),
        ));

        let proxy_input = network_cfg.proxy_url.clone();
        engine.set_block_third_party_cookies(network_cfg.block_third_party_cookies);
        let shell = Self {
            state,
            engine,
            store,
            ai_config: AiConfig::default(),
            parent_handle: None,
            icon_applied: false,
            welcome_url,
            onboarding_url,
            onboarding_version,
            app_icon_image,
            omnibox_text: initial_url,
            omnibox_anchor: 0,
            omnibox_cursor: initial_len,
            omnibox_dragging: false,
            omnibox_editing: false,
            omnibox_focused_at: Instant::now(),
            omnibox_focus: cx.focus_handle(),
            selected_suggestion: 0,
            bookmarks_open,
            bookmarks_spring: SpringState {
                position: if bookmarks_open {
                    BOOKMARKS_BAR_HEIGHT
                } else {
                    0.0
                },
                velocity: 0.0,
            },
            bookmarks_config: SpringConfig::new(280.0, 24.0, 1.0),
            bookmarks_drawer_open: false,
            creating_folder: false,
            new_folder_name: String::new(),
            selected_bookmark_folder: None,
            media_popup_open: false,
            settings_popup_open: false,
            settings_submenu_open: false,
            ram_popup_open: false,
            workspaces_popup_open: false,
            translate_popup_open: false,
            translation_state: HashMap::new(),
            auto_translate_domains,
            context_menu: None,
            tab_context_menu: None,
            context_menu_opened_at: None,
            dragging_bookmark: None,
            drag_bm_moved: false,
            pending_detach_bookmark: None,
            closed_tabs_stack: Vec::new(),
            bookmark_flash_until: None,
            pending_detach_tab: None,
            last_tear_off_at: None,
            downloads_popup_open: false,
            extensions_popup_open: false,
            theme_preset,
            side_panel_width,
            side_panel_sleep_on_close,
            zoom_by_domain,
            network_cfg,
            warp_status: WarpStatus::NotInstalled,
            dock_new_label: String::new(),
            dock_new_url: String::new(),
            dock_form_focus: cx.focus_handle(),
            dock_active_field: 0,
            proxy_input,
            proxy_focus: cx.focus_handle(),
            is_secondary_window,
            is_incognito_window,
            pending_new_window: None,
            pending_incognito_window: false,
            pending_mini_player: None,
            auto_sleep_other_workspace,
            ram_ws_filter: None,
            ext_popup_active: false,
            resizing_side_panel: false,
            side_panel_spring: SpringState {
                position: 0.0,
                velocity: 0.0,
            },
            downloads,
            downloads_dir,
            extensions,
            disabled_extensions,
            ext_tab: 0,
            ext_search: String::new(),
            ext_category: "Todas".to_string(),
            ext_import_url: String::new(),
            ext_input_focus: cx.focus_handle(),
            ext_active_field: 0,
            ext_status_msg: None,
            shield_enabled,
            https_only_enabled,
            blocked_requests: 0,
            phishing_status_msg: None,
            phishing_updating: false,
            settings_page: None,
            sync_server_url,
            sync_email,
            sync_token,
            sync_password_input: String::new(),
            sync_revision,
            sync_active_field: 1,
            sync_form_focus: cx.focus_handle(),
            sync_status_msg: None,
            vault_entries,
            vault_corrupt_error,
            vault_revealed_ids: HashSet::new(),
            vault_site_input: String::new(),
            vault_user_input: String::new(),
            vault_pass_input: String::new(),
            vault_active_field: 0,
            vault_form_focus: cx.focus_handle(),
            vault_status_msg,
            vault_master_enabled,
            vault_unlocked: !vault_master_enabled,
            vault_master_input: String::new(),
            vault_auto_lock_mins,
            vault_last_activity: Instant::now(),
            vault_lock_focus: cx.focus_handle(),
            pending_userscript: None,
            forgetful_allowlist_input,
            forgetful_allowlist_focus: cx.focus_handle(),
            detected_browsers: Vec::new(),
            import_want_bookmarks: true,
            import_want_history: true,
            import_busy: false,
            import_status_msg: None,
            update_status_msg: None,
            available_update: None,
            update_downloading: false,
            search_engine,
            compact_mode,
            compact_revealed: false,
            compact_spring: SpringState {
                position: if compact_mode { 0.0 } else { TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT },
                velocity: 0.0,
            },
            essentials,
            glance_active: false,
            last_is_maximized: false,
            pending_shortcut_action: None,
            last_popup_opened_at: None,
            any_popup_was_open: false,
            dock_enabled,
            dock_expanded: false,
            dock_apps,
            side_panel_tab: None,
            side_panel_tabs: HashSet::new(),
            tooltip: None,
            dragging_tab: None,
            drag_last_x: 0.0,
            drag_last_y: 0.0,
            drag_moved: false,
            last_scale: 1.0,
            app_foreground: true,
            history_items,
            ram_sort_desc: true,
            auto_sleep_enabled,
            max_live_bg_tabs,
            show_ram_pill,
            translate_lang,
            split_tab,
            sug_popup: PopupSlot::new(),
            med_popup: PopupSlot::new(),
            prev_popup: PopupSlot::new(),
            set_popup: PopupSlot::new(),
            bm_popup: PopupSlot::new(),
            ram_popup: PopupSlot::new(),
            ws_popup: PopupSlot::new(),
            tr_popup: PopupSlot::new(),
            ctx_popup: PopupSlot::new(),
            dl_popup: PopupSlot::new(),
            ext_popup: PopupSlot::new(),
            dock_popup: PopupSlot::new(),
            dock_edge_popup: PopupSlot::new(),
            sph_popup: PopupSlot::new(),
            tip_popup: PopupSlot::new(),
            toast_popup: PopupSlot::new(),
            cmd_popup: PopupSlot::new(),
            find_popup: PopupSlot::new(),
            site_info_popup: PopupSlot::new(),
            site_info_popup_open: false,
            popup_plans: AllPopupPlans::default(),
            boot_hardware_accel,
            boot_doh_provider,
            boot_proxy_url,
            boot_chrome_extensions_enabled,
            chrome_extensions: Vec::new(),
            chrome_ext_status: None,
            site_info_show_qr: false,
            ws_editing_container: None,
            ws_container_input: String::new(),
            pending_restart: false,
            toasts: Vec::new(),
            next_toast_id: 1,
            gpu_warned_keys: HashSet::new(),
            tab_hidden_since: HashMap::new(),
            suspended_tabs: HashSet::new(),
            cmd_palette_open: false,
            cmd_query: String::new(),
            cmd_selected: 0,
            cmd_focus: cx.focus_handle(),
            find_open: false,
            find_query: String::new(),
            find_case_sensitive: false,
            find_active: 0,
            find_total: 0,
            find_focus: cx.focus_handle(),
            eco_mode: false,
            split_ratio: 0.5,
            process_failed_count: 0,
            site_permissions,
            seen_permissions: Vec::new(),
            clear_hours: 1,
            clear_mins: 60,
            clear_ranges_expanded: false,
            clear_more_expanded: false,
            clear_mask_cookies: true,
            clear_mask_cache: true,
            clear_mask_storage: false,
            clear_mask_history: true,
            clear_mask_downloads: true,
            clear_mask_perms: false,
            history_selected: HashSet::new(),
            session_snapshots,
            snapshot_name_input: String::new(),
            active_sys_field: 0,
            settings_input_focus: false,
            ai_provider: "ollama".to_string(),
            ai_model: "llama3.2".to_string(),
            ai_endpoint: "http://127.0.0.1:11434".to_string(),
            ai_api_key_input: String::new(),
            ai_keys_saved,
            ai_prompt_input: String::new(),
            ai_response: String::new(),
            ai_busy: false,
            ai_status: None,
            ai_pending_mode: None,
            custom_theme,
            custom_bg_root_in: format!("#{:06x}", custom_theme.map(|p| p.bg_root).unwrap_or(0x0E0F12)),
            custom_bg_panel_in: format!("#{:06x}", custom_theme.map(|p| p.bg_panel).unwrap_or(0x16181D)),
            custom_accent_in: format!("#{:06x}", custom_accent_override.unwrap_or(0x8B7CFF)),
            custom_text_in: format!("#{:06x}", custom_theme.map(|p| p.text_primary).unwrap_or(0xF3F4F6)),
            custom_theme_field: 0,
            custom_accent_override,
            ram_budget_mb: None,
            auto_game_mode: true,
            game_mode_active: false,
            auto_audio_ducking: true,
            ducked_tabs: HashMap::new(),
            tab_routes,
            downloads_search: String::new(),
            downloads_filter: flagship_views::DownloadFilter::All,
            history_search: String::new(),
            settings_search: String::new(),
            ram_history: Vec::with_capacity(60),
            ultra_lite_domains,
            last_budget_action: Instant::now(),
            last_vp_w: 1360.0,
            last_vp_h: 840.0,
            current_tab_w: 164.0,
            pending_suggestion_action: None,
            pending_switch_tab: None,
            pending_switch_workspace: None,
            favicon_cache: load_cached_favicons(),
            tab_thumbnails: HashMap::new(),
            tab_heap_metrics: HashMap::new(),
            tab_bounds_x: HashMap::new(),
            hovered_tab: None,
            tab_scroll_px: 0.0,
            tab_scroll_target_px: 0.0,
            tab_scroll_spring: SpringState {
                position: 0.0,
                velocity: 0.0,
            },
            mru_tabs: initial_tab_id.into_iter().collect(),
            last_saved_snapshot: String::new(),
            last_save_check: Instant::now(),
            session_dirty: true,
            last_mem_snap: (0.0, 0.0, 0),
            last_anim_tick: Instant::now(),
            startup_instant,
            startup_recorded: false,
            shutting_down: false,
            close_ready: false,
            main_window_handle: None,
        };

        // Drain engine events + sync floating popups cleanly OUTSIDE any Window::render borrow.
        // Adaptive cadence: 50 ms during active drag/resize/hover-arm, 120 ms focused idle, 350 ms unfocused.
        cx.spawn(async move |this, cx| {
            let mut last_sleep_ms = 80u64;
            let mut last_popup_mask = 0u32;
            let mut last_media_tick = Instant::now();
            let mut last_suspend_check = Instant::now();
            let mut last_tip_shown: Option<(String, i32, i32)> = None;
            let mut last_hover_shown: Option<(TabId, bool)> = None;
            let mut last_toast_sig = 0u64;
            let mut last_toast_bar_tick = Instant::now();
            let mut last_win_rect: Option<(i32, i32, i32, i32)> = None;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(last_sleep_ms))
                    .await;
                let loop_opt = this.update(cx, |shell, cx| {
                    if shell.shutting_down {
                        return (false, 250);
                    }
                    let fg = if let Some(parent) = shell.parent_handle {
                        let popups: Vec<NativeParentHandle> = [
                            shell.sug_popup.hwnd,
                            shell.med_popup.hwnd,
                            shell.prev_popup.hwnd,
                            shell.set_popup.hwnd,
                            shell.bm_popup.hwnd,
                            shell.ram_popup.hwnd,
                            shell.ws_popup.hwnd,
                            shell.tr_popup.hwnd,
                            shell.ctx_popup.hwnd,
                            shell.dl_popup.hwnd,
                            shell.ext_popup.hwnd,
                            shell.dock_popup.hwnd,
                            shell.dock_edge_popup.hwnd,
                            shell.sph_popup.hwnd,
                            shell.tip_popup.hwnd,
                            shell.toast_popup.hwnd,
                            shell.cmd_popup.hwnd,
                            shell.find_popup.hwnd,
                            shell.site_info_popup.hwnd,
                        ]
                        .into_iter()
                        .flatten()
                        .collect();
                        is_shell_foreground(parent, &popups)
                    } else {
                        is_app_foreground()
                    };
                    let fg_changed = fg != shell.app_foreground;
                    shell.app_foreground = fg;
                    let main_minimized = shell
                        .parent_handle
                        .is_some_and(is_window_minimized);
                    let cur_win_rect = shell.parent_handle.and_then(zynkn_engine::window_rect_screen);
                    let rect_changed = cur_win_rect != last_win_rect;
                    last_win_rect = cur_win_rect;
                    if !fg || main_minimized {
                        if fg_changed {
                            shell.tooltip = None;
                            shell.hovered_tab = None;
                            shell.resizing_side_panel = false;
                            shell.dock_expanded = false;
                        }
                        // Force-hide any visible HWND_TOPMOST popup (including DockEdgePopup!)
                        // so nothing can ever stay stranded floating above other apps or the desktop.
                        for slot in [
                            &mut shell.sug_popup,
                            &mut shell.med_popup,
                            &mut shell.prev_popup,
                            &mut shell.set_popup,
                            &mut shell.bm_popup,
                            &mut shell.ram_popup,
                            &mut shell.ws_popup,
                            &mut shell.tr_popup,
                            &mut shell.ctx_popup,
                            &mut shell.dl_popup,
                            &mut shell.ext_popup,
                            &mut shell.dock_popup,
                            &mut shell.dock_edge_popup,
                            &mut shell.sph_popup,
                            &mut shell.tip_popup,
                            &mut shell.toast_popup,
                            &mut shell.cmd_popup,
                            &mut shell.find_popup,
                            &mut shell.site_info_popup,
                        ] {
                            if let Some(h) = slot.hwnd {
                                if slot.visible || zynkn_engine::is_window_visible(h) {
                                    hide_window(h);
                                    slot.visible = false;
                                    slot.last_plan = PopupPlan::default();
                                }
                            }
                        }
                    }

                    // Smooth OS-level drag resizing for the floating side panel (works even over WebView2!).
                    let mut panel_resized = false;
                    if shell.resizing_side_panel {
                        if let Some(parent) = shell.parent_handle {
                            if is_left_mouse_down() {
                                if let Some((cx_px, _)) = cursor_client_pos(parent) {
                                    let scale = shell.last_scale.max(1.0);
                                    let next_w = ((cx_px as f32 / scale) - 66.0).clamp(280.0, 820.0);
                                    if (next_w - shell.side_panel_width).abs() > 2.0 {
                                        shell.side_panel_width = next_w;
                                        shell.session_dirty = true;
                                        panel_resized = true;
                                    }
                                }
                            } else {
                                shell.resizing_side_panel = false;
                                shell.session_dirty = true;
                            }
                        } else {
                            shell.resizing_side_panel = false;
                        }
                    }

                    // Detect maximize/restore changes asynchronously and force clean D3D11 repaint (#7).
                    let mut max_changed = false;
                    if let Some(parent) = shell.parent_handle {
                        let cur_max = is_native_window_maximized(parent);
                        if cur_max != shell.last_is_maximized {
                            shell.last_is_maximized = cur_max;
                            shell.engine.force_resize_active();
                            max_changed = true;
                        }
                    }

                    // Opt-in Zen Compact Mode hover reveal at top edge of window.
                    let mut compact_changed = false;
                    if fg && shell.compact_mode && shell.settings_page.is_none() {
                        if let Some(parent) = shell.parent_handle {
                            if let Some((_, cy_px)) = cursor_client_pos(parent) {
                                let keep_open = shell.omnibox_editing
                                    || shell.settings_popup_open
                                    || shell.media_popup_open
                                    || shell.bookmarks_drawer_open
                                    || shell.ram_popup_open
                                    || shell.workspaces_popup_open
                                    || shell.translate_popup_open
                                    || shell.downloads_popup_open
                                    || shell.extensions_popup_open
                                    || shell.site_info_popup_open
                                    || shell.dragging_tab.is_some();
                                let want = if keep_open {
                                    true
                                } else if shell.compact_revealed {
                                    cy_px <= (98.0 * shell.last_scale.max(1.0)) as i32
                                } else {
                                    cy_px >= 0 && cy_px <= (14.0 * shell.last_scale.max(1.0)) as i32
                                };
                                if want != shell.compact_revealed {
                                    shell.compact_revealed = want;
                                    compact_changed = true;
                                }
                            }
                        }
                    }

                    // Auto-hide Dock edge detection works seamlessly even while cursor is over Chromium!
                    let mut dock_changed = false;
                    if fg && shell.dock_enabled && shell.settings_page.is_none() {
                        if let Some(parent) = shell.parent_handle {
                            if let Some((cx_px, cy_px)) = cursor_client_pos(parent) {
                                let max_y = (shell.last_vp_h * shell.last_scale.max(1.0)) as i32;
                                let want_expand = if shell.side_panel_tab.is_some() {
                                    true
                                } else if shell.dock_expanded {
                                    cx_px >= 0 && cx_px <= 82 && cy_px >= 90 && cy_px <= max_y
                                } else {
                                    cx_px >= 0 && cx_px <= 22 && cy_px >= 100 && cy_px <= max_y
                                };
                                if want_expand != shell.dock_expanded {
                                    shell.dock_expanded = want_expand;
                                    dock_changed = true;
                                }
                            }
                        }
                    }

                    // Track when any menu/popup transitions from closed -> open for safe click-outside dismiss.
                    let any_menu_open = shell.settings_popup_open
                        || shell.media_popup_open
                        || shell.bookmarks_drawer_open
                        || shell.ram_popup_open
                        || shell.workspaces_popup_open
                        || shell.translate_popup_open
                        || shell.downloads_popup_open
                        || shell.extensions_popup_open
                        || shell.site_info_popup_open
                        || shell.omnibox_editing;
                    if any_menu_open && !shell.any_popup_was_open {
                        shell.last_popup_opened_at = Some(Instant::now());
                    }
                    shell.any_popup_was_open = any_menu_open;

                    // Bulletproof dismiss: clicking outside context menu, tab menu, suggestions, OR ANY open floating menu (even inside Chromium!) closes it on the 1st click.
                    let mut ctx_dismissed = false;
                    if is_left_mouse_down() {
                        if (shell.context_menu.is_some() || shell.tab_context_menu.is_some())
                            && shell
                                .context_menu_opened_at
                                .is_some_and(|t| t.elapsed() >= Duration::from_millis(120))
                        {
                            if let Some(ctx_hwnd) = shell.ctx_popup.hwnd {
                                if is_cursor_outside_window(ctx_hwnd) {
                                    shell.context_menu = None;
                                    shell.tab_context_menu = None;
                                    shell.context_menu_opened_at = None;
                                    ctx_dismissed = true;
                                }
                            }
                        }
                        if any_menu_open
                            && shell
                                .last_popup_opened_at
                                .is_some_and(|t| t.elapsed() >= Duration::from_millis(160))
                        {
                            let active_hwnd = if shell.settings_popup_open {
                                shell.set_popup.hwnd
                            } else if shell.media_popup_open {
                                shell.med_popup.hwnd
                            } else if shell.bookmarks_drawer_open {
                                shell.bm_popup.hwnd
                            } else if shell.ram_popup_open {
                                shell.ram_popup.hwnd
                            } else if shell.workspaces_popup_open {
                                shell.ws_popup.hwnd
                            } else if shell.translate_popup_open {
                                shell.tr_popup.hwnd
                            } else if shell.downloads_popup_open {
                                shell.dl_popup.hwnd
                            } else if shell.extensions_popup_open {
                                shell.ext_popup.hwnd
                            } else if shell.site_info_popup_open {
                                shell.site_info_popup.hwnd
                            } else if shell.omnibox_editing {
                                shell.sug_popup.hwnd
                            } else {
                                None
                            };
                            let outside_active =
                                active_hwnd.is_none_or(is_cursor_outside_window);
                            let in_webview_or_out = shell.parent_handle.is_some_and(|parent| {
                                let scale = shell.last_scale.max(1.0);
                                let chrome_h =
                                    ((TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT) * scale) as i32;
                                let omni_top = (TAB_STRIP_HEIGHT * scale) as i32;
                                if shell.omnibox_editing
                                    && !shell.settings_popup_open
                                    && !shell.media_popup_open
                                    && !shell.bookmarks_drawer_open
                                    && !shell.ram_popup_open
                                    && !shell.workspaces_popup_open
                                    && !shell.translate_popup_open
                                    && !shell.downloads_popup_open
                                    && !shell.extensions_popup_open
                                    && !shell.site_info_popup_open
                                {
                                    is_cursor_outside_window(parent)
                                        || cursor_client_pos(parent).is_some_and(|(_, cy)| {
                                            cy < omni_top || cy > chrome_h
                                        })
                                } else {
                                    is_cursor_outside_window(parent)
                                        || cursor_client_pos(parent)
                                            .is_some_and(|(_, cy)| cy > chrome_h || cy < 0)
                                }
                            });
                            if outside_active && in_webview_or_out {
                                shell.close_all_popups_except(None);
                                shell.any_popup_was_open = false;
                                ctx_dismissed = true;
                            }
                        }
                    }

                    // OS-level tab drag tracking with debounce, single-tab move, and window cap!
                    let mut drag_changed = false;
                    let mut move_self_parent: Option<NativeParentHandle> = None;
                    if let Some((drag_id, start_x, start_y)) = shell.dragging_tab {
                        if let Some(parent) = shell.parent_handle {
                            let scale = shell.last_scale.max(1.0);
                            if let Some((cx_px, cy_px)) = cursor_client_pos(parent) {
                                let mx = cx_px as f32 / scale;
                                let my = cy_px as f32 / scale;
                                if (mx - start_x).abs() > 8.0 || (my - start_y).abs() > 8.0 {
                                    shell.drag_moved = true;
                                }
                                let outside_strip = my > TAB_STRIP_HEIGHT + 52.0
                                    || is_cursor_outside_window(parent);
                                let cooled_down = shell
                                    .last_tear_off_at
                                    .is_none_or(|t| t.elapsed() >= Duration::from_millis(450));
                                let vis_count = shell
                                    .state
                                    .tabs
                                    .iter()
                                    .filter(|t| !shell.side_panel_tabs.contains(&t.id))
                                    .count();
                                if is_left_mouse_down() {
                                    if shell.drag_moved && outside_strip && cooled_down {
                                        shell.dragging_tab = None;
                                        shell.drag_moved = false;
                                        drag_changed = true;
                                        if vis_count <= 1 {
                                            // Dragging the sole tab moves this window instead of spawning duplicates!
                                            move_self_parent = Some(parent);
                                        } else {
                                            shell.last_tear_off_at = Some(Instant::now());
                                            let (sx, sy) = cursor_screen_pos().unwrap_or((160, 100));
                                            shell.pending_detach_tab = Some((drag_id, sx, sy));
                                        }
                                    } else if (mx - shell.drag_last_x).abs() > 1.0
                                        || (my - shell.drag_last_y).abs() > 1.0
                                    {
                                        shell.drag_last_x = mx;
                                        shell.drag_last_y = my;
                                        drag_changed = true;
                                    }
                                } else {
                                    shell.dragging_tab = None;
                                    let was_moved = shell.drag_moved;
                                    shell.drag_moved = false;
                                    drag_changed = true;
                                    if was_moved && outside_strip && cooled_down && vis_count > 1 {
                                        shell.last_tear_off_at = Some(Instant::now());
                                        let (sx, sy) = cursor_screen_pos().unwrap_or((160, 100));
                                        shell.pending_detach_tab = Some((drag_id, sx, sy));
                                    }
                                }
                            }
                        }
                    }
                    if let Some(p_hwnd) = move_self_parent {
                        begin_native_window_drag(p_hwnd);
                    }

                    // OS-level bookmark bar drag tracking so dragging outside the 22px bar never triggers a click!
                    if let Some((drag_bm_id, start_x, start_y, bm_lbl, bm_url)) = shell.dragging_bookmark.clone() {
                        if let Some(parent) = shell.parent_handle {
                            let scale = shell.last_scale.max(1.0);
                            if let Some((cx_px, cy_px)) = cursor_client_pos(parent) {
                                let mx = cx_px as f32 / scale;
                                let my = cy_px as f32 / scale;
                                let dx = mx - start_x;
                                let dy = my - start_y;
                                if dx.abs() > 8.0 || dy.abs() > 8.0 {
                                    shell.drag_bm_moved = true;
                                }
                                let chrome_h = if shell.bookmarks_open {
                                    TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT + BOOKMARKS_BAR_HEIGHT
                                } else {
                                    TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT
                                };
                                let outside_win = is_cursor_outside_window(parent);
                                let pulled_down = my > chrome_h + 24.0;
                                if is_left_mouse_down() {
                                    if !pulled_down && !outside_win && dx.abs() > 36.0 {
                                        if let Some(cur) = shell.state.bookmarks.iter().position(|b| b.id == drag_bm_id) {
                                            let dir: isize = if dx > 0.0 { 1 } else { -1 };
                                            let tgt = (cur as isize + dir).max(0) as usize;
                                            if tgt < shell.state.bookmarks.len() && tgt != cur {
                                                shell.state.bookmarks.swap(cur, tgt);
                                                shell.dragging_bookmark = Some((drag_bm_id, mx, start_y, bm_lbl, bm_url));
                                                shell.session_dirty = true;
                                                drag_changed = true;
                                            }
                                        }
                                    }
                                } else {
                                    shell.dragging_bookmark = None;
                                    let was_moved = shell.drag_bm_moved;
                                    shell.drag_bm_moved = false;
                                    if was_moved && (outside_win || pulled_down) {
                                        let (sx, sy) = cursor_screen_pos().unwrap_or((160, 100));
                                        shell.pending_detach_bookmark = Some((bm_lbl, bm_url, sx, sy, outside_win));
                                        drag_changed = true;
                                    }
                                }
                            }
                        }
                    }

                    let now = Instant::now();
                    // Auto-expire floating toasts + smooth 100 ms countdown bar animation
                    let prev_toasts = shell.toasts.len();
                    shell.toasts.retain(|t| t.expires_at.is_none_or(|exp| exp > now));
                    let toast_sig: u64 = shell.toasts.iter().fold(shell.toasts.len() as u64, |acc, t| {
                        acc.wrapping_mul(131).wrapping_add(t.id)
                    });
                    let bar_tick = !shell.toasts.is_empty()
                        && shell.toasts.iter().any(|t| t.expires_at.is_some())
                        && last_toast_bar_tick.elapsed() >= Duration::from_millis(100);
                    if bar_tick {
                        last_toast_bar_tick = now;
                    }
                    let toast_changed = shell.toasts.len() != prev_toasts
                        || toast_sig != last_toast_sig
                        || bar_tick;
                    last_toast_sig = toast_sig;

                    // Edge-triggered tooltip visibility & position (eliminates 20 Hz redundant redraws!)
                    let tip_arming = shell
                        .tooltip
                        .as_ref()
                        .is_some_and(|t| t.since.elapsed() < Duration::from_millis(220));
                    let cur_tip_shown = shell
                        .tooltip
                        .as_ref()
                        .filter(|t| t.since.elapsed() >= Duration::from_millis(220))
                        .map(|t| (t.text.clone(), t.x.round() as i32, t.y.round() as i32));
                    let tip_changed = cur_tip_shown != last_tip_shown;
                    last_tip_shown = cur_tip_shown;

                    // Edge-triggered hovered tab preview (only notify when entering/leaving or revealing >=160 ms)
                    let hover_arming = shell
                        .hovered_tab
                        .is_some_and(|(_, since)| since.elapsed() < Duration::from_millis(160));
                    let cur_hover_shown = shell
                        .hovered_tab
                        .map(|(tid, since)| (tid, since.elapsed() >= Duration::from_millis(160)));
                    let hover_changed = cur_hover_shown != last_hover_shown;
                    last_hover_shown = cur_hover_shown;

                    // Periodically suspend hidden background tabs via ICoreWebView2_3::TrySuspend() after 45 s
                    if last_suspend_check.elapsed() >= Duration::from_secs(3) {
                        last_suspend_check = now;
                        let live_ids: HashSet<TabId> = shell.state.tabs.iter().map(|t| t.id).collect();
                        shell.tab_hidden_since.retain(|id, _| live_ids.contains(id));
                        shell.suspended_tabs.retain(|id| live_ids.contains(id));
                        let mut to_suspend = Vec::new();
                        for tab in &shell.state.tabs {
                            let is_visible = shell.state.active_tab == Some(tab.id)
                                || shell.split_tab == Some(tab.id)
                                || shell.side_panel_tab == Some(tab.id);
                            if is_visible {
                                shell.tab_hidden_since.remove(&tab.id);
                                shell.suspended_tabs.remove(&tab.id);
                                continue;
                            }
                            if tab.status == TabStatus::Sleeping
                                || tab.pinned
                                || tab.is_playing_audio
                                || !shell.engine.has_live_browser(tab.id)
                            {
                                shell.tab_hidden_since.remove(&tab.id);
                                continue;
                            }
                            let suspend_secs = if shell.eco_mode { 15 } else { 45 };
                            let since = *shell.tab_hidden_since.entry(tab.id).or_insert(now);
                            if now.duration_since(since) >= Duration::from_secs(suspend_secs)
                                && !shell.suspended_tabs.contains(&tab.id)
                            {
                                to_suspend.push(tab.id);
                            }
                        }
                        for tid in to_suspend {
                            shell.engine.suspend_tab(tid);
                            shell.suspended_tabs.insert(tid);
                        }
                        // Auto Game Mode: suspend non-audible hidden tabs when a fullscreen game runs!
                        let game_now = !fg
                            && shell.auto_game_mode
                            && zynkn_engine::is_fullscreen_game_running();
                        shell.game_mode_active = game_now;
                        if game_now {
                            let game_victims: Vec<TabId> = shell
                                .state
                                .tabs
                                .iter()
                                .filter(|t| {
                                    Some(t.id) != shell.state.active_tab
                                        && Some(t.id) != shell.split_tab
                                        && Some(t.id) != shell.side_panel_tab
                                        && !t.pinned
                                        && !t.is_playing_audio
                                        && t.status != TabStatus::Sleeping
                                        && shell.engine.has_live_browser(t.id)
                                        && !shell.suspended_tabs.contains(&t.id)
                                })
                                .map(|t| t.id)
                                .collect();
                            for tid in game_victims {
                                shell.engine.suspend_tab(tid);
                                shell.suspended_tabs.insert(tid);
                            }
                        }
                        // Hard RAM Budget: enforce user cap by suspending/sleeping oldest heavy bg tab!
                        if let Some(budget_mb) = shell.ram_budget_mb {
                            if shell.state.perf.total_process_tree_ram_mb > budget_mb as f64
                                && shell.last_budget_action.elapsed() >= Duration::from_secs(8)
                            {
                                let candidate = shell
                                    .state
                                    .tabs
                                    .iter()
                                    .find(|t| {
                                        Some(t.id) != shell.state.active_tab
                                            && Some(t.id) != shell.split_tab
                                            && Some(t.id) != shell.side_panel_tab
                                            && !t.pinned
                                            && !t.is_playing_audio
                                            && t.status != TabStatus::Sleeping
                                            && shell.engine.has_live_browser(t.id)
                                    })
                                    .map(|t| (t.id, shell.suspended_tabs.contains(&t.id)));
                                if let Some((vid, already_susp)) = candidate {
                                    shell.last_budget_action = now;
                                    if already_susp {
                                        shell.sleep_tab_by_id(vid, cx);
                                        shell.push_toast(
                                            ToastSeverity::Info,
                                            "RAM Budget aplicado",
                                            format!("Pestaña dormida para mantener < {budget_mb} MB."),
                                            None,
                                            Some(Duration::from_secs(4)),
                                            cx,
                                        );
                                    } else {
                                        shell.engine.suspend_tab(vid);
                                        shell.suspended_tabs.insert(vid);
                                    }
                                }
                            }
                        }
                    }

                    let flash_active = shell
                        .bookmark_flash_until
                        .is_some_and(|t| t > now);
                    let popup_mask: u32 = ((shell.omnibox_editing as u32) << 0)
                        | ((shell.media_popup_open as u32) << 1)
                        | ((shell.settings_popup_open as u32) << 2)
                        | ((shell.bookmarks_drawer_open as u32) << 3)
                        | ((shell.ram_popup_open as u32) << 4)
                        | ((shell.workspaces_popup_open as u32) << 5)
                        | ((shell.translate_popup_open as u32) << 6)
                        | ((shell.downloads_popup_open as u32) << 7)
                        | ((shell.extensions_popup_open as u32) << 12)
                        | ((shell.side_panel_tab.is_some() as u32) << 8)
                        | ((shell.context_menu.is_some() as u32) << 9)
                        | ((shell.tab_context_menu.is_some() as u32) << 10)
                        | ((shell.hovered_tab.is_some() as u32) << 11)
                        | ((!shell.toasts.is_empty() as u32) << 13)
                        | ((shell.cmd_palette_open as u32) << 14)
                        | ((shell.find_open as u32) << 15)
                        | ((shell.site_info_popup_open as u32) << 16);
                    if shell.vault_master_enabled
                        && shell.vault_unlocked
                        && shell.vault_last_activity.elapsed()
                            >= Duration::from_secs(shell.vault_auto_lock_mins.max(1) * 60)
                    {
                        shell.vault_unlocked = false;
                        shell.vault_revealed_ids.clear();
                    }
                    let popup_changed = popup_mask != last_popup_mask;
                    last_popup_mask = popup_mask;
                    let media_tick = shell.media_popup_open
                        && last_media_tick.elapsed() >= Duration::from_millis(500);
                    if media_tick {
                        last_media_tick = now;
                    }
                    let events_arrived = shell.drain_engine_events(cx);
                    if events_arrived {
                        shell.session_dirty = true;
                    }
                    let dirty = fg_changed
                        || rect_changed
                        || dock_changed
                        || compact_changed
                        || panel_resized
                        || max_changed
                        || ctx_dismissed
                        || drag_changed
                        || flash_active
                        || tip_changed
                        || hover_changed
                        || toast_changed
                        || popup_changed
                        || media_tick
                        || shell.pending_detach_tab.is_some()
                        || shell.pending_detach_bookmark.is_some()
                        || shell.pending_new_window.is_some()
                        || shell.pending_incognito_window
                        || shell.pending_mini_player.is_some()
                        || shell.pending_shortcut_action.is_some()
                        || events_arrived
                        || shell.pending_suggestion_action.is_some()
                        || shell.pending_switch_tab.is_some()
                        || shell.pending_switch_workspace.is_some();
                    if dirty {
                        cx.notify();
                    }
                    let interactive_fast = shell.dragging_tab.is_some()
                        || shell.dragging_bookmark.is_some()
                        || shell.resizing_side_panel
                        || !shell.toasts.is_empty()
                        || flash_active
                        || tip_arming
                        || hover_arming;
                    let next_sleep = if shell.game_mode_active {
                        600
                    } else if !fg {
                        350
                    } else if interactive_fast {
                        50
                    } else {
                        120
                    };
                    (dirty, next_sleep)
                });
                let Ok((dirty, next_sleep)) = loop_opt else {
                    break;
                };
                last_sleep_ms = next_sleep;
                // Track maximize state to repaint outside the GPUI App borrow!
                if let Ok(Some(parent)) = this.read_with(cx, |s, _| {
                    if s.last_is_maximized {
                        s.parent_handle
                    } else {
                        None
                    }
                }) {
                    if dirty {
                        force_window_repaint(parent);
                    }
                }
                // Snapshot popup plans while briefly reading, then drop ALL GPUI borrows before
                // calling Win32 `SetWindowPos`/`ShowWindow`. Same-thread `SWP_ASYNCWINDOWPOS` is
                // ignored by Windows, so calling Win32 inside `cx.update` caused re-entrant
                // `RefCell already borrowed` errors in `window.rs:2398` and `window.rs:2465`.
                let ops_res = this.read_with(cx, |s, _| collect_popup_ops(s, dirty));
                let Ok(Some((win32_ops, to_spawn, need_refresh))) = ops_res else {
                    if ops_res.is_err() {
                        break;
                    }
                    continue;
                };
                let mut state_updates: Vec<(PopupKind, bool, PopupPlan)> =
                    Vec::with_capacity(win32_ops.len());
                for (kind, hwnd, plan, show) in win32_ops {
                    if show {
                        place_popup_window(hwnd, plan.sx, plan.sy, plan.phys_w, plan.phys_h, true);
                        state_updates.push((kind, true, plan));
                    } else {
                        place_popup_window(hwnd, 0, 0, 1, 1, false);
                        state_updates.push((kind, false, PopupPlan::default()));
                    }
                }
                if !state_updates.is_empty() || !to_spawn.is_empty() {
                    let _ = this.update(cx, |s, _| {
                        for (kind, vis, plan) in state_updates {
                            let slot = slot_mut(s, kind);
                            slot.visible = vis;
                            slot.last_plan = plan;
                        }
                        for (kind, plan) in &to_spawn {
                            let slot = slot_mut(s, *kind);
                            slot.opening = true;
                            slot.last_plan = *plan;
                        }
                    });
                }
                if !to_spawn.is_empty() {
                    let _ = cx.update(|app| {
                        for (kind, plan) in to_spawn {
                            spawn_popup_by_kind(&this, kind, plan, app);
                        }
                    });
                }
                if need_refresh {
                    let _ = cx.update(|app| {
                        app.refresh_windows();
                    });
                }
                // Spawn dedicated Incógnito window (separate shell, zero history/session!)
                let incog_req = this
                    .update(cx, |s, cx| {
                        if !s.pending_incognito_window {
                            return None;
                        }
                        s.pending_incognito_window = false;
                        if OPEN_SHELL_WINDOWS.load(std::sync::atomic::Ordering::SeqCst) >= MAX_OPEN_BROWSER_WINDOWS {
                            s.push_toast(
                                ToastSeverity::Warning,
                                "Demasiadas ventanas abiertas",
                                format!("Límite de {MAX_OPEN_BROWSER_WINDOWS} ventanas alcanzado. Cierra alguna para abrir Incógnito."),
                                None,
                                Some(Duration::from_secs(5)),
                                cx,
                            );
                            return None;
                        }
                        let sib = s.engine.spawn_sibling_engine()?;
                        Some((sib, s.welcome_url.clone(), s.onboarding_url.clone()))
                    })
                    .ok()
                    .flatten();
                if let Some((sib_engine, w_url, o_url)) = incog_req {
                    let win_bounds = Bounds::new(point(px(120.0), px(90.0)), size(px(1260.0), px(780.0)));
                    let opts = WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(win_bounds)),
                        titlebar: Some(TitlebarOptions {
                            title: Some("ZynkN — Incógnito".into()),
                            appears_transparent: true,
                            traffic_light_position: None,
                        }),
                        focus: true,
                        show: true,
                        ..Default::default()
                    };
                    let open_task = cx.update(|app| {
                        let task = app.open_window(opts, move |win, cx| {
                            let mh: AnyWindowHandle = Window::window_handle(win);
                            let view = cx.new(|cx| {
                                let mut sh = ZynknShell::new_incognito(sib_engine, w_url, o_url, None, cx);
                                sh.main_window_handle = Some(mh);
                                sh
                            });
                            let weak_v = view.downgrade();
                            win.on_window_should_close(cx, move |_, cx| {
                                if let Some(v) = weak_v.upgrade() {
                                    let ready = v.read(cx).close_ready;
                                    if !ready {
                                        v.update(cx, |sh, cx| sh.begin_close(cx));
                                        return false;
                                    }
                                }
                                true
                            });
                            view
                        });
                        app.activate(true);
                        task
                    });
                    let _ = open_task.await;
                }

                // Handle pulled-out bookmarks (new tab if dropped on page, new window if outside!)
                let bm_req = this
                    .update(cx, |s, cx| {
                        let (lbl, url, sx, sy, outside) = s.pending_detach_bookmark.take()?;
                        if !outside {
                            s.open_url_in_new_tab(&url, cx);
                            return None;
                        }
                        if OPEN_SHELL_WINDOWS.load(std::sync::atomic::Ordering::SeqCst) >= MAX_OPEN_BROWSER_WINDOWS {
                            s.push_toast(
                                ToastSeverity::Warning,
                                "Demasiadas ventanas abiertas",
                                format!("«{lbl}» no se abrió en ventana nueva (límite: {MAX_OPEN_BROWSER_WINDOWS})."),
                                None,
                                Some(Duration::from_secs(5)),
                                cx,
                            );
                            return None;
                        }
                        s.pending_new_window = Some((Some(url), sx, sy));
                        cx.notify();
                        None::<()>
                    })
                    .ok()
                    .flatten();
                let _ = bm_req;

                // Spawn always-on-top compact Mini-Player window from MediaPopup!
                let mini_req = this
                    .update(cx, |s, cx| {
                        let (tid, url, title) = s.pending_mini_player.take()?;
                        if OPEN_SHELL_WINDOWS.load(std::sync::atomic::Ordering::SeqCst) >= MAX_OPEN_BROWSER_WINDOWS {
                            s.push_toast(
                                ToastSeverity::Warning,
                                "Demasiadas ventanas abiertas",
                                format!("Límite de {MAX_OPEN_BROWSER_WINDOWS} ventanas alcanzado."),
                                None,
                                Some(Duration::from_secs(4)),
                                cx,
                            );
                            return None;
                        }
                        let (_, _, accent, _) = s.current_workspace();
                        Some((tid, url, title, accent, s.app_icon_image.clone(), s.engine.detached_launcher()))
                    })
                    .ok()
                    .flatten();
                if let Some((tid, url, title, accent, app_icon, launcher)) = mini_req {
                    let mini_bounds = Bounds::new(point(px(860.0), px(480.0)), size(px(420.0), px(256.0)));
                    let opts = WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(mini_bounds)),
                        titlebar: Some(TitlebarOptions {
                            title: Some("ZynkN Mini-Player".into()),
                            appears_transparent: true,
                            traffic_light_position: None,
                        }),
                        focus: true,
                        show: true,
                        ..Default::default()
                    };
                    let new_id = TabId(950_000 + tid.0);
                    let open_task = cx.update(|app| {
                        let task = app.open_window(opts, move |win, cx| {
                            let view = cx.new(|cx| {
                                DetachedBrowserWindow::new_mini_player(launcher, new_id, url, title, accent, app_icon, cx)
                            });
                            let weak_det = view.downgrade();
                            win.on_window_should_close(cx, move |_, cx| {
                                if let Some(v) = weak_det.upgrade() {
                                    v.update(cx, |w, _| w.close_browser());
                                }
                                true
                            });
                            view
                        });
                        app.activate(true);
                        task
                    });
                    let _ = open_task.await;
                }

                // Spawn torn-off DetachedBrowserWindow cleanly OUTSIDE any GPUI `render()` borrow!
                let fresh_req = this
                    .update(cx, |s, cx| {
                        let (url_opt, sx, sy) = s.pending_new_window.take()?;
                        if OPEN_SHELL_WINDOWS.load(std::sync::atomic::Ordering::SeqCst) >= MAX_OPEN_BROWSER_WINDOWS {
                            s.push_toast(
                                ToastSeverity::Warning,
                                "Demasiadas ventanas abiertas",
                                format!("Límite de {MAX_OPEN_BROWSER_WINDOWS} ventanas alcanzado. Cierra alguna para abrir otra."),
                                None,
                                Some(Duration::from_secs(5)),
                                cx,
                            );
                            return None;
                        }
                        let sib = s.engine.spawn_sibling_engine()?;
                        Some((
                            sib,
                            s.welcome_url.clone(),
                            s.onboarding_url.clone(),
                            url_opt,
                            sx,
                            sy,
                            s.last_scale.max(1.0),
                        ))
                    })
                    .ok()
                    .flatten();
                if let Some((sib_engine, w_url, o_url, url_opt, sx, sy, scale)) = fresh_req {
                    let lx = ((sx as f32 / scale) - 120.0).max(24.0);
                    let ly = ((sy as f32 / scale) - 24.0).max(24.0);
                    let win_bounds =
                        Bounds::new(point(px(lx), px(ly)), size(px(1260.0), px(780.0)));
                    let opts = WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(win_bounds)),
                        titlebar: Some(TitlebarOptions {
                            title: Some("ZynkN".into()),
                            appears_transparent: true,
                            traffic_light_position: None,
                        }),
                        focus: true,
                        show: true,
                        ..Default::default()
                    };
                    let open_task = cx.update(|app| {
                        let task = app.open_window(opts, move |win, cx| {
                            let mh: AnyWindowHandle = Window::window_handle(win);
                            let view = cx.new(|cx| {
                                let mut sh = ZynknShell::new_secondary(
                                    sib_engine, w_url, o_url, url_opt, cx,
                                );
                                sh.main_window_handle = Some(mh);
                                sh
                            });
                            let weak_v = view.downgrade();
                            win.on_window_should_close(cx, move |_, cx| {
                                if let Some(v) = weak_v.upgrade() {
                                    let ready = v.read(cx).close_ready;
                                    if !ready {
                                        v.update(cx, |sh, cx| sh.begin_close(cx));
                                        return false;
                                    }
                                }
                                true
                            });
                            view
                        });
                        app.activate(true);
                        task
                    });
                    let _ = open_task.await;
                }

                let detach_req = this
                    .update(cx, |s, cx| {
                        let (drag_id, sx, sy) = s.pending_detach_tab.take()?;
                        if OPEN_SHELL_WINDOWS.load(std::sync::atomic::Ordering::SeqCst) >= MAX_OPEN_BROWSER_WINDOWS {
                            s.push_toast(
                                ToastSeverity::Warning,
                                "Demasiadas ventanas abiertas",
                                format!("Límite de {MAX_OPEN_BROWSER_WINDOWS} ventanas alcanzado. Cierra alguna antes de separar otra pestaña."),
                                None,
                                Some(Duration::from_secs(5)),
                                cx,
                            );
                            return None;
                        }
                        let tab = s.state.tabs.iter().find(|t| t.id == drag_id)?;
                        let (_, _, accent, _) = s.current_workspace();
                        Some((
                            drag_id,
                            sx,
                            sy,
                            s.last_scale.max(1.0),
                            tab.url.clone(),
                            tab.title.clone(),
                            accent,
                            s.app_icon_image.clone(),
                            s.engine.detached_launcher(),
                            s.engine.spawn_sibling_engine(),
                            s.welcome_url.clone(),
                            s.onboarding_url.clone(),
                        ))
                    })
                    .ok()
                    .flatten();
                if let Some((
                    drag_id,
                    sx,
                    sy,
                    scale,
                    url,
                    title,
                    accent,
                    app_icon,
                    launcher,
                    sib_opt,
                    w_url,
                    o_url,
                )) = detach_req
                {
                    let lx = ((sx as f32 / scale) - 220.0).max(20.0);
                    let ly = ((sy as f32 / scale) - 24.0).max(20.0);
                    let pop_bounds =
                        Bounds::new(point(px(lx), px(ly)), size(px(1240.0), px(760.0)));
                    let opts = WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(pop_bounds)),
                        titlebar: Some(TitlebarOptions {
                            title: Some("ZynkN".into()),
                            appears_transparent: true,
                            traffic_light_position: None,
                        }),
                        focus: true,
                        show: true,
                        ..Default::default()
                    };
                    let opened_ok = if let Some(sib_engine) = sib_opt {
                        let url_clone = url.clone();
                        let open_task = cx.update(|app| {
                            let task = app.open_window(opts, move |win, cx| {
                                let mh: AnyWindowHandle = Window::window_handle(win);
                                let view = cx.new(|cx| {
                                    let mut sh = ZynknShell::new_secondary(
                                        sib_engine,
                                        w_url,
                                        o_url,
                                        Some(url_clone),
                                        cx,
                                    );
                                    sh.main_window_handle = Some(mh);
                                    sh
                                });
                                let weak_v = view.downgrade();
                                win.on_window_should_close(cx, move |_, cx| {
                                    if let Some(v) = weak_v.upgrade() {
                                        let ready = v.read(cx).close_ready;
                                        if !ready {
                                            v.update(cx, |sh, cx| sh.begin_close(cx));
                                            return false;
                                        }
                                    }
                                    true
                                });
                                view
                            });
                            app.activate(true);
                            task
                        });
                        open_task.await.is_ok()
                    } else {
                        let new_tab_id = TabId(
                            900_000
                                + drag_id.0
                                + (Instant::now().elapsed().subsec_nanos() as u64 % 9_999),
                        );
                        let open_task = cx.update(|app| {
                            let task = app.open_window(opts, move |win, cx| {
                                let view = cx.new(|cx| {
                                    DetachedBrowserWindow::new(
                                        launcher,
                                        new_tab_id,
                                        url,
                                        title,
                                        accent,
                                        app_icon,
                                        cx,
                                    )
                                });
                                let weak_det = view.downgrade();
                                win.on_window_should_close(cx, move |_, cx| {
                                    if let Some(v) = weak_det.upgrade() {
                                        v.update(cx, |w, _| w.close_browser());
                                    }
                                    true
                                });
                                view
                            });
                            app.activate(true);
                            task
                        });
                        open_task.await.is_ok()
                    };
                    if opened_ok {
                        let _ = this.update(cx, |s, cx| {
                            let visible_count = s
                                .state
                                .tabs
                                .iter()
                                .filter(|t| !s.side_panel_tabs.contains(&t.id))
                                .count();
                            if visible_count > 1 {
                                s.engine.close_tab(drag_id);
                                s.mru_tabs.retain(|&id| id != drag_id);
                                s.tab_thumbnails.remove(&drag_id);
                                s.tab_heap_metrics.remove(&drag_id);
                                s.tab_bounds_x.remove(&drag_id);
                                if s.split_tab == Some(drag_id) {
                                    s.split_tab = None;
                                }
                                let _ = s.state.close_tab(drag_id);
                                cx.notify();
                            }
                        });
                    }
                }
            }
        })
        .detach();

        // Sample true Private Working Set RAM off the UI thread + debounced session auto-save.
        cx.spawn(async move |this, cx| {
            loop {
                let mem = cx
                    .background_executor()
                    .spawn(async move { sample_process_tree_memory() })
                    .await;
                let mut focused = true;
                let keep_going = this
                    .update(cx, |shell, cx| {
                        focused = shell.app_foreground;
                        shell.state.perf.ui_process_ram_mb = mem.ui_process_ram_mb;
                        shell.state.perf.total_process_tree_ram_mb = mem.total_tree_ram_mb;
                        shell.state.perf.process_count = mem.process_count;
                        let eng_mb = (mem.total_tree_ram_mb - mem.ui_process_ram_mb).max(0.0) as f32;
                        if shell.ram_history.len() >= 60 {
                            shell.ram_history.remove(0);
                        }
                        shell.ram_history.push((mem.ui_process_ram_mb as f32, eng_mb));
                        let (prev_ui, prev_tree, prev_procs) = shell.last_mem_snap;
                        let changed = (mem.ui_process_ram_mb - prev_ui).abs() >= 1.0
                            || (mem.total_tree_ram_mb - prev_tree).abs() >= 1.0
                            || mem.process_count != prev_procs;
                        if changed {
                            shell.last_mem_snap = (
                                mem.ui_process_ram_mb,
                                mem.total_tree_ram_mb,
                                mem.process_count,
                            );
                            if shell.ram_popup_open || shell.show_ram_pill {
                                cx.notify();
                            }
                        }
                        shell.save_session_if_changed();
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
                let wait_ms = if focused { 1500 } else { 4500 };
                cx.background_executor()
                    .timer(Duration::from_millis(wait_ms))
                    .await;
            }
        })
        .detach();

        shell
    }

    pub(crate) fn register_suggestions_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.sug_popup.hwnd = Some(hwnd);
        self.sug_popup.opening = false;
    }
    pub(crate) fn register_media_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.med_popup.hwnd = Some(hwnd);
        self.med_popup.opening = false;
    }
    pub(crate) fn register_preview_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.prev_popup.hwnd = Some(hwnd);
        self.prev_popup.opening = false;
    }
    pub(crate) fn register_settings_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.set_popup.hwnd = Some(hwnd);
        self.set_popup.opening = false;
    }
    pub(crate) fn register_bookmarks_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.bm_popup.hwnd = Some(hwnd);
        self.bm_popup.opening = false;
    }
    pub(crate) fn register_ram_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.ram_popup.hwnd = Some(hwnd);
        self.ram_popup.opening = false;
    }
    pub(crate) fn register_workspaces_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.ws_popup.hwnd = Some(hwnd);
        self.ws_popup.opening = false;
    }
    pub(crate) fn register_translate_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.tr_popup.hwnd = Some(hwnd);
        self.tr_popup.opening = false;
    }
    pub(crate) fn register_context_menu_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.ctx_popup.hwnd = Some(hwnd);
        self.ctx_popup.opening = false;
    }
    pub(crate) fn register_downloads_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.dl_popup.hwnd = Some(hwnd);
        self.dl_popup.opening = false;
    }
    pub(crate) fn register_ext_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.ext_popup.hwnd = Some(hwnd);
        self.ext_popup.opening = false;
    }
    pub(crate) fn register_site_info_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.site_info_popup.hwnd = Some(hwnd);
        self.site_info_popup.opening = false;
    }
    pub(crate) fn register_dock_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.dock_popup.hwnd = Some(hwnd);
        self.dock_popup.opening = false;
    }
    pub(crate) fn register_dock_edge_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.dock_edge_popup.hwnd = Some(hwnd);
        self.dock_edge_popup.opening = false;
    }
    pub(crate) fn register_side_panel_header_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.sph_popup.hwnd = Some(hwnd);
        self.sph_popup.opening = false;
    }
    pub(crate) fn register_tooltip_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.tip_popup.hwnd = Some(hwnd);
        self.tip_popup.opening = false;
    }
    pub(crate) fn register_toast_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.toast_popup.hwnd = Some(hwnd);
        self.toast_popup.opening = false;
    }
    pub(crate) fn register_cmd_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.cmd_popup.hwnd = Some(hwnd);
        self.cmd_popup.opening = false;
    }
    pub(crate) fn register_find_popup_hwnd(&mut self, hwnd: NativeParentHandle) {
        self.find_popup.hwnd = Some(hwnd);
        self.find_popup.opening = false;
    }

    pub(crate) fn effective_palette(&self) -> ThemePalette {
        self.custom_theme.unwrap_or_else(|| self.theme_preset.palette())
    }

    pub(crate) fn active_accent_hex(&self) -> u32 {
        if let Some(a) = self.custom_accent_override {
            return a;
        }
        self.current_workspace().2
    }

    pub(crate) fn is_active_workspace_incognito(&self) -> bool {
        self.current_workspace().3
    }

    pub(crate) fn open_command_palette(&mut self, cx: &mut Context<Self>) {
        let open = !self.cmd_palette_open;
        self.close_all_popups_except(open.then_some(PopupKind::Cmd));
        self.cmd_palette_open = open;
        if open {
            self.cmd_query.clear();
            self.cmd_selected = 0;
        }
        cx.notify();
    }

    pub(crate) fn close_command_palette(&mut self, cx: &mut Context<Self>) {
        self.cmd_palette_open = false;
        self.cmd_query.clear();
        cx.notify();
    }

    pub(crate) fn execute_palette_action(&mut self, action: PaletteAction, cx: &mut Context<Self>) {
        self.cmd_palette_open = false;
        self.cmd_query.clear();
        match action {
            PaletteAction::SwitchTab(ws, tid) => {
                self.state.active_workspace = ws;
                let _ = self.state.select_tab(tid);
                self.settings_page = None;
                if let Some(tab) = self.state.active_tab() {
                    self.omnibox_text = self.display_url_for_omnibox(&tab.url);
                }
            }
            PaletteAction::Navigate(url) => {
                self.settings_page = None;
                self.open_url_in_new_tab(&url, cx);
            }
            PaletteAction::Command(cmd) => match cmd {
                "open_system" => self.open_settings_section(SettingsSection::System, cx),
                "open_store" => self.open_extensions_store(cx),
                "open_game" => self.open_url_in_new_tab("zynkn://juego", cx),
                "open_guide" => self.open_url_in_new_tab("zynkn://guia", cx),
                "reader_mode" => self.toggle_reader_mode(cx),
                "open_history" => self.open_settings_section(SettingsSection::History, cx),
                "open_downloads_page" => self.open_settings_section(SettingsSection::Downloads, cx),
                "open_appearance" => self.open_settings_section(SettingsSection::Appearance, cx),
                "sleep_inactive" => self.sleep_all_inactive_tabs(cx),
                "toggle_pin" => {
                    if let Some(id) = self.state.active_tab {
                        self.toggle_pin_tab(id, cx);
                    }
                }
                "toggle_mute" => {
                    if let Some(id) = self.state.active_tab {
                        self.toggle_mute_tab(id, cx);
                    }
                }
                "toggle_eco" => self.toggle_eco_mode(cx),
                _ => {
                    self.pending_shortcut_action = Some(cmd.to_string());
                }
            },
            PaletteAction::SetTheme(preset) => {
                self.theme_preset = preset;
                self.custom_theme = None;
                self.custom_accent_override = None;
                self.session_dirty = true;
                self.push_toast(
                    ToastSeverity::Info,
                    "Tema aplicado",
                    preset.label(),
                    None,
                    Some(Duration::from_secs(3)),
                    cx,
                );
            }
            PaletteAction::OpenExtPopup(id) => {
                if let Some(ext) = self.extensions.iter().find(|e| e.manifest.id == id).cloned() {
                    if let Some(rel) = ext.manifest.popup {
                        let norm = ext.dir.join(rel).to_string_lossy().replace('\\', "/");
                        self.open_extension_popup_panel(&ext.manifest.name, &format!("file:///{norm}"), cx);
                    }
                }
            }
        }
        cx.notify();
    }

    pub(crate) fn open_find(&mut self, cx: &mut Context<Self>) {
        self.find_open = true;
        self.close_all_popups_except(Some(PopupKind::Find));
        if !self.find_query.is_empty() {
            self.run_find_query(0, cx);
        }
        cx.notify();
    }

    pub(crate) fn close_find(&mut self, cx: &mut Context<Self>) {
        self.find_open = false;
        self.find_active = 0;
        self.find_total = 0;
        if let Some(tid) = self.state.active_tab {
            self.engine.clear_find_highlights(tid);
        }
        cx.notify();
    }

    pub(crate) fn run_find_query(&mut self, delta: i32, cx: &mut Context<Self>) {
        if let Some(tid) = self.state.active_tab {
            self.engine
                .find_in_page(tid, &self.find_query, self.find_case_sensitive, delta);
        }
        cx.notify();
    }

    pub(crate) fn step_find(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.run_find_query(delta, cx);
    }

    pub(crate) fn toggle_pin_tab(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        let mut pinned_now = false;
        if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.pinned = !tab.pinned;
            pinned_now = tab.pinned;
        }
        self.session_dirty = true;
        self.push_toast(
            ToastSeverity::Info,
            if pinned_now { "Pestaña fijada" } else { "Pestaña desfijada" },
            if pinned_now { "Protegida contra cierre accidental y auto-sleep." } else { "Ya puede cerrarse o suspenderse normalmente." },
            None,
            Some(Duration::from_secs(3)),
            cx,
        );
        cx.notify();
    }

    pub(crate) fn toggle_mute_tab(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        let mut muted_now = false;
        let mut vol = 1.0f32;
        if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.is_muted = !tab.is_muted;
            muted_now = tab.is_muted;
            vol = tab.volume;
        }
        self.engine.set_tab_audio(tab_id, vol, muted_now);
        cx.notify();
    }

    pub(crate) fn new_incognito_workspace(&mut self, cx: &mut Context<Self>) {
        self.pending_incognito_window = true;
        cx.notify();
    }

    pub(crate) fn tab_is_incognito(&self, tab_id: TabId) -> bool {
        self.is_incognito_window
            || self
                .state
                .tabs
                .iter()
                .find(|t| t.id == tab_id)
                .is_some_and(|t| {
                    self.state
                        .workspaces
                        .iter()
                        .any(|w| w.id == t.workspace_id && w.incognito)
                })
    }

    pub(crate) fn workspace_ram_mb(&self, ws_id: WorkspaceId) -> (usize, usize, f64) {
        let rows = self.tab_memory_rows();
        let mut live = 0usize;
        let mut sleepy = 0usize;
        let mut total = 0.0f64;
        for (tab, ram_mb, is_live) in rows {
            if tab.workspace_id == ws_id {
                if tab.status == TabStatus::Sleeping {
                    sleepy += 1;
                } else if is_live {
                    live += 1;
                    total += ram_mb;
                }
            }
        }
        (live, sleepy, total)
    }

    pub(crate) fn sleep_workspace_tabs(&mut self, ws_id: WorkspaceId, cx: &mut Context<Self>) {
        let active = self.state.active_tab;
        let split = self.split_tab;
        let targets: Vec<TabId> = self
            .state
            .tabs
            .iter()
            .filter(|t| {
                t.workspace_id == ws_id
                    && Some(t.id) != active
                    && Some(t.id) != split
                    && !self.side_panel_tabs.contains(&t.id)
                    && !t.pinned
                    && !t.is_playing_audio
                    && t.status != TabStatus::Sleeping
            })
            .map(|t| t.id)
            .collect();
        let n = targets.len();
        for tid in targets {
            self.sleep_tab_by_id(tid, cx);
        }
        if n > 0 {
            self.push_toast(
                ToastSeverity::Info,
                "Espacio en reposo",
                format!("{n} pestaña(s) suspendida(s) para ahorrar RAM."),
                None,
                Some(Duration::from_secs(3)),
                cx,
            );
        }
    }

    pub(crate) fn capture_active_png(&mut self, cx: &mut Context<Self>) {
        let Some(tid) = self.state.active_tab else { return };
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let dest = PathBuf::from(&self.downloads_dir).join(format!("zynkn-captura-{ts}.png"));
        self.engine.capture_page_png(tid, dest);
        cx.notify();
    }

    pub(crate) fn export_active_pdf(&mut self, cx: &mut Context<Self>) {
        let Some(tid) = self.state.active_tab else { return };
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let dest = PathBuf::from(&self.downloads_dir).join(format!("zynkn-pagina-{ts}.pdf"));
        self.engine.export_page_pdf(tid, dest);
        cx.notify();
    }

    pub(crate) fn toggle_eco_mode(&mut self, cx: &mut Context<Self>) {
        self.eco_mode = !self.eco_mode;
        if self.eco_mode {
            self.max_live_bg_tabs = self.max_live_bg_tabs.min(3);
            self.auto_sleep_enabled = true;
        }
        self.push_toast(
            ToastSeverity::Info,
            if self.eco_mode { "Eco Mode activado" } else { "Eco Mode desactivado" },
            if self.eco_mode { "TrySuspend() en 15 s y máximo 3 pestañas vivas en fondo." } else { "Tiempos estándar restaurados (45 s)." },
            None,
            Some(Duration::from_secs(4)),
            cx,
        );
        cx.notify();
    }

    pub(crate) fn sleep_inactive_tabs(&mut self, cx: &mut Context<Self>) {
        self.sleep_all_inactive_tabs(cx);
    }

    pub(crate) fn copy_system_diagnostic(&mut self, cx: &mut Context<Self>) {
        let ui_mb = self.state.perf.ui_process_ram_mb;
        let tot_mb = self.state.perf.total_process_tree_ram_mb;
        let report = format!(
            "ZynkN v{}\nOS: {}\nMotor: {}\nGPU WebView2 al arrancar: {}\nEco Mode: {}\nUI RAM priv: {:.1} MB\nTree RAM priv: {:.1} MB ({} procs)\nTabs totales: {} | Suspendidas: {}\nBloqueos Escudo: {}\nFallos ProcessFailed: {}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            zynkn_engine::active_engine_label(),
            self.boot_hardware_accel,
            self.eco_mode,
            ui_mb,
            tot_mb,
            self.state.perf.process_count,
            self.state.tabs.len(),
            self.suspended_tabs.len(),
            self.blocked_requests,
            self.process_failed_count,
        );
        cx.write_to_clipboard(ClipboardItem::new_string(report));
        self.push_toast(
            ToastSeverity::Info,
            "Diagnóstico copiado",
            "Informe técnico listo en el portapapeles.",
            None,
            Some(Duration::from_secs(4)),
            cx,
        );
    }

    pub(crate) fn save_current_snapshot(&mut self, cx: &mut Context<Self>) {
        let name = if self.snapshot_name_input.trim().is_empty() {
            self.current_workspace().1
        } else {
            self.snapshot_name_input.trim().to_string()
        };
        let ws = self.state.active_workspace;
        let tabs: Vec<(String, String, bool)> = self
            .state
            .tabs
            .iter()
            .filter(|t| t.workspace_id == ws && t.url.starts_with("http"))
            .map(|t| (t.title.clone(), t.url.clone(), t.pinned))
            .collect();
        if tabs.is_empty() {
            self.push_toast(ToastSeverity::Warning, "Snapshot vacío", "Abre al menos una web http(s) en este espacio.", None, Some(Duration::from_secs(4)), cx);
            return;
        }
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        self.session_snapshots.insert(0, SessionSnapshot { name: name.clone(), created_at: format!("TS {ts}"), tabs });
        self.snapshot_name_input.clear();
        if let Ok(raw) = serde_json::to_string_pretty(&self.session_snapshots) {
            let _ = std::fs::write(resolve_profile_dir().join("session_snapshots.json"), raw);
        }
        self.push_toast(ToastSeverity::Info, "Snapshot guardado", name, None, Some(Duration::from_secs(4)), cx);
        cx.notify();
    }

    pub(crate) fn restore_snapshot(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(sn) = self.session_snapshots.get(idx).cloned() else { return };
        let ws = self.state.create_workspace(&sn.name, GroupColor::Cyan, false);
        self.state.active_workspace = ws;
        let mut first = None;
        for (title, url, pinned) in sn.tabs {
            let tid = self.state.create_tab(ws, None, &title, &url);
            if let Some(t) = self.state.tabs.iter_mut().find(|t| t.id == tid) {
                t.pinned = pinned;
            }
            if first.is_none() {
                first = Some(tid);
            }
        }
        if let Some(fid) = first {
            let _ = self.state.select_tab(fid);
        }
        self.settings_page = None;
        self.session_dirty = true;
        cx.notify();
    }

    pub(crate) fn delete_snapshot(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.session_snapshots.len() {
            self.session_snapshots.remove(idx);
            if let Ok(raw) = serde_json::to_string_pretty(&self.session_snapshots) {
                let _ = std::fs::write(resolve_profile_dir().join("session_snapshots.json"), raw);
            }
            cx.notify();
        }
    }

    pub(crate) fn save_ai_api_key(&mut self, cx: &mut Context<Self>) {
        let key = self.ai_api_key_input.trim().to_string();
        if key.is_empty() {
            return;
        }
        self.ai_keys_saved.insert(self.ai_provider.clone(), key);
        self.ai_api_key_input.clear();
        match zynkn_engine::vault::save_ai_keys(&resolve_profile_dir(), &self.ai_keys_saved) {
            Ok(()) => {
                self.ai_status = Some(("Clave cifrada y guardada en ai_keys.dpapi".into(), true));
            }
            Err(e) => {
                self.ai_status = Some((format!("Error DPAPI: {e}"), false));
            }
        }
        cx.notify();
    }

    pub(crate) fn run_ai_page_action(&mut self, mode: &str, cx: &mut Context<Self>) {
        if self.is_active_workspace_incognito() {
            self.ai_status = Some(("Bloqueado en espacios Incógnito".into(), false));
            cx.notify();
            return;
        }
        let Some(tid) = self.state.active_tab else { return };
        self.ai_busy = true;
        self.ai_status = Some(("Extrayendo contenido visible…".into(), true));
        self.ai_pending_mode = Some(mode.to_string());
        self.engine.extract_page_text(tid);
        cx.notify();
    }

    pub(crate) fn run_ai_compare_workspace(&mut self, cx: &mut Context<Self>) {
        if self.is_active_workspace_incognito() {
            self.ai_status = Some(("Bloqueado en espacios Incógnito".into(), false));
            cx.notify();
            return;
        }
        let ws = self.state.active_workspace;
        let summary_input: String = self
            .state
            .tabs
            .iter()
            .filter(|t| t.workspace_id == ws)
            .map(|t| format!("- {} ({})", t.title, t.url))
            .collect::<Vec<_>>()
            .join("\n");
        self.spawn_ai_request(
            "Resume y agrupa brevemente en español estas pestañas abiertas del espacio actual.",
            summary_input,
            cx,
        );
    }

    fn spawn_ai_request(&mut self, sys_prompt: &'static str, user_prompt: String, cx: &mut Context<Self>) {
        let prov = self.ai_provider.clone();
        let ep = self.ai_endpoint.clone();
        if prov != "gemini" && prov != "anthropic" && !ep.trim().is_empty() {
            if let Err(msg) = zynkn_core::validate_https_or_local_url(&ep) {
                self.ai_status = Some((msg, false));
                cx.notify();
                return;
            }
        }
        let model = self.ai_model.clone();
        let api_key = self.ai_keys_saved.get(&prov).cloned().unwrap_or_default();
        self.ai_busy = true;
        self.ai_status = Some((format!("Consultando {prov} ({model})…"), true));
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    zynkn_engine::cloud::call_ai_chat(&prov, &ep, &model, &api_key, sys_prompt, &user_prompt)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.ai_busy = false;
                match res {
                    Ok(txt) => {
                        s.ai_response = txt;
                        s.ai_status = Some(("Respuesta completada".into(), true));
                    }
                    Err(e) => {
                        s.ai_status = Some((format!("{e}"), false));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn execute_clear_browsing_data(&mut self, cx: &mut Context<Self>) {
        let mut mask = 0u32;
        if self.clear_mask_cookies { mask |= 1 << 6; } // COOKIES
        if self.clear_mask_cache { mask |= 1 << 4; }   // DISK_CACHE
        if self.clear_mask_storage { mask |= 1 << 1; } // ALL_DOM_STORAGE
        let mut local_cleared = false;
        if self.clear_mask_history {
            mask |= 1 << 7; // BROWSING_HISTORY
            if self.clear_mins == 0 {
                self.history_items.clear();
            } else {
                let cutoff = crate::shell_types::now_unix_secs()
                    .saturating_sub((self.clear_mins as u64) * 60);
                self.history_items.retain(|h| h.visited_at > 0 && h.visited_at < cutoff);
            }
            self.history_selected.clear();
            self.session_dirty = true;
            local_cleared = true;
        }
        if self.clear_mask_downloads {
            let before = self.downloads.len();
            self.downloads.retain(|d| d.is_in_progress);
            if self.downloads.len() != before {
                self.session_dirty = true;
                local_cleared = true;
            }
        }
        if self.clear_mask_perms {
            self.site_permissions.rules.clear();
            self.seen_permissions.clear();
            self.site_permissions.save(&resolve_profile_dir());
            self.engine.set_site_permissions(self.site_permissions.clone());
            local_cleared = true;
        }
        if mask == 0 && !local_cleared {
            self.push_toast(
                ToastSeverity::Warning,
                "Selecciona qué borrar",
                "Marca al menos una categoría.",
                None,
                Some(Duration::from_secs(4)),
                cx,
            );
            return;
        }
        if mask != 0 {
            self.clear_hours = self.clear_mins / 60;
            self.engine.clear_browsing_data_minutes(mask, self.clear_mins);
        } else {
            self.push_toast(
                ToastSeverity::Info,
                "Datos eliminados",
                "Elementos locales eliminados de este dispositivo.",
                None,
                Some(Duration::from_secs(4)),
                cx,
            );
        }
        cx.notify();
    }

    pub(crate) fn set_site_perm(
        &mut self,
        domain: &str,
        kind: &str,
        decision: Option<zynkn_engine::shared::PermissionDecision>,
        cx: &mut Context<Self>,
    ) {
        self.site_permissions.set(domain, kind, decision);
        self.site_permissions.save(&resolve_profile_dir());
        self.engine.set_site_permissions(self.site_permissions.clone());
        cx.notify();
    }

    pub(crate) fn apply_custom_theme(&mut self, cx: &mut Context<Self>) {
        let base = self.theme_preset.palette();
        let bg_root = icons::parse_hex_color(&self.custom_bg_root_in, base.bg_root);
        let bg_panel = icons::parse_hex_color(&self.custom_bg_panel_in, base.bg_panel);
        let acc = icons::parse_hex_color(&self.custom_accent_in, 0x8B7CFF);
        let text_primary = icons::parse_hex_color(&self.custom_text_in, base.text_primary);
        let r = (bg_root >> 16) & 0xFF;
        let g = (bg_root >> 8) & 0xFF;
        let b = bg_root & 0xFF;
        let is_light = (r * 299 + g * 587 + b * 114) / 1000 > 140;
        let pal = ThemePalette {
            bg_root,
            bg_tab_strip: bg_panel,
            bg_address_bar: bg_panel,
            bg_bookmarks: bg_panel,
            bg_panel,
            bg_pill: if is_light { 0xE2E8F0 } else { 0x252834 },
            bg_pill_hover: if is_light { 0xCBD5E1 } else { 0x323646 },
            border_subtle: if is_light { 0xCBD5E1 } else { 0x2D3140 },
            border_strong: if is_light { 0x94A3B8 } else { 0x3F4458 },
            text_primary,
            text_muted: if is_light { 0x475569 } else { 0xA1A7B8 },
            text_dim: if is_light { 0x64748B } else { 0x6F7689 },
            is_light,
        };
        self.custom_theme = Some(pal);
        self.custom_accent_override = Some(acc);
        let payload = serde_json::json!({ "palette": pal, "accent": acc });
        if let Ok(raw) = serde_json::to_string_pretty(&payload) {
            let _ = std::fs::write(resolve_profile_dir().join("custom_theme.json"), raw);
        }
        self.push_toast(ToastSeverity::Info, "Tema personalizado aplicado", "Guardado en custom_theme.json.", None, Some(Duration::from_secs(3)), cx);
        cx.notify();
    }

    pub(crate) fn export_custom_theme_json(&mut self, cx: &mut Context<Self>) {
        let pal = self.effective_palette();
        let acc = self.active_accent_hex();
        let payload = serde_json::json!({ "palette": pal, "accent": acc });
        let dest = PathBuf::from(&self.downloads_dir).join("zynkn-tema-custom.json");
        if let Ok(raw) = serde_json::to_string_pretty(&payload) {
            let _ = std::fs::write(&dest, raw);
            self.push_toast(
                ToastSeverity::Info,
                "Tema exportado",
                dest.to_string_lossy().into_owned(),
                Some(ToastAction::OpenPath(dest.to_string_lossy().into_owned())),
                Some(Duration::from_secs(6)),
                cx,
            );
        }
    }

    pub(crate) fn import_custom_theme_json(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_os = "windows")]
        {
            cx.spawn(async move |this, cx| {
                let path = cx
                    .background_executor()
                    .spawn(async move {
                        win_dialogs::pick_file_native("Importar tema JSON", "JSON", "*.json")
                            .unwrap_or_default()
                    })
                    .await;
                if path.is_empty() {
                    return;
                }
                let _ = this.update(cx, |s, cx| {
                    if let Ok(raw) = std::fs::read_to_string(&path) {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
                            if let Some(pal) = v.get("palette").and_then(|p| serde_json::from_value::<ThemePalette>(p.clone()).ok()) {
                                let acc = v.get("accent").and_then(|a| a.as_u64()).map(|a| a as u32);
                                s.custom_theme = Some(pal);
                                s.custom_accent_override = acc;
                                s.custom_bg_root_in = format!("#{:06x}", pal.bg_root);
                                s.custom_bg_panel_in = format!("#{:06x}", pal.bg_panel);
                                s.custom_text_in = format!("#{:06x}", pal.text_primary);
                                if let Some(a) = acc { s.custom_accent_in = format!("#{:06x}", a); }
                                let _ = std::fs::write(resolve_profile_dir().join("custom_theme.json"), raw);
                                s.push_toast(ToastSeverity::Info, "Tema importado", "Aplicado en vivo.", None, Some(Duration::from_secs(4)), cx);
                                cx.notify();
                            }
                        }
                    }
                });
            })
            .detach();
        }
    }

    pub(crate) fn reset_custom_theme(&mut self, cx: &mut Context<Self>) {
        self.custom_theme = None;
        self.custom_accent_override = None;
        let _ = std::fs::remove_file(resolve_profile_dir().join("custom_theme.json"));
        cx.notify();
    }

    pub(crate) fn sync_remote_extensions_catalog(&mut self, cx: &mut Context<Self>) {
        let base = self.sync_server_url.clone();
        self.ext_status_msg = Some(("Consultando catálogo remoto…".into(), true));
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { zynkn_engine::cloud::fetch_remote_extensions_catalog(&base) })
                .await;
            let _ = this.update(cx, |s, cx| {
                match res {
                    Ok(list) => {
                        let n = list.len();
                        s.ext_status_msg = Some((format!("Catálogo sincronizado ({n} en servidor + 20 locales verificadas)."), true));
                    }
                    Err(_) => {
                        s.ext_status_msg = Some(("Sin conexión al servidor remoto: usando catálogo local verificado (20 apps).".into(), true));
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn handle_sys_ai_theme_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let target: Option<&mut String> = match self.settings_page {
            Some(_) if self.active_sys_field == 22 => Some(&mut self.settings_search),
            Some(SettingsSection::System) if self.active_sys_field == 1 => Some(&mut self.snapshot_name_input),
            Some(SettingsSection::Downloads) if self.active_sys_field == 20 => Some(&mut self.downloads_search),
            Some(SettingsSection::History) if self.active_sys_field == 21 => Some(&mut self.history_search),
            Some(SettingsSection::Ai) => match self.active_sys_field {
                2 => Some(&mut self.ai_model),
                3 => Some(&mut self.ai_endpoint),
                4 => Some(&mut self.ai_api_key_input),
                5 => Some(&mut self.ai_prompt_input),
                _ => None,
            },
            Some(SettingsSection::Appearance) => match self.custom_theme_field {
                1 => Some(&mut self.custom_bg_root_in),
                2 => Some(&mut self.custom_bg_panel_in),
                3 => Some(&mut self.custom_accent_in),
                4 => Some(&mut self.custom_text_in),
                _ => None,
            },
            _ => None,
        };
        let Some(buf) = target else { return false };
        let key = ev.keystroke.key.as_str();
        if key == "backspace" {
            buf.pop();
            cx.notify();
            return true;
        }
        if key == "enter" {
            match self.settings_page {
                Some(SettingsSection::System) => self.save_current_snapshot(cx),
                Some(SettingsSection::Ai) if self.active_sys_field == 5 => self.run_ai_page_action("ask", cx),
                Some(SettingsSection::Ai) if self.active_sys_field == 4 => self.save_ai_api_key(cx),
                Some(SettingsSection::Appearance) => self.apply_custom_theme(cx),
                _ => {}
            }
            return true;
        }
        if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.alt {
            if let Some(ch) = &ev.keystroke.key_char {
                if ch.chars().all(|c| !c.is_control()) {
                    buf.push_str(ch);
                    cx.notify();
                    return true;
                }
            }
        }
        false
    }

    pub(crate) fn toggle_reader_mode(&mut self, cx: &mut Context<Self>) {
        let Some(tab_id) = self.state.active_tab else {
            return;
        };
        let url = self
            .state
            .active_tab()
            .map(|t| t.url.clone())
            .unwrap_or_default();
        if url.starts_with("file://") || url.starts_with("zynkn://") {
            self.push_toast(
                ToastSeverity::Info,
                "Modo Lectura",
                "Ábrelo sobre cualquier artículo web http(s).",
                None,
                Some(Duration::from_secs(3)),
                cx,
            );
            return;
        }
        self.engine
            .execute_js(tab_id, zynkn_engine::reader_mode::build_reader_mode_toggle_js());
        cx.notify();
    }

    pub(crate) fn autofill_active_tab(&mut self, entry_id: u64, cx: &mut Context<Self>) {
        if self.vault_master_enabled && !self.vault_unlocked {
            self.push_toast(
                ToastSeverity::Warning,
                "Bóveda bloqueada",
                "Desbloquea la bóveda con tu contraseña maestra primero.",
                None,
                Some(Duration::from_secs(4)),
                cx,
            );
            return;
        }
        let Some(tab) = self.state.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let url = tab.url.clone();
        let Some(entry) = self.vault_entries.iter().find(|e| e.id == entry_id).cloned() else {
            return;
        };
        if !zynkn_engine::vault::exact_https_origin_matches(&url, &entry.site) {
            self.push_toast(
                ToastSeverity::Warning,
                "Autocompletado bloqueado",
                "Solo permitido en HTTPS con coincidencia exacta de dominio.",
                None,
                Some(Duration::from_secs(4)),
                cx,
            );
            return;
        }
        self.vault_last_activity = Instant::now();
        let js = zynkn_engine::vault::build_autofill_js(&entry.username, &entry.password);
        self.engine.execute_js(tab_id, &js);
        self.push_toast(
            ToastSeverity::Info,
            "Credencial rellenada",
            format!("Usuario: {}", entry.username),
            None,
            Some(Duration::from_secs(3)),
            cx,
        );
        cx.notify();
    }

    pub(crate) fn export_qr_svg(&mut self, url: &str, cx: &mut Context<Self>) {
        let Some(qr) = zynkn_core::qr::QrCode::encode_bytes(url.as_bytes()) else {
            self.push_toast(
                ToastSeverity::Warning,
                "QR no disponible",
                "URL demasiado larga para QR compacto (máx. 134 bytes).",
                None,
                Some(Duration::from_secs(4)),
                cx,
            );
            return;
        };
        let svg = qr.to_svg("#0E0F12", "#FFFFFF");
        let dir = resolve_profile_dir().join("exports");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("zynkn-qr.svg");
        if std::fs::write(&path, svg).is_ok() {
            let p_str = path.to_string_lossy().to_string();
            crate::settings_view::open_path_in_shell(&p_str);
            self.push_toast(
                ToastSeverity::Info,
                "QR SVG guardado",
                "Guardado offline en exports/zynkn-qr.svg",
                None,
                Some(Duration::from_secs(4)),
                cx,
            );
        }
        cx.notify();
    }

    pub(crate) fn export_beta_report(&mut self, cx: &mut Context<Self>) {
        let log_lines: Vec<String> = std::fs::read_to_string(error_log_path())
            .unwrap_or_default()
            .lines()
            .map(|s| s.to_string())
            .collect();
        let sleeping = self
            .state
            .tabs
            .iter()
            .filter(|t| t.status == TabStatus::Sleeping)
            .count();
        let report = zynkn_engine::shared::sanitize_beta_report(
            env!("CARGO_PKG_VERSION"),
            zynkn_engine::active_engine_label(),
            std::env::consts::OS,
            self.boot_hardware_accel,
            self.network_cfg.doh_provider.label(),
            self.state.perf.ui_process_ram_mb,
            self.state.perf.total_process_tree_ram_mb,
            self.state.perf.process_count,
            self.state.tabs.len(),
            sleeping,
            self.blocked_requests,
            self.process_failed_count,
            &log_lines,
        );
        let dir = resolve_profile_dir().join("logs");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("zynkn-beta-report.txt");
        if std::fs::write(&path, report).is_ok() {
            let p_str = path.to_string_lossy().to_string();
            crate::settings_view::open_path_in_shell(&p_str);
            self.push_toast(
                ToastSeverity::Info,
                "Reporte beta exportado",
                "Sin URLs, historial, correos, tokens ni contraseñas.",
                None,
                Some(Duration::from_secs(5)),
                cx,
            );
        }
        cx.notify();
    }

    pub(crate) fn set_workspace_container_label(
        &mut self,
        ws_id: WorkspaceId,
        raw_label: &str,
        cx: &mut Context<Self>,
    ) {
        let slug = zynkn_core::sanitize_container_slug(raw_label);
        self.state.set_workspace_container(ws_id, &slug);
        self.ws_editing_container = None;
        self.ws_container_input.clear();
        let ids: Vec<TabId> = self
            .state
            .tabs
            .iter()
            .filter(|t| t.workspace_id == ws_id && !self.engine.has_live_browser(t.id))
            .map(|t| t.id)
            .collect();
        for tid in ids {
            self.engine.set_tab_container(tid, &slug);
        }
        self.session_dirty = true;
        let msg = if slug.is_empty() {
            "Perfil compartido (estándar)".to_string()
        } else {
            format!("Etiqueta aislada '{slug}' guardada (aplica a pestañas nuevas).")
        };
        self.push_toast(
            ToastSeverity::Info,
            "Contenedor actualizado",
            msg,
            None,
            Some(Duration::from_secs(4)),
            cx,
        );
        cx.notify();
    }

    pub(crate) fn save_ws_container_edit(&mut self, cx: &mut Context<Self>) {
        if let Some(ws_id) = self.ws_editing_container {
            let raw = self.ws_container_input.clone();
            self.set_workspace_container_label(ws_id, &raw, cx);
        }
    }

    pub(crate) fn needs_gpu_restart(&self) -> bool {
        self.network_cfg.hardware_acceleration != self.boot_hardware_accel
    }

    pub(crate) fn needs_doh_restart(&self) -> bool {
        self.network_cfg.doh_provider != self.boot_doh_provider
    }

    pub(crate) fn needs_proxy_restart(&self) -> bool {
        self.network_cfg.proxy_url.trim() != self.boot_proxy_url.trim()
    }

    pub(crate) fn needs_chrome_ext_restart(&self) -> bool {
        self.network_cfg.chrome_extensions_enabled != self.boot_chrome_extensions_enabled
    }

    pub(crate) fn pending_restart_reasons(&self) -> Vec<&'static str> {
        let mut r = Vec::new();
        if self.needs_gpu_restart() {
            r.push("Aceleración GPU");
        }
        if self.needs_doh_restart() {
            r.push("DNS sobre HTTPS");
        }
        if self.needs_proxy_restart() {
            r.push("Proxy");
        }
        if self.needs_chrome_ext_restart() {
            r.push("Extensiones de Chrome");
        }
        r
    }

    pub(crate) fn needs_engine_restart(&self) -> bool {
        self.needs_gpu_restart()
            || self.needs_doh_restart()
            || self.needs_proxy_restart()
            || self.needs_chrome_ext_restart()
    }

    pub(crate) fn push_toast(
        &mut self,
        severity: ToastSeverity,
        title: impl Into<String>,
        body: impl Into<String>,
        action: Option<ToastAction>,
        ttl: Option<Duration>,
        cx: &mut Context<Self>,
    ) {
        let title_s = title.into();
        let body_s = body.into();
        // Replace identical active toast instead of stacking duplicates
        self.toasts.retain(|t| !(t.title == title_s && t.body == body_s));
        let id = self.next_toast_id;
        self.next_toast_id += 1;
        self.toasts.push(ToastItem {
            id,
            severity,
            title: title_s,
            body: body_s,
            action,
            expires_at: ttl.map(|d| Instant::now() + d),
            ttl_secs: ttl.map(|d| d.as_secs_f32()).unwrap_or(0.0),
        });
        while self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
        cx.notify();
    }

    pub(crate) fn dismiss_toast(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|t| t.id != id);
        cx.notify();
    }

    pub(crate) fn trigger_toast_action(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(pos) = self.toasts.iter().position(|t| t.id == id) else {
            return;
        };
        let action = self.toasts.remove(pos).action;
        match action {
            Some(ToastAction::RestartNow) => self.request_restart(cx),
            Some(ToastAction::EnableGpuAndRestart) => {
                self.network_cfg.hardware_acceleration = true;
                self.network_cfg.save(&resolve_profile_dir());
                self.request_restart(cx);
            }
            Some(ToastAction::ReloadTab(tid)) => {
                self.engine.reload(tid);
                cx.notify();
            }
            Some(ToastAction::UndoCloseTab) => {
                if let Some((ws, title, url)) = self.closed_tabs_stack.pop() {
                    let tid = self.state.create_tab(ws, None, &title, &url);
                    self.state.active_workspace = ws;
                    let _ = self.state.select_tab(tid);
                    self.omnibox_text = self.display_url_for_omnibox(&url);
                    cx.notify();
                }
            }
            Some(ToastAction::OpenPath(p)) => {
                let _ = std::process::Command::new("explorer").arg(format!("/select,{p}")).spawn();
            }
            Some(ToastAction::OpenUpdates) => {
                self.open_settings_section(SettingsSection::Updates, cx);
            }
            None => cx.notify(),
        }
    }

    pub(crate) fn request_restart(&mut self, cx: &mut Context<Self>) {
        if self.shutting_down {
            return;
        }
        self.network_cfg.save(&resolve_profile_dir());
        self.pending_restart = true;
        self.begin_close(cx);
    }

    pub(crate) fn toggle_side_panel_app(
        &mut self,
        label: &str,
        url: &str,
        cx: &mut Context<Self>,
    ) {
        let target_dom = extract_domain(url).to_lowercase();
        if let Some(cur_id) = self.side_panel_tab {
            let cur_dom = self
                .state
                .tabs
                .iter()
                .find(|t| t.id == cur_id)
                .map(|t| extract_domain(&t.url).to_lowercase())
                .unwrap_or_default();
            if cur_dom == target_dom {
                self.close_side_panel(cx);
                return;
            }
            if self.side_panel_sleep_on_close {
                self.close_side_panel(cx);
            }
        }
        if let Some(existing_id) = self
            .side_panel_tabs
            .iter()
            .copied()
            .find(|&id| {
                self.state
                    .tabs
                    .iter()
                    .find(|t| t.id == id)
                    .is_some_and(|t| extract_domain(&t.url).to_lowercase() == target_dom)
            })
        {
            self.side_panel_tab = Some(existing_id);
        } else {
            let ws = self.state.active_workspace;
            let new_id = self.state.create_tab(ws, None, label, url);
            self.side_panel_tabs.insert(new_id);
            self.side_panel_tab = Some(new_id);
        }
        self.settings_page = None;
        self.glance_active = false;
        self.close_all_popups_except(None);
        cx.notify();
    }

    fn set_tooltip(&mut self, text: &'static str, _x: f32, y: f32, cx: &mut Context<Self>) {
        // Anchor tooltip cleanly to actual OS cursor X divided by scale — zero hardcoded offsets!
        let real_x = self
            .parent_handle
            .and_then(cursor_client_pos)
            .map(|(cx_px, _)| cx_px as f32 / self.last_scale.max(1.0))
            .unwrap_or(_x);
        self.tooltip = Some(TooltipState {
            text: text.to_string(),
            x: real_x,
            y,
            since: Instant::now(),
        });
        cx.notify();
    }

    pub(crate) fn create_group_with_tab(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        let ws = self.state.active_workspace;
        let color = self.current_accent_color();
        let next_num = self
            .state
            .groups
            .iter()
            .filter(|g| g.workspace_id == ws)
            .count()
            + 1;
        let gid = self.state.create_group(ws, &format!("Grupo {next_num}"), color);
        if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.group_id = Some(gid);
        }
        cx.notify();
    }

    pub(crate) fn move_tab_to_group(
        &mut self,
        tab_id: TabId,
        group_id: Option<TabGroupId>,
        cx: &mut Context<Self>,
    ) {
        if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.group_id = group_id;
        }
        cx.notify();
    }

    pub(crate) fn sleep_tab_by_id(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        self.engine.close_tab(tab_id);
        if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.status = TabStatus::Sleeping;
            tab.is_playing_audio = false;
            tab.media.playing = false;
        }
        cx.notify();
    }

    pub(crate) fn close_other_tabs(
        &mut self,
        keep_id: TabId,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let ws = self.state.active_workspace;
        let to_close: Vec<TabId> = self
            .state
            .tabs
            .iter()
            .filter(|t| {
                t.workspace_id == ws
                    && t.id != keep_id
                    && !self.side_panel_tabs.contains(&t.id)
            })
            .map(|t| t.id)
            .collect();
        for tid in to_close {
            self.close_tab(tid, window, cx);
        }
        cx.notify();
    }

    pub(crate) fn pick_downloads_folder(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_os = "windows")]
        {
            let cur = self.downloads_dir.clone();
            cx.spawn(async move |this, cx| {
                let picked = cx
                    .background_executor()
                    .spawn(async move {
                        win_dialogs::pick_folder_native(
                            "Seleccionar carpeta de descargas",
                            Some(&cur),
                        )
                        .ok()
                    })
                    .await;
                if let Some(dir) = picked {
                    let _ = this.update(cx, |s, cx| {
                        s.downloads_dir = dir.clone();
                        s.engine.set_downloads_dir(PathBuf::from(&dir));
                        cx.notify();
                    });
                }
            })
            .detach();
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = cx;
        }
    }

    fn clear_tooltip(&mut self, text: &'static str, cx: &mut Context<Self>) {
        if self.tooltip.as_ref().is_some_and(|t| t.text == text) {
            self.tooltip = None;
            cx.notify();
        }
    }

    fn handle_tab_drag_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((drag_id, start_x, start_y)) = self.dragging_tab else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) && !is_left_mouse_down() {
            self.dragging_tab = None;
            self.drag_moved = false;
            cx.notify();
            return;
        }
        let mx = f32::from(event.position.x);
        let my = f32::from(event.position.y);
        self.drag_last_x = mx;
        self.drag_last_y = my;
        if (mx - start_x).abs() > 6.0 || (my - start_y).abs() > 6.0 {
            self.drag_moved = true;
        }
        let mut new_start_x = start_x;
        if my <= TAB_STRIP_HEIGHT + 24.0 && (mx - start_x).abs() > (self.current_tab_w * 0.55).max(32.0) {
            if let Some(cur_idx) = self.state.tabs.iter().position(|t| t.id == drag_id) {
                let ws = self.state.tabs[cur_idx].workspace_id;
                let step = self.current_tab_w + 5.0;
                let dir: isize = if mx > start_x { 1 } else { -1 };
                let target_pos = (cur_idx as isize + dir).max(0) as usize;
                if let Some(target_tab) = self.state.tabs.get(target_pos) {
                    if target_tab.workspace_id == ws
                        && !self.side_panel_tabs.contains(&target_tab.id)
                    {
                        // Adopt the target's group so dragging a tab INTO or OUT OF a folder works seamlessly!
                        let target_group = target_tab.group_id;
                        self.state.tabs[cur_idx].group_id = target_group;
                        self.state.tabs.swap(cur_idx, target_pos);
                        new_start_x = start_x + dir as f32 * step;
                    }
                }
            }
        }
        self.dragging_tab = Some((drag_id, new_start_x, start_y));
        if self.drag_moved {
            cx.notify();
        }
    }

    fn handle_tab_drag_end(
        &mut self,
        event: &gpui::MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((drag_id, _start_x, start_y)) = self.dragging_tab.take() else {
            return;
        };
        let was_moved = self.drag_moved;
        self.drag_moved = false;
        let my = f32::from(event.position.y);
        if was_moved && ((my - start_y) > 48.0 && my > TAB_STRIP_HEIGHT + 20.0 || my < -18.0) {
            let (sx, sy) = cursor_screen_pos().unwrap_or((160, 100));
            self.detach_tab_to_window(drag_id, sx, sy, window, cx);
        }
        cx.notify();
    }

    fn detach_tab_to_window(
        &mut self,
        drag_id: TabId,
        screen_x: i32,
        screen_y: i32,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let tab_info = self
            .state
            .tabs
            .iter()
            .find(|t| t.id == drag_id)
            .map(|t| (t.url.clone(), t.title.clone()));
        let Some((url, title)) = tab_info else {
            return;
        };
        let (_, _, accent, _) = self.current_workspace();
        let launcher = self.engine.detached_launcher();
        let app_icon = self.app_icon_image.clone();
        let new_tab_id = TabId(
            900_000 + drag_id.0 + (Instant::now().elapsed().subsec_nanos() as u64 % 9_999),
        );
        let scale = window.scale_factor().max(1.0);
        let lx = ((screen_x as f32 / scale) - 220.0).max(20.0);
        let ly = ((screen_y as f32 / scale) - 24.0).max(20.0);
        let pop_bounds = Bounds::new(point(px(lx), px(ly)), size(px(1140.0), px(740.0)));
        let opts = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(pop_bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("ZynkN".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            focus: true,
            show: true,
            ..Default::default()
        };
        let _ = cx.open_window(opts, move |win, cx| {
            let view = cx.new(|cx| {
                DetachedBrowserWindow::new(launcher, new_tab_id, url, title, accent, app_icon, cx)
            });
            let weak_det = view.downgrade();
            win.on_window_should_close(cx, move |_, cx| {
                if let Some(v) = weak_det.upgrade() {
                    v.update(cx, |w, _| w.close_browser());
                }
                true
            });
            view
        });
        cx.activate(true);
        let visible_count = self
            .state
            .tabs
            .iter()
            .filter(|t| !self.side_panel_tabs.contains(&t.id))
            .count();
        if visible_count > 1 {
            self.close_tab(drag_id, window, cx);
        }
    }

    fn drag_offset_for(&self, tab_id: TabId) -> Option<(f32, f32, bool)> {
        let (drag_id, start_x, start_y) = self.dragging_tab?;
        if drag_id != tab_id || !self.drag_moved {
            return None;
        }
        let dx = self.drag_last_x - start_x;
        let dy = self.drag_last_y - start_y;
        let tear_ready = dy > 48.0 && self.drag_last_y > TAB_STRIP_HEIGHT + 20.0;
        Some((dx, dy, tear_ready))
    }

    pub(crate) fn delete_workspace_by_id(
        &mut self,
        ws_id: WorkspaceId,
        cx: &mut Context<Self>,
    ) {
        if let Ok(removed_tabs) = self.state.delete_workspace(ws_id) {
            for tid in removed_tabs {
                self.engine.close_tab(tid);
                self.mru_tabs.retain(|&id| id != tid);
                self.tab_thumbnails.remove(&tid);
                self.tab_heap_metrics.remove(&tid);
                self.tab_bounds_x.remove(&tid);
                if self.split_tab == Some(tid) {
                    self.split_tab = None;
                }
                if self.side_panel_tab == Some(tid) {
                    self.side_panel_tab = None;
                }
                self.side_panel_tabs.remove(&tid);
            }
            if let Some(tab) = self.state.active_tab() {
                self.omnibox_text = self.display_url_for_omnibox(&tab.url);
                let len = self.omnibox_text.chars().count();
                self.omnibox_anchor = len;
                self.omnibox_cursor = len;
            }
            self.save_session_if_changed();
            cx.notify();
        }
    }

    pub(crate) fn palette(&self) -> ThemePalette {
        self.effective_palette()
    }

    pub(crate) fn close_side_panel(&mut self, cx: &mut Context<Self>) {
        if let Some(tid) = self.side_panel_tab.take() {
            if self.side_panel_sleep_on_close || self.ext_popup_active || self.glance_active {
                self.engine.close_tab(tid);
                self.side_panel_tabs.remove(&tid);
                let _ = self.state.close_tab(tid);
            }
        }
        self.glance_active = false;
        self.ext_popup_active = false;
        cx.notify();
    }

    pub(crate) fn adjust_side_panel_width(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.side_panel_width = (self.side_panel_width + delta).clamp(300.0, 820.0);
        self.session_dirty = true;
        cx.notify();
    }

    pub(crate) fn theme_slug(&self) -> &'static str {
        match self.theme_preset {
            ThemePreset::ObsidianOled => "oled",
            ThemePreset::NordAurora => "nord",
            ThemePreset::CatppuccinMocha => "catppuccin",
            ThemePreset::SolarizedDaylight => "daylight",
            ThemePreset::CyberViolet => "cyber",
            ThemePreset::MidnightCosmic => "midnight",
        }
    }

    pub(crate) fn open_extensions_store(&mut self, cx: &mut Context<Self>) {
        self.ext_tab = 1;
        self.ext_status_msg = None;
        self.open_settings_section(SettingsSection::Extensions, cx);
    }

    pub(crate) fn install_store_extension(&mut self, id: &str, cx: &mut Context<Self>) {
        let dir = self.engine.extensions_dir();
        match zynkn_engine::extensions::install_catalog_extension(&dir, id) {
            Ok(m) => {
                self.disabled_extensions.remove(&m.id);
                self.engine
                    .set_disabled_extensions(self.disabled_extensions.clone());
                self.extensions = self.engine.reload_extensions();
                self.ext_status_msg = Some((format!("Instalada: {}", m.name), true));
                self.session_dirty = true;
                self.push_toast(
                    ToastSeverity::Info,
                    "Extensión instalada",
                    format!("{} lista en el botón Puzzle.", m.name),
                    None,
                    Some(Duration::from_secs(4)),
                    cx,
                );
            }
            Err(e) => {
                self.ext_status_msg = Some((e, false));
            }
        }
        cx.notify();
    }

    pub(crate) fn uninstall_ext(&mut self, id: &str, cx: &mut Context<Self>) {
        let dir = self.engine.extensions_dir();
        match zynkn_engine::extensions::uninstall_extension(&dir, id) {
            Ok(()) => {
                self.disabled_extensions.remove(id);
                self.engine
                    .set_disabled_extensions(self.disabled_extensions.clone());
                self.extensions = self.engine.reload_extensions();
                self.ext_status_msg = Some(("Extensión eliminada.".to_string(), true));
                self.session_dirty = true;
            }
            Err(e) => {
                self.ext_status_msg = Some((e, false));
            }
        }
        cx.notify();
    }

    pub(crate) fn handle_ext_input_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        if key == "enter" {
            if self.ext_active_field == 1 && !self.ext_import_url.trim().is_empty() {
                self.import_userscript_url(cx);
            }
            return;
        }
        let target = if self.ext_active_field == 1 {
            &mut self.ext_import_url
        } else {
            &mut self.ext_search
        };
        if key == "backspace" {
            target.pop();
        } else if let Some(ch) = &event.keystroke.key_char {
            if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                target.push_str(ch);
            }
        }
        cx.notify();
    }

    pub(crate) fn import_userscript_url(&mut self, cx: &mut Context<Self>) {
        let url = self.ext_import_url.trim().to_string();
        if url.is_empty() {
            return;
        }
        let dir = self.engine.extensions_dir();
        self.ext_status_msg = Some(("Descargando script…".to_string(), true));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let body = zynkn_engine::cloud::fetch_url_text(&url)
                        .map_err(|e| e.to_string())?;
                    let hint = url.rsplit('/').next().unwrap_or("script.user.js");
                    if url.to_ascii_lowercase().ends_with(".css") {
                        zynkn_engine::extensions::install_usercss(&dir, hint, &body)
                    } else {
                        zynkn_engine::extensions::install_userscript(&dir, hint, &body)
                    }
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                match res {
                    Ok(m) => {
                        s.extensions = s.engine.reload_extensions();
                        s.ext_import_url.clear();
                        s.ext_status_msg =
                            Some((format!("Userscript instalado: {}", m.name), true));
                        s.ext_tab = 0;
                        s.session_dirty = true;
                    }
                    Err(e) => {
                        s.ext_status_msg = Some((e, false));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn import_userscript_file_dialog(&mut self, cx: &mut Context<Self>) {
        #[cfg(target_os = "windows")]
        {
            cx.spawn(async move |this, cx| {
                let picked = cx
                    .background_executor()
                    .spawn(async move {
                        win_dialogs::pick_file_native(
                            "Importar userscript o estilo",
                            "Userscripts y estilos",
                            "*.user.js;*.js;*.user.css;*.css",
                        )
                        .ok()
                    })
                    .await;
                let Some(file_path) = picked else {
                    return;
                };
                let loaded = cx
                    .background_executor()
                    .spawn(async move {
                        let body = std::fs::read_to_string(&file_path).map_err(|e| e.to_string())?;
                        let hint = std::path::Path::new(&file_path)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("script.user.js")
                            .to_string();
                        let is_css = file_path.to_ascii_lowercase().ends_with(".css");
                        let meta = zynkn_engine::extensions::parse_userscript_header(&body);
                        Ok::<_, String>((hint, body, meta, is_css))
                    })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    match loaded {
                        Ok(tuple) => {
                            s.pending_userscript = Some(tuple);
                            s.ext_tab = 0;
                            s.ext_status_msg = Some((
                                "Revisa los permisos solicitados antes de instalar.".to_string(),
                                true,
                            ));
                        }
                        Err(e) => s.ext_status_msg = Some((e, false)),
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = cx;
        }
    }

    pub(crate) fn open_extension_popup_panel(
        &mut self,
        title: &str,
        popup_url: &str,
        cx: &mut Context<Self>,
    ) {
        self.close_side_panel(cx);
        let themed_url = if popup_url.contains("theme=") {
            popup_url.to_string()
        } else {
            let sep = if popup_url.contains('?') { '&' } else { '?' };
            format!("{popup_url}{sep}theme={}", self.theme_slug())
        };
        let ws = self.state.active_workspace;
        let tid = self.state.create_tab(ws, None, title, &themed_url);
        self.side_panel_tabs.insert(tid);
        self.side_panel_tab = Some(tid);
        self.glance_active = false;
        self.ext_popup_active = true;
        self.settings_page = None;
        cx.notify();
    }

    pub(crate) fn toggle_extension(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.disabled_extensions.contains(id) {
            self.disabled_extensions.remove(id);
        } else {
            self.disabled_extensions.insert(id.to_string());
        }
        self.engine
            .set_disabled_extensions(self.disabled_extensions.clone());
        self.session_dirty = true;
        cx.notify();
    }

    pub(crate) fn add_dock_app_custom(
        &mut self,
        label: &str,
        raw_url: &str,
        cx: &mut Context<Self>,
    ) {
        let mut url = raw_url.trim().to_string();
        if url.is_empty() {
            return;
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            url = format!("https://{url}");
        }
        let clean_label = if label.trim().is_empty() {
            extract_domain(&url)
                .split('.')
                .next()
                .unwrap_or("App")
                .to_string()
        } else {
            label.trim().to_string()
        };
        let palette = [0xE1306C, 0x25D366, 0x9146FF, 0x22D3EE, 0xFBBF24, 0x8B7CFF];
        let color = palette[self.dock_apps.len() % palette.len()];
        self.dock_apps.push(DockApp {
            label: clean_label,
            url,
            color,
        });
        self.dock_new_label.clear();
        self.dock_new_url.clear();
        self.session_dirty = true;
        self.force_save_session();
        cx.notify();
    }

    pub(crate) fn handle_dock_form_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        if key == "tab" {
            self.dock_active_field = (self.dock_active_field + 1) % 2;
            cx.notify();
            return;
        }
        if key == "enter" {
            let l = self.dock_new_label.clone();
            let u = self.dock_new_url.clone();
            self.add_dock_app_custom(&l, &u, cx);
            return;
        }
        let target = if self.dock_active_field == 0 {
            &mut self.dock_new_label
        } else {
            &mut self.dock_new_url
        };
        if key == "backspace" {
            target.pop();
        } else if let Some(ch) = &event.keystroke.key_char {
            if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                target.push_str(ch);
            }
        }
        cx.notify();
    }

    pub(crate) fn handle_proxy_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        if key == "enter" {
            self.network_cfg.proxy_url = self.proxy_input.trim().to_string();
            self.network_cfg.save(&resolve_profile_dir());
            cx.notify();
            return;
        }
        if key == "backspace" {
            self.proxy_input.pop();
        } else if let Some(ch) = &event.keystroke.key_char {
            if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                self.proxy_input.push_str(ch);
            }
        }
        cx.notify();
    }

    pub(crate) fn refresh_warp_status(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let st = cx
                .background_executor()
                .spawn(async move { detect_cloudflare_warp() })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.warp_status = st;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn current_zoom_pct(&self) -> u32 {
        let dom = self
            .state
            .active_tab()
            .map(|t| extract_domain(&t.url).to_lowercase())
            .unwrap_or_default();
        let factor = self.zoom_by_domain.get(&dom).copied().unwrap_or(1.0);
        (factor * 100.0).round() as u32
    }

    pub(crate) fn adjust_zoom(&mut self, dir: i32, cx: &mut Context<Self>) {
        const STEPS: &[f64] = &[0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
        let Some(tab) = self.state.active_tab().cloned() else {
            return;
        };
        let dom = extract_domain(&tab.url).to_lowercase();
        let cur = self.zoom_by_domain.get(&dom).copied().unwrap_or(1.0);
        let mut idx = STEPS
            .iter()
            .enumerate()
            .min_by(|a, b| (a.1 - cur).abs().total_cmp(&(b.1 - cur).abs()))
            .map(|(i, _)| i)
            .unwrap_or(5);
        if dir > 0 {
            idx = (idx + 1).min(STEPS.len() - 1);
        } else if dir < 0 {
            idx = idx.saturating_sub(1);
        }
        let next = STEPS[idx];
        if (next - 1.0).abs() < 0.01 {
            self.zoom_by_domain.remove(&dom);
        } else {
            self.zoom_by_domain.insert(dom, next);
        }
        self.engine.set_zoom_factor(tab.id, next);
        self.session_dirty = true;
        cx.notify();
    }

    pub(crate) fn reset_zoom(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.state.active_tab().cloned() else {
            return;
        };
        let dom = extract_domain(&tab.url).to_lowercase();
        self.zoom_by_domain.remove(&dom);
        self.engine.set_zoom_factor(tab.id, 1.0);
        self.session_dirty = true;
        cx.notify();
    }

    pub(crate) fn group_tabs_by_domain(&mut self, cx: &mut Context<Self>) {
        let ws = self.state.active_workspace;
        let mut counts: HashMap<String, Vec<TabId>> = HashMap::new();
        for t in &self.state.tabs {
            if t.workspace_id == ws && !self.side_panel_tabs.contains(&t.id) {
                let d = extract_domain(&t.url);
                if d.starts_with("zynkn://") || d == "Archivo local" {
                    continue;
                }
                counts.entry(d).or_default().push(t.id);
            }
        }
        let palette = [
            GroupColor::Iris,
            GroupColor::Cyan,
            GroupColor::Emerald,
            GroupColor::Amber,
            GroupColor::Rose,
        ];
        let mut idx = 0usize;
        for (dom, ids) in counts {
            if ids.len() < 2 {
                continue;
            }
            let short = dom.split('.').next().unwrap_or(&dom);
            let mut chars = short.chars();
            let title = match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => dom.clone(),
            };
            let gid = if let Some(existing) = self
                .state
                .groups
                .iter()
                .find(|g| g.workspace_id == ws && g.name.eq_ignore_ascii_case(&title))
            {
                existing.id
            } else {
                let g = self.state.create_group(ws, &title, palette[idx % palette.len()]);
                idx += 1;
                g
            };
            for tid in ids {
                if let Some(t) = self.state.tabs.iter_mut().find(|t| t.id == tid) {
                    t.group_id = Some(gid);
                }
            }
        }
        self.session_dirty = true;
        cx.notify();
    }

    pub(crate) fn close_duplicate_tabs(&mut self, window: &Window, cx: &mut Context<Self>) {
        let ws = self.state.active_workspace;
        let mut seen = HashSet::new();
        let mut dups = Vec::new();
        for t in &self.state.tabs {
            if t.workspace_id == ws && !self.side_panel_tabs.contains(&t.id) {
                if !seen.insert(t.url.trim().to_lowercase()) {
                    dups.push(t.id);
                }
            }
        }
        for tid in dups {
            self.close_tab(tid, window, cx);
        }
    }

    pub(crate) fn sleep_all_inactive_tabs(&mut self, cx: &mut Context<Self>) {
        let active = self.state.active_tab;
        let split = self.split_tab;
        let targets: Vec<TabId> = self
            .state
            .tabs
            .iter()
            .filter(|t| {
                Some(t.id) != active
                    && Some(t.id) != split
                    && !self.side_panel_tabs.contains(&t.id)
                    && !t.is_playing_audio
                    && t.status != TabStatus::Sleeping
            })
            .map(|t| t.id)
            .collect();
        for tid in targets {
            self.sleep_tab_by_id(tid, cx);
        }
    }

    fn drop_tab_on_group(&mut self, group_id: TabGroupId, cx: &mut Context<Self>) {
        let Some((drag_id, _, _)) = self.dragging_tab.take() else {
            return;
        };
        let was_moved = self.drag_moved;
        self.drag_moved = false;
        if was_moved {
            self.move_tab_to_group(drag_id, Some(group_id), cx);
        }
    }

    pub(crate) fn pin_active_tab_to_dock(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.state.active_tab().cloned() else {
            self.open_settings_section(SettingsSection::Dock, cx);
            return;
        };
        if !tab.url.starts_with("http://") && !tab.url.starts_with("https://") {
            self.open_settings_section(SettingsSection::Dock, cx);
            return;
        }
        let dom = extract_domain(&tab.url).to_lowercase();
        if self
            .dock_apps
            .iter()
            .any(|a| extract_domain(&a.url).to_lowercase() == dom)
        {
            self.open_settings_section(SettingsSection::Dock, cx);
            return;
        }
        if self.dock_apps.len() < 12 {
            let (_, _, accent, _) = self.current_workspace();
            let label = dom.split('.').next().unwrap_or("Sitio").to_string();
            self.dock_apps.push(DockApp {
                label,
                url: tab.url,
                color: accent,
            });
            self.session_dirty = true;
            self.save_session_if_changed();
            cx.notify();
        } else {
            self.open_settings_section(SettingsSection::Dock, cx);
        }
    }

    pub(crate) fn remove_dock_app(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.dock_apps.len() {
            self.dock_apps.remove(idx);
            self.save_session_if_changed();
            cx.notify();
        }
    }

    pub(crate) fn toggle_media_popup_from_dock(&mut self, cx: &mut Context<Self>) {
        let open = !self.media_popup_open;
        self.close_all_popups_except(open.then_some(PopupKind::Med));
        self.media_popup_open = open;
        cx.notify();
    }

    fn display_url_for_omnibox(&self, url: &str) -> String {
        if is_onboarding_url(url) {
            "zynkn://bienvenida".to_string()
        } else if is_welcome_url(url, &self.welcome_url) {
            "zynkn://inicio".to_string()
        } else {
            url.to_string()
        }
    }

    fn record_history_item(&mut self, url: &str, title: &str) {
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return;
        }
        self.history_items.retain(|h| h.url != url);
        self.history_items.push(SavedHistoryItem {
            url: url.to_string(),
            title: title.to_string(),
            visited_at: crate::shell_types::now_unix_secs(),
        });
        if self.history_items.len() > 1000 {
            let drop_n = self.history_items.len() - 1000;
            self.history_items.drain(0..drop_n);
        }
    }

    pub(crate) fn open_settings_section(&mut self, section: SettingsSection, cx: &mut Context<Self>) {
        self.close_all_popups_except(None);
        self.settings_page = Some(section);
        if section == SettingsSection::Import && self.detected_browsers.is_empty() {
            self.refresh_detected_browsers(cx);
        }
        if section == SettingsSection::Privacy {
            self.refresh_warp_status(cx);
        }
        if section == SettingsSection::Extensions {
            self.engine.refresh_chrome_extensions();
        }
        cx.notify();
    }

    pub(crate) fn refresh_detected_browsers(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { zynkn_engine::importer::detect_browser_profiles() })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.detected_browsers = found;
                cx.notify();
            });
        })
        .detach();
    }

    fn merge_imported_bookmarks(
        &mut self,
        items: Vec<zynkn_engine::importer::ImportedBookmark>,
    ) -> (usize, usize) {
        let mut existing_urls: HashSet<String> = self
            .state
            .bookmarks
            .iter()
            .map(|b| b.url.trim().to_lowercase())
            .collect();
        let mut folder_map: HashMap<String, BookmarkFolderId> = self
            .state
            .bookmark_folders
            .iter()
            .map(|f| (f.name.trim().to_lowercase(), f.id))
            .collect();
        let palette = [
            GroupColor::Iris,
            GroupColor::Cyan,
            GroupColor::Emerald,
            GroupColor::Amber,
            GroupColor::Rose,
        ];
        let mut added_bm = 0usize;
        let mut added_folders = 0usize;

        for item in items {
            let key = item.url.trim().to_lowercase();
            if key.is_empty() || !existing_urls.insert(key) {
                continue;
            }
            let folder_id = item.folder.as_deref().and_then(|raw_name| {
                let clean = raw_name.trim();
                if clean.is_empty() {
                    return None;
                }
                let fkey = clean.to_lowercase();
                if let Some(&fid) = folder_map.get(&fkey) {
                    return Some(fid);
                }
                let color = palette[folder_map.len() % palette.len()];
                let fid = self.state.create_bookmark_folder(clean, color);
                folder_map.insert(fkey, fid);
                added_folders += 1;
                Some(fid)
            });
            let color = palette[added_bm % palette.len()];
            self.state
                .add_bookmark(folder_id, &item.title, &item.url, color);
            added_bm += 1;
        }
        (added_bm, added_folders)
    }

    fn merge_imported_history(
        &mut self,
        items: Vec<zynkn_engine::importer::ImportedHistoryItem>,
    ) -> usize {
        let mut existing: HashSet<String> = self
            .history_items
            .iter()
            .map(|h| h.url.trim().to_lowercase())
            .collect();
        let mut added = 0usize;
        for item in items {
            let key = item.url.trim().to_lowercase();
            if key.is_empty() || !existing.insert(key) {
                continue;
            }
            self.history_items.push(SavedHistoryItem {
                url: item.url,
                title: item.title,
                visited_at: 0,
            });
            added += 1;
        }
        if self.history_items.len() > 1000 {
            let drop_n = self.history_items.len() - 1000;
            self.history_items.drain(0..drop_n);
        }
        added
    }

    pub(crate) fn import_from_detected_profile(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.import_busy {
            return;
        }
        let Some(profile) = self.detected_browsers.get(idx).cloned() else {
            return;
        };
        let want_bm = self.import_want_bookmarks;
        let want_hist = self.import_want_history;
        if !want_bm && !want_hist {
            self.import_status_msg = Some((
                "Activa al menos Marcadores o Historial antes de importar.".to_string(),
                false,
            ));
            cx.notify();
            return;
        }
        self.import_busy = true;
        self.import_status_msg = Some((format!("Importando desde {}…", profile.display_name), true));
        cx.notify();

        let label = profile.display_name.clone();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    zynkn_engine::importer::import_from_profile(&profile, want_bm, want_hist)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.import_busy = false;
                match res {
                    Ok(bundle) => {
                        let (bm_n, dir_n) = s.merge_imported_bookmarks(bundle.bookmarks);
                        let hist_n = s.merge_imported_history(bundle.history);
                        s.session_dirty = true;
                        s.force_save_session();
                        s.import_status_msg = Some((
                            format!(
                                "{label}: +{bm_n} marcadores, +{dir_n} carpetas y +{hist_n} entradas de historial."
                            ),
                            true,
                        ));
                    }
                    Err(err) => {
                        s.import_status_msg = Some((format!("Error importando {label}: {err}"), false));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn import_bookmarks_html_dialog(&mut self, cx: &mut Context<Self>) {
        if self.import_busy {
            return;
        }
        #[cfg(target_os = "windows")]
        {
            self.import_busy = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        let path = open_file_dialog_win(
                            "Seleccionar archivo de marcadores (HTML)",
                            "Marcadores HTML (*.html;*.htm)|*.html;*.htm|Todos (*.*)|*.*",
                        )?;
                        let raw = std::fs::read_to_string(&path)
                            .map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
                        Ok::<_, String>(zynkn_engine::importer::parse_bookmarks_html(&raw))
                    })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.import_busy = false;
                    match res {
                        Ok(items) => {
                            let (bm_n, dir_n) = s.merge_imported_bookmarks(items);
                            s.session_dirty = true;
                            s.force_save_session();
                            s.import_status_msg = Some((
                                format!("HTML importado: +{bm_n} marcadores y +{dir_n} carpetas."),
                                true,
                            ));
                        }
                        Err(msg) if msg == "CANCELLED" => {}
                        Err(msg) => {
                            s.import_status_msg = Some((msg, false));
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = cx;
        }
    }

    pub(crate) fn import_passwords_csv_dialog(&mut self, cx: &mut Context<Self>) {
        if self.import_busy {
            return;
        }
        #[cfg(target_os = "windows")]
        {
            self.import_busy = true;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        let path = open_file_dialog_win(
                            "Seleccionar contraseñas exportadas (CSV)",
                            "CSV de contraseñas (*.csv)|*.csv|Todos (*.*)|*.*",
                        )?;
                        let raw = std::fs::read_to_string(&path)
                            .map_err(|e| format!("No se pudo leer el CSV: {e}"))?;
                        zynkn_engine::importer::parse_passwords_csv(&raw)
                            .map_err(|e| e.to_string())
                    })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.import_busy = false;
                    match res {
                        Ok(rows) => {
                            let mut existing: HashSet<(String, String, String)> = s
                                .vault_entries
                                .iter()
                                .map(|e| {
                                    (
                                        e.site.to_lowercase(),
                                        e.username.to_lowercase(),
                                        e.password.clone(),
                                    )
                                })
                                .collect();
                            let mut next_id = s
                                .vault_entries
                                .iter()
                                .map(|e| e.id)
                                .max()
                                .unwrap_or(0)
                                + 1;
                            let ts = std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_secs().to_string())
                                .unwrap_or_default();
                            let mut added = 0usize;
                            let mut skipped = 0usize;
                            for r in rows {
                                let key = (
                                    r.site.to_lowercase(),
                                    r.username.to_lowercase(),
                                    r.password.clone(),
                                );
                                if !existing.insert(key) {
                                    skipped += 1;
                                    continue;
                                }
                                s.vault_entries.push(zynkn_engine::vault::VaultEntry {
                                    id: next_id,
                                    site: r.site,
                                    username: r.username,
                                    password: r.password,
                                    notes: r.notes,
                                    updated_at: ts.clone(),
                                });
                                next_id += 1;
                                added += 1;
                            }
                            if let Some(ref err) = s.vault_corrupt_error {
                                let msg = format!(
                                    "Importación bloqueada para no sobrescribir vault.dpapi: {err}"
                                );
                                s.import_status_msg = Some((msg.clone(), false));
                                s.vault_status_msg = Some((msg, false));
                                s.import_busy = false;
                                cx.notify();
                                return;
                            }
                            match zynkn_engine::vault::save_vault(
                                &resolve_profile_dir(),
                                &s.vault_entries,
                            ) {
                                Ok(()) => {
                                    let msg = format!(
                                        "Bóveda actualizada: +{added} contraseñas cifradas con DPAPI ({skipped} duplicadas omitidas)."
                                    );
                                    s.import_status_msg = Some((msg.clone(), true));
                                    s.vault_status_msg = Some((msg, true));
                                }
                                Err(err) => {
                                    let msg = format!("Error guardando vault.dpapi: {err}");
                                    s.import_status_msg = Some((msg.clone(), false));
                                    s.vault_status_msg = Some((msg, false));
                                }
                            }
                        }
                        Err(msg) if msg == "CANCELLED" => {}
                        Err(msg) => {
                            s.import_status_msg = Some((msg.clone(), false));
                            s.vault_status_msg = Some((msg, false));
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = cx;
        }
    }

    pub(crate) fn check_sync_server_health(&mut self, cx: &mut Context<Self>) {
        let base_url = self.sync_server_url.clone();
        self.sync_status_msg = Some(("Comprobando servidor…".to_string(), false));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { zynkn_engine::cloud::check_server_health(&base_url) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.sync_status_msg = Some(match result {
                    Ok(h) if h.ok => (
                        format!("Conectado · {} v{} ({} cuentas)", h.service, h.version, h.users),
                        true,
                    ),
                    Ok(_) => ("El servidor respondió ok=false.".to_string(), false),
                    Err(e) => (format!("Sin conexión: {e}"), false),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn cancel_download_now(&mut self, id: u32, cx: &mut Context<Self>) {
        self.engine.cancel_download(id);
        if let Some(dl) = self.downloads.iter_mut().find(|d| d.id == id) {
            dl.is_in_progress = false;
            dl.is_canceled = true;
            dl.speed_bps = 0;
        }
        cx.notify();
    }

    pub(crate) fn check_for_updates(&mut self, cx: &mut Context<Self>) {
        if cfg!(feature = "store-msix") {
            self.update_status_msg = Some((
                "Edición Microsoft Store: las actualizaciones se gestionan automáticamente desde la Store.".to_string(),
                true,
            ));
            self.available_update = None;
            cx.notify();
            return;
        }
        let base_url = self.sync_server_url.clone();
        let current = env!("CARGO_PKG_VERSION").to_string();
        self.update_status_msg = Some(("Buscando actualizaciones…".to_string(), false));
        self.available_update = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { zynkn_engine::cloud::check_for_updates(&base_url) })
                .await;
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(m) if zynkn_engine::cloud::is_newer_version(&current, &m.version) => {
                        s.update_status_msg = Some((
                            format!("Nueva versión v{} lista para descargar e instalar.", m.version),
                            true,
                        ));
                        s.available_update = Some(m);
                    }
                    Ok(_) => {
                        s.update_status_msg = Some((
                            format!("Ya tienes la última versión (v{}).", current),
                            true,
                        ));
                        s.available_update = None;
                    }
                    Err(e) => {
                        s.update_status_msg = Some((format!("No se pudo comprobar: {e}"), false));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn download_and_install_update(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if cfg!(feature = "store-msix") {
            self.update_status_msg = Some((
                "Edición Microsoft Store: actualiza ZynkN directamente desde Microsoft Store.".to_string(),
                true,
            ));
            cx.notify();
            return;
        }
        let Some(upd) = self.available_update.clone() else {
            return;
        };
        let Some(url) = upd
            .url
            .clone()
            .filter(|u| zynkn_core::is_allowed_update_url(u))
        else {
            self.update_status_msg = Some((
                "URL de actualización rechazada (solo HTTPS oficial de ZynkN).".to_string(),
                false,
            ));
            cx.notify();
            return;
        };
        let Some(sha) = upd
            .sha256
            .clone()
            .filter(|s| zynkn_core::is_valid_sha256_hex(s))
        else {
            self.update_status_msg = Some((
                "Manifiesto sin SHA-256 válido (64 hex). Actualización rechazada.".to_string(),
                false,
            ));
            cx.notify();
            return;
        };
        let ver = upd.version.clone();
        if !zynkn_core::is_valid_semver(&ver) {
            self.update_status_msg = Some((
                "Versión inválida en manifiesto de actualización.".to_string(),
                false,
            ));
            cx.notify();
            return;
        }
        let dest = std::env::temp_dir().join(format!("ZynkN-Setup-v{ver}-win64.exe"));
        self.update_downloading = true;
        self.update_status_msg = Some((
            format!("Descargando v{ver} y verificando SHA-256…"),
            true,
        ));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let dest_clone = dest.clone();
            let res = cx
                .background_executor()
                .spawn(async move {
                    zynkn_engine::cloud::download_update_installer(&url, &dest_clone, Some(&sha))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.update_downloading = false;
                match res {
                    Ok(()) => {
                        s.force_save_session();
                        #[cfg(target_os = "windows")]
                        let launch = std::process::Command::new(&dest)
                            .args(["/PASSIVE", "/CLOSEAPPLICATIONS"])
                            .spawn();
                        #[cfg(not(target_os = "windows"))]
                        let launch: std::io::Result<()> = Ok(());
                        if launch.is_ok() {
                            s.update_status_msg = Some((
                                format!("Instalador v{ver} verificado. Cerrando para actualizar…"),
                                true,
                            ));
                            s.engine.begin_shutdown();
                            std::process::exit(0);
                        } else {
                            s.update_status_msg = Some((
                                "No se pudo lanzar el instalador descargado.".to_string(),
                                false,
                            ));
                        }
                    }
                    Err(e) => {
                        s.update_status_msg = Some((format!("Actualización cancelada: {e}"), false));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn handle_sync_form_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        match key {
            "tab" => {
                self.sync_active_field = if self.sync_active_field == 1 { 2 } else { 1 };
                cx.notify();
                return;
            }
            "enter" => {
                self.login_sync_account(cx);
                return;
            }
            _ => {}
        }
        let target = match self.sync_active_field {
            0 => &mut self.sync_server_url,
            1 => &mut self.sync_email,
            _ => &mut self.sync_password_input,
        };
        if ctrl && key.eq_ignore_ascii_case("v") {
            if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                target.push_str(&text.replace(['\r', '\n'], ""));
                cx.notify();
            }
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("a") {
            target.clear();
            cx.notify();
            return;
        }
        match key {
            "backspace" => {
                target.pop();
                cx.notify();
            }
            "space" if !ctrl && !event.keystroke.modifiers.alt => {
                target.push(' ');
                cx.notify();
            }
            _ if !ctrl && !event.keystroke.modifiers.alt => {
                if let Some(ch) = event.keystroke.key_char.as_deref() {
                    if !ch.is_empty() && !ch.chars().any(|c| c.is_control()) {
                        target.push_str(ch);
                        cx.notify();
                    }
                } else if key.chars().count() == 1 {
                    target.push_str(key);
                    cx.notify();
                }
            }
            _ => {}
        }
    }

    pub(crate) fn handle_vault_form_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        match key {
            "tab" => {
                self.vault_active_field = (self.vault_active_field + 1) % 3;
                cx.notify();
                return;
            }
            "enter" => {
                self.vault_add_entry(cx);
                return;
            }
            _ => {}
        }
        let target = match self.vault_active_field {
            0 => &mut self.vault_site_input,
            1 => &mut self.vault_user_input,
            _ => &mut self.vault_pass_input,
        };
        if ctrl && key.eq_ignore_ascii_case("v") {
            if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                target.push_str(&text.replace(['\r', '\n'], ""));
                cx.notify();
            }
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("a") {
            target.clear();
            cx.notify();
            return;
        }
        match key {
            "backspace" => {
                target.pop();
                cx.notify();
            }
            "space" if !ctrl && !event.keystroke.modifiers.alt => {
                target.push(' ');
                cx.notify();
            }
            _ if !ctrl && !event.keystroke.modifiers.alt => {
                if let Some(ch) = event.keystroke.key_char.as_deref() {
                    if !ch.is_empty() && !ch.chars().any(|c| c.is_control()) {
                        target.push_str(ch);
                        cx.notify();
                    }
                } else if key.chars().count() == 1 {
                    target.push_str(key);
                    cx.notify();
                }
            }
            _ => {}
        }
    }

    pub(crate) fn vault_generate_password(&mut self, cx: &mut Context<Self>) {
        let pw = zynkn_engine::vault::generate_password(20, true);
        cx.write_to_clipboard(ClipboardItem::new_string(pw.clone()));
        self.vault_pass_input = pw;
        self.vault_status_msg = Some((
            "Clave segura de 20 caracteres generada y copiada al portapapeles.".to_string(),
            true,
        ));
        cx.notify();
    }

    pub(crate) fn vault_add_entry(&mut self, cx: &mut Context<Self>) {
        if self.vault_master_enabled && !self.vault_unlocked {
            self.vault_status_msg = Some(("Desbloquea la bóveda primero.".to_string(), false));
            cx.notify();
            return;
        }
        self.vault_last_activity = Instant::now();
        if let Some(ref err) = self.vault_corrupt_error {
            self.vault_status_msg = Some((
                format!("Guardado bloqueado para proteger tu bóveda: {err}"),
                false,
            ));
            cx.notify();
            return;
        }
        let site = self.vault_site_input.trim().to_string();
        let user = self.vault_user_input.trim().to_string();
        let pass = self.vault_pass_input.clone();
        if site.is_empty() || user.is_empty() || pass.is_empty() {
            self.vault_status_msg = Some((
                "Completa sitio, usuario/correo y contraseña.".to_string(),
                false,
            ));
            cx.notify();
            return;
        }
        let next_id = self
            .vault_entries
            .iter()
            .map(|e| e.id)
            .max()
            .unwrap_or(0)
            + 1;
        self.vault_entries.insert(
            0,
            zynkn_engine::vault::VaultEntry {
                id: next_id,
                site: site.clone(),
                username: user,
                password: pass,
                notes: String::new(),
                updated_at: format!("{next_id}"),
            },
        );
        match zynkn_engine::vault::save_vault(&resolve_profile_dir(), &self.vault_entries) {
            Ok(()) => {
                self.vault_site_input.clear();
                self.vault_user_input.clear();
                self.vault_pass_input.clear();
                self.vault_status_msg = Some((
                    format!("Guardada «{site}» cifrada con Windows DPAPI."),
                    true,
                ));
            }
            Err(err) => {
                self.vault_status_msg = Some((format!("Error al cifrar bóveda: {err}"), false));
            }
        }
        cx.notify();
    }

    pub(crate) fn vault_delete_entry(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.vault_master_enabled && !self.vault_unlocked {
            self.vault_status_msg = Some(("Desbloquea la bóveda primero.".to_string(), false));
            cx.notify();
            return;
        }
        self.vault_last_activity = Instant::now();
        if let Some(ref err) = self.vault_corrupt_error {
            self.vault_status_msg = Some((
                format!("Eliminación bloqueada para proteger tu bóveda: {err}"),
                false,
            ));
            cx.notify();
            return;
        }
        self.vault_entries.retain(|e| e.id != id);
        self.vault_revealed_ids.remove(&id);
        match zynkn_engine::vault::save_vault(&resolve_profile_dir(), &self.vault_entries) {
            Ok(()) => {
                self.vault_status_msg = Some(("Credencial eliminada de la bóveda.".to_string(), true));
            }
            Err(err) => {
                self.vault_status_msg = Some((format!("Error al guardar bóveda: {err}"), false));
            }
        }
        cx.notify();
    }

    pub(crate) fn vault_toggle_reveal(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.vault_master_enabled && !self.vault_unlocked {
            self.vault_status_msg = Some(("Desbloquea la bóveda primero.".to_string(), false));
            cx.notify();
            return;
        }
        self.vault_last_activity = Instant::now();
        if !self.vault_revealed_ids.remove(&id) {
            self.vault_revealed_ids.insert(id);
        }
        cx.notify();
    }

    pub(crate) fn confirm_pending_userscript(&mut self, cx: &mut Context<Self>) {
        let Some((hint, body, _meta, is_css)) = self.pending_userscript.take() else {
            return;
        };
        let dir = self.engine.extensions_dir();
        let res = if is_css {
            zynkn_engine::extensions::install_usercss(&dir, &hint, &body)
        } else {
            zynkn_engine::extensions::install_userscript(&dir, &hint, &body)
        };
        match res {
            Ok(m) => {
                self.extensions = self.engine.reload_extensions();
                self.ext_status_msg = Some((format!("Instalado: {}", m.name), true));
                self.session_dirty = true;
            }
            Err(e) => self.ext_status_msg = Some((e, false)),
        }
        cx.notify();
    }

    pub(crate) fn vault_enable_master_lock(&mut self, cx: &mut Context<Self>) {
        let pw = self.vault_master_input.clone();
        match zynkn_engine::vault::enable_master_password(
            &resolve_profile_dir(),
            &pw,
            self.vault_auto_lock_mins,
        ) {
            Ok(cfg) => {
                self.vault_master_enabled = true;
                self.vault_unlocked = true;
                self.vault_auto_lock_mins = cfg.auto_lock_mins;
                self.vault_last_activity = Instant::now();
                self.vault_master_input.clear();
                self.vault_status_msg = Some((
                    "Contraseña maestra activada (PBKDF2-HMAC-SHA256 + DPAPI).".to_string(),
                    true,
                ));
            }
            Err(e) => self.vault_status_msg = Some((format!("{e}"), false)),
        }
        cx.notify();
    }

    pub(crate) fn vault_unlock_with_master(&mut self, cx: &mut Context<Self>) {
        let pw = self.vault_master_input.clone();
        if zynkn_engine::vault::verify_master_password(&resolve_profile_dir(), &pw) {
            self.vault_unlocked = true;
            self.vault_last_activity = Instant::now();
            self.vault_master_input.clear();
            self.vault_status_msg = Some(("Bóveda desbloqueada.".to_string(), true));
        } else {
            self.vault_status_msg = Some(("Contraseña maestra incorrecta.".to_string(), false));
        }
        cx.notify();
    }

    pub(crate) fn vault_disable_master_lock(&mut self, cx: &mut Context<Self>) {
        let pw = self.vault_master_input.clone();
        match zynkn_engine::vault::disable_master_password(&resolve_profile_dir(), &pw) {
            Ok(()) => {
                self.vault_master_enabled = false;
                self.vault_unlocked = true;
                self.vault_master_input.clear();
                self.vault_status_msg = Some(("Contraseña maestra desactivada.".to_string(), true));
            }
            Err(e) => self.vault_status_msg = Some((format!("{e}"), false)),
        }
        cx.notify();
    }

    pub(crate) fn save_forgetful_allowlist(&mut self, cx: &mut Context<Self>) {
        let parsed: Vec<String> = self
            .forgetful_allowlist_input
            .split([',', ' ', '\n', ';'])
            .map(|s| {
                s.trim()
                    .trim_start_matches("https://")
                    .trim_start_matches("http://")
                    .trim_start_matches("www.")
                    .trim_end_matches('/')
                    .to_ascii_lowercase()
            })
            .filter(|s| !s.is_empty() && s.contains('.'))
            .collect();
        self.network_cfg.forgetful_allowlist = parsed;
        self.forgetful_allowlist_input = self.network_cfg.forgetful_allowlist.join(", ");
        self.network_cfg.save(&resolve_profile_dir());
        self.push_toast(
            ToastSeverity::Info,
            "Lista blanca guardada",
            if self.network_cfg.forgetful_allowlist.is_empty() {
                "Se borrarán todas las cookies al cerrar ZynkN.".to_string()
            } else {
                format!(
                    "Persistentes al cerrar: {}",
                    self.network_cfg.forgetful_allowlist.join(", ")
                )
            },
            None,
            Some(Duration::from_secs(4)),
            cx,
        );
        cx.notify();
    }

    pub(crate) fn handle_forgetful_allowlist_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        if key == "enter" {
            self.save_forgetful_allowlist(cx);
            return;
        }
        if key == "backspace" {
            self.forgetful_allowlist_input.pop();
            cx.notify();
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("a") {
            self.forgetful_allowlist_input.clear();
            cx.notify();
            return;
        }
        if let Some(ch) = &event.keystroke.key_char {
            if !ch.chars().any(|c| c.is_control()) {
                self.forgetful_allowlist_input.push_str(ch);
                cx.notify();
            }
        }
    }

    pub(crate) fn vault_lock_now(&mut self, cx: &mut Context<Self>) {
        if self.vault_master_enabled {
            self.vault_unlocked = false;
            self.vault_revealed_ids.clear();
            self.vault_status_msg = Some(("Bóveda bloqueada.".to_string(), true));
            cx.notify();
        }
    }

    pub(crate) fn handle_vault_lock_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        if key == "enter" {
            if self.vault_master_enabled && !self.vault_unlocked {
                self.vault_unlock_with_master(cx);
            } else if !self.vault_master_enabled {
                self.vault_enable_master_lock(cx);
            }
            return;
        }
        if key == "backspace" {
            self.vault_master_input.pop();
            cx.notify();
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("a") {
            self.vault_master_input.clear();
            cx.notify();
            return;
        }
        if let Some(ch) = &event.keystroke.key_char {
            if !ch.chars().any(|c| c.is_control()) {
                self.vault_master_input.push_str(ch);
                cx.notify();
            }
        }
    }

    pub(crate) fn vault_copy_text(&mut self, text: &str, msg: &str, cx: &mut Context<Self>) {
        if self.vault_master_enabled && !self.vault_unlocked {
            self.vault_status_msg = Some(("Desbloquea la bóveda primero.".to_string(), false));
            cx.notify();
            return;
        }
        self.vault_last_activity = Instant::now();
        let copied = text.to_string();
        let is_secret = msg.to_ascii_lowercase().contains("contrase");
        cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
        if is_secret {
            self.vault_status_msg = Some((format!("{msg} (se borrará del portapapeles en 20 s)."), true));
            cx.spawn(async move |_, cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(20))
                    .await;
                let _ = cx.update(|cx| {
                    if let Some(cur) = cx.read_from_clipboard().and_then(|c| c.text()) {
                        if cur == copied {
                            cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
                        }
                    }
                });
            })
            .detach();
        } else {
            self.vault_status_msg = Some((msg.to_string(), true));
        }
        cx.notify();
    }

    pub(crate) fn update_phishing_database(&mut self, cx: &mut Context<Self>) {
        if self.phishing_updating {
            return;
        }
        self.phishing_updating = true;
        self.phishing_status_msg = Some((
            "Descargando lista MIT (Phishing.Database)…".to_string(),
            true,
        ));
        cx.notify();
        let prof = resolve_profile_dir();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    let raw = zynkn_engine::cloud::fetch_phishing_feed_text(
                        zynkn_engine::phishing::PHISHING_DATABASE_URL,
                    )
                    .map_err(|e| e.to_string())?;
                    zynkn_engine::phishing::PhishingDb::compile_from_domain_text(&prof, &raw)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.phishing_updating = false;
                match res {
                    Ok(count) => {
                        let loaded = s.engine.reload_phishing_db(&resolve_profile_dir());
                        s.phishing_status_msg = Some((
                            format!(
                                "Lista actualizada: {loaded} dominios phishing indexados (100 % local, sin telemetría)."
                            ),
                            true,
                        ));
                        s.push_toast(
                            ToastSeverity::Info,
                            "Base anti-phishing actualizada",
                            format!("{count} dominios verificados localmente."),
                            None,
                            Some(Duration::from_secs(6)),
                            cx,
                        );
                    }
                    Err(err) => {
                        s.phishing_status_msg =
                            Some((format!("No se pudo actualizar: {err}"), false));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn register_sync_account(&mut self, cx: &mut Context<Self>) {
        let base = match zynkn_core::validate_https_or_local_url(&self.sync_server_url) {
            Ok(v) => v,
            Err(msg) => {
                self.sync_status_msg = Some((msg, false));
                cx.notify();
                return;
            }
        };
        let email = self.sync_email.trim().to_string();
        let pass = self.sync_password_input.clone();
        if !email.contains('@') || pass.len() < 8 {
            self.sync_status_msg = Some((
                "Introduce un correo válido y contraseña (mínimo 8 caracteres).".to_string(),
                false,
            ));
            cx.notify();
            return;
        }
        self.sync_status_msg = Some(("Creando cuenta…".to_string(), false));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { zynkn_engine::cloud::register_account(&base, &email, &pass) })
                .await;
            let _ = this.update(cx, |s, cx| {
                match res {
                    Ok(auth) if auth.ok && !auth.token.is_empty() => {
                        s.sync_email = auth.email.clone();
                        s.sync_token = auth.token;
                        s.sync_revision = auth.revision;
                        s.sync_password_input.clear();
                        s.sync_status_msg = Some((
                            format!("Cuenta creada y sesión iniciada como {}", auth.email),
                            true,
                        ));
                        s.save_session_if_changed();
                    }
                    Ok(auth) => {
                        s.sync_status_msg = Some((
                            format!("Error: {}", auth.error.unwrap_or_default()),
                            false,
                        ));
                    }
                    Err(e) => s.sync_status_msg = Some((format!("Error al registrar: {e}"), false)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn login_sync_account(&mut self, cx: &mut Context<Self>) {
        let base = match zynkn_core::validate_https_or_local_url(&self.sync_server_url) {
            Ok(v) => v,
            Err(msg) => {
                self.sync_status_msg = Some((msg, false));
                cx.notify();
                return;
            }
        };
        let email = self.sync_email.trim().to_string();
        let pass = self.sync_password_input.clone();
        if !email.contains('@') || pass.is_empty() {
            self.sync_status_msg = Some((
                "Introduce tu correo y contraseña para iniciar sesión.".to_string(),
                false,
            ));
            cx.notify();
            return;
        }
        self.sync_status_msg = Some(("Iniciando sesión…".to_string(), false));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { zynkn_engine::cloud::login_account(&base, &email, &pass) })
                .await;
            let _ = this.update(cx, |s, cx| {
                match res {
                    Ok(auth) if auth.ok && !auth.token.is_empty() => {
                        s.sync_email = auth.email.clone();
                        s.sync_token = auth.token;
                        s.sync_revision = auth.revision;
                        s.sync_password_input.clear();
                        s.sync_status_msg = Some((
                            format!("Sesión iniciada · rev {}", auth.revision),
                            true,
                        ));
                        s.save_session_if_changed();
                    }
                    Ok(auth) => {
                        s.sync_status_msg = Some((
                            format!("Error: {}", auth.error.unwrap_or_default()),
                            false,
                        ));
                    }
                    Err(e) => s.sync_status_msg = Some((format!("Error de login: {e}"), false)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn logout_sync_account(&mut self, cx: &mut Context<Self>) {
        let base = self.sync_server_url.clone();
        let tok = self.sync_token.clone();
        self.sync_token.clear();
        self.sync_status_msg = Some(("Sesión cerrada.".to_string(), true));
        self.save_session_if_changed();
        cx.notify();
        if !tok.is_empty() {
            cx.background_executor()
                .spawn(async move {
                    let _ = zynkn_engine::cloud::logout_account(&base, &tok);
                })
                .detach();
        }
    }

    pub(crate) fn sync_push_now(&mut self, cx: &mut Context<Self>) {
        if self.sync_token.is_empty() {
            return;
        }
        let mut sess = self.build_saved_session();
        // Never upload local bearer token inside the synced snapshot
        sess.sync_token.clear();
        let Ok(blob) = serde_json::to_string(&sess) else {
            return;
        };
        let base = self.sync_server_url.clone();
        let tok = self.sync_token.clone();
        let rev = self.sync_revision;
        self.sync_status_msg = Some(("Subiendo copia…".to_string(), false));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { zynkn_engine::cloud::sync_push(&base, &tok, &blob, rev) })
                .await;
            let _ = this.update(cx, |s, cx| {
                match res {
                    Ok(r) if r.ok => {
                        s.sync_revision = r.revision;
                        s.sync_status_msg = Some((
                            format!("Sincronizado en la nube · rev {}", r.revision),
                            true,
                        ));
                        s.save_session_if_changed();
                    }
                    Ok(r) => {
                        s.sync_status_msg = Some((
                            format!("Conflicto: {}", r.error.unwrap_or_default()),
                            false,
                        ));
                    }
                    Err(e) => s.sync_status_msg = Some((format!("Error al subir: {e}"), false)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn sync_pull_now(&mut self, cx: &mut Context<Self>) {
        if self.sync_token.is_empty() {
            return;
        }
        let base = self.sync_server_url.clone();
        let tok = self.sync_token.clone();
        self.sync_status_msg = Some(("Descargando copia…".to_string(), false));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { zynkn_engine::cloud::sync_pull(&base, &tok) })
                .await;
            let _ = this.update(cx, |s, cx| {
                match res {
                    Ok(r) if r.ok => {
                        if let Some(blob) = r.blob {
                            if let Ok(mut remote) = serde_json::from_str::<SavedSession>(&blob) {
                                for tab in &mut remote.state.tabs {
                                    tab.status = TabStatus::Idle;
                                    tab.is_playing_audio = false;
                                }
                                s.state = remote.state;
                                s.bookmarks_open = remote.bookmarks_open;
                                s.auto_sleep_enabled = remote.auto_sleep_enabled;
                                s.max_live_bg_tabs = remote.max_live_bg_tabs;
                                s.auto_translate_domains = remote.auto_translate_domains;
                                s.dock_apps = remote.dock_apps;
                                s.sync_revision = r.revision;
                                s.sync_status_msg = Some((
                                    format!("Copia restaurada · rev {}", r.revision),
                                    true,
                                ));
                                s.save_session_if_changed();
                            } else {
                                s.sync_status_msg = Some((
                                    "La copia remota no tiene un formato válido.".to_string(),
                                    false,
                                ));
                            }
                        } else {
                            s.sync_status_msg = Some((
                                "No hay copia guardada aún en la nube.".to_string(),
                                false,
                            ));
                        }
                    }
                    Ok(r) => {
                        s.sync_status_msg = Some((
                            format!("Error: {}", r.error.unwrap_or_default()),
                            false,
                        ));
                    }
                    Err(e) => s.sync_status_msg = Some((format!("Error al bajar: {e}"), false)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn close_all_popups_except(&mut self, keep: Option<PopupKind>) {
        let is = |k: PopupKind| matches!(keep, Some(kk) if std::mem::discriminant(&kk) == std::mem::discriminant(&k));
        if !is(PopupKind::Med) {
            self.media_popup_open = false;
        }
        if !is(PopupKind::Set) {
            self.settings_popup_open = false;
            self.settings_submenu_open = false;
        }
        if !is(PopupKind::Bm) {
            self.bookmarks_drawer_open = false;
            self.creating_folder = false;
        }
        if !is(PopupKind::Ram) {
            self.ram_popup_open = false;
        }
        if !is(PopupKind::Ws) {
            self.workspaces_popup_open = false;
        }
        if !is(PopupKind::Tr) {
            self.translate_popup_open = false;
        }
        if !is(PopupKind::Ctx) {
            self.context_menu = None;
            self.tab_context_menu = None;
        }
        if !is(PopupKind::Dl) {
            self.downloads_popup_open = false;
        }
        if !is(PopupKind::Ext) {
            self.extensions_popup_open = false;
        }
        if !is(PopupKind::Sug) {
            self.omnibox_editing = false;
            self.omnibox_dragging = false;
        }
        if !is(PopupKind::Cmd) {
            self.cmd_palette_open = false;
        }
        if !is(PopupKind::SiteInfo) {
            self.site_info_popup_open = false;
        }
        if !is(PopupKind::Find) && self.find_open {
            self.find_open = false;
            if let Some(tid) = self.state.active_tab {
                self.engine.clear_find_highlights(tid);
            }
        }
    }

    pub(crate) fn current_accent_color(&self) -> GroupColor {
        self.state
            .workspaces
            .iter()
            .find(|w| w.id == self.state.active_workspace)
            .map(|w| w.accent)
            .unwrap_or(GroupColor::Rose)
    }

    pub(crate) fn set_workspace_accent(&mut self, color: GroupColor, cx: &mut Context<Self>) {
        if let Some(ws) = self
            .state
            .workspaces
            .iter_mut()
            .find(|w| w.id == self.state.active_workspace)
        {
            ws.accent = color;
        }
        cx.notify();
    }

    pub(crate) fn cycle_active_page_theme(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.state.active_tab() else {
            return;
        };
        let next = tab.theme_mode.next();
        self.set_active_page_theme(next, cx);
    }

    pub(crate) fn set_active_page_theme(&mut self, mode: PageThemeMode, cx: &mut Context<Self>) {
        let Some(tab) = self.state.active_tab_mut() else {
            return;
        };
        let tid = tab.id;
        tab.theme_mode = mode;
        self.engine.set_page_theme(tid, mode);
        cx.notify();
    }

    pub(crate) fn start_in_place_translate_active(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.state.active_tab().cloned() else {
            return;
        };
        let lang = self.translate_lang;
        self.translation_state
            .insert(tab.id, (lang.to_string(), 0, 1, None));
        self.engine.start_in_place_translate(tab.id, lang);
        cx.notify();
    }

    pub(crate) fn restore_active_page_original(&mut self, cx: &mut Context<Self>) {
        let Some(tab_id) = self.state.active_tab else {
            return;
        };
        self.translation_state.remove(&tab_id);
        self.engine.restore_original_page(tab_id);
        cx.notify();
    }

    pub(crate) fn toggle_auto_translate_domain(&mut self, domain: &str, cx: &mut Context<Self>) {
        let key = domain.trim().to_lowercase();
        if key.is_empty() {
            return;
        }
        if self.auto_translate_domains.contains_key(&key) {
            self.auto_translate_domains.remove(&key);
            self.restore_active_page_original(cx);
        } else {
            let lang = self.translate_lang.to_string();
            self.auto_translate_domains.insert(key, lang);
            self.start_in_place_translate_active(cx);
        }
        self.save_session_if_changed();
        cx.notify();
    }

    fn tab_favicon(&self, url: &str) -> Option<Arc<Image>> {
        if url.starts_with("file://") {
            Some(self.app_icon_image.clone())
        } else {
            self.favicon_cache
                .get(&extract_domain(url).to_lowercase())
                .cloned()
        }
    }

    fn build_saved_session(&self) -> SavedSession {
        // Strictly exclude Incógnito (InPrivate) workspaces & tabs from persisted session.json!
        let mut clean_state = self.state.clone();
        let incog_ws: HashSet<WorkspaceId> = clean_state
            .workspaces
            .iter()
            .filter(|w| w.incognito)
            .map(|w| w.id)
            .collect();
        if !incog_ws.is_empty() {
            clean_state.workspaces.retain(|w| !incog_ws.contains(&w.id));
            clean_state.groups.retain(|g| !incog_ws.contains(&g.workspace_id));
            clean_state.tabs.retain(|t| !incog_ws.contains(&t.workspace_id));
            if incog_ws.contains(&clean_state.active_workspace) {
                if let Some(first_ws) = clean_state.workspaces.first() {
                    clean_state.active_workspace = first_ws.id;
                }
            }
            if let Some(act) = clean_state.active_tab {
                if !clean_state.tabs.iter().any(|t| t.id == act) {
                    clean_state.active_tab = clean_state.tabs.first().map(|t| t.id);
                }
            }
        }
        SavedSession {
            state: clean_state,
            auto_sleep_enabled: self.auto_sleep_enabled,
            max_live_bg_tabs: self.max_live_bg_tabs,
            bookmarks_open: self.bookmarks_open,
            show_ram_pill: self.show_ram_pill,
            translate_lang: self.translate_lang.to_string(),
            auto_translate_domains: self.auto_translate_domains.clone(),
            split_tab: self.split_tab,
            shield_enabled: self.shield_enabled,
            https_only_enabled: self.https_only_enabled,
            disabled_extensions: self.disabled_extensions.iter().cloned().collect(),
            downloads: self.downloads.clone(),
            downloads_dir: self.downloads_dir.clone(),
            sync_server_url: self.sync_server_url.clone(),
            sync_email: self.sync_email.clone(),
            sync_token: self.sync_token.clone(),
            sync_revision: self.sync_revision,
            dock_enabled: self.dock_enabled,
            dock_apps: self.dock_apps.clone(),
            search_engine: self.search_engine,
            compact_mode: self.compact_mode,
            essentials: self.essentials.clone(),
            history: self.history_items.clone(),
            onboarding_version: self.onboarding_version,
            theme_preset: self.theme_preset,
            side_panel_width: self.side_panel_width,
            side_panel_sleep_on_close: self.side_panel_sleep_on_close,
            zoom_by_domain: self.zoom_by_domain.clone(),
            auto_sleep_other_workspace: self.auto_sleep_other_workspace,
        }
    }

    fn save_session_if_changed(&mut self) {
        if self.is_secondary_window || self.is_incognito_window {
            return;
        }
        if !self.session_dirty && self.last_save_check.elapsed() < Duration::from_secs(15) {
            return;
        }
        self.session_dirty = false;
        self.last_save_check = Instant::now();
        let sess = self.build_saved_session();
        if let Ok(sig) = serde_json::to_string(&sess) {
            if sig != self.last_saved_snapshot {
                self.last_saved_snapshot = sig;
                write_saved_session(&sess);
            }
        }
    }

    fn force_save_session(&mut self) {
        if self.is_secondary_window || self.is_incognito_window {
            return;
        }
        self.session_dirty = false;
        self.last_save_check = Instant::now();
        let sess = self.build_saved_session();
        if let Ok(sig) = serde_json::to_string(&sess) {
            self.last_saved_snapshot = sig;
        }
        write_saved_session(&sess);
    }

    pub(crate) fn translate_active_tab_proxy(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.state.active_tab().cloned() else {
            return;
        };
        self.engine
            .translate_tab(tab.id, &tab.url, self.translate_lang);
        cx.notify();
    }

    pub(crate) fn toggle_split_view_pub(&mut self, cx: &mut Context<Self>) {
        self.toggle_split_view(cx);
    }

    pub(crate) fn restore_all_ducked_tabs(&mut self) {
        let pairs: Vec<(TabId, f32)> = self.ducked_tabs.drain().collect();
        for (tid, orig_vol) in pairs {
            if let Some(t) = self.state.tabs.iter_mut().find(|t| t.id == tid) {
                t.volume = orig_vol;
                self.engine.set_tab_audio(tid, orig_vol, t.is_muted);
            }
        }
    }

    pub(crate) fn add_tab_route(
        &mut self,
        pattern: &str,
        target: power_features::RouteTarget,
        cx: &mut Context<Self>,
    ) {
        let p = pattern.trim().to_ascii_lowercase();
        if p.is_empty() {
            return;
        }
        self.tab_routes.retain(|r| r.pattern != p);
        self.tab_routes.push(power_features::TabRouteRule { pattern: p.clone(), target });
        power_features::save_tab_routes(&resolve_profile_dir(), &self.tab_routes);
        self.push_toast(ToastSeverity::Info, "Regla añadida", p, None, Some(Duration::from_secs(3)), cx);
        cx.notify();
    }

    pub(crate) fn remove_tab_route(&mut self, idx: usize, cx: &mut Context<Self>) {
        if idx < self.tab_routes.len() {
            self.tab_routes.remove(idx);
            power_features::save_tab_routes(&resolve_profile_dir(), &self.tab_routes);
            cx.notify();
        }
    }

    pub(crate) fn toggle_ultra_lite_domain(&mut self, domain: &str, cx: &mut Context<Self>) {
        let key = domain.trim().to_ascii_lowercase();
        if key.is_empty() {
            return;
        }
        let added = if self.ultra_lite_domains.contains(&key) {
            self.ultra_lite_domains.remove(&key);
            false
        } else {
            self.ultra_lite_domains.insert(key.clone());
            true
        };
        if let Ok(raw) = serde_json::to_string_pretty(&self.ultra_lite_domains) {
            let _ = std::fs::write(resolve_profile_dir().join("ultra_lite_domains.json"), raw);
        }
        if added {
            if let Some(tid) = self.state.active_tab {
                self.engine.execute_js(tid, power_features::ULTRA_LITE_JS);
            }
            self.push_toast(ToastSeverity::Info, "Ultra-Lite activado", format!("Animaciones pausadas en {key}."), None, Some(Duration::from_secs(3)), cx);
        } else {
            if let Some(tid) = self.state.active_tab {
                self.engine.reload(tid);
            }
        }
        cx.notify();
    }

    fn apply_audio_ducking(&mut self, trigger_tab: TabId, playing: bool) {
        if !self.auto_audio_ducking {
            return;
        }
        let playing_ids: Vec<(TabId, f32, bool)> = self
            .state
            .tabs
            .iter()
            .filter(|t| t.is_playing_audio && !t.is_muted)
            .map(|t| (t.id, t.volume, t.is_muted))
            .collect();
        if playing && playing_ids.len() >= 2 {
            // Duck earlier playing tabs down to 20% while keeping trigger_tab loud!
            for (tid, vol, muted) in playing_ids {
                if tid != trigger_tab && !self.ducked_tabs.contains_key(&tid) && vol > 0.25 {
                    self.ducked_tabs.insert(tid, vol);
                    if let Some(t) = self.state.tabs.iter_mut().find(|t| t.id == tid) {
                        t.volume = 0.20;
                    }
                    self.engine.set_tab_audio(tid, 0.20, muted);
                }
            }
        } else if playing_ids.len() <= 1 && !self.ducked_tabs.is_empty() {
            self.restore_all_ducked_tabs();
        }
    }

    fn route_and_open_url(&mut self, url: &str, cx: &mut Context<Self>) {
        if let Some(rule) = power_features::match_tab_route(&self.tab_routes, url).cloned() {
            match rule.target {
                power_features::RouteTarget::Glance => {
                    let ws = self.state.active_workspace;
                    let gid = self.state.create_tab(ws, None, "Glance…", url);
                    self.side_panel_tabs.insert(gid);
                    self.side_panel_tab = Some(gid);
                    self.glance_active = true;
                    self.settings_page = None;
                    cx.notify();
                    return;
                }
                power_features::RouteTarget::Incognito => {
                    self.pending_incognito_window = true;
                    cx.notify();
                    return;
                }
                power_features::RouteTarget::Workspace(ws_name) => {
                    let ws_id = self
                        .state
                        .workspaces
                        .iter()
                        .find(|w| w.name.eq_ignore_ascii_case(&ws_name))
                        .map(|w| w.id)
                        .unwrap_or_else(|| self.state.create_workspace(&ws_name, GroupColor::Cyan, false));
                    self.state.active_workspace = ws_id;
                    let tid = self.state.create_tab(ws_id, None, "Cargando…", url);
                    let _ = self.state.select_tab(tid);
                    self.omnibox_text = url.to_string();
                    cx.notify();
                    return;
                }
            }
        }
        let ws = self.state.active_workspace;
        let id = self.state.create_tab(ws, None, "Cargando…", url);
        if self.is_incognito_window {
            self.engine.set_tab_incognito(id, true);
        }
        if self.state.select_tab(id).is_ok() {
            self.omnibox_editing = false;
            self.omnibox_text = url.to_string();
            let len = self.omnibox_text.chars().count();
            self.omnibox_anchor = len;
            self.omnibox_cursor = len;
            self.touch_mru(id);
        }
    }

    pub(crate) fn open_url_in_new_tab(&mut self, url: &str, cx: &mut Context<Self>) {
        self.route_and_open_url(url, cx);
        cx.notify();
    }

    pub(crate) fn open_url_in_split(&mut self, url: &str, cx: &mut Context<Self>) {
        let ws = self.state.active_workspace;
        let sec_id = self.state.create_tab(ws, None, "Cargando…", url);
        if self.is_incognito_window {
            self.engine.set_tab_incognito(sec_id, true);
        }
        self.split_tab = Some(sec_id);
        cx.notify();
    }

    #[allow(dead_code)]
    pub(crate) fn open_welcome_page(&mut self, cx: &mut Context<Self>) {
        let url = format_welcome_url(
            &self.welcome_url,
            self.search_engine,
            self.blocked_requests,
            self.state.perf.saved_by_sleep_mb,
        );
        if let Some(tab) = self.state.active_tab_mut() {
            tab.url = url.clone();
            tab.title = "Inicio — ZynkN".to_string();
            let tid = tab.id;
            if self.engine.has_live_browser(tid) {
                self.engine.navigate(tid, &url);
            }
        }
        self.settings_page = None;
        self.omnibox_text = "zynkn://inicio".to_string();
        let len = self.omnibox_text.chars().count();
        self.omnibox_anchor = len;
        self.omnibox_cursor = len;
        self.session_dirty = true;
        cx.notify();
    }

    pub(crate) fn open_onboarding_page(&mut self, cx: &mut Context<Self>) {
        let accent = self
            .state
            .workspaces
            .iter()
            .find(|w| w.id == self.state.active_workspace)
            .map(|w| w.accent)
            .unwrap_or(GroupColor::Rose);
        let url = format_onboarding_url(
            &self.onboarding_url,
            self.theme_preset,
            accent,
            self.search_engine,
            self.compact_mode,
            self.shield_enabled,
            self.network_cfg.block_third_party_cookies,
            self.https_only_enabled,
            self.auto_sleep_enabled,
            self.network_cfg.doh_provider,
        );
        self.settings_page = None;
        if let Some(tab) = self.state.active_tab_mut() {
            tab.url = url.clone();
            tab.title = "Bienvenido a ZynkN".to_string();
            let tid = tab.id;
            if self.engine.has_live_browser(tid) {
                self.engine.navigate(tid, &url);
            }
        }
        self.omnibox_text = "zynkn://bienvenida".to_string();
        let len = self.omnibox_text.chars().count();
        self.omnibox_anchor = len;
        self.omnibox_cursor = len;
        cx.notify();
    }

    fn handle_onboarding_action(&mut self, tab_id: TabId, json: &str, cx: &mut Context<Self>) {
        let Ok(val) = serde_json::from_str::<serde_json::Value>(json) else {
            return;
        };
        let kind = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
        match kind {
            "theme" => {
                let preset = match val.get("value").and_then(|v| v.as_str()).unwrap_or("") {
                    "oled" => ThemePreset::ObsidianOled,
                    "nord" => ThemePreset::NordAurora,
                    "catppuccin" => ThemePreset::CatppuccinMocha,
                    "daylight" => ThemePreset::SolarizedDaylight,
                    "cyber" => ThemePreset::CyberViolet,
                    _ => ThemePreset::MidnightCosmic,
                };
                self.theme_preset = preset;
                self.session_dirty = true;
                cx.notify();
            }
            "accent" => {
                let color = match val.get("value").and_then(|v| v.as_str()).unwrap_or("") {
                    "indigo" => GroupColor::Iris,
                    "cyan" => GroupColor::Cyan,
                    "emerald" => GroupColor::Emerald,
                    "amber" => GroupColor::Amber,
                    _ => GroupColor::Rose,
                };
                self.set_workspace_accent(color, cx);
                self.session_dirty = true;
            }
            "search_engine" => {
                let eng = match val.get("value").and_then(|v| v.as_str()).unwrap_or("") {
                    "google" => SearchEngine::Google,
                    "brave" => SearchEngine::Brave,
                    "bing" => SearchEngine::Bing,
                    "startpage" => SearchEngine::Startpage,
                    "perplexity" => SearchEngine::Perplexity,
                    _ => SearchEngine::DuckDuckGo,
                };
                self.search_engine = eng;
                self.session_dirty = true;
                cx.notify();
            }
            "compact_mode" => {
                let on = val.get("value").and_then(|v| v.as_bool()).unwrap_or(false);
                self.compact_mode = on;
                self.compact_revealed = false;
                self.session_dirty = true;
                cx.notify();
            }
            "shield_enabled" => {
                let on = val.get("value").and_then(|v| v.as_bool()).unwrap_or(true);
                self.shield_enabled = on;
                self.engine.set_shield_enabled(on);
                self.session_dirty = true;
                cx.notify();
            }
            "block_3pc" => {
                let on = val.get("value").and_then(|v| v.as_bool()).unwrap_or(false);
                self.network_cfg.block_third_party_cookies = on;
                self.network_cfg.save(&resolve_profile_dir());
                self.engine.set_block_third_party_cookies(on);
                cx.notify();
            }
            "doh" => {
                let prov = match val.get("value").and_then(|v| v.as_str()).unwrap_or("") {
                    "cloudflare" => zynkn_core::DohProvider::Cloudflare,
                    "cloudflare_security" => zynkn_core::DohProvider::CloudflareSecurity,
                    "quad9" => zynkn_core::DohProvider::Quad9,
                    "adguard" => zynkn_core::DohProvider::AdGuard,
                    _ => zynkn_core::DohProvider::Auto,
                };
                self.network_cfg.doh_provider = prov;
                self.network_cfg.save(&resolve_profile_dir());
                cx.notify();
            }
            "open_import" => {
                // Keep Onboarding tab intact so returning from Import resumes on the same step.
                self.open_settings_section(SettingsSection::Import, cx);
            }
            "open_extensions" => {
                self.close_all_popups_except(Some(PopupKind::Ext));
                self.extensions_popup_open = true;
                cx.notify();
            }
            "open_chrome_ext" => {
                self.open_settings_section(SettingsSection::Extensions, cx);
            }
            "open_incognito" => {
                self.new_incognito_workspace(cx);
            }
            "open_ram" => {
                self.close_all_popups_except(Some(PopupKind::Ram));
                self.ram_popup_open = true;
                cx.notify();
            }
            "auto_sleep_ws" => {
                let on = val.get("value").and_then(|v| v.as_bool()).unwrap_or(false);
                self.auto_sleep_other_workspace = on;
                self.session_dirty = true;
                cx.notify();
            }
            "open_glance" => {
                if let Some(target) = val
                    .get("url")
                    .and_then(|v| v.as_str())
                    .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
                {
                    let ws = self.state.active_workspace;
                    let gid = self.state.create_tab(ws, None, "Glance…", target);
                    self.side_panel_tabs.insert(gid);
                    self.side_panel_tab = Some(gid);
                    self.glance_active = true;
                    self.settings_page = None;
                    self.close_all_popups_except(None);
                    cx.notify();
                }
            }
            "open_new_window" => {
                let (sx, sy) = cursor_screen_pos().unwrap_or((240, 140));
                self.pending_new_window = Some((None, sx, sy));
                cx.notify();
            }
            "zoom_test" => {
                let z = val.get("value").and_then(|v| v.as_f64()).unwrap_or(1.0).clamp(0.5, 2.5);
                if let Some(url) = self.state.tabs.iter().find(|t| t.id == tab_id).map(|t| t.url.clone()) {
                    let dom = extract_domain(&url).to_lowercase();
                    if !dom.is_empty() {
                        if (z - 1.0).abs() < 0.01 {
                            self.zoom_by_domain.remove(&dom);
                        } else {
                            self.zoom_by_domain.insert(dom, z);
                        }
                    }
                }
                self.engine.set_zoom_factor(tab_id, z);
                cx.notify();
            }
            "https_only" => {
                let on = val.get("value").and_then(|v| v.as_bool()).unwrap_or(false);
                self.https_only_enabled = on;
                self.engine.set_https_only_enabled(on);
                self.session_dirty = true;
                cx.notify();
            }
            "auto_sleep" => {
                let on = val.get("value").and_then(|v| v.as_bool()).unwrap_or(true);
                self.auto_sleep_enabled = on;
                self.session_dirty = true;
                cx.notify();
            }
            "open_onboarding" => {
                self.open_onboarding_page(cx);
            }
            "open_url" => {
                if let Some(target) = val.get("url").and_then(|v| v.as_str()) {
                    let t = target.to_string();
                    self.open_url_in_new_tab(&t, cx);
                }
            }
            "open_sync" => {
                // Keep Onboarding tab intact so returning from Account Hub resumes cleanly!
                self.open_settings_section(SettingsSection::Sync, cx);
            }
            "finish" => {
                self.onboarding_version = ONBOARDING_VERSION;
                if self.zoom_by_domain.remove("archivo local").is_some() {
                    self.engine.set_zoom_factor(tab_id, 1.0);
                }
                let dest = val
                    .get("url")
                    .and_then(|v| v.as_str())
                    .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
                    .map(str::to_string);
                if let Some(target) = dest {
                    if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.url = target.clone();
                        tab.title = "Cargando…".to_string();
                        self.engine.navigate(tab_id, &target);
                    }
                    self.omnibox_text = target;
                } else {
                    let home = format_welcome_url(
                        &self.welcome_url,
                        self.search_engine,
                        self.blocked_requests,
                        self.state.perf.saved_by_sleep_mb,
                    );
                    if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.url = home.clone();
                        tab.title = "Inicio — ZynkN".to_string();
                        self.engine.navigate(tab_id, &home);
                    }
                    self.omnibox_text = "zynkn://inicio".to_string();
                }
                let len = self.omnibox_text.chars().count();
                self.omnibox_anchor = len;
                self.omnibox_cursor = len;
                self.force_save_session();
                cx.notify();
            }
            _ => {}
        }
    }

    #[allow(dead_code)]
    pub(crate) fn clear_favicon_cache(&mut self, cx: &mut Context<Self>) {
        self.favicon_cache.clear();
        let dir = resolve_profile_dir().join("favicons");
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let _ = std::fs::remove_file(entry.path());
            }
        }
        self.engine.reset_favicon_cache_flags();
        cx.notify();
    }

    pub(crate) fn media_tabs_for_popup(&self) -> Vec<Tab> {
        self.state
            .tabs
            .iter()
            .filter(|t| t.is_playing_audio || t.media.playing || t.media.has_media)
            .cloned()
            .collect()
    }

    fn estimate_tab_ram_mb(&self, tab_id: TabId) -> (f64, bool) {
        let is_live = self.engine.has_live_browser(tab_id);
        if !is_live {
            return (0.0, false);
        }
        // Compute each tab's own independent estimate from measured JS heap + DOM nodes so closing
        // sibling tabs NEVER dumps WebView2's shared GPU/browser/network memory onto the last tab.
        let url = self
            .state
            .tabs
            .iter()
            .find(|t| t.id == tab_id)
            .map(|t| t.url.as_str())
            .unwrap_or("");
        let is_local = url.starts_with("file:///") || url.starts_with("zynkn://");
        let base_mb = if is_local { 14.0 } else { 28.0 };
        let measured = if let Some(&(heap, nodes)) = self.tab_heap_metrics.get(&tab_id) {
            (heap * 1.4) + base_mb + (nodes as f64 / 450.0).min(40.0)
        } else if is_local {
            22.0
        } else {
            42.0
        };
        let cap = (self.state.perf.total_process_tree_ram_mb - self.state.perf.ui_process_ram_mb)
            .max(16.0);
        (measured.clamp(12.0, cap), true)
    }

    pub(crate) fn tab_memory_rows(&self) -> Vec<(Tab, f64, bool)> {
        self.state
            .tabs
            .iter()
            .map(|t| {
                let (mb, live) = self.estimate_tab_ram_mb(t.id);
                (t.clone(), mb, live)
            })
            .collect()
    }

    pub(crate) fn hovered_tab_preview_data(
        &self,
    ) -> Option<(Tab, f64, bool, Option<Arc<Image>>, Option<Arc<Image>>, u32)> {
        let (tid, since) = self.hovered_tab?;
        if self.state.active_tab == Some(tid) || since.elapsed() < Duration::from_millis(160) {
            return None;
        }
        let tab = self.state.tabs.iter().find(|t| t.id == tid)?.clone();
        let (ram_mb, is_live) = self.estimate_tab_ram_mb(tid);
        let domain = extract_domain(&tab.url).to_lowercase();
        let fav = self.favicon_cache.get(&domain).cloned();
        let thumb = self.tab_thumbnails.get(&tid).cloned();
        let (_, _, accent, _) = self.current_workspace();
        Some((tab, ram_mb, is_live, fav, thumb, accent))
    }

    fn toggle_split_view(&mut self, cx: &mut Context<Self>) {
        if self.split_tab.is_some() {
            if (self.split_ratio - 0.5).abs() < 0.05 {
                self.split_ratio = 0.65;
            } else if (self.split_ratio - 0.65).abs() < 0.05 {
                self.split_ratio = 0.35;
            } else {
                self.split_tab = None;
                self.split_ratio = 0.5;
            }
            cx.notify();
            return;
        }
        self.split_ratio = 0.5;
        let active = self.state.active_tab;
        let ws = self.state.active_workspace;
        let candidate = self
            .state
            .tabs
            .iter()
            .find(|t| t.workspace_id == ws && Some(t.id) != active)
            .or_else(|| self.state.tabs.iter().find(|t| Some(t.id) != active))
            .map(|t| t.id);

        if let Some(sec_id) = candidate {
            self.split_tab = Some(sec_id);
        } else {
            let sec_id = self.state.create_tab(ws, None, "Inicio — ZynkN", &self.welcome_url.clone());
            self.split_tab = Some(sec_id);
        }
        cx.notify();
    }

    fn swap_split_panes(&mut self, cx: &mut Context<Self>) {
        if let (Some(active), Some(sec)) = (self.state.active_tab, self.split_tab) {
            self.state.active_tab = Some(sec);
            self.split_tab = Some(active);
            if let Some(tab) = self.state.active_tab() {
                self.omnibox_text = self.display_url_for_omnibox(&tab.url);
                let len = self.omnibox_text.chars().count();
                self.omnibox_anchor = len;
                self.omnibox_cursor = len;
            }
            cx.notify();
        }
    }

    pub(crate) fn sleep_single_tab(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        if self.state.active_tab == Some(tab_id) {
            return;
        }
        if self.split_tab == Some(tab_id) {
            self.split_tab = None;
        }
        self.engine.close_tab(tab_id);
        if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.status = TabStatus::Sleeping;
            tab.is_playing_audio = false;
            tab.media.playing = false;
        }
        cx.notify();
    }

    pub(crate) fn create_quick_workspace(&mut self, cx: &mut Context<Self>) {
        let palette = [
            GroupColor::Cyan,
            GroupColor::Iris,
            GroupColor::Emerald,
            GroupColor::Amber,
            GroupColor::Rose,
        ];
        let n = self.state.workspaces.len() + 1;
        let accent = palette[n % palette.len()];
        let name = format!("Espacio {n}");
        let ws_id = self.state.create_workspace(&name, accent, false);
        let tab_id = self
            .state
            .create_tab(ws_id, None, "Inicio — ZynkN", &self.welcome_url.clone());
        self.state.active_workspace = ws_id;
        self.state.active_tab = Some(tab_id);
        self.split_tab = None;
        self.omnibox_text = "zynkn://inicio".to_string();
        let len = self.omnibox_text.chars().count();
        self.omnibox_anchor = len;
        self.omnibox_cursor = len;
        self.session_dirty = true;
        cx.notify();
    }

    pub(crate) fn confirm_new_bookmark_folder(&mut self, cx: &mut Context<Self>) {
        let name = self.new_folder_name.trim().to_string();
        if !name.is_empty() {
            let fid = self.state.create_bookmark_folder(&name, GroupColor::Cyan);
            self.selected_bookmark_folder = Some(fid);
        }
        self.new_folder_name.clear();
        self.creating_folder = false;
        cx.notify();
    }

    fn omnibox_selection_range(&self) -> (usize, usize) {
        if self.omnibox_anchor <= self.omnibox_cursor {
            (self.omnibox_anchor, self.omnibox_cursor)
        } else {
            (self.omnibox_cursor, self.omnibox_anchor)
        }
    }

    fn has_omnibox_selection(&self) -> bool {
        self.omnibox_anchor != self.omnibox_cursor
    }

    fn selected_omnibox_text(&self) -> &str {
        let (a, b) = self.omnibox_selection_range();
        let start = char_to_byte_idx(&self.omnibox_text, a);
        let end = char_to_byte_idx(&self.omnibox_text, b);
        &self.omnibox_text[start..end]
    }

    fn delete_omnibox_selection(&mut self) -> bool {
        if !self.has_omnibox_selection() {
            return false;
        }
        let (a, b) = self.omnibox_selection_range();
        let start = char_to_byte_idx(&self.omnibox_text, a);
        let end = char_to_byte_idx(&self.omnibox_text, b);
        self.omnibox_text.replace_range(start..end, "");
        self.omnibox_cursor = a;
        self.omnibox_anchor = a;
        true
    }

    fn omnibox_char_index_for_mouse_x(&self, mouse_x: f32, window: &Window) -> usize {
        let local_x = (mouse_x - OMNIBOX_TEXT_ORIGIN_X).max(0.0);
        if self.omnibox_text.is_empty() {
            return 0;
        }
        let font = window.text_style().font();
        let run = TextRun {
            len: self.omnibox_text.len(),
            font,
            color: rgb(TEXT_PRIMARY).into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let shaped = window.text_system().shape_line(
            SharedString::from(self.omnibox_text.clone()),
            px(OMNIBOX_FONT_SIZE),
            &[run],
            None,
        );
        let byte_idx = shaped.closest_index_for_x(px(local_x));
        self.omnibox_text[..byte_idx.min(self.omnibox_text.len())]
            .chars()
            .count()
    }

    fn touch_mru(&mut self, tab_id: TabId) {
        self.mru_tabs.retain(|&id| id != tab_id);
        self.mru_tabs.push(tab_id);
    }

    pub(crate) fn enforce_live_tab_cap(&mut self) {
        if !self.auto_sleep_enabled {
            return;
        }
        let active = self.state.active_tab;
        let split = self.split_tab;
        let side = self.side_panel_tab;
        let mut live_bg: Vec<TabId> = self
            .mru_tabs
            .iter()
            .copied()
            .filter(|&id| {
                Some(id) != active
                    && Some(id) != split
                    && Some(id) != side
                    && self.engine.has_live_browser(id)
                    && self
                        .state
                        .tabs
                        .iter()
                        .find(|t| t.id == id)
                        .is_some_and(|t| !t.is_playing_audio)
            })
            .collect();

        while live_bg.len() > self.max_live_bg_tabs {
            let victim = live_bg.remove(0);
            self.engine.close_tab(victim);
            if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == victim) {
                tab.status = TabStatus::Sleeping;
                tab.is_playing_audio = false;
                tab.media.playing = false;
            }
        }
    }

    fn drain_engine_events(&mut self, cx: &mut Context<Self>) -> bool {
        let events = self.engine.drain_events();
        if events.is_empty() {
            return false;
        }
        let now_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let mut pending_onb: Vec<(TabId, String)> = Vec::new();
        for event in events {
            match event {
                EngineEvent::TabCreated { tab_id } => {
                    self.touch_mru(tab_id);
                    if self.omnibox_editing && self.state.active_tab == Some(tab_id) {
                        self.engine.set_browser_focus(tab_id, false);
                        if let Some(parent) = self.parent_handle {
                            focus_host_window(parent);
                        }
                    }
                    if !self.startup_recorded {
                        self.startup_recorded = true;
                        let ms = self.startup_instant.elapsed().as_millis() as u64;
                        self.state.perf.startup_ms = ms;
                        let mem = sample_process_tree_memory();
                        self.state.perf.ui_process_ram_mb = mem.ui_process_ram_mb;
                        self.state.perf.total_process_tree_ram_mb = mem.total_tree_ram_mb;
                        self.state.perf.process_count = mem.process_count;
                        tracing::info!(
                            "Startup benchmark: first tab {:?} in {} ms | UI={:.1} MB priv | Tree={:.1} MB priv ({} procs)",
                            tab_id,
                            ms,
                            mem.ui_process_ram_mb,
                            mem.total_tree_ram_mb,
                            mem.process_count
                        );
                    }
                }
                EngineEvent::TitleChanged { tab_id, title } => {
                    let is_incog = self.tab_is_incognito(tab_id);
                    let mut hist: Option<(String, String)> = None;
                    if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
                        let url = tab.url.clone();
                        let is_ext_popup = url.to_ascii_lowercase().ends_with("/popup.html");
                        if is_ext_popup
                            && (title.trim().is_empty()
                                || title.eq_ignore_ascii_case("popup.html"))
                        {
                            // Preserve the extension's friendly display name instead of "popup.html"!
                        } else {
                            tab.title = if title.trim().is_empty() {
                                url.clone()
                            } else {
                                title
                            };
                        }
                        if !is_incog && !url.starts_with("file://") {
                            let _ = self.store.record_visit(tab_id, &url, &tab.title, now_secs);
                            hist = Some((url, tab.title.clone()));
                        }
                    }
                    if let Some((u, t)) = hist {
                        self.record_history_item(&u, &t);
                    }
                }
                EngineEvent::AddressChanged { tab_id, url } => {
                    let is_incog = self.tab_is_incognito(tab_id);
                    let mut hist: Option<(String, String)> = None;
                    if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.url = url.clone();
                        if !is_incog && !url.starts_with("file://") && !tab.title.is_empty() {
                            let _ = self.store.record_visit(tab_id, &url, &tab.title, now_secs);
                            hist = Some((url.clone(), tab.title.clone()));
                        }
                    }
                    if let Some((u, t)) = hist {
                        self.record_history_item(&u, &t);
                    }
                    if self.state.active_tab == Some(tab_id) && !self.omnibox_editing {
                        self.omnibox_text = self.display_url_for_omnibox(&url);
                        let len = self.omnibox_text.chars().count();
                        self.omnibox_anchor = len;
                        self.omnibox_cursor = len;
                    }
                }
                EngineEvent::LoadingStateChanged {
                    tab_id,
                    is_loading,
                    can_go_back,
                    can_go_forward,
                } => {
                    let mut auto_lang: Option<String> = None;
                    if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
                        let finished = tab.status == TabStatus::Loading && !is_loading;
                        tab.status = if is_loading {
                            TabStatus::Loading
                        } else {
                            TabStatus::Idle
                        };
                        tab.can_go_back = can_go_back;
                        tab.can_go_forward = can_go_forward;
                        if finished
                            && (tab.url.starts_with("http://") || tab.url.starts_with("https://"))
                        {
                            let dom = extract_domain(&tab.url).to_lowercase();
                            auto_lang = self.auto_translate_domains.get(&dom).cloned();
                        }
                    }
                    if let Some(lang) = auto_lang {
                        self.translation_state
                            .insert(tab_id, (lang.clone(), 0, 1, None));
                        self.engine.start_in_place_translate(tab_id, &lang);
                    }
                }
                EngineEvent::AudioPlayingChanged { tab_id, playing } => {
                    if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.is_playing_audio = playing;
                    }
                    self.apply_audio_ducking(tab_id, playing);
                }
                EngineEvent::MediaStateChanged {
                    tab_id,
                    has_media,
                    playing,
                    paused,
                    is_live,
                    current_secs,
                    duration_secs,
                } => {
                    if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
                        tab.media.has_media = has_media;
                        tab.media.playing = playing;
                        tab.media.paused = paused;
                        tab.media.is_live = is_live;
                        tab.media.current_secs = current_secs;
                        tab.media.duration_secs = duration_secs;
                        tab.is_playing_audio = playing;
                    }
                }
                EngineEvent::BrowserFocused { tab_id } => {
                    if self.omnibox_editing
                        && self.omnibox_focused_at.elapsed() < Duration::from_millis(1800)
                    {
                        self.engine.set_browser_focus(tab_id, false);
                        if let Some(parent) = self.parent_handle {
                            focus_host_window(parent);
                        }
                    } else if (self.state.active_tab == Some(tab_id)
                        || self.split_tab == Some(tab_id))
                        && self.omnibox_focused_at.elapsed() > Duration::from_millis(700)
                    {
                        self.omnibox_editing = false;
                        self.omnibox_dragging = false;
                        self.close_all_popups_except(None);
                        self.hovered_tab = None;
                        self.selected_suggestion = 0;
                        if let Some(tab) = self.state.active_tab() {
                            self.omnibox_text = tab.url.clone();
                            let len = self.omnibox_text.chars().count();
                            self.omnibox_anchor = len;
                            self.omnibox_cursor = len;
                        }
                    }
                }
                EngineEvent::GlanceRequested { url } => {
                    let ws = self.state.active_workspace;
                    let gid = self.state.create_tab(ws, None, "Glance…", &url);
                    self.side_panel_tabs.insert(gid);
                    self.side_panel_tab = Some(gid);
                    self.glance_active = true;
                    self.settings_page = None;
                    self.close_all_popups_except(None);
                }
                EngineEvent::OpenUrlInNewTab { url } => {
                    let ws = self.state.active_workspace;
                    let new_id = self.state.create_tab(ws, None, "Cargando…", &url);
                    if self.is_incognito_window {
                        self.engine.set_tab_incognito(new_id, true);
                    }
                    if self.state.select_tab(new_id).is_ok() {
                        self.omnibox_editing = false;
                        self.omnibox_text = url;
                        let len = self.omnibox_text.chars().count();
                        self.omnibox_anchor = len;
                        self.omnibox_cursor = len;
                        self.touch_mru(new_id);
                    }
                }
                EngineEvent::FaviconReady { domain, png_bytes } => {
                    let img = Arc::new(Image::from_bytes(ImageFormat::Png, png_bytes));
                    self.favicon_cache.insert(domain.to_lowercase(), img);
                }
                EngineEvent::TabThumbnailReady { tab_id, jpeg_bytes } => {
                    if !self.tab_is_incognito(tab_id) {
                        let img = Arc::new(Image::from_bytes(ImageFormat::Jpeg, jpeg_bytes));
                        self.tab_thumbnails.insert(tab_id, img);
                    }
                }
                EngineEvent::TabHeapMetrics {
                    tab_id,
                    js_heap_mb,
                    nodes,
                } => {
                    self.tab_heap_metrics.insert(tab_id, (js_heap_mb, nodes));
                }
                EngineEvent::ContextMenuRequested(info) => {
                    self.close_all_popups_except(Some(PopupKind::Ctx));
                    self.context_menu = Some(info);
                    self.context_menu_opened_at = Some(Instant::now());
                }
                EngineEvent::TranslationBatchReady {
                    tab_id,
                    lang,
                    offset,
                    total,
                    translated,
                } => {
                    let count = translated.len();
                    self.engine.apply_translation_batch(tab_id, offset, &translated);
                    let entry = self
                        .translation_state
                        .entry(tab_id)
                        .or_insert_with(|| (lang.clone(), 0, total, None));
                    entry.0 = lang;
                    entry.1 = (entry.1 + count).min(total);
                    entry.2 = total;
                    entry.3 = None;
                }
                EngineEvent::TranslationProgress {
                    tab_id,
                    lang,
                    done,
                    total,
                    error,
                } => {
                    if total == 0 && error.is_none() {
                        self.translation_state.remove(&tab_id);
                    } else {
                        self.translation_state
                            .insert(tab_id, (lang, done, total, error));
                    }
                }
                EngineEvent::DownloadUpdated(info) => {
                    let completed_now = info.is_complete
                        && !self
                            .downloads
                            .iter()
                            .any(|d| d.id == info.id && d.is_complete);
                    let f_name = info.file_name.clone();
                    let f_path = info.full_path.clone();
                    if let Some(existing) = self.downloads.iter_mut().find(|d| d.id == info.id) {
                        *existing = info;
                    } else {
                        self.downloads.push(info);
                    }
                    if completed_now {
                        self.push_toast(
                            ToastSeverity::Info,
                            "Descarga completada",
                            f_name,
                            Some(ToastAction::OpenPath(f_path)),
                            Some(Duration::from_secs(7)),
                            cx,
                        );
                    }
                }
                EngineEvent::ShortcutTriggered { action } => {
                    self.pending_shortcut_action = Some(action);
                }
                EngineEvent::OnboardingAction { tab_id, json } => {
                    pending_onb.push((tab_id, json));
                }
                EngineEvent::ExtensionAction { ext_id, json } => {
                    let valid_ext = !self.disabled_extensions.contains(&ext_id)
                        && self.extensions.iter().any(|e| e.manifest.id.eq_ignore_ascii_case(&ext_id));
                    if valid_ext {
                        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&json) {
                            if val.get("type").and_then(|v| v.as_str()) == Some("exec") {
                                if let Some(js) = val.get("js").and_then(|v| v.as_str()) {
                                    if let Some(active) = self.state.active_tab {
                                        self.engine.execute_js(active, js);
                                    }
                                }
                            }
                        }
                    }
                }
                EngineEvent::ZoomChanged { tab_id, factor } => {
                    if let Some(url) = self.state.tabs.iter().find(|t| t.id == tab_id).map(|t| t.url.clone()) {
                        let dom = extract_domain(&url).to_lowercase();
                        if !dom.is_empty() {
                            if (factor - 1.0).abs() < 0.01 {
                                self.zoom_by_domain.remove(&dom);
                            } else {
                                self.zoom_by_domain.insert(dom, factor);
                            }
                            self.session_dirty = true;
                        }
                    }
                }
                EngineEvent::BlockedTracker { total_blocked } => {
                    self.blocked_requests = total_blocked;
                    self.state.perf.blocked_requests = total_blocked;
                }
                EngineEvent::TabClosed { .. } => {}
                EngineEvent::FindResult { tab_id, active, total } => {
                    if self.state.active_tab == Some(tab_id) {
                        self.find_active = active;
                        self.find_total = total;
                    }
                }
                EngineEvent::PageTextExtracted { title, url, text, .. } => {
                    if let Some(mode) = self.ai_pending_mode.take() {
                        let sys = match mode.as_str() {
                            "explain" => "Explica de forma clara y en viñetas los conceptos clave de esta página en español.",
                            "ask" => "Responde en español basándote en el texto visible de esta página web.",
                            _ => "Haz un resumen claro, estructurado y breve en español de esta página web.",
                        };
                        let user = if mode == "ask" && !self.ai_prompt_input.trim().is_empty() {
                            format!("Pregunta: {}\n\nTítulo: {title}\nURL: {url}\n\n{text}", self.ai_prompt_input.trim())
                        } else {
                            format!("Título: {title}\nURL: {url}\n\n{text}")
                        };
                        self.spawn_ai_request(sys, user, cx);
                    }
                }
                EngineEvent::CaptureCompleted { path, error, .. } => {
                    if let Some(err) = error {
                        self.push_toast(ToastSeverity::Warning, "Error al capturar", err, None, Some(Duration::from_secs(5)), cx);
                    } else {
                        self.push_toast(
                            ToastSeverity::Info,
                            "Captura PNG guardada",
                            path.clone(),
                            Some(ToastAction::OpenPath(path)),
                            Some(Duration::from_secs(7)),
                            cx,
                        );
                    }
                }
                EngineEvent::PdfExportCompleted { path, error, .. } => {
                    if let Some(err) = error {
                        self.push_toast(ToastSeverity::Warning, "Error exportando PDF", err, None, Some(Duration::from_secs(5)), cx);
                    } else {
                        self.push_toast(
                            ToastSeverity::Info,
                            "PDF exportado",
                            path.clone(),
                            Some(ToastAction::OpenPath(path)),
                            Some(Duration::from_secs(7)),
                            cx,
                        );
                    }
                }
                EngineEvent::BrowsingDataCleared { error } => {
                    if let Some(err) = error {
                        self.push_toast(ToastSeverity::Warning, "Error limpiando datos", err, None, Some(Duration::from_secs(5)), cx);
                    } else {
                        self.push_toast(ToastSeverity::Info, "Datos borrados", "Se limpiaron los datos seleccionados en WebView2.", None, Some(Duration::from_secs(4)), cx);
                    }
                }
                EngineEvent::UserscriptXhrRequest { tab_id, ext_id, req_id, method, url, body } => {
                    let allowlist = self
                        .extensions
                        .iter()
                        .find(|e| e.manifest.id == ext_id)
                        .map(|e| e.manifest.connect.clone())
                        .unwrap_or_default();
                    cx.spawn(async move |this, cx| {
                        let res = cx
                            .background_executor()
                            .spawn(async move {
                                zynkn_engine::cloud::fetch_url_for_userscript(
                                    &method,
                                    &url,
                                    Some(&body),
                                    &allowlist,
                                )
                            })
                            .await;
                        let _ = this.update(cx, |s, _| match res {
                            Ok((status, text)) => {
                                s.engine.reply_userscript_xhr(tab_id, req_id, status, &text, None);
                            }
                            Err(err) => {
                                let msg = err.to_string();
                                s.engine.reply_userscript_xhr(tab_id, req_id, 0, "", Some(&msg));
                            }
                        });
                    })
                    .detach();
                }
                EngineEvent::ProcessFailedCountChanged { count } => {
                    self.process_failed_count = count;
                }
                EngineEvent::PermissionSeen { domain, kind } => {
                    if !self.seen_permissions.iter().any(|(d, k)| d == &domain && k == &kind) {
                        self.seen_permissions.push((domain, kind));
                    }
                }
                EngineEvent::ChromeExtensionsChanged { list } => {
                    self.chrome_extensions = list;
                }
                EngineEvent::ChromeExtensionActionDone { message, ok } => {
                    self.chrome_ext_status = Some((message.clone(), ok));
                    self.push_toast(
                        if ok { ToastSeverity::Info } else { ToastSeverity::Warning },
                        "Extensiones de Chrome",
                        message,
                        None,
                        Some(Duration::from_secs(4)),
                        cx,
                    );
                }
                EngineEvent::SecurityWarning {
                    tab_id: _,
                    kind,
                    domain,
                    detail,
                } => {
                    let should_show = if matches!(kind.as_str(), "idn" | "tls") {
                        self.gpu_warned_keys.insert(format!("sec:{kind}:{domain}"))
                    } else {
                        true
                    };
                    if should_show {
                        let (sev, title, ttl) = match kind.as_str() {
                            "phishing" => (
                                ToastSeverity::Critical,
                                "Sitio de phishing bloqueado",
                                Some(Duration::from_secs(14)),
                            ),
                            "tls" => (
                                ToastSeverity::Critical,
                                "Conexión insegura bloqueada",
                                Some(Duration::from_secs(14)),
                            ),
                            "download_blocked" => (
                                ToastSeverity::Critical,
                                "Descarga peligrosa bloqueada",
                                Some(Duration::from_secs(14)),
                            ),
                            "download_exe" => (
                                ToastSeverity::Warning,
                                "Archivo ejecutable descargado",
                                Some(Duration::from_secs(10)),
                            ),
                            "idn" => (
                                ToastSeverity::Warning,
                                "Posible dominio engañoso (IDN)",
                                Some(Duration::from_secs(10)),
                            ),
                            _ => (
                                ToastSeverity::Warning,
                                "Aviso de seguridad",
                                Some(Duration::from_secs(10)),
                            ),
                        };
                        self.push_toast(sev, title, detail, None, ttl, cx);
                    }
                }
                EngineEvent::GpuHealthWarning {
                    tab_id,
                    kind,
                    domain,
                    detail,
                } => {
                    let dedupe = format!("{kind}:{domain}");
                    if self.gpu_warned_keys.insert(dedupe) {
                        if !self.boot_hardware_accel {
                            let (sev, title, ttl) = match kind.as_str() {
                                "gpu_crash" | "renderer_crash" => (
                                    ToastSeverity::Critical,
                                    "Inestabilidad sin aceleración GPU",
                                    None,
                                ),
                                "renderer_hung" | "webgl_lost" => (
                                    ToastSeverity::Critical,
                                    "Problema gráfico detectado (GPU off)",
                                    Some(Duration::from_secs(16)),
                                ),
                                _ => (
                                    ToastSeverity::Warning,
                                    "Rendimiento reducido sin GPU",
                                    Some(Duration::from_secs(12)),
                                ),
                            };
                            let msg = if domain.is_empty() {
                                detail
                            } else {
                                format!("{domain}: {detail}")
                            };
                            self.push_toast(
                                sev,
                                title,
                                msg,
                                Some(ToastAction::EnableGpuAndRestart),
                                ttl,
                                cx,
                            );
                        } else if matches!(kind.as_str(), "renderer_crash" | "renderer_hung") {
                            let msg = if domain.is_empty() {
                                detail
                            } else {
                                format!("{domain}: {detail}")
                            };
                            self.push_toast(
                                ToastSeverity::Warning,
                                "La pestaña dejó de responder",
                                msg,
                                Some(ToastAction::ReloadTab(tab_id)),
                                Some(Duration::from_secs(12)),
                                cx,
                            );
                        }
                    }
                }
            }
        }
        if !pending_onb.is_empty() {
            for (tid, json) in pending_onb {
                self.handle_onboarding_action(tid, &json, cx);
            }
        }
        true
    }

    pub(crate) fn current_workspace(&self) -> (WorkspaceId, String, u32, bool) {
        self.state
            .workspaces
            .iter()
            .find(|w| w.id == self.state.active_workspace)
            .map(|w| (w.id, w.name.clone(), w.accent.hex(), w.incognito))
            .unwrap_or((
                self.state.active_workspace,
                "Dev".to_string(),
                GroupColor::Rose.hex(),
                false,
            ))
    }

    pub(crate) fn build_suggestions(&self) -> Vec<SuggestionItem> {
        if !self.omnibox_editing {
            return Vec::new();
        }
        let raw = self.omnibox_text.trim();
        let q = raw.to_lowercase();
        let mut out: Vec<SuggestionItem> = Vec::new();
        let mut seen_urls = std::collections::HashSet::new();

        if !raw.is_empty() && !raw.starts_with('?') && !raw.starts_with('>') {
            let target = normalize_omnibox_input_with_engine(raw, self.search_engine);
            let is_search = target.starts_with(self.search_engine.search_prefix());
            out.push(SuggestionItem {
                label: if is_search {
                    format!("Buscar «{raw}»")
                } else {
                    target.clone()
                },
                subtitle: if is_search {
                    self.search_engine.label().to_string()
                } else {
                    "Ir al sitio".to_string()
                },
                badge: if is_search { "Buscar" } else { "Ir" },
                is_search,
                color: 0x9097A6,
                action: SuggestionAction::Navigate(target.clone()),
            });
            seen_urls.insert(target);
        }

        // Real saved bookmarks autocomplete
        for bm in &self.state.bookmarks {
            if out.len() >= MAX_SUGGESTIONS {
                break;
            }
            let dom = extract_domain(&bm.url);
            if !q.is_empty()
                && !bm.label.to_lowercase().contains(&q)
                && !dom.to_lowercase().contains(&q)
                && !bm.url.to_lowercase().contains(&q)
            {
                continue;
            }
            if seen_urls.insert(bm.url.clone()) {
                out.push(SuggestionItem {
                    label: bm.label.clone(),
                    subtitle: dom,
                    badge: "Marcador",
                    is_search: false,
                    color: bm.color.hex(),
                    action: SuggestionAction::Navigate(bm.url.clone()),
                });
            }
        }

        // Real browsing history autocomplete (most recent first!)
        for item in self.history_items.iter().rev() {
            if out.len() >= MAX_SUGGESTIONS {
                break;
            }
            let dom = extract_domain(&item.url);
            if !q.is_empty()
                && !item.title.to_lowercase().contains(&q)
                && !dom.to_lowercase().contains(&q)
                && !item.url.to_lowercase().contains(&q)
            {
                continue;
            }
            if seen_urls.insert(item.url.clone()) {
                out.push(SuggestionItem {
                    label: if item.title.trim().is_empty() {
                        dom.clone()
                    } else {
                        item.title.clone()
                    },
                    subtitle: dom,
                    badge: "Historial",
                    is_search: false,
                    color: 0x60A5FA,
                    action: SuggestionAction::Navigate(item.url.clone()),
                });
            }
        }

        for &(label, url, color) in KNOWN_SITES {
            if out.len() >= MAX_SUGGESTIONS {
                break;
            }
            let domain = extract_domain(url);
            if !q.is_empty()
                && !label.to_lowercase().contains(&q)
                && !domain.to_lowercase().contains(&q)
                && !url.to_lowercase().contains(&q)
            {
                continue;
            }
            if seen_urls.insert(url.to_string()) {
                out.push(SuggestionItem {
                    label: label.to_string(),
                    subtitle: domain,
                    badge: "Sitio",
                    is_search: false,
                    color,
                    action: SuggestionAction::Navigate(url.to_string()),
                });
            }
        }

        for tab in &self.state.tabs {
            if out.len() >= MAX_SUGGESTIONS {
                break;
            }
            if !q.is_empty()
                && !tab.title.to_lowercase().contains(&q)
                && !tab.url.to_lowercase().contains(&q)
            {
                continue;
            }
            if !q.is_empty() || seen_urls.insert(tab.url.clone()) {
                out.push(SuggestionItem {
                    label: tab.title.clone(),
                    subtitle: extract_domain(&tab.url),
                    badge: "Pestaña",
                    is_search: false,
                    color: 0x8B7CFF,
                    action: SuggestionAction::SwitchTab(tab.id),
                });
            }
        }

        for bm in &self.state.bookmarks {
            if out.len() >= MAX_SUGGESTIONS {
                break;
            }
            if !q.is_empty()
                && !bm.label.to_lowercase().contains(&q)
                && !bm.url.to_lowercase().contains(&q)
            {
                continue;
            }
            if seen_urls.insert(bm.url.clone()) {
                out.push(SuggestionItem {
                    label: bm.label.clone(),
                    subtitle: extract_domain(&bm.url),
                    badge: "Marcador",
                    is_search: false,
                    color: bm.color.hex(),
                    action: SuggestionAction::Navigate(bm.url.clone()),
                });
            }
        }

        if let Ok(entries) = self.store.search_history(&q, MAX_SUGGESTIONS) {
            for entry in entries {
                if out.len() >= MAX_SUGGESTIONS {
                    break;
                }
                if seen_urls.insert(entry.url.clone()) {
                    out.push(SuggestionItem {
                        label: if entry.title.is_empty() {
                            extract_domain(&entry.url)
                        } else {
                            entry.title
                        },
                        subtitle: entry.url.clone(),
                        badge: "Historial",
                        is_search: false,
                        color: 0x94A3B8,
                        action: SuggestionAction::Navigate(entry.url),
                    });
                }
            }
        }

        out
    }

    fn current_chrome_height(&self) -> f32 {
        let base_top = if self.compact_mode {
            self.compact_spring
                .position
                .clamp(0.0, TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT)
        } else {
            TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT
        };
        let bm = if self.compact_mode && !self.compact_revealed {
            0.0
        } else {
            self.bookmarks_spring
                .position
                .clamp(0.0, BOOKMARKS_BAR_HEIGHT)
        };
        base_top + bm
    }

    fn ensure_parent_and_sync_viewport(&mut self, window: &Window) {
        if self.shutting_down {
            return;
        }
        if self.parent_handle.is_none() {
            if let Ok(wh) = HasWindowHandle::window_handle(window) {
                self.parent_handle = NativeParentHandle::from_raw(wh.as_raw());
            }
        }
        let Some(parent) = self.parent_handle else {
            return;
        };
        if !self.icon_applied {
            self.icon_applied = true;
            apply_window_icon_png(parent, APP_ICON_PNG);
        }

        if self.settings_page.is_some() {
            self.engine.hide_active();
            return;
        }

        let vp = window.viewport_size();
        let scale = window.scale_factor();
        self.last_scale = scale.max(1.0);
        let chrome_h = self.current_chrome_height();
        let vp_w = f32::from(vp.width);
        let vp_h = (f32::from(vp.height) - chrome_h).max(1.0);
        let y_px = (chrome_h * scale).round() as i32;
        let h_px = (vp_h * scale).round().max(1.0) as i32;

        let Some(primary) = self.state.active_tab().cloned() else {
            self.engine.hide_active();
            return;
        };

        let secondary_opt = self
            .split_tab
            .filter(|&sid| sid != primary.id)
            .and_then(|sid| self.state.tabs.iter().find(|t| t.id == sid).cloned());

        let is_ext_panel = self.ext_popup_active;
        let _ = &self.side_panel_spring;
        let _ = is_ext_panel;
        let overlay_opt = self
            .side_panel_tab
            .filter(|&oid| oid != primary.id && Some(oid) != self.split_tab)
            .and_then(|oid| self.state.tabs.iter().find(|t| t.id == oid).cloned())
            .map(|tab| {
                if self.glance_active {
                    let gw = (vp_w * 0.76).clamp(420.0, 1080.0).min((vp_w - 40.0).max(260.0));
                    let gh = (vp_h * 0.80).clamp(300.0, 760.0).min((vp_h - 48.0).max(200.0));
                    let gx = (((vp_w - gw) * 0.5).max(16.0) * scale).round() as i32;
                    let gy = ((chrome_h + ((vp_h - gh) * 0.5).max(12.0) + SIDE_PANEL_HEADER_H) * scale).round() as i32;
                    (
                        tab,
                        SurfaceBounds::new(
                            gx,
                            gy,
                            (gw * scale).round() as i32,
                            ((gh - SIDE_PANEL_HEADER_H).max(180.0) * scale).round() as i32,
                        ),
                    )
                } else {
                    let ov_x = (66.0 * scale).round() as i32;
                    let ov_y = ((chrome_h + 10.0 + SIDE_PANEL_HEADER_H) * scale).round() as i32;
                    let target_w = if self.ext_popup_active {
                        self.side_panel_width.min(340.0)
                    } else {
                        self.side_panel_width
                    };
                    let ov_w = (target_w.min(vp_w - 84.0).max(260.0) * scale).round() as i32;
                    let ov_h = ((vp_h - 20.0 - SIDE_PANEL_HEADER_H).max(180.0) * scale).round() as i32;
                    (tab, SurfaceBounds::new(ov_x, ov_y, ov_w, ov_h))
                }
            });

        let ws_container_of = |ws_id: WorkspaceId| -> String {
            self.state
                .workspaces
                .iter()
                .find(|w| w.id == ws_id)
                .map(|w| w.container.clone())
                .unwrap_or_default()
        };
        self.engine
            .set_tab_container(primary.id, &ws_container_of(primary.workspace_id));
        if let Some(ref sec) = secondary_opt {
            self.engine
                .set_tab_container(sec.id, &ws_container_of(sec.workspace_id));
        }
        if let Some((ref ov_tab, _)) = overlay_opt {
            self.engine
                .set_tab_container(ov_tab.id, &ws_container_of(ov_tab.workspace_id));
        }

        if let Some(sec) = secondary_opt {
            let ratio = self.split_ratio.clamp(0.25, 0.75);
            let half = ((vp_w - SPLIT_DIVIDER_PX) * ratio).max(1.0);
            let left_w = (half * scale).round().max(1.0) as i32;
            let right_x = ((half + SPLIT_DIVIDER_PX) * scale).round() as i32;
            let right_w = ((vp_w - half - SPLIT_DIVIDER_PX) * scale).round().max(1.0) as i32;
            let left_b = SurfaceBounds::new(0, y_px, left_w, h_px);
            let right_b = SurfaceBounds::new(right_x, y_px, right_w, h_px);
            self.engine.layout_panes(
                primary.id,
                &primary.url,
                left_b,
                Some((sec.id, &sec.url, right_b)),
                overlay_opt.as_ref().map(|(t, b)| (t.id, t.url.as_str(), *b)),
                parent,
            );
            self.touch_mru(primary.id);
            self.touch_mru(sec.id);
        } else {
            let full_w = (vp_w * scale).round().max(1.0) as i32;
            let bounds = SurfaceBounds::new(0, y_px, full_w, h_px);
            self.engine.layout_panes(
                primary.id,
                &primary.url,
                bounds,
                None,
                overlay_opt.as_ref().map(|(t, b)| (t.id, t.url.as_str(), *b)),
                parent,
            );
            self.touch_mru(primary.id);
        }
        if let Some((ref ov_tab, _)) = overlay_opt {
            self.touch_mru(ov_tab.id);
        }
        self.enforce_live_tab_cap();
    }

    fn store_popup_plans(&mut self, window: &Window) {
        if self.shutting_down {
            self.popup_plans = AllPopupPlans::default();
            return;
        }
        let Some(parent) = self.parent_handle else {
            return;
        };
        let minimized = is_window_minimized(parent) || !self.app_foreground;
        let scale = window.scale_factor();
        self.last_scale = scale.max(1.0);
        let vp_w = f32::from(window.viewport_size().width);
        let vp_h = f32::from(window.viewport_size().height);
        self.last_vp_w = vp_w;
        self.last_vp_h = vp_h;
        let chrome_h = self.current_chrome_height();

        let make_plan = |lx: f32, ly: f32, lw: f32, lh: f32| {
            let cx = (lx * scale).round() as i32;
            let cy = (ly * scale).round() as i32;
            let (sx, sy) = client_to_screen(parent, cx, cy);
            PopupPlan {
                visible: true,
                sx,
                sy,
                phys_w: (lw * scale).round() as i32,
                phys_h: (lh * scale).round() as i32,
                logical_w: lw,
                logical_h: lh,
                scale,
            }
        };

        let suggestions = self.build_suggestions();
        let sug = if self.omnibox_editing && !suggestions.is_empty() && !minimized {
            let lw = (vp_w - OMNIBOX_LEFT_X - 240.0).clamp(320.0, 820.0);
            let lh = suggestions.len() as f32 * SUG_ROW_HEIGHT + SUG_CHROME_PAD;
            make_plan(OMNIBOX_LEFT_X, TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT - 2.0, lw, lh)
        } else {
            PopupPlan::default()
        };

        let med = if self.media_popup_open && !minimized {
            let count = self.media_tabs_for_popup().len();
            let lh = if count == 0 {
                MEDIA_EMPTY_HEIGHT
            } else {
                (count.min(4) as f32 * MEDIA_CARD_HEIGHT)
                    + MEDIA_PADDING
                    + (count.min(4) - 1) as f32 * 10.0
            };
            make_plan(
                (vp_w - MEDIA_POPUP_WIDTH - 14.0).max(10.0),
                TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT + 4.0,
                MEDIA_POPUP_WIDTH,
                lh,
            )
        } else {
            PopupPlan::default()
        };

        let prev = if !minimized && !self.omnibox_editing {
            self.hovered_tab
                .and_then(|(tid, since)| {
                    if self.state.active_tab == Some(tid)
                        || since.elapsed() < Duration::from_millis(160)
                    {
                        return None;
                    }
                    let has_thumb = self.tab_thumbnails.contains_key(&tid);
                    let x = self.tab_bounds_x.get(&tid).copied()?;
                    Some((x, has_thumb))
                })
                .map(|(tab_x, has_thumb)| {
                    let lh = if has_thumb {
                        PREVIEW_POPUP_HEIGHT_WITH_THUMB
                    } else {
                        PREVIEW_POPUP_HEIGHT_COMPACT
                    };
                    let lx = tab_x.clamp(8.0, (vp_w - PREVIEW_POPUP_WIDTH - 8.0).max(8.0));
                    make_plan(lx, TAB_STRIP_HEIGHT + 2.0, PREVIEW_POPUP_WIDTH, lh)
                })
                .unwrap_or_default()
        } else {
            PopupPlan::default()
        };

        let set = if self.settings_popup_open && !minimized {
            let w = if self.settings_submenu_open {
                SETTINGS_POPUP_WIDTH + SETTINGS_SUBMENU_WIDTH + 8.0
            } else {
                SETTINGS_POPUP_WIDTH
            };
            make_plan(
                (vp_w - w - 10.0).max(8.0),
                TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT + 4.0,
                w,
                SETTINGS_POPUP_HEIGHT,
            )
        } else {
            PopupPlan::default()
        };

        // Floating Bookmarks Drawer — sits cleanly above right edge of webpage with crisp margin!
        let bm = if self.bookmarks_drawer_open && !minimized {
            let lh = (vp_h - chrome_h - 18.0).clamp(240.0, 740.0);
            make_plan(
                (vp_w - BOOKMARKS_POPUP_WIDTH - 10.0).max(8.0),
                chrome_h + 8.0,
                BOOKMARKS_POPUP_WIDTH,
                lh,
            )
        } else {
            PopupPlan::default()
        };

        // Floating RAM Inspector Popup — extra space for workspace RAM chips + sleep button!
        let ram = if self.ram_popup_open && !minimized {
            let row_count = self.state.tabs.len().clamp(1, 7);
            let lh = 148.0 + row_count as f32 * 50.0;
            make_plan(
                (vp_w - RAM_POPUP_WIDTH - 108.0).max(8.0),
                TAB_STRIP_HEIGHT + 4.0,
                RAM_POPUP_WIDTH,
                lh,
            )
        } else {
            PopupPlan::default()
        };

        // Floating Workspaces Switcher Card — anchored under the Workspace button!
        let ws = if self.workspaces_popup_open && !minimized {
            let ed_extra = if self.ws_editing_container.is_some() { 76.0 } else { 0.0 };
            let lh = 104.0 + self.state.workspaces.len().min(6) as f32 * 56.0 + ed_extra;
            make_plan(8.0, TAB_STRIP_HEIGHT + 4.0, WORKSPACES_POPUP_WIDTH + 48.0, lh)
        } else {
            PopupPlan::default()
        };

        // Floating In-Place Translator Card — anchored under the Languages button!
        let tr = if self.translate_popup_open && !minimized {
            make_plan(
                (vp_w - TRANSLATE_POPUP_WIDTH - 110.0).max(8.0),
                TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT + 4.0,
                TRANSLATE_POPUP_WIDTH,
                TRANSLATE_POPUP_HEIGHT,
            )
        } else {
            PopupPlan::default()
        };

        // Custom GPU Context Menu (either Tab Context Menu OR Webpage Context Menu!)
        let ctx = if let (Some((tid, tx, ty)), false) = (self.tab_context_menu, minimized) {
            let ws = self.state.active_workspace;
            let g_cnt = self
                .state
                .groups
                .iter()
                .filter(|g| g.workspace_id == ws)
                .count();
            let in_grp = self
                .state
                .tabs
                .iter()
                .find(|t| t.id == tid)
                .is_some_and(|t| t.group_id.is_some());
            let rows = 7usize + g_cnt + usize::from(in_grp);
            let lh = 34.0 + rows as f32 * 30.0;
            let lx = tx.clamp(8.0, (vp_w - CONTEXT_MENU_WIDTH - 8.0).max(8.0));
            let ly = ty.clamp(TAB_STRIP_HEIGHT - 2.0, (vp_h - lh - 8.0).max(8.0));
            make_plan(lx, ly, CONTEXT_MENU_WIDTH, lh)
        } else if let (Some(info), false) = (self.context_menu.as_ref(), minimized) {
            let pane_offset_x = if self.split_tab == Some(info.tab_id) {
                ((vp_w - SPLIT_DIVIDER_PX) * 0.5) + SPLIT_DIVIDER_PX
            } else {
                0.0
            };
            let mut rows = 4usize; // page actions (translate, theme, bookmark, inspect)
            let mut seps = 1usize;
            if !info.link_url.is_empty() {
                rows += 3;
                seps += 1;
            }
            if !info.image_url.is_empty() {
                rows += 2;
                seps += 1;
            }
            if !info.selection_text.trim().is_empty() {
                rows += 2;
                seps += 1;
            }
            if info.is_editable {
                rows += 6;
                seps += 1;
            }
            let lh = 46.0 + rows as f32 * 30.0 + seps as f32 * 7.0;
            let raw_x = pane_offset_x + info.x as f32;
            let raw_y = chrome_h + info.y as f32;
            let lx = raw_x.clamp(8.0, (vp_w - CONTEXT_MENU_WIDTH - 8.0).max(8.0));
            let ly = raw_y.clamp(8.0, (vp_h - lh - 8.0).max(8.0));
            make_plan(lx, ly, CONTEXT_MENU_WIDTH, lh)
        } else {
            PopupPlan::default()
        };

        // Floating Downloads Popup — anchored right under the toolbar Download icon!
        let dl = if self.downloads_popup_open && !minimized {
            let count = self.downloads.len().clamp(1, 5);
            let lh = if self.downloads.is_empty() {
                138.0
            } else {
                92.0 + count as f32 * 64.0
            };
            make_plan(
                (vp_w - DOWNLOADS_POPUP_WIDTH - 46.0).max(8.0),
                TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT + 4.0,
                DOWNLOADS_POPUP_WIDTH,
                lh,
            )
        } else {
            PopupPlan::default()
        };

        let ext = if self.extensions_popup_open && !minimized {
            make_plan(
                (vp_w - EXT_POPUP_WIDTH - 46.0).max(8.0),
                TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT + 4.0,
                EXT_POPUP_WIDTH,
                EXT_POPUP_HEIGHT.min((vp_h - 20.0).max(220.0)),
            )
        } else {
            PopupPlan::default()
        };

        // Two separate fixed-size Dock windows (edge pull-tab vs expanded capsule) so neither
        // HWND ever resizes between collapsed and expanded states (zero swapchain clip race!).
        let dock_visible = self.dock_enabled
            && !minimized
            && !self.shutting_down
            && self.app_foreground
            && self.settings_page.is_none();
        let dock_expanded = self.dock_expanded || self.side_panel_tab.is_some();
        let dock_edge = if dock_visible && !dock_expanded {
            let ly = chrome_h + ((vp_h - chrome_h - DOCK_COLLAPSED_HEIGHT) * 0.5).max(8.0);
            make_plan(2.0, ly, DOCK_COLLAPSED_WIDTH, DOCK_COLLAPSED_HEIGHT)
        } else {
            PopupPlan::default()
        };
        let dock = if dock_visible && dock_expanded {
            let app_count = self.dock_apps.len();
            let lh = 157.0 + app_count as f32 * 39.0;
            let ly = chrome_h + ((vp_h - chrome_h - lh) * 0.5).max(8.0);
            make_plan(10.0, ly, DOCK_POPUP_WIDTH, lh)
        } else {
            PopupPlan::default()
        };

        // Header strip sitting directly above the open Dock Side Web-Panel or centered Glance overlay
        let sph = if self.side_panel_tab.is_some() && !minimized && self.settings_page.is_none() {
            if self.glance_active {
                let avail_h = (vp_h - chrome_h).max(1.0);
                let gw = (vp_w * 0.76).clamp(420.0, 1080.0).min((vp_w - 40.0).max(260.0));
                let gh = (avail_h * 0.80).clamp(300.0, 760.0).min((avail_h - 48.0).max(200.0));
                let gx = ((vp_w - gw) * 0.5).max(16.0);
                let gy = chrome_h + ((avail_h - gh) * 0.5).max(12.0);
                make_plan(gx, gy, gw, SIDE_PANEL_HEADER_H)
            } else {
                let target_w = if self.ext_popup_active {
                    self.side_panel_width.min(340.0)
                } else {
                    self.side_panel_width
                };
                let lw = target_w.min(vp_w - 84.0).max(260.0);
                make_plan(66.0, chrome_h + 10.0, lw, SIDE_PANEL_HEADER_H)
            }
        } else {
            PopupPlan::default()
        };

        // Fixed-width transparent tooltip window so changing text NEVER triggers swapchain resize!
        let tip = if !minimized {
            self.tooltip
                .as_ref()
                .filter(|t| t.since.elapsed() >= Duration::from_millis(220))
                .map(|t| {
                    let lx = (t.x - TOOLTIP_WIDTH * 0.5)
                        .clamp(8.0, (vp_w - TOOLTIP_WIDTH - 8.0).max(8.0));
                    let ly = t.y.clamp(8.0, (vp_h - TOOLTIP_HEIGHT - 8.0).max(8.0));
                    make_plan(lx, ly, TOOLTIP_WIDTH, TOOLTIP_HEIGHT)
                })
                .unwrap_or_default()
        } else {
            PopupPlan::default()
        };

        // Smart top-right Toast positioning: shifts neatly left when any right-side popup is open
        // so notifications NEVER cover Ajustes, Marcadores, Descargas, Extensiones, or Ctrl+F!
        let toast = if !minimized && !self.toasts.is_empty() {
            let visible: Vec<_> = self.toasts.iter().take(3).collect();
            let th: f32 = visible
                .iter()
                .map(|t| if t.action.is_some() { TOAST_ACTION_HEIGHT } else { TOAST_COMPACT_HEIGHT })
                .sum::<f32>()
                + (visible.len().saturating_sub(1) as f32) * TOAST_GAP;
            let right_occupied = if self.settings_popup_open {
                let sw = if self.settings_submenu_open {
                    SETTINGS_POPUP_WIDTH + SETTINGS_SUBMENU_WIDTH + 8.0
                } else {
                    SETTINGS_POPUP_WIDTH
                };
                sw + 22.0
            } else if self.bookmarks_drawer_open {
                BOOKMARKS_POPUP_WIDTH + 22.0
            } else if self.extensions_popup_open {
                EXT_POPUP_WIDTH + 22.0
            } else if self.downloads_popup_open {
                DOWNLOADS_POPUP_WIDTH + 22.0
            } else if self.media_popup_open {
                MEDIA_POPUP_WIDTH + 24.0
            } else if self.translate_popup_open {
                TRANSLATE_POPUP_WIDTH + 22.0
            } else {
                14.0
            };
            let lx = (vp_w - TOAST_POPUP_WIDTH - right_occupied).max(12.0);
            let ly_extra = if self.find_open && right_occupied <= 16.0 {
                FIND_POPUP_HEIGHT + 12.0
            } else {
                0.0
            };
            let ly = (chrome_h + 10.0 + ly_extra).min((vp_h - th - 12.0).max(8.0));
            make_plan(lx, ly, TOAST_POPUP_WIDTH, th)
        } else {
            PopupPlan::default()
        };

        let cmd = if !minimized && self.cmd_palette_open {
            let lx = ((vp_w - CMD_PALETTE_WIDTH) * 0.5).max(12.0);
            let ly = (chrome_h + 36.0).min((vp_h - CMD_PALETTE_HEIGHT - 16.0).max(12.0));
            make_plan(lx, ly, CMD_PALETTE_WIDTH, CMD_PALETTE_HEIGHT)
        } else {
            PopupPlan::default()
        };

        let find = if !minimized && self.find_open {
            let lx = (vp_w - FIND_POPUP_WIDTH - 18.0).max(12.0);
            let ly = (chrome_h + 8.0).max(8.0);
            make_plan(lx, ly, FIND_POPUP_WIDTH, FIND_POPUP_HEIGHT)
        } else {
            PopupPlan::default()
        };

        let site_info = if !minimized && self.site_info_popup_open {
            let (af_cnt, has_perms) = self
                .state
                .active_tab()
                .map(|t| {
                    let dom = extract_domain(&t.url).to_ascii_lowercase();
                    let locked = self.vault_master_enabled && !self.vault_unlocked;
                    let cnt = if locked {
                        0
                    } else {
                        zynkn_engine::vault::matching_vault_entries(&self.vault_entries, &t.url).len()
                    };
                    let hp = self
                        .seen_permissions
                        .iter()
                        .any(|(d, _)| d.eq_ignore_ascii_case(&dom));
                    (cnt, hp)
                })
                .unwrap_or((0, false));
            let sh = site_info_popup_height(af_cnt, self.site_info_show_qr, has_perms);
            let lx = 118.0_f32.min((vp_w - SITE_INFO_POPUP_WIDTH - 12.0).max(12.0));
            let ly = (chrome_h + 4.0).max(8.0);
            make_plan(lx, ly, SITE_INFO_POPUP_WIDTH, sh)
        } else {
            PopupPlan::default()
        };

        self.popup_plans = AllPopupPlans {
            sug,
            med,
            prev,
            set,
            bm,
            ram,
            ws,
            tr,
            ctx,
            dl,
            ext,
            dock,
            dock_edge,
            sph,
            tip,
            toast,
            cmd,
            find,
            site_info,
        };
    }

    fn process_pending_actions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(action) = self.pending_suggestion_action.take() {
            self.activate_suggestion(action, window, cx);
        }
        if let Some(tab_id) = self.pending_switch_tab.take() {
            self.select_tab(tab_id, window, cx);
        }
        if let Some(ws_id) = self.pending_switch_workspace.take() {
            self.switch_to_workspace(ws_id, window, cx);
        }
        // (Detached window spawning runs safely in the 50 ms async loop OUTSIDE render!)
        if let Some(action) = self.pending_shortcut_action.take() {
            self.dispatch_shortcut(&action, window, cx);
        }
    }

    fn focus_omnibox_from_click(
        &mut self,
        mouse_x: f32,
        click_count: usize,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(active) = self.state.active_tab {
            self.engine.set_browser_focus(active, false);
        }
        if let Some(parent) = self.parent_handle {
            focus_host_window(parent);
        }
        window.focus(&self.omnibox_focus, cx);
        self.omnibox_focused_at = Instant::now();
        self.close_all_popups_except(Some(PopupKind::Sug));

        if !self.omnibox_editing {
            self.omnibox_editing = true;
            if let Some(tab) = self.state.active_tab() {
                self.omnibox_text = self.display_url_for_omnibox(&tab.url);
            }
            self.omnibox_anchor = 0;
            self.omnibox_cursor = self.omnibox_text.chars().count();
            self.omnibox_dragging = false;
            self.selected_suggestion = 0;
            cx.notify();
            return;
        }

        let idx = self.omnibox_char_index_for_mouse_x(mouse_x, window);
        if click_count >= 3 {
            self.omnibox_anchor = 0;
            self.omnibox_cursor = self.omnibox_text.chars().count();
            self.omnibox_dragging = false;
        } else if click_count == 2 {
            let (s, e) = word_bounds_around(&self.omnibox_text, idx);
            self.omnibox_anchor = s;
            self.omnibox_cursor = e;
            self.omnibox_dragging = false;
        } else if shift {
            self.omnibox_cursor = idx;
            self.omnibox_dragging = true;
        } else {
            self.omnibox_anchor = idx;
            self.omnibox_cursor = idx;
            self.omnibox_dragging = true;
        }
        cx.notify();
    }

    fn focus_omnibox_select_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(active) = self.state.active_tab {
            self.engine.set_browser_focus(active, false);
        }
        if let Some(parent) = self.parent_handle {
            focus_host_window(parent);
        }
        window.focus(&self.omnibox_focus, cx);
        self.omnibox_focused_at = Instant::now();
        self.close_all_popups_except(Some(PopupKind::Sug));
        self.omnibox_editing = true;
        if let Some(tab) = self.state.active_tab() {
            self.omnibox_text = self.display_url_for_omnibox(&tab.url);
        }
        self.omnibox_anchor = 0;
        self.omnibox_cursor = self.omnibox_text.chars().count();
        self.omnibox_dragging = false;
        self.selected_suggestion = 0;
        cx.notify();
    }

    fn blur_omnibox(&mut self, cx: &mut Context<Self>) {
        self.omnibox_editing = false;
        self.omnibox_dragging = false;
        self.selected_suggestion = 0;
        if let Some(tab) = self.state.active_tab() {
            self.omnibox_text = self.display_url_for_omnibox(&tab.url);
            let len = self.omnibox_text.chars().count();
            self.omnibox_anchor = len;
            self.omnibox_cursor = len;
            self.engine.set_browser_focus(tab.id, true);
        }
        cx.notify();
    }

    fn step_animations(&mut self, window: &Window) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_anim_tick)
            .as_secs_f32()
            .clamp(0.0, 0.05);
        self.last_anim_tick = now;

        let mut animate = false;
        let bm_target = if self.bookmarks_open {
            BOOKMARKS_BAR_HEIGHT
        } else {
            0.0
        };
        if (self.bookmarks_spring.position - bm_target).abs() < 0.25
            && self.bookmarks_spring.velocity.abs() < 0.5
        {
            self.bookmarks_spring.position = bm_target;
            self.bookmarks_spring.velocity = 0.0;
        } else {
            self.bookmarks_spring = self
                .bookmarks_config
                .step(self.bookmarks_spring, bm_target, dt);
            animate = true;
        }

        // Silky-smooth 120 FPS spring for Zen Compact Mode reveal/collapse.
        let top_h = TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT;
        let cmp_target = if !self.compact_mode || self.compact_revealed {
            top_h
        } else {
            0.0
        };
        if (self.compact_spring.position - cmp_target).abs() < 0.3
            && self.compact_spring.velocity.abs() < 0.5
        {
            self.compact_spring.position = cmp_target;
            self.compact_spring.velocity = 0.0;
        } else {
            self.compact_spring = self
                .bookmarks_config
                .step(self.compact_spring, cmp_target, dt);
            animate = true;
        }

        // Ultra-lightweight GPU spring for smooth horizontal tab-strip scrolling (~16 bytes RAM, 0% idle CPU).
        if (self.tab_scroll_spring.position - self.tab_scroll_target_px).abs() < 0.4
            && self.tab_scroll_spring.velocity.abs() < 1.0
        {
            self.tab_scroll_spring.position = self.tab_scroll_target_px;
            self.tab_scroll_spring.velocity = 0.0;
            self.tab_scroll_px = self.tab_scroll_target_px;
        } else {
            self.tab_scroll_spring = self
                .bookmarks_config
                .step(self.tab_scroll_spring, self.tab_scroll_target_px, dt);
            self.tab_scroll_px = self.tab_scroll_spring.position.max(0.0);
            animate = true;
        }

        if animate {
            window.request_animation_frame();
        }
    }

    fn select_tab(&mut self, tab_id: TabId, _window: &Window, cx: &mut Context<Self>) {
        if self.state.select_tab(tab_id).is_ok() {
            self.session_dirty = true;
            self.settings_page = None;
            self.omnibox_editing = false;
            self.omnibox_dragging = false;
            self.hovered_tab = None;
            if self.split_tab == Some(tab_id) {
                self.split_tab = None;
            }
            self.touch_mru(tab_id);
            if let Some(url) = self.state.active_tab().map(|t| t.url.clone()) {
                self.omnibox_text = self.display_url_for_omnibox(&url);
                let len = self.omnibox_text.chars().count();
                self.omnibox_anchor = len;
                self.omnibox_cursor = len;
            }
            cx.notify();
        }
    }

    fn toggle_group(&mut self, group_id: TabGroupId, cx: &mut Context<Self>) {
        if let Ok(collapsed) = self.state.toggle_group_collapsed(group_id) {
            if collapsed {
                let active = self.state.active_tab;
                let split = self.split_tab;
                let to_sleep: Vec<TabId> = self
                    .state
                    .tabs
                    .iter()
                    .filter(|t| {
                        t.group_id == Some(group_id)
                            && Some(t.id) != active
                            && Some(t.id) != split
                            && !t.is_playing_audio
                            && t.status == TabStatus::Sleeping
                            && self.engine.has_live_browser(t.id)
                    })
                    .map(|t| t.id)
                    .collect();
                for id in to_sleep {
                    self.engine.close_tab(id);
                }
            }
            cx.notify();
        }
    }

    pub(crate) fn set_tab_volume(&mut self, tab_id: TabId, volume: f32, cx: &mut Context<Self>) {
        let v = volume.clamp(0.0, 1.0);
        let muted = v <= 0.001;
        if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
            tab.volume = v;
            tab.is_muted = muted;
        }
        self.engine.set_tab_audio(tab_id, v, muted);
        cx.notify();
    }

    pub(crate) fn toggle_tab_mute(&mut self, tab_id: TabId, cx: &mut Context<Self>) {
        let (vol, next_muted) =
            if let Some(tab) = self.state.tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.is_muted = !tab.is_muted;
                let restore_vol = if !tab.is_muted && tab.volume <= 0.001 {
                    tab.volume = 0.5;
                    0.5
                } else {
                    tab.volume
                };
                (restore_vol, tab.is_muted)
            } else {
                return;
            };
        self.engine.set_tab_audio(tab_id, vol, next_muted);
        cx.notify();
    }

    pub(crate) fn toggle_devtools(&mut self, cx: &mut Context<Self>) {
        if let (Some(tab_id), Some(parent)) = (self.state.active_tab, self.parent_handle) {
            let _opened = self.engine.toggle_dev_tools(tab_id, parent);
            cx.notify();
        }
    }

    fn switch_to_workspace(&mut self, ws_id: WorkspaceId, _window: &Window, cx: &mut Context<Self>) {
        let prev_ws = self.state.active_workspace;
        if self.state.switch_workspace(ws_id).is_ok() {
            if self.auto_sleep_other_workspace && prev_ws != ws_id {
                self.sleep_workspace_tabs(prev_ws, cx);
            }
            self.session_dirty = true;
            self.omnibox_editing = false;
            self.tab_scroll_px = 0.0;
            self.split_tab = None;
            if let Some(tab) = self.state.active_tab() {
                self.omnibox_text = tab.url.clone();
                let len = self.omnibox_text.chars().count();
                self.omnibox_anchor = len;
                self.omnibox_cursor = len;
                self.touch_mru(tab.id);
            } else {
                self.engine.hide_active();
                self.omnibox_text.clear();
                self.omnibox_anchor = 0;
                self.omnibox_cursor = 0;
            }
            cx.notify();
        }
    }

    fn open_url_in_active_or_new(&mut self, url: &str, window: &Window, cx: &mut Context<Self>) {
        let lower = url.trim().to_ascii_lowercase();
        if lower == "zynkn://ajustes" || lower == "zynkn://settings" {
            self.open_settings_section(SettingsSection::General, cx);
            return;
        }
        if lower == "zynkn://descargas" || lower == "zynkn://downloads" {
            self.open_settings_section(SettingsSection::Downloads, cx);
            return;
        }
        if lower == "zynkn://historial" || lower == "zynkn://history" {
            self.open_settings_section(SettingsSection::History, cx);
            return;
        }
        if lower == "zynkn://extensiones" || lower == "zynkn://extensions" {
            self.ext_tab = 0;
            self.open_settings_section(SettingsSection::Extensions, cx);
            return;
        }
        if lower == "zynkn://tienda" || lower == "zynkn://store" {
            self.open_extensions_store(cx);
            return;
        }
        if lower == "zynkn://sistema" || lower == "zynkn://system" {
            self.open_settings_section(SettingsSection::System, cx);
            return;
        }
        if lower == "zynkn://ia" || lower == "zynkn://ai" {
            self.open_settings_section(SettingsSection::Ai, cx);
            return;
        }
        if lower == "zynkn://marcadores" || lower == "zynkn://bookmarks" {
            self.open_settings_section(SettingsSection::Bookmarks, cx);
            return;
        }
        let resolved = if lower == "zynkn://juego" || lower == "zynkn://arcade" || lower == "zynkn://game" {
            let p = resolve_profile_dir().join("game.html");
            let _ = std::fs::write(&p, zynkn_engine::error_pages::build_game_page_html());
            let norm = p.to_string_lossy().replace('\\', "/");
            format!("file:///{norm}")
        } else if lower == "zynkn://inicio" || lower == "zynkn://home" {
            format_welcome_url(
                &self.welcome_url,
                self.search_engine,
                self.blocked_requests,
                self.state.perf.saved_by_sleep_mb,
            )
        } else if lower == "zynkn://guia" || lower == "zynkn://guide" {
            let accent = self
                .state
                .workspaces
                .iter()
                .find(|w| w.id == self.state.active_workspace)
                .map(|w| w.accent)
                .unwrap_or(GroupColor::Rose);
            let base = format_onboarding_url(
                &self.onboarding_url,
                self.theme_preset,
                accent,
                self.search_engine,
                self.compact_mode,
                self.shield_enabled,
                self.network_cfg.block_third_party_cookies,
                self.https_only_enabled,
                self.auto_sleep_enabled,
                self.network_cfg.doh_provider,
            );
            format!("{base}&mode=guia&step=3")
        } else if lower == "zynkn://bienvenida" || lower == "zynkn://onboarding" {
            let accent = self
                .state
                .workspaces
                .iter()
                .find(|w| w.id == self.state.active_workspace)
                .map(|w| w.accent)
                .unwrap_or(GroupColor::Rose);
            format_onboarding_url(
                &self.onboarding_url,
                self.theme_preset,
                accent,
                self.search_engine,
                self.compact_mode,
                self.shield_enabled,
                self.network_cfg.block_third_party_cookies,
                self.https_only_enabled,
                self.auto_sleep_enabled,
                self.network_cfg.doh_provider,
            )
        } else {
            url.to_string()
        };
        self.settings_page = None;
        self.omnibox_editing = false;
        self.omnibox_dragging = false;
        self.omnibox_text = self.display_url_for_omnibox(&resolved);
        let len = self.omnibox_text.chars().count();
        self.omnibox_anchor = len;
        self.omnibox_cursor = len;
        if let Some(tab) = self.state.active_tab_mut() {
            tab.url = resolved.clone();
            tab.is_playing_audio = false;
            tab.media = Default::default();
            let tab_id = tab.id;
            if self.engine.has_live_browser(tab_id) {
                self.engine.navigate(tab_id, &resolved);
                self.engine.set_browser_focus(tab_id, true);
            }
        } else {
            let ws = self.state.active_workspace;
            let id = self.state.create_tab(ws, None, "Cargando…", &resolved);
            if self.is_incognito_window {
                self.engine.set_tab_incognito(id, true);
            }
            self.select_tab(id, window, cx);
            return;
        }
        cx.notify();
    }

    fn activate_suggestion(
        &mut self,
        action: SuggestionAction,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            SuggestionAction::SwitchTab(tab_id) => self.select_tab(tab_id, window, cx),
            SuggestionAction::Navigate(url) => self.open_url_in_active_or_new(&url, window, cx),
        }
    }

    fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ws = self.state.active_workspace;
        let (title, url) = if self.is_incognito_window {
            ("Nueva pestaña (Incógnito)", "https://duckduckgo.com/".to_string())
        } else {
            (
                "Inicio — ZynkN",
                format_welcome_url(
                    &self.welcome_url,
                    self.search_engine,
                    self.blocked_requests,
                    self.state.perf.saved_by_sleep_mb,
                ),
            )
        };
        let id = self.state.create_tab(ws, None, title, &url);
        if self.is_incognito_window {
            self.engine.set_tab_incognito(id, true);
        }
        self.select_tab(id, window, cx);
        self.focus_omnibox_select_all(window, cx);
        self.engine.set_browser_focus(id, false);
        if let Some(parent) = self.parent_handle {
            focus_host_window(parent);
        }
        self.omnibox_text.clear();
        self.omnibox_anchor = 0;
        self.omnibox_cursor = 0;
        cx.notify();
    }

    fn close_tab(&mut self, tab_id: TabId, _window: &Window, cx: &mut Context<Self>) {
        if self.state.tabs.iter().any(|t| t.id == tab_id && t.pinned) {
            self.push_toast(
                ToastSeverity::Info,
                "Pestaña fijada",
                "Desfíjala desde el menú contextual antes de cerrarla.",
                None,
                Some(Duration::from_secs(3)),
                cx,
            );
            return;
        }
        let closed_title = if let Some(t) = self.state.tabs.iter().find(|t| t.id == tab_id) {
            if is_onboarding_url(&t.url) {
                self.onboarding_version = ONBOARDING_VERSION;
                self.session_dirty = true;
            }
            let ws_incog = self.is_incognito_window
                || self.state.workspaces.iter().any(|w| w.id == t.workspace_id && w.incognito);
            if !ws_incog && !is_onboarding_url(&t.url) {
                self.closed_tabs_stack
                    .push((t.workspace_id, t.title.clone(), t.url.clone()));
                if self.closed_tabs_stack.len() > 25 {
                    self.closed_tabs_stack.remove(0);
                }
            }
            (!ws_incog).then(|| t.title.clone())
        } else {
            None
        };
        self.engine.close_tab(tab_id);
        self.mru_tabs.retain(|&id| id != tab_id);
        self.tab_thumbnails.remove(&tab_id);
        self.tab_heap_metrics.remove(&tab_id);
        self.tab_bounds_x.remove(&tab_id);
        if self.split_tab == Some(tab_id) {
            self.split_tab = None;
        }
        if self.hovered_tab.is_some_and(|(id, _)| id == tab_id) {
            self.hovered_tab = None;
        }
        let _ = self.state.close_tab(tab_id);
        if let Some(tab) = self.state.active_tab() {
            self.omnibox_text = tab.url.clone();
            let len = self.omnibox_text.chars().count();
            self.omnibox_anchor = len;
            self.omnibox_cursor = len;
        } else {
            self.engine.hide_active();
            self.omnibox_text.clear();
            self.omnibox_anchor = 0;
            self.omnibox_cursor = 0;
        }
        if self.network_cfg.show_close_tab_toast {
            if let Some(ct) = closed_title {
                self.push_toast(
                    ToastSeverity::Info,
                    "Pestaña cerrada",
                    ct,
                    Some(ToastAction::UndoCloseTab),
                    Some(Duration::from_secs(5)),
                    cx,
                );
            }
        }
        cx.notify();
    }

    fn submit_omnibox(&mut self, window: &Window, cx: &mut Context<Self>) {
        let suggestions = self.build_suggestions();
        if self.selected_suggestion > 0 {
            if let Some(item) = suggestions.get(self.selected_suggestion) {
                let action = item.action.clone();
                self.activate_suggestion(action, window, cx);
                return;
            }
        }
        let raw = self.omnibox_text.clone();
        if raw.trim().to_ascii_lowercase().starts_with("zynkn://") {
            self.open_url_in_active_or_new(&raw, window, cx);
            return;
        }
        let (_, _, _, incognito) = self.current_workspace();
        match route_input(&raw, incognito, &self.ai_config) {
            Ok(RouteDecision::Navigate(_)) => {
                let url = normalize_omnibox_input_with_engine(&raw, self.search_engine);
                self.open_url_in_active_or_new(&url, window, cx);
            }
            Ok(RouteDecision::DelegateTo { prompt: _, .. }) => {
                self.omnibox_editing = false;
            }
            Ok(RouteDecision::Command(_cmd)) => {
                self.omnibox_editing = false;
            }
            Err(_err) => {
                self.omnibox_editing = false;
            }
        }
        cx.notify();
    }

    fn insert_text_at_cursor(&mut self, text: &str) {
        self.delete_omnibox_selection();
        let byte_idx = char_to_byte_idx(&self.omnibox_text, self.omnibox_cursor);
        self.omnibox_text.insert_str(byte_idx, text);
        self.omnibox_cursor += text.chars().count();
        self.omnibox_anchor = self.omnibox_cursor;
        self.selected_suggestion = 0;
    }

    pub(crate) fn bookmark_active_tab(
        &mut self,
        folder_id: Option<BookmarkFolderId>,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.state.active_tab().cloned() else {
            return;
        };
        let label = if tab.title.trim().is_empty() {
            extract_domain(&tab.url)
        } else {
            tab.title.chars().take(28).collect()
        };
        self.state
            .add_bookmark(folder_id, &label, &tab.url, GroupColor::Iris);
        self.bookmark_flash_until = Some(Instant::now() + Duration::from_millis(450));
        cx.notify();
    }

    fn reopen_last_closed_tab(&mut self, window: &Window, cx: &mut Context<Self>) {
        if let Some((ws, title, url)) = self.closed_tabs_stack.pop() {
            let id = self.state.create_tab(ws, None, &title, &url);
            self.select_tab(id, window, cx);
        }
    }

    fn cycle_active_tab(&mut self, delta: isize, window: &Window, cx: &mut Context<Self>) {
        let ws = self.state.active_workspace;
        let ids: Vec<TabId> = self
            .state
            .tabs
            .iter()
            .filter(|t| t.workspace_id == ws && !self.side_panel_tabs.contains(&t.id))
            .map(|t| t.id)
            .collect();
        if ids.len() <= 1 {
            return;
        }
        let cur = self
            .state
            .active_tab
            .and_then(|id| ids.iter().position(|&x| x == id))
            .unwrap_or(0);
        let next = (cur as isize + delta).rem_euclid(ids.len() as isize) as usize;
        self.select_tab(ids[next], window, cx);
    }

    fn dispatch_shortcut(
        &mut self,
        action: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            "devtools" => self.toggle_devtools(cx),
            "reload" => {
                if let Some(id) = self.state.active_tab {
                    self.engine.reload(id);
                }
            }
            "focus_omnibox" => self.focus_omnibox_select_all(window, cx),
            "reader_mode" => self.toggle_reader_mode(cx),
            "history" => self.open_settings_section(SettingsSection::History, cx),
            "command_palette" => self.open_command_palette(cx),
            "find_in_page" => self.open_find(cx),
            "capture_png" => self.capture_active_png(cx),
            "export_pdf" => self.export_active_pdf(cx),
            "new_incognito" => self.new_incognito_workspace(cx),
            "ai_sidecar" => self.open_settings_section(SettingsSection::Ai, cx),
            "clear_data" => self.open_settings_section(SettingsSection::Privacy, cx),
            "reopen_tab" => self.reopen_last_closed_tab(window, cx),
            "new_tab" => self.new_tab(window, cx),
            "close_tab" => {
                if let Some(id) = self.state.active_tab {
                    self.close_tab(id, window, cx);
                }
            }
            "next_tab" => self.cycle_active_tab(1, window, cx),
            "prev_tab" => self.cycle_active_tab(-1, window, cx),
            "bookmarks_drawer" => {
                let open = !self.bookmarks_drawer_open;
                self.close_all_popups_except(open.then_some(PopupKind::Bm));
                self.bookmarks_drawer_open = open;
                cx.notify();
            }
            "bookmarks_bar" => {
                self.bookmarks_open = !self.bookmarks_open;
                self.last_anim_tick = Instant::now();
                cx.notify();
            }
            "split_view" => self.toggle_split_view(cx),
            "bookmark_add" => self.bookmark_active_tab(None, cx),
            "downloads" => {
                let open = !self.downloads_popup_open;
                self.close_all_popups_except(open.then_some(PopupKind::Dl));
                self.downloads_popup_open = open;
                cx.notify();
            }
            "new_window" => {
                let (sx, sy) = cursor_screen_pos().unwrap_or((160, 100));
                self.pending_new_window = Some((None, sx, sy));
                cx.notify();
            }
            "zoom_in" => self.adjust_zoom(1, cx),
            "zoom_out" => self.adjust_zoom(-1, cx),
            "zoom_reset" => self.reset_zoom(cx),
            "settings" => self.open_settings_section(SettingsSection::General, cx),
            "toggle_compact" => {
                self.compact_mode = !self.compact_mode;
                self.compact_revealed = false;
                cx.notify();
            }
            act if act.starts_with("tab_") => {
                if let Ok(num) = act["tab_".len()..].parse::<usize>() {
                    let ws = self.state.active_workspace;
                    let ids: Vec<TabId> = self
                        .state
                        .tabs
                        .iter()
                        .filter(|t| t.workspace_id == ws && !self.side_panel_tabs.contains(&t.id))
                        .map(|t| t.id)
                        .collect();
                    if !ids.is_empty() {
                        let idx = if num == 9 {
                            ids.len() - 1
                        } else {
                            (num.saturating_sub(1)).min(ids.len() - 1)
                        };
                        self.select_tab(ids[idx], window, cx);
                    }
                }
            }
            _ => {}
        }
    }

    fn handle_global_shortcut(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        let shift = event.keystroke.modifiers.shift;
        let alt = event.keystroke.modifiers.alt;
        let key = event.keystroke.key.as_str();

        if key == "escape" {
            if self.cmd_palette_open {
                self.close_command_palette(cx);
                return;
            }
            if self.find_open {
                self.close_find(cx);
                return;
            }
            if self.glance_active {
                self.close_side_panel(cx);
            }
            self.close_all_popups_except(None);
            self.context_menu_opened_at = None;
            cx.notify();
            return;
        }
        if !ctrl && !alt && self.handle_sys_ai_theme_key(event, cx) {
            return;
        }
        let action: Option<&str> = if key.eq_ignore_ascii_case("f12")
            || (ctrl && shift && key.eq_ignore_ascii_case("i"))
        {
            Some("devtools")
        } else if ctrl && alt && key.eq_ignore_ascii_case("r") {
            Some("reader_mode")
        } else if ctrl && key.eq_ignore_ascii_case("h") {
            Some("history")
        } else if key.eq_ignore_ascii_case("f5") || (ctrl && key.eq_ignore_ascii_case("r")) {
            Some("reload")
        } else if (ctrl && key.eq_ignore_ascii_case("l")) || (alt && key.eq_ignore_ascii_case("d")) {
            Some("focus_omnibox")
        } else if ctrl && key.eq_ignore_ascii_case("k") {
            Some("command_palette")
        } else if ctrl && key.eq_ignore_ascii_case("f") {
            Some("find_in_page")
        } else if ctrl && key.eq_ignore_ascii_case("p") {
            Some("export_pdf")
        } else if ctrl && shift && key.eq_ignore_ascii_case("s") {
            Some("capture_png")
        } else if ctrl && shift && key.eq_ignore_ascii_case("n") {
            Some("new_incognito")
        } else if ctrl && shift && key.eq_ignore_ascii_case("a") {
            Some("ai_sidecar")
        } else if ctrl && shift && (key == "delete" || key == "backspace") {
            Some("clear_data")
        } else if ctrl && shift && key.eq_ignore_ascii_case("t") {
            Some("reopen_tab")
        } else if ctrl && key.eq_ignore_ascii_case("t") {
            Some("new_tab")
        } else if ctrl && key.eq_ignore_ascii_case("n") {
            Some("new_window")
        } else if ctrl && (key == "=" || key == "+") {
            Some("zoom_in")
        } else if ctrl && key == "-" {
            Some("zoom_out")
        } else if ctrl && key == "0" {
            Some("zoom_reset")
        } else if ctrl && key.eq_ignore_ascii_case("w") {
            Some("close_tab")
        } else if ctrl && key.eq_ignore_ascii_case("tab") {
            Some(if shift { "prev_tab" } else { "next_tab" })
        } else if ctrl && shift && key.eq_ignore_ascii_case("b") {
            Some("bookmarks_drawer")
        } else if ctrl && key.eq_ignore_ascii_case("b") {
            Some("bookmarks_bar")
        } else if ctrl && shift && key.eq_ignore_ascii_case("d") {
            Some("split_view")
        } else if ctrl && key.eq_ignore_ascii_case("d") {
            Some("bookmark_add")
        } else if ctrl && key.eq_ignore_ascii_case("j") {
            Some("downloads")
        } else if ctrl && shift && key.eq_ignore_ascii_case("c") {
            Some("toggle_compact")
        } else if ctrl && key == "," {
            Some("settings")
        } else if ctrl && key.len() == 1 {
            match key.chars().next() {
                Some('1') => Some("tab_1"),
                Some('2') => Some("tab_2"),
                Some('3') => Some("tab_3"),
                Some('4') => Some("tab_4"),
                Some('5') => Some("tab_5"),
                Some('6') => Some("tab_6"),
                Some('7') => Some("tab_7"),
                Some('8') => Some("tab_8"),
                Some('9') => Some("tab_9"),
                _ => None,
            }
        } else {
            None
        };
        if let Some(act) = action {
            self.dispatch_shortcut(act, window, cx);
        }
    }

    fn handle_omnibox_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        let shift = event.keystroke.modifiers.shift;
        let len = self.omnibox_text.chars().count();

        if ctrl && key.eq_ignore_ascii_case("a") {
            self.omnibox_anchor = 0;
            self.omnibox_cursor = len;
            cx.notify();
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("c") {
            let text = if self.has_omnibox_selection() {
                self.selected_omnibox_text().to_string()
            } else {
                self.omnibox_text.clone()
            };
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("x") {
            let text = if self.has_omnibox_selection() {
                self.selected_omnibox_text().to_string()
            } else {
                self.omnibox_text.clone()
            };
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            if !self.delete_omnibox_selection() {
                self.omnibox_text.clear();
                self.omnibox_anchor = 0;
                self.omnibox_cursor = 0;
            }
            self.selected_suggestion = 0;
            cx.notify();
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("v") {
            if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                let clean = text.replace(['\r', '\n'], "");
                self.insert_text_at_cursor(&clean);
                cx.notify();
            }
            return;
        }

        let suggestion_count = self.build_suggestions().len();
        match key {
            "enter" => self.submit_omnibox(window, cx),
            "escape" => self.blur_omnibox(cx),
            "down" => {
                if suggestion_count > 0 {
                    self.selected_suggestion = (self.selected_suggestion + 1) % suggestion_count;
                    cx.notify();
                }
            }
            "up" => {
                if suggestion_count > 0 {
                    self.selected_suggestion = if self.selected_suggestion == 0 {
                        suggestion_count - 1
                    } else {
                        self.selected_suggestion - 1
                    };
                    cx.notify();
                }
            }
            "left" => {
                if shift {
                    self.omnibox_cursor = self.omnibox_cursor.saturating_sub(1);
                } else if self.has_omnibox_selection() {
                    let (a, _) = self.omnibox_selection_range();
                    self.omnibox_cursor = a;
                    self.omnibox_anchor = a;
                } else {
                    self.omnibox_cursor = self.omnibox_cursor.saturating_sub(1);
                    self.omnibox_anchor = self.omnibox_cursor;
                }
                cx.notify();
            }
            "right" => {
                if shift {
                    self.omnibox_cursor = (self.omnibox_cursor + 1).min(len);
                } else if self.has_omnibox_selection() {
                    let (_, b) = self.omnibox_selection_range();
                    self.omnibox_cursor = b;
                    self.omnibox_anchor = b;
                } else {
                    self.omnibox_cursor = (self.omnibox_cursor + 1).min(len);
                    self.omnibox_anchor = self.omnibox_cursor;
                }
                cx.notify();
            }
            "home" => {
                self.omnibox_cursor = 0;
                if !shift {
                    self.omnibox_anchor = 0;
                }
                cx.notify();
            }
            "end" => {
                self.omnibox_cursor = len;
                if !shift {
                    self.omnibox_anchor = len;
                }
                cx.notify();
            }
            "backspace" => {
                if !self.delete_omnibox_selection() && self.omnibox_cursor > 0 {
                    let start = char_to_byte_idx(&self.omnibox_text, self.omnibox_cursor - 1);
                    let end = char_to_byte_idx(&self.omnibox_text, self.omnibox_cursor);
                    self.omnibox_text.replace_range(start..end, "");
                    self.omnibox_cursor -= 1;
                    self.omnibox_anchor = self.omnibox_cursor;
                }
                self.selected_suggestion = 0;
                cx.notify();
            }
            "delete" => {
                if !self.delete_omnibox_selection() && self.omnibox_cursor < len {
                    let start = char_to_byte_idx(&self.omnibox_text, self.omnibox_cursor);
                    let end = char_to_byte_idx(&self.omnibox_text, self.omnibox_cursor + 1);
                    self.omnibox_text.replace_range(start..end, "");
                }
                self.selected_suggestion = 0;
                cx.notify();
            }
            "space" => {
                if !ctrl && !event.keystroke.modifiers.alt {
                    self.insert_text_at_cursor(" ");
                    cx.notify();
                }
            }
            _ => {
                if !ctrl && !event.keystroke.modifiers.alt {
                    if let Some(ch) = event.keystroke.key_char.as_deref() {
                        if !ch.is_empty() && !ch.chars().any(|c| c.is_control()) {
                            self.insert_text_at_cursor(ch);
                            cx.notify();
                        }
                    } else if key.chars().count() == 1 {
                        self.insert_text_at_cursor(key);
                        cx.notify();
                    }
                }
            }
        }
    }

    /// Non-blocking close sequence:
    /// 1) Hides main + popup windows immediately so close feels instant.
    /// 2) Calls `engine.begin_shutdown()` without blocking the GPUI Win32 message loop,
    ///    preventing the cross-thread `DestroyWindow` deadlock on exit.
    /// 3) Polls every 16 ms until CEF finishes closing all child browsers, then tears down
    ///    popups, calls `cef::shutdown()`, removes the main window, and quits.
    fn begin_close(&mut self, cx: &mut Context<Self>) {
        if self.shutting_down {
            return;
        }
        self.shutting_down = true;
        self.force_save_session();
        self.popup_plans = AllPopupPlans::default();

        for slot in [
            &mut self.sug_popup,
            &mut self.med_popup,
            &mut self.prev_popup,
            &mut self.set_popup,
            &mut self.bm_popup,
            &mut self.ram_popup,
            &mut self.ws_popup,
            &mut self.tr_popup,
            &mut self.ctx_popup,
            &mut self.dl_popup,
            &mut self.ext_popup,
            &mut self.dock_popup,
            &mut self.dock_edge_popup,
            &mut self.sph_popup,
            &mut self.tip_popup,
            &mut self.toast_popup,
            &mut self.cmd_popup,
            &mut self.find_popup,
            &mut self.site_info_popup,
        ] {
            slot.visible = false;
            slot.last_plan = PopupPlan::default();
            if let Some(hwnd) = slot.hwnd {
                hide_window(hwnd);
            }
        }
        if let Some(parent) = self.parent_handle {
            hide_window(parent);
        }

        let run_forgetful = self.network_cfg.forgetful_browsing;
        let forgetful_allow = self.network_cfg.forgetful_allowlist.clone();
        if !run_forgetful {
            self.engine.begin_shutdown();
        }

        cx.spawn(async move |this, cx| {
            if run_forgetful {
                // Defer cookie pump outside `window.on_window_should_close` borrow so GPUI never
                // logs a nested RefCell borrow during visibility change.
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
                let _ = this.update(cx, |shell, _| {
                    shell.engine.clear_forgetful_cookies_except(&forgetful_allow);
                    shell.engine.begin_shutdown();
                });
            }
            let deadline = Instant::now() + Duration::from_millis(2500);
            let mut timed_out = false;
            loop {
                let ready = this
                    .read_with(cx, |shell, _| shell.engine.is_shutdown_ready())
                    .unwrap_or(true);
                if ready {
                    break;
                }
                if Instant::now() >= deadline {
                    timed_out = true;
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
            }

            let _ = cx.update(|app| {
                let (popup_handles, main_handle, should_restart) = this
                    .update(app, |shell, _| {
                        let popups: Vec<AnyWindowHandle> = [
                            &mut shell.sug_popup,
                            &mut shell.med_popup,
                            &mut shell.prev_popup,
                            &mut shell.set_popup,
                            &mut shell.bm_popup,
                            &mut shell.ram_popup,
                            &mut shell.ws_popup,
                            &mut shell.tr_popup,
                            &mut shell.ctx_popup,
                            &mut shell.dl_popup,
                            &mut shell.ext_popup,
                            &mut shell.dock_popup,
                            &mut shell.dock_edge_popup,
                            &mut shell.sph_popup,
                            &mut shell.tip_popup,
                            &mut shell.toast_popup,
                            &mut shell.cmd_popup,
                            &mut shell.find_popup,
                        ]
                        .into_iter()
                        .filter_map(|slot| slot.handle.take())
                        .collect();
                        let should_restart = shell.pending_restart;
                        shell.close_ready = true;
                        shell.engine.finish_shutdown(timed_out);
                        (popups, shell.main_window_handle.take(), should_restart)
                    })
                    .unwrap_or_default();

                for h in popup_handles {
                    let _ = app.update_window(h, |_, w, _| w.remove_window());
                }
                if let Some(h) = main_handle {
                    let _ = app.update_window(h, |_, w, _| w.remove_window());
                }
                if should_restart {
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = std::process::Command::new(exe)
                            .arg("--relaunch-after")
                            .arg(std::process::id().to_string())
                            .spawn();
                    }
                    let _ = OPEN_SHELL_WINDOWS.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                    app.quit();
                    return;
                }
                let remaining = OPEN_SHELL_WINDOWS
                    .fetch_sub(1, std::sync::atomic::Ordering::SeqCst)
                    .saturating_sub(1);
                if remaining == 0 {
                    app.quit();
                }
            });
        })
        .detach();
    }
}

impl Render for ZynknShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.process_pending_actions(window, cx);
        self.step_animations(window);
        self.ensure_parent_and_sync_viewport(window);
        self.store_popup_plans(window);

        let (active_ws, ws_name, accent, _) = self.current_workspace();
        let active_tab = self.state.active_tab().cloned();
        let active_tab_id = active_tab.as_ref().map(|t| t.id);
        let active_title = active_tab
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_default();
        let active_url = active_tab
            .as_ref()
            .map(|t| t.url.clone())
            .unwrap_or_default();
        let active_theme = active_tab
            .as_ref()
            .map(|t| t.theme_mode)
            .unwrap_or(PageThemeMode::Auto);
        let is_loading = active_tab
            .as_ref()
            .is_some_and(|t| t.status == TabStatus::Loading);
        let can_back = active_tab.as_ref().is_some_and(|t| t.can_go_back);
        let can_fwd = active_tab.as_ref().is_some_and(|t| t.can_go_forward);

        let groups = self
            .state
            .groups
            .iter()
            .filter(|g| g.workspace_id == active_ws)
            .cloned()
            .collect::<Vec<_>>();
        let ungrouped = self
            .state
            .tabs
            .iter()
            .filter(|t| {
                t.workspace_id == active_ws
                    && t.group_id.is_none()
                    && !self.side_panel_tabs.contains(&t.id)
            })
            .cloned()
            .collect::<Vec<_>>();
        let root_bookmarks = self
            .state
            .bookmarks
            .iter()
            .filter(|b| b.folder_id.is_none())
            .cloned()
            .collect::<Vec<_>>();
        let folders = self.state.bookmark_folders.clone();
        let active_media_count = self.media_tabs_for_popup().len();

        let perf = self.state.perf;
        let live_tab_count = self
            .state
            .tabs
            .iter()
            .filter(|t| self.engine.has_live_browser(t.id))
            .count();
        let sleeping_count = self
            .state
            .tabs
            .iter()
            .filter(|t| t.status == TabStatus::Sleeping)
            .count();
        let ram_pill = if sleeping_count > 0 {
            format!(
                "{:.0} MB · {} vivas · {}z",
                perf.total_process_tree_ram_mb, live_tab_count, sleeping_count
            )
        } else {
            format!(
                "{:.0} MB · {} vivas",
                perf.total_process_tree_ram_mb, live_tab_count
            )
        };

        let palette = self.palette();
        let is_maximized = self
            .parent_handle
            .map(is_native_window_maximized)
            .unwrap_or_else(|| window.is_maximized());
        let domain = if active_url.starts_with("file://") {
            if is_onboarding_url(&active_url) {
                "zynkn://bienvenida".to_string()
            } else {
                "zynkn://inicio".to_string()
            }
        } else {
            extract_domain(&active_url)
        };
        let bookmarks_height = self
            .bookmarks_spring
            .position
            .clamp(0.0, BOOKMARKS_BAR_HEIGHT);
        // Responsive tab width: tabs shrink smoothly down to 58px before wheel scroll kicks in!
        let vp_w_total = f32::from(window.viewport_size().width);
        let ram_pill_est_w = if !self.show_ram_pill {
            0.0
        } else if sleeping_count > 0 {
            192.0
        } else {
            156.0
        };
        let is_max = is_maximized;
        if is_max != self.last_is_maximized {
            self.last_is_maximized = is_max;
            self.engine.force_resize_active();
            if let Some(parent) = self.parent_handle {
                force_window_repaint(parent);
            }
            window.request_animation_frame();
        }
        let ws_est_w = 64.0 + ws_name.chars().count() as f32 * 6.8;
        let tab_viewport_w =
            (vp_w_total - (ws_est_w + 36.0 + 36.0 + ram_pill_est_w + 124.0 + 28.0)).max(160.0);
        let mut total_slots: f32 = ungrouped.len() as f32;
        let mut fixed_overhead: f32 = 8.0; // outer spacing (+ button sits cleanly outside viewport)
        if let Some((pri, sec)) = active_tab_id.zip(self.split_tab) {
            if pri != sec && self.state.tabs.iter().any(|t| t.id == sec) {
                // Split capsule holds two panes (~1.55 tab slots + swap/close overhead)
                total_slots -= 0.45;
                fixed_overhead += 34.0;
            }
        }
        for g in &groups {
            if g.collapsed {
                fixed_overhead += 132.0;
            } else {
                let cnt = self
                    .state
                    .tabs
                    .iter()
                    .filter(|t| t.group_id == Some(g.id))
                    .count();
                total_slots += cnt as f32;
                fixed_overhead += 44.0 + (cnt as f32) * 3.0;
            }
        }
        let item_gaps = (groups.len() + ungrouped.len()) as f32 * 5.0;
        fixed_overhead += item_gaps;
        let tab_w = if total_slots <= 0.01 {
            168.0
        } else {
            ((tab_viewport_w - fixed_overhead) / total_slots).clamp(58.0, 172.0)
        };
        self.current_tab_w = tab_w;
        let est_tabs_w = fixed_overhead + total_slots.max(0.0) * tab_w;
        let max_scroll = (est_tabs_w - tab_viewport_w).max(0.0);
        self.tab_scroll_target_px = self.tab_scroll_target_px.clamp(0.0, max_scroll);
        self.tab_scroll_px = self.tab_scroll_px.clamp(0.0, max_scroll);
        let scroll_offset = self.tab_scroll_px;
        let show_ram_pill = self.show_ram_pill;
        let is_split = self.split_tab.is_some();
        let active_favicon = if active_url.starts_with("file://") {
            Some(self.app_icon_image.clone())
        } else {
            self.favicon_cache
                .get(&extract_domain(&active_url).to_lowercase())
                .cloned()
        };

        let (sel_start_c, sel_end_c) = self.omnibox_selection_range();
        let has_sel = sel_start_c != sel_end_c;
        let (omni_pre, omni_sel, omni_post) = if self.omnibox_editing {
            let s_b = char_to_byte_idx(&self.omnibox_text, sel_start_c);
            let e_b = char_to_byte_idx(&self.omnibox_text, sel_end_c);
            (
                self.omnibox_text[..s_b].to_string(),
                self.omnibox_text[s_b..e_b].to_string(),
                self.omnibox_text[e_b..].to_string(),
            )
        } else {
            (String::new(), String::new(), String::new())
        };

        let ws_is_dev = ws_name.to_lowercase().contains("dev");
        let app_icon_for_btn = self.app_icon_image.clone();

        // Row 1: Frameless horizontal tab strip with upgraded Workspace pill + group capsules
        let tab_strip = div()
            .h(px(TAB_STRIP_HEIGHT))
            .w_full()
            .bg(rgb(palette.bg_tab_strip))
            .pl(px(8.0))
            .pr(px(4.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            // Upgraded sleek Workspace Switcher button (opens WorkspacesPopup card!)
            .child(
                div()
                    .id("ws-switcher-btn")
                    .flex_shrink_0()
                    .on_click(cx.listener(|this, _, _, cx| {
                        let open = !this.workspaces_popup_open;
                        this.close_all_popups_except(open.then_some(PopupKind::Ws));
                        this.workspaces_popup_open = open;
                        cx.notify();
                    }))
                    .h(px(30.0))
                    .pl(px(4.0))
                    .pr(px(8.0))
                    .rounded(px(9.0))
                    .bg(if self.workspaces_popup_open {
                        rgba((accent << 8) | 0x30)
                    } else {
                        rgba(0xFFFFFF0A)
                    })
                    .border_1()
                    .border_color(if self.workspaces_popup_open {
                        rgba((accent << 8) | 0x80)
                    } else {
                        rgba(0xFFFFFF14)
                    })
                    .hover(|s| s.bg(rgba((accent << 8) | 0x22)))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .cursor_pointer()
                    .child(
                        div()
                            .w(px(22.0))
                            .h(px(22.0))
                            .rounded(px(6.0))
                            .bg(rgba((accent << 8) | 0x36))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icons::icon(
                                if ws_is_dev {
                                    icons::CODE_DEVTOOLS
                                } else {
                                    icons::COMPASS
                                },
                                12.5,
                                accent,
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT_PRIMARY))
                            .whitespace_nowrap()
                            .child(ws_name),
                    )
                    .child(icons::icon(icons::CHEVRON_DOWN, 11.5, TEXT_MUTED)),
            )
            .when(self.is_incognito_window, |el| {
                el.child(
                    div()
                        .flex_shrink_0()
                        .h(px(26.0))
                        .px(px(8.0))
                        .rounded(px(8.0))
                        .bg(rgba(0x8B7CFF30))
                        .border_1()
                        .border_color(rgba(0x8B7CFF80))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(icons::icon(icons::EYE_OFF, 12.0, 0xC4B5FD))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xE9D5FF))
                                .child("Incógnito"),
                        ),
                )
            })
            // Scrollable tab container — hugs tabs tightly so `+` stays right next to the last tab!
            .child(
                div()
                    .id("tabs-viewport")
                    .flex_initial()
                    .min_w_0()
                    .h_full()
                    .overflow_hidden()
                    .on_scroll(cx.listener(move |this, event: &gpui::ScrollEvent, _, cx| {
                        let delta_y = f32::from(event.delta.pixel_delta(px(16.0)).y);
                        let delta_x = f32::from(event.delta.pixel_delta(px(16.0)).x);
                        let d = if delta_x.abs() > delta_y.abs() {
                            delta_x
                        } else {
                            delta_y
                        };
                        this.tab_scroll_target_px =
                            (this.tab_scroll_target_px - d).clamp(0.0, max_scroll);
                        this.last_anim_tick = Instant::now();
                        cx.notify();
                    }))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .ml(px(-scroll_offset))
                            .children(groups.into_iter().map(|group| {
                                let g_tabs = self
                                    .state
                                    .tabs
                                    .iter()
                                    .filter(|t| t.group_id == Some(group.id))
                                    .cloned()
                                    .collect::<Vec<_>>();
                                let g_color = group.color.hex();
                                let collapsed = group.collapsed;
                                let count = g_tabs.len();
                                let sleepy = g_tabs
                                    .iter()
                                    .filter(|t| t.status == TabStatus::Sleeping)
                                    .count();

                                div()
                                    .id(SharedString::from(format!("grp-cap-{}", group.id.0)))
                                    .flex_shrink_0()
                                    .on_mouse_up(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, _, cx| {
                                            this.drop_tab_on_group(group.id, cx);
                                        }),
                                    )
                                    .h(px(32.0))
                                    .px(px(3.0))
                                    .rounded(px(11.0))
                                    .bg(rgba((g_color << 8) | if self.dragging_tab.is_some() && self.drag_moved { 0x36 } else { 0x22 }))
                                    .border_1()
                                    .border_color(rgba((g_color << 8) | if self.dragging_tab.is_some() && self.drag_moved { 0xC8 } else { 0x62 }))
                                    .flex()
                                    .items_center()
                                    .gap(px(3.0))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("grp-{}", group.id.0)))
                                            .flex_shrink_0()
                                            .on_mouse_up(
                                                MouseButton::Left,
                                                cx.listener(move |this, _, _, cx| {
                                                    this.drop_tab_on_group(group.id, cx);
                                                }),
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_group(group.id, cx);
                                            }))
                                            .h(px(24.0))
                                            .px(px(7.0))
                                            .rounded(px(8.0))
                                            .bg(rgba((g_color << 8) | 0x42))
                                            .hover(|s| s.bg(rgba((g_color << 8) | 0x66)))
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .cursor_pointer()
                                            .child(icons::icon(
                                                if collapsed {
                                                    icons::FOLDER
                                                } else {
                                                    icons::FOLDER_OPEN
                                                },
                                                13.0,
                                                TEXT_PRIMARY,
                                            ))
                                            .when(collapsed, |el| {
                                                el.child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(rgb(TEXT_PRIMARY))
                                                        .whitespace_nowrap()
                                                        .child(format!("{} · {count}", group.name))
                                                        .when(sleepy > 0, |r| {
                                                            r.child(icons::icon(
                                                                icons::MOON,
                                                                10.5,
                                                                TEXT_MUTED,
                                                            ))
                                                            .child(format!("{sleepy}"))
                                                        }),
                                                )
                                            }),
                                    )
                                    .when(!collapsed, |row| {
                                        let split_pair = active_tab_id.zip(self.split_tab);
                                        row.children(g_tabs.into_iter().filter_map(|tab| {
                                            if let Some((pri, sec)) = split_pair {
                                                if tab.id == sec {
                                                    return None;
                                                }
                                                if tab.id == pri {
                                                    if let Some(sec_tab) = self
                                                        .state
                                                        .tabs
                                                        .iter()
                                                        .find(|t| t.id == sec)
                                                        .cloned()
                                                    {
                                                        let fav1 = self.tab_favicon(&tab.url);
                                                        let fav2 = self.tab_favicon(&sec_tab.url);
                                                        return Some(
                                                            render_split_capsule(
                                                                tab.id,
                                                                tab.title,
                                                                fav1,
                                                                sec_tab.id,
                                                                sec_tab.title,
                                                                fav2,
                                                                accent,
                                                                tab_w,
                                                                cx,
                                                            )
                                                            .into_any_element(),
                                                        );
                                                    }
                                                }
                                            }
                                            let fav = self.tab_favicon(&tab.url);
                                            let drag_off = self.drag_offset_for(tab.id);
                                            Some(
                                                render_tab_pill(
                                                    tab.id,
                                                    tab.title,
                                                    tab.status,
                                                    tab.is_playing_audio,
                                                    tab.is_muted,
                                                    active_tab_id == Some(tab.id),
                                                    self.split_tab == Some(tab.id),
                                                    g_color,
                                                    true,
                                                    tab.pinned,
                                                    tab_w,
                                                    drag_off,
                                                    fav,
                                                    cx,
                                                )
                                                .into_any_element(),
                                            )
                                        }))
                                    })
                            }))
                            .children(ungrouped.into_iter().filter_map(|tab| {
                                let split_pair = active_tab_id.zip(self.split_tab);
                                if let Some((pri, sec)) = split_pair {
                                    if tab.id == sec {
                                        return None;
                                    }
                                    if tab.id == pri {
                                        if let Some(sec_tab) = self
                                            .state
                                            .tabs
                                            .iter()
                                            .find(|t| t.id == sec)
                                            .cloned()
                                        {
                                            let fav1 = self.tab_favicon(&tab.url);
                                            let fav2 = self.tab_favicon(&sec_tab.url);
                                            return Some(
                                                render_split_capsule(
                                                    tab.id,
                                                    tab.title,
                                                    fav1,
                                                    sec_tab.id,
                                                    sec_tab.title,
                                                    fav2,
                                                    accent,
                                                    tab_w,
                                                    cx,
                                                )
                                                .into_any_element(),
                                            );
                                        }
                                    }
                                }
                                let fav = self.tab_favicon(&tab.url);
                                let drag_off = self.drag_offset_for(tab.id);
                                Some(
                                    render_tab_pill(
                                        tab.id,
                                        tab.title,
                                        tab.status,
                                        tab.is_playing_audio,
                                        tab.is_muted,
                                        active_tab_id == Some(tab.id),
                                        self.split_tab == Some(tab.id),
                                        accent,
                                        false,
                                        tab.pinned,
                                        tab_w,
                                        drag_off,
                                        fav,
                                        cx,
                                    )
                                    .into_any_element(),
                                )
                            })),
                    ),
            )
            // New Tab `+` button pinned immediately after the tabs (never scrolls away or jumps far right)
            .child(
                svg_icon_btn("btn-new-tab", icons::PLUS, 14.0, true).on_click(cx.listener(
                    |this, _, window, cx| {
                        this.new_tab(window, cx);
                    },
                )),
            )
            // Draggable spacer absorbs remaining space after `+`
            .child(
                div()
                    .id("titlebar-drag")
                    .flex_1()
                    .min_w(px(36.0))
                    .h_full()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, window, _| {
                            if let Some(hwnd) = this.parent_handle {
                                if event.click_count == 2 {
                                    toggle_native_maximize(hwnd);
                                } else {
                                    begin_native_window_drag(hwnd);
                                }
                            } else if event.click_count == 2 {
                                window.zoom_window();
                            } else {
                                window.start_window_move();
                            }
                        }),
                    ),
            )
            // Clickable RAM Inspector Pill
            .when(show_ram_pill, |bar| {
                bar.child(
                    div()
                        .id("ram-pill-btn")
                        .flex_shrink_0()
                        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                            if *hovered {
                                this.set_tooltip("Monitor de memoria RAM", vp_w_total - 165.0, 44.0, cx);
                            } else {
                                this.clear_tooltip("Monitor de memoria RAM", cx);
                            }
                        }))
                        .on_click(cx.listener(|this, _, _, cx| {
                            let open = !this.ram_popup_open;
                            this.close_all_popups_except(open.then_some(PopupKind::Ram));
                            this.ram_popup_open = open;
                            cx.notify();
                        }))
                        .h(px(24.0))
                        .px(px(8.0))
                        .rounded(px(999.0))
                        .bg(if self.ram_popup_open {
                            rgba((accent << 8) | 0x35)
                        } else {
                            rgb(BG_PILL)
                        })
                        .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                        .border_1()
                        .border_color(if self.ram_popup_open {
                            rgb(accent)
                        } else {
                            rgb(BORDER_SUBTLE)
                        })
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .whitespace_nowrap()
                        .cursor_pointer()
                        .child(icons::icon(icons::GAUGE, 11.5, TEXT_MUTED))
                        .child(ram_pill),
                )
            })
            // Window controls
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(1.0))
                    .pl(px(4.0))
                    .child(
                        window_control_btn("win-min", icons::WIN_MIN, false).on_click(
                            |_, window, _| {
                                window.minimize_window();
                            },
                        ),
                    )
                    .child(
                        window_control_btn(
                            "win-max",
                            if is_maximized {
                                icons::WIN_RESTORE
                            } else {
                                icons::WIN_MAX
                            },
                            false,
                        )
                        .on_click(cx.listener(|this, _, window, _| {
                            if let Some(hwnd) = this.parent_handle {
                                toggle_native_maximize(hwnd);
                            } else {
                                window.zoom_window();
                            }
                        })),
                    )
                    .child(
                        window_control_btn("win-close", icons::WIN_CLOSE, true).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.begin_close(cx);
                            }),
                        ),
                    ),
            );

        // Row 2: Address Bar + Split View + Theme + Translate + Media + DevTools + Bookmarks + Z
        let address_bar = div()
            .h(px(ADDRESS_BAR_HEIGHT))
            .w_full()
            .bg(rgb(palette.bg_address_bar))
            .border_b_1()
            .border_color(rgb(BORDER_SUBTLE))
            .px(px(10.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(
                svg_icon_btn("btn-back", icons::CHEVRON_LEFT, 16.0, can_back).on_click(
                    cx.listener(|this, _, _, _| {
                        if let Some(id) = this.state.active_tab {
                            this.engine.go_back(id);
                        }
                    }),
                ),
            )
            .child(
                svg_icon_btn("btn-fwd", icons::CHEVRON_RIGHT, 16.0, can_fwd).on_click(
                    cx.listener(|this, _, _, _| {
                        if let Some(id) = this.state.active_tab {
                            this.engine.go_forward(id);
                        }
                    }),
                ),
            )
            .child(
                svg_icon_btn(
                    "btn-reload",
                    if is_loading {
                        icons::CLOSE_X
                    } else {
                        icons::REFRESH
                    },
                    14.0,
                    true,
                )
                .on_click(cx.listener(move |this, _, _, _| {
                    if let Some(id) = this.state.active_tab {
                        if is_loading {
                            this.engine.stop(id);
                        } else {
                            this.engine.reload(id);
                        }
                    }
                })),
            )
            // Exact-selectable omnibox
            .child(
                div()
                    .id("omnibox")
                    .ml(px(4.0))
                    .track_focus(&self.omnibox_focus)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                            this.focus_omnibox_from_click(
                                f32::from(event.position.x),
                                event.click_count,
                                event.modifiers.shift,
                                window,
                                cx,
                            );
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                        if this.omnibox_dragging && event.pressed_button == Some(MouseButton::Left)
                        {
                            let idx = this
                                .omnibox_char_index_for_mouse_x(f32::from(event.position.x), window);
                            if idx != this.omnibox_cursor {
                                this.omnibox_cursor = idx;
                                cx.notify();
                            }
                        } else if this.omnibox_dragging {
                            this.omnibox_dragging = false;
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| {
                            this.omnibox_dragging = false;
                        }),
                    )
                    .on_key_down(cx.listener(Self::handle_omnibox_key))
                    .flex_1()
                    .h(px(28.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .bg(if self.omnibox_editing {
                        rgb(BG_PILL)
                    } else {
                        rgba(0xFFFFFF08)
                    })
                    .border_1()
                    .border_color(if self.omnibox_editing {
                        rgb(accent)
                    } else {
                        rgba(0x00000000)
                    })
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .overflow_hidden()
                    .cursor_text()
                    .child(if self.omnibox_editing {
                        icons::icon(
                            icons::SEARCH,
                            13.0,
                            if is_loading { 0x22D3EE } else { accent },
                        )
                        .into_any_element()
                    } else {
                        let lower_u = active_url.to_ascii_lowercase();
                        let lock_color = if lower_u.starts_with("https://") {
                            0x34D399
                        } else if lower_u.starts_with("http://") {
                            0xFBBF24
                        } else {
                            accent
                        };
                        let lock_ico = if lower_u.starts_with("https://") {
                            icons::LOCK
                        } else {
                            icons::SHIELD
                        };
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .id("omnibox-site-info")
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            cx.stop_propagation();
                                            let next = !this.site_info_popup_open;
                                            this.close_all_popups_except(Some(PopupKind::SiteInfo));
                                            this.site_info_popup_open = next;
                                            cx.notify();
                                        }),
                                    )
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded(px(6.0))
                                    .bg(if self.site_info_popup_open {
                                        rgba((lock_color << 8) | 0x26)
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .hover(|s| s.bg(rgba((lock_color << 8) | 0x20)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(icons::icon(lock_ico, 12.5, lock_color)),
                            )
                            .child(favicon_element(
                                active_favicon,
                                14.0,
                                if is_loading { 0x22D3EE } else { accent },
                            ))
                            .into_any_element()
                    })
                    .child(if self.omnibox_editing {
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .whitespace_nowrap()
                            .text_size(px(OMNIBOX_FONT_SIZE))
                            .child(if self.omnibox_text.is_empty() {
                                div()
                                    .flex()
                                    .items_center()
                                    .child(
                                        div()
                                            .w(px(1.5))
                                            .h(px(15.0))
                                            .bg(rgb(accent))
                                            .mr(px(2.0)),
                                    )
                                    .child(
                                        div()
                                            .text_color(rgb(TEXT_DIM))
                                            .child("Busca o escribe una URL…"),
                                    )
                            } else {
                                div()
                                    .flex()
                                    .items_center()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(omni_pre)
                                    .when(has_sel, |el| {
                                        el.child(
                                            div()
                                                .bg(rgba((accent << 8) | 0x55))
                                                .rounded(px(2.0))
                                                .text_color(rgb(0xFFFFFF))
                                                .child(omni_sel),
                                        )
                                    })
                                    .when(!has_sel, |el| {
                                        el.child(div().w(px(1.5)).h(px(15.0)).bg(rgb(accent)))
                                    })
                                    .child(omni_post)
                            })
                    } else {
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .text_size(px(OMNIBOX_FONT_SIZE))
                            .whitespace_nowrap()
                            .child(
                                div()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .font_weight(FontWeight::MEDIUM)
                                    .whitespace_nowrap()
                                    .child(domain),
                            )
                            .when(!active_title.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex_1()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .text_color(rgb(TEXT_DIM))
                                        .child(format!("/ {active_title}")),
                                )
                            })
                    }),
            )
            // Split View swap button when active
            .when(is_split, |bar| {
                bar.child(
                    svg_icon_btn("btn-split-swap", icons::SWAP_H, 14.0, true).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.swap_split_panes(cx);
                        }),
                    ),
                )
            })
            // Sleek grouped toolbar capsule: [ Split | Theme | Translate ] | [ Media | Downloads ] | [ DevTools | Bookmarks ]
            .child(
                div()
                    .flex_shrink_0()
                    .ml(px(4.0))
                    .h(px(28.0))
                    .px(px(3.0))
                    .rounded(px(9.0))
                    .bg(rgba(0xFFFFFF08))
                    .border_1()
                    .border_color(rgba(0xFFFFFF12))
                    .flex()
                    .items_center()
                    .gap(px(1.0))
                    .child(
                        div()
                            .id("btn-split-view")
                            .flex_shrink_0()
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered {
                                    this.set_tooltip("Pantalla dividida", vp_w_total - 230.0, 86.0, cx);
                                } else {
                                    this.clear_tooltip("Pantalla dividida", cx);
                                }
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_split_view(cx);
                            }))
                            .w(px(26.0))
                            .h(px(22.0))
                            .rounded(px(6.0))
                            .bg(if is_split {
                                rgba((accent << 8) | 0x38)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(
                                icons::SPLIT_VIEW,
                                13.5,
                                if is_split { accent } else { TEXT_MUTED },
                            )),
                    )
                    .child(
                        div()
                            .id("btn-page-theme")
                            .flex_shrink_0()
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered {
                                    this.set_tooltip("Tema web (Auto / Oscuro / Claro)", vp_w_total - 200.0, 86.0, cx);
                                } else {
                                    this.clear_tooltip("Tema web (Auto / Oscuro / Claro)", cx);
                                }
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.cycle_active_page_theme(cx);
                            }))
                            .w(px(26.0))
                            .h(px(22.0))
                            .rounded(px(6.0))
                            .bg(if active_theme != PageThemeMode::Auto {
                                rgba((accent << 8) | 0x30)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(
                                match active_theme {
                                    PageThemeMode::Auto => icons::CONTRAST,
                                    PageThemeMode::Dark => icons::MOON,
                                    PageThemeMode::Light => icons::SUN,
                                },
                                13.5,
                                if active_theme == PageThemeMode::Auto {
                                    TEXT_MUTED
                                } else {
                                    accent
                                },
                            )),
                    )
                    .child(
                        div()
                            .id("btn-translate")
                            .flex_shrink_0()
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered {
                                    this.set_tooltip("Traductor de página", vp_w_total - 170.0, 86.0, cx);
                                } else {
                                    this.clear_tooltip("Traductor de página", cx);
                                }
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let open = !this.translate_popup_open;
                                this.close_all_popups_except(open.then_some(PopupKind::Tr));
                                this.translate_popup_open = open;
                                cx.notify();
                            }))
                            .h(px(22.0))
                            .px(px(6.0))
                            .rounded(px(6.0))
                            .bg(if self.translate_popup_open {
                                rgba((accent << 8) | 0x38)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .flex()
                            .items_center()
                            .gap(px(3.0))
                            .cursor_pointer()
                            .child(icons::icon(
                                icons::LANGUAGES,
                                13.5,
                                if self.translate_popup_open
                                    || active_tab_id
                                        .is_some_and(|id| self.translation_state.contains_key(&id))
                                {
                                    accent
                                } else {
                                    TEXT_MUTED
                                },
                            ))
                            .when(
                                active_tab_id
                                    .is_some_and(|id| self.translation_state.contains_key(&id)),
                                |el| {
                                    el.child(
                                        div()
                                            .w(px(5.0))
                                            .h(px(5.0))
                                            .rounded_full()
                                            .bg(rgb(0x34D399)),
                                    )
                                },
                            ),
                    )
                    .child(div().w(px(1.0)).h(px(14.0)).mx(px(3.0)).bg(rgba(0xFFFFFF18)))
                    .child(
                        div()
                            .id("btn-media-hub")
                            .flex_shrink_0()
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered {
                                    this.set_tooltip("Control multimedia", vp_w_total - 138.0, 86.0, cx);
                                } else {
                                    this.clear_tooltip("Control multimedia", cx);
                                }
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let open = !this.media_popup_open;
                                this.close_all_popups_except(open.then_some(PopupKind::Med));
                                this.media_popup_open = open;
                                cx.notify();
                            }))
                            .h(px(22.0))
                            .px(px(6.0))
                            .rounded(px(6.0))
                            .bg(if self.media_popup_open {
                                rgba((accent << 8) | 0x38)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .flex()
                            .items_center()
                            .gap(px(3.0))
                            .cursor_pointer()
                            .child(icons::icon(
                                icons::MEDIA_LIST,
                                14.0,
                                if active_media_count > 0 || self.media_popup_open {
                                    TEXT_PRIMARY
                                } else {
                                    TEXT_MUTED
                                },
                            ))
                            .when(active_media_count > 0, |el| {
                                el.child(
                                    div()
                                        .w(px(5.0))
                                        .h(px(5.0))
                                        .rounded_full()
                                        .bg(rgb(accent)),
                                )
                            }),
                    )
                    .child({
                        let dl_active = self.downloads.iter().any(|d| d.is_in_progress);
                        div()
                            .id("btn-downloads")
                            .flex_shrink_0()
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered {
                                    this.set_tooltip("Descargas", vp_w_total - 110.0, 86.0, cx);
                                } else {
                                    this.clear_tooltip("Descargas", cx);
                                }
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let open = !this.downloads_popup_open;
                                this.close_all_popups_except(open.then_some(PopupKind::Dl));
                                this.downloads_popup_open = open;
                                cx.notify();
                            }))
                            .h(px(22.0))
                            .px(px(6.0))
                            .rounded(px(6.0))
                            .bg(if self.downloads_popup_open {
                                rgba((accent << 8) | 0x38)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .flex()
                            .items_center()
                            .gap(px(3.0))
                            .cursor_pointer()
                            .child(icons::icon(
                                icons::DOWNLOAD,
                                13.5,
                                if dl_active || self.downloads_popup_open {
                                    accent
                                } else {
                                    TEXT_MUTED
                                },
                            ))
                            .when(dl_active, |el| {
                                el.child(
                                    div()
                                        .w(px(5.0))
                                        .h(px(5.0))
                                        .rounded_full()
                                        .bg(rgb(0x22D3EE)),
                                )
                            })
                    })
                    .child(div().w(px(1.0)).h(px(14.0)).mx(px(3.0)).bg(rgba(0xFFFFFF18)))
                    .when(self.current_zoom_pct() != 100, |bar| {
                        let zpct = self.current_zoom_pct();
                        bar.child(
                            div()
                                .id("btn-zoom-badge")
                                .flex_shrink_0()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.reset_zoom(cx);
                                }))
                                .h(px(22.0))
                                .px(px(6.0))
                                .rounded(px(6.0))
                                .bg(rgba((accent << 8) | 0x30))
                                .hover(|s| s.bg(rgba((accent << 8) | 0x4E)))
                                .flex()
                                .items_center()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(TEXT_PRIMARY))
                                .cursor_pointer()
                                .child(format!("{zpct}%")),
                        )
                    })
                    .child(
                        div()
                            .id("btn-extensions")
                            .flex_shrink_0()
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered {
                                    this.set_tooltip("Extensiones", vp_w_total - 78.0, 86.0, cx);
                                } else {
                                    this.clear_tooltip("Extensiones", cx);
                                }
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let open = !this.extensions_popup_open;
                                this.close_all_popups_except(open.then_some(PopupKind::Ext));
                                this.extensions_popup_open = open;
                                cx.notify();
                            }))
                            .w(px(26.0))
                            .h(px(22.0))
                            .rounded(px(6.0))
                            .bg(if self.extensions_popup_open {
                                rgba((accent << 8) | 0x38)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(
                                icons::PUZZLE,
                                13.5,
                                if self.extensions_popup_open {
                                    accent
                                } else {
                                    TEXT_MUTED
                                },
                            )),
                    )
                    .child(
                        div()
                            .id("btn-toggle-bookmarks")
                            .flex_shrink_0()
                            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                                if *hovered {
                                    this.set_tooltip("Barra de marcadores", vp_w_total - 52.0, 86.0, cx);
                                } else {
                                    this.clear_tooltip("Barra de marcadores", cx);
                                }
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.bookmarks_open = !this.bookmarks_open;
                                this.last_anim_tick = Instant::now();
                                cx.notify();
                            }))
                            .w(px(26.0))
                            .h(px(22.0))
                            .rounded(px(6.0))
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(
                                icons::STAR,
                                13.5,
                                if self
                                    .bookmark_flash_until
                                    .is_some_and(|t| t > Instant::now())
                                {
                                    0xFBBF24
                                } else if self.bookmarks_open {
                                    accent
                                } else {
                                    TEXT_MUTED
                                },
                            )),
                    ),
            )
            // Custom ZynkN Icon Settings Button
            .child(
                div()
                    .id("btn-settings-z")
                    .flex_shrink_0()
                    .ml(px(2.0))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered {
                            this.set_tooltip("Ajustes de ZynkN", vp_w_total - 24.0, 86.0, cx);
                        } else {
                            this.clear_tooltip("Ajustes de ZynkN", cx);
                        }
                    }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let open = !this.settings_popup_open;
                        this.close_all_popups_except(open.then_some(PopupKind::Set));
                        this.settings_popup_open = open;
                        cx.notify();
                    }))
                    .w(px(26.0))
                    .h(px(26.0))
                    .rounded(px(8.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(if self.settings_popup_open {
                        rgb(accent)
                    } else {
                        rgba(0xFFFFFF22)
                    })
                    .cursor_pointer()
                    .child(
                        img(ImageSource::Image(app_icon_for_btn))
                            .size_full()
                            .object_fit(ObjectFit::Cover),
                    ),
            );

        // Row 3: Slim Bookmarks Bar (right button toggles floating BookmarksPopup ON TOP of web!)
        let bm_progress = (bookmarks_height / BOOKMARKS_BAR_HEIGHT).clamp(0.0, 1.0);
        let bookmarks_bar = div()
            .h(px(bookmarks_height))
            .w_full()
            .overflow_hidden()
            .bg(rgb(palette.bg_bookmarks))
            .when(bookmarks_height > 1.0, |el| {
                el.border_b_1().border_color(rgb(BORDER_SUBTLE))
            })
            .px(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .when(bookmarks_height > 2.0, |el| {
                el.opacity(bm_progress).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .children(folders.iter().map(|folder| {
                            let fid = folder.id;
                            let fc = folder.color.hex();
                            div()
                                .id(SharedString::from(format!("bmbar-f-{}", fid.0)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.close_all_popups_except(Some(PopupKind::Bm));
                                    this.bookmarks_drawer_open = true;
                                    this.selected_bookmark_folder = Some(fid);
                                    if let Some(f) =
                                        this.state.bookmark_folders.iter_mut().find(|f| f.id == fid)
                                    {
                                        f.expanded = true;
                                    }
                                    cx.notify();
                                }))
                                .h(px(22.0))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .hover(|s| s.bg(rgba(0xFFFFFF10)))
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .cursor_pointer()
                                .child(icons::icon(icons::FOLDER, 12.0, fc))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_MUTED))
                                        .whitespace_nowrap()
                                        .child(folder.name.clone()),
                                )
                        }))
                        .children(root_bookmarks.into_iter().map(|bm| {
                            let bm_id = bm.id;
                            let url = bm.url.clone();
                            let bm_label = bm.label.clone();
                            let bm_label_drag = bm_label.clone();
                            let url_drag = url.clone();
                            let dot = bm.color.hex();
                            let fav = self
                                .favicon_cache
                                .get(&extract_domain(&bm.url).to_lowercase())
                                .cloned();
                            div()
                                .id(SharedString::from(format!("bmbar-{}", bm_id.0)))
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, ev: &gpui::MouseDownEvent, _, _| {
                                        this.dragging_bookmark = Some((
                                            bm_id,
                                            f32::from(ev.position.x),
                                            f32::from(ev.position.y),
                                            bm_label_drag.clone(),
                                            url_drag.clone(),
                                        ));
                                        this.drag_bm_moved = false;
                                    }),
                                )
                                .on_mouse_up(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        let was_moved = this.drag_bm_moved;
                                        this.dragging_bookmark = None;
                                        this.drag_bm_moved = false;
                                        if !was_moved {
                                            this.open_url_in_active_or_new(&url, window, cx);
                                        }
                                    }),
                                )
                                .h(px(22.0))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .hover(|s| s.bg(rgba(0xFFFFFF10)))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .cursor_pointer()
                                .child(favicon_element(fav, 12.0, dot))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_MUTED))
                                        .whitespace_nowrap()
                                        .child(bm.label),
                                )
                        })),
                )
                .child(
                    div()
                        .id("btn-bookmarks-drawer")
                        .on_click(cx.listener(|this, _, _, cx| {
                            let open = !this.bookmarks_drawer_open;
                            this.close_all_popups_except(open.then_some(PopupKind::Bm));
                            this.bookmarks_drawer_open = open;
                            cx.notify();
                        }))
                        .h(px(22.0))
                        .px(px(8.0))
                        .rounded(px(6.0))
                        .bg(if self.bookmarks_drawer_open {
                            rgba((accent << 8) | 0x2E)
                        } else {
                            rgba(0x00000000)
                        })
                        .hover(|s| s.bg(rgba(0xFFFFFF10)))
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .cursor_pointer()
                        .child(icons::icon(icons::BOOKMARK, 12.0, TEXT_MUTED))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .whitespace_nowrap()
                                .child("Todos los marcadores"),
                        ),
                )
            });

        // Full-window viewport: either native 120 FPS Settings page OR live Chromium surface
        let viewport = if let Some(section) = self.settings_page {
            div()
                .flex_1()
                .w_full()
                .overflow_hidden()
                .child(settings_view::render_settings_page(self, section, accent, cx))
        } else {
            div()
                .flex_1()
                .w_full()
                .bg(rgb(BG_ROOT))
                .flex()
                .items_center()
                .justify_center()
                .when(is_split, |el| {
                    el.child(div().w(px(SPLIT_DIVIDER_PX)).h_full().bg(rgb(accent)))
                })
                .when(active_tab_id.is_none(), |el| {
                    el.child(
                        div()
                            .text_sm()
                            .text_color(rgb(TEXT_DIM))
                            .child("No hay pestañas abiertas. Pulsa + para abrir una."),
                    )
                })
        };

        let top_h_now = if self.compact_mode && self.settings_page.is_none() {
            self.compact_spring
                .position
                .clamp(0.0, TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT)
        } else {
            TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT
        };
        let top_progress = (top_h_now / (TAB_STRIP_HEIGHT + ADDRESS_BAR_HEIGHT)).clamp(0.0, 1.0);
        div()
            .size_full()
            .bg(rgb(palette.bg_root))
            .flex()
            .flex_col()
            .on_key_down(cx.listener(Self::handle_global_shortcut))
            .on_mouse_move(cx.listener(Self::handle_tab_drag_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::handle_tab_drag_end))
            .when(top_h_now > 1.0, |el| {
                el.child(
                    div()
                        .w_full()
                        .h(px(top_h_now))
                        .overflow_hidden()
                        .opacity(top_progress)
                        .flex()
                        .flex_col()
                        .child(tab_strip)
                        .child(address_bar),
                )
            })
            .child(bookmarks_bar)
            .child(viewport)
    }
}

fn collect_popup_ops(
    s: &ZynknShell,
    dirty: bool,
) -> Option<(
    Vec<(PopupKind, NativeParentHandle, PopupPlan, bool)>,
    Vec<(PopupKind, PopupPlan)>,
    bool,
)> {
    if s.shutting_down {
        return None;
    }
    let plans = s.popup_plans;
    let slots = [
        (PopupKind::Sug, s.sug_popup.hwnd, s.sug_popup.opening, s.sug_popup.visible, s.sug_popup.last_plan),
        (PopupKind::Med, s.med_popup.hwnd, s.med_popup.opening, s.med_popup.visible, s.med_popup.last_plan),
        (PopupKind::Prev, s.prev_popup.hwnd, s.prev_popup.opening, s.prev_popup.visible, s.prev_popup.last_plan),
        (PopupKind::Set, s.set_popup.hwnd, s.set_popup.opening, s.set_popup.visible, s.set_popup.last_plan),
        (PopupKind::Bm, s.bm_popup.hwnd, s.bm_popup.opening, s.bm_popup.visible, s.bm_popup.last_plan),
        (PopupKind::Ram, s.ram_popup.hwnd, s.ram_popup.opening, s.ram_popup.visible, s.ram_popup.last_plan),
        (PopupKind::Ws, s.ws_popup.hwnd, s.ws_popup.opening, s.ws_popup.visible, s.ws_popup.last_plan),
        (PopupKind::Tr, s.tr_popup.hwnd, s.tr_popup.opening, s.tr_popup.visible, s.tr_popup.last_plan),
        (PopupKind::Ctx, s.ctx_popup.hwnd, s.ctx_popup.opening, s.ctx_popup.visible, s.ctx_popup.last_plan),
        (PopupKind::Dl, s.dl_popup.hwnd, s.dl_popup.opening, s.dl_popup.visible, s.dl_popup.last_plan),
        (PopupKind::Ext, s.ext_popup.hwnd, s.ext_popup.opening, s.ext_popup.visible, s.ext_popup.last_plan),
        (PopupKind::Dock, s.dock_popup.hwnd, s.dock_popup.opening, s.dock_popup.visible, s.dock_popup.last_plan),
        (PopupKind::DockEdge, s.dock_edge_popup.hwnd, s.dock_edge_popup.opening, s.dock_edge_popup.visible, s.dock_edge_popup.last_plan),
        (PopupKind::Sph, s.sph_popup.hwnd, s.sph_popup.opening, s.sph_popup.visible, s.sph_popup.last_plan),
        (PopupKind::Tip, s.tip_popup.hwnd, s.tip_popup.opening, s.tip_popup.visible, s.tip_popup.last_plan),
        (PopupKind::Toast, s.toast_popup.hwnd, s.toast_popup.opening, s.toast_popup.visible, s.toast_popup.last_plan),
        (PopupKind::Cmd, s.cmd_popup.hwnd, s.cmd_popup.opening, s.cmd_popup.visible, s.cmd_popup.last_plan),
        (PopupKind::Find, s.find_popup.hwnd, s.find_popup.opening, s.find_popup.visible, s.find_popup.last_plan),
        (PopupKind::SiteInfo, s.site_info_popup.hwnd, s.site_info_popup.opening, s.site_info_popup.visible, s.site_info_popup.last_plan),
    ];

    let mut win32_ops = Vec::new();
    let mut to_spawn = Vec::new();
    let mut need_refresh = false;

    for (kind, hwnd, opening, was_visible, last_plan) in slots {
        let plan = match kind {
            PopupKind::Sug => plans.sug,
            PopupKind::Med => plans.med,
            PopupKind::Prev => plans.prev,
            PopupKind::Set => plans.set,
            PopupKind::Bm => plans.bm,
            PopupKind::Ram => plans.ram,
            PopupKind::Ws => plans.ws,
            PopupKind::Tr => plans.tr,
            PopupKind::Ctx => plans.ctx,
            PopupKind::Dl => plans.dl,
            PopupKind::Ext => plans.ext,
            PopupKind::Dock => plans.dock,
            PopupKind::DockEdge => plans.dock_edge,
            PopupKind::Sph => plans.sph,
            PopupKind::Tip => plans.tip,
            PopupKind::Toast => plans.toast,
            PopupKind::Cmd => plans.cmd,
            PopupKind::Find => plans.find,
            PopupKind::SiteInfo => plans.site_info,
        };
        if plan.visible {
            if let Some(hwnd) = hwnd {
                if !was_visible || last_plan != plan {
                    win32_ops.push((kind, hwnd, plan, true));
                    need_refresh = true;
                } else if dirty {
                    need_refresh = true;
                }
            } else if !opening {
                to_spawn.push((kind, plan));
            }
        } else if let Some(hwnd) = hwnd {
            if was_visible || zynkn_engine::is_window_visible(hwnd) {
                win32_ops.push((kind, hwnd, PopupPlan::default(), false));
            }
        }
    }

    Some((win32_ops, to_spawn, need_refresh))
}

fn spawn_popup_by_kind(
    weak: &gpui::WeakEntity<ZynknShell>,
    kind: PopupKind,
    plan: PopupPlan,
    cx: &mut App,
) {
    let pop_bounds = Bounds::new(
        point(px(plan.sx as f32 / plan.scale), px(plan.sy as f32 / plan.scale)),
        size(px(plan.logical_w), px(plan.logical_h)),
    );
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(pop_bounds)),
        titlebar: None,
        focus: matches!(kind, PopupKind::Cmd | PopupKind::Find),
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    match kind {
        PopupKind::Sug => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| SuggestionsPopup::new(w))),
        PopupKind::Med => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| MediaPopup::new(w))),
        PopupKind::Prev => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| TabPreviewPopup::new(w))),
        PopupKind::Set => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| SettingsPopup::new(w))),
        PopupKind::Bm => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|cx| BookmarksPopup::new(w, cx))),
        PopupKind::Ram => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| RamPopup::new(w))),
        PopupKind::Ws => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|cx| WorkspacesPopup::new(w, cx))),
        PopupKind::Tr => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| TranslatePopup::new(w))),
        PopupKind::Ctx => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| ContextMenuPopup::new(w))),
        PopupKind::Dl => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| DownloadsPopup::new(w))),
        PopupKind::Ext => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| ExtensionsPopup::new(w))),
        PopupKind::Dock => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| DockPopup::new(w))),
        PopupKind::DockEdge => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| DockEdgePopup::new(w))),
        PopupKind::Sph => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| SidePanelHeaderPopup::new(w))),
        PopupKind::Tip => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| TooltipPopup::new(w))),
        PopupKind::Toast => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| ToastPopup::new(w))),
        PopupKind::Cmd => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| CommandPalettePopup::new(w))),
        PopupKind::Find => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| FindPopup::new(w))),
        PopupKind::SiteInfo => spawn_popup_window(weak.clone(), opts, kind, cx, |w, c| c.new(|_| SiteInfoPopup::new(w))),
    }
}

fn slot_mut(s: &mut ZynknShell, kind: PopupKind) -> &mut PopupSlot {
    match kind {
        PopupKind::Sug => &mut s.sug_popup,
        PopupKind::Med => &mut s.med_popup,
        PopupKind::Prev => &mut s.prev_popup,
        PopupKind::Set => &mut s.set_popup,
        PopupKind::Bm => &mut s.bm_popup,
        PopupKind::Ram => &mut s.ram_popup,
        PopupKind::Ws => &mut s.ws_popup,
        PopupKind::Tr => &mut s.tr_popup,
        PopupKind::Ctx => &mut s.ctx_popup,
        PopupKind::Dl => &mut s.dl_popup,
        PopupKind::Ext => &mut s.ext_popup,
        PopupKind::Dock => &mut s.dock_popup,
        PopupKind::DockEdge => &mut s.dock_edge_popup,
        PopupKind::Sph => &mut s.sph_popup,
        PopupKind::Tip => &mut s.tip_popup,
        PopupKind::Toast => &mut s.toast_popup,
        PopupKind::Cmd => &mut s.cmd_popup,
        PopupKind::Find => &mut s.find_popup,
        PopupKind::SiteInfo => &mut s.site_info_popup,
    }
}

fn spawn_popup_window<V: 'static + Render>(
    weak_shell: gpui::WeakEntity<ZynknShell>,
    opts: WindowOptions,
    kind: PopupKind,
    cx: &mut App,
    build: impl FnOnce(gpui::WeakEntity<ZynknShell>, &mut App) -> gpui::Entity<V> + 'static,
) {
    let weak_for_view = weak_shell.clone();
    let task = cx.open_window(opts, move |_, cx| build(weak_for_view, cx));
    cx.spawn(async move |cx| {
        if let Ok(handle) = task.await {
            let _ = weak_shell.update(cx, |s, _| {
                let slot = slot_mut(s, kind);
                slot.handle = Some(handle.into());
                slot.opening = false;
                slot.visible = false;
            });
        }
    })
    .detach();
}

fn render_tab_pill(
    tab_id: TabId,
    title: String,
    status: TabStatus,
    is_playing_audio: bool,
    is_muted: bool,
    is_active: bool,
    is_split_secondary: bool,
    group_color: u32,
    in_group: bool,
    is_pinned: bool,
    tab_w: f32,
    drag_offset: Option<(f32, f32, bool)>,
    favicon: Option<Arc<Image>>,
    cx: &mut Context<ZynknShell>,
) -> gpui::Div {
    let show_close = !is_pinned && (is_active || tab_w >= 82.0);
    let eff_w = if is_pinned { 34.0 } else { tab_w };
    let compact = is_pinned || tab_w < 84.0;
    let is_dragging = drag_offset.is_some();
    let (dx, dy, tear_ready) = drag_offset.unwrap_or((0.0, 0.0, false));
    let dot_color = match status {
        TabStatus::Loading => 0x22D3EE,
        TabStatus::Sleeping => TEXT_DIM,
        TabStatus::Idle => group_color,
    };
    let active_bg = if in_group {
        rgba(0xFFFFFF20)
    } else {
        rgb(BG_PILL)
    };
    let hover_bg = if in_group {
        rgba(0xFFFFFF12)
    } else {
        rgba(0xFFFFFF0D)
    };
    let text_color = match (is_active || is_split_secondary || is_dragging, status) {
        (true, _) => TEXT_PRIMARY,
        (false, TabStatus::Sleeping) => TEXT_DIM,
        (false, _) => TEXT_MUTED,
    };

    let pill = div()
        .id(SharedString::from(format!("tab-{}", tab_id.0)))
        .flex_shrink_0()
        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            if *hovered {
                if this.state.active_tab != Some(tab_id) {
                    this.hovered_tab = Some((tab_id, Instant::now()));
                    cx.notify();
                }
            } else if this.hovered_tab.is_some_and(|(id, _)| id == tab_id) {
                this.hovered_tab = None;
                cx.notify();
            }
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.close_all_popups_except(Some(PopupKind::Ctx));
                this.tab_context_menu = Some((
                    tab_id,
                    f32::from(event.position.x),
                    f32::from(event.position.y),
                ));
                this.context_menu_opened_at = Some(Instant::now());
                cx.notify();
            }),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &gpui::MouseDownEvent, _, _| {
                let mx = f32::from(event.position.x);
                let my = f32::from(event.position.y);
                this.dragging_tab = Some((tab_id, mx, my));
                this.drag_last_x = mx;
                this.drag_last_y = my;
                this.drag_moved = false;
            }),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            this.select_tab(tab_id, window, cx);
        }))
        .when(is_dragging, |el| {
            el.relative()
                .left(px(dx.clamp(-96.0, 96.0)))
                .top(px((dy * 0.25).clamp(-5.0, 12.0)))
        })
        .h(px(if in_group { 25.0 } else { 29.0 }))
        .w(px(eff_w))
        .px(px(if is_pinned { 0.0 } else if compact { 6.0 } else { 8.0 }))
        .when(is_pinned, |el| el.justify_center())
        .rounded(px(8.0))
        .bg(if is_dragging {
            rgba((group_color << 8) | 0x42)
        } else if is_active {
            active_bg
        } else if is_split_secondary {
            rgba((group_color << 8) | 0x26)
        } else {
            rgba(0x00000000)
        })
        .when(is_dragging || is_split_secondary, |el| {
            el.border_1().border_color(if tear_ready {
                rgb(0x22D3EE)
            } else {
                rgba((group_color << 8) | if is_dragging { 0xCC } else { 0x70 })
            })
        })
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .items_center()
        .gap(px(if compact { 4.0 } else { 6.0 }))
        .overflow_hidden()
        .cursor_pointer()
        .child(if tear_ready {
            icons::icon(icons::EXTERNAL_LINK, 12.0, 0x22D3EE).into_any_element()
        } else if status == TabStatus::Sleeping {
            icons::icon(icons::MOON, 12.0, TEXT_DIM).into_any_element()
        } else {
            favicon_element(favicon, 13.0, dot_color)
        })
        .when(!is_pinned, |el| {
            el.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .text_xs()
                    .font_weight(if is_active {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(rgb(text_color))
                    .child(title),
            )
        })
        .when((is_playing_audio || is_muted) && tab_w >= 72.0, |el| {
            el.child(
                div()
                    .id(SharedString::from(format!("audio-tab-{}", tab_id.0)))
                    .flex_shrink_0()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        let open = !this.media_popup_open;
                        this.close_all_popups_except(open.then_some(PopupKind::Med));
                        this.media_popup_open = open;
                        cx.notify();
                    }))
                    .w(px(18.0))
                    .h(px(18.0))
                    .rounded(px(4.0))
                    .hover(|s| s.bg(rgba(0xFFFFFF22)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::icon(
                        if is_muted {
                            icons::VOLUME_OFF
                        } else {
                            icons::VOLUME_ON
                        },
                        12.0,
                        if is_muted { TEXT_DIM } else { group_color },
                    )),
            )
        })
        .when(show_close, |el| {
            el.child(
                div()
                    .id(SharedString::from(format!("close-tab-{}", tab_id.0)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.close_tab(tab_id, window, cx);
                    }))
                    .w(px(16.0))
                    .h(px(16.0))
                    .flex_shrink_0()
                    .rounded(px(4.0))
                    .hover(|s| s.bg(rgba(0xFFFFFF22)))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::icon(icons::CLOSE_X, 11.0, TEXT_DIM)),
            )
        });

    let weak = cx.entity().downgrade();
    div()
        .flex_shrink_0()
        .on_children_prepainted(move |bounds_vec, _, cx| {
            if let Some(b) = bounds_vec.first() {
                let x = f32::from(b.origin.x);
                let _ = weak.update(cx, |s, _| {
                    if s.dragging_tab.is_none() {
                        s.tab_bounds_x.insert(tab_id, x);
                    }
                });
            }
        })
        .child(pill)
}

/// Fuses the two active Split-View tabs into one clean capsule pill `[ fav A | ⇄ | fav B × ]`.
#[allow(clippy::too_many_arguments)]
fn render_split_capsule(
    pri_id: TabId,
    pri_title: String,
    pri_fav: Option<Arc<Image>>,
    sec_id: TabId,
    sec_title: String,
    sec_fav: Option<Arc<Image>>,
    accent: u32,
    tab_w: f32,
    cx: &mut Context<ZynknShell>,
) -> gpui::Div {
    let pane_w = (tab_w * 0.78).clamp(52.0, 124.0);
    div()
        .flex_shrink_0()
        .h(px(28.0))
        .px(px(4.0))
        .rounded(px(9.0))
        .bg(rgba((accent << 8) | 0x24))
        .border_1()
        .border_color(rgba((accent << 8) | 0x88))
        .flex()
        .items_center()
        .gap(px(3.0))
        .child(
            div()
                .id(SharedString::from(format!("spl-l-{}", pri_id.0)))
                .w(px(pane_w))
                .h(px(22.0))
                .px(px(6.0))
                .rounded(px(6.0))
                .bg(rgba(0xFFFFFF18))
                .flex()
                .items_center()
                .gap(px(5.0))
                .overflow_hidden()
                .cursor_pointer()
                .child(favicon_element(pri_fav, 12.0, accent))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child(pri_title),
                ),
        )
        .child(
            div()
                .id("spl-swap-pill")
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.swap_split_panes(cx);
                }))
                .w(px(18.0))
                .h(px(18.0))
                .flex_shrink_0()
                .rounded(px(5.0))
                .hover(|s| s.bg(rgba(0xFFFFFF24)))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(icons::icon(icons::SWAP_H, 11.0, accent)),
        )
        .child(
            div()
                .id(SharedString::from(format!("spl-r-{}", sec_id.0)))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.swap_split_panes(cx);
                }))
                .w(px(pane_w))
                .h(px(22.0))
                .px(px(6.0))
                .rounded(px(6.0))
                .hover(|s| s.bg(rgba(0xFFFFFF14)))
                .flex()
                .items_center()
                .gap(px(5.0))
                .overflow_hidden()
                .cursor_pointer()
                .child(favicon_element(sec_fav, 12.0, accent))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child(sec_title),
                ),
        )
        .child(
            div()
                .id("spl-unsplit-pill")
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.split_tab = None;
                    cx.notify();
                }))
                .w(px(16.0))
                .h(px(16.0))
                .flex_shrink_0()
                .rounded(px(4.0))
                .hover(|s| s.bg(rgba(0xFFFFFF24)))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .child(icons::icon(icons::CLOSE_X, 10.5, TEXT_DIM)),
        )
}


#[cfg(target_os = "windows")]
fn open_file_dialog_win(title: &str, filter: &str) -> Result<String, String> {
    let mut parts = filter.split('|');
    let label = parts.next().unwrap_or("Archivos");
    let spec = parts.next().unwrap_or("*.*");
    win_dialogs::pick_file_native(title, label, spec)
}

fn install_panic_logger() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let p = error_log_path();
        if let Some(par) = p.parent() {
            let _ = std::fs::create_dir_all(par);
        }
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let msg = format!("[{ts}] PANIC: {info}\n");
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&p)
            .and_then(|mut f| std::io::Write::write_all(&mut f, msg.as_bytes()));
        default_hook(info);
    }));
}

fn main() {
    if let Some(exit_code) = execute_subprocess_if_needed() {
        std::process::exit(exit_code);
    }
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--relaunch-after") {
        if let Some(pid_str) = args.get(pos + 1) {
            if let Ok(pid) = pid_str.parse::<u32>() {
                zynkn_engine::wait_for_pid_exit(pid, 5000);
            }
        }
    }
    install_panic_logger();

    let startup_instant = Instant::now();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let profile_dir = resolve_profile_dir();
    let (welcome_url, onboarding_url) = ensure_welcome_page(&profile_dir);

    let mut engine = BrowserEngine::initialize(&profile_dir).expect("failed to initialize browser engine");
    engine.set_app_icon_png(APP_ICON_PNG.to_vec());

    let app = gpui_platform::application();
    app.run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1360.0), px(840.0)), cx);

        let window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("ZynkN".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            move |window, cx| {
                let main_handle: AnyWindowHandle = Window::window_handle(window);
                let view = cx.new(|cx| {
                    let mut shell = ZynknShell::new(engine, welcome_url, onboarding_url, startup_instant, cx);
                    shell.main_window_handle = Some(main_handle);
                    shell
                });
                let weak_view = view.downgrade();
                window.on_window_should_close(cx, move |_window, cx| {
                    if let Some(view) = weak_view.upgrade() {
                        let ready = view.read(cx).close_ready;
                        if !ready {
                            view.update(cx, |shell, cx| shell.begin_close(cx));
                            return false;
                        }
                    }
                    true
                });
                view
            },
        );

        cx.spawn(async move |cx| {
            if let Err(err) = window.await {
                tracing::error!("Failed to open ZynkN window: {err:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
    });
}
