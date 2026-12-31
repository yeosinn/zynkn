//! ZynkN v0.6.0 exclusive differentiators:
//! - Hard RAM Budget (`TrySuspend` / auto-sleep oldest heavy background tabs)
//! - Auto Game Mode (detects fullscreen game/app in another process)
//! - Automatic Audio Ducking (ducks background tab to 20% when another tab starts speaking/playing)
//! - Smart Tab Router (`domain -> Workspace | Incognito | Glance`)
//! - Privacy & Cost X-Ray (`A–F` grade) + per-domain Ultra-Lite Mode

use crate::icons;
use crate::{BG_PANEL, BG_PILL, BORDER_SUBTLE, TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY, ZynknShell, extract_domain};
use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, rgb, rgba};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RouteTarget {
    Workspace(String),
    Incognito,
    Glance,
}

impl RouteTarget {
    pub fn label(&self) -> String {
        match self {
            Self::Workspace(name) => format!("Espacio: {name}"),
            Self::Incognito => "Incógnito (InPrivate)".to_string(),
            Self::Glance => "Glance (vista rápida)".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabRouteRule {
    pub pattern: String,
    pub target: RouteTarget,
}

pub fn load_tab_routes(profile_dir: &Path) -> Vec<TabRouteRule> {
    std::fs::read_to_string(profile_dir.join("tab_routes.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_tab_routes(profile_dir: &Path, rules: &[TabRouteRule]) {
    let _ = std::fs::create_dir_all(profile_dir);
    if let Ok(raw) = serde_json::to_string_pretty(rules) {
        let _ = std::fs::write(profile_dir.join("tab_routes.json"), raw);
    }
}

pub fn match_tab_route<'a>(rules: &'a [TabRouteRule], url: &str) -> Option<&'a TabRouteRule> {
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return None;
    }
    let dom = extract_domain(&lower);
    rules.iter().find(|r| {
        let p = r.pattern.trim().to_ascii_lowercase();
        !p.is_empty() && (dom == p || dom.ends_with(&format!(".{p}")) || lower.contains(&p))
    })
}

/// Lightweight per-domain Ultra-Lite stylesheet/script: pauses CSS animations, stops autoplay,
/// and prefers fast system fonts for instant distraction-free reading.
pub const ULTRA_LITE_JS: &str = r#"(function(){
  if (document.getElementById('__zk_ultralite')) return;
  const s = document.createElement('style');
  s.id = '__zk_ultralite';
  s.textContent = '*,*::before,*::after{animation-duration:0.001ms !important;animation-iteration-count:1 !important;transition-duration:0.001ms !important;scroll-behavior:auto !important;}video[autoplay]{opacity:0.9;}body{font-family:system-ui,-apple-system,Segoe UI,sans-serif !important;}';
  (document.head||document.documentElement).appendChild(s);
  document.querySelectorAll('video').forEach(v=>{try{v.preload='none';}catch(_){}});
})();"#;

/// Computes a transparent Privacy & Resource Cost grade (`A`..`F`) for a tab.
pub fn compute_xray_grade(
    url: &str,
    shield_on: bool,
    block_3pc: bool,
    ultra_lite: bool,
    total_blocked: u64,
    est_ram_mb: f64,
) -> (&'static str, u32) {
    let mut score: i32 = 100;
    let is_http = url.starts_with("http://");
    let is_https = url.starts_with("https://");
    if is_http {
        score -= 28;
    }
    if is_https && !shield_on {
        score -= 22;
    }
    if is_https && !block_3pc {
        score -= 12;
    }
    if est_ram_mb > 220.0 {
        score -= 18;
    } else if est_ram_mb > 140.0 {
        score -= 8;
    }
    if total_blocked > 30 {
        score -= 8;
    }
    if ultra_lite {
        score += 12;
    }
    match score.clamp(0, 100) {
        90..=100 => ("A", 0x34D399),
        78..=89 => ("B", 0x22D3EE),
        64..=77 => ("C", 0xFBBF24),
        48..=63 => ("D", 0xFB923C),
        _ => ("F", 0xF87171),
    }
}

fn card() -> gpui::Div {
    div()
        .w_full()
        .p(px(14.0))
        .rounded(px(13.0))
        .bg(rgb(BG_PANEL))
        .border_1()
        .border_color(rgb(BORDER_SUBTLE))
        .flex()
        .flex_col()
        .gap(px(10.0))
}

/// Renders the exclusive ZynkN v0.6.0 Power Features suite inside `zynkn://sistema`.
pub(crate) fn render_power_controls(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let budget = shell.ram_budget_mb;
    let game_auto = shell.auto_game_mode;
    let game_now = shell.game_mode_active;
    let duck_on = shell.auto_audio_ducking;
    let duck_cnt = shell.ducked_tabs.len();
    let routes = shell.tab_routes.clone();
    let ultra_set = shell.ultra_lite_domains.clone();
    let active_dom = shell
        .state
        .active_tab()
        .map(|t| extract_domain(&t.url).to_lowercase())
        .unwrap_or_default();
    let active_url = shell
        .state
        .active_tab()
        .map(|t| t.url.clone())
        .unwrap_or_default();
    let active_ultra = !active_dom.is_empty() && ultra_set.contains(&active_dom);
    let (grade, grade_col) = compute_xray_grade(
        &active_url,
        shell.shield_enabled,
        shell.network_cfg.block_third_party_cookies,
        active_ultra,
        shell.blocked_requests,
        shell.state.perf.total_process_tree_ram_mb,
    );

    let budget_opts: &[(Option<u64>, &str)] = &[
        (None, "Off"),
        (Some(512), "512 MB"),
        (Some(768), "768 MB"),
        (Some(1024), "1 GB"),
        (Some(1536), "1.5 GB"),
        (Some(2048), "2 GB"),
    ];

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        // 1) Hard RAM Budget + Auto Game Mode + Audio Ducking
        .child(
            card()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child("Control exclusivo: RAM Budget, Modo Juego y Audio Ducking"),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .child("Tope duro de RAM (suspende y duerme pestañas pesadas inactivas automáticamente al superarlo):"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.0))
                                .children(budget_opts.iter().map(|&(val, lbl)| {
                                    let on = budget == val;
                                    div()
                                        .id(("rb-opt", val.unwrap_or(0) as usize))
                                        .px(px(10.0))
                                        .py(px(5.0))
                                        .rounded(px(7.0))
                                        .bg(rgba(if on { (accent << 8) | 0x33 } else { (BG_PILL << 8) | 0xFF }))
                                        .border_1()
                                        .border_color(rgb(if on { accent } else { BORDER_SUBTLE }))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(if on { accent } else { TEXT_PRIMARY }))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.ram_budget_mb = val;
                                            s.session_dirty = true;
                                            cx.notify();
                                        }))
                                        .child(lbl)
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("pwr-game-mode")
                                .px(px(11.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(rgb(if game_auto { 0x34D399 } else { BG_PILL }))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if game_auto { 0x0F172A } else { TEXT_PRIMARY }))
                                .cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.auto_game_mode = !s.auto_game_mode;
                                    s.session_dirty = true;
                                    cx.notify();
                                }))
                                .child(if game_now {
                                    "Auto Game Mode: ACTIVO"
                                } else if game_auto {
                                    "Auto Game Mode: Listo"
                                } else {
                                    "Auto Game Mode: Off"
                                }),
                        )
                        .child(
                            div()
                                .id("pwr-audio-duck")
                                .px(px(11.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(rgb(if duck_on { 0x22D3EE } else { BG_PILL }))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if duck_on { 0x0F172A } else { TEXT_PRIMARY }))
                                .cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.auto_audio_ducking = !s.auto_audio_ducking;
                                    if !s.auto_audio_ducking {
                                        s.restore_all_ducked_tabs();
                                    }
                                    cx.notify();
                                }))
                                .child(if duck_cnt > 0 {
                                    format!("Audio Ducking: {duck_cnt} atenuada(s) al 20%")
                                } else if duck_on {
                                    "Audio Ducking: Activo".to_string()
                                } else {
                                    "Audio Ducking: Off".to_string()
                                }),
                        ),
                ),
        )
        // 2) Privacy & Cost X-Ray (A–F) + Ultra-Lite Mode
        .child(
            card().child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .w(px(36.0))
                                    .h(px(36.0))
                                    .rounded(px(10.0))
                                    .bg(rgba((grade_col << 8) | 0x2A))
                                    .border_1()
                                    .border_color(rgb(grade_col))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(grade_col))
                                    .child(SharedString::from(grade)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Rayos X de Privacidad y Coste"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .child(format!(
                                                "{} · Escudo: {} · Cookies 3P: {}",
                                                if active_dom.is_empty() { "Página local" } else { &active_dom },
                                                if shell.shield_enabled { "ON" } else { "OFF" },
                                                if shell.network_cfg.block_third_party_cookies { "Bloqueadas" } else { "Permitidas" }
                                            )),
                                    ),
                            ),
                    )
                    .when(!active_dom.is_empty(), |el| {
                        let d_toggle = active_dom.clone();
                        el.child(
                            div()
                                .id("pwr-ultra-lite")
                                .px(px(11.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(rgb(if active_ultra { 0x34D399 } else { BG_PILL }))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(if active_ultra { 0x0F172A } else { TEXT_PRIMARY }))
                                .cursor_pointer()
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.toggle_ultra_lite_domain(&d_toggle, cx);
                                }))
                                .child(if active_ultra { "Ultra-Lite: ON" } else { "Activar Ultra-Lite" }),
                        )
                    }),
            ),
        )
        // 3) Smart Tab Router
        .child(
            card()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child("Smart Tab Router (enrutamiento automático por dominio)"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(
                            div().id("rt-pre-tw").px(px(9.0)).py(px(5.0)).rounded(px(7.0)).bg(rgb(BG_PILL)).text_xs().text_color(rgb(TEXT_PRIMARY)).cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| s.add_tab_route("twitch.tv", RouteTarget::Workspace("Streaming".into()), cx)))
                                .child("+ twitch.tv → Streaming"),
                        )
                        .child(
                            div().id("rt-pre-yt").px(px(9.0)).py(px(5.0)).rounded(px(7.0)).bg(rgb(BG_PILL)).text_xs().text_color(rgb(TEXT_PRIMARY)).cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| s.add_tab_route("youtube.com", RouteTarget::Workspace("Streaming".into()), cx)))
                                .child("+ youtube.com → Streaming"),
                        )
                        .child(
                            div().id("rt-pre-gh").px(px(9.0)).py(px(5.0)).rounded(px(7.0)).bg(rgb(BG_PILL)).text_xs().text_color(rgb(TEXT_PRIMARY)).cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| s.add_tab_route("github.com", RouteTarget::Glance, cx)))
                                .child("+ github.com → Glance"),
                        )
                        .child(
                            div().id("rt-pre-bk").px(px(9.0)).py(px(5.0)).rounded(px(7.0)).bg(rgb(BG_PILL)).text_xs().text_color(rgb(TEXT_PRIMARY)).cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| s.add_tab_route("paypal.com", RouteTarget::Incognito, cx)))
                                .child("+ paypal.com → Incógnito"),
                        ),
                )
                .when(routes.is_empty(), |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .child("Sin reglas aún. Pulsa un preset para que cada dominio se abra automáticamente en su espacio, Glance o Incógnito."),
                    )
                })
                .children(routes.into_iter().enumerate().map(|(i, rule)| {
                    div()
                        .w_full()
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(8.0))
                        .bg(rgb(BG_PILL))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_PRIMARY))
                                .child(format!("{}  →  {}", rule.pattern, rule.target.label())),
                        )
                        .child(
                            div()
                                .id(("rt-del", i))
                                .px(px(6.0))
                                .py(px(2.0))
                                .rounded(px(5.0))
                                .cursor_pointer()
                                .hover(|st| st.bg(rgba(0xF8717122)))
                                .on_click(cx.listener(move |s, _, _, cx| s.remove_tab_route(i, cx)))
                                .child(icons::icon(icons::CLOSE_X, 11.0, 0xF87171)),
                        )
                })),
        )
}
