//! Full-window native GPUI Settings, Privacy/Security, Extensions, Downloads, Sync & Updates page.
//! Opens instantaneously (0 ms) at 120 FPS while hiding the underlying Chromium child HWND.

use crate::icons;
use crate::popups::{TRANSLATE_LANG_OPTIONS, lang_display_name};
use crate::{
    BG_PANEL, BG_PILL, BG_PILL_HOVER, BG_ROOT, BORDER_SUBTLE, TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY,
    ZynknShell,
};
use gpui::{Context, FontWeight, SharedString, div, img, prelude::*, px, rgb, rgba};
use zynkn_core::GroupColor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsSection {
    General,
    Appearance,
    Privacy,
    Extensions,
    Downloads,
    Sync,
    Updates,
}

impl SettingsSection {
    const ALL: &[Self] = &[
        Self::General,
        Self::Appearance,
        Self::Privacy,
        Self::Extensions,
        Self::Downloads,
        Self::Sync,
        Self::Updates,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Apariencia",
            Self::Privacy => "Privacidad y Seguridad",
            Self::Extensions => "Extensiones",
            Self::Downloads => "Descargas",
            Self::Sync => "Cuenta y Sync",
            Self::Updates => "Actualizaciones",
        }
    }

    fn icon_data(self) -> &'static [u8] {
        match self {
            Self::General => icons::SETTINGS,
            Self::Appearance => icons::SPARKLES,
            Self::Privacy => icons::SHIELD,
            Self::Extensions => icons::PUZZLE,
            Self::Downloads => icons::DOWNLOAD,
            Self::Sync => icons::CLOUD,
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
    let app_icon = shell.app_icon_image.clone();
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

    let sidebar = div()
        .w(px(236.0))
        .flex_shrink_0()
        .h_full()
        .bg(rgb(0x111216))
        .border_r_1()
        .border_color(rgb(BORDER_SUBTLE))
        .p(px(14.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .pb(px(12.0))
                .mb(px(6.0))
                .border_b_1()
                .border_color(rgb(BORDER_SUBTLE))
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
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT_PRIMARY))
                                .child("ZynkN"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_DIM))
                                .child("Panel de control"),
                        ),
                ),
        )
        .children(SettingsSection::ALL.iter().copied().map(|sec| {
            let active = sec == section;
            let badge = match sec {
                SettingsSection::Downloads if active_downloads > 0 => {
                    Some(format!("{active_downloads}"))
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
                .h(px(34.0))
                .px(px(10.0))
                .rounded(px(9.0))
                .bg(if active {
                    rgba((accent << 8) | 0x26)
                } else {
                    rgba(0x00000000)
                })
                .hover(|s| s.bg(rgba(0xFFFFFF0D)))
                .flex()
                .items_center()
                .gap(px(9.0))
                .cursor_pointer()
                .child(icons::icon(
                    sec.icon_data(),
                    14.5,
                    if active { accent } else { TEXT_MUTED },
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
                        .text_color(rgb(if active { TEXT_PRIMARY } else { TEXT_MUTED }))
                        .child(sec.label()),
                )
                .when_some(badge, |r, b| {
                    r.child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded_full()
                            .bg(rgb(BG_PILL))
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(b),
                    )
                })
        }))
        .child(div().flex_1())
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
                .bg(rgb(BG_PILL))
                .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(7.0))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(TEXT_PRIMARY))
                .cursor_pointer()
                .child(icons::icon(icons::CHEVRON_LEFT, 13.0, TEXT_PRIMARY))
                .child("Volver al navegador"),
        );

    let body = match section {
        SettingsSection::General => render_general(shell, accent, cx).into_any_element(),
        SettingsSection::Appearance => render_appearance(shell, accent, cx).into_any_element(),
        SettingsSection::Privacy => render_privacy(shell, accent, cx).into_any_element(),
        SettingsSection::Extensions => render_extensions(shell, accent, cx).into_any_element(),
        SettingsSection::Downloads => render_downloads(shell, accent, cx).into_any_element(),
        SettingsSection::Sync => render_sync(shell, accent, cx).into_any_element(),
        SettingsSection::Updates => render_updates(shell, accent, cx).into_any_element(),
    };

    div()
        .size_full()
        .bg(rgb(BG_ROOT))
        .flex()
        .child(sidebar)
        .child(
            div()
                .flex_1()
                .h_full()
                .p(px(28.0))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xl()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT_PRIMARY))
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
                                .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .child(icons::icon(icons::CLOSE_X, 15.0, TEXT_MUTED)),
                        ),
                )
                .child(
                    div()
                        .max_w(px(760.0))
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .child(body),
                ),
        )
}

fn card() -> gpui::Div {
    div()
        .w_full()
        .rounded(px(13.0))
        .bg(rgb(BG_PANEL))
        .border_1()
        .border_color(rgb(BORDER_SUBTLE))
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
        .hover(|s| s.bg(rgba(0xFFFFFF08)))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .cursor_pointer()
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child(title),
                )
                .child(div().text_xs().text_color(rgb(TEXT_DIM)).child(desc)),
        )
        .child(
            div()
                .w(px(34.0))
                .h(px(18.0))
                .flex_shrink_0()
                .rounded_full()
                .bg(if on { rgb(accent) } else { rgb(BG_PILL_HOVER) })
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
                .child(
                    div()
                        .px(px(10.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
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
                                        .bg(if active { rgb(accent) } else { rgb(BG_PILL) })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if active {
                                            0x0E0F12
                                        } else {
                                            TEXT_PRIMARY
                                        }))
                                        .cursor_pointer()
                                        .child(format!("{cap}"))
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
                        .text_color(rgb(TEXT_PRIMARY))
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
                                    rgb(BG_PILL)
                                })
                                .border_1()
                                .border_color(if active {
                                    rgb(accent)
                                } else {
                                    rgb(BORDER_SUBTLE)
                                })
                                .flex()
                                .items_center()
                                .text_xs()
                                .text_color(rgb(TEXT_PRIMARY))
                                .cursor_pointer()
                                .child(name)
                        })),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_DIM))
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
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(TEXT_PRIMARY))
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
                                        .text_color(rgb(TEXT_PRIMARY))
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
                    "Bloquear anuncios y rastreadores conocidos",
                    "Cancela peticiones a redes de tracking y publicidad antes de conectar.",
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
                                .text_color(rgb(TEXT_PRIMARY))
                                .child("Llaves USB (FIDO2 / YubiKey / Passkeys) y Sandbox"),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(rgb(TEXT_MUTED))
                        .child("WebAuthn y los diálogos nativos de llaves USB / Windows Hello requieren migrar de Alloy a RuntimeStyle::CHROME para soporte completo. El sandbox de Chromium se activará en las builds de producción junto con el empaquetado del helper binario."),
                ),
        )
}

fn render_extensions(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let ext_dir = shell.engine.extensions_dir();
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
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .child("Extensiones ZynkN (Manifest v1)"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(TEXT_DIM))
                                        .child(format!("Carpeta: {}", ext_dir.display())),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("sext-open-dir")
                                        .on_click(cx.listener(|s, _, _, _| {
                                            open_path_in_shell(&s.engine.extensions_dir().to_string_lossy());
                                        }))
                                        .h(px(28.0))
                                        .px(px(10.0))
                                        .rounded(px(7.0))
                                        .bg(rgb(BG_PILL))
                                        .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .text_xs()
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .child(icons::icon(icons::FOLDER_OPEN, 12.5, TEXT_MUTED))
                                        .child("Abrir carpeta"),
                                )
                                .child(
                                    div()
                                        .id("sext-reload")
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.extensions = s.engine.reload_extensions();
                                            cx.notify();
                                        }))
                                        .h(px(28.0))
                                        .px(px(10.0))
                                        .rounded(px(7.0))
                                        .bg(rgba((accent << 8) | 0x30))
                                        .hover(|s| s.bg(rgba((accent << 8) | 0x50)))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .child(icons::icon(icons::REFRESH, 12.5, accent))
                                        .child("Recargar"),
                                ),
                        ),
                ),
        )
        .children(shell.extensions.iter().map(|ext| {
            let ext_id = ext.manifest.id.clone();
            let enabled = !shell.disabled_extensions.contains(&ext_id);
            let m = &ext.manifest;
            card().child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .w(px(34.0))
                                    .h(px(34.0))
                                    .rounded(px(9.0))
                                    .bg(rgba((accent << 8) | 0x26))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icons::icon(icons::PUZZLE, 16.0, accent)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(7.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .child(m.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(TEXT_DIM))
                                                    .child(format!("v{} · {}", m.version, m.author)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .child(m.description.clone()),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("sext-t-{}", m.id)))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if s.disabled_extensions.contains(&ext_id) {
                                    s.disabled_extensions.remove(&ext_id);
                                } else {
                                    s.disabled_extensions.insert(ext_id.clone());
                                }
                                s.engine
                                    .set_disabled_extensions(s.disabled_extensions.clone());
                                cx.notify();
                            }))
                            .w(px(34.0))
                            .h(px(18.0))
                            .flex_shrink_0()
                            .rounded_full()
                            .bg(if enabled {
                                rgb(accent)
                            } else {
                                rgb(BG_PILL_HOVER)
                            })
                            .p(px(2.0))
                            .flex()
                            .items_center()
                            .when(enabled, |el| el.justify_end())
                            .cursor_pointer()
                            .child(div().w(px(14.0)).h(px(14.0)).rounded_full().bg(rgb(0xFFFFFF))),
                    ),
            )
        }))
        .child(
            card().child(
                div()
                    .text_xs()
                    .text_color(rgb(TEXT_DIM))
                    .child("Para crear o colaborar con una extensión: añade una carpeta con manifest.json (id, name, version, author, description, matches, css, js) en la carpeta de extensiones y pulsa Recargar. Las extensiones se ejecutan solo en orígenes http(s) coincidentes, nunca en file:// ni ajustes."),
            ),
        )
}

fn render_downloads(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let dl_dir = default_downloads_dir_str();
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            card().child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!("Carpeta por defecto: {dl_dir}")),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("sdl-open-dir")
                                    .on_click(cx.listener(move |_, _, _, _| {
                                        open_path_in_shell(&dl_dir);
                                    }))
                                    .h(px(28.0))
                                    .px(px(10.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(BG_PILL))
                                    .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .child(icons::icon(icons::FOLDER_OPEN, 12.5, TEXT_MUTED))
                                    .child("Abrir carpeta"),
                            )
                            .child(
                                div()
                                    .id("sdl-clear")
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.downloads.retain(|d| d.is_in_progress);
                                        cx.notify();
                                    }))
                                    .h(px(28.0))
                                    .px(px(10.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(BG_PILL))
                                    .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                    .flex()
                                    .items_center()
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .cursor_pointer()
                                    .child("Limpiar completadas"),
                            ),
                    ),
            ),
        )
        .when(shell.downloads.is_empty(), |el| {
            el.child(
                card().child(
                    div()
                        .py(px(18.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(8.0))
                        .text_xs()
                        .text_color(rgb(TEXT_DIM))
                        .child(icons::icon(icons::DOWNLOAD, 15.0, TEXT_DIM))
                        .child("Todavía no hay descargas en esta sesión."),
                ),
            )
        })
        .children(shell.downloads.iter().rev().take(12).map(|dl| {
            let id = dl.id;
            let pct = if dl.total_bytes > 0 {
                (dl.received_bytes as f32 / dl.total_bytes as f32).clamp(0.0, 1.0)
            } else if dl.is_complete {
                1.0
            } else {
                0.0
            };
            let full_path = dl.full_path.clone();
            let folder = std::path::Path::new(&dl.full_path)
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            card().child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(dl.file_name.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .when(dl.is_in_progress, |r| {
                                        r.child(
                                            div()
                                                .id(SharedString::from(format!("sdl-c-{id}")))
                                                .on_click(cx.listener(move |s, _, _, _| {
                                                    s.engine.cancel_download(id);
                                                }))
                                                .px(px(8.0))
                                                .py(px(3.0))
                                                .rounded(px(6.0))
                                                .bg(rgba(0xF8717133))
                                                .text_xs()
                                                .text_color(rgb(0xF87171))
                                                .cursor_pointer()
                                                .child("Cancelar"),
                                        )
                                    })
                                    .when(dl.is_complete, |r| {
                                        r.child(
                                            div()
                                                .id(SharedString::from(format!("sdl-o-{id}")))
                                                .on_click(cx.listener(move |_, _, _, _| {
                                                    open_path_in_shell(&full_path);
                                                }))
                                                .px(px(8.0))
                                                .py(px(3.0))
                                                .rounded(px(6.0))
                                                .bg(rgba((accent << 8) | 0x33))
                                                .text_xs()
                                                .text_color(rgb(TEXT_PRIMARY))
                                                .cursor_pointer()
                                                .child("Abrir"),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("sdl-f-{id}")))
                                                .on_click(cx.listener(move |_, _, _, _| {
                                                    open_path_in_shell(&folder);
                                                }))
                                                .px(px(8.0))
                                                .py(px(3.0))
                                                .rounded(px(6.0))
                                                .bg(rgb(BG_PILL))
                                                .text_xs()
                                                .text_color(rgb(TEXT_MUTED))
                                                .cursor_pointer()
                                                .child("Carpeta"),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(if dl.is_canceled {
                                0xF87171
                            } else if dl.is_complete {
                                0x34D399
                            } else {
                                TEXT_MUTED
                            }))
                            .child(format_download_status(dl)),
                    )
                    .when(dl.is_in_progress, |c| {
                        c.child(
                            div()
                                .w_full()
                                .h(px(4.0))
                                .rounded_full()
                                .bg(rgba(0xFFFFFF18))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(pct))
                                        .bg(rgb(accent)),
                                ),
                        )
                    }),
            )
        }))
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
            .child(div().text_xs().text_color(rgb(TEXT_DIM)).child(label))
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
                    .bg(rgb(0x101218))
                    .border_1()
                    .border_color(if focused {
                        rgb(accent)
                    } else {
                        rgb(BORDER_SUBTLE)
                    })
                    .flex()
                    .items_center()
                    .text_xs()
                    .text_color(rgb(if value.is_empty() {
                        TEXT_DIM
                    } else {
                        TEXT_PRIMARY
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

    card()
        .id("sync-card-root")
        .track_focus(&focus_handle)
        .on_key_down(cx.listener(ZynknShell::handle_sync_form_key))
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
                        .child(icons::icon(icons::LOCK, 16.0, accent))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(TEXT_PRIMARY))
                                .child("Cuenta ZynkN & Sync (Axum + PostgreSQL 17)"),
                        ),
                )
                .child(
                    div()
                        .id("ssync-check")
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.check_sync_server_health(cx);
                        }))
                        .h(px(28.0))
                        .px(px(11.0))
                        .rounded(px(8.0))
                        .bg(rgb(BG_PILL))
                        .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_xs()
                        .text_color(rgb(TEXT_PRIMARY))
                        .cursor_pointer()
                        .child(icons::icon(icons::REFRESH, 12.5, accent))
                        .child("Probar conexión"),
                ),
        )
        .when(!signed_in, |el| {
            let fh0 = focus_handle.clone();
            let fh1 = focus_handle.clone();
            let fh2 = focus_handle.clone();
            el.child(field_box(
                "ssync-url",
                0,
                "Servidor (HTTPS)",
                url_val.clone(),
                "https://n.zynkapp.es",
                fh0,
                cx,
            ))
            .child(field_box(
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
                            .bg(rgb(BG_PILL))
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .flex()
                            .items_center()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .cursor_pointer()
                            .child("Crear cuenta"),
                    ),
            )
        })
        .when(signed_in, |el| {
            el.child(
                div()
                    .p(px(11.0))
                    .rounded(px(10.0))
                    .bg(rgba(0x34D39914))
                    .border_1()
                    .border_color(rgba(0x34D39944))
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
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(format!("Conectado: {}", shell.sync_email)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(format!(
                                        "{} · revisión {}",
                                        shell.sync_server_url, shell.sync_revision
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .id("ssync-logout")
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.logout_sync_account(cx);
                            }))
                            .h(px(26.0))
                            .px(px(10.0))
                            .rounded(px(7.0))
                            .bg(rgba(0xFF4E4528))
                            .hover(|s| s.bg(rgba(0xFF4E4544)))
                            .flex()
                            .items_center()
                            .text_xs()
                            .text_color(rgb(0xFF8A84))
                            .cursor_pointer()
                            .child("Cerrar sesión"),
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
                            .gap(px(6.0))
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
                            .bg(rgb(BG_PILL))
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .cursor_pointer()
                            .child("Descargar copia (Pull)"),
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
                .text_color(rgb(TEXT_DIM))
                .child("Consejo: pulsa Tab para cambiar de campo y Enter para iniciar sesión. Contraseña protegida con Argon2id en PostgreSQL 17 (el token local nunca se sube al snapshot)."),
        )
}

fn render_updates(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let status = shell.update_status_msg.clone();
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
                                .text_color(rgb(TEXT_PRIMARY))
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
                                .child("Canal estable"),
                        )
                        .child(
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
                                .text_color(rgb(TEXT_PRIMARY))
                                .cursor_pointer()
                                .child(icons::icon(icons::REFRESH, 12.5, accent))
                                .child("Buscar actualizaciones"),
                        ),
                ),
        )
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
                .text_color(rgb(TEXT_MUTED))
                .child("Consulta /v1/updates/latest.json (generado por installer/build-release.ps1 con SHA-256)."),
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
        let _ = std::process::Command::new("explorer").arg(path).spawn();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
    }
}
