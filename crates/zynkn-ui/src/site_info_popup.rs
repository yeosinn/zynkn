//! Compact 6-theme-aware TLS padlock & Site Info popup anchored to the left of the omnibox.

use crate::icons;
use crate::settings_view::SettingsSection;
use crate::{ZynknShell, extract_domain};
use gpui::{
    Context, FontWeight, MouseButton, SharedString, WeakEntity, Window, div, prelude::*, px, rgb,
    rgba,
};
use raw_window_handle::HasWindowHandle;
use zynkn_engine::NativeParentHandle;

pub const SITE_INFO_POPUP_WIDTH: f32 = 316.0;

pub fn site_info_popup_height(matches: usize, show_qr: bool, has_perms: bool) -> f32 {
    let mut h = 326.0_f32;
    if show_qr {
        h += 136.0;
    } else if matches > 0 {
        h += (matches.min(2) as f32) * 38.0;
    }
    if has_perms {
        h += 22.0;
    }
    h
}

pub struct SiteInfoPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
    confirm_allow_phish: bool,
}

impl SiteInfoPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
            confirm_allow_phish: false,
        }
    }
}

impl Render for SiteInfoPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.captured_hwnd {
            if let Ok(wh) = window.window_handle() {
                if let Some(handle) = NativeParentHandle::from_raw(wh.as_raw()) {
                    self.captured_hwnd = true;
                    let weak = self.shell.clone();
                    cx.spawn(async move |_, cx| {
                        let _ = weak.update(cx, |s, _| s.register_site_info_popup_hwnd(handle));
                    })
                    .detach();
                }
            }
        }

        let Some(shell_entity) = self.shell.upgrade() else {
            return div().into_any_element();
        };
        let (
            url,
            domain,
            pal,
            accent,
            trackers_blocked,
            cookies_pruned,
            ultra_lite,
            auto_tr,
            perms,
            vault_matches,
            vault_locked,
            show_qr,
        ) = shell_entity.read_with(cx, |s, _| {
            let tab_url = s
                .state
                .active_tab()
                .map(|t| t.url.clone())
                .unwrap_or_default();
            let dom = extract_domain(&tab_url);
            let dom_key = dom.to_ascii_lowercase();
            let (blk, pru) = s.engine.get_site_security_stats(&dom_key);
            let pal = s.effective_palette();
            let accent = s.current_accent_color().hex();
            let ul = s.ultra_lite_domains.contains(&dom_key);
            let tr = s.auto_translate_domains.contains_key(&dom_key);
            let ps: Vec<String> = s
                .seen_permissions
                .iter()
                .filter(|(d, _)| d.eq_ignore_ascii_case(&dom_key))
                .map(|(_, k)| k.clone())
                .collect();
            let locked = s.vault_master_enabled && !s.vault_unlocked;
            let matches: Vec<(u64, String)> = if locked {
                Vec::new()
            } else {
                zynkn_engine::vault::matching_vault_entries(&s.vault_entries, &tab_url)
                    .into_iter()
                    .take(2)
                    .map(|e| (e.id, e.username.clone()))
                    .collect()
            };
            (tab_url, dom, pal, accent, blk, pru, ul, tr, ps, matches, locked, s.site_info_show_qr)
        });

        let lower = url.to_ascii_lowercase();
        let is_internal = lower.starts_with("file://") || lower.starts_with("zynkn://");
        let is_https = lower.starts_with("https://");
        let (status_color, status_title, status_sub, status_icon) = if is_internal {
            (
                accent,
                "Página interna de ZynkN",
                "Local · sin acceso de terceros",
                icons::SHIELD,
            )
        } else if is_https {
            (
                0x34D399,
                "Conexión cifrada (HTTPS / TLS)",
                "Certificado válido verificado por el motor",
                icons::LOCK,
            )
        } else {
            (
                0xFBBF24,
                "Conexión NO cifrada (HTTP)",
                "No introduzcas contraseñas ni tarjetas aquí",
                icons::SHIELD,
            )
        };

        let bg_card = if pal.is_light { 0xFFFFFF } else { pal.bg_panel };
        let bg_sub = if pal.is_light { 0xF1F5F9 } else { 0x101218 };
        let text_main = pal.text_primary;
        let text_muted = pal.text_muted;
        let border = pal.border_strong;

        let dom_ul = domain.clone();
        let dom_tr = domain.clone();
        let dom_allow = domain.clone();
        let sh_close = self.shell.clone();
        let sh_ul = self.shell.clone();
        let sh_tr = self.shell.clone();
        let sh_allow = self.shell.clone();
        let sh_priv = self.shell.clone();
        let confirming = self.confirm_allow_phish;
        let can_site_actions = !is_internal && !domain.is_empty();
        let sh_qr_toggle = self.shell.clone();
        let sh_qr_export = self.shell.clone();
        let qr_url_export = url.clone();
        let sh_autofill = self.shell.clone();

        div()
            .size_full()
            .rounded(px(14.0))
            .bg(rgb(bg_card))
            .border_1()
            .border_color(rgb(border))
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .overflow_hidden()
            // Header
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .min_w_0()
                            .child(
                                div()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .flex_shrink_0()
                                    .rounded(px(8.0))
                                    .bg(rgba((status_color << 8) | 0x22))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icons::icon(status_icon, 14.0, status_color)),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(text_main))
                                            .truncate()
                                            .child(if domain.is_empty() {
                                                "ZynkN".to_string()
                                            } else {
                                                domain.clone()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(status_color))
                                            .truncate()
                                            .child(status_title),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("si-close")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_close.update(cx, |s, cx| {
                                    s.site_info_popup_open = false;
                                    cx.notify();
                                });
                            })
                            .w(px(24.0))
                            .h(px(24.0))
                            .flex_shrink_0()
                            .rounded(px(6.0))
                            .hover(|s| s.bg(rgba(0xFFFFFF12)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(icons::CLOSE_X, 12.0, text_muted)),
                    ),
            )
            // Connection sub-note + stats
            .child(
                div()
                    .p(px(10.0))
                    .rounded(px(10.0))
                    .bg(rgb(bg_sub))
                    .border_1()
                    .border_color(rgb(pal.border_subtle))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(div().text_xs().text_color(rgb(text_muted)).child(status_sub))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .rounded(px(8.0))
                                    .bg(rgb(bg_card))
                                    .p(px(8.0))
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(text_muted))
                                            .child("Rastreadores"),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(if trackers_blocked > 0 {
                                                0x34D399
                                            } else {
                                                text_main
                                            }))
                                            .child(format!("{trackers_blocked} bloq.")),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .rounded(px(8.0))
                                    .bg(rgb(bg_card))
                                    .p(px(8.0))
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(text_muted))
                                            .child("Cookies 3P"),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(if cookies_pruned > 0 {
                                                0x22D3EE
                                            } else {
                                                text_main
                                            }))
                                            .child(format!("{cookies_pruned} podadas")),
                                    ),
                            ),
                    ),
            )
            // Quick per-site toggles
            .when(can_site_actions, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("si-toggle-ul")
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    let d = dom_ul.clone();
                                    let _ = sh_ul.update(cx, |s, cx| {
                                        s.toggle_ultra_lite_domain(&d, cx);
                                    });
                                })
                                .h(px(32.0))
                                .px(px(10.0))
                                .rounded(px(8.0))
                                .bg(rgb(bg_sub))
                                .border_1()
                                .border_color(rgb(if ultra_lite { accent } else { pal.border_subtle }))
                                .flex()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .text_xs()
                                .text_color(rgb(text_main))
                                .child("Ultra-Lite en este sitio")
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if ultra_lite { accent } else { text_muted }))
                                        .child(if ultra_lite { "ON" } else { "OFF" }),
                                ),
                        )
                        .child(
                            div()
                                .id("si-toggle-tr")
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    let d = dom_tr.to_ascii_lowercase();
                                    let _ = sh_tr.update(cx, |s, cx| {
                                        if s.auto_translate_domains.remove(&d).is_none() {
                                            let lang = s.translate_lang.to_string();
                                            s.auto_translate_domains.insert(d, lang);
                                        }
                                        s.session_dirty = true;
                                        cx.notify();
                                    });
                                })
                                .h(px(32.0))
                                .px(px(10.0))
                                .rounded(px(8.0))
                                .bg(rgb(bg_sub))
                                .border_1()
                                .border_color(rgb(if auto_tr { accent } else { pal.border_subtle }))
                                .flex()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .text_xs()
                                .text_color(rgb(text_main))
                                .child("Auto-traducir este dominio")
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if auto_tr { accent } else { text_muted }))
                                        .child(if auto_tr { "ON" } else { "OFF" }),
                                ),
                        )
                        .child(
                            div()
                                .id("si-allow-phish")
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        if !this.confirm_allow_phish {
                                            this.confirm_allow_phish = true;
                                            cx.notify();
                                        } else {
                                            this.confirm_allow_phish = false;
                                            let d = dom_allow.clone();
                                            let _ = sh_allow.update(cx, |s, cx| {
                                                s.engine.allow_phishing_domain(
                                                    &d,
                                                    &crate::resolve_profile_dir(),
                                                );
                                                s.push_toast(
                                                    crate::ToastSeverity::Info,
                                                    "Dominio añadido a lista blanca",
                                                    format!("«{d}» ya no se bloqueará en Anti-Phishing."),
                                                    None,
                                                    Some(std::time::Duration::from_secs(5)),
                                                    cx,
                                                );
                                            });
                                            cx.notify();
                                        }
                                    }),
                                )
                                .h(px(30.0))
                                .px(px(10.0))
                                .rounded(px(8.0))
                                .bg(if confirming {
                                    rgba(0xF59E0B26)
                                } else {
                                    rgb(bg_sub)
                                })
                                .border_1()
                                .border_color(if confirming {
                                    rgb(0xF59E0B)
                                } else {
                                    rgb(pal.border_subtle)
                                })
                                .flex()
                                .items_center()
                                .justify_between()
                                .cursor_pointer()
                                .text_xs()
                                .text_color(rgb(if confirming { 0xFBBF24 } else { text_muted }))
                                .child(if confirming {
                                    "¿Seguro? Clic para permitir en Anti-Phishing"
                                } else {
                                    "Confiar (whitelist Anti-Phishing)"
                                }),
                        ),
                )
            })
            // Safe HTTPS exact-origin vault autofill + Offline QR code row
            .when(can_site_actions, |el| {
                el.child(
                    div()
                        .flex()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("si-toggle-qr")
                                .flex_1()
                                .h(px(28.0))
                                .px(px(8.0))
                                .rounded(px(8.0))
                                .bg(rgb(if show_qr { accent } else { bg_sub }))
                                .border_1()
                                .border_color(rgb(if show_qr { accent } else { pal.border_subtle }))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(if show_qr { 0x0E0F12 } else { text_main }))
                                .cursor_pointer()
                                .on_click(move |_, _, cx| {
                                    let _ = sh_qr_toggle.update(cx, |s, cx| {
                                        s.site_info_show_qr = !s.site_info_show_qr;
                                        cx.notify();
                                    });
                                })
                                .child(if show_qr { "Ocultar QR" } else { "QR offline" }),
                        )
                        .when(show_qr, |row| {
                            row.child(
                                div()
                                    .id("si-save-qr-svg")
                                    .h(px(28.0))
                                    .px(px(8.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(bg_sub))
                                    .border_1()
                                    .border_color(rgb(pal.border_subtle))
                                    .flex()
                                    .items_center()
                                    .text_xs()
                                    .text_color(rgb(text_muted))
                                    .cursor_pointer()
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let u = qr_url_export.clone();
                                        let _ = sh_qr_export.update(cx, |s, cx| {
                                            s.export_qr_svg(&u, cx);
                                        });
                                    })
                                    .child("Guardar SVG"),
                            )
                        }),
                )
            })
            .when(show_qr && can_site_actions, |el| {
                el.child(
                    div()
                        .flex()
                        .justify_center()
                        .child(crate::flagship_views::render_qr_matrix_card(&url, 3.0)),
                )
            })
            .when(!show_qr && is_https && !vault_locked && !vault_matches.is_empty(), |el| {
                el.children(vault_matches.into_iter().map(|(eid, uname)| {
                    let sh_af = sh_autofill.clone();
                    div()
                        .id(SharedString::from(format!("si-af-{eid}")))
                        .h(px(30.0))
                        .px(px(9.0))
                        .rounded(px(8.0))
                        .bg(rgba((0x34D399 << 8) | 0x1E))
                        .border_1()
                        .border_color(rgba((0x34D399 << 8) | 0x77))
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let _ = sh_af.update(cx, |s, cx| {
                                s.autofill_active_tab(eid, cx);
                                s.site_info_popup_open = false;
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(text_main))
                                .truncate()
                                .child(SharedString::from(format!("Rellenar: {uname}"))),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(0x34D399))
                                .child("HTTPS ✓"),
                        )
                }))
            })
            // Permissions seen on this domain
            .when(!perms.is_empty(), |el| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(rgb(text_muted))
                        .truncate()
                        .child(SharedString::from(format!("Permisos: {}", perms.join(", ")))),
                )
            })
            // Bottom action button
            .child(
                div()
                    .id("si-open-priv")
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        let _ = sh_priv.update(cx, |s, cx| {
                            s.site_info_popup_open = false;
                            s.open_settings_section(SettingsSection::Privacy, cx);
                        });
                    })
                    .h(px(34.0))
                    .rounded(px(9.0))
                    .bg(rgba((accent << 8) | 0x24))
                    .border_1()
                    .border_color(rgb(accent))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(text_main))
                    .cursor_pointer()
                    .child(icons::icon(icons::SHIELD, 13.0, accent))
                    .child("Privacidad, Red y Permisos"),
            )
            .into_any_element()
    }
}
