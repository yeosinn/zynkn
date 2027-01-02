//! Native 120 FPS panels for `zynkn://sistema`, Eco Mode, Session Snapshots,
//! AI Sidecar (0 MB idle — pure WinHTTP to Ollama / BYOK with DPAPI keys),
//! Site Permissions / Clear Browsing Data, and Custom Theme JSON Editor.

use crate::icons;
use crate::{ZynknShell, extract_domain};
use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, rgb, rgba};
use zynkn_core::TabStatus;
use zynkn_engine::shared::PermissionDecision;

fn panel_card() -> gpui::Div {
    div()
        .w_full()
        .p(px(14.0))
        .rounded(px(13.0))
        .bg(rgb(crate::theme_rt::bg_panel()))
        .border_1()
        .border_color(rgb(crate::theme_rt::border_subtle()))
        .flex()
        .flex_col()
        .gap(px(10.0))
}

fn stat_tile(label: &'static str, value: String, color: u32) -> impl IntoElement {
    div()
        .flex_1()
        .min_w(px(110.0))
        .p(px(11.0))
        .rounded(px(10.0))
        .bg(rgb(crate::theme_rt::bg_pill()))
        .border_1()
        .border_color(rgba((color << 8) | 0x33))
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(div().text_xs().text_color(rgb(crate::theme_rt::text_dim())).child(label))
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(color))
                .child(value),
        )
}

/// `zynkn://sistema` — live diagnostics, Eco Mode, tab states, and Session Snapshots.
pub(crate) fn render_system_dashboard(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let ui_mb = shell.state.perf.ui_process_ram_mb;
    let total_mb = shell.state.perf.total_process_tree_ram_mb;
    let engine_mb = (total_mb - ui_mb).max(0.0);
    let procs = shell.state.perf.process_count;
    let gpu_on = shell.boot_hardware_accel;
    let crashes = shell.process_failed_count;
    let blocked = shell.blocked_requests;
    let eco = shell.eco_mode;
    let snap_name = shell.snapshot_name_input.clone();
    let snap_focused = shell.active_sys_field == 1;
    let snapshots = shell.session_snapshots.clone();

    let rows: Vec<_> = shell
        .state
        .tabs
        .iter()
        .map(|t| {
            let ws_incog = shell
                .state
                .workspaces
                .iter()
                .find(|w| w.id == t.workspace_id)
                .is_some_and(|w| w.incognito);
            let is_active = shell.state.active_tab == Some(t.id);
            let is_suspended = shell.suspended_tabs.contains(&t.id);
            let status_lbl = if t.status == TabStatus::Sleeping {
                ("Dormida", 0x64748Bu32)
            } else if is_suspended {
                ("Suspendida", 0x38BDF8u32)
            } else if is_active {
                ("Activa", 0x34D399u32)
            } else if shell.engine.has_live_browser(t.id) {
                ("Viva", 0xFBBF24u32)
            } else {
                ("Lista", 0x94A3B8u32)
            };
            (
                t.id,
                t.workspace_id,
                if t.title.trim().is_empty() { t.url.clone() } else { t.title.clone() },
                extract_domain(&t.url),
                t.pinned,
                ws_incog,
                status_lbl.0,
                status_lbl.1,
            )
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Live metrics ribbon
        .child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .child(stat_tile("UI nativa (GPUI)", format!("{ui_mb:.1} MB"), 0x34D399))
                .child(stat_tile("Motor WebView2", format!("{engine_mb:.0} MB"), 0x38BDF8))
                .child(stat_tile("Procesos", format!("{procs}"), accent))
                .child(stat_tile(
                    "GPU WebView2",
                    if gpu_on { "Activa".into() } else { "OFF (CPU)".into() },
                    if gpu_on { 0x34D399 } else { 0xF59E0B },
                ))
                .child(stat_tile(
                    "Fallos motor",
                    format!("{crashes}"),
                    if crashes == 0 { 0x34D399 } else { 0xF87171 },
                ))
                .child(stat_tile("Bloqueos escudo", format!("{blocked}"), 0xA78BFA)),
        )
        // Live 60-point RAM Sparkline (UI + WebView2)
        .child({
            let hist = &shell.ram_history;
            let peak = hist
                .iter()
                .map(|(u, e)| u + e)
                .fold(120.0_f32, f32::max);
            let latest_txt = hist
                .last()
                .map(|(u, e)| format!("UI {:.0} MB · WebView2 {:.0} MB (máx {:.0} MB)", u, e, peak))
                .unwrap_or_else(|| "Recogiendo muestras…".to_string());
            panel_card()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child("Histórico de RAM (últimos 60 s)"),
                        )
                        .child(div().text_xs().text_color(rgb(crate::theme_rt::text_dim())).child(latest_txt)),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(64.0))
                        .px(px(6.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(rgb(crate::theme_rt::bg_pill()))
                        .flex()
                        .items_end()
                        .gap(px(2.0))
                        .children((0..hist.len()).map(|i| {
                            let (u, e) = hist[i];
                            let total = (u + e).max(1.0);
                            let h_total = ((total / peak) * 50.0).clamp(3.0, 52.0);
                            let h_ui = ((u / total) * h_total).clamp(2.0, h_total);
                            let h_eng = (h_total - h_ui).max(0.0);
                            div()
                                .flex_1()
                                .min_w(px(2.0))
                                .flex()
                                .flex_col()
                                .justify_end()
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(h_eng))
                                        .rounded_t(px(1.5))
                                        .bg(rgb(0x38BDF8)),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(h_ui))
                                        .bg(rgb(0x34D399)),
                                )
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .text_xs()
                        .text_color(rgb(crate::theme_rt::text_dim()))
                        .child("■ Verde: UI nativa (GPUI)")
                        .child("■ Azul: Motor WebView2"),
                )
        })
        // Exclusive ZynkN v0.6.0 Power Suite: RAM Budget, Auto Game Mode, Audio Ducking, X-Ray, Tab Router
        .child(crate::power_features::render_power_controls(shell, accent, cx))
        // Eco Mode + Copy Diagnostic
        .child(
            panel_card()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .child("Eco Mode (Ahorro agresivo de RAM y batería)"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_muted()))
                                        .child("Suspende pestañas ocultas con TrySuspend() tras 15 s (en vez de 45 s) y reduce el tope en segundo plano a 3."),
                                ),
                        )
                        .child(
                            div()
                                .id("sys-eco-toggle")
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(rgb(if eco { 0x34D399 } else { crate::theme_rt::bg_pill() }))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if eco { 0x0F172A } else { crate::theme_rt::text_primary() }))
                                .cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| s.toggle_eco_mode(cx)))
                                .child(if eco { "Activado" } else { "Activar" }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("sys-copy-diag")
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(rgb(accent))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| s.copy_system_diagnostic(cx)))
                                .child("Copiar diagnóstico completo"),
                        )
                        .child(
                            div()
                                .id("sys-export-beta")
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| s.export_beta_report(cx)))
                                .child("Exportar reporte beta"),
                        )
                        .child(
                            div()
                                .id("sys-sleep-all")
                                .px(px(12.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| s.sleep_inactive_tabs(cx)))
                                .child("Dormir inactivas ahora"),
                        ),
                ),
        )
        // Session Snapshots
        .child(
            panel_card()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child("Sesiones guardadas (Snapshots)"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("sys-snap-input")
                                .flex_1()
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(8.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .border_1()
                                .border_color(rgb(if snap_focused { accent } else { crate::theme_rt::border_subtle() }))
                                .text_xs()
                                .text_color(rgb(if snap_name.is_empty() { crate::theme_rt::text_dim() } else { crate::theme_rt::text_primary() }))
                                .cursor_text()
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.active_sys_field = 1;
                                    s.settings_input_focus = true;
                                    cx.notify();
                                }))
                                .child(if snap_name.is_empty() {
                                    "Nombre del snapshot (ej. Trabajo, TFG)…".to_string()
                                } else if snap_focused {
                                    format!("{snap_name}|")
                                } else {
                                    snap_name.clone()
                                }),
                        )
                        .child(
                            div()
                                .id("sys-snap-save")
                                .px(px(12.0))
                                .py(px(7.0))
                                .rounded(px(8.0))
                                .bg(rgb(accent))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| s.save_current_snapshot(cx)))
                                .child("Guardar espacio actual"),
                        ),
                )
                .children(snapshots.into_iter().enumerate().map(|(i, sn)| {
                    let count = sn.tabs.len();
                    div()
                        .w_full()
                        .px(px(10.0))
                        .py(px(7.0))
                        .rounded(px(8.0))
                        .bg(rgb(crate::theme_rt::bg_pill()))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .child(sn.name),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_dim()))
                                        .child(format!("{count} pestaña(s) · {}", sn.created_at)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id(("sys-snap-restore", i))
                                        .px(px(9.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .bg(rgba((accent << 8) | 0x2A))
                                        .text_xs()
                                        .text_color(rgb(accent))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.restore_snapshot(i, cx);
                                        }))
                                        .child("Restaurar"),
                                )
                                .child(
                                    div()
                                        .id(("sys-snap-del", i))
                                        .px(px(7.0))
                                        .py(px(4.0))
                                        .rounded(px(6.0))
                                        .cursor_pointer()
                                        .hover(|st| st.bg(rgba(0xF8717122)))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.delete_snapshot(i, cx);
                                        }))
                                        .child(icons::icon(icons::TRASH, 12.0, 0xF87171)),
                                ),
                        )
                })),
        )
        // Live tabs state table
        .child(
            panel_card()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child(format!("Estado real de pestañas ({})", rows.len())),
                )
                .children(rows.into_iter().map(
                    |(tid, _ws, title, dom, pinned, incog, st_lbl, st_col)| {
                        div()
                            .w_full()
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(8.0))
                            .bg(rgb(crate::theme_rt::bg_pill()))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(crate::theme_rt::text_primary()))
                                            .truncate()
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(crate::theme_rt::text_dim()))
                                            .truncate()
                                            .child(dom),
                                    ),
                            )
                            .when(pinned, |el| {
                                el.child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(5.0))
                                        .bg(rgba(0xFBBF2426))
                                        .text_xs()
                                        .text_color(rgb(0xFBBF24))
                                        .child("Fijada"),
                                )
                            })
                            .when(incog, |el| {
                                el.child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(5.0))
                                        .bg(rgba(0xA78BFA28))
                                        .text_xs()
                                        .text_color(rgb(0xC4B5FD))
                                        .child("Incógnito"),
                                )
                            })
                            .child(
                                div()
                                    .px(px(7.0))
                                    .py(px(2.0))
                                    .rounded(px(5.0))
                                    .bg(rgba((st_col << 8) | 0x26))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(st_col))
                                    .child(SharedString::from(st_lbl)),
                            )
                            .child(
                                div()
                                    .id(("sys-pin", tid.0 as usize))
                                    .px(px(7.0))
                                    .py(px(3.0))
                                    .rounded(px(6.0))
                                    .cursor_pointer()
                                    .hover(|st| st.bg(rgba(0xFFFFFF12)))
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_muted()))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.toggle_pin_tab(tid, cx);
                                    }))
                                    .child(if pinned { "Soltar" } else { "Fijar" }),
                            )
                    },
                )),
        )
}

/// Optional AI Sidecar (`0 MB` idle — WinHTTP only when user triggers an action).
pub(crate) fn render_ai_sidecar(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let is_incog = shell.is_active_workspace_incognito();
    let prov = shell.ai_provider.clone();
    let model = shell.ai_model.clone();
    let ep = shell.ai_endpoint.clone();
    let key_in = shell.ai_api_key_input.clone();
    let prompt = shell.ai_prompt_input.clone();
    let has_saved = shell
        .ai_keys_saved
        .get(&prov)
        .is_some_and(|k| !k.trim().is_empty());
    let f_id = shell.active_sys_field;
    let busy = shell.ai_busy;
    let resp = shell.ai_response.clone();
    let status = shell.ai_status.clone();

    let providers = ["ollama", "gemini", "openai", "anthropic", "compatible"];

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            panel_card()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child("AI Sidecar ligero (BYOK / Ollama local)"),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .bg(rgba(0x34D39924))
                                .text_xs()
                                .text_color(rgb(0x34D399))
                                .child("0 MB RAM en reposo"),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(crate::theme_rt::text_muted()))
                        .child("ZynkN no descarga ni carga modelos en memoria. Tus claves API se guardan cifradas en ai_keys.dpapi mediante Windows DPAPI."),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .children(providers.iter().map(|&p| {
                            let active = prov == p;
                            div()
                                .id(("ai-prov", p.len() + if p == "openai" { 10 } else { 0 }))
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(7.0))
                                .bg(rgba(if active { (accent << 8) | 0x30 } else { (crate::theme_rt::bg_pill() << 8) | 0xFF }))
                                .border_1()
                                .border_color(rgb(if active { accent } else { crate::theme_rt::border_subtle() }))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(if active { accent } else { crate::theme_rt::text_muted() }))
                                .cursor_pointer()
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.ai_provider = p.to_string();
                                    s.ai_model = match p {
                                        "ollama" => "llama3.2".into(),
                                        "gemini" => "gemini-2.0-flash".into(),
                                        "anthropic" => "claude-3-5-sonnet-latest".into(),
                                        _ => "gpt-4o-mini".into(),
                                    };
                                    if p == "ollama" {
                                        s.ai_endpoint = "http://127.0.0.1:11434".into();
                                    } else if p == "compatible" {
                                        s.ai_endpoint = "https://api.openai.com/v1".into();
                                    } else {
                                        s.ai_endpoint.clear();
                                    }
                                    cx.notify();
                                }))
                                .child(p)
                        })),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("ai-model-in")
                                .flex_1()
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(8.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .border_1()
                                .border_color(rgb(if f_id == 2 { accent } else { crate::theme_rt::border_subtle() }))
                                .text_xs()
                                .text_color(rgb(if model.is_empty() { crate::theme_rt::text_dim() } else { crate::theme_rt::text_primary() }))
                                .cursor_text()
                                .on_click(cx.listener(|s, _, _, cx| { s.active_sys_field = 2; cx.notify(); }))
                                .child(if model.is_empty() { "Modelo…".into() } else if f_id == 2 { format!("{model}|") } else { model }),
                        )
                        .child(
                            div()
                                .id("ai-ep-in")
                                .flex_1()
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(8.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .border_1()
                                .border_color(rgb(if f_id == 3 { accent } else { crate::theme_rt::border_subtle() }))
                                .text_xs()
                                .text_color(rgb(if ep.is_empty() { crate::theme_rt::text_dim() } else { crate::theme_rt::text_primary() }))
                                .cursor_text()
                                .on_click(cx.listener(|s, _, _, cx| { s.active_sys_field = 3; cx.notify(); }))
                                .child(if ep.is_empty() { "Endpoint (opcional)…".into() } else if f_id == 3 { format!("{ep}|") } else { ep }),
                        ),
                )
                .when(prov != "ollama", |el| {
                    el.child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("ai-key-in")
                                    .flex_1()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(crate::theme_rt::bg_pill()))
                                    .border_1()
                                    .border_color(rgb(if f_id == 4 { accent } else { crate::theme_rt::border_subtle() }))
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .cursor_text()
                                    .on_click(cx.listener(|s, _, _, cx| { s.active_sys_field = 4; cx.notify(); }))
                                    .child(if key_in.is_empty() {
                                        if has_saved { "•••••••• (clave guardada en DPAPI)".to_string() } else { "Pegar API Key (cifrada con DPAPI)…".to_string() }
                                    } else {
                                        format!("{}{}", "•".repeat(key_in.chars().count().min(28)), if f_id == 4 { "|" } else { "" })
                                    }),
                            )
                            .child(
                                div()
                                    .id("ai-key-save")
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(accent))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|s, _, _, cx| s.save_ai_api_key(cx)))
                                    .child("Guardar clave"),
                            ),
                    )
                }),
        )
        .when(is_incog, |el| {
            el.child(
                div()
                    .w_full()
                    .p(px(12.0))
                    .rounded(px(11.0))
                    .bg(rgba(0xA78BFA22))
                    .border_1()
                    .border_color(rgba(0xA78BFA66))
                    .text_xs()
                    .text_color(rgb(0xDDD6FE))
                    .child("Espacio Incógnito activo: el envío de contenido web al Sidecar IA está bloqueado automáticamente por privacidad."),
            )
        })
        .when(!is_incog, |el| {
            el.child(
                panel_card()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("ai-act-sum")
                                    .px(px(11.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(accent))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|s, _, _, cx| s.run_ai_page_action("summary", cx)))
                                    .child("Resumir página activa"),
                            )
                            .child(
                                div()
                                    .id("ai-act-exp")
                                    .px(px(11.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(crate::theme_rt::bg_pill()))
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|s, _, _, cx| s.run_ai_page_action("explain", cx)))
                                    .child("Explicar puntos clave"),
                            )
                            .child(
                                div()
                                    .id("ai-act-cmp")
                                    .px(px(11.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(crate::theme_rt::bg_pill()))
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|s, _, _, cx| s.run_ai_compare_workspace(cx)))
                                    .child("Resumir pestañas del espacio"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("ai-prompt-in")
                                    .flex_1()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(crate::theme_rt::bg_pill()))
                                    .border_1()
                                    .border_color(rgb(if f_id == 5 { accent } else { crate::theme_rt::border_subtle() }))
                                    .text_xs()
                                    .text_color(rgb(if prompt.is_empty() { crate::theme_rt::text_dim() } else { crate::theme_rt::text_primary() }))
                                    .cursor_text()
                                    .on_click(cx.listener(|s, _, _, cx| { s.active_sys_field = 5; cx.notify(); }))
                                    .child(if prompt.is_empty() {
                                        "Pregunta libre sobre la página actual…".to_string()
                                    } else if f_id == 5 {
                                        format!("{prompt}|")
                                    } else {
                                        prompt
                                    }),
                            )
                            .child(
                                div()
                                    .id("ai-ask-btn")
                                    .px(px(12.0))
                                    .py(px(7.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(accent))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|s, _, _, cx| s.run_ai_page_action("ask", cx)))
                                    .child(if busy { "Pensando…" } else { "Preguntar" }),
                            ),
                    )
                    .when_some(status, |el, (msg, ok)| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(rgb(if ok { 0x34D399 } else { 0xF87171 }))
                                .child(msg),
                        )
                    })
                    .when(!resp.is_empty(), |el| {
                        el.child(
                            div()
                                .w_full()
                                .p(px(12.0))
                                .rounded(px(9.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .border_1()
                                .border_color(rgb(crate::theme_rt::border_subtle()))
                                .text_xs()
                                .line_height(px(18.0))
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child(resp),
                        )
                    }),
            )
        })
}

/// Clear Browsing Data + Per-Domain Site Permissions card injected into `Ajustes → Privacidad`.
fn clear_check_row(
    id: &'static str,
    title: &'static str,
    subtitle: String,
    checked: bool,
    accent: u32,
    cx: &mut Context<ZynknShell>,
    on_toggle: impl Fn(&mut ZynknShell, &mut Context<ZynknShell>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px(px(12.0))
        .py(px(9.0))
        .rounded(px(9.0))
        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
        .flex()
        .items_center()
        .gap(px(12.0))
        .cursor_pointer()
        .on_click(cx.listener(move |s, _, _, cx| on_toggle(s, cx)))
        .child(
            div()
                .w(px(18.0))
                .h(px(18.0))
                .flex_shrink_0()
                .rounded(px(5.0))
                .bg(if checked {
                    rgb(accent)
                } else {
                    rgba(0x00000000)
                })
                .border_1()
                .border_color(rgb(if checked {
                    accent
                } else {
                    crate::theme_rt::border_strong()
                }))
                .flex()
                .items_center()
                .justify_center()
                .when(checked, |c| c.child(icons::icon(icons::CHECK, 12.0, 0x0E0F12))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(crate::theme_rt::text_dim()))
                        .child(subtitle),
                ),
        )
}

pub(crate) fn render_privacy_tools_card(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let mins = shell.clear_mins;
    let ck = shell.clear_mask_cookies;
    let ch = shell.clear_mask_cache;
    let st = shell.clear_mask_storage;
    let hi = shell.clear_mask_history;
    let dl = shell.clear_mask_downloads;
    let pr = shell.clear_mask_perms;
    let show_more_ranges = shell.clear_ranges_expanded;
    let show_more_items = shell.clear_more_expanded;

    // Real counts within the selected time range (zero fake numbers!)
    let now_u = crate::shell_types::now_unix_secs();
    let hist_in_range: Vec<&crate::shell_types::SavedHistoryItem> = shell
        .history_items
        .iter()
        .filter(|h| {
            mins == 0 || h.visited_at == 0 || now_u.saturating_sub(h.visited_at) <= (mins as u64) * 60
        })
        .collect();
    let hist_count = hist_in_range.len();
    let mut uniq_domains = std::collections::HashSet::new();
    for h in &hist_in_range {
        let d = extract_domain(&h.url);
        if !d.is_empty() {
            uniq_domains.insert(d.to_ascii_lowercase());
        }
    }
    let hist_sub = if hist_count == 0 {
        "Sin entradas en este rango".to_string()
    } else if uniq_domains.len() <= 1 {
        format!("{hist_count} entrada(s) · {} sitio", uniq_domains.len())
    } else {
        let sample = uniq_domains.iter().next().cloned().unwrap_or_default();
        format!("{hist_count} entradas · {sample} + {} sitios", uniq_domains.len() - 1)
    };
    let done_dl_count = shell.downloads.iter().filter(|d| !d.is_in_progress).count();
    let dl_sub = if done_dl_count == 0 {
        "Sin descargas completadas en lista".to_string()
    } else {
        format!("{done_dl_count} elemento(s)")
    };

    let mut perm_rows: Vec<(String, String, Option<PermissionDecision>)> = shell
        .seen_permissions
        .iter()
        .map(|(d, k)| (d.clone(), k.clone(), shell.site_permissions.get(d, k)))
        .collect();
    for (k, v) in &shell.site_permissions.rules {
        if let Some((d, kind)) = k.split_once('|') {
            if !perm_rows.iter().any(|(dd, kk, _)| dd == d && kk == kind) {
                perm_rows.push((d.to_string(), kind.to_string(), Some(*v)));
            }
        }
    }
    let perm_count = perm_rows.len();

    let primary_ranges: &[(u32, &str)] = &[
        (15, "Últimos 15 min"),
        (60, "Última hora"),
        (1440, "Últimas 24 horas"),
    ];
    let extra_ranges: &[(u32, &str)] = &[
        (10_080, "7 días"),
        (40_320, "4 semanas"),
        (0, "Desde siempre"),
    ];

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Clean Chrome-style Clear Browsing Data card
        .child(
            div()
                .w_full()
                .p(px(18.0))
                .rounded(px(16.0))
                .bg(rgb(crate::theme_rt::bg_panel()))
                .border_1()
                .border_color(rgb(crate::theme_rt::border_strong()))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child("Borrar datos de navegación"),
                )
                // Time range pills
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .children(primary_ranges.iter().copied().map(|(m, lbl)| {
                            let on = mins == m;
                            div()
                                .id(("clr-rng", m as usize))
                                .px(px(11.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(rgba(if on { (accent << 8) | 0x26 } else { 0x00000000 }))
                                .border_1()
                                .border_color(rgb(if on {
                                    accent
                                } else {
                                    crate::theme_rt::border_strong()
                                }))
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_xs()
                                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                .text_color(rgb(if on {
                                    accent
                                } else {
                                    crate::theme_rt::text_muted()
                                }))
                                .cursor_pointer()
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.clear_mins = m;
                                    cx.notify();
                                }))
                                .when(on, |el| el.child(icons::icon(icons::CHECK, 12.0, accent)))
                                .child(lbl)
                        }))
                        .when(show_more_ranges, |row| {
                            row.children(extra_ranges.iter().copied().map(|(m, lbl)| {
                                let on = mins == m;
                                div()
                                    .id(("clr-rng-x", m as usize))
                                    .px(px(11.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(rgba(if on { (accent << 8) | 0x26 } else { 0x00000000 }))
                                    .border_1()
                                    .border_color(rgb(if on {
                                        accent
                                    } else {
                                        crate::theme_rt::border_strong()
                                    }))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                    .text_color(rgb(if on {
                                        accent
                                    } else {
                                        crate::theme_rt::text_muted()
                                    }))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.clear_mins = m;
                                        cx.notify();
                                    }))
                                    .when(on, |el| el.child(icons::icon(icons::CHECK, 12.0, accent)))
                                    .child(lbl)
                            }))
                        })
                        .child(
                            div()
                                .id("clr-rng-more")
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .border_1()
                                .border_color(rgb(crate::theme_rt::border_strong()))
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_muted()))
                                .cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.clear_ranges_expanded = !s.clear_ranges_expanded;
                                    cx.notify();
                                }))
                                .child(if show_more_ranges { "Menos" } else { "Más" })
                                .child(icons::icon(icons::CHEVRON_DOWN, 11.5, crate::theme_rt::text_muted())),
                        ),
                )
                // Inner grouped checkboxes container
                .child(
                    div()
                        .w_full()
                        .p(px(6.0))
                        .rounded(px(12.0))
                        .bg(rgb(crate::theme_rt::bg_pill()))
                        .border_1()
                        .border_color(rgb(crate::theme_rt::border_subtle()))
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(clear_check_row(
                            "clr-hi",
                            "Historial de navegación",
                            hist_sub,
                            hi,
                            accent,
                            cx,
                            |s, cx| {
                                s.clear_mask_history = !s.clear_mask_history;
                                cx.notify();
                            },
                        ))
                        .child(clear_check_row(
                            "clr-ck",
                            "Cookies y otros datos de sitios",
                            "Sesiones iniciadas y preferencias guardadas en WebView2".to_string(),
                            ck,
                            accent,
                            cx,
                            |s, cx| {
                                s.clear_mask_cookies = !s.clear_mask_cookies;
                                cx.notify();
                            },
                        ))
                        .child(clear_check_row(
                            "clr-ch",
                            "Archivos e imágenes en caché",
                            "Caché temporal de páginas y multimedia".to_string(),
                            ch,
                            accent,
                            cx,
                            |s, cx| {
                                s.clear_mask_cache = !s.clear_mask_cache;
                                cx.notify();
                            },
                        ))
                        .child(clear_check_row(
                            "clr-dl",
                            "Historial de descargas",
                            dl_sub,
                            dl,
                            accent,
                            cx,
                            |s, cx| {
                                s.clear_mask_downloads = !s.clear_mask_downloads;
                                cx.notify();
                            },
                        ))
                        .when(show_more_items, |el| {
                            el.child(clear_check_row(
                                "clr-st",
                                "Almacenamiento local (localStorage / IndexedDB)",
                                "Datos guardados localmente por aplicaciones web".to_string(),
                                st,
                                accent,
                                cx,
                                |s, cx| {
                                    s.clear_mask_storage = !s.clear_mask_storage;
                                    cx.notify();
                                },
                            ))
                            .child(clear_check_row(
                                "clr-pr",
                                "Permisos por sitio",
                                format!("{perm_count} regla(s) registradas"),
                                pr,
                                accent,
                                cx,
                                |s, cx| {
                                    s.clear_mask_perms = !s.clear_mask_perms;
                                    cx.notify();
                                },
                            ))
                        }),
                )
                // Expandable "Mostrar más" button
                .child(
                    div()
                        .id("clr-more-toggle")
                        .w_full()
                        .h(px(34.0))
                        .rounded(px(10.0))
                        .bg(rgb(crate::theme_rt::bg_pill()))
                        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(6.0))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.clear_more_expanded = !s.clear_more_expanded;
                            cx.notify();
                        }))
                        .child(if show_more_items { "Mostrar menos" } else { "Mostrar más" })
                        .child(icons::icon(icons::CHEVRON_DOWN, 12.0, crate::theme_rt::text_muted())),
                )
                // Manage passwords vault link row
                .child(
                    div()
                        .id("clr-open-vault")
                        .w_full()
                        .px(px(14.0))
                        .py(px(11.0))
                        .rounded(px(11.0))
                        .bg(rgb(crate::theme_rt::bg_pill()))
                        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                        .border_1()
                        .border_color(rgb(crate::theme_rt::border_subtle()))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.settings_page = Some(crate::settings_view::SettingsSection::Passwords);
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .child("Gestionar contraseñas en tu bóveda"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_dim()))
                                        .child("Las claves cifradas en vault.dpapi nunca se borran desde aquí."),
                                ),
                        )
                        .child(icons::icon(icons::CHEVRON_RIGHT, 14.0, crate::theme_rt::text_muted())),
                )
                // Footer actions
                .child(
                    div()
                        .pt(px(2.0))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(10.0))
                        .child(
                            div()
                                .id("clr-cancel")
                                .px(px(12.0))
                                .py(px(7.0))
                                .rounded(px(8.0))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill())))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.settings_page = None;
                                    cx.notify();
                                }))
                                .child("Cancelar"),
                        )
                        .child(
                            div()
                                .id("clr-exec")
                                .px(px(14.0))
                                .py(px(7.0))
                                .rounded(px(8.0))
                                .bg(rgb(accent))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x0E0F12))
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.92))
                                .on_click(cx.listener(|s, _, _, cx| s.execute_clear_browsing_data(cx)))
                                .child("Eliminar de este dispositivo"),
                        ),
                ),
        )
        .child(
            panel_card()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child("Permisos por sitio (cámara, micrófono, notificaciones, ubicación)"),
                )
                .when(perm_rows.is_empty(), |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(rgb(crate::theme_rt::text_dim()))
                            .child("Los sitios que soliciten permisos aparecerán aquí para permitirlos o bloquearlos de forma persistente."),
                    )
                })
                .children(perm_rows.into_iter().enumerate().map(|(i, (dom, kind, dec))| {
                    let dom_a = dom.clone();
                    let kind_a = kind.clone();
                    let dom_b = dom.clone();
                    let kind_b = kind.clone();
                    let dom_c = dom.clone();
                    let kind_c = kind.clone();
                    div()
                        .w_full()
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(rgb(crate::theme_rt::bg_pill()))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child(format!("{dom} · {kind}")),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(5.0))
                                .child(
                                    div().id(("pm-a", i)).px(px(7.0)).py(px(3.0)).rounded(px(5.0))
                                        .bg(rgba(if dec == Some(PermissionDecision::Allow) { 0x34D39944 } else { 0xFFFFFF0D }))
                                        .text_xs().text_color(rgb(if dec == Some(PermissionDecision::Allow) { 0x34D399 } else { crate::theme_rt::text_muted() }))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |s, _, _, cx| s.set_site_perm(&dom_a, &kind_a, Some(PermissionDecision::Allow), cx)))
                                        .child("Permitir"),
                                )
                                .child(
                                    div().id(("pm-d", i)).px(px(7.0)).py(px(3.0)).rounded(px(5.0))
                                        .bg(rgba(if dec == Some(PermissionDecision::Deny) { 0xF8717144 } else { 0xFFFFFF0D }))
                                        .text_xs().text_color(rgb(if dec == Some(PermissionDecision::Deny) { 0xF87171 } else { crate::theme_rt::text_muted() }))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |s, _, _, cx| s.set_site_perm(&dom_b, &kind_b, Some(PermissionDecision::Deny), cx)))
                                        .child("Bloquear"),
                                )
                                .child(
                                    div().id(("pm-r", i)).px(px(7.0)).py(px(3.0)).rounded(px(5.0))
                                        .bg(rgba(0xFFFFFF0D)).text_xs().text_color(rgb(crate::theme_rt::text_dim()))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |s, _, _, cx| s.set_site_perm(&dom_c, &kind_c, None, cx)))
                                        .child("Preguntar"),
                                ),
                        )
                })),
        )
}

/// Full readable & copyable Bookmarks manager (`Ajustes → Marcadores` / `zynkn://marcadores`).
pub(crate) fn render_bookmarks_manager(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let bms = shell.state.bookmarks.clone();
    let folders = shell.state.bookmark_folders.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            panel_card()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child(format!("Todos los marcadores ({})", bms.len())),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_dim()))
                                .child(format!("{} carpeta(s) · clic en copiar para llevar el enlace", folders.len())),
                        ),
                )
                .when(bms.is_empty(), |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(rgb(crate::theme_rt::text_dim()))
                            .child("No hay marcadores guardados todavía. Pulsa la estrella o Ctrl+D para guardar páginas."),
                    )
                })
                .children(bms.into_iter().map(|bm| {
                    let bid = bm.id;
                    let url_open = bm.url.clone();
                    let url_copy = bm.url.clone();
                    let folder_name = bm
                        .folder_id
                        .and_then(|fid| folders.iter().find(|f| f.id == fid))
                        .map(|f| f.name.clone())
                        .unwrap_or_else(|| "Sin carpeta".to_string());
                    div()
                        .w_full()
                        .px(px(11.0))
                        .py(px(9.0))
                        .rounded(px(9.0))
                        .bg(rgb(crate::theme_rt::bg_pill()))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(crate::theme_rt::text_primary()))
                                                .child(bm.label),
                                        )
                                        .child(
                                            div()
                                                .px(px(6.0))
                                                .py(px(1.0))
                                                .rounded(px(5.0))
                                                .bg(rgba((accent << 8) | 0x20))
                                                .text_xs()
                                                .text_color(rgb(crate::theme_rt::text_muted()))
                                                .child(folder_name),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_dim()))
                                        .child(bm.url),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .flex_shrink_0()
                                .child(
                                    div()
                                        .id(("bmm-copy", bid.0 as usize))
                                        .px(px(9.0))
                                        .py(px(5.0))
                                        .rounded(px(6.0))
                                        .bg(rgba((accent << 8) | 0x26))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            cx.write_to_clipboard(gpui::ClipboardItem::new_string(url_copy.clone()));
                                            s.push_toast(
                                                crate::ToastSeverity::Info,
                                                "Enlace copiado",
                                                url_copy.clone(),
                                                None,
                                                Some(std::time::Duration::from_secs(3)),
                                                cx,
                                            );
                                        }))
                                        .child("Copiar"),
                                )
                                .child(
                                    div()
                                        .id(("bmm-open", bid.0 as usize))
                                        .px(px(9.0))
                                        .py(px(5.0))
                                        .rounded(px(6.0))
                                        .bg(rgba(0xFFFFFF12))
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.settings_page = None;
                                            s.open_url_in_new_tab(&url_open, cx);
                                        }))
                                        .child("Abrir"),
                                )
                                .child(
                                    div()
                                        .id(("bmm-del", bid.0 as usize))
                                        .p(px(5.0))
                                        .rounded(px(6.0))
                                        .cursor_pointer()
                                        .hover(|st| st.bg(rgba(0xF8717126)))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.state.delete_bookmark(bid);
                                            s.session_dirty = true;
                                            cx.notify();
                                        }))
                                        .child(icons::icon(icons::TRASH, 12.0, 0xF87171)),
                                ),
                        )
                })),
        )
}

/// Custom Theme JSON Editor card injected into `Ajustes → Apariencia`.
pub(crate) fn render_custom_theme_card(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let f = shell.custom_theme_field;
    let items = [
        (1u8, "Fondo base", shell.custom_bg_root_in.clone()),
        (2u8, "Panel", shell.custom_bg_panel_in.clone()),
        (3u8, "Acento", shell.custom_accent_in.clone()),
        (4u8, "Texto", shell.custom_text_in.clone()),
    ];
    panel_card()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child("Editor de tema personalizado (JSON)"),
                )
                .when(shell.custom_theme.is_some(), |el| {
                    el.child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .bg(rgba((accent << 8) | 0x26))
                            .text_xs()
                            .text_color(rgb(accent))
                            .child("Custom activo"),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .children(items.into_iter().map(|(id, lbl, val)| {
                    let preview = icons::parse_hex_color(&val, accent);
                    div()
                        .id(("ct-field", id as usize))
                        .flex_1()
                        .min_w(px(120.0))
                        .px(px(9.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(rgb(crate::theme_rt::bg_pill()))
                        .border_1()
                        .border_color(rgb(if f == id { accent } else { crate::theme_rt::border_subtle() }))
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .cursor_text()
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.custom_theme_field = id;
                            cx.notify();
                        }))
                        .child(div().w(px(14.0)).h(px(14.0)).rounded(px(4.0)).bg(rgb(preview)))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(div().text_xs().text_color(rgb(crate::theme_rt::text_dim())).child(lbl))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .child(if f == id { format!("{val}|") } else { val }),
                                ),
                        )
                })),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .child(
                    div().id("ct-apply").px(px(11.0)).py(px(6.0)).rounded(px(8.0)).bg(rgb(accent))
                        .text_xs().font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xFFFFFF)).cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| s.apply_custom_theme(cx)))
                        .child("Aplicar en vivo"),
                )
                .child(
                    div().id("ct-exp").px(px(11.0)).py(px(6.0)).rounded(px(8.0)).bg(rgb(crate::theme_rt::bg_pill()))
                        .text_xs().text_color(rgb(crate::theme_rt::text_primary())).cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| s.export_custom_theme_json(cx)))
                        .child("Exportar JSON"),
                )
                .child(
                    div().id("ct-imp").px(px(11.0)).py(px(6.0)).rounded(px(8.0)).bg(rgb(crate::theme_rt::bg_pill()))
                        .text_xs().text_color(rgb(crate::theme_rt::text_primary())).cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| s.import_custom_theme_json(cx)))
                        .child("Importar JSON"),
                )
                .child(
                    div().id("ct-reset").px(px(11.0)).py(px(6.0)).rounded(px(8.0)).bg(rgb(crate::theme_rt::bg_pill()))
                        .text_xs().text_color(rgb(crate::theme_rt::text_muted())).cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| s.reset_custom_theme(cx)))
                        .child("Restablecer"),
                ),
        )
}
