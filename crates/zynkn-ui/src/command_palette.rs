//! Native floating GPU overlays for Command Palette (`Ctrl+K`) and Find-in-Page (`Ctrl+F`).
//! Rendered as `WindowKind::PopUp` HWNDs above WebView2 with zero idle RAM when closed.

use crate::icons;
use crate::{ZynknShell, extract_domain};
use gpui::{
    Context, KeyDownEvent, SharedString, WeakEntity, Window, div, prelude::*, px, rgb, rgba,
    FontWeight,
};
use raw_window_handle::HasWindowHandle;
use zynkn_core::{TabId, ThemePreset, WorkspaceId};
use zynkn_engine::NativeParentHandle;

pub const CMD_PALETTE_WIDTH: f32 = 560.0;
pub const CMD_PALETTE_HEIGHT: f32 = 410.0;
pub const FIND_POPUP_WIDTH: f32 = 348.0;
pub const FIND_POPUP_HEIGHT: f32 = 52.0;

#[derive(Clone, Debug)]
pub enum PaletteAction {
    SwitchTab(WorkspaceId, TabId),
    Navigate(String),
    Command(&'static str),
    SetTheme(ThemePreset),
    OpenExtPopup(String),
}

#[derive(Clone, Debug)]
pub struct PaletteEntry {
    pub category: &'static str,
    pub label: String,
    pub sub: String,
    pub icon_bytes: &'static [u8],
    pub accent: u32,
    pub action: PaletteAction,
}

pub fn build_palette_entries(shell: &ZynknShell, raw_query: &str) -> Vec<PaletteEntry> {
    let q = raw_query.trim().to_lowercase();
    let cmd_only = q.starts_with('>');
    let needle = q.trim_start_matches('>').trim();
    let mut out = Vec::new();
    let cur_accent = shell.active_accent_hex();

    let matches = |a: &str, b: &str| -> bool {
        if needle.is_empty() {
            return true;
        }
        a.to_lowercase().contains(needle) || b.to_lowercase().contains(needle)
    };

    // 1) Built-in instant actions
    let cmds: &[(&str, &str, &'static str, &'static [u8])] = &[
        ("Nueva pestaña", "Abrir página de inicio (Ctrl+T)", "new_tab", icons::PLUS),
        ("Nueva ventana", "Abrir ventana independiente (Ctrl+N)", "new_window", icons::EXTERNAL_LINK),
        ("Nueva ventana Incógnito", "Ventana privada independiente InPrivate (Ctrl+Shift+N)", "new_incognito", icons::EYE_OFF),
        ("Guía rápida (60 s)", "Aprende los 6 trucos clave en vivo (zynkn://guia)", "open_guide", icons::COMPASS),
        ("Buscar en página", "Resaltar texto en la pestaña actual (Ctrl+F)", "find_in_page", icons::SEARCH),
        ("Pantalla dividida", "Alternar Split View 50/50 · 65/35 · 35/65 (Ctrl+Shift+D)", "split_view", icons::SPLIT_VIEW),
        ("Capturar página (PNG)", "Guardar captura en Descargas (Ctrl+Shift+S)", "capture_png", icons::IMAGE),
        ("Exportar página a PDF", "Guardar como documento PDF (Ctrl+P)", "export_pdf", icons::DOWNLOAD),
        ("Sidecar IA", "Resumir o preguntar sobre la página (Ctrl+Shift+A)", "ai_sidecar", icons::SPARKLES),
        ("Sistema y rendimiento", "Abrir zynkn://sistema · Eco Mode y Snapshots", "open_system", icons::GAUGE),
        ("Limpiar datos de navegación", "Cookies, caché e historial (Ctrl+Shift+Del)", "clear_data", icons::TRASH),
        ("Tienda de extensiones", "Explorar las 20 extensiones y .user.js", "open_store", icons::PUZZLE),
        ("Comet Dodge v2", "Jugar arcade offline (zynkn://juego)", "open_game", icons::SPARKLES),
        ("Modo Lectura", "Leer artículo sin distracciones (Ctrl+Alt+R)", "reader_mode", icons::BOOKMARK),
        ("Historial", "Abrir zynkn://historial con buscador (Ctrl+H)", "open_history", icons::ROTATE_CCW),
        ("Descargas", "Abrir gestor completo zynkn://descargas", "open_downloads_page", icons::DOWNLOAD),
        ("Dormir pestañas inactivas", "Liberar memoria cerrando procesos ocultos", "sleep_inactive", icons::MOON),
        ("Fijar / Desfijar pestaña", "Proteger la pestaña activa contra cierre/sleep", "toggle_pin", icons::STAR),
        ("Silenciar / Activar sonido", "Alternar audio de la pestaña activa", "toggle_mute", icons::VOLUME_OFF),
        ("Modo compacto", "Ocultar barra de pestañas (Ctrl+Shift+C)", "toggle_compact", icons::SWAP_H),
        ("Ajustes", "Abrir configuración completa (Ctrl+,)", "settings", icons::SETTINGS),
        ("Alternar Eco Mode", "Suspender pestañas ocultas en 15 s y ahorrar RAM", "toggle_eco", icons::MOON),
        ("Editor de temas custom", "Personalizar e importar/exportar JSON", "open_appearance", icons::SUN),
        ("Reabrir pestaña cerrada", "Restaurar última pestaña (Ctrl+Shift+T)", "reopen_tab", icons::ROTATE_CCW),
    ];
    for (label, sub, cmd, ico) in cmds {
        if matches(label, sub) || matches(cmd, "") {
            out.push(PaletteEntry {
                category: "Acción",
                label: (*label).to_string(),
                sub: (*sub).to_string(),
                icon_bytes: ico,
                accent: cur_accent,
                action: PaletteAction::Command(cmd),
            });
        }
    }

    // 2) Themes
    for preset in ThemePreset::ALL {
        let lbl = format!("Tema: {}", preset.label());
        if matches(&lbl, "tema apariencia color") {
            out.push(PaletteEntry {
                category: "Tema",
                label: lbl,
                sub: "Aplicar en vivo".to_string(),
                icon_bytes: icons::SUN,
                accent: cur_accent,
                action: PaletteAction::SetTheme(*preset),
            });
        }
    }

    if !cmd_only {
        // 3) Open tabs (across all workspaces)
        for tab in &shell.state.tabs {
            let dom = extract_domain(&tab.url);
            if matches(&tab.title, &tab.url) {
                let ws_name = shell
                    .state
                    .workspaces
                    .iter()
                    .find(|w| w.id == tab.workspace_id)
                    .map(|w| w.name.as_str())
                    .unwrap_or("Espacio");
                out.push(PaletteEntry {
                    category: "Pestaña",
                    label: if tab.title.trim().is_empty() {
                        tab.url.clone()
                    } else {
                        tab.title.clone()
                    },
                    sub: format!("{ws_name} · {dom}"),
                    icon_bytes: if tab.pinned { icons::STAR } else { icons::GLOBE },
                    accent: cur_accent,
                    action: PaletteAction::SwitchTab(tab.workspace_id, tab.id),
                });
            }
        }

        // 4) Extensions with popup
        for ext in &shell.extensions {
            if ext.manifest.popup.is_some()
                && matches(&ext.manifest.name, &ext.manifest.description)
            {
                let norm = ext.manifest.id.clone();
                out.push(PaletteEntry {
                    category: "Extensión",
                    label: ext.manifest.name.clone(),
                    sub: ext.manifest.description.clone(),
                    icon_bytes: icons::ext_icon_data(&ext.manifest.icon),
                    accent: icons::parse_hex_color(&ext.manifest.accent, cur_accent),
                    action: PaletteAction::OpenExtPopup(norm),
                });
            }
        }

        // 5) Bookmarks
        for bm in &shell.state.bookmarks {
            if matches(&bm.label, &bm.url) {
                out.push(PaletteEntry {
                    category: "Marcador",
                    label: bm.label.clone(),
                    sub: extract_domain(&bm.url),
                    icon_bytes: icons::BOOKMARK,
                    accent: 0xFBBF24,
                    action: PaletteAction::Navigate(bm.url.clone()),
                });
            }
        }

        // 6) History (only when searching)
        if !needle.is_empty() {
            for h in shell.history_items.iter().rev().take(80) {
                if matches(&h.title, &h.url) {
                    out.push(PaletteEntry {
                        category: "Historial",
                        label: if h.title.trim().is_empty() {
                            h.url.clone()
                        } else {
                            h.title.clone()
                        },
                        sub: h.url.clone(),
                        icon_bytes: icons::COMPASS,
                        accent: 0x94A3B8,
                        action: PaletteAction::Navigate(h.url.clone()),
                    });
                }
            }
        }
    }

    out.truncate(14);
    out
}

pub struct CommandPalettePopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl CommandPalettePopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for CommandPalettePopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.captured_hwnd {
            if let Ok(raw) = HasWindowHandle::window_handle(window) {
                if let Some(h) = NativeParentHandle::from_raw(raw.as_raw()) {
                    self.captured_hwnd = true;
                    if let Some(sh) = self.shell.upgrade() {
                        sh.update(cx, |s, _| s.register_cmd_popup_hwnd(h));
                    }
                }
            }
        }
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (query, selected, palette, accent, entries, focus_handle) =
            shell_entity.read_with(cx, |s, _| {
                (
                    s.cmd_query.clone(),
                    s.cmd_selected,
                    s.effective_palette(),
                    s.active_accent_hex(),
                    build_palette_entries(s, &s.cmd_query),
                    s.cmd_focus.clone(),
                )
            });
        let bg = if palette.is_light { 0xFFFFFFFC } else { (palette.bg_panel << 8) | 0xFA };
        let input_bg = if palette.is_light { 0xF1F5F9FF } else { (palette.bg_pill << 8) | 0xEE };
        let border = if palette.is_light { 0xCBD5E1 } else { palette.border_strong };
        let txt = palette.text_primary;
        let muted = palette.text_muted;
        let dim = palette.text_dim;
        let total = entries.len();
        let clamped_sel = selected.min(total.saturating_sub(1));
        let weak_key = self.shell.clone();
        let weak_close = self.shell.clone();
        let weak_pick = self.shell.clone();

        div()
            .id("cmd-palette-root")
            .track_focus(&focus_handle)
            .size_full()
            .bg(rgba(bg))
            .rounded(px(14.0))
            .border_1()
            .border_color(rgb(border))
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                let Some(sh) = weak_key.upgrade() else { return };
                let key = ev.keystroke.key.as_str();
                sh.update(cx, |s, cx| {
                    match key {
                        "escape" => s.close_command_palette(cx),
                        "down" => {
                            let n = build_palette_entries(s, &s.cmd_query).len();
                            if n > 0 {
                                s.cmd_selected = (s.cmd_selected + 1) % n;
                                cx.notify();
                            }
                        }
                        "up" => {
                            let n = build_palette_entries(s, &s.cmd_query).len();
                            if n > 0 {
                                s.cmd_selected = (s.cmd_selected + n - 1) % n;
                                cx.notify();
                            }
                        }
                        "enter" => {
                            let list = build_palette_entries(s, &s.cmd_query);
                            if let Some(item) = list.get(s.cmd_selected.min(list.len().saturating_sub(1))) {
                                s.execute_palette_action(item.action.clone(), cx);
                            } else if !s.cmd_query.trim().is_empty() {
                                let q = s.cmd_query.clone();
                                s.execute_palette_action(PaletteAction::Navigate(q), cx);
                            }
                        }
                        "backspace" => {
                            s.cmd_query.pop();
                            s.cmd_selected = 0;
                            cx.notify();
                        }
                        _ => {
                            if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.alt {
                                if let Some(ch) = &ev.keystroke.key_char {
                                    if ch.chars().all(|c| !c.is_control()) {
                                        s.cmd_query.push_str(ch);
                                        s.cmd_selected = 0;
                                        cx.notify();
                                    }
                                }
                            }
                        }
                    }
                });
            })
            // Header search input
            .child(
                div()
                    .w_full()
                    .px(px(14.0))
                    .py(px(12.0))
                    .border_b_1()
                    .border_color(rgb(palette.border_subtle))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .bg(rgba(input_bg))
                    .child(icons::icon(icons::SEARCH, 15.0, accent))
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(rgb(if query.is_empty() { dim } else { txt }))
                            .child(if query.is_empty() {
                                "Buscar pestañas, marcadores, temas o >comando…".to_string()
                            } else {
                                format!("{query}|")
                            }),
                    )
                    .child(
                        div()
                            .id("cmd-close-btn")
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .bg(rgba(if palette.is_light { 0xE2E8F0FF } else { 0xFFFFFF12 }))
                            .text_xs()
                            .text_color(rgb(muted))
                            .cursor_pointer()
                            .on_click(move |_, _, cx| {
                                if let Some(sh) = weak_close.upgrade() {
                                    sh.update(cx, |s, cx| s.close_command_palette(cx));
                                }
                            })
                            .child("Esc"),
                    ),
            )
            // Results list
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .p(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .overflow_hidden()
                    .children(entries.into_iter().enumerate().map(move |(idx, entry)| {
                        let is_sel = idx == clamped_sel;
                        let wp = weak_pick.clone();
                        let action = entry.action.clone();
                        let row_bg = if is_sel {
                            (accent << 8) | 0x26
                        } else {
                            0x00000000
                        };
                        let hover_bg = if palette.is_light {
                            0x0F172A0D
                        } else {
                            0xFFFFFF0D
                        };
                        div()
                            .id(("cmd-row", idx))
                            .w_full()
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(9.0))
                            .bg(rgba(row_bg))
                            .hover(move |st| st.bg(rgba(hover_bg)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .on_click(move |_, _, cx| {
                                if let Some(sh) = wp.upgrade() {
                                    sh.update(cx, |s, cx| s.execute_palette_action(action.clone(), cx));
                                }
                            })
                            .child(
                                div()
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .rounded(px(7.0))
                                    .bg(rgba((entry.accent << 8) | 0x24))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .flex_shrink_0()
                                    .child(icons::icon(entry.icon_bytes, 13.0, entry.accent)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(txt))
                                            .truncate()
                                            .child(entry.label),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(dim))
                                            .truncate()
                                            .child(entry.sub),
                                    ),
                            )
                            .child(
                                div()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(5.0))
                                    .bg(rgba(if palette.is_light { 0xE2E8F0AA } else { 0xFFFFFF0D }))
                                    .text_xs()
                                    .text_color(rgb(muted))
                                    .child(SharedString::from(entry.category)),
                            )
                    })),
            )
            // Subtle footer hint
            .child(
                div()
                    .w_full()
                    .px(px(14.0))
                    .py(px(6.0))
                    .border_t_1()
                    .border_color(rgb(palette.border_subtle))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_xs()
                    .text_color(rgb(dim))
                    .child("↑↓ navegar · Enter ejecutar · > solo comandos")
                    .child(format!("{total} resultado(s)")),
            )
            .into_any_element()
    }
}

/// Native floating Find-in-Page bar (`Ctrl+F`) rendered above WebView2.
pub struct FindPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl FindPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for FindPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.captured_hwnd {
            if let Ok(raw) = HasWindowHandle::window_handle(window) {
                if let Some(h) = NativeParentHandle::from_raw(raw.as_raw()) {
                    self.captured_hwnd = true;
                    if let Some(sh) = self.shell.upgrade() {
                        sh.update(cx, |s, _| s.register_find_popup_hwnd(h));
                    }
                }
            }
        }
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (q, cs, active, total, palette, accent, focus_handle) =
            shell_entity.read_with(cx, |s, _| {
                (
                    s.find_query.clone(),
                    s.find_case_sensitive,
                    s.find_active,
                    s.find_total,
                    s.effective_palette(),
                    s.active_accent_hex(),
                    s.find_focus.clone(),
                )
            });
        let bg = if palette.is_light { 0xFFFFFFFC } else { (palette.bg_panel << 8) | 0xFA };
        let border = if palette.is_light { 0xCBD5E1 } else { palette.border_strong };
        let txt = palette.text_primary;
        let muted = palette.text_muted;
        let counter = if q.is_empty() {
            String::new()
        } else if total == 0 {
            "0/0".to_string()
        } else {
            format!("{active}/{total}")
        };
        let wk = self.shell.clone();
        let wc = self.shell.clone();
        let wp = self.shell.clone();
        let wn = self.shell.clone();
        let wx = self.shell.clone();

        div()
            .id("find-popup-root")
            .track_focus(&focus_handle)
            .size_full()
            .px(px(10.0))
            .bg(rgba(bg))
            .rounded(px(11.0))
            .border_1()
            .border_color(rgb(border))
            .flex()
            .items_center()
            .gap(px(6.0))
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                let Some(sh) = wk.upgrade() else { return };
                let key = ev.keystroke.key.as_str();
                let shift = ev.keystroke.modifiers.shift;
                sh.update(cx, |s, cx| match key {
                    "escape" => s.close_find(cx),
                    "enter" => s.step_find(if shift { -1 } else { 1 }, cx),
                    "backspace" => {
                        s.find_query.pop();
                        s.run_find_query(0, cx);
                    }
                    _ => {
                        if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.alt {
                            if let Some(ch) = &ev.keystroke.key_char {
                                if ch.chars().all(|c| !c.is_control()) {
                                    s.find_query.push_str(ch);
                                    s.run_find_query(0, cx);
                                }
                            }
                        }
                    }
                });
            })
            .child(icons::icon(icons::SEARCH, 13.0, accent))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .text_xs()
                    .text_color(rgb(if q.is_empty() { muted } else { txt }))
                    .truncate()
                    .child(if q.is_empty() {
                        "Buscar en la página…".to_string()
                    } else {
                        format!("{q}|")
                    }),
            )
            .when(!counter.is_empty(), |el| {
                el.child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(if total == 0 { 0xF87171 } else { muted }))
                        .child(counter),
                )
            })
            .child(
                div()
                    .id("find-case")
                    .px(px(5.0))
                    .py(px(2.0))
                    .rounded(px(5.0))
                    .bg(rgba(if cs { (accent << 8) | 0x33 } else { 0x00000000 }))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(if cs { accent } else { muted }))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        if let Some(sh) = wc.upgrade() {
                            sh.update(cx, |s, cx| {
                                s.find_case_sensitive = !s.find_case_sensitive;
                                s.run_find_query(0, cx);
                            });
                        }
                    })
                    .child("Aa"),
            )
            .child(
                div()
                    .id("find-prev")
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|st| st.bg(rgba(0xFFFFFF14)))
                    .on_click(move |_, _, cx| {
                        if let Some(sh) = wp.upgrade() {
                            sh.update(cx, |s, cx| s.step_find(-1, cx));
                        }
                    })
                    .child(icons::icon(icons::CHEVRON_LEFT, 12.0, muted)),
            )
            .child(
                div()
                    .id("find-next")
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|st| st.bg(rgba(0xFFFFFF14)))
                    .on_click(move |_, _, cx| {
                        if let Some(sh) = wn.upgrade() {
                            sh.update(cx, |s, cx| s.step_find(1, cx));
                        }
                    })
                    .child(icons::icon(icons::CHEVRON_RIGHT, 12.0, muted)),
            )
            .child(
                div()
                    .id("find-close")
                    .w(px(22.0))
                    .h(px(22.0))
                    .rounded(px(5.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|st| st.bg(rgba(0xFFFFFF14)))
                    .on_click(move |_, _, cx| {
                        if let Some(sh) = wx.upgrade() {
                            sh.update(cx, |s, cx| s.close_find(cx));
                        }
                    })
                    .child(icons::icon(icons::CLOSE_X, 12.0, muted)),
            )
            .into_any_element()
    }
}
