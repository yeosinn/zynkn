//! Full-window native GPUI Settings, Privacy/Security, Extensions, Downloads, Sync & Updates page.
//! Opens instantaneously (0 ms) at 120 FPS while hiding the underlying Chromium child HWND.

use crate::icons;
use crate::popups::{TRANSLATE_LANG_OPTIONS, lang_display_name};
use crate::ZynknShell;
use gpui::{Context, FontWeight, SharedString, div, img, prelude::*, px, rgb, rgba};
use zynkn_core::GroupColor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsSection {
    General,
    Appearance,
    Privacy,
    Passwords,
    Bookmarks,
    History,
    Extensions,
    Downloads,
    Dock,
    Import,
    Sync,
    System,
    Ai,
    Updates,
}

impl SettingsSection {
    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Apariencia",
            Self::Dock => "Panel lateral",
            Self::Privacy => "Privacidad y Red",
            Self::Passwords => "Contraseñas",
            Self::Import => "Importar datos",
            Self::Bookmarks => "Marcadores",
            Self::History => "Historial",
            Self::Extensions => "Extensiones",
            Self::Downloads => "Descargas",
            Self::Sync => "Account Hub",
            Self::System => "Sistema / Eco",
            Self::Ai => "AI Sidecar",
            Self::Updates => "Actualizaciones",
        }
    }

    fn matches_query(self, q: &str) -> bool {
        if q.is_empty() {
            return true;
        }
        let kw = match self {
            Self::General => "general inicio buscador motor aceleracion hardware gpu tutorial onboarding compacto",
            Self::Appearance => "apariencia tema oscuro claro daylight oled nord catppuccin cyber acento json",
            Self::Dock => "panel lateral dock apps flotante ancho izquierda",
            Self::Privacy => "privacidad red escudo adblock phishing cookie 3p forgetful dns doh proxy warp https",
            Self::Passwords => "contrasenas boveda vault dpapi maestra pbkdf2 clave autofill",
            Self::Import => "importar datos chrome edge firefox brave opera comet marcadores csv",
            Self::Bookmarks => "marcadores favoritos carpetas barra",
            Self::History => "historial paginas visitadas borrar buscar",
            Self::Extensions => "extensiones tienda userscript css js plugin",
            Self::Downloads => "descargas archivos carpeta pdf zip",
            Self::Sync => "cuenta account hub sync sincronizar sesion",
            Self::System => "sistema eco ram memoria sparkline diagnostico reporte beta snapshot",
            Self::Ai => "ia ai sidecar ollama gemini openai claude api key",
            Self::Updates => "actualizaciones update version sha256 instalador",
        };
        self.label().to_ascii_lowercase().contains(q) || kw.contains(q)
    }

    const GROUPS: &[(&str, &[Self])] = &[
        ("CUENTA & INICIO", &[Self::Sync, Self::General]),
        ("INTERFAZ", &[Self::Appearance, Self::Dock, Self::Bookmarks]),
        ("SEGURIDAD & RED", &[Self::Privacy, Self::Passwords]),
        ("CONTENIDO & APPS", &[Self::Extensions, Self::Import, Self::Downloads, Self::History]),
        ("SISTEMA", &[Self::System, Self::Ai, Self::Updates]),
    ];

    fn icon_data(self) -> &'static [u8] {
        match self {
            Self::General => icons::SETTINGS,
            Self::Appearance => icons::SPARKLES,
            Self::Dock => icons::SPLIT_VIEW,
            Self::Privacy => icons::SHIELD,
            Self::Passwords => icons::KEY,
            Self::Import => icons::EXTERNAL_LINK,
            Self::Bookmarks => icons::BOOKMARK,
            Self::History => icons::ROTATE_CCW,
            Self::Extensions => icons::PUZZLE,
            Self::Downloads => icons::DOWNLOAD,
            Self::Sync => icons::USER,
            Self::System => icons::GAUGE,
            Self::Ai => icons::SPARKLES,
            Self::Updates => icons::ARROW_UP_CIRCLE,
        }
    }
}

pub(crate) fn render_settings_page(
    shell: &ZynknShell,
    section: SettingsSection,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let pal = shell.effective_palette();
    crate::theme_rt::set_active_palette(pal);
    let app_icon = shell.app_icon_image.clone();
    let q_raw = shell.settings_search.clone();
    let q = q_raw.trim().to_ascii_lowercase();
    let q_focused = shell.active_sys_field == 22;
    let active_downloads = shell
        .downloads
        .iter()
        .filter(|d| d.is_in_progress)
        .count();
    let enabled_exts = shell
        .extensions
        .iter()
        .filter(|e| !shell.disabled_extensions.contains(&e.manifest.id))
        .count();
    let restart_reasons = shell.pending_restart_reasons();
    let needs_restart = shell.needs_engine_restart();

    let sidebar = div()
        .w(px(244.0))
        .flex_shrink_0()
        .h_full()
        .bg(rgb(pal.bg_tab_strip))
        .border_r_1()
        .border_color(rgb(pal.border_subtle))
        .p(px(14.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .pb(px(10.0))
                .border_b_1()
                .border_color(rgb(pal.border_subtle))
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    img(gpui::ImageSource::Image(app_icon))
                        .w(px(28.0))
                        .h(px(28.0))
                        .rounded(px(8.0)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(pal.text_primary))
                                .child("ZynkN"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(pal.text_dim))
                                .child(format!("Ajustes · {}", shell.theme_preset.label())),
                        ),
                ),
        )
        // Instant Settings Search Bar
        .child(
            div()
                .id("settings-search-box")
                .h(px(32.0))
                .px(px(9.0))
                .rounded(px(8.0))
                .bg(rgb(pal.bg_pill))
                .border_1()
                .border_color(rgb(if q_focused { accent } else { pal.border_subtle }))
                .flex()
                .items_center()
                .gap(px(6.0))
                .cursor_text()
                .on_click(cx.listener(|s, _, _, cx| {
                    s.active_sys_field = 22;
                    s.settings_input_focus = true;
                    cx.notify();
                }))
                .child(icons::icon(icons::SEARCH, 12.5, pal.text_dim))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(rgb(if q_raw.is_empty() {
                            pal.text_dim
                        } else {
                            pal.text_primary
                        }))
                        .child(if q_raw.is_empty() {
                            "Buscar ajustes…".to_string()
                        } else if q_focused {
                            format!("{q_raw}|")
                        } else {
                            q_raw.clone()
                        }),
                )
                .when(!q_raw.is_empty(), |el| {
                    el.child(
                        div()
                            .id("settings-search-clear")
                            .cursor_pointer()
                            .on_click(cx.listener(|s, _, _, cx| {
                                cx.stop_propagation();
                                s.settings_search.clear();
                                cx.notify();
                            }))
                            .child(icons::icon(icons::CLOSE_X, 11.0, pal.text_dim)),
                    )
                }),
        )
        .child(
            div()
                .id("settings-nav-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .children(SettingsSection::GROUPS.iter().filter_map(|(grp_title, secs)| {
                    let visible: Vec<SettingsSection> = secs
                        .iter()
                        .copied()
                        .filter(|sec| sec.matches_query(&q))
                        .collect();
                    if visible.is_empty() {
                        return None;
                    }
                    Some(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .px(px(10.0))
                                    .pt(px(2.0))
                                    .pb(px(1.0))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(pal.text_dim))
                                    .child(*grp_title),
                            )
                            .children(visible.into_iter().map(|sec| {
                                let active = sec == section;
                                let badge = match sec {
                                    SettingsSection::Downloads if active_downloads > 0 => {
                                        Some(format!("{active_downloads}"))
                                    }
                                    SettingsSection::Passwords if !shell.vault_entries.is_empty() => {
                                        Some(format!("{}", shell.vault_entries.len()))
                                    }
                                    SettingsSection::Extensions if !shell.extensions.is_empty() => {
                                        Some(format!("{enabled_exts}/{}", shell.extensions.len()))
                                    }
                                    _ => None,
                                };
                                div()
                                    .id(SharedString::from(format!("snav-{}", sec.label())))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.settings_page = Some(sec);
                                        cx.notify();
                                    }))
                                    .h(px(32.0))
                                    .px(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(if active {
                                        rgba((accent << 8) | 0x26)
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .hover(move |s| {
                                        s.bg(rgba(if pal.is_light { 0x0F172A0D } else { 0xFFFFFF0D }))
                                    })
                                    .flex()
                                    .items_center()
                                    .gap(px(9.0))
                                    .cursor_pointer()
                                    .child(icons::icon(
                                        sec.icon_data(),
                                        14.0,
                                        if active { accent } else { pal.text_muted },
                                    ))
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_xs()
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::NORMAL
                                            })
                                            .text_color(rgb(if active {
                                                pal.text_primary
                                            } else {
                                                pal.text_muted
                                            }))
                                            .child(sec.label()),
                                    )
                                    .when_some(badge, |r, b| {
                                        r.child(
                                            div()
                                                .px(px(6.0))
                                                .py(px(1.0))
                                                .rounded_full()
                                                .bg(rgb(pal.bg_pill))
                                                .text_xs()
                                                .text_color(rgb(pal.text_muted))
                                                .child(b),
                                        )
                                    })
                            })),
                    )
                })),
        )
        .child(
            div()
                .id("settings-back-browser")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.settings_page = None;
                    cx.notify();
                }))
                .h(px(34.0))
                .px(px(10.0))
                .rounded(px(9.0))
                .bg(rgb(pal.bg_pill))
                .hover(|s| s.bg(rgb(pal.bg_pill_hover)))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(7.0))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(pal.text_primary))
                .cursor_pointer()
                .child(icons::icon(icons::CHEVRON_LEFT, 13.0, pal.text_primary))
                .child("Volver al navegador"),
        );

    let body = match section {
        SettingsSection::General => render_general(shell, accent, cx).into_any_element(),
        SettingsSection::Appearance => render_appearance(shell, accent, cx).into_any_element(),
        SettingsSection::Dock => render_dock_settings(shell, accent, cx).into_any_element(),
        SettingsSection::Privacy => render_privacy(shell, accent, cx).into_any_element(),
        SettingsSection::Passwords => render_passwords(shell, accent, cx).into_any_element(),
        SettingsSection::Import => render_import(shell, accent, cx).into_any_element(),
        SettingsSection::Bookmarks => crate::system_view::render_bookmarks_manager(shell, accent, cx).into_any_element(),
        SettingsSection::History => crate::flagship_views::render_history_full_view(shell, accent, cx).into_any_element(),
        SettingsSection::Extensions => render_extensions(shell, accent, cx).into_any_element(),
        SettingsSection::Downloads => crate::flagship_views::render_downloads_full_view(shell, accent, cx).into_any_element(),
        SettingsSection::Sync => render_sync(shell, accent, cx).into_any_element(),
        SettingsSection::System => crate::system_view::render_system_dashboard(shell, accent, cx).into_any_element(),
        SettingsSection::Ai => crate::system_view::render_ai_sidecar(shell, accent, cx).into_any_element(),
        SettingsSection::Updates => render_updates(shell, accent, cx).into_any_element(),
    };

    div()
        .size_full()
        .bg(rgb(pal.bg_root))
        .flex()
        .child(sidebar)
        .child(
            div()
                .flex_1()
                .h_full()
                .p(px(26.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(pal.text_primary))
                                .child(section.label()),
                        )
                        .child(
                            div()
                                .id("spage-close-x")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings_page = None;
                                    cx.notify();
                                }))
                                .w(px(30.0))
                                .h(px(30.0))
                                .rounded(px(8.0))
                                .hover(|s| s.bg(rgb(pal.bg_pill_hover)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .child(icons::icon(icons::CLOSE_X, 15.0, pal.text_muted)),
                        ),
                )
                .when(needs_restart, |el| {
                    el.child(
                        div()
                            .max_w(px(760.0))
                            .w_full()
                            .px(px(12.0))
                            .py(px(9.0))
                            .rounded(px(10.0))
                            .bg(rgba(0xF59E0B22))
                            .border_1()
                            .border_color(rgba(0xF59E0B70))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(icons::icon(icons::REFRESH, 13.0, 0xF59E0B))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(pal.text_primary))
                                            .child(format!(
                                                "Cambios pendientes de reinicio: {}",
                                                restart_reasons.join(" · ")
                                            )),
                                    ),
                            )
                            .child(
                                div()
                                    .id("global-restart-banner-btn")
                                    .px(px(11.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(0xF59E0B))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x111318))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|s, _, _, cx| s.request_restart(cx)))
                                    .child("Reiniciar ahora"),
                            ),
                    )
                })
                .child(
                    div()
                        .id(SharedString::from(format!("settings-scroll-{}", section.label())))
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .overflow_y_scroll()
                        .pr(px(10.0))
                        .pb(px(36.0))
                        .child(
                            div()
                                .max_w(px(760.0))
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap(px(12.0))
                                .child(body),
                        ),
                ),
        )
}

fn card() -> gpui::Div {
    div()
        .w_full()
        .rounded(px(13.0))
        .bg(rgb(crate::theme_rt::bg_panel()))
        .border_1()
        .border_color(rgb(crate::theme_rt::border_subtle()))
        .p(px(14.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
}

fn toggle_item(
    id: &'static str,
    title: &'static str,
    desc: &'static str,
    on: bool,
    accent: u32,
    cx: &mut Context<ZynknShell>,
    handler: impl Fn(&mut ZynknShell, &mut Context<ZynknShell>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .on_click(cx.listener(move |this, _, _, cx| {
            handler(this, cx);
        }))
        .p(px(10.0))
        .rounded(px(10.0))
        .overflow_hidden()
        .hover(|s| {
            s.bg(rgba(if crate::theme_rt::is_light() {
                0x0F172A0D
            } else {
                0xFFFFFF08
            }))
        })
        .flex()
        .items_center()
        .justify_between()
        .gap(px(14.0))
        .cursor_pointer()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pr(px(8.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child(title),
                )
                .child(div().text_xs().text_color(rgb(crate::theme_rt::text_dim())).child(desc)),
        )
        .child(
            div()
                .w(px(34.0))
                .h(px(18.0))
                .flex_shrink_0()
                .rounded_full()
                .bg(if on { rgb(accent) } else { rgb(crate::theme_rt::bg_pill_hover()) })
                .p(px(2.0))
                .flex()
                .items_center()
                .when(on, |el| el.justify_end())
                .child(div().w(px(14.0)).h(px(14.0)).rounded_full().bg(rgb(0xFFFFFF))),
        )
}

fn render_general(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            card()
                .child(toggle_item(
                    "sg-hw-accel",
                    "Aceleración por hardware (GPU de WebView2)",
                    "Desactívala si notas parpadeos gráficos o pantallas blancas en webs. La interfaz nativa sigue usando Direct3D 11 (requiere reiniciar).",
                    shell.network_cfg.hardware_acceleration,
                    accent,
                    cx,
                    |s, cx| {
                        s.network_cfg.hardware_acceleration = !s.network_cfg.hardware_acceleration;
                        s.network_cfg.save(&crate::resolve_profile_dir());
                        if s.needs_gpu_restart() {
                            let title = if s.network_cfg.hardware_acceleration {
                                "Aceleración GPU reactivada"
                            } else {
                                "Aceleración GPU desactivada"
                            };
                            s.push_toast(
                                crate::ToastSeverity::Warning,
                                title,
                                "Reinicia ZynkN para aplicar el cambio en WebView2.",
                                Some(crate::ToastAction::RestartNow),
                                Some(std::time::Duration::from_secs(10)),
                                cx,
                            );
                        }
                        cx.notify();
                    },
                ))
                .when(shell.needs_gpu_restart(), |el| {
                    el.child(
                        div()
                            .mx(px(10.0))
                            .px(px(12.0))
                            .py(px(9.0))
                            .rounded(px(10.0))
                            .bg(rgba(0xF59E0B1E))
                            .border_1()
                            .border_color(rgba(0xF59E0B66))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(icons::icon(icons::REFRESH, 13.0, 0xF59E0B))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(crate::theme_rt::text_primary()))
                                            .child("El cambio de aceleración por hardware se aplicará al reiniciar ZynkN."),
                                    ),
                            )
                            .child(
                                div()
                                    .id("sg-hw-restart-btn")
                                    .px(px(11.0))
                                    .py(px(5.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(0xF59E0B))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x111318))
                                    .cursor_pointer()
                                    .hover(|st| st.opacity(0.9))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.request_restart(cx);
                                    }))
                                    .child("Reiniciar ahora"),
                            ),
                    )
                })
                .child(toggle_item(
                    "sg-autosleep",
                    "Auto-sleep de pestañas inactivas",
                    "Cierra procesos de pestañas en segundo plano para liberar RAM real.",
                    shell.auto_sleep_enabled,
                    accent,
                    cx,
                    |s, cx| {
                        s.auto_sleep_enabled = !s.auto_sleep_enabled;
                        cx.notify();
                    },
                ))
                .child(toggle_item(
                    "sg-autosleep-ws",
                    "Suspender otro espacio al cambiar",
                    "Al cambiar de espacio de trabajo, duerme las pestañas del anterior (respeta fijadas y audio).",
                    shell.auto_sleep_other_workspace,
                    accent,
                    cx,
                    |s, cx| {
                        s.auto_sleep_other_workspace = !s.auto_sleep_other_workspace;
                        s.session_dirty = true;
                        cx.notify();
                    },
                ))
                .child(toggle_item(
                    "sg-restore-last",
                    "Al iniciar: volver a la última pestaña",
                    "Reabre automáticamente el espacio y la pestaña exacta donde estabas al cerrar.",
                    shell.network_cfg.restore_last_tab,
                    accent,
                    cx,
                    |s, cx| {
                        s.network_cfg.restore_last_tab = !s.network_cfg.restore_last_tab;
                        s.network_cfg.save(&crate::resolve_profile_dir());
                        cx.notify();
                    },
                ))
                .child(toggle_item(
                    "sg-close-toast",
                    "Mostrar aviso «Deshacer» al cerrar pestaña",
                    "Si está desactivado, siempre puedes reabrir la última con Ctrl+Shift+T.",
                    shell.network_cfg.show_close_tab_toast,
                    accent,
                    cx,
                    |s, cx| {
                        s.network_cfg.show_close_tab_toast = !s.network_cfg.show_close_tab_toast;
                        s.network_cfg.save(&crate::resolve_profile_dir());
                        cx.notify();
                    },
                ))
                .child(
                    div()
                        .px(px(10.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_muted()))
                                .child("Máximo de pestañas vivas en segundo plano"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(6.0))
                                .children([3usize, 5, 8, 12].into_iter().map(|cap| {
                                    let active = shell.max_live_bg_tabs == cap;
                                    div()
                                        .id(SharedString::from(format!("sg-cap-{cap}")))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.max_live_bg_tabs = cap;
                                            s.enforce_live_tab_cap();
                                            cx.notify();
                                        }))
                                        .w(px(34.0))
                                        .h(px(26.0))
                                        .rounded(px(7.0))
                                        .bg(if active { rgb(accent) } else { rgb(crate::theme_rt::bg_pill()) })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if active {
                                            0x0E0F12
                                        } else {
                                            crate::theme_rt::text_primary()
                                        }))
                                        .cursor_pointer()
                                        .child(format!("{cap}"))
                                })),
                        ),
                )
                .child(
                    div()
                        .px(px(10.0))
                        .pt(px(6.0))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_muted()))
                                .child("Motor de búsqueda predeterminado"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.0))
                                .children(zynkn_core::SearchEngine::ALL.iter().copied().map(|eng| {
                                    let active = shell.search_engine == eng;
                                    div()
                                        .id(SharedString::from(format!("sg-se-{}", eng.label())))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.search_engine = eng;
                                            cx.notify();
                                        }))
                                        .h(px(28.0))
                                        .px(px(11.0))
                                        .rounded(px(7.0))
                                        .bg(if active { rgb(accent) } else { rgb(crate::theme_rt::bg_pill()) })
                                        .hover(|s| {
                                            if active {
                                                s.opacity(0.95)
                                            } else {
                                                s.bg(rgb(crate::theme_rt::bg_pill_hover()))
                                            }
                                        })
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(if active { 0x0E0F12 } else { crate::theme_rt::text_primary() }))
                                        .cursor_pointer()
                                        .child(eng.label())
                                })),
                        ),
                ),
        )
        .child(
            card()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child(format!(
                            "Idioma del traductor: {}",
                            lang_display_name(shell.translate_lang)
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .children(TRANSLATE_LANG_OPTIONS.iter().map(|&(code, name)| {
                            let active = shell.translate_lang == code;
                            div()
                                .id(SharedString::from(format!("sg-lang-{code}")))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.translate_lang = code;
                                    cx.notify();
                                }))
                                .h(px(28.0))
                                .px(px(12.0))
                                .rounded(px(8.0))
                                .bg(if active {
                                    rgba((accent << 8) | 0x38)
                                } else {
                                    rgb(crate::theme_rt::bg_pill())
                                })
                                .border_1()
                                .border_color(if active {
                                    rgb(accent)
                                } else {
                                    rgb(crate::theme_rt::border_subtle())
                                })
                                .flex()
                                .items_center()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .child(name)
                        })),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(crate::theme_rt::text_dim()))
                        .child(format!(
                            "Dominios con auto-traducción guardados: {}",
                            shell.auto_translate_domains.len()
                        )),
                ),
        )
}

fn render_appearance(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let cur = shell.current_accent_color();
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            card()
                .gap(px(10.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child("Paquete de tema (UI de ZynkN)"),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(8.0))
                        .children(zynkn_core::ThemePreset::ALL.iter().copied().map(|preset| {
                            let pal = preset.palette();
                            let active = shell.theme_preset == preset;
                            div()
                                .id(SharedString::from(format!("theme-{}", preset.label())))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.theme_preset = preset;
                                    s.custom_theme = None;
                                    s.session_dirty = true;
                                    cx.notify();
                                }))
                                .w(px(176.0))
                                .p(px(10.0))
                                .rounded(px(10.0))
                                .bg(rgb(pal.bg_panel))
                                .border_1()
                                .border_color(if active {
                                    rgb(accent)
                                } else {
                                    rgb(pal.border_strong)
                                })
                                .hover(|s| s.border_color(rgb(accent)))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .cursor_pointer()
                                .child(
                                    div()
                                        .w(px(18.0))
                                        .h(px(18.0))
                                        .rounded(px(5.0))
                                        .bg(rgb(pal.bg_tab_strip))
                                        .border_1()
                                        .border_color(rgb(accent)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::NORMAL
                                        })
                                        .text_color(rgb(pal.text_primary))
                                        .child(preset.label()),
                                )
                        })),
                ),
        )
        .child(
            card().child(toggle_item(
                "sa-compact-mode",
                "Modo compacto (estilo Zen)",
                "Oculta la barra superior para navegar a pantalla completa. Acerca el ratón arriba para desplegarla (Ctrl+Shift+C).",
                shell.compact_mode,
                accent,
                cx,
                |s, cx| {
                    s.compact_mode = !s.compact_mode;
                    s.compact_revealed = false;
                    cx.notify();
                },
            )),
        )
        .child(
            card()
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child("Color de acento del espacio activo"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(10.0))
                        .children(
                            [
                                GroupColor::Rose,
                                GroupColor::Iris,
                                GroupColor::Cyan,
                                GroupColor::Emerald,
                                GroupColor::Amber,
                            ]
                            .into_iter()
                            .map(|c| {
                                let selected = c == cur;
                                div()
                                    .id(SharedString::from(format!("sa-acc-{:x}", c.hex())))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.set_workspace_accent(c, cx);
                                    }))
                                    .w(px(32.0))
                                    .h(px(32.0))
                                    .rounded_full()
                                    .bg(rgb(c.hex()))
                                    .border_2()
                                    .border_color(if selected {
                                        rgb(0xFFFFFF)
                                    } else {
                                        rgba(0x00000000)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .when(selected, |el| {
                                        el.child(icons::icon(icons::CHECK, 15.0, 0x0E0F12))
                                    })
                            }),
                        ),
                ),
        )
        .child(
            card()
                .child(toggle_item(
                    "sa-bm",
                    "Mostrar barra de marcadores",
                    "Barra superior delgada con acceso directo a carpetas y sitios favoritos.",
                    shell.bookmarks_open,
                    accent,
                    cx,
                    |s, cx| {
                        s.bookmarks_open = !s.bookmarks_open;
                        s.last_anim_tick = std::time::Instant::now();
                        cx.notify();
                    },
                ))
                .child(toggle_item(
                    "sa-ram",
                    "Mostrar indicador de RAM en la barra superior",
                    "Muestra MB privados totales y pestañas vivas; clic para abrir el monitor.",
                    shell.show_ram_pill,
                    accent,
                    cx,
                    |s, cx| {
                        s.show_ram_pill = !s.show_ram_pill;
                        cx.notify();
                    },
                ))
                .child(toggle_item(
                    "sa-dock",
                    "Mostrar dock lateral flotante (izquierda)",
                    "Acceso rápido flotante a Instagram, WhatsApp, Twitch y tus sitios fijados.",
                    shell.dock_enabled,
                    accent,
                    cx,
                    |s, cx| {
                        s.dock_enabled = !s.dock_enabled;
                        cx.notify();
                    },
                )),
        )
        .child(crate::system_view::render_custom_theme_card(shell, accent, cx))
}

fn render_privacy(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            card()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(icons::icon(icons::SHIELD, 18.0, 0x34D399))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .child("Escudo ZynkN"),
                                ),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded_full()
                                .bg(rgba(0x34D39926))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x34D399))
                                .child(format!("{} rastreadores bloqueados", shell.blocked_requests)),
                        ),
                )
                .child(toggle_item(
                    "sp-shield",
                    "Bloqueador de anuncios, rastreadores y criptomineros",
                    "Bloquea redes de publicidad, tracking y mineros de criptomonedas.",
                    shell.shield_enabled,
                    accent,
                    cx,
                    |s, cx| {
                        s.shield_enabled = !s.shield_enabled;
                        s.engine.set_shield_enabled(s.shield_enabled);
                        cx.notify();
                    },
                ))
                .child(toggle_item(
                    "sp-phishing-shield",
                    "Escudo Anti-Phishing (independiente del AdBlock)",
                    "Analiza en local suplantación de marcas, homógrafos, trucos «@» y la lista MIT Phishing.Database antes de cargar la página.",
                    shell.network_cfg.phishing_shield_enabled,
                    accent,
                    cx,
                    |s, cx| {
                        let next = !s.network_cfg.phishing_shield_enabled;
                        s.network_cfg.phishing_shield_enabled = next;
                        s.network_cfg.save(&crate::resolve_profile_dir());
                        s.engine.set_phishing_shield_enabled(next);
                        cx.notify();
                    },
                ))
                .child({
                    let db_count = shell.engine.phishing_db_count();
                    let busy = shell.phishing_updating;
                    let status_opt = shell.phishing_status_msg.clone();
                    div()
                        .pl(px(2.0))
                        .pb(px(4.0))
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_muted()))
                                        .child(format!(
                                            "Base local: {} dominios phishing (sin telemetría)",
                                            db_count
                                        )),
                                )
                                .child(
                                    div()
                                        .id("sp-phishing-update")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.update_phishing_database(cx);
                                        }))
                                        .h(px(28.0))
                                        .px(px(10.0))
                                        .rounded(px(7.0))
                                        .bg(rgba((accent << 8) | 0x26))
                                        .border_1()
                                        .border_color(rgb(accent))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .cursor_pointer()
                                        .child(if busy {
                                            "Actualizando…"
                                        } else {
                                            "Actualizar lista MIT"
                                        }),
                                ),
                        )
                        .when_some(status_opt, |el, (msg, ok)| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(if ok { 0x34D399 } else { 0xFB7185 }))
                                    .child(msg),
                            )
                        })
                })
                .child(toggle_item(
                    "sp-https",
                    "Forzar HTTPS automático",
                    "Actualiza http:// a https:// en sitios públicos (respeta localhost y LAN).",
                    shell.https_only_enabled,
                    accent,
                    cx,
                    |s, cx| {
                        s.https_only_enabled = !s.https_only_enabled;
                        s.engine.set_https_only_enabled(s.https_only_enabled);
                        cx.notify();
                    },
                )),
        )
        .child(
            card()
                .gap(px(10.0))
                .child(toggle_item(
                    "sp-block-3pc",
                    "Bloquear cookies de terceros",
                    "Bloquea cookies cross-site, activa particionado y poda respuestas Set-Cookie de terceros.",
                    shell.network_cfg.block_third_party_cookies,
                    accent,
                    cx,
                    |s, cx| {
                        let next = !s.network_cfg.block_third_party_cookies;
                        s.network_cfg.block_third_party_cookies = next;
                        s.network_cfg.save(&crate::resolve_profile_dir());
                        s.engine.set_block_third_party_cookies(next);
                        cx.notify();
                    },
                ))
                .child(toggle_item(
                    "sp-forgetful",
                    "Forgetful Browsing (borrar cookies al cerrar)",
                    "Al salir de ZynkN elimina cookies de cualquier dominio fuera de tu lista blanca.",
                    shell.network_cfg.forgetful_browsing,
                    accent,
                    cx,
                    |s, cx| {
                        let next = !s.network_cfg.forgetful_browsing;
                        s.network_cfg.forgetful_browsing = next;
                        s.network_cfg.save(&crate::resolve_profile_dir());
                        cx.notify();
                    },
                ))
                .child(
                    div()
                        .pl(px(2.0))
                        .pb(px(4.0))
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_dim()))
                                .child("Dominios persistentes al cerrar (separados por comas):"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("sp-forgetful-allowlist-input")
                                        .track_focus(&shell.forgetful_allowlist_focus)
                                        .on_key_down(cx.listener(|this, ev, w, cx| {
                                            this.handle_forgetful_allowlist_key(ev, w, cx);
                                        }))
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|this, _, w, cx| {
                                                w.focus(&this.forgetful_allowlist_focus, cx);
                                            }),
                                        )
                                        .flex_1()
                                        .min_w_0()
                                        .h(px(28.0))
                                        .px(px(9.0))
                                        .rounded(px(7.0))
                                        .bg(rgb(crate::theme_rt::bg_pill()))
                                        .border_1()
                                        .border_color(rgb(crate::theme_rt::border_subtle()))
                                        .flex()
                                        .items_center()
                                        .overflow_hidden()
                                        .text_xs()
                                        .text_color(if shell.forgetful_allowlist_input.is_empty() {
                                            rgb(crate::theme_rt::text_dim())
                                        } else {
                                            rgb(crate::theme_rt::text_primary())
                                        })
                                        .child(if shell.forgetful_allowlist_input.is_empty() {
                                            SharedString::from("github.com, youtube.com, twitch.tv")
                                        } else {
                                            SharedString::from(
                                                shell.forgetful_allowlist_input.clone(),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .id("sp-forgetful-allowlist-save")
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(|this, _, _, cx| {
                                                this.save_forgetful_allowlist(cx);
                                            }),
                                        )
                                        .flex_shrink_0()
                                        .h(px(28.0))
                                        .px(px(10.0))
                                        .rounded(px(7.0))
                                        .bg(rgb(accent))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0x0E0F12))
                                        .cursor_pointer()
                                        .child("Guardar"),
                                ),
                        ),
                )
                .child(
                    div()
                        .pt(px(8.0))
                        .border_t_1()
                        .border_color(rgb(crate::theme_rt::border_subtle()))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child("DNS sobre HTTPS (DoH · aplica al reiniciar)"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(6.0))
                                .children(zynkn_core::DohProvider::ALL.iter().copied().map(|prov| {
                                    let active = shell.network_cfg.doh_provider == prov;
                                    div()
                                        .id(SharedString::from(format!("doh-{}", prov.label())))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.network_cfg.doh_provider = prov;
                                            s.network_cfg.save(&crate::resolve_profile_dir());
                                            cx.notify();
                                        }))
                                        .h(px(28.0))
                                        .px(px(10.0))
                                        .rounded(px(7.0))
                                        .bg(if active {
                                            rgba((accent << 8) | 0x30)
                                        } else {
                                            rgb(crate::theme_rt::bg_pill())
                                        })
                                        .border_1()
                                        .border_color(if active {
                                            rgb(accent)
                                        } else {
                                            rgb(crate::theme_rt::border_subtle())
                                        })
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .cursor_pointer()
                                        .child(prov.label())
                                })),
                        )
                        .child({
                            let pending = shell.needs_doh_restart();
                            let check_url = match shell.boot_doh_provider {
                                zynkn_core::DohProvider::Quad9 => "https://on.quad9.net/",
                                _ => "https://1.1.1.1/help",
                            };
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .pt(px(4.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(if pending { 0xFBBF24 } else { crate::theme_rt::text_dim() }))
                                                .child(if pending {
                                                    format!(
                                                        "Activo ahora: {} → Pendiente: {} (reinicia para aplicar)",
                                                        shell.boot_doh_provider.label(),
                                                        shell.network_cfg.doh_provider.label()
                                                    )
                                                } else {
                                                    format!(
                                                        "Activo en esta sesión: {}",
                                                        shell.boot_doh_provider.label()
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .when(pending, |r| {
                                                    r.child(
                                                        div()
                                                            .id("doh-restart-now")
                                                            .px(px(10.0))
                                                            .py(px(5.0))
                                                            .rounded(px(7.0))
                                                            .bg(rgb(0xF59E0B))
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(rgb(0x111318))
                                                            .cursor_pointer()
                                                            .on_click(cx.listener(|s, _, _, cx| {
                                                                s.request_restart(cx);
                                                            }))
                                                            .child("Reiniciar ahora"),
                                                    )
                                                })
                                                .child(
                                                    div()
                                                        .id("doh-verify-btn")
                                                        .px(px(10.0))
                                                        .py(px(5.0))
                                                        .rounded(px(7.0))
                                                        .bg(rgb(crate::theme_rt::bg_pill()))
                                                        .border_1()
                                                        .border_color(rgb(crate::theme_rt::border_subtle()))
                                                        .text_xs()
                                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(move |s, _, _, cx| {
                                                            s.open_url_in_new_tab(check_url, cx);
                                                        }))
                                                        .child("Comprobar DoH"),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_dim()))
                                        .child("Nota: En modo Automático se usa el DNS de Windows. Una VPN o firewall puede imponerse al DoH del navegador."),
                                )
                        }),
                )
                .child(
                    div()
                        .pt(px(8.0))
                        .border_t_1()
                        .border_color(rgb(crate::theme_rt::border_subtle()))
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child("Proxy SOCKS5 / HTTP personalizado (opcional · aplica al reiniciar)"),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child({
                                    let pf = shell.proxy_focus.clone();
                                    let pv = shell.proxy_input.clone();
                                    div()
                                        .id("sp-proxy-input")
                                        .flex_1()
                                        .track_focus(&pf)
                                        .on_key_down(cx.listener(ZynknShell::handle_proxy_key))
                                        .on_mouse_down(
                                            gpui::MouseButton::Left,
                                            cx.listener(move |s, _, window, cx| {
                                                if let Some(a) = s.state.active_tab {
                                                    s.engine.set_browser_focus(a, false);
                                                }
                                                window.focus(&pf, cx);
                                                cx.notify();
                                            }),
                                        )
                                        .h(px(30.0))
                                        .px(px(10.0))
                                        .rounded(px(8.0))
                                        .bg(rgb(crate::theme_rt::bg_root()))
                                        .border_1()
                                        .border_color(rgb(crate::theme_rt::border_subtle()))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .text_color(rgb(if pv.is_empty() {
                                            crate::theme_rt::text_dim()
                                        } else {
                                            crate::theme_rt::text_primary()
                                        }))
                                        .child(if pv.is_empty() {
                                            "socks5://127.0.0.1:1080  (vacío = directo)".to_string()
                                        } else {
                                            pv
                                        })
                                })
                                .child(
                                    div()
                                        .id("sp-proxy-save")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.network_cfg.proxy_url =
                                                s.proxy_input.trim().to_string();
                                            s.network_cfg.save(&crate::resolve_profile_dir());
                                            cx.notify();
                                        }))
                                        .h(px(30.0))
                                        .px(px(12.0))
                                        .rounded(px(8.0))
                                        .bg(rgba((accent << 8) | 0x33))
                                        .hover(|s| s.bg(rgba((accent << 8) | 0x55)))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .cursor_pointer()
                                        .child("Guardar"),
                                ),
                        ),
                ),
        )
        .child(
            card()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(icons::icon(icons::CLOUD, 16.0, 0xF97316))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .child("Cloudflare WARP (cifrado gratuito sin usar tu VPS)"),
                                ),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded_full()
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .text_xs()
                                .text_color(rgb(match shell.warp_status {
                                    zynkn_engine::WarpStatus::Connected => 0x34D399,
                                    zynkn_engine::WarpStatus::InstalledDisconnected => 0xFBBF24,
                                    zynkn_engine::WarpStatus::NotInstalled => crate::theme_rt::text_muted(),
                                }))
                                .child(shell.warp_status.label()),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(crate::theme_rt::text_muted()))
                        .child("WARP cifra tu conexión frente a tu ISP y Wi-Fi públicos con WireGuard/MASQUE (muy rápido y gratuito). Ten en cuenta que no está pensado para cambiar de país ni saltar geobloqueos."),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("sp-warp-refresh")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.refresh_warp_status(cx);
                                }))
                                .h(px(28.0))
                                .px(px(12.0))
                                .rounded(px(7.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                .flex()
                                .items_center()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .child("Comprobar estado"),
                        )
                        .child(
                            div()
                                .id("sp-warp-get")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.settings_page = None;
                                    s.open_url_in_new_tab("https://1.1.1.1/", cx);
                                }))
                                .h(px(28.0))
                                .px(px(12.0))
                                .rounded(px(7.0))
                                .bg(rgba((accent << 8) | 0x2E))
                                .hover(|s| s.bg(rgba((accent << 8) | 0x4E)))
                                .flex()
                                .items_center()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .child("Abrir 1.1.1.1 (oficial)"),
                        ),
                ),
        )
        .child(crate::system_view::render_privacy_tools_card(shell, accent, cx))
        .child(
            card()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(icons::icon(icons::KEY, 15.0, accent))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child("Llaves USB (FIDO2 / YubiKey / Passkeys)"),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(crate::theme_rt::text_muted()))
                        .child("En Windows, el motor WebView2 soporta de forma nativa Windows Hello, Passkeys y llaves físicas FIDO2/USB."),
                ),
        )
}

fn render_dock_settings(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let df = shell.dock_form_focus.clone();
    let dlabel = shell.dock_new_label.clone();
    let durl = shell.dock_new_url.clone();
    let cur_w = shell.side_panel_width.round() as u32;
    let apps = shell.dock_apps.clone();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            card()
                .gap(px(10.0))
                .child(toggle_item(
                    "sd-dock-enabled",
                    "Mostrar dock lateral flotante",
                    "Acceso rápido auto-ocultable en el borde izquierdo de la ventana.",
                    shell.dock_enabled,
                    accent,
                    cx,
                    |s, cx| {
                        s.dock_enabled = !s.dock_enabled;
                        s.session_dirty = true;
                        cx.notify();
                    },
                ))
                .child(toggle_item(
                    "sd-sleep-close",
                    "Cerrar panel lateral al ocultarlo (ahorrar RAM)",
                    "Libera inmediatamente el proceso WebView2 al pulsar × en un panel lateral (ahorra ~100–300 MB).",
                    shell.side_panel_sleep_on_close,
                    accent,
                    cx,
                    |s, cx| {
                        s.side_panel_sleep_on_close = !s.side_panel_sleep_on_close;
                        s.session_dirty = true;
                        cx.notify();
                    },
                ))
                .child(
                    div()
                        .pt(px(6.0))
                        .border_t_1()
                        .border_color(rgb(crate::theme_rt::border_subtle()))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child(format!("Ancho del panel lateral: {cur_w} px")),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("sd-w-minus")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.adjust_side_panel_width(-60.0, cx);
                                        }))
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(6.0))
                                        .bg(rgb(crate::theme_rt::bg_pill()))
                                        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .cursor_pointer()
                                        .child("− 60"),
                                )
                                .child(
                                    div()
                                        .id("sd-w-reset")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.side_panel_width = 420.0;
                                            s.session_dirty = true;
                                            cx.notify();
                                        }))
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(6.0))
                                        .bg(rgb(crate::theme_rt::bg_pill()))
                                        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_muted()))
                                        .cursor_pointer()
                                        .child("420 px"),
                                )
                                .child(
                                    div()
                                        .id("sd-w-plus")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.adjust_side_panel_width(60.0, cx);
                                        }))
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(6.0))
                                        .bg(rgb(crate::theme_rt::bg_pill()))
                                        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .cursor_pointer()
                                        .child("+ 60"),
                                ),
                        ),
                ),
        )
        .child(
            card()
                .id("dock-add-form")
                .track_focus(&df)
                .on_key_down(cx.listener(ZynknShell::handle_dock_form_key))
                .gap(px(8.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child("Añadir sitio al dock lateral"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("df-label")
                                .w(px(140.0))
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener({
                                        let f = df.clone();
                                        move |s, _, window, cx| {
                                            s.dock_active_field = 0;
                                            window.focus(&f, cx);
                                            cx.notify();
                                        }
                                    }),
                                )
                                .h(px(30.0))
                                .px(px(10.0))
                                .rounded(px(8.0))
                                .bg(rgb(crate::theme_rt::bg_root()))
                                .border_1()
                                .border_color(if shell.dock_active_field == 0 {
                                    rgb(accent)
                                } else {
                                    rgb(crate::theme_rt::border_subtle())
                                })
                                .flex()
                                .items_center()
                                .text_xs()
                                .text_color(rgb(if dlabel.is_empty() {
                                    crate::theme_rt::text_dim()
                                } else {
                                    crate::theme_rt::text_primary()
                                }))
                                .child(if dlabel.is_empty() {
                                    "Nombre (Discord)".to_string()
                                } else {
                                    dlabel
                                }),
                        )
                        .child(
                            div()
                                .id("df-url")
                                .flex_1()
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener({
                                        let f = df.clone();
                                        move |s, _, window, cx| {
                                            s.dock_active_field = 1;
                                            window.focus(&f, cx);
                                            cx.notify();
                                        }
                                    }),
                                )
                                .h(px(30.0))
                                .px(px(10.0))
                                .rounded(px(8.0))
                                .bg(rgb(crate::theme_rt::bg_root()))
                                .border_1()
                                .border_color(if shell.dock_active_field == 1 {
                                    rgb(accent)
                                } else {
                                    rgb(crate::theme_rt::border_subtle())
                                })
                                .flex()
                                .items_center()
                                .text_xs()
                                .text_color(rgb(if durl.is_empty() {
                                    crate::theme_rt::text_dim()
                                } else {
                                    crate::theme_rt::text_primary()
                                }))
                                .child(if durl.is_empty() {
                                    "https://discord.com/app".to_string()
                                } else {
                                    durl
                                }),
                        )
                        .child(
                            div()
                                .id("df-add-btn")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    let l = s.dock_new_label.clone();
                                    let u = s.dock_new_url.clone();
                                    s.add_dock_app_custom(&l, &u, cx);
                                }))
                                .h(px(30.0))
                                .px(px(14.0))
                                .rounded(px(8.0))
                                .bg(rgba((accent << 8) | 0x38))
                                .hover(|s| s.bg(rgba((accent << 8) | 0x55)))
                                .flex()
                                .items_center()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .child("Añadir"),
                        ),
                ),
        )
        .child(
            card()
                .gap(px(6.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child(format!("Apps fijadas ({})", apps.len())),
                )
                .children(apps.into_iter().enumerate().map(|(idx, app)| {
                    div()
                        .w_full()
                        .p(px(9.0))
                        .rounded(px(8.0))
                        .bg(rgb(crate::theme_rt::bg_root()))
                        .border_1()
                        .border_color(rgb(crate::theme_rt::border_subtle()))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .w(px(10.0))
                                        .h(px(10.0))
                                        .rounded_full()
                                        .bg(rgb(app.color)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .child(app.label),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_dim()))
                                        .child(app.url),
                                ),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("sd-rm-{idx}")))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.remove_dock_app(idx, cx);
                                }))
                                .w(px(24.0))
                                .h(px(24.0))
                                .rounded(px(6.0))
                                .hover(|s| s.bg(rgba(0xF8717133)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .child(icons::icon(icons::TRASH, 13.0, 0xF87171)),
                        )
                })),
        )
}

fn render_extensions(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let ext_dir = shell.engine.extensions_dir();
    let pal = shell.effective_palette();
    let theme_slug = shell.theme_slug();
    let active_tab = shell.ext_tab;
    let query = shell.ext_search.trim().to_lowercase();
    let cur_cat = shell.ext_category.clone();
    let catalog = zynkn_engine::extensions::catalog();
    let installed_ids: std::collections::HashSet<String> = shell
        .extensions
        .iter()
        .map(|e| e.manifest.id.clone())
        .collect();
    let ef = shell.ext_input_focus.clone();
    let ef_url = shell.ext_input_focus.clone();

    let tab_btn = |idx: u8, id: &'static str, label: String| {
        let on = active_tab == idx;
        div()
            .id(id)
            .on_click(cx.listener(move |s, _, _, cx| {
                s.ext_tab = idx;
                cx.notify();
            }))
            .h(px(30.0))
            .px(px(14.0))
            .rounded(px(9.0))
            .bg(if on {
                rgb(accent)
            } else {
                rgb(pal.bg_pill)
            })
            .hover(|s| {
                if on {
                    s
                } else {
                    s.bg(rgb(pal.bg_pill_hover))
                }
            })
            .flex()
            .items_center()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(if on {
                if pal.is_light { 0xFFFFFF } else { 0x0B0C12 }
            } else {
                pal.text_primary
            }))
            .cursor_pointer()
            .child(label)
    };

    let filtered_installed: Vec<_> = shell
        .extensions
        .iter()
        .filter(|e| {
            let m = &e.manifest;
            let cat_ok = cur_cat == "Todas" || m.category.eq_ignore_ascii_case(&cur_cat);
            let q_ok = query.is_empty()
                || m.name.to_lowercase().contains(&query)
                || m.description.to_lowercase().contains(&query);
            cat_ok && q_ok
        })
        .cloned()
        .collect();

    let filtered_catalog: Vec<_> = catalog
        .into_iter()
        .filter(|c| {
            let m = &c.manifest;
            let cat_ok = cur_cat == "Todas" || m.category.eq_ignore_ascii_case(&cur_cat);
            let q_ok = query.is_empty()
                || m.name.to_lowercase().contains(&query)
                || m.description.to_lowercase().contains(&query);
            cat_ok && q_ok
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Top header bar: tabs + Open folder / Reload
        .child(
            div()
                .w_full()
                .rounded(px(13.0))
                .bg(rgb(pal.bg_panel))
                .border_1()
                .border_color(rgb(pal.border_subtle))
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .gap(px(6.0))
                                .child(tab_btn(
                                    0,
                                    "ext-tab-inst",
                                    format!("Instaladas ({})", shell.extensions.len()),
                                ))
                                .child(tab_btn(1, "ext-tab-store", "Tienda (20)".to_string()))
                                .child(tab_btn(
                                    2,
                                    "ext-tab-import",
                                    "Importar .user.js".to_string(),
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("sext-open-dir")
                                        .on_click(cx.listener(|s, _, _, _| {
                                            open_path_in_shell(
                                                &s.engine.extensions_dir().to_string_lossy(),
                                            );
                                        }))
                                        .h(px(28.0))
                                        .px(px(10.0))
                                        .rounded(px(8.0))
                                        .bg(rgb(pal.bg_pill))
                                        .hover(|s| s.bg(rgb(pal.bg_pill_hover)))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .text_xs()
                                        .text_color(rgb(pal.text_primary))
                                        .cursor_pointer()
                                        .child(icons::icon(icons::FOLDER_OPEN, 12.5, pal.text_muted))
                                        .child("Carpeta"),
                                )
                                .child(
                                    div()
                                        .id("sext-reload")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.extensions = s.engine.reload_extensions();
                                            s.ext_status_msg =
                                                Some(("Extensiones recargadas.".to_string(), true));
                                            cx.notify();
                                        }))
                                        .h(px(28.0))
                                        .px(px(10.0))
                                        .rounded(px(8.0))
                                        .bg(rgba((accent << 8) | 0x26))
                                        .hover(|s| s.bg(rgba((accent << 8) | 0x42)))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(pal.text_primary))
                                        .cursor_pointer()
                                        .child(icons::icon(icons::REFRESH, 12.5, accent))
                                        .child("Recargar"),
                                )
                                .child(
                                    div()
                                        .id("sext-sync-remote")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.sync_remote_extensions_catalog(cx);
                                        }))
                                        .h(px(28.0))
                                        .px(px(10.0))
                                        .rounded(px(8.0))
                                        .bg(rgb(pal.bg_pill))
                                        .hover(|s| s.bg(rgb(pal.bg_pill_hover)))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .text_xs()
                                        .text_color(rgb(pal.text_primary))
                                        .cursor_pointer()
                                        .child(icons::icon(icons::CLOUD, 12.5, accent))
                                        .child("Sincronizar catálogo"),
                                ),
                        ),
                )
                // Search + category chips (visible on Installed & Store tabs)
                .when(active_tab != 2, |el| {
                    let sv = shell.ext_search.clone();
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("sext-search")
                                    .track_focus(&ef)
                                    .on_key_down(cx.listener(ZynknShell::handle_ext_input_key))
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |s, _, window, cx| {
                                            s.ext_active_field = 0;
                                            if let Some(a) = s.state.active_tab {
                                                s.engine.set_browser_focus(a, false);
                                            }
                                            window.focus(&ef, cx);
                                            cx.notify();
                                        }),
                                    )
                                    .h(px(32.0))
                                    .px(px(10.0))
                                    .rounded(px(9.0))
                                    .bg(rgb(pal.bg_address_bar))
                                    .border_1()
                                    .border_color(rgb(if shell.ext_active_field == 0 {
                                        accent
                                    } else {
                                        pal.border_subtle
                                    }))
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .text_xs()
                                    .text_color(rgb(if sv.is_empty() {
                                        pal.text_dim
                                    } else {
                                        pal.text_primary
                                    }))
                                    .child(icons::icon(icons::SEARCH, 13.0, pal.text_dim))
                                    .child(if sv.is_empty() {
                                        "Buscar extensión por nombre o función…".to_string()
                                    } else {
                                        sv
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(5.0))
                                    .children(zynkn_engine::extensions::CATEGORIES.iter().map(
                                        |cat| {
                                            let c_str = cat.to_string();
                                            let active = cur_cat == *cat;
                                            div()
                                                .id(SharedString::from(format!("ext-cat-{cat}")))
                                                .on_click(cx.listener(move |s, _, _, cx| {
                                                    s.ext_category = c_str.clone();
                                                    cx.notify();
                                                }))
                                                .h(px(24.0))
                                                .px(px(10.0))
                                                .rounded_full()
                                                .bg(if active {
                                                    rgba((accent << 8) | 0x30)
                                                } else {
                                                    rgb(pal.bg_pill)
                                                })
                                                .border_1()
                                                .border_color(if active {
                                                    rgb(accent)
                                                } else {
                                                    rgb(pal.border_subtle)
                                                })
                                                .flex()
                                                .items_center()
                                                .text_xs()
                                                .font_weight(if active {
                                                    FontWeight::SEMIBOLD
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(rgb(if active {
                                                    pal.text_primary
                                                } else {
                                                    pal.text_muted
                                                }))
                                                .cursor_pointer()
                                                .child(*cat)
                                        },
                                    )),
                            ),
                    )
                }),
        )
        // Pending userscript permission review modal/banner
        .when_some(shell.pending_userscript.clone(), |el, (hint, _, meta, is_css)| {
            let matches_str = if meta.matches.is_empty() {
                "*://*/* (todas las webs)".to_string()
            } else {
                meta.matches.join(", ")
            };
            let connect_str = if meta.connect.is_empty() {
                "Ninguno (sin acceso de red)".to_string()
            } else {
                meta.connect.join(", ")
            };
            let title_str = if meta.name.is_empty() { hint } else { meta.name };
            el.child(
                div()
                    .w_full()
                    .p(px(14.0))
                    .rounded(px(12.0))
                    .bg(rgba(0xF59E0B18))
                    .border_1()
                    .border_color(rgb(0xF59E0B))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xFBBF24))
                            .child(format!(
                                "Confirmar permisos: «{title_str}» ({})",
                                if is_css { "Estilo CSS" } else { "Userscript JS" }
                            )),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(crate::theme_rt::text_primary()))
                            .child(format!("@match (dónde se ejecuta): {matches_str}")),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(crate::theme_rt::text_muted()))
                            .child(format!("@connect (salidas de red): {connect_str}")),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("ext-confirm-us")
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.confirm_pending_userscript(cx);
                                    }))
                                    .h(px(30.0))
                                    .px(px(12.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(0xF59E0B))
                                    .flex()
                                    .items_center()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0x0B0C12))
                                    .cursor_pointer()
                                    .child("Confirmar e instalar"),
                            )
                            .child(
                                div()
                                    .id("ext-cancel-us")
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.pending_userscript = None;
                                        s.ext_status_msg = Some(("Instalación cancelada.".to_string(), true));
                                        cx.notify();
                                    }))
                                    .h(px(30.0))
                                    .px(px(12.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(crate::theme_rt::bg_pill()))
                                    .flex()
                                    .items_center()
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .cursor_pointer()
                                    .child("Cancelar"),
                            ),
                    ),
            )
        })
        // Optional toast banner
        .when_some(shell.ext_status_msg.clone(), |el, (msg, ok)| {
            let col = if ok { 0x34D399 } else { 0xF87171 };
            el.child(
                div()
                    .w_full()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(10.0))
                    .bg(rgba((col << 8) | 0x20))
                    .border_1()
                    .border_color(rgba((col << 8) | 0x55))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(col))
                    .child(msg),
            )
        })
        // Chrome / Edge MV3 Extensions (WebView2 AddBrowserExtension: uBlock Origin Lite, 7TV, etc.)
        .child({
            let ce_on = shell.network_cfg.chrome_extensions_enabled;
            let ce_boot = shell.boot_chrome_extensions_enabled;
            let ce_list = shell.chrome_extensions.clone();
            let ce_root = shell.engine.chrome_extensions_dir();
            let ce_status = shell.chrome_ext_status.clone();
            div()
                .w_full()
                .rounded(px(13.0))
                .bg(rgb(pal.bg_panel))
                .border_1()
                .border_color(rgb(pal.border_subtle))
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(9.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(pal.text_primary))
                                        .child("Extensiones de Chrome / Edge (WebView2)"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(pal.text_dim))
                                        .child("Carga uBlock Origin Lite, 7TV (Twitch/Kick) u otras MV2/MV3 desde carpeta desempaquetada, .zip o .crx."),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("ce-toggle-en")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.network_cfg.chrome_extensions_enabled = !s.network_cfg.chrome_extensions_enabled;
                                            s.network_cfg.save(&crate::resolve_profile_dir());
                                            cx.notify();
                                        }))
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(7.0))
                                        .bg(if ce_on { rgba(0x34D39926) } else { rgb(pal.bg_pill) })
                                        .border_1()
                                        .border_color(rgb(if ce_on { 0x34D399 } else { pal.border_subtle }))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if ce_on { 0x34D399 } else { pal.text_muted }))
                                        .cursor_pointer()
                                        .child(if ce_on { "Activas" } else { "Inactivas" }),
                                )
                                .child(
                                    div()
                                        .id("ce-load-folder")
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            let root = s.engine.chrome_extensions_dir();
                                            if let Ok(src) = crate::win_dialogs::pick_folder_native(
                                                "Seleccionar carpeta de extensión de Chrome (con manifest.json)",
                                                None,
                                            ) {
                                                match zynkn_engine::extensions::stage_chrome_extension_folder(
                                                    std::path::Path::new(&src),
                                                    &root,
                                                ) {
                                                    Ok((_name, dest)) => s.engine.add_chrome_extension(&dest),
                                                    Err(err) => {
                                                        s.chrome_ext_status = Some((err.to_string(), false));
                                                    }
                                                }
                                                cx.notify();
                                            }
                                        }))
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(7.0))
                                        .bg(rgb(accent))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if pal.is_light { 0xFFFFFF } else { 0x0B0C12 }))
                                        .cursor_pointer()
                                        .child("Cargar carpeta"),
                                )
                                .child(
                                    div()
                                        .id("ce-load-zip")
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            let root = s.engine.chrome_extensions_dir();
                                            if let Ok(file) = crate::win_dialogs::pick_file_native(
                                                "Seleccionar extensión .zip o .crx",
                                                "Paquetes de extensión (*.zip;*.crx)",
                                                "*.zip;*.crx",
                                            ) {
                                                match zynkn_engine::extensions::stage_chrome_extension_archive(
                                                    std::path::Path::new(&file),
                                                    &root,
                                                ) {
                                                    Ok((_name, dest)) => s.engine.add_chrome_extension(&dest),
                                                    Err(err) => {
                                                        s.chrome_ext_status = Some((err.to_string(), false));
                                                    }
                                                }
                                                cx.notify();
                                            }
                                        }))
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(7.0))
                                        .bg(rgb(pal.bg_pill))
                                        .hover(|s| s.bg(rgb(pal.bg_pill_hover)))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .text_color(rgb(pal.text_primary))
                                        .cursor_pointer()
                                        .child("Cargar .zip / .crx"),
                                )
                                .child(
                                    div()
                                        .id("ce-refresh")
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.engine.refresh_chrome_extensions();
                                            cx.notify();
                                        }))
                                        .h(px(26.0))
                                        .px(px(8.0))
                                        .rounded(px(7.0))
                                        .bg(rgb(pal.bg_pill))
                                        .hover(|s| s.bg(rgb(pal.bg_pill_hover)))
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .child(icons::icon(icons::REFRESH, 12.0, pal.text_muted)),
                                ),
                        ),
                )
                .when(ce_on != ce_boot, |el| {
                    el.child(
                        div()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(rgba(0xF59E0B20))
                            .border_1()
                            .border_color(rgba(0xF59E0B55))
                            .text_xs()
                            .text_color(rgb(0xF59E0B))
                            .child("Reinicia ZynkN para aplicar el cambio en el motor WebView2."),
                    )
                })
                .when_some(ce_status, |el, (msg, ok)| {
                    let c = if ok { 0x34D399 } else { 0xF59E0B };
                    el.child(
                        div()
                            .text_xs()
                            .text_color(rgb(c))
                            .child(msg),
                    )
                })
                .when(ce_list.is_empty(), |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(rgb(pal.text_dim))
                            .child(format!(
                                "No hay extensiones de Chrome cargadas todavía. Directorio local: {}",
                                ce_root.display()
                            )),
                    )
                })
                .children(ce_list.into_iter().map(|ext| {
                    let id_tog = ext.id.clone();
                    let id_del = ext.id.clone();
                    let next_en = !ext.enabled;
                    let opts_url = if !ext.action_page.is_empty() {
                        Some(format!("chrome-extension://{}/{}", ext.id, ext.action_page))
                    } else {
                        None
                    };
                    div()
                        .w_full()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(9.0))
                        .bg(rgb(pal.bg_root))
                        .border_1()
                        .border_color(rgb(pal.border_subtle))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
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
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(pal.text_primary))
                                        .child(format!("{}  v{}", ext.name, ext.version)),
                                )
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .text_color(rgb(pal.text_dim))
                                        .child(format!("ID: {}", ext.id)),
                                ),
                        )
                        .when_some(opts_url, |r, u| {
                            r.child(
                                div()
                                    .id(SharedString::from(format!("ce-open-{}", ext.id)))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.open_url_in_new_tab(&u, cx);
                                    }))
                                    .h(px(24.0))
                                    .px(px(8.0))
                                    .rounded(px(6.0))
                                    .bg(rgba((accent << 8) | 0x26))
                                    .flex()
                                    .items_center()
                                    .text_xs()
                                    .text_color(rgb(accent))
                                    .cursor_pointer()
                                    .child("Opciones"),
                            )
                        })
                        .child(
                            div()
                                .id(SharedString::from(format!("ce-tog-{}", ext.id)))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.engine.set_chrome_extension_enabled(&id_tog, next_en);
                                    cx.notify();
                                }))
                                .h(px(24.0))
                                .px(px(8.0))
                                .rounded(px(6.0))
                                .bg(rgb(pal.bg_pill))
                                .flex()
                                .items_center()
                                .text_xs()
                                .text_color(rgb(if ext.enabled { 0x34D399 } else { pal.text_muted }))
                                .cursor_pointer()
                                .child(if ext.enabled { "ON" } else { "OFF" }),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("ce-del-{}", ext.id)))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.engine.remove_chrome_extension(&id_del);
                                    cx.notify();
                                }))
                                .w(px(24.0))
                                .h(px(24.0))
                                .rounded(px(6.0))
                                .hover(|s| s.bg(rgba(0xFF4E4538)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .child(icons::icon(icons::TRASH, 12.0, pal.text_dim)),
                        )
                }))
        })
        // TAB 0: INSTALLED
        .when(active_tab == 0, |el| {
            el.children(filtered_installed.into_iter().map(|ext| {
                let m = ext.manifest.clone();
                let ext_id = m.id.clone();
                let ext_id_del = m.id.clone();
                let enabled = !shell.disabled_extensions.contains(&ext_id);
                let ext_color = icons::parse_hex_color(&m.accent, accent);
                let ico_svg = icons::ext_icon_data(&m.icon);
                let popup_url = m.popup.as_ref().map(|rel| {
                    let norm = ext.dir.join(rel).to_string_lossy().replace('\\', "/");
                    format!("file:///{norm}?theme={theme_slug}&accent=%23{:06x}", ext_color)
                });
                let name_open = m.name.clone();
                let scope = m.matches.first().cloned().unwrap_or_else(|| "<all_urls>".into());
                div()
                    .w_full()
                    .rounded(px(13.0))
                    .bg(rgb(pal.bg_panel))
                    .border_1()
                    .border_color(rgb(pal.border_subtle))
                    .p(px(12.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(11.0))
                            .child(
                                div()
                                    .w(px(38.0))
                                    .h(px(38.0))
                                    .flex_shrink_0()
                                    .rounded(px(10.0))
                                    .bg(rgba((ext_color << 8) | 0x26))
                                    .border_1()
                                    .border_color(rgba((ext_color << 8) | 0x55))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icons::icon(ico_svg, 17.0, ext_color)),
                            )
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
                                            .flex_wrap()
                                            .gap(px(6.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(pal.text_primary))
                                                    .child(m.name.clone()),
                                            )
                                            .when(m.verified, |d| {
                                                d.child(
                                                    div()
                                                        .px(px(6.0))
                                                        .py(px(1.0))
                                                        .rounded_full()
                                                        .bg(rgba(0x34D39924))
                                                        .text_xs()
                                                        .text_color(rgb(0x34D399))
                                                        .child("Verificada"),
                                                )
                                            })
                                            .when(m.is_userscript, |d| {
                                                d.child(
                                                    div()
                                                        .px(px(6.0))
                                                        .py(px(1.0))
                                                        .rounded_full()
                                                        .bg(rgba(0x22D3EE24))
                                                        .text_xs()
                                                        .text_color(rgb(0x22D3EE))
                                                        .child("Userscript"),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(pal.text_dim))
                                                    .child(format!("v{} · {}", m.version, scope)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(pal.text_muted))
                                            .child(m.description.clone()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .when(popup_url.is_some() && enabled, |d| {
                                let pu = popup_url.unwrap_or_default();
                                d.child(
                                    div()
                                        .id(SharedString::from(format!("sext-open-{}", m.id)))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.open_extension_popup_panel(&name_open, &pu, cx);
                                        }))
                                        .h(px(26.0))
                                        .px(px(9.0))
                                        .rounded(px(7.0))
                                        .bg(rgba((ext_color << 8) | 0x26))
                                        .hover(|s| s.bg(rgba((ext_color << 8) | 0x46)))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .text_color(rgb(pal.text_primary))
                                        .cursor_pointer()
                                        .child("Abrir popup"),
                                )
                            })
                            .child(
                                div()
                                    .id(SharedString::from(format!("sext-del-{}", m.id)))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.uninstall_ext(&ext_id_del, cx);
                                    }))
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(pal.bg_pill))
                                    .hover(|s| s.bg(rgba(0xEF444430)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(icons::icon(icons::TRASH, 12.5, pal.text_muted)),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("sext-t-{}", m.id)))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.toggle_extension(&ext_id, cx);
                                    }))
                                    .w(px(34.0))
                                    .h(px(18.0))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(if enabled {
                                        rgb(ext_color)
                                    } else {
                                        rgb(pal.bg_pill_hover)
                                    })
                                    .p(px(2.0))
                                    .flex()
                                    .items_center()
                                    .when(enabled, |d| d.justify_end())
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .w(px(14.0))
                                            .h(px(14.0))
                                            .rounded_full()
                                            .bg(rgb(0xFFFFFF)),
                                    ),
                            ),
                    )
            }))
        })
        // TAB 1: STORE (20 Extensions!)
        .when(active_tab == 1, |el| {
            el.child(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(2)
                    .gap(px(10.0))
                    .children(filtered_catalog.into_iter().map(|item| {
                        let m = item.manifest;
                        let eid = m.id.clone();
                        let eid_del = m.id.clone();
                        let is_installed = installed_ids.contains(&eid);
                        let ext_color = icons::parse_hex_color(&m.accent, accent);
                        let ico_svg = icons::ext_icon_data(&m.icon);
                        div()
                            .rounded(px(13.0))
                            .bg(rgb(pal.bg_panel))
                            .border_1()
                            .border_color(if is_installed {
                                rgba((ext_color << 8) | 0x55)
                            } else {
                                rgb(pal.border_subtle)
                            })
                            .p(px(13.0))
                            .flex()
                            .flex_col()
                            .justify_between()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .w(px(36.0))
                                            .h(px(36.0))
                                            .flex_shrink_0()
                                            .rounded(px(10.0))
                                            .bg(rgba((ext_color << 8) | 0x26))
                                            .border_1()
                                            .border_color(rgba((ext_color << 8) | 0x52))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(icons::icon(ico_svg, 16.0, ext_color)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(pal.text_primary))
                                                    .truncate()
                                                    .child(m.name),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(pal.text_dim))
                                                    .child(format!(
                                                        "{} · v{} · Verificada",
                                                        m.category, m.version
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .pt(px(2.0))
                                                    .text_xs()
                                                    .text_color(rgb(pal.text_muted))
                                                    .child(m.description),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(pal.text_dim))
                                            .child(if m.popup.is_some() {
                                                "Incluye popup"
                                            } else {
                                                "Inyección ligera"
                                            }),
                                    )
                                    .child(if is_installed {
                                        div()
                                            .id(SharedString::from(format!("store-un-{eid_del}")))
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                s.uninstall_ext(&eid_del, cx);
                                            }))
                                            .h(px(26.0))
                                            .px(px(11.0))
                                            .rounded(px(7.0))
                                            .bg(rgba(0x34D39924))
                                            .hover(|s| s.bg(rgba(0xEF444432)))
                                            .flex()
                                            .items_center()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0x34D399))
                                            .cursor_pointer()
                                            .child("Instalada ✓")
                                    } else {
                                        div()
                                            .id(SharedString::from(format!("store-in-{eid}")))
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                s.install_store_extension(&eid, cx);
                                            }))
                                            .h(px(26.0))
                                            .px(px(12.0))
                                            .rounded(px(7.0))
                                            .bg(rgb(ext_color))
                                            .hover(|s| s.opacity(0.9))
                                            .flex()
                                            .items_center()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0x0B0C12))
                                            .cursor_pointer()
                                            .child("Instalar")
                                    }),
                            )
                    })),
            )
        })
        // TAB 2: IMPORT USERSCRIPTS (.user.js / .user.css)
        .when(active_tab == 2, |el| {
            let uv = shell.ext_import_url.clone();
            el.child(
                div()
                    .w_full()
                    .rounded(px(13.0))
                    .bg(rgb(pal.bg_panel))
                    .border_1()
                    .border_color(rgb(pal.border_subtle))
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(pal.text_primary))
                                    .child("Importar Userscripts (.user.js / .user.css)"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(pal.text_muted))
                                    .child("Compatible con scripts de comunidad (GreasyFork / Stylus) con shim integrado GM_addStyle, GM_getValue y GM_setValue."),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("ext-import-url")
                                    .flex_1()
                                    .track_focus(&ef_url)
                                    .on_key_down(cx.listener(ZynknShell::handle_ext_input_key))
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        cx.listener(move |s, _, window, cx| {
                                            s.ext_active_field = 1;
                                            if let Some(a) = s.state.active_tab {
                                                s.engine.set_browser_focus(a, false);
                                            }
                                            window.focus(&ef_url, cx);
                                            cx.notify();
                                        }),
                                    )
                                    .h(px(34.0))
                                    .px(px(11.0))
                                    .rounded(px(9.0))
                                    .bg(rgb(pal.bg_address_bar))
                                    .border_1()
                                    .border_color(rgb(if shell.ext_active_field == 1 {
                                        accent
                                    } else {
                                        pal.border_subtle
                                    }))
                                    .flex()
                                    .items_center()
                                    .text_xs()
                                    .text_color(rgb(if uv.is_empty() {
                                        pal.text_dim
                                    } else {
                                        pal.text_primary
                                    }))
                                    .child(if uv.is_empty() {
                                        "https://…/script.user.js  o  .user.css".to_string()
                                    } else {
                                        uv
                                    }),
                            )
                            .child(
                                div()
                                    .id("ext-import-url-btn")
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.import_userscript_url(cx);
                                    }))
                                    .h(px(34.0))
                                    .px(px(14.0))
                                    .rounded(px(9.0))
                                    .bg(rgb(accent))
                                    .flex()
                                    .items_center()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(if pal.is_light { 0xFFFFFF } else { 0x0B0C12 }))
                                    .cursor_pointer()
                                    .child("Instalar URL"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("ext-import-file")
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.import_userscript_file_dialog(cx);
                                    }))
                                    .h(px(32.0))
                                    .px(px(14.0))
                                    .rounded(px(9.0))
                                    .bg(rgb(pal.bg_pill))
                                    .hover(|s| s.bg(rgb(pal.bg_pill_hover)))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(pal.text_primary))
                                    .cursor_pointer()
                                    .child(icons::icon(icons::UPLOAD, 13.0, pal.text_muted))
                                    .child("Elegir archivo local (.user.js / .user.css)"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(pal.text_dim))
                                    .child(format!("Carpeta: {}", ext_dir.display())),
                            ),
                    ),
            )
        })
}

fn render_passwords(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    use zynkn_engine::vault::{find_reused_passwords, password_strength};

    let entries = shell.vault_entries.clone();
    let reused_ids = find_reused_passwords(&entries);
    let weak_count = entries
        .iter()
        .filter(|e| password_strength(&e.password).0 <= 1)
        .count();
    let active_field = shell.vault_active_field;
    let site_val = shell.vault_site_input.clone();
    let user_val = shell.vault_user_input.clone();
    let pass_val = shell.vault_pass_input.clone();
    let pass_masked: String = "•".repeat(pass_val.chars().count());
    let focus_handle = shell.vault_form_focus.clone();
    let lock_focus = shell.vault_lock_focus.clone();
    let master_enabled = shell.vault_master_enabled;
    let unlocked = shell.vault_unlocked;
    let master_masked: String = "•".repeat(shell.vault_master_input.chars().count());
    let auto_lock_mins = shell.vault_auto_lock_mins;
    let status = shell.vault_status_msg.clone();

    let vfield = |id: &'static str,
                  idx: usize,
                  label: &'static str,
                  value: String,
                  placeholder: &'static str,
                  fh: gpui::FocusHandle,
                  cx: &mut Context<ZynknShell>| {
        let focused = active_field == idx;
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(div().text_xs().text_color(rgb(crate::theme_rt::text_dim())).child(label))
            .child(
                div()
                    .id(id)
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |s, _, window, cx| {
                            if let Some(active) = s.state.active_tab {
                                s.engine.set_browser_focus(active, false);
                            }
                            s.vault_active_field = idx;
                            window.focus(&fh, cx);
                            cx.notify();
                        }),
                    )
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .bg(rgb(crate::theme_rt::bg_root()))
                    .border_1()
                    .border_color(if focused {
                        rgb(accent)
                    } else {
                        rgb(crate::theme_rt::border_subtle())
                    })
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .text_xs()
                    .text_color(rgb(if value.is_empty() {
                        crate::theme_rt::text_dim()
                    } else {
                        crate::theme_rt::text_primary()
                    }))
                    .cursor_text()
                    .child(if value.is_empty() {
                        placeholder.to_string()
                    } else if focused {
                        format!("{value}|")
                    } else {
                        value
                    }),
            )
    };

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Security audit summary strip
        .child(
            div()
                .flex()
                .gap(px(10.0))
                .child(
                    card().flex_1().child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(rgb(crate::theme_rt::text_muted())).child("Guardadas"))
                            .child(icons::icon(icons::KEY, 14.0, accent)),
                    )
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(crate::theme_rt::text_primary()))
                            .child(format!("{}", entries.len())),
                    ),
                )
                .child(
                    card().flex_1().child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(rgb(crate::theme_rt::text_muted())).child("Débiles"))
                            .child(icons::icon(
                                icons::SHIELD,
                                14.0,
                                if weak_count == 0 { 0x34D399 } else { 0xFBBF24 },
                            )),
                    )
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(if weak_count == 0 { 0x34D399 } else { 0xFBBF24 }))
                            .child(format!("{weak_count}")),
                    ),
                )
                .child(
                    card().flex_1().child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(rgb(crate::theme_rt::text_muted())).child("Reutilizadas"))
                            .child(icons::icon(
                                icons::LOCK,
                                14.0,
                                if reused_ids.is_empty() { 0x34D399 } else { 0xF87171 },
                            )),
                    )
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(if reused_ids.is_empty() { 0x34D399 } else { 0xF87171 }))
                            .child(format!("{}", reused_ids.len())),
                    ),
                ),
        )
        // Add credential form (DPAPI-encrypted on save)
        .child(
            card()
                .id("vault-form-root")
                .track_focus(&focus_handle)
                .on_key_down(cx.listener(ZynknShell::handle_vault_form_key))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .child(icons::icon(icons::LOCK, 15.0, accent))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .child("Bóveda cifrada local (Windows DPAPI)"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("vault-import-csv")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.import_passwords_csv_dialog(cx);
                                        }))
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(7.0))
                                        .bg(rgba((accent << 8) | 0x26))
                                        .hover(|s| s.bg(rgba((accent << 8) | 0x42)))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .cursor_pointer()
                                        .child(icons::icon(icons::EXTERNAL_LINK, 12.0, accent))
                                        .child("Importar CSV"),
                                )
                                .child(
                                    div()
                                        .id("vault-gen-pw")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.vault_generate_password(cx);
                                        }))
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(7.0))
                                        .bg(rgb(crate::theme_rt::bg_pill()))
                                        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .child(icons::icon(icons::SPARKLES, 12.0, accent))
                                .child("Generar clave (20)"),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(vfield(
                            "vf-site",
                            0,
                            "Sitio web",
                            site_val,
                            "github.com",
                            focus_handle.clone(),
                            cx,
                        ))
                        .child(vfield(
                            "vf-user",
                            1,
                            "Usuario / Correo",
                            user_val,
                            "tu@correo.com",
                            focus_handle.clone(),
                            cx,
                        ))
                        .child(vfield(
                            "vf-pass",
                            2,
                            "Contraseña",
                            pass_masked,
                            "••••••••",
                            focus_handle,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(2.0))
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_dim()))
                                .child("Pulsa Tab para cambiar campo y Enter para guardar. Cifrado vinculado a tu usuario de Windows."),
                        )
                        .child(
                            div()
                                .id("vault-save-btn")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.vault_add_entry(cx);
                                }))
                                .h(px(30.0))
                                .px(px(14.0))
                                .rounded(px(8.0))
                                .bg(rgb(accent))
                                .hover(|s| s.opacity(0.92))
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0x0E0F12))
                                .cursor_pointer()
                                .child("Guardar en bóveda"),
                        ),
                )
                .when_some(status, |el, (msg, ok)| {
                    el.child(
                        div()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .bg(rgba(if ok { 0x34D3991A } else { 0xFBBF241A }))
                            .text_xs()
                            .text_color(rgb(if ok { 0x34D399 } else { 0xFBBF24 }))
                            .child(msg),
                    )
                }),
        )
        // Bóveda v2 — Master Password lock card (PBKDF2-HMAC-SHA256 + auto-lock + 20s clipboard wipe)
        .child(
            card().gap(px(8.0)).child(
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
                            .child(if master_enabled {
                                if unlocked {
                                    "Contraseña maestra: ACTIVA (desbloqueada)"
                                } else {
                                    "Contraseña maestra: BÓVEDA BLOQUEADA"
                                }
                            } else {
                                "Contraseña maestra opcional (capa extra sobre DPAPI)"
                            }),
                    )
                    .when(master_enabled && unlocked, |el| {
                        el.child(
                            div()
                                .id("vault-lock-now")
                                .on_click(cx.listener(|s, _, _, cx| s.vault_lock_now(cx)))
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(7.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .flex()
                                .items_center()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .child("Bloquear ahora"),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("vault-master-input")
                            .track_focus(&lock_focus)
                            .on_key_down(cx.listener(|s, e, w, cx| {
                                s.handle_vault_lock_key(e, w, cx);
                            }))
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener({
                                    let lf = lock_focus.clone();
                                    move |s, _, window, cx| {
                                        if let Some(active) = s.state.active_tab {
                                            s.engine.set_browser_focus(active, false);
                                        }
                                        window.focus(&lf, cx);
                                        cx.notify();
                                    }
                                }),
                            )
                            .flex_1()
                            .h(px(32.0))
                            .px(px(10.0))
                            .rounded(px(8.0))
                            .bg(rgb(crate::theme_rt::bg_root()))
                            .border_1()
                            .border_color(rgb(crate::theme_rt::border_subtle()))
                            .flex()
                            .items_center()
                            .text_xs()
                            .text_color(rgb(if master_masked.is_empty() {
                                crate::theme_rt::text_dim()
                            } else {
                                crate::theme_rt::text_primary()
                            }))
                            .child(if master_masked.is_empty() {
                                if master_enabled && !unlocked {
                                    "Escribe tu contraseña maestra y pulsa Enter…".to_string()
                                } else {
                                    "Nueva/actual contraseña maestra (mín. 6 caracteres)…".to_string()
                                }
                            } else {
                                master_masked
                            }),
                    )
                    .child(if !master_enabled {
                        div()
                            .id("vault-enable-master")
                            .on_click(cx.listener(|s, _, _, cx| s.vault_enable_master_lock(cx)))
                            .h(px(32.0))
                            .px(px(12.0))
                            .rounded(px(8.0))
                            .bg(rgb(accent))
                            .flex()
                            .items_center()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0x0B0C12))
                            .cursor_pointer()
                            .child("Activar")
                    } else if !unlocked {
                        div()
                            .id("vault-unlock-master")
                            .on_click(cx.listener(|s, _, _, cx| s.vault_unlock_with_master(cx)))
                            .h(px(32.0))
                            .px(px(12.0))
                            .rounded(px(8.0))
                            .bg(rgb(accent))
                            .flex()
                            .items_center()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0x0B0C12))
                            .cursor_pointer()
                            .child("Desbloquear")
                    } else {
                        div()
                            .id("vault-disable-master")
                            .on_click(cx.listener(|s, _, _, cx| s.vault_disable_master_lock(cx)))
                            .h(px(32.0))
                            .px(px(12.0))
                            .rounded(px(8.0))
                            .bg(rgba(0xF8717126))
                            .border_1()
                            .border_color(rgb(0xF87171))
                            .flex()
                            .items_center()
                            .text_xs()
                            .text_color(rgb(0xF87171))
                            .cursor_pointer()
                            .child("Quitar bloqueo")
                    }),
            )
            .when(master_enabled && unlocked, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().text_xs().text_color(rgb(crate::theme_rt::text_dim())).child("Auto-bloqueo:"))
                        .children([5u64, 15, 30].into_iter().map(|m| {
                            let active = auto_lock_mins == m;
                            div()
                                .id(SharedString::from(format!("vlock-{m}")))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.vault_auto_lock_mins = m;
                                    let _ = zynkn_engine::vault::update_auto_lock_mins(
                                        &crate::resolve_profile_dir(),
                                        m,
                                    );
                                    cx.notify();
                                }))
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(6.0))
                                .bg(if active { rgba((accent << 8) | 0x30) } else { rgb(crate::theme_rt::bg_pill()) })
                                .border_1()
                                .border_color(if active { rgb(accent) } else { rgb(crate::theme_rt::border_subtle()) })
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .child(format!("{m} min"))
                        })),
                )
            }),
        )
        // Saved credentials list
        .when(master_enabled && !unlocked, |el| {
            el.child(
                card().child(
                    div()
                        .py(px(14.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(8.0))
                        .text_xs()
                        .text_color(rgb(0xFBBF24))
                        .child(icons::icon(icons::LOCK, 14.0, 0xFBBF24))
                        .child("Bóveda bloqueada. Introduce tu contraseña maestra arriba para ver o copiar claves."),
                ),
            )
        })
        .when(unlocked && entries.is_empty(), |el| {
            el.child(
                card().child(
                    div()
                        .py(px(12.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(8.0))
                        .text_xs()
                        .text_color(rgb(crate::theme_rt::text_dim()))
                        .child(icons::icon(icons::KEY, 14.0, crate::theme_rt::text_dim()))
                        .child("Tu bóveda está vacía. Añade tu primera credencial arriba."),
                ),
            )
        })
        .children(if unlocked { entries.iter().take(18).collect::<Vec<_>>() } else { Vec::new() }.into_iter().map(|entry| {
            let id = entry.id;
            let revealed = shell.vault_revealed_ids.contains(&id);
            let (score, strength_lbl) = password_strength(&entry.password);
            let is_reused = reused_ids.contains(&id);
            let user_copy = entry.username.clone();
            let pass_copy = entry.password.clone();
            let strength_color = match score {
                0 | 1 => 0xF87171,
                2 => 0xFBBF24,
                _ => 0x34D399,
            };
            card().child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(30.0))
                            .h(px(30.0))
                            .flex_shrink_0()
                            .rounded(px(8.0))
                            .bg(rgba((accent << 8) | 0x22))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(accent))
                            .child(
                                entry
                                    .site
                                    .chars()
                                    .next()
                                    .map(|c| c.to_ascii_uppercase().to_string())
                                    .unwrap_or_else(|| "?".to_string()),
                            ),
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
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(crate::theme_rt::text_primary()))
                                            .child(entry.site.clone()),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(1.0))
                                            .rounded_full()
                                            .bg(rgba((strength_color << 8) | 0x22))
                                            .text_xs()
                                            .text_color(rgb(strength_color))
                                            .child(strength_lbl),
                                    )
                                    .when(is_reused, |r| {
                                        r.child(
                                            div()
                                                .px(px(6.0))
                                                .py(px(1.0))
                                                .rounded_full()
                                                .bg(rgba(0xF8717126))
                                                .text_xs()
                                                .text_color(rgb(0xF87171))
                                                .child("Reutilizada"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_muted()))
                                    .child(format!(
                                        "{}  ·  {}",
                                        entry.username,
                                        if revealed {
                                            entry.password.clone()
                                        } else {
                                            "••••••••••••".to_string()
                                        }
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .id(SharedString::from(format!("ve-rev-{id}")))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.vault_toggle_reveal(id, cx);
                                    }))
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(crate::theme_rt::bg_pill()))
                                    .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(icons::icon(
                                        if revealed { icons::EYE_OFF } else { icons::EYE },
                                        13.0,
                                        crate::theme_rt::text_primary(),
                                    )),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("ve-cu-{id}")))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.vault_copy_text(&user_copy, "Usuario copiado.", cx);
                                    }))
                                    .h(px(28.0))
                                    .px(px(8.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(crate::theme_rt::bg_pill()))
                                    .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                    .flex()
                                    .items_center()
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_muted()))
                                    .cursor_pointer()
                                    .child("Usuario"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("ve-cp-{id}")))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.vault_copy_text(&pass_copy, "Contraseña copiada.", cx);
                                    }))
                                    .h(px(28.0))
                                    .px(px(8.0))
                                    .rounded(px(7.0))
                                    .bg(rgba((accent << 8) | 0x26))
                                    .hover(|s| s.bg(rgba((accent << 8) | 0x42)))
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .cursor_pointer()
                                    .child(icons::icon(icons::COPY, 12.0, accent))
                                    .child("Clave"),
                            )
                            .child(
                                div()
                                    .id(SharedString::from(format!("ve-del-{id}")))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.vault_delete_entry(id, cx);
                                    }))
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .rounded(px(7.0))
                                    .hover(|s| s.bg(rgba(0xFF4E4530)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(icons::icon(icons::TRASH, 13.0, 0xFF8A84)),
                            ),
                    ),
            )
        }))
        .child(
            div()
                .text_xs()
                .text_color(rgb(crate::theme_rt::text_dim()))
                .child("Nota: las contraseñas se cifran en disco con Windows DPAPI (vault.dpapi). El autocompletado directo en formularios web está previsto para la próxima versión."),
        )
}

fn render_sync(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let status = shell.sync_status_msg.clone();
    let signed_in = !shell.sync_token.is_empty();
    let active_field = shell.sync_active_field;
    let url_val = shell.sync_server_url.clone();
    let email_val = shell.sync_email.clone();
    let pass_masked: String = "•".repeat(shell.sync_password_input.chars().count());
    let focus_handle = shell.sync_form_focus.clone();
    let initial = email_val
        .trim()
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "Z".to_string());
    let vault_count = shell.vault_entries.len();
    let blocked_count = shell.blocked_requests;

    let field_box = |id: &'static str,
                     idx: usize,
                     label: &'static str,
                     value: String,
                     placeholder: &'static str,
                     fh: gpui::FocusHandle,
                     cx: &mut Context<ZynknShell>| {
        let focused = active_field == idx;
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(div().text_xs().text_color(rgb(crate::theme_rt::text_dim())).child(label))
            .child(
                div()
                    .id(id)
                    .on_mouse_down(
                        gpui::MouseButton::Left,
                        cx.listener(move |s, _, window, cx| {
                            if let Some(active) = s.state.active_tab {
                                s.engine.set_browser_focus(active, false);
                            }
                            s.sync_active_field = idx;
                            window.focus(&fh, cx);
                            cx.notify();
                        }),
                    )
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .bg(rgb(crate::theme_rt::bg_root()))
                    .border_1()
                    .border_color(if focused {
                        rgb(accent)
                    } else {
                        rgb(crate::theme_rt::border_subtle())
                    })
                    .flex()
                    .items_center()
                    .text_xs()
                    .text_color(rgb(if value.is_empty() {
                        crate::theme_rt::text_dim()
                    } else {
                        crate::theme_rt::text_primary()
                    }))
                    .cursor_text()
                    .child(if value.is_empty() {
                        placeholder.to_string()
                    } else if focused {
                        format!("{value}|")
                    } else {
                        value
                    }),
            )
    };

    let hub_tile = |id: &'static str,
                    ico: &'static [u8],
                    title: &'static str,
                    sub: String,
                    target: SettingsSection,
                    cx: &mut Context<ZynknShell>| {
        card()
            .id(id)
            .flex_1()
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(accent)))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.settings_page = Some(target);
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .child(icons::icon(ico, 15.0, accent))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .child(title),
                            )
                            .child(div().text_xs().text_color(rgb(crate::theme_rt::text_muted())).child(sub)),
                    ),
            )
    };

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Profile Hero Card
        .child(
            card().child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .w(px(44.0))
                            .h(px(44.0))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(rgb(if signed_in { 0x34D399 } else { accent }))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(if signed_in {
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0x0E0F12))
                                    .child(initial)
                                    .into_any_element()
                            } else {
                                icons::icon(icons::USER, 20.0, 0x0E0F12).into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .child(if signed_in {
                                        email_val.clone()
                                    } else {
                                        "Invitado local · ZynkN Account Hub".to_string()
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(if signed_in { 0x34D399 } else { crate::theme_rt::text_muted() }))
                                    .child(if signed_in {
                                        format!("Sesión activa en {} · revisión {}", url_val, shell.sync_revision)
                                    } else {
                                        format!("Inicia sesión o regístrate en {}", url_val)
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("ssync-check")
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.check_sync_server_health(cx);
                                    }))
                                    .h(px(28.0))
                                    .px(px(11.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(crate::theme_rt::bg_pill()))
                                    .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .cursor_pointer()
                                    .child(icons::icon(icons::REFRESH, 12.5, accent))
                                    .child("Probar API"),
                            )
                            .when(signed_in, |el| {
                                el.child(
                                    div()
                                        .id("ssync-logout")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.logout_sync_account(cx);
                                        }))
                                        .h(px(28.0))
                                        .px(px(10.0))
                                        .rounded(px(8.0))
                                        .bg(rgba(0xFF4E4528))
                                        .hover(|s| s.bg(rgba(0xFF4E4544)))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .text_color(rgb(0xFF8A84))
                                        .cursor_pointer()
                                        .child("Cerrar sesión"),
                                )
                            }),
                    ),
            ),
        )
        // Auth / Sync Card
        .child(
            card()
                .id("sync-card-root")
                .track_focus(&focus_handle)
                .on_key_down(cx.listener(ZynknShell::handle_sync_form_key))
                .when(!signed_in, |el| {
                    let fh1 = focus_handle.clone();
                    let fh2 = focus_handle.clone();
                    el.child(field_box(
                        "ssync-email",
                        1,
                        "Correo electrónico",
                        email_val.clone(),
                        "tu@correo.com",
                        fh1,
                        cx,
                    ))
                    .child(field_box(
                        "ssync-pass",
                        2,
                        "Contraseña (mínimo 8 caracteres)",
                        pass_masked,
                        "••••••••",
                        fh2,
                        cx,
                    ))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .pt(px(4.0))
                            .child(
                                div()
                                    .id("ssync-login")
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.login_sync_account(cx);
                                    }))
                                    .h(px(32.0))
                                    .px(px(14.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(accent))
                                    .hover(|s| s.opacity(0.92))
                                    .flex()
                                    .items_center()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x0E0F12))
                                    .cursor_pointer()
                                    .child("Iniciar sesión"),
                            )
                            .child(
                                div()
                                    .id("ssync-register")
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.register_sync_account(cx);
                                    }))
                                    .h(px(32.0))
                                    .px(px(14.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(crate::theme_rt::bg_pill()))
                                    .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                    .border_1()
                                    .border_color(rgb(crate::theme_rt::border_subtle()))
                                    .flex()
                                    .items_center()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .cursor_pointer()
                                    .child("Crear cuenta"),
                            ),
                    )
                })
                .when(signed_in, |el| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .child(icons::icon(icons::CLOUD, 14.0, accent))
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                                    .child("Sincronización en la nube"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(crate::theme_rt::text_muted()))
                                            .child("Sube o restaura pestañas, espacios y marcadores en PostgreSQL 17."),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .id("ssync-push")
                                            .on_click(cx.listener(|s, _, _, cx| {
                                                s.sync_push_now(cx);
                                            }))
                                            .h(px(32.0))
                                            .px(px(14.0))
                                            .rounded(px(8.0))
                                            .bg(rgb(accent))
                                            .hover(|s| s.opacity(0.92))
                                            .flex()
                                            .items_center()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(0x0E0F12))
                                            .cursor_pointer()
                                            .child("Subir copia (Push)"),
                                    )
                                    .child(
                                        div()
                                            .id("ssync-pull")
                                            .on_click(cx.listener(|s, _, _, cx| {
                                                s.sync_pull_now(cx);
                                            }))
                                            .h(px(32.0))
                                            .px(px(14.0))
                                            .rounded(px(8.0))
                                            .bg(rgb(crate::theme_rt::bg_pill()))
                                            .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                            .flex()
                                            .items_center()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(crate::theme_rt::text_primary()))
                                            .cursor_pointer()
                                            .child("Descargar copia (Pull)"),
                                    ),
                            ),
                    )
                })
                .when_some(status, |el, (msg, ok)| {
                    el.child(
                        div()
                            .px(px(10.0))
                            .py(px(7.0))
                            .rounded(px(8.0))
                            .bg(rgba(if ok { 0x34D3991A } else { 0xFBBF241A }))
                            .text_xs()
                            .text_color(rgb(if ok { 0x34D399 } else { 0xFBBF24 }))
                            .child(msg),
                    )
                }),
        )
        // Account Hub quick links grid
        .child(
            div()
                .flex()
                .gap(px(10.0))
                .child(hub_tile(
                    "hub-go-pw",
                    icons::KEY,
                    "Gestor de contraseñas",
                    format!("{vault_count} guardada(s) · DPAPI"),
                    SettingsSection::Passwords,
                    cx,
                ))
                .child(hub_tile(
                    "hub-go-priv",
                    icons::SHIELD,
                    "Escudo y privacidad",
                    format!("{blocked_count} bloqueado(s)"),
                    SettingsSection::Privacy,
                    cx,
                )),
        )
        .child(
            div()
                .flex()
                .gap(px(10.0))
                .child(hub_tile(
                    "hub-go-ext",
                    icons::PUZZLE,
                    "Extensiones v1",
                    format!("{} instalada(s)", shell.extensions.len()),
                    SettingsSection::Extensions,
                    cx,
                ))
                .child(hub_tile(
                    "hub-go-upd",
                    icons::ARROW_UP_CIRCLE,
                    "Actualizaciones",
                    format!("ZynkN v{}", env!("CARGO_PKG_VERSION")),
                    SettingsSection::Updates,
                    cx,
                )),
        )
        .child(
            div()
                .text_xs()
                .text_color(rgb(crate::theme_rt::text_dim()))
                .child("Contraseña protegida con Argon2id en PostgreSQL 17. Pulsa Tab para cambiar de campo y Enter para entrar."),
        )
}

fn render_updates(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let status = shell.update_status_msg.clone();
    let available = shell.available_update.clone();
    let installing = shell.update_downloading;
    let is_store = cfg!(feature = "store-msix");
    card()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(icons::icon(icons::ARROW_UP_CIRCLE, 18.0, accent))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child(format!("ZynkN v{}", env!("CARGO_PKG_VERSION"))),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded_full()
                                .bg(rgba(0x34D39924))
                                .text_xs()
                                .text_color(rgb(0x34D399))
                                .child(if is_store { "Microsoft Store" } else { "Canal estable" }),
                        )
                        .when(!is_store, |el| el.child(
                            div()
                                .id("supd-check")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.check_for_updates(cx);
                                }))
                                .h(px(28.0))
                                .px(px(11.0))
                                .rounded(px(8.0))
                                .bg(rgba((accent << 8) | 0x2E))
                                .hover(|s| s.bg(rgba((accent << 8) | 0x4C)))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .child(icons::icon(icons::REFRESH, 12.5, accent))
                                .child("Buscar actualizaciones"),
                        )),
                ),
        )
        .when(is_store, |el| {
            el.child(
                div()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(rgba(0x34D39916))
                    .border_1()
                    .border_color(rgba(0x34D39944))
                    .text_xs()
                    .text_color(rgb(crate::theme_rt::text_primary()))
                    .child("Esta edición se actualiza y firma automáticamente a través de Microsoft Store."),
            )
        })
        .when_some(available, |el, upd| {
            el.child(
                div()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(rgba((accent << 8) | 0x16))
                    .border_1()
                    .border_color(rgba((accent << 8) | 0x44))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .child(format!("Nueva versión disponible: v{}", upd.version)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_muted()))
                                    .child(upd.notes.clone()),
                            ),
                    )
                    .child(
                        div()
                            .id("supd-install-now")
                            .on_click(cx.listener(move |s, _, window, cx| {
                                if !s.update_downloading {
                                    s.download_and_install_update(window, cx);
                                }
                            }))
                            .flex_shrink_0()
                            .h(px(32.0))
                            .px(px(14.0))
                            .rounded(px(8.0))
                            .bg(rgb(accent))
                            .hover(|s| s.opacity(0.92))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(0x0E0F12))
                            .cursor_pointer()
                            .child(if installing {
                                "Descargando…".to_string()
                            } else {
                                format!("Instalar v{}", upd.version)
                            }),
                    ),
            )
        })
        .when_some(status, |el, (msg, ok)| {
            el.child(
                div()
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(8.0))
                    .bg(rgba(if ok { 0x34D3991A } else { 0xFBBF241A }))
                    .text_xs()
                    .text_color(rgb(if ok { 0x34D399 } else { 0xFBBF24 }))
                    .child(msg),
            )
        })
        .child(
            div()
                .text_xs()
                .text_color(rgb(crate::theme_rt::text_muted()))
                .child("Actualización directa por HTTPS con verificación criptográfica SHA-256 antes de ejecutar el instalador."),
        )
        .child(
            div()
                .pt(px(8.0))
                .border_t_1()
                .border_color(rgb(crate::theme_rt::border_subtle()))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(crate::theme_rt::text_dim()))
                        .child("Registro local de errores y diagnósticos (sin telemetría oculta)"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("supd-open-log")
                                .on_click(cx.listener(|s, _, _, _| {
                                    let p = crate::error_log_path();
                                    if let Some(par) = p.parent() {
                                        let _ = std::fs::create_dir_all(par);
                                    }
                                    if !p.exists() {
                                        let _ = std::fs::write(&p, "ZynkN log limpio.\n");
                                    }
                                    open_path_in_shell(&p.to_string_lossy());
                                    let _ = s;
                                }))
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(7.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                .flex()
                                .items_center()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .child("Ver log"),
                        )
                        .child(
                            div()
                                .id("supd-report-issue")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.settings_page = None;
                                    s.open_url_in_new_tab(
                                        "https://github.com/yeosinn/zynkn/issues/new",
                                        cx,
                                    );
                                }))
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(7.0))
                                .bg(rgba((accent << 8) | 0x28))
                                .hover(|s| s.bg(rgba((accent << 8) | 0x42)))
                                .flex()
                                .items_center()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .child("Reportar fallo"),
                        ),
                ),
        )
}

fn render_import(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let want_bm = shell.import_want_bookmarks;
    let want_hist = shell.import_want_history;
    let busy = shell.import_busy;
    let status = shell.import_status_msg.clone();
    let profiles = shell.detected_browsers.clone();

    let toggle_chip = |id: &'static str,
                       label: &'static str,
                       active: bool,
                       on_click: Box<dyn Fn(&mut ZynknShell, &mut Context<ZynknShell>)>| {
        div()
            .id(id)
            .on_click(cx.listener(move |s, _, _, cx| {
                on_click(s, cx);
            }))
            .h(px(30.0))
            .px(px(12.0))
            .rounded(px(8.0))
            .bg(if active {
                rgba((accent << 8) | 0x26)
            } else {
                rgb(crate::theme_rt::bg_pill())
            })
            .border_1()
            .border_color(if active {
                rgb(accent)
            } else {
                rgb(crate::theme_rt::border_subtle())
            })
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_xs()
            .font_weight(if active {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            })
            .text_color(rgb(if active { crate::theme_rt::text_primary() } else { crate::theme_rt::text_muted() }))
            .cursor_pointer()
            .when(active, |el| el.child(icons::icon(icons::CHECK, 12.0, accent)))
            .child(label)
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .when_some(status, |el, (msg, ok)| {
            let color = if ok { 0x34D399 } else { 0xF87171 };
            el.child(
                div()
                    .w_full()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(rgba((color << 8) | 0x1A))
                    .border_1()
                    .border_color(rgba((color << 8) | 0x55))
                    .text_xs()
                    .text_color(rgb(crate::theme_rt::text_primary()))
                    .child(msg),
            )
        })
        // Selection options + detected browsers
        .child(
            card()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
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
                                        .child("Importar desde tus navegadores"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_muted()))
                                        .child("Lectura segura sin cerrar Chrome, Comet, Edge, Brave, Opera ni Firefox."),
                                ),
                        )
                        .child(
                            div()
                                .id("imp-rescan")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.refresh_detected_browsers(cx);
                                }))
                                .h(px(28.0))
                                .px(px(10.0))
                                .rounded(px(7.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .child(icons::icon(icons::REFRESH, 12.5, crate::theme_rt::text_muted()))
                                .child("Volver a detectar"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(toggle_chip(
                            "imp-opt-bm",
                            "Marcadores y carpetas",
                            want_bm,
                            Box::new(|s, cx| {
                                s.import_want_bookmarks = !s.import_want_bookmarks;
                                cx.notify();
                            }),
                        ))
                        .child(toggle_chip(
                            "imp-opt-hist",
                            "Historial reciente (hasta 500)",
                            want_hist,
                            Box::new(|s, cx| {
                                s.import_want_history = !s.import_want_history;
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .when(profiles.is_empty(), |el| {
                            el.child(
                                div()
                                    .p(px(12.0))
                                    .rounded(px(9.0))
                                    .bg(rgb(crate::theme_rt::bg_root()))
                                    .border_1()
                                    .border_color(rgb(crate::theme_rt::border_subtle()))
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_muted()))
                                    .child("No se han detectado perfiles locales todavía. Pulsa «Volver a detectar» o importa desde un archivo."),
                            )
                        })
                        .children(profiles.into_iter().enumerate().map(|(idx, prof)| {
                            let tags = match (prof.has_bookmarks, prof.has_history) {
                                (true, true) => "Marcadores · Historial",
                                (true, false) => "Marcadores",
                                (false, true) => "Historial",
                                (false, false) => "Vacío",
                            };
                            div()
                                .w_full()
                                .p(px(11.0))
                                .rounded(px(10.0))
                                .bg(rgb(crate::theme_rt::bg_root()))
                                .border_1()
                                .border_color(rgb(crate::theme_rt::border_subtle()))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .min_w_0()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgb(crate::theme_rt::text_primary()))
                                                .child(prof.display_name),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(crate::theme_rt::text_dim()))
                                                .child(tags),
                                        ),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("imp-prof-{idx}")))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.import_from_detected_profile(idx, cx);
                                        }))
                                        .h(px(28.0))
                                        .px(px(12.0))
                                        .rounded(px(7.0))
                                        .bg(if busy {
                                            rgb(crate::theme_rt::bg_pill())
                                        } else {
                                            rgba((accent << 8) | 0x33)
                                        })
                                        .hover(|s| s.bg(rgba((accent << 8) | 0x55)))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .cursor_pointer()
                                        .child(if busy { "Importando…" } else { "Importar" }),
                                )
                        })),
                ),
        )
        // Import from files (bookmarks.html + passwords CSV -> DPAPI vault)
        .child(
            card()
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
                                .child("Importar desde archivo (marcadores HTML o contraseñas CSV)"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_muted()))
                                .child("Compatible con exportaciones oficiales de Chrome, Comet, Firefox, Edge, Brave, Safari y Bitwarden."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(10.0))
                        .child(
                            div()
                                .id("imp-html-btn")
                                .flex_1()
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.import_bookmarks_html_dialog(cx);
                                }))
                                .p(px(12.0))
                                .rounded(px(10.0))
                                .bg(rgb(crate::theme_rt::bg_root()))
                                .border_1()
                                .border_color(rgb(crate::theme_rt::border_subtle()))
                                .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill())))
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .cursor_pointer()
                                .child(icons::icon(icons::BOOKMARK, 18.0, accent))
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
                                                .child("Importar bookmarks.html"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(crate::theme_rt::text_dim()))
                                                .child("Conserva carpetas y omite duplicados"),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("imp-csv-btn")
                                .flex_1()
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.import_passwords_csv_dialog(cx);
                                }))
                                .p(px(12.0))
                                .rounded(px(10.0))
                                .bg(rgb(crate::theme_rt::bg_root()))
                                .border_1()
                                .border_color(rgb(crate::theme_rt::border_subtle()))
                                .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill())))
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .cursor_pointer()
                                .child(icons::icon(icons::KEY, 18.0, 0x34D399))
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
                                                .child("Importar contraseñas CSV"),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(crate::theme_rt::text_dim()))
                                                .child("Se cifran directo en vault.dpapi"),
                                        ),
                                ),
                        ),
                ),
        )
        // Security transparency note
        .child(
            card().child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(9.0))
                    .child(icons::icon(icons::SHIELD, 16.0, 0x22D3EE))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .child("Sobre cookies, sesiones y contraseñas"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_muted()))
                                    .child("Chrome, Comet y Edge protegen sus cookies y bases Login Data con App-Bound Encryption (v20), por lo que ZynkN nunca intenta leerlas ni saltarse esa protección. Para traer tus cuentas, exporta el CSV desde Ajustes → Contraseñas de tu navegador e impórtalo arriba: quedará cifrado localmente con Windows DPAPI. Puedes borrar el archivo CSV temporal después."),
                            ),
                    ),
            ),
        )
}

pub(crate) fn format_download_status(dl: &zynkn_engine::DownloadInfo) -> String {
    if dl.is_canceled {
        return "Cancelada".to_string();
    }
    let rx_mb = dl.received_bytes as f64 / (1024.0 * 1024.0);
    if dl.is_complete {
        return format!("Completada · {rx_mb:.1} MB");
    }
    let speed_mb = dl.speed_bps as f64 / (1024.0 * 1024.0);
    if dl.total_bytes > 0 {
        let tot_mb = dl.total_bytes as f64 / (1024.0 * 1024.0);
        format!("{rx_mb:.1} / {tot_mb:.1} MB · {speed_mb:.1} MB/s")
    } else {
        format!("{rx_mb:.1} MB · {speed_mb:.1} MB/s")
    }
}

pub(crate) fn default_downloads_dir_str() -> String {
    std::env::var("USERPROFILE")
        .map(|p| format!("{p}\\Downloads"))
        .unwrap_or_else(|_| "Downloads".to_string())
}

pub(crate) fn open_path_in_shell(path: &str) {
    #[cfg(target_os = "windows")]
    {
        let trimmed = path.trim();
        let lower = trimmed.to_ascii_lowercase();
        if trimmed.is_empty()
            || lower.contains("://")
            || lower.starts_with("javascript:")
            || lower.starts_with("vbscript:")
        {
            return;
        }
        let p = std::path::Path::new(trimmed);
        if !p.exists() {
            return;
        }
        if p.is_file() {
            let _ = std::process::Command::new("explorer")
                .arg(format!("/select,{trimmed}"))
                .spawn();
        } else {
            let _ = std::process::Command::new("explorer").arg(trimmed).spawn();
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
    }
}
