//! Native floating GPU overlay windows (`WindowKind::PopUp`) for ZynkN.
//! All overlays float cleanly ABOVE Chromium's child HWND without ever shifting the webpage:
//! - SuggestionsPopup (omnibox autocomplete & known sites)
//! - MediaPopup (Global Media Controls for real audible tabs)
//! - TabPreviewPopup (pixel-accurate hover card with thumbnail & per-tab RAM)
//! - SettingsPopup (`Z` menu with icon, theme, translate, onboarding, DevTools)
//! - BookmarksPopup (floating right-side bookmarks drawer with folders)
//! - RamPopup (sortable per-tab memory breakdown + one-click sleep)
//! - WorkspacesPopup (sleek workspace switcher card + create new workspace)

use crate::icons;
use crate::{
    BG_PANEL, BG_PILL, BG_PILL_HOVER, BORDER_SUBTLE, SuggestionAction, TEXT_DIM, TEXT_MUTED,
    TEXT_PRIMARY, ZynknShell, extract_domain, favicon_element,
};
use gpui::{
    App, Context, FocusHandle, FontWeight, Image, ImageSource, KeyDownEvent, MouseButton,
    ObjectFit, SharedString, WeakEntity, Window, div, img, prelude::*, px, rgb, rgba,
};
use raw_window_handle::HasWindowHandle;
use std::sync::Arc;
use zynkn_core::{GroupColor, PageThemeMode, TabStatus};
use zynkn_engine::NativeParentHandle;

pub const SUG_ROW_HEIGHT: f32 = 38.0;
pub const SUG_CHROME_PAD: f32 = 12.0;
pub const MEDIA_POPUP_WIDTH: f32 = 368.0;
pub const MEDIA_CARD_HEIGHT: f32 = 132.0;
pub const MEDIA_EMPTY_HEIGHT: f32 = 84.0;
pub const MEDIA_PADDING: f32 = 16.0;
pub const PREVIEW_POPUP_WIDTH: f32 = 276.0;
pub const PREVIEW_POPUP_HEIGHT_WITH_THUMB: f32 = 248.0;
pub const PREVIEW_POPUP_HEIGHT_COMPACT: f32 = 90.0;
pub const SETTINGS_POPUP_WIDTH: f32 = 324.0;
pub const SETTINGS_POPUP_HEIGHT: f32 = 702.0;
pub const BOOKMARKS_POPUP_WIDTH: f32 = 332.0;
pub const RAM_POPUP_WIDTH: f32 = 358.0;
pub const WORKSPACES_POPUP_WIDTH: f32 = 282.0;
pub const TRANSLATE_POPUP_WIDTH: f32 = 316.0;
pub const TRANSLATE_POPUP_HEIGHT: f32 = 322.0;
pub const CONTEXT_MENU_WIDTH: f32 = 264.0;
pub const DOWNLOADS_POPUP_WIDTH: f32 = 344.0;
pub const DOCK_POPUP_WIDTH: f32 = 54.0;
pub const DOCK_COLLAPSED_WIDTH: f32 = 14.0;
pub const DOCK_COLLAPSED_HEIGHT: f32 = 92.0;
pub const SIDE_PANEL_WIDTH: f32 = 420.0;
pub const SIDE_PANEL_HEADER_H: f32 = 36.0;
pub const EXT_POPUP_WIDTH: f32 = 328.0;
pub const EXT_POPUP_HEIGHT: f32 = 430.0;
pub const TOOLTIP_WIDTH: f32 = 280.0;
pub const TOOLTIP_HEIGHT: f32 = 32.0;
pub const TOAST_POPUP_WIDTH: f32 = 352.0;
pub const TOAST_CARD_HEIGHT: f32 = 88.0;
pub const TOAST_GAP: f32 = 8.0;

pub const TRANSLATE_LANG_OPTIONS: &[(&str, &str)] = &[
    ("es", "Español"),
    ("en", "English"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("pt", "Português"),
    ("it", "Italiano"),
];

const BORDER_STRONG: u32 = 0x353948;

macro_rules! register_hwnd {
    ($self:ident, $window:ident, $cx:ident, $method:ident) => {
        if !$self.captured_hwnd {
            if let Ok(wh) = HasWindowHandle::window_handle($window) {
                if let Some(hwnd) = NativeParentHandle::from_raw(wh.as_raw()) {
                    $self.captured_hwnd = true;
                    let _ = $self.shell.update($cx, |shell, _| {
                        shell.$method(hwnd);
                    });
                }
            }
        }
    };
}

/// Floating omnibox suggestions & known-sites autocomplete overlay.
pub struct SuggestionsPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl SuggestionsPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for SuggestionsPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_suggestions_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (suggestions, selected_idx, accent, favicons) = shell_entity.read_with(cx, |shell, _| {
            let (_, _, accent, _) = shell.current_workspace();
            (
                shell.build_suggestions(),
                shell.selected_suggestion,
                accent,
                shell.favicon_cache.clone(),
            )
        });
        let shell_for_rows = self.shell.clone();
        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded(px(12.0))
                    .bg(rgba(0x16181EF8))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .p(px(5.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .overflow_hidden()
                    .children(suggestions.into_iter().enumerate().map(|(i, item)| {
                        let is_sel = i == selected_idx;
                        let action: SuggestionAction = item.action;
                        let shell = shell_for_rows.clone();
                        let domain_key = extract_domain(&item.subtitle).to_lowercase();
                        let fav = if item.is_search {
                            None
                        } else {
                            favicons.get(&domain_key).cloned()
                        };
                        div()
                            .id(SharedString::from(format!("pop-sug-{i}")))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = shell.update(cx, |s, cx| {
                                    s.pending_suggestion_action = Some(action.clone());
                                    cx.notify();
                                });
                            })
                            .h(px(SUG_ROW_HEIGHT - 2.0))
                            .px(px(10.0))
                            .rounded(px(8.0))
                            .bg(if is_sel {
                                rgb(BG_PILL_HOVER)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(rgb(BG_PILL)))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .child(
                                div()
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .flex_shrink_0()
                                    .rounded(px(6.0))
                                    .bg(if is_sel {
                                        rgba((accent << 8) | 0x33)
                                    } else {
                                        rgba(0xFFFFFF0C)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(if item.is_search {
                                        icons::icon(
                                            icons::SEARCH,
                                            12.0,
                                            if is_sel { accent } else { item.color },
                                        )
                                        .into_any_element()
                                    } else {
                                        favicon_element(
                                            fav,
                                            14.0,
                                            if is_sel { accent } else { item.color },
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .whitespace_nowrap()
                                    .child(item.label),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .text_color(rgb(TEXT_DIM))
                                    .child(item.subtitle),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(5.0))
                                    .bg(rgb(BG_PILL))
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .child(item.badge),
                            )
                    })),
            )
            .into_any_element()
    }
}

/// Floating Global Media Controls card (only real audible tabs!).
pub struct MediaPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl MediaPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for MediaPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_media_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (media_tabs, accent, favicons, thumbs) = shell_entity.read_with(cx, |shell, _| {
            let (_, _, accent, _) = shell.current_workspace();
            (
                shell.media_tabs_for_popup(),
                accent,
                shell.favicon_cache.clone(),
                shell.tab_thumbnails.clone(),
            )
        });
        let shell_close = self.shell.clone();
        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded(px(16.0))
                    .bg(rgba(0x181A20FA))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .overflow_hidden()
                    .when(media_tabs.is_empty(), |el| {
                        el.child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .justify_between()
                                .px(px(6.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(icons::icon(icons::MEDIA_LIST, 15.0, TEXT_DIM))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(TEXT_MUTED))
                                                .child("No hay audio reproduciéndose"),
                                        ),
                                )
                                .child(popup_close_btn("media-empty-close", shell_close, |s| {
                                    s.media_popup_open = false;
                                })),
                        )
                    })
                    .children(media_tabs.into_iter().map(|tab| {
                        let tid = tab.id;
                        let domain = extract_domain(&tab.url);
                        let fav = favicons.get(&domain.to_lowercase()).cloned();
                        let thumb: Option<Arc<Image>> = thumbs.get(&tid).cloned();
                        let is_playing = tab.is_playing_audio || tab.media.playing;
                        let is_live = tab.media.is_live || domain.contains("twitch");
                        let vol_pct = if tab.is_muted {
                            0
                        } else {
                            (tab.volume * 100.0).round() as i32
                        };
                        let progress = if !is_live && tab.media.duration_secs > 0.0 {
                            (tab.media.current_secs / tab.media.duration_secs).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };

                        let shell_jump = self.shell.clone();
                        let shell_play = self.shell.clone();
                        let shell_mute = self.shell.clone();
                        let shell_pip = self.shell.clone();
                        let shell_rw = self.shell.clone();
                        let shell_ff = self.shell.clone();
                        let shell_vol = self.shell.clone();
                        let badge_letter = domain
                            .chars()
                            .next()
                            .unwrap_or('•')
                            .to_uppercase()
                            .to_string();

                        div()
                            .w_full()
                            .rounded(px(12.0))
                            .bg(rgb(BG_PANEL))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .p(px(10.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("mcard-art-{}", tid.0)))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = shell_jump.update(cx, |s, cx| {
                                                    s.pending_switch_tab = Some(tid);
                                                    s.media_popup_open = false;
                                                    cx.notify();
                                                });
                                            })
                                            .w(px(48.0))
                                            .h(px(48.0))
                                            .flex_shrink_0()
                                            .rounded(px(10.0))
                                            .overflow_hidden()
                                            .bg(rgba((accent << 8) | 0x2E))
                                            .border_1()
                                            .border_color(rgba((accent << 8) | 0x55))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .child(if let Some(img_arc) = thumb {
                                                img(ImageSource::Image(img_arc))
                                                    .size_full()
                                                    .object_fit(ObjectFit::Cover)
                                                    .into_any_element()
                                            } else if fav.is_some() {
                                                favicon_element(fav.clone(), 24.0, accent)
                                            } else {
                                                div()
                                                    .text_base()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .child(badge_letter)
                                                    .into_any_element()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .overflow_hidden()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .child(favicon_element(fav, 12.0, accent))
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(rgb(TEXT_MUTED))
                                                            .whitespace_nowrap()
                                                            .child(domain),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .overflow_hidden()
                                                    .text_ellipsis()
                                                    .whitespace_nowrap()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .child(tab.title),
                                            )
                                            .when(!is_live && tab.media.duration_secs > 0.0, |c| {
                                                c.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(rgb(TEXT_DIM))
                                                        .child(format!(
                                                            "{} / {}",
                                                            format_time(tab.media.current_secs),
                                                            format_time(tab.media.duration_secs)
                                                        )),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("mcard-play-{}", tid.0)))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = shell_play.update(cx, |s, cx| {
                                                    s.engine.toggle_media_play_pause(tid);
                                                    cx.notify();
                                                });
                                            })
                                            .w(px(38.0))
                                            .h(px(38.0))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .bg(if is_playing {
                                                rgba((accent << 8) | 0x45)
                                            } else {
                                                rgb(BG_PILL_HOVER)
                                            })
                                            .hover(|s| s.bg(rgba((accent << 8) | 0x6A)))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .child(icons::icon(
                                                if is_playing {
                                                    icons::PAUSE
                                                } else {
                                                    icons::PLAY
                                                },
                                                14.0,
                                                TEXT_PRIMARY,
                                            )),
                                    ),
                            )
                            .child(if is_live {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(div().flex_1().h(px(1.5)).bg(rgba(0xFFFFFF20)))
                                    .child(
                                        div()
                                            .px(px(8.0))
                                            .py(px(1.0))
                                            .rounded(px(4.0))
                                            .bg(rgba((accent << 8) | 0x45))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("EN DIRECTO"),
                                    )
                                    .child(div().flex_1().h(px(1.5)).bg(rgba(0xFFFFFF20)))
                            } else {
                                div()
                                    .w_full()
                                    .h(px(3.0))
                                    .rounded_full()
                                    .bg(rgba(0xFFFFFF18))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(gpui::relative(progress as f32))
                                            .bg(rgb(accent)),
                                    )
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .when(!is_live, |r| {
                                        r.child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "mcard-rw-{}",
                                                    tid.0
                                                )))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    move |_, _, cx| {
                                                        let _ = shell_rw.update(cx, |s, _| {
                                                            s.engine.seek_media_by(tid, -10.0);
                                                        });
                                                    },
                                                )
                                                .w(px(22.0))
                                                .h(px(22.0))
                                                .rounded(px(6.0))
                                                .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .child(icons::icon(
                                                    icons::REWIND_10,
                                                    12.0,
                                                    TEXT_MUTED,
                                                )),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "mcard-ff-{}",
                                                    tid.0
                                                )))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    move |_, _, cx| {
                                                        let _ = shell_ff.update(cx, |s, _| {
                                                            s.engine.seek_media_by(tid, 10.0);
                                                        });
                                                    },
                                                )
                                                .w(px(22.0))
                                                .h(px(22.0))
                                                .rounded(px(6.0))
                                                .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .child(icons::icon(
                                                    icons::FORWARD_10,
                                                    12.0,
                                                    TEXT_MUTED,
                                                )),
                                        )
                                    })
                                    .child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "mcard-pip-{}",
                                                tid.0
                                            )))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = shell_pip.update(cx, |s, cx| {
                                                    s.engine.request_pip(tid);
                                                    s.media_popup_open = false;
                                                    cx.notify();
                                                });
                                            })
                                            .w(px(24.0))
                                            .h(px(24.0))
                                            .rounded(px(6.0))
                                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .child(icons::icon(
                                                icons::EXTERNAL_LINK,
                                                12.0,
                                                accent,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!(
                                                "mcard-mute-{}",
                                                tid.0
                                            )))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = shell_mute.update(cx, |s, cx| {
                                                    s.toggle_tab_mute(tid, cx);
                                                });
                                            })
                                            .w(px(24.0))
                                            .h(px(24.0))
                                            .rounded(px(6.0))
                                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .child(icons::icon(
                                                if tab.is_muted || tab.volume <= 0.001 {
                                                    icons::VOLUME_OFF
                                                } else {
                                                    icons::VOLUME_ON
                                                },
                                                13.0,
                                                if tab.is_muted {
                                                    TEXT_DIM
                                                } else {
                                                    TEXT_PRIMARY
                                                },
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .h(px(18.0))
                                            .flex()
                                            .items_center()
                                            .children((1..=20).map(|step| {
                                                let vol = step as f32 / 20.0;
                                                let active =
                                                    !tab.is_muted && (tab.volume + 0.01) >= vol;
                                                let sh = shell_vol.clone();
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "mvol-{}-{step}",
                                                        tid.0
                                                    )))
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            let _ = sh.update(cx, |s, cx| {
                                                                s.set_tab_volume(tid, vol, cx);
                                                            });
                                                        },
                                                    )
                                                    .flex_1()
                                                    .h_full()
                                                    .flex()
                                                    .items_center()
                                                    .cursor_pointer()
                                                    .child(
                                                        div()
                                                            .w_full()
                                                            .h(px(4.0))
                                                            .bg(if active {
                                                                rgb(accent)
                                                            } else {
                                                                rgba(0xFFFFFF20)
                                                            })
                                                            .when(step == 1, |el| {
                                                                el.rounded_l_full()
                                                            })
                                                            .when(step == 20, |el| {
                                                                el.rounded_r_full()
                                                            }),
                                                    )
                                            })),
                                    )
                                    .child(
                                        div()
                                            .w(px(32.0))
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_MUTED))
                                            .child(format!("{vol_pct}%")),
                                    ),
                            )
                    })),
            )
            .into_any_element()
    }
}

/// Floating hover preview card for non-active tabs (aligned precisely to rendered tab bounds).
pub struct TabPreviewPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl TabPreviewPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for TabPreviewPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_preview_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (preview, app_icon) = shell_entity.read_with(cx, |shell, _| {
            (shell.hovered_tab_preview_data(), shell.app_icon_image.clone())
        });
        let Some((tab, ram_mb, is_live, fav, thumb, accent)) = preview else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let domain = extract_domain(&tab.url);
        let fav = if domain == "zynkn://inicio" || domain == "zynkn://bienvenida" {
            Some(app_icon)
        } else {
            fav
        };
        let is_sleeping = tab.status == TabStatus::Sleeping;

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded(px(14.0))
                    .bg(rgba(0x1C1E26FA))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .px(px(12.0))
                            .pt(px(9.0))
                            .pb(px(5.0))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .max_h(px(34.0))
                                    .overflow_hidden()
                                    .child(tab.title),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(favicon_element(fav, 12.0, accent))
                                    .child(
                                        div()
                                            .flex_1()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .child(domain),
                                    )
                                    .when(is_sleeping, |r| {
                                        r.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(3.0))
                                                .text_xs()
                                                .text_color(rgb(TEXT_DIM))
                                                .child(icons::icon(icons::MOON, 11.0, TEXT_DIM))
                                                .child("Reposo"),
                                        )
                                    }),
                            ),
                    )
                    .when_some(thumb, |el, img_arc| {
                        el.child(
                            div()
                                .w_full()
                                .h(px(138.0))
                                .bg(rgb(0x111216))
                                .border_t_1()
                                .border_b_1()
                                .border_color(rgb(BORDER_SUBTLE))
                                .overflow_hidden()
                                .child(
                                    img(ImageSource::Image(img_arc))
                                        .size_full()
                                        .object_fit(ObjectFit::Cover),
                                ),
                        )
                    })
                    .child(
                        div()
                            .px(px(12.0))
                            .pt(px(4.0))
                            .pb(px(9.0))
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .child(icons::icon(
                                if is_sleeping {
                                    icons::MOON
                                } else {
                                    icons::GAUGE
                                },
                                13.0,
                                if is_sleeping {
                                    0x34D399
                                } else if ram_mb >= 250.0 {
                                    0xFBBF24
                                } else {
                                    TEXT_MUTED
                                },
                            ))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(if is_sleeping {
                                        0x34D399
                                    } else {
                                        TEXT_MUTED
                                    }))
                                    .child(if is_sleeping {
                                        "En reposo · 0 MB liberada".to_string()
                                    } else if is_live {
                                        format!("Uso de memoria: {:.0} MB", ram_mb.max(1.0))
                                    } else {
                                        "Aún no cargada · 0 MB".to_string()
                                    }),
                            ),
                    ),
            )
            .into_any_element()
    }
}

/// Redesigned floating Bookmarks Manager card with owned keyboard focus for folder naming.
pub struct BookmarksPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
    folder_focus: FocusHandle,
}

impl BookmarksPopup {
    pub fn new(shell: WeakEntity<ZynknShell>, cx: &mut Context<Self>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
            folder_focus: cx.focus_handle(),
        }
    }

    fn handle_folder_key(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
        let _ = self.shell.update(cx, |s, cx| match key {
            "enter" => s.confirm_new_bookmark_folder(cx),
            "escape" => {
                s.new_folder_name.clear();
                s.creating_folder = false;
                cx.notify();
            }
            "backspace" => {
                s.new_folder_name.pop();
                cx.notify();
            }
            "space" if !ctrl && !event.keystroke.modifiers.alt => {
                s.new_folder_name.push(' ');
                cx.notify();
            }
            _ if !ctrl && !event.keystroke.modifiers.alt => {
                if let Some(ch) = event.keystroke.key_char.as_deref() {
                    if !ch.is_empty() && !ch.chars().any(|c| c.is_control()) {
                        s.new_folder_name.push_str(ch);
                        cx.notify();
                    }
                } else if key.chars().count() == 1 {
                    s.new_folder_name.push_str(key);
                    cx.notify();
                }
            }
            _ => {}
        });
    }
}

impl Render for BookmarksPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_bookmarks_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (folders, all_bms, favicons, accent, selected_folder, creating, folder_name) =
            shell_entity.read_with(cx, |s, _| {
                let (_, _, accent, _) = s.current_workspace();
                (
                    s.state.bookmark_folders.clone(),
                    s.state.bookmarks.clone(),
                    s.favicon_cache.clone(),
                    accent,
                    s.selected_bookmark_folder,
                    s.creating_folder,
                    s.new_folder_name.clone(),
                )
            });

        let total_count = all_bms.len();
        let root_items: Vec<_> = all_bms
            .iter()
            .filter(|b| b.folder_id.is_none())
            .cloned()
            .collect();

        let sh_close = self.shell.clone();
        let sh_add = self.shell.clone();
        let sh_new_f = self.shell.clone();
        let sh_create = self.shell.clone();
        let ff_btn = self.folder_focus.clone();
        let ff_field = self.folder_focus.clone();

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .track_focus(&self.folder_focus)
            .on_key_down(cx.listener(Self::handle_folder_key))
            .child(
                div()
                    .size_full()
                    .rounded(px(16.0))
                    .bg(rgba(0x14161CFA))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    // Sleek header with count badge
                    .child(
                        div()
                            .flex_shrink_0()
                            .h(px(44.0))
                            .px(px(13.0))
                            .border_b_1()
                            .border_color(rgb(BORDER_SUBTLE))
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
                                            .w(px(24.0))
                                            .h(px(24.0))
                                            .rounded(px(7.0))
                                            .bg(rgba((accent << 8) | 0x2B))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(icons::icon(icons::BOOKMARK, 13.0, accent)),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Marcadores"),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(1.0))
                                            .rounded_full()
                                            .bg(rgb(BG_PILL))
                                            .text_xs()
                                            .text_color(rgb(TEXT_DIM))
                                            .child(format!("{total_count}")),
                                    ),
                            )
                            .child(popup_close_btn("bmpop-close", sh_close, |s| {
                                s.bookmarks_drawer_open = false;
                                s.creating_folder = false;
                            })),
                    )
                    // Primary action row
                    .child(
                        div()
                            .flex_shrink_0()
                            .p(px(10.0))
                            .w_full()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("bmpop-add")
                                    .flex_1()
                                    .min_w_0()
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = sh_add.update(cx, |s, cx| {
                                            s.bookmark_active_tab(selected_folder, cx);
                                        });
                                    })
                                    .h(px(30.0))
                                    .px(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(accent))
                                    .hover(|s| s.opacity(0.92))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x0E0F12))
                                    .whitespace_nowrap()
                                    .cursor_pointer()
                                    .child(icons::icon(icons::PLUS, 12.5, 0x0E0F12))
                                    .child("Guardar pestaña"),
                            )
                            .child(
                                div()
                                    .id("bmpop-new-folder")
                                    .flex_shrink_0()
                                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                        window.focus(&ff_btn, cx);
                                        let _ = sh_new_f.update(cx, |s, cx| {
                                            s.creating_folder = !s.creating_folder;
                                            s.new_folder_name.clear();
                                            cx.notify();
                                        });
                                    })
                                    .h(px(30.0))
                                    .px(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(BG_PILL))
                                    .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .whitespace_nowrap()
                                    .cursor_pointer()
                                    .child(icons::icon(icons::FOLDER_PLUS, 13.0, TEXT_MUTED))
                                    .child("Carpeta"),
                            ),
                    )
                    // Inline new folder creation (real keyboard focus owned by BookmarksPopup!)
                    .when(creating, |el| {
                        el.child(
                            div()
                                .flex_shrink_0()
                                .px(px(10.0))
                                .pb(px(9.0))
                                .flex()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("bmpop-folder-field")
                                        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                            window.focus(&ff_field, cx);
                                        })
                                        .flex_1()
                                        .min_w_0()
                                        .h(px(30.0))
                                        .px(px(9.0))
                                        .rounded(px(8.0))
                                        .bg(rgb(BG_PANEL))
                                        .border_1()
                                        .border_color(rgb(accent))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .text_color(if folder_name.is_empty() {
                                            rgb(TEXT_DIM)
                                        } else {
                                            rgb(TEXT_PRIMARY)
                                        })
                                        .child(if folder_name.is_empty() {
                                            SharedString::from("Nombre de la carpeta…")
                                        } else {
                                            SharedString::from(format!("{folder_name}|"))
                                        }),
                                )
                                .child(
                                    div()
                                        .id("bmpop-folder-ok")
                                        .flex_shrink_0()
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            let _ = sh_create.update(cx, |s, cx| {
                                                s.confirm_new_bookmark_folder(cx);
                                            });
                                        })
                                        .h(px(30.0))
                                        .px(px(11.0))
                                        .rounded(px(8.0))
                                        .bg(rgb(accent))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0x0E0F12))
                                        .cursor_pointer()
                                        .child("Crear"),
                                ),
                        )
                    })
                    // Scrollable tree
                    .child(
                        div()
                            .id("bm-scroll-area")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .px(px(10.0))
                            .pb(px(12.0))
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .children(folders.into_iter().map(|folder| {
                                let fid = folder.id;
                                let fc = folder.color.hex();
                                let expanded = folder.expanded;
                                let is_sel = selected_folder == Some(fid);
                                let children: Vec<_> = all_bms
                                    .iter()
                                    .filter(|b| b.folder_id == Some(fid))
                                    .cloned()
                                    .collect();
                                let count = children.len();
                                let sh_tog = self.shell.clone();
                                let sh_add_f = self.shell.clone();
                                let sh_del_f = self.shell.clone();

                                div()
                                    .rounded(px(10.0))
                                    .bg(rgb(BG_PANEL))
                                    .border_1()
                                    .border_color(if is_sel {
                                        rgba((fc << 8) | 0x66)
                                    } else {
                                        rgb(BORDER_SUBTLE)
                                    })
                                    .p(px(4.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("bf-{}", fid.0)))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = sh_tog.update(cx, |s, cx| {
                                                    s.state.toggle_bookmark_folder(fid);
                                                    s.selected_bookmark_folder = Some(fid);
                                                    cx.notify();
                                                });
                                            })
                                            .h(px(30.0))
                                            .px(px(7.0))
                                            .rounded(px(7.0))
                                            .hover(|s| s.bg(rgb(BG_PILL)))
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .cursor_pointer()
                                            .child(icons::icon(
                                                if expanded {
                                                    icons::CHEVRON_DOWN
                                                } else {
                                                    icons::CHEVRON_RIGHT
                                                },
                                                12.0,
                                                TEXT_DIM,
                                            ))
                                            .child(icons::icon(
                                                if expanded {
                                                    icons::FOLDER_OPEN
                                                } else {
                                                    icons::FOLDER
                                                },
                                                13.5,
                                                fc,
                                            ))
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
                                                    .child(folder.name),
                                            )
                                            .child(
                                                div()
                                                    .px(px(5.0))
                                                    .rounded_full()
                                                    .bg(rgba(0xFFFFFF0E))
                                                    .text_xs()
                                                    .text_color(rgb(TEXT_DIM))
                                                    .child(format!("{count}")),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "bf-add-{}",
                                                        fid.0
                                                    )))
                                                    .flex_shrink_0()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            cx.stop_propagation();
                                                            let _ = sh_add_f.update(cx, |s, cx| {
                                                                s.bookmark_active_tab(
                                                                    Some(fid),
                                                                    cx,
                                                                );
                                                            });
                                                        },
                                                    )
                                                    .w(px(20.0))
                                                    .h(px(20.0))
                                                    .rounded(px(5.0))
                                                    .hover(|s| s.bg(rgba(0xFFFFFF20)))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(icons::icon(
                                                        icons::PLUS,
                                                        11.0,
                                                        TEXT_MUTED,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!(
                                                        "bf-del-{}",
                                                        fid.0
                                                    )))
                                                    .flex_shrink_0()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            cx.stop_propagation();
                                                            let _ = sh_del_f.update(cx, |s, cx| {
                                                                s.state.delete_bookmark_folder(fid);
                                                                if s.selected_bookmark_folder
                                                                    == Some(fid)
                                                                {
                                                                    s.selected_bookmark_folder =
                                                                        None;
                                                                }
                                                                cx.notify();
                                                            });
                                                        },
                                                    )
                                                    .w(px(20.0))
                                                    .h(px(20.0))
                                                    .rounded(px(5.0))
                                                    .hover(|s| s.bg(rgba(0xFF4E4533)))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .child(icons::icon(
                                                        icons::TRASH,
                                                        11.0,
                                                        TEXT_DIM,
                                                    )),
                                            ),
                                    )
                                    .when(expanded, |col| {
                                        col.children(children.into_iter().map(|bm| {
                                            let fav = favicons
                                                .get(&extract_domain(&bm.url).to_lowercase())
                                                .cloned();
                                            popup_bookmark_row(
                                                self.shell.clone(),
                                                bm.id,
                                                bm.label,
                                                bm.url,
                                                bm.color.hex(),
                                                true,
                                                fav,
                                            )
                                        }))
                                    })
                            }))
                            .when(!root_items.is_empty(), |col| {
                                col.child(
                                    div()
                                        .pt(px(6.0))
                                        .px(px(6.0))
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(rgb(TEXT_DIM))
                                        .child("Sin carpeta"),
                                )
                                .child(
                                    div()
                                        .rounded(px(10.0))
                                        .bg(rgb(BG_PANEL))
                                        .border_1()
                                        .border_color(rgb(BORDER_SUBTLE))
                                        .p(px(4.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .children(root_items.into_iter().map(|bm| {
                                            let fav = favicons
                                                .get(&extract_domain(&bm.url).to_lowercase())
                                                .cloned();
                                            popup_bookmark_row(
                                                self.shell.clone(),
                                                bm.id,
                                                bm.label,
                                                bm.url,
                                                bm.color.hex(),
                                                false,
                                                fav,
                                            )
                                        })),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }
}

fn popup_bookmark_row(
    shell: WeakEntity<ZynknShell>,
    bm_id: zynkn_core::BookmarkId,
    label: String,
    url: String,
    dot_color: u32,
    indented: bool,
    favicon: Option<Arc<Image>>,
) -> gpui::Stateful<gpui::Div> {
    let sh_open = shell.clone();
    let sh_del = shell;
    let domain = extract_domain(&url);
    div()
        .id(SharedString::from(format!("pbm-{}", bm_id.0)))
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = sh_open.update(cx, |s, cx| {
                s.pending_suggestion_action = Some(SuggestionAction::Navigate(url.clone()));
                s.bookmarks_drawer_open = false;
                cx.notify();
            });
        })
        .h(px(36.0))
        .pl(px(if indented { 22.0 } else { 8.0 }))
        .pr(px(6.0))
        .rounded(px(7.0))
        .hover(|s| s.bg(rgb(BG_PILL)))
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .child(favicon_element(favicon, 15.0, dot_color))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(TEXT_PRIMARY))
                        .child(label),
                )
                .child(
                    div()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(rgb(TEXT_DIM))
                        .child(domain),
                ),
        )
        .child(
            div()
                .id(SharedString::from(format!("pbm-del-{}", bm_id.0)))
                .flex_shrink_0()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    let _ = sh_del.update(cx, |s, cx| {
                        s.state.delete_bookmark(bm_id);
                        cx.notify();
                    });
                })
                .w(px(20.0))
                .h(px(20.0))
                .rounded(px(5.0))
                .hover(|s| s.bg(rgba(0xFF4E4533)))
                .flex()
                .items_center()
                .justify_center()
                .child(icons::icon(icons::CLOSE_X, 10.5, TEXT_DIM)),
        )
}

/// Floating RAM Inspector popup sorted by memory usage (Mayor→Menor or Menor→Mayor!).
pub struct RamPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl RamPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for RamPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_ram_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (rows, sort_desc, ui_mb, total_mb, _procs, accent, favicons) =
            shell_entity.read_with(cx, |s, _| {
                let (_, _, accent, _) = s.current_workspace();
                let mut rows = s.tab_memory_rows();
                if s.ram_sort_desc {
                    rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                } else {
                    rows.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
                }
                (
                    rows,
                    s.ram_sort_desc,
                    s.state.perf.ui_process_ram_mb,
                    s.state.perf.total_process_tree_ram_mb,
                    s.state.perf.process_count,
                    accent,
                    s.favicon_cache.clone(),
                )
            });

        let max_ram = rows.iter().map(|r| r.1).fold(1.0_f64, f64::max);
        let bar_scale = max_ram.max(140.0);
        let tabs_sum_mb: f64 = rows.iter().map(|r| r.1).sum();
        let engine_mb = (total_mb - ui_mb - tabs_sum_mb).max(0.0);
        let live_count = rows.iter().filter(|r| r.2).count();
        let sh_sort = self.shell.clone();
        let sh_close = self.shell.clone();

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded(px(16.0))
                    .bg(rgba(0x171920FA))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .overflow_hidden()
                    // Header + sort toggle
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .child(icons::icon(icons::GAUGE, 14.0, accent))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Uso de memoria"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .id("ram-sort-toggle")
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = sh_sort.update(cx, |s, cx| {
                                                    s.ram_sort_desc = !s.ram_sort_desc;
                                                    cx.notify();
                                                });
                                            })
                                            .h(px(22.0))
                                            .px(px(7.0))
                                            .rounded(px(6.0))
                                            .bg(rgb(BG_PILL))
                                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                            .flex()
                                            .items_center()
                                            .gap(px(4.0))
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .cursor_pointer()
                                            .child(icons::icon(
                                                if sort_desc {
                                                    icons::SORT_DESC
                                                } else {
                                                    icons::SORT_ASC
                                                },
                                                12.0,
                                                TEXT_MUTED,
                                            ))
                                            .child(if sort_desc { "Más → Menos" } else { "Menos → Más" }),
                                    )
                                    .child(popup_close_btn("ram-close", sh_close, |s| {
                                        s.ram_popup_open = false;
                                    })),
                            ),
                    )
                    // Rows
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .overflow_hidden()
                            .children(rows.into_iter().take(7).map(|(tab, ram_mb, is_live)| {
                                let tid = tab.id;
                                let is_sleep = tab.status == TabStatus::Sleeping;
                                let frac = if is_live {
                                    (ram_mb / bar_scale).clamp(0.04, 1.0) as f32
                                } else {
                                    0.0
                                };
                                let domain = extract_domain(&tab.url);
                                let fav = favicons.get(&domain.to_lowercase()).cloned();
                                let sh_jump = self.shell.clone();
                                let sh_sleep = self.shell.clone();
                                let bar_color = if ram_mb >= 250.0 {
                                    0xFBBF24
                                } else if is_live {
                                    accent
                                } else {
                                    0x34D399
                                };

                                div()
                                    .id(SharedString::from(format!("ram-row-{}", tid.0)))
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = sh_jump.update(cx, |s, cx| {
                                            s.pending_switch_tab = Some(tid);
                                            s.ram_popup_open = false;
                                            cx.notify();
                                        });
                                    })
                                    .px(px(8.0))
                                    .py(px(6.0))
                                    .rounded(px(9.0))
                                    .bg(rgb(BG_PANEL))
                                    .hover(|s| s.bg(rgb(BG_PILL)))
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(7.0))
                                            .child(if is_sleep {
                                                icons::icon(icons::MOON, 12.0, 0x34D399)
                                                    .into_any_element()
                                            } else {
                                                favicon_element(fav, 13.0, accent)
                                            })
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .overflow_hidden()
                                                    .text_ellipsis()
                                                    .whitespace_nowrap()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(rgb(if is_sleep {
                                                        TEXT_DIM
                                                    } else {
                                                        TEXT_PRIMARY
                                                    }))
                                                    .child(tab.title),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(if is_sleep {
                                                        0x34D399
                                                    } else {
                                                        TEXT_MUTED
                                                    }))
                                                    .child(if is_sleep {
                                                        "0 MB".to_string()
                                                    } else if is_live {
                                                        format!("{ram_mb:.0} MB")
                                                    } else {
                                                        "—".to_string()
                                                    }),
                                            )
                                            .when(is_live, |r| {
                                                r.child(
                                                    div()
                                                        .id(SharedString::from(format!(
                                                            "ram-sleep-{}",
                                                            tid.0
                                                        )))
                                                        .on_mouse_down(
                                                            MouseButton::Left,
                                                            move |_, _, cx| {
                                                                cx.stop_propagation();
                                                                let _ =
                                                                    sh_sleep.update(cx, |s, cx| {
                                                                        s.sleep_single_tab(tid, cx);
                                                                    });
                                                            },
                                                        )
                                                        .w(px(20.0))
                                                        .h(px(20.0))
                                                        .rounded(px(5.0))
                                                        .hover(|s| s.bg(rgba(0xFFFFFF20)))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .child(icons::icon(
                                                            icons::MOON,
                                                            11.5,
                                                            TEXT_MUTED,
                                                        )),
                                                )
                                            }),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(px(3.0))
                                            .rounded_full()
                                            .bg(rgba(0xFFFFFF12))
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(gpui::relative(frac))
                                                    .bg(rgb(bar_color)),
                                            ),
                                    )
                            })),
                    )
                    // Footer summary (pinned with flex_shrink_0 so it never clips!)
                    .child(
                        div()
                            .flex_shrink_0()
                            .pt(px(8.0))
                            .border_t_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .child(format!(
                                "{live_count} vivas · UI {ui_mb:.0} MB · Motor {engine_mb:.0} MB"
                            ))
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(format!("Total: {total_mb:.0} MB")),
                            ),
                    ),
            )
            .into_any_element()
    }
}

/// Sleek floating Workspaces switcher card.
pub struct WorkspacesPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl WorkspacesPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for WorkspacesPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_workspaces_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (workspaces, active_ws, tabs) = shell_entity.read_with(cx, |s, _| {
            (
                s.state.workspaces.clone(),
                s.state.active_workspace,
                s.state.tabs.clone(),
            )
        });
        let can_delete = workspaces.len() > 1;
        let sh_close = self.shell.clone();
        let sh_new = self.shell.clone();

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded(px(16.0))
                    .bg(rgba(0x171920FA))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(TEXT_MUTED))
                                    .child("ESPACIOS DE TRABAJO"),
                            )
                            .child(popup_close_btn("ws-pop-close", sh_close, |s| {
                                s.workspaces_popup_open = false;
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .children(workspaces.into_iter().map(|ws| {
                                let is_active = ws.id == active_ws;
                                let c = ws.accent.hex();
                                let ws_tabs =
                                    tabs.iter().filter(|t| t.workspace_id == ws.id).count();
                                let ws_sleep = tabs
                                    .iter()
                                    .filter(|t| {
                                        t.workspace_id == ws.id && t.status == TabStatus::Sleeping
                                    })
                                    .count();
                                let sh_pick = self.shell.clone();
                                let ws_id = ws.id;
                                div()
                                    .id(SharedString::from(format!("wsp-{}", ws_id.0)))
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = sh_pick.update(cx, |s, cx| {
                                            s.pending_switch_workspace = Some(ws_id);
                                            s.workspaces_popup_open = false;
                                            cx.notify();
                                        });
                                    })
                                    .h(px(46.0))
                                    .px(px(10.0))
                                    .rounded(px(11.0))
                                    .bg(if is_active {
                                        rgba((c << 8) | 0x26)
                                    } else {
                                        rgb(BG_PANEL)
                                    })
                                    .border_1()
                                    .border_color(if is_active {
                                        rgba((c << 8) | 0x77)
                                    } else {
                                        rgb(BORDER_SUBTLE)
                                    })
                                    .hover(|s| s.bg(rgba((c << 8) | 0x30)))
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .w(px(28.0))
                                            .h(px(28.0))
                                            .rounded(px(8.0))
                                            .bg(rgba((c << 8) | 0x38))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(icons::icon(
                                                if ws.name.to_lowercase().contains("dev") {
                                                    icons::CODE_DEVTOOLS
                                                } else {
                                                    icons::COMPASS
                                                },
                                                14.0,
                                                c,
                                            )),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgb(TEXT_PRIMARY))
                                                    .child(ws.name),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(rgb(TEXT_DIM))
                                                    .child(if ws_sleep > 0 {
                                                        format!(
                                                            "{ws_tabs} pestañas · {ws_sleep} reposo"
                                                        )
                                                    } else {
                                                        format!("{ws_tabs} pestañas")
                                                    }),
                                            ),
                                    )
                                    .when(is_active, |r| {
                                        r.child(icons::icon(icons::CHECK, 14.0, c))
                                    })
                                    .when(can_delete, |r| {
                                        let sh_del = self.shell.clone();
                                        r.child(
                                            div()
                                                .id(SharedString::from(format!(
                                                    "wsp-del-{}",
                                                    ws_id.0
                                                )))
                                                .flex_shrink_0()
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    move |_, _, cx| {
                                                        cx.stop_propagation();
                                                        let _ = sh_del.update(cx, |s, cx| {
                                                            s.delete_workspace_by_id(ws_id, cx);
                                                        });
                                                    },
                                                )
                                                .w(px(22.0))
                                                .h(px(22.0))
                                                .rounded(px(6.0))
                                                .hover(|s| s.bg(rgba(0xFF4E4538)))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .child(icons::icon(
                                                    icons::TRASH,
                                                    12.0,
                                                    TEXT_DIM,
                                                )),
                                        )
                                    })
                            })),
                    )
                    .child(
                        div()
                            .id("ws-pop-create")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_new.update(cx, |s, cx| {
                                    s.create_quick_workspace(cx);
                                    s.workspaces_popup_open = false;
                                });
                            })
                            .h(px(32.0))
                            .rounded(px(9.0))
                            .bg(rgb(BG_PILL))
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .cursor_pointer()
                            .child(icons::icon(icons::PLUS, 13.0, TEXT_MUTED))
                            .child("Nuevo espacio"),
                    ),
            )
            .into_any_element()
    }
}

/// Floating Settings (`Ajustes`) popup opened from the custom ZynkN icon button.
pub struct SettingsPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl SettingsPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for SettingsPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_settings_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (
            accent_enum,
            auto_sleep,
            max_bg,
            show_bm,
            show_ram,
            fav_count,
            theme_mode,
            translate_lang,
            app_icon,
            sync_email,
            sync_signed_in,
            sync_revision,
            compact_mode,
        ) = shell_entity.read_with(cx, |s, _| {
            let tm = s
                .state
                .active_tab()
                .map(|t| t.theme_mode)
                .unwrap_or_default();
            (
                s.current_accent_color(),
                s.auto_sleep_enabled,
                s.max_live_bg_tabs,
                s.bookmarks_open,
                s.show_ram_pill,
                s.favicon_cache.len(),
                tm,
                s.translate_lang,
                s.app_icon_image.clone(),
                s.sync_email.clone(),
                !s.sync_token.is_empty(),
                s.sync_revision,
                s.compact_mode,
            )
        });
        let accent = accent_enum.hex();
        let account_initial = sync_email
            .trim()
            .chars()
            .next()
            .map(|c| c.to_ascii_uppercase().to_string())
            .unwrap_or_else(|| "Z".to_string());

        let sh_close = self.shell.clone();
        let sh_account = self.shell.clone();
        let sh_sleep = self.shell.clone();
        let sh_compact = self.shell.clone();
        let sh_bm = self.shell.clone();
        let sh_ram = self.shell.clone();
        let sh_dt = self.shell.clone();
        let sh_fav = self.shell.clone();
        let sh_home = self.shell.clone();
        let sh_theme = self.shell.clone();
        let sh_tr = self.shell.clone();

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded(px(16.0))
                    .bg(rgba(0x171920FA))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(11.0))
                    .overflow_hidden()
                    // Header with real custom ZynkN star-Z logo
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(9.0))
                                    .child(
                                        img(ImageSource::Image(app_icon))
                                            .w(px(26.0))
                                            .h(px(26.0))
                                            .rounded(px(7.0))
                                            .object_fit(ObjectFit::Contain),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Ajustes de ZynkN"),
                                    ),
                            )
                            .child(popup_close_btn("set-close", sh_close, |s| {
                                s.settings_popup_open = false;
                            })),
                    )
                    // Full-width horizontal Account Hub banner card
                    .child(
                        div()
                            .id("set-account-banner")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_account.update(cx, |s, cx| {
                                    s.settings_popup_open = false;
                                    s.settings_page = Some(crate::settings_view::SettingsSection::Sync);
                                    cx.notify();
                                });
                            })
                            .w_full()
                            .p(px(10.0))
                            .rounded(px(12.0))
                            .bg(rgba(if sync_signed_in {
                                0x34D39914
                            } else {
                                (accent << 8) | 0x16
                            }))
                            .border_1()
                            .border_color(rgba(if sync_signed_in {
                                0x34D39944
                            } else {
                                (accent << 8) | 0x38
                            }))
                            .hover(|s| s.bg(rgba(0xFFFFFF12)))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .cursor_pointer()
                            .child(
                                div()
                                    .w(px(34.0))
                                    .h(px(34.0))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(rgb(if sync_signed_in { 0x34D399 } else { accent }))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(if sync_signed_in {
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(0x0E0F12))
                                            .child(account_initial)
                                            .into_any_element()
                                    } else {
                                        icons::icon(icons::USER, 16.0, 0x0E0F12).into_any_element()
                                    }),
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
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child(if sync_signed_in {
                                                sync_email.clone()
                                            } else {
                                                "Cuenta ZynkN".to_string()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .text_xs()
                                            .text_color(rgb(if sync_signed_in {
                                                0x34D399
                                            } else {
                                                TEXT_MUTED
                                            }))
                                            .child(if sync_signed_in {
                                                format!("Sync activo · rev {sync_revision}")
                                            } else {
                                                "Iniciar sesión · Account Hub".to_string()
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .px(px(9.0))
                                    .py(px(4.0))
                                    .rounded(px(7.0))
                                    .bg(rgba(0xFFFFFF14))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .child(if sync_signed_in { "Abrir" } else { "Entrar" }),
                            ),
                    )
                    // Accent color picker
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_MUTED))
                                    .child("Color de acento"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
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
                                            let selected = c == accent_enum;
                                            let sh = self.shell.clone();
                                            div()
                                                .id(SharedString::from(format!(
                                                    "set-accent-{:x}",
                                                    c.hex()
                                                )))
                                                .on_mouse_down(
                                                    MouseButton::Left,
                                                    move |_, _, cx| {
                                                        let _ = sh.update(cx, |s, cx| {
                                                            s.set_workspace_accent(c, cx);
                                                        });
                                                    },
                                                )
                                                .w(px(26.0))
                                                .h(px(26.0))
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
                                                    el.child(icons::icon(
                                                        icons::CHECK,
                                                        13.0,
                                                        0x0E0F12,
                                                    ))
                                                })
                                        }),
                                    ),
                            ),
                    )
                    // Toggles
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(settings_toggle_row(
                                "set-toggle-sleep",
                                "Auto-sleep de pestañas inactivas",
                                auto_sleep,
                                accent,
                                move |cx| {
                                    let _ = sh_sleep.update(cx, |s, cx| {
                                        s.auto_sleep_enabled = !s.auto_sleep_enabled;
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(settings_toggle_row(
                                "set-toggle-bm",
                                "Mostrar barra de marcadores",
                                show_bm,
                                accent,
                                move |cx| {
                                    let _ = sh_bm.update(cx, |s, cx| {
                                        s.bookmarks_open = !s.bookmarks_open;
                                        s.last_anim_tick = std::time::Instant::now();
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(settings_toggle_row(
                                "set-toggle-ram",
                                "Mostrar contador de RAM arriba",
                                show_ram,
                                accent,
                                move |cx| {
                                    let _ = sh_ram.update(cx, |s, cx| {
                                        s.show_ram_pill = !s.show_ram_pill;
                                        cx.notify();
                                    });
                                },
                            ))
                            .child(settings_toggle_row(
                                "set-toggle-compact",
                                "Modo compacto (ocultar barra)",
                                compact_mode,
                                accent,
                                move |cx| {
                                    let _ = sh_compact.update(cx, |s, cx| {
                                        s.compact_mode = !s.compact_mode;
                                        s.compact_revealed = false;
                                        cx.notify();
                                    });
                                },
                            )),
                    )
                    // Page tools card: direct Theme selector + Translator + Split View
                    .child(
                        div()
                            .rounded(px(11.0))
                            .bg(rgb(BG_PANEL))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .p(px(9.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_MUTED))
                                            .child("Página actual"),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(TEXT_DIM))
                                            .child(format!("Idioma: {}", lang_display_name(translate_lang))),
                                    ),
                            )
                            // Direct segmented Web Theme picker (Auto | Oscuro | Claro)
                            .child(
                                div()
                                    .flex()
                                    .gap(px(4.0))
                                    .p(px(3.0))
                                    .rounded(px(8.0))
                                    .bg(rgba(0x00000044))
                                    .children(
                                        [
                                            (PageThemeMode::Auto, icons::CONTRAST, "Auto"),
                                            (PageThemeMode::Dark, icons::MOON, "Oscuro"),
                                            (PageThemeMode::Light, icons::SUN, "Claro"),
                                        ]
                                        .into_iter()
                                        .map(|(mode, ico, label)| {
                                            let active = theme_mode == mode;
                                            let sh = sh_theme.clone();
                                            div()
                                                .id(SharedString::from(format!("set-tm-{label}")))
                                                .flex_1()
                                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                    let _ = sh.update(cx, |s, cx| {
                                                        s.set_active_page_theme(mode, cx);
                                                    });
                                                })
                                                .h(px(24.0))
                                                .rounded(px(6.0))
                                                .bg(if active {
                                                    rgba((accent << 8) | 0x42)
                                                } else {
                                                    rgba(0x00000000)
                                                })
                                                .hover(|s| s.bg(rgba((accent << 8) | 0x26)))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .gap(px(4.0))
                                                .text_xs()
                                                .font_weight(if active {
                                                    FontWeight::SEMIBOLD
                                                } else {
                                                    FontWeight::NORMAL
                                                })
                                                .text_color(rgb(if active {
                                                    TEXT_PRIMARY
                                                } else {
                                                    TEXT_MUTED
                                                }))
                                                .cursor_pointer()
                                                .child(icons::icon(
                                                    ico,
                                                    11.5,
                                                    if active { accent } else { TEXT_DIM },
                                                ))
                                                .child(label)
                                        }),
                                    ),
                            )
                            // Direct Translate + Translator panel + Split view row
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .id("set-tr-now")
                                            .flex_1()
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = sh_tr.update(cx, |s, cx| {
                                                    s.settings_popup_open = false;
                                                    s.translate_popup_open = true;
                                                    s.start_in_place_translate_active(cx);
                                                });
                                            })
                                            .h(px(28.0))
                                            .rounded(px(7.0))
                                            .bg(rgba((accent << 8) | 0x33))
                                            .hover(|s| s.bg(rgba((accent << 8) | 0x55)))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .gap(px(5.0))
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .cursor_pointer()
                                            .child(icons::icon(icons::LANGUAGES, 12.5, accent))
                                            .child("Traducir pantalla"),
                                    )
                                    .child(
                                        div()
                                            .id("set-tr-open")
                                            .on_mouse_down(MouseButton::Left, {
                                                let sh = self.shell.clone();
                                                move |_, _, cx| {
                                                    let _ = sh.update(cx, |s, cx| {
                                                        s.settings_popup_open = false;
                                                        s.translate_popup_open = true;
                                                        cx.notify();
                                                    });
                                                }
                                            })
                                            .h(px(28.0))
                                            .px(px(9.0))
                                            .rounded(px(7.0))
                                            .bg(rgb(BG_PILL))
                                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_xs()
                                            .text_color(rgb(TEXT_MUTED))
                                            .cursor_pointer()
                                            .child("Idioma"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("set-split-toggle")
                                    .on_mouse_down(MouseButton::Left, {
                                        let sh = self.shell.clone();
                                        move |_, _, cx| {
                                            let _ = sh.update(cx, |s, cx| {
                                                s.settings_popup_open = false;
                                                s.toggle_split_view_pub(cx);
                                            });
                                        }
                                    })
                                    .h(px(26.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(BG_PILL))
                                    .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(6.0))
                                    .text_xs()
                                    .text_color(rgb(TEXT_MUTED))
                                    .cursor_pointer()
                                    .child(icons::icon(icons::SPLIT_VIEW, 12.5, TEXT_MUTED))
                                    .child("Alternar pantalla dividida"),
                            ),
                    )
                    // Max live background tabs selector
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_MUTED))
                                    .child("Límite de pestañas vivas en 2.º plano"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .children([3usize, 5, 8, 12].into_iter().map(|cap| {
                                        let active = max_bg == cap;
                                        let sh = self.shell.clone();
                                        div()
                                            .id(SharedString::from(format!("set-cap-{cap}")))
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = sh.update(cx, |s, cx| {
                                                    s.max_live_bg_tabs = cap;
                                                    s.enforce_live_tab_cap();
                                                    cx.notify();
                                                });
                                            })
                                            .flex_1()
                                            .h(px(26.0))
                                            .rounded(px(7.0))
                                            .bg(if active {
                                                rgb(accent)
                                            } else {
                                                rgb(BG_PILL)
                                            })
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
                    )
                    // Compact Zoom row inside Z menu (#16)
                    .child({
                        let sh_zm = self.shell.clone();
                        let sh_zr = self.shell.clone();
                        let sh_zp = self.shell.clone();
                        let zpct = self.shell.upgrade().map(|e| e.read(cx).current_zoom_pct()).unwrap_or(100);
                        div()
                            .w_full()
                            .h(px(30.0))
                            .px(px(8.0))
                            .rounded(px(8.0))
                            .bg(rgb(BG_PANEL))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_xs().text_color(rgb(TEXT_MUTED)).child("Zoom"))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .id("set-zoom-out")
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = sh_zm.update(cx, |s, cx| s.adjust_zoom(-1, cx));
                                            })
                                            .w(px(24.0))
                                            .h(px(22.0))
                                            .rounded(px(5.0))
                                            .bg(rgb(BG_PILL))
                                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_xs()
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .cursor_pointer()
                                            .child("−"),
                                    )
                                    .child(
                                        div()
                                            .id("set-zoom-reset")
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = sh_zr.update(cx, |s, cx| s.reset_zoom(cx));
                                            })
                                            .min_w(px(42.0))
                                            .h(px(22.0))
                                            .px(px(4.0))
                                            .rounded(px(5.0))
                                            .hover(|s| s.bg(rgb(BG_PILL)))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .cursor_pointer()
                                            .child(format!("{zpct}%")),
                                    )
                                    .child(
                                        div()
                                            .id("set-zoom-in")
                                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                                let _ = sh_zp.update(cx, |s, cx| s.adjust_zoom(1, cx));
                                            })
                                            .w(px(24.0))
                                            .h(px(22.0))
                                            .rounded(px(5.0))
                                            .bg(rgb(BG_PILL))
                                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_xs()
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .cursor_pointer()
                                            .child("+"),
                                    ),
                            )
                    })
                    // Action buttons
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("set-open-onboarding")
                                    .flex_1()
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = sh_home.update(cx, |s, cx| {
                                            s.settings_popup_open = false;
                                            s.open_onboarding_page(cx);
                                        });
                                    })
                                    .h(px(30.0))
                                    .rounded(px(8.0))
                                    .bg(rgba((accent << 8) | 0x26))
                                    .hover(|s| s.bg(rgba((accent << 8) | 0x45)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .child(icons::icon(icons::SPARKLES, 12.5, accent))
                                    .child("Onboarding"),
                            )
                            .child(
                                div()
                                    .id("set-open-devtools")
                                    .flex_1()
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = sh_dt.update(cx, |s, cx| {
                                            s.settings_popup_open = false;
                                            s.toggle_devtools(cx);
                                        });
                                    })
                                    .h(px(30.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(BG_PILL))
                                    .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .text_color(rgb(TEXT_PRIMARY))
                                    .cursor_pointer()
                                    .child(icons::icon(icons::CODE_DEVTOOLS, 13.0, TEXT_MUTED))
                                    .child("DevTools"),
                            ),
                    )
                    .child(
                        div()
                            .id("set-clear-favs")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_fav.update(cx, |s, cx| {
                                    s.clear_favicon_cache(cx);
                                });
                            })
                            .h(px(28.0))
                            .rounded(px(8.0))
                            .bg(rgb(BG_PANEL))
                            .hover(|s| s.bg(rgb(BG_PILL)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .cursor_pointer()
                            .child(format!("Limpiar caché de iconos ({fav_count})")),
                    )
                    .child(
                        div()
                            .id("set-open-full-settings")
                            .on_mouse_down(MouseButton::Left, {
                                let sh = self.shell.clone();
                                move |_, _, cx| {
                                    let _ = sh.update(cx, |s, cx| {
                                        s.settings_popup_open = false;
                                        s.open_settings_section(
                                            crate::settings_view::SettingsSection::General,
                                            cx,
                                        );
                                    });
                                }
                            })
                            .h(px(30.0))
                            .rounded(px(8.0))
                            .bg(rgba((accent << 8) | 0x26))
                            .hover(|s| s.bg(rgba((accent << 8) | 0x45)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(TEXT_PRIMARY))
                            .cursor_pointer()
                            .child(icons::icon(icons::SETTINGS, 13.0, accent))
                            .child("Ajustes completos, Extensiones y Privacidad"),
                    )
                    .child(
                        div()
                            .pt(px(4.0))
                            .border_t_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .text_xs()
                            .text_color(rgb(TEXT_DIM))
                            .child(format!(
                                "Sesión y ajustes se guardan automáticamente · {}",
                                zynkn_engine::active_engine_label()
                            )),
                    ),
            )
            .into_any_element()
    }
}

fn popup_close_btn(
    id: &'static str,
    shell: WeakEntity<ZynknShell>,
    on_close: impl Fn(&mut ZynknShell) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = shell.update(cx, |s, cx| {
                on_close(s);
                cx.notify();
            });
        })
        .w(px(22.0))
        .h(px(22.0))
        .rounded(px(6.0))
        .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(icons::icon(icons::CLOSE_X, 12.0, TEXT_DIM))
}

fn settings_toggle_row(
    id: &'static str,
    label: &'static str,
    on: bool,
    accent: u32,
    on_toggle: impl Fn(&mut App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            on_toggle(cx);
        })
        .h(px(26.0))
        .px(px(6.0))
        .rounded(px(7.0))
        .hover(|s| s.bg(rgba(0xFFFFFF08)))
        .flex()
        .items_center()
        .justify_between()
        .cursor_pointer()
        .child(div().text_xs().text_color(rgb(TEXT_PRIMARY)).child(label))
        .child(
            div()
                .w(px(30.0))
                .h(px(16.0))
                .rounded_full()
                .bg(if on { rgb(accent) } else { rgb(BG_PILL_HOVER) })
                .p(px(2.0))
                .flex()
                .items_center()
                .when(on, |el| el.justify_end())
                .child(div().w(px(12.0)).h(px(12.0)).rounded_full().bg(rgb(0xFFFFFF))),
        )
}

/// Redesigned Extensions popup synced with all 6 live themes, unique colored SVG badges,
/// site-scoped grouping ("Activas en este sitio" vs "Otras instaladas"), and 1-click Store link.
pub struct ExtensionsPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl ExtensionsPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for ExtensionsPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_ext_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (exts, disabled, accent, pal, active_url, theme_slug) =
            shell_entity.read_with(cx, |s, _| {
                let (_, _, accent, _) = s.current_workspace();
                let url = s
                    .state
                    .active_tab()
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                let slug = match s.theme_preset {
                    zynkn_core::ThemePreset::ObsidianOled => "oled",
                    zynkn_core::ThemePreset::NordAurora => "nord",
                    zynkn_core::ThemePreset::CatppuccinMocha => "catppuccin",
                    zynkn_core::ThemePreset::SolarizedDaylight => "daylight",
                    zynkn_core::ThemePreset::CyberViolet => "cyber",
                    zynkn_core::ThemePreset::MidnightCosmic => "midnight",
                };
                (
                    s.extensions.clone(),
                    s.disabled_extensions.clone(),
                    accent,
                    s.effective_palette(),
                    url,
                    slug,
                )
            });

        let mut on_site = Vec::new();
        let mut others = Vec::new();
        for ext in exts {
            let matches_here = !active_url.is_empty()
                && ext
                    .manifest
                    .matches
                    .iter()
                    .any(|p| zynkn_engine::extensions::url_matches_pattern(&active_url, p));
            if matches_here && (active_url.starts_with("http://") || active_url.starts_with("https://")) {
                on_site.push(ext);
            } else {
                others.push(ext);
            }
        }
        let total_exts = on_site.len() + others.len();
        let bg_pop = if pal.is_light {
            rgba((pal.bg_panel << 8) | 0xFC)
        } else {
            rgba((pal.bg_panel << 8) | 0xFA)
        };
        let sh_store = self.shell.clone();
        let sh_manage = self.shell.clone();
        let sh_close = self.shell.clone();

        let render_row = |ext: zynkn_engine::extensions::LoadedExtension,
                          is_here: bool,
                          sh: WeakEntity<ZynknShell>| {
            let eid = ext.manifest.id.clone();
            let enabled = !disabled.contains(&eid);
            let ext_color = icons::parse_hex_color(&ext.manifest.accent, accent);
            let ico_svg = icons::ext_icon_data(&ext.manifest.icon);
            let popup_url = ext.manifest.popup.as_ref().map(|rel| {
                let norm = ext.dir.join(rel).to_string_lossy().replace('\\', "/");
                format!(
                    "file:///{norm}?theme={theme_slug}&accent=%23{:06x}",
                    ext_color
                )
            });
            let sh_tog = sh.clone();
            let sh_open = sh.clone();
            let eid_tog = eid.clone();
            let name = ext.manifest.name.clone();
            let name_open = name.clone();
            let sub = if !ext.manifest.category.is_empty() {
                ext.manifest.category.clone()
            } else {
                format!("v{}", ext.manifest.version)
            };

            div()
                .w_full()
                .px(px(8.0))
                .py(px(7.0))
                .rounded(px(10.0))
                .bg(rgb(pal.bg_address_bar))
                .border_1()
                .border_color(rgb(pal.border_subtle))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(28.0))
                        .h(px(28.0))
                        .flex_shrink_0()
                        .rounded(px(8.0))
                        .bg(rgba((ext_color << 8) | if enabled { 0x2E } else { 0x16 }))
                        .border_1()
                        .border_color(rgba((ext_color << 8) | if enabled { 0x60 } else { 0x26 }))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icons::icon(ico_svg, 14.0, if enabled { ext_color } else { pal.text_dim })),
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
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if enabled {
                                            pal.text_primary
                                        } else {
                                            pal.text_dim
                                        }))
                                        .truncate()
                                        .child(name),
                                )
                                .when(is_here && enabled, |d| {
                                    d.child(
                                        div()
                                            .w(px(5.0))
                                            .h(px(5.0))
                                            .rounded_full()
                                            .bg(rgb(0x34D399)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(rgb(pal.text_dim))
                                .truncate()
                                .child(sub),
                        ),
                )
                .when(popup_url.is_some() && enabled, |el| {
                    let pu = popup_url.unwrap_or_default();
                    el.child(
                        div()
                            .id(SharedString::from(format!("ext-open-{eid}")))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_open.update(cx, |s, cx| {
                                    s.extensions_popup_open = false;
                                    s.open_extension_popup_panel(&name_open, &pu, cx);
                                });
                            })
                            .h(px(23.0))
                            .px(px(8.0))
                            .rounded(px(6.0))
                            .bg(rgba((ext_color << 8) | 0x26))
                            .hover(|s| s.bg(rgba((ext_color << 8) | 0x46)))
                            .border_1()
                            .border_color(rgba((ext_color << 8) | 0x42))
                            .flex()
                            .items_center()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(pal.text_primary))
                            .cursor_pointer()
                            .child("Abrir"),
                    )
                })
                .child(
                    div()
                        .id(SharedString::from(format!("ext-tog-{eid}")))
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            let _ = sh_tog.update(cx, |s, cx| {
                                s.toggle_extension(&eid_tog, cx);
                            });
                        })
                        .w(px(30.0))
                        .h(px(16.0))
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
                        .child(div().w(px(12.0)).h(px(12.0)).rounded_full().bg(rgb(0xFFFFFF))),
                )
        };

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded(px(15.0))
                    .bg(bg_pop)
                    .border_1()
                    .border_color(rgb(pal.border_strong))
                    .p(px(11.0))
                    .flex()
                    .flex_col()
                    .gap(px(9.0))
                    .overflow_hidden()
                    // Header
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .child(icons::icon(icons::PUZZLE, 15.0, accent))
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(pal.text_primary))
                                            .child("Extensiones"),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(1.0))
                                            .rounded_full()
                                            .bg(rgba((accent << 8) | 0x24))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(accent))
                                            .child(format!("{total_exts}")),
                                    ),
                            )
                            .child(popup_close_btn("ext-pop-close", sh_close, |s| {
                                s.extensions_popup_open = false;
                            })),
                    )
                    // Grouped scrollable list
                    .child(
                        div()
                            .id("ext-pop-list")
                            .flex_1()
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .when(!on_site.is_empty(), |el| {
                                el.child(
                                    div()
                                        .px(px(3.0))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0x34D399))
                                        .child("Activas en este sitio"),
                                )
                                .children(
                                    on_site
                                        .into_iter()
                                        .map(|e| render_row(e, true, self.shell.clone())),
                                )
                            })
                            .when(!others.is_empty(), |el| {
                                el.child(
                                    div()
                                        .px(px(3.0))
                                        .pt(px(4.0))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(pal.text_dim))
                                        .child(if total_exts == others.len() {
                                            "Instaladas"
                                        } else {
                                            "Otras instaladas"
                                        }),
                                )
                                .children(
                                    others
                                        .into_iter()
                                        .map(|e| render_row(e, false, self.shell.clone())),
                                )
                            }),
                    )
                    // Footer actions: Store + Manage
                    .child(
                        div()
                            .flex_shrink_0()
                            .pt(px(6.0))
                            .border_t_1()
                            .border_color(rgb(pal.border_subtle))
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("ext-pop-store")
                                    .flex_1()
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = sh_store.update(cx, |s, cx| {
                                            s.extensions_popup_open = false;
                                            s.open_extensions_store(cx);
                                        });
                                    })
                                    .h(px(30.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(accent))
                                    .hover(|s| s.opacity(0.92))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(if pal.is_light { 0xFFFFFF } else { 0x0B0C12 }))
                                    .cursor_pointer()
                                    .child(icons::icon(
                                        icons::SPARKLES,
                                        12.0,
                                        if pal.is_light { 0xFFFFFF } else { 0x0B0C12 },
                                    ))
                                    .child("Tienda (20)"),
                            )
                            .child(
                                div()
                                    .id("ext-pop-manage")
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = sh_manage.update(cx, |s, cx| {
                                            s.extensions_popup_open = false;
                                            s.ext_tab = 0;
                                            s.open_settings_section(
                                                crate::settings_view::SettingsSection::Extensions,
                                                cx,
                                            );
                                        });
                                    })
                                    .h(px(30.0))
                                    .px(px(12.0))
                                    .rounded(px(8.0))
                                    .bg(rgb(pal.bg_pill))
                                    .hover(|s| s.bg(rgb(pal.bg_pill_hover)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .text_color(rgb(pal.text_primary))
                                    .cursor_pointer()
                                    .child("Gestionar"),
                            ),
                    ),
            )
            .into_any_element()
    }
}

pub struct DownloadsPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl DownloadsPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for DownloadsPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_downloads_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (downloads, accent) = shell_entity.read_with(cx, |s, _| {
            let (_, _, accent, _) = s.current_workspace();
            (s.downloads.clone(), accent)
        });
        let sh_close = self.shell.clone();
        let sh_all = self.shell.clone();
        let sh_dir = self.shell.clone();

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded(px(16.0))
                    .bg(rgba(0x171920FA))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .child(icons::icon(icons::DOWNLOAD, 14.0, accent))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Descargas"),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .id("dlp-folder")
                                            .on_mouse_down(MouseButton::Left, move |_, _, _| {
                                                let _ = sh_dir;
                                                crate::settings_view::open_path_in_shell(
                                                    &crate::settings_view::default_downloads_dir_str(),
                                                );
                                            })
                                            .w(px(22.0))
                                            .h(px(22.0))
                                            .rounded(px(6.0))
                                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .child(icons::icon(icons::FOLDER_OPEN, 12.5, TEXT_MUTED)),
                                    )
                                    .child(popup_close_btn("dlp-close", sh_close, |s| {
                                        s.downloads_popup_open = false;
                                    })),
                            ),
                    )
                    .when(downloads.is_empty(), |el| {
                        el.child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap(px(8.0))
                                .text_xs()
                                .text_color(rgb(TEXT_DIM))
                                .child(icons::icon(icons::DOWNLOAD, 14.0, TEXT_DIM))
                                .child("No hay descargas todavía"),
                        )
                    })
                    .when(!downloads.is_empty(), |el| {
                        el.child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .gap(px(5.0))
                                .overflow_hidden()
                                .children(downloads.into_iter().rev().take(5).map(|dl| {
                                    let id = dl.id;
                                    let pct = if dl.total_bytes > 0 {
                                        (dl.received_bytes as f32 / dl.total_bytes as f32)
                                            .clamp(0.0, 1.0)
                                    } else if dl.is_complete {
                                        1.0
                                    } else {
                                        0.0
                                    };
                                    let fp = dl.full_path.clone();
                                    let sh_c = self.shell.clone();
                                    div()
                                        .p(px(8.0))
                                        .rounded(px(9.0))
                                        .bg(rgb(BG_PANEL))
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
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
                                                        .child(dl.file_name.clone()),
                                                )
                                                .when(dl.is_in_progress, |r| {
                                                    r.child(
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "dlx-{id}"
                                                            )))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, cx| {
                                                                    let _ = sh_c.update(
                                                                        cx,
                                                                        |s, cx| {
                                                                            s.cancel_download_now(
                                                                                id, cx,
                                                                            );
                                                                        },
                                                                    );
                                                                },
                                                            )
                                                            .w(px(20.0))
                                                            .h(px(20.0))
                                                            .rounded(px(5.0))
                                                            .hover(|s| s.bg(rgba(0xF8717133)))
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .cursor_pointer()
                                                            .child(icons::icon(
                                                                icons::CLOSE_X,
                                                                11.0,
                                                                0xF87171,
                                                            )),
                                                    )
                                                })
                                                .when(dl.is_complete, |r| {
                                                    r.child(
                                                        div()
                                                            .id(SharedString::from(format!(
                                                                "dlo-{id}"
                                                            )))
                                                            .on_mouse_down(
                                                                MouseButton::Left,
                                                                move |_, _, _| {
                                                                    crate::settings_view::open_path_in_shell(&fp);
                                                                },
                                                            )
                                                            .px(px(6.0))
                                                            .py(px(2.0))
                                                            .rounded(px(5.0))
                                                            .bg(rgba((accent << 8) | 0x33))
                                                            .text_xs()
                                                            .text_color(rgb(TEXT_PRIMARY))
                                                            .cursor_pointer()
                                                            .child("Abrir"),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(rgb(TEXT_DIM))
                                                .child(crate::settings_view::format_download_status(&dl)),
                                        )
                                        .when(dl.is_in_progress, |c| {
                                            c.child(
                                                div()
                                                    .w_full()
                                                    .h(px(3.0))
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
                                        })
                                }),
                        ))
                    })
                    .child(
                        div()
                            .flex_shrink_0()
                            .id("dlp-open-full")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_all.update(cx, |s, cx| {
                                    s.downloads_popup_open = false;
                                    s.open_settings_section(
                                        crate::settings_view::SettingsSection::Downloads,
                                        cx,
                                    );
                                });
                            })
                            .h(px(28.0))
                            .rounded(px(8.0))
                            .bg(rgb(BG_PILL))
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_xs()
                            .text_color(rgb(TEXT_MUTED))
                            .cursor_pointer()
                            .child("Ver todas las descargas"),
                    ),
            )
            .into_any_element()
    }
}

/// Sleek floating vertical Dock capsule on the left edge (Opera GX-style quick apps + tools).
pub struct DockPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl DockPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

/// Tiny fixed-size pull-tab shown on the left edge when the Dock is collapsed (never resized!).
pub struct DockEdgePopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl DockEdgePopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for DockEdgePopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_dock_edge_hwnd);
        let accent = self
            .shell
            .upgrade()
            .map(|e| e.read_with(cx, |s, _| s.current_workspace().2))
            .unwrap_or(0xE06C75);
        div()
            .size_full()
            .overflow_hidden()
            .bg(rgba(0x00000000))
            .flex()
            .items_center()
            .justify_start()
            .child(
                div()
                    .ml(px(2.0))
                    .w(px(5.0))
                    .h(px(68.0))
                    .rounded_full()
                    .bg(rgba(0xFFFFFF4A))
                    .border_1()
                    .border_color(rgba((accent << 8) | 0x70)),
            )
            .into_any_element()
    }
}

impl Render for DockPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_dock_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (apps, favicons, accent, active_url, side_url) = shell_entity.read_with(cx, |s, _| {
            let (_, _, accent, _) = s.current_workspace();
            let cur = s
                .state
                .active_tab()
                .map(|t| t.url.clone())
                .unwrap_or_default();
            let sp = s
                .side_panel_tab
                .and_then(|id| s.state.tabs.iter().find(|t| t.id == id))
                .map(|t| t.url.clone())
                .unwrap_or_default();
            (s.dock_apps.clone(), s.favicon_cache.clone(), accent, cur, sp)
        });

        let sh_media = self.shell.clone();
        let sh_ext = self.shell.clone();
        let sh_set = self.shell.clone();
        let sh_pin = self.shell.clone();

        let can_pin = active_url.starts_with("http://") || active_url.starts_with("https://");

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded(px(15.0))
                    .bg(rgba(0x13141AFA))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .py(px(7.0))
                    .px(px(6.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(5.0))
                    .overflow_hidden()
                    .children(apps.into_iter().enumerate().map(|(i, app)| {
                        let domain = extract_domain(&app.url).to_lowercase();
                        let fav = favicons.get(&domain).cloned();
                        let is_open_side = !side_url.is_empty()
                            && extract_domain(&side_url).to_lowercase() == domain;
                        let url = app.url.clone();
                        let label_for_open = app.label.clone();
                        let color = app.color;
                        let letter = app
                            .label
                            .chars()
                            .next()
                            .unwrap_or('•')
                            .to_uppercase()
                            .to_string();
                        let sh = self.shell.clone();
                        let sh_rm = self.shell.clone();
                        div()
                            .id(SharedString::from(format!("dock-app-{i}")))
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh.update(cx, |s, cx| {
                                    s.toggle_side_panel_app(&label_for_open, &url, cx);
                                });
                            })
                            .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                                let _ = sh_rm.update(cx, |s, cx| {
                                    s.remove_dock_app(i, cx);
                                });
                            })
                            .w(px(34.0))
                            .h(px(34.0))
                            .flex_shrink_0()
                            .rounded(px(10.0))
                            .bg(if is_open_side {
                                rgba((color << 8) | 0x42)
                            } else {
                                rgba(0xFFFFFF08)
                            })
                            .border_1()
                            .border_color(if is_open_side {
                                rgba((color << 8) | 0xBB)
                            } else {
                                rgba(0x00000000)
                            })
                            .hover(|s| s.bg(rgba((color << 8) | 0x2E)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(if let Some(img_arc) = fav {
                                img(ImageSource::Image(img_arc))
                                    .w(px(18.0))
                                    .h(px(18.0))
                                    .rounded(px(4.0))
                                    .object_fit(ObjectFit::Contain)
                                    .into_any_element()
                            } else {
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(color))
                                    .child(letter)
                                    .into_any_element()
                            })
                    }))
                    .child(
                        div()
                            .id("dock-pin-cur")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_pin.update(cx, |s, cx| {
                                    if can_pin {
                                        s.pin_active_tab_to_dock(cx);
                                    } else {
                                        s.open_settings_section(
                                            crate::settings_view::SettingsSection::Dock,
                                            cx,
                                        );
                                    }
                                });
                            })
                            .w(px(34.0))
                            .h(px(26.0))
                            .flex_shrink_0()
                            .rounded(px(8.0))
                            .hover(|s| s.bg(rgba(0xFFFFFF18)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(
                                icons::PLUS,
                                13.0,
                                if can_pin { TEXT_PRIMARY } else { TEXT_MUTED },
                            )),
                    )
                    .child(div().w(px(22.0)).h(px(1.0)).my(px(2.0)).bg(rgb(BORDER_SUBTLE)))
                    .child(
                        div()
                            .id("dock-media")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_media.update(cx, |s, cx| {
                                    s.toggle_media_popup_from_dock(cx);
                                });
                            })
                            .w(px(34.0))
                            .h(px(30.0))
                            .flex_shrink_0()
                            .rounded(px(9.0))
                            .hover(|s| s.bg(rgba(0xFFFFFF12)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(icons::MEDIA_LIST, 14.0, TEXT_MUTED)),
                    )
                    .child(
                        div()
                            .id("dock-exts")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_ext.update(cx, |s, cx| {
                                    s.open_settings_section(
                                        crate::settings_view::SettingsSection::Extensions,
                                        cx,
                                    );
                                });
                            })
                            .w(px(34.0))
                            .h(px(30.0))
                            .flex_shrink_0()
                            .rounded(px(9.0))
                            .hover(|s| s.bg(rgba(0xFFFFFF12)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(icons::PUZZLE, 14.0, TEXT_MUTED)),
                    )
                    .child(
                        div()
                            .id("dock-settings")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_set.update(cx, |s, cx| {
                                    s.open_settings_section(
                                        crate::settings_view::SettingsSection::General,
                                        cx,
                                    );
                                });
                            })
                            .w(px(34.0))
                            .h(px(30.0))
                            .flex_shrink_0()
                            .rounded(px(9.0))
                            .hover(|s| s.bg(rgba(0xFFFFFF12)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(icons::SETTINGS, 14.0, accent)),
                    ),
            )
            .into_any_element()
    }
}

/// Sleek header bar floating right above the open Dock Side Web-Panel.
pub struct SidePanelHeaderPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl SidePanelHeaderPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for SidePanelHeaderPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_side_panel_header_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let Some((tid, title, url, fav, accent, is_glance, is_ext)) = shell_entity.read_with(cx, |s, _| {
            let tid = s.side_panel_tab?;
            let tab = s.state.tabs.iter().find(|t| t.id == tid)?;
            let dom = extract_domain(&tab.url).to_lowercase();
            let fav = s.favicon_cache.get(&dom).cloned();
            let (_, _, accent, _) = s.current_workspace();
            let ext_mode = s.ext_popup_active || tab.url.to_ascii_lowercase().ends_with("/popup.html");
            let disp_title = if ext_mode && (tab.title.eq_ignore_ascii_case("popup.html") || tab.title.trim().is_empty()) {
                tab.url
                    .replace('\\', "/")
                    .rsplit('/')
                    .nth(1)
                    .map(|slug| slug.replace('-', " "))
                    .unwrap_or_else(|| "Extensión".to_string())
            } else {
                tab.title.clone()
            };
            Some((tid, disp_title, tab.url.clone(), fav, accent, s.glance_active, ext_mode))
        }) else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };

        let sh_rl = self.shell.clone();
        let sh_resize = self.shell.clone();
        let sh_pop = self.shell.clone();
        let sh_close = self.shell.clone();
        let url_open = url.clone();

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded_t(px(12.0))
                    .bg(rgba(0x171920FC))
                    .border_t_1()
                    .border_l_1()
                    .border_r_1()
                    .border_color(rgb(BORDER_STRONG))
                    .px(px(10.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .when(is_glance, |el| {
                        el.child(
                            div()
                                .flex_shrink_0()
                                .px(px(6.0))
                                .py(px(1.5))
                                .rounded_full()
                                .bg(rgba((accent << 8) | 0x33))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(accent))
                                .child("Glance"),
                        )
                    })
                    .child(if is_ext {
                        icons::icon(icons::PUZZLE, 13.5, accent).into_any_element()
                    } else {
                        favicon_element(fav, 14.0, accent)
                    })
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
                            .child(title),
                    )
                    .child(
                        div()
                            .id("sp-reload")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_rl.update(cx, |s, _| s.engine.reload(tid));
                            })
                            .w(px(22.0))
                            .h(px(22.0))
                            .rounded(px(6.0))
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(icons::REFRESH, 12.0, TEXT_MUTED)),
                    )
                    .when(!is_glance, |el| {
                        el.child(
                            div()
                                .id("sp-drag-resize")
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    let _ = sh_resize.update(cx, |s, _| {
                                        s.resizing_side_panel = true;
                                    });
                                })
                                .h(px(22.0))
                                .px(px(6.0))
                                .rounded(px(6.0))
                                .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_xs()
                                .text_color(rgb(TEXT_MUTED))
                                .cursor_col_resize()
                                .child("⋮"),
                        )
                    })
                    .child(
                        div()
                            .id("sp-open-tab")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_pop.update(cx, |s, cx| {
                                    s.close_side_panel(cx);
                                    s.open_url_in_new_tab(&url_open, cx);
                                });
                            })
                            .w(px(22.0))
                            .h(px(22.0))
                            .rounded(px(6.0))
                            .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(icons::EXTERNAL_LINK, 12.0, TEXT_MUTED)),
                    )
                    .child(
                        div()
                            .id("sp-close")
                            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                let _ = sh_close.update(cx, |s, cx| {
                                    s.close_side_panel(cx);
                                });
                            })
                            .w(px(22.0))
                            .h(px(22.0))
                            .rounded(px(6.0))
                            .hover(|s| s.bg(rgba(0xFFFFFF24)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icons::icon(icons::CLOSE_X, 11.0, TEXT_DIM)),
                    ),
            )
            .into_any_element()
    }
}

/// Crisp floating hover tooltip rendered above Chromium and toolbar chrome.
pub struct TooltipPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl TooltipPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for TooltipPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_tooltip_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let Some((label, align_right, align_left)) = shell_entity.read_with(cx, |s, _| {
            let t = s.tooltip.as_ref()?;
            let right = t.x > s.last_vp_w - TOOLTIP_WIDTH * 0.5 - 8.0;
            let left = t.x < TOOLTIP_WIDTH * 0.5 + 8.0;
            Some((t.text.clone(), right, left))
        }) else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        if label.is_empty() {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        }
        div()
            .size_full()
            .bg(rgba(0x00000000))
            .flex()
            .items_center()
            .when(align_right, |el| el.justify_end().pr(px(4.0)))
            .when(!align_right && align_left, |el| el.justify_start().pl(px(4.0)))
            .when(!align_right && !align_left, |el| el.justify_center())
            .child(
                div()
                    .px(px(9.0))
                    .py(px(4.0))
                    .rounded(px(7.0))
                    .bg(rgba(0x111218F6))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(TEXT_PRIMARY))
                    .whitespace_nowrap()
                    .child(label),
            )
            .into_any_element()
    }
}

/// Top-right native floating notification stack (`ToastPopup`) rendered ABOVE WebView2.
/// Reused for GPU acceleration warnings, restart prompts, downloads, and future alerts.
pub struct ToastPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl ToastPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for ToastPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_toast_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (items, palette) = shell_entity.read_with(cx, |s, _| {
            (s.toasts.clone(), s.effective_palette())
        });
        if items.is_empty() {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        }
        let is_light = palette.is_light;
        let card_bg = if is_light { 0xFFFFFFFA } else { (palette.bg_panel << 8) | 0xF5 };
        let card_border = if is_light { 0xCBD5E1 } else { palette.border_subtle };
        let txt_primary = palette.text_primary;
        let txt_muted = palette.text_muted;
        let weak_close = self.shell.clone();
        let weak_act = self.shell.clone();

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .flex()
            .flex_col()
            .gap(px(TOAST_GAP))
            .children(items.into_iter().map(move |t| {
                let (sev_color, sev_bg, sev_ico) = match t.severity {
                    crate::ToastSeverity::Info => (0x38BDF8u32, 0x38BDF824u32, icons::SPARKLES),
                    crate::ToastSeverity::Warning => (0xF59E0Bu32, 0xF59E0B26u32, icons::SHIELD),
                    crate::ToastSeverity::Critical => (0xF87171u32, 0xF871712Au32, icons::SHIELD),
                };
                let tid_close = t.id;
                let tid_act = t.id;
                let act_label = t.action.as_ref().map(|a| a.label());
                let wc = weak_close.clone();
                let wa = weak_act.clone();

                div()
                    .w_full()
                    .min_h(px(74.0))
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(12.0))
                    .bg(rgba(card_bg))
                    .border_1()
                    .border_color(rgba((sev_color << 8) | 0x55))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(9.0))
                            .child(
                                div()
                                    .w(px(24.0))
                                    .h(px(24.0))
                                    .rounded(px(7.0))
                                    .bg(rgba(sev_bg))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .flex_shrink_0()
                                    .child(icons::icon(sev_ico, 13.0, sev_color)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(txt_primary))
                                            .truncate()
                                            .child(t.title),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(txt_muted))
                                            .line_height(px(14.0))
                                            .child(t.body),
                                    ),
                            )
                            .child(
                                div()
                                    .id(("toast-close", tid_close as usize))
                                    .w(px(20.0))
                                    .h(px(20.0))
                                    .rounded(px(5.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(move |st| st.bg(rgba(if is_light { 0xE2E8F0FF } else { 0xFFFFFF18 })))
                                    .on_click(move |_, _, cx| {
                                        if let Some(sh) = wc.upgrade() {
                                            sh.update(cx, |s, cx| s.dismiss_toast(tid_close, cx));
                                        }
                                    })
                                    .child(icons::icon(icons::CLOSE_X, 11.0, txt_muted)),
                            ),
                    )
                    .when_some(act_label, |el, lbl| {
                        el.child(
                            div()
                                .pl(px(33.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id(("toast-act", tid_act as usize))
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(7.0))
                                        .bg(rgb(sev_color))
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(if matches!(t.severity, crate::ToastSeverity::Warning) {
                                            0x111318
                                        } else {
                                            0xFFFFFF
                                        }))
                                        .cursor_pointer()
                                        .hover(|st| st.opacity(0.9))
                                        .on_click(move |_, _, cx| {
                                            if let Some(sh) = wa.upgrade() {
                                                sh.update(cx, |s, cx| s.trigger_toast_action(tid_act, cx));
                                            }
                                        })
                                        .child(lbl),
                                )
                                .child(
                                    div()
                                        .w(px(1.0))
                                        .h(px(1.0))
                                        .bg(rgba(card_border << 8)),
                                ),
                        )
                    })
            }))
            .into_any_element()
    }
}

fn format_time(secs: f64) -> String {
    let s = secs.max(0.0).floor() as u64;
    let m = s / 60;
    let rem = s % 60;
    if m >= 60 {
        format!("{}:{:02}:{:02}", m / 60, m % 60, rem)
    } else {
        format!("{m}:{rem:02}")
    }
}

pub fn lang_display_name(code: &str) -> &'static str {
    TRANSLATE_LANG_OPTIONS
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, name)| *name)
        .unwrap_or("Español")
}

/// Sleek floating in-place Translator card anchored below the toolbar Languages icon.
pub struct TranslatePopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl TranslatePopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for TranslatePopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_translate_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        let (accent, selected_lang, status_opt, has_http, domain, is_auto_domain) =
            shell_entity.read_with(cx, |s, _| {
                let (_, _, accent, _) = s.current_workspace();
                let tr = s
                    .state
                    .active_tab
                    .and_then(|id| s.translation_state.get(&id).cloned());
                let active_url = s
                    .state
                    .active_tab()
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                let http = active_url.starts_with("http://") || active_url.starts_with("https://");
                let dom = if http {
                    extract_domain(&active_url).to_lowercase()
                } else {
                    String::new()
                };
                let auto_on = !dom.is_empty() && s.auto_translate_domains.contains_key(&dom);
                (accent, s.translate_lang, tr, http, dom, auto_on)
            });
        let (status_text, status_color, progress_frac, is_translated) =
            if let Some((lang, done, total, err)) = status_opt {
                if let Some(e) = err {
                    (format!("Error: {e}"), 0xF87171, 0.0_f32, false)
                } else if total == 0 {
                    ("Sin traducción activa".to_string(), TEXT_DIM, 0.0, false)
                } else if done >= total {
                    (
                        format!("Traducido al {} ({total} bloques)", lang_display_name(&lang)),
                        0x34D399,
                        1.0,
                        true,
                    )
                } else {
                    (
                        format!("Traduciendo {done} / {total} bloques…"),
                        accent,
                        (done as f32 / total.max(1) as f32).clamp(0.05, 1.0),
                        true,
                    )
                }
            } else {
                ("Listo para traducir sin salir de la web".to_string(), TEXT_DIM, 0.0, false)
            };

        let sh_close = self.shell.clone();
        let sh_tr = self.shell.clone();
        let sh_orig = self.shell.clone();
        let sh_proxy = self.shell.clone();

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded(px(16.0))
                    .bg(rgba(0x171920FA))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .p(px(13.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .overflow_hidden()
                    // Header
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
                                    .child(
                                        div()
                                            .w(px(26.0))
                                            .h(px(26.0))
                                            .rounded(px(8.0))
                                            .bg(rgba((accent << 8) | 0x2E))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(icons::icon(icons::LANGUAGES, 14.0, accent)),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(TEXT_PRIMARY))
                                            .child("Traductor"),
                                    ),
                            )
                            .child(popup_close_btn("tr-close", sh_close, |s| {
                                s.translate_popup_open = false;
                            })),
                    )
                    // 2x3 Language Grid
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .children([0usize, 3usize].into_iter().map(|start| {
                                div()
                                    .flex()
                                    .gap(px(5.0))
                                    .children(
                                        TRANSLATE_LANG_OPTIONS[start..start + 3]
                                            .iter()
                                            .map(|&(code, name)| {
                                                let active = selected_lang == code;
                                                let sh = self.shell.clone();
                                                div()
                                                    .id(SharedString::from(format!("tr-l-{code}")))
                                                    .flex_1()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        move |_, _, cx| {
                                                            let _ = sh.update(cx, |s, cx| {
                                                                s.translate_lang = code;
                                                                cx.notify();
                                                            });
                                                        },
                                                    )
                                                    .h(px(30.0))
                                                    .rounded(px(8.0))
                                                    .bg(if active {
                                                        rgba((accent << 8) | 0x36)
                                                    } else {
                                                        rgb(BG_PANEL)
                                                    })
                                                    .border_1()
                                                    .border_color(if active {
                                                        rgb(accent)
                                                    } else {
                                                        rgb(BORDER_SUBTLE)
                                                    })
                                                    .hover(|s| s.bg(rgb(BG_PILL)))
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_xs()
                                                    .font_weight(if active {
                                                        FontWeight::SEMIBOLD
                                                    } else {
                                                        FontWeight::NORMAL
                                                    })
                                                    .text_color(rgb(if active {
                                                        TEXT_PRIMARY
                                                    } else {
                                                        TEXT_MUTED
                                                    }))
                                                    .cursor_pointer()
                                                    .child(name)
                                            }),
                                    )
                            })),
                    )
                    // Status + progress bar
                    .child(
                        div()
                            .rounded(px(9.0))
                            .bg(rgb(BG_PANEL))
                            .border_1()
                            .border_color(rgb(BORDER_SUBTLE))
                            .px(px(10.0))
                            .py(px(8.0))
                            .flex()
                            .flex_col()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(status_color))
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .whitespace_nowrap()
                                    .child(status_text),
                            )
                            .when(progress_frac > 0.0, |c| {
                                c.child(
                                    div()
                                        .w_full()
                                        .h(px(3.0))
                                        .rounded_full()
                                        .bg(rgba(0xFFFFFF18))
                                        .overflow_hidden()
                                        .child(
                                            div()
                                                .h_full()
                                                .w(gpui::relative(progress_frac))
                                                .bg(rgb(status_color)),
                                        ),
                                )
                            }),
                    )
                    // Primary actions
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("tr-apply-inplace")
                                    .flex_1()
                                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                        let _ = sh_tr.update(cx, |s, cx| {
                                            s.start_in_place_translate_active(cx);
                                        });
                                    })
                                    .h(px(34.0))
                                    .rounded(px(9.0))
                                    .bg(rgb(accent))
                                    .hover(|s| s.opacity(0.92))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(6.0))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0x0E0F12))
                                    .cursor_pointer()
                                    .child(icons::icon(icons::SPARKLES, 13.0, 0x0E0F12))
                                    .child(format!("Traducir a {}", lang_display_name(selected_lang))),
                            )
                            .when(is_translated, |r| {
                                r.child(
                                    div()
                                        .id("tr-restore")
                                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                            let _ = sh_orig.update(cx, |s, cx| {
                                                s.restore_active_page_original(cx);
                                            });
                                        })
                                        .h(px(34.0))
                                        .px(px(11.0))
                                        .rounded(px(9.0))
                                        .bg(rgb(BG_PILL))
                                        .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(4.0))
                                        .text_xs()
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .cursor_pointer()
                                        .child(icons::icon(icons::ROTATE_CCW, 12.0, TEXT_MUTED))
                                        .child("Original"),
                                )
                            }),
                    )
                    // Per-domain persistent auto-translate toggle
                    .when(has_http && !domain.is_empty(), |c| {
                        let sh_auto = self.shell.clone();
                        let dom_label = domain.clone();
                        let dom_key = domain.clone();
                        c.child(
                            div()
                                .id("tr-auto-domain")
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    let _ = sh_auto.update(cx, |s, cx| {
                                        s.toggle_auto_translate_domain(&dom_key, cx);
                                    });
                                })
                                .h(px(28.0))
                                .px(px(9.0))
                                .rounded(px(8.0))
                                .bg(if is_auto_domain {
                                    rgba((accent << 8) | 0x24)
                                } else {
                                    rgb(BG_PANEL)
                                })
                                .border_1()
                                .border_color(if is_auto_domain {
                                    rgba((accent << 8) | 0x66)
                                } else {
                                    rgb(BORDER_SUBTLE)
                                })
                                .hover(|s| s.bg(rgb(BG_PILL)))
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.0))
                                .cursor_pointer()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .text_color(rgb(TEXT_PRIMARY))
                                        .child(format!("Auto-traducir {dom_label}")),
                                )
                                .child(
                                    div()
                                        .w(px(28.0))
                                        .h(px(15.0))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(if is_auto_domain {
                                            rgb(accent)
                                        } else {
                                            rgb(BG_PILL_HOVER)
                                        })
                                        .p(px(2.0))
                                        .flex()
                                        .items_center()
                                        .when(is_auto_domain, |el| el.justify_end())
                                        .child(
                                            div()
                                                .w(px(11.0))
                                                .h(px(11.0))
                                                .rounded_full()
                                                .bg(rgb(0xFFFFFF)),
                                        ),
                                ),
                        )
                    })
                    // Secondary fallback proxy
                    .when(has_http, |c| {
                        c.child(
                            div()
                                .id("tr-proxy-fallback")
                                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                                    let _ = sh_proxy.update(cx, |s, cx| {
                                        s.translate_popup_open = false;
                                        s.translate_active_tab_proxy(cx);
                                    });
                                })
                                .h(px(24.0))
                                .rounded(px(6.0))
                                .hover(|s| s.bg(rgba(0xFFFFFF0A)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap(px(5.0))
                                .text_xs()
                                .text_color(rgb(TEXT_DIM))
                                .cursor_pointer()
                                .child(icons::icon(icons::EXTERNAL_LINK, 11.0, TEXT_DIM))
                                .child("Modo completo con Google Translate"),
                        )
                    }),
            )
            .into_any_element()
    }
}

/// Sleek GPU floating context menu replacing Chromium's plain gray Win32 menu.
pub struct ContextMenuPopup {
    shell: WeakEntity<ZynknShell>,
    captured_hwnd: bool,
}

impl ContextMenuPopup {
    pub fn new(shell: WeakEntity<ZynknShell>) -> Self {
        Self {
            shell,
            captured_hwnd: false,
        }
    }
}

impl Render for ContextMenuPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        register_hwnd!(self, window, cx, register_context_menu_popup_hwnd);
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };

        // Branch A: Tab Context Menu (right-click on any tab pill!)
        let tab_ctx_opt = shell_entity.read_with(cx, |s, _| {
            let (tid, _, _) = s.tab_context_menu?;
            let tab = s.state.tabs.iter().find(|t| t.id == tid)?.clone();
            let ws = tab.workspace_id;
            let groups: Vec<(zynkn_core::TabGroupId, String, u32)> = s
                .state
                .groups
                .iter()
                .filter(|g| g.workspace_id == ws)
                .map(|g| (g.id, g.name.clone(), g.color.hex()))
                .collect();
            let (_, _, accent, _) = s.current_workspace();
            Some((tab, groups, accent))
        });
        if let Some((tab, groups, accent)) = tab_ctx_opt {
            let tid = tab.id;
            let is_sleeping = tab.status == TabStatus::Sleeping;
            let in_group = tab.group_id.is_some();
            let make_trow = |id: String,
                             ico: &'static [u8],
                             label: String,
                             color: u32,
                             on_click: Box<dyn FnOnce(&mut ZynknShell, &mut Window, &mut Context<ZynknShell>)>| {
                let sh = self.shell.clone();
                let cb = std::cell::RefCell::new(Some(on_click));
                div()
                    .id(SharedString::from(id))
                    .on_mouse_down(MouseButton::Left, move |_, win, cx| {
                        if let Some(f) = cb.borrow_mut().take() {
                            let _ = sh.update(cx, |s, cx| {
                                s.tab_context_menu = None;
                                f(s, win, cx);
                            });
                        }
                    })
                    .h(px(29.0))
                    .px(px(9.0))
                    .rounded(px(7.0))
                    .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                    .flex()
                    .items_center()
                    .gap(px(9.0))
                    .cursor_pointer()
                    .child(icons::icon(ico, 13.5, color))
                    .child(
                        div()
                            .flex_1()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_xs()
                            .text_color(rgb(TEXT_PRIMARY))
                            .child(label),
                    )
            };
            let sep = || div().w_full().h(px(1.0)).my(px(3.0)).bg(rgb(BORDER_SUBTLE));
            let mut body = div()
                .size_full()
                .rounded(px(13.0))
                .bg(rgba(0x161820FC))
                .border_1()
                .border_color(rgb(BORDER_STRONG))
                .p(px(6.0))
                .flex()
                .flex_col()
                .gap(px(1.0))
                .overflow_hidden()
                .child(make_trow(
                    "tctx-reload".into(),
                    icons::REFRESH,
                    "Recargar pestaña".into(),
                    TEXT_MUTED,
                    Box::new(move |s, _, _| s.engine.reload(tid)),
                ))
                .child(make_trow(
                    "tctx-dup".into(),
                    icons::COPY,
                    "Duplicar pestaña".into(),
                    TEXT_MUTED,
                    Box::new(move |s, _, cx| {
                        if let Some(url) = s.state.tabs.iter().find(|t| t.id == tid).map(|t| t.url.clone()) {
                            s.open_url_in_new_tab(&url, cx);
                        }
                    }),
                ))
                .child(make_trow(
                    "tctx-sleep".into(),
                    icons::MOON,
                    if is_sleeping {
                        "Despertar pestaña".into()
                    } else {
                        "Dormir pestaña (liberar RAM)".into()
                    },
                    if is_sleeping { 0x34D399 } else { TEXT_MUTED },
                    Box::new(move |s, win, cx| {
                        if is_sleeping {
                            s.select_tab(tid, win, cx);
                        } else {
                            s.sleep_tab_by_id(tid, cx);
                        }
                    }),
                ))
                .child(make_trow(
                    "tctx-detach".into(),
                    icons::EXTERNAL_LINK,
                    "Separar en nueva ventana".into(),
                    accent,
                    Box::new(move |s, _, cx| {
                        s.pending_detach_tab = Some((tid, 180, 120));
                        cx.notify();
                    }),
                ))
                .child(sep())
                .child(make_trow(
                    "tctx-new-group".into(),
                    icons::FOLDER_PLUS,
                    "Nueva carpeta con esta pestaña".into(),
                    accent,
                    Box::new(move |s, _, cx| {
                        s.create_group_with_tab(tid, cx);
                    }),
                ));
            for (gid, gname, gcolor) in groups {
                if tab.group_id == Some(gid) {
                    continue;
                }
                body = body.child(make_trow(
                    format!("tctx-mv-{}", gid.0),
                    icons::FOLDER,
                    format!("Mover a «{gname}»"),
                    gcolor,
                    Box::new(move |s, _, cx| {
                        s.move_tab_to_group(tid, Some(gid), cx);
                    }),
                ));
            }
            if in_group {
                body = body.child(make_trow(
                    "tctx-ungroup".into(),
                    icons::FOLDER_OPEN,
                    "Sacar de la carpeta".into(),
                    TEXT_MUTED,
                    Box::new(move |s, _, cx| {
                        s.move_tab_to_group(tid, None, cx);
                    }),
                ));
            }
            body = body
                .child(sep())
                .child(make_trow(
                    "tctx-group-dom".into(),
                    icons::SPARKLES,
                    "Agrupar por dominio".into(),
                    accent,
                    Box::new(move |s, _, cx| {
                        s.group_tabs_by_domain(cx);
                    }),
                ))
                .child(make_trow(
                    "tctx-pin".into(),
                    icons::STAR,
                    "Fijar / Desfijar pestaña".into(),
                    TEXT_MUTED,
                    Box::new(move |s, _, cx| {
                        s.toggle_pin_tab(tid, cx);
                    }),
                ))
                .child(make_trow(
                    "tctx-mute".into(),
                    icons::VOLUME_OFF,
                    "Silenciar / Activar sonido".into(),
                    TEXT_MUTED,
                    Box::new(move |s, _, cx| {
                        s.toggle_mute_tab(tid, cx);
                    }),
                ))
                .child(make_trow(
                    "tctx-close-dup".into(),
                    icons::COPY,
                    "Cerrar duplicadas".into(),
                    TEXT_MUTED,
                    Box::new(move |s, win, cx| {
                        s.close_duplicate_tabs(win, cx);
                    }),
                ))
                .child(make_trow(
                    "tctx-sleep-all".into(),
                    icons::MOON,
                    "Dormir todas las inactivas".into(),
                    TEXT_MUTED,
                    Box::new(move |s, _, cx| {
                        s.sleep_all_inactive_tabs(cx);
                    }),
                ))
                .child(sep())
                .child(make_trow(
                    "tctx-close-others".into(),
                    icons::CLOSE_X,
                    "Cerrar otras pestañas".into(),
                    TEXT_MUTED,
                    Box::new(move |s, win, cx| {
                        s.close_other_tabs(tid, win, cx);
                    }),
                ))
                .child(make_trow(
                    "tctx-close".into(),
                    icons::TRASH,
                    "Cerrar pestaña".into(),
                    0xF87171,
                    Box::new(move |s, win, cx| {
                        s.close_tab(tid, win, cx);
                    }),
                ));
            return div()
                .size_full()
                .bg(rgba(0x00000000))
                .child(body)
                .into_any_element();
        }

        // Branch B: Webpage Context Menu
        let Some((info, can_back, can_fwd, accent, lang, theme_mode)) =
            shell_entity.read_with(cx, |s, _| {
                let info = s.context_menu.clone()?;
                let (_, _, accent, _) = s.current_workspace();
                let tab = s.state.tabs.iter().find(|t| t.id == info.tab_id);
                let cb = tab.is_some_and(|t| t.can_go_back);
                let cf = tab.is_some_and(|t| t.can_go_forward);
                let tm = tab.map(|t| t.theme_mode).unwrap_or_default();
                Some((info, cb, cf, accent, s.translate_lang, tm))
            })
        else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };

        let tid = info.tab_id;
        let has_sel = !info.selection_text.trim().is_empty();
        let sel_preview: String = info.selection_text.trim().chars().take(18).collect();
        let sel_full = info.selection_text.clone();
        let has_link = !info.link_url.is_empty();
        let link_url = info.link_url.clone();
        let has_img = !info.image_url.is_empty();
        let img_url = info.image_url.clone();
        let is_edit = info.is_editable;
        let cx_pt = info.x;
        let cy_pt = info.y;

        let make_row = |id: String,
                        ico: &'static [u8],
                        label: String,
                        color: u32,
                        on_click: Box<dyn FnOnce(&mut ZynknShell, &mut Context<ZynknShell>)>| {
            let sh = self.shell.clone();
            let cb = std::cell::RefCell::new(Some(on_click));
            div()
                .id(SharedString::from(id))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if let Some(f) = cb.borrow_mut().take() {
                        let _ = sh.update(cx, |s, cx| {
                            s.context_menu = None;
                            f(s, cx);
                        });
                    }
                })
                .h(px(29.0))
                .px(px(9.0))
                .rounded(px(7.0))
                .hover(|s| s.bg(rgb(BG_PILL_HOVER)))
                .flex()
                .items_center()
                .gap(px(9.0))
                .cursor_pointer()
                .child(icons::icon(ico, 13.0, color))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(rgb(TEXT_PRIMARY))
                        .child(label),
                )
        };

        let sep = || div().my(px(3.0)).mx(px(6.0)).h(px(1.0)).bg(rgb(BORDER_SUBTLE));

        let nav_icon = |id: &'static str,
                        ico: &'static [u8],
                        enabled: bool,
                        f: Box<dyn FnOnce(&mut ZynknShell, &mut Context<ZynknShell>)>| {
            let sh = self.shell.clone();
            let cb = std::cell::RefCell::new(Some(f));
            div()
                .id(id)
                .flex_1()
                .h(px(28.0))
                .rounded(px(7.0))
                .when(enabled, |el| el.hover(|s| s.bg(rgb(BG_PILL_HOVER))).cursor_pointer())
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    if enabled {
                        if let Some(f) = cb.borrow_mut().take() {
                            let _ = sh.update(cx, |s, cx| {
                                s.context_menu = None;
                                f(s, cx);
                            });
                        }
                    }
                })
                .flex()
                .items_center()
                .justify_center()
                .child(icons::icon(
                    ico,
                    14.0,
                    if enabled { TEXT_PRIMARY } else { TEXT_DIM },
                ))
        };

        div()
            .size_full()
            .bg(rgba(0x00000000))
            .child(
                div()
                    .size_full()
                    .rounded(px(13.0))
                    .bg(rgba(0x171920FC))
                    .border_1()
                    .border_color(rgb(BORDER_STRONG))
                    .p(px(5.0))
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .overflow_hidden()
                    // Compact top navigation bar
                    .child(
                        div()
                            .flex()
                            .gap(px(3.0))
                            .p(px(2.0))
                            .rounded(px(9.0))
                            .bg(rgb(BG_PANEL))
                            .child(nav_icon(
                                "ctx-back",
                                icons::CHEVRON_LEFT,
                                can_back,
                                Box::new(move |s, _| s.engine.go_back(tid)),
                            ))
                            .child(nav_icon(
                                "ctx-fwd",
                                icons::CHEVRON_RIGHT,
                                can_fwd,
                                Box::new(move |s, _| s.engine.go_forward(tid)),
                            ))
                            .child(nav_icon(
                                "ctx-reload",
                                icons::REFRESH,
                                true,
                                Box::new(move |s, _| s.engine.reload(tid)),
                            ))
                            .child(nav_icon(
                                "ctx-inspect",
                                icons::CODE_DEVTOOLS,
                                true,
                                Box::new(move |s, _| s.engine.inspect_element_at(tid, cx_pt, cy_pt)),
                            )),
                    )
                    .when(has_link, |el| {
                        let u1 = link_url.clone();
                        let u2 = link_url.clone();
                        let u3 = link_url.clone();
                        el.child(sep())
                            .child(make_row(
                                "ctx-link-tab".into(),
                                icons::EXTERNAL_LINK,
                                "Abrir enlace en pestaña nueva".into(),
                                accent,
                                Box::new(move |s, cx| s.open_url_in_new_tab(&u1, cx)),
                            ))
                            .child(make_row(
                                "ctx-link-split".into(),
                                icons::SPLIT_VIEW,
                                "Abrir en pantalla dividida".into(),
                                TEXT_MUTED,
                                Box::new(move |s, cx| s.open_url_in_split(&u2, cx)),
                            ))
                            .child(make_row(
                                "ctx-link-copy".into(),
                                icons::LINK,
                                "Copiar dirección del enlace".into(),
                                TEXT_MUTED,
                                Box::new(move |_, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(u3));
                                }),
                            ))
                    })
                    .when(has_img, |el| {
                        let i1 = img_url.clone();
                        let i2 = img_url.clone();
                        el.child(sep())
                            .child(make_row(
                                "ctx-img-open".into(),
                                icons::IMAGE,
                                "Abrir imagen en pestaña nueva".into(),
                                TEXT_MUTED,
                                Box::new(move |s, cx| s.open_url_in_new_tab(&i1, cx)),
                            ))
                            .child(make_row(
                                "ctx-img-copy".into(),
                                icons::COPY,
                                "Copiar dirección de imagen".into(),
                                TEXT_MUTED,
                                Box::new(move |_, cx| {
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(i2));
                                }),
                            ))
                    })
                    .when(has_sel, |el| {
                        let q = sel_full.clone();
                        el.child(sep())
                            .child(make_row(
                                "ctx-sel-copy".into(),
                                icons::COPY,
                                "Copiar".into(),
                                TEXT_MUTED,
                                Box::new(move |s, _| s.engine.edit_command(tid, "copy")),
                            ))
                            .child(make_row(
                                "ctx-sel-search".into(),
                                icons::SEARCH,
                                format!("Buscar «{sel_preview}»"),
                                accent,
                                Box::new(move |s, cx| {
                                    let url = zynkn_core::normalize_omnibox_input(&q);
                                    s.open_url_in_new_tab(&url, cx);
                                }),
                            ))
                    })
                    .when(is_edit, |el| {
                        el.child(sep())
                            .child(make_row(
                                "ctx-undo".into(),
                                icons::UNDO,
                                "Deshacer".into(),
                                TEXT_MUTED,
                                Box::new(move |s, _| s.engine.edit_command(tid, "undo")),
                            ))
                            .child(make_row(
                                "ctx-redo".into(),
                                icons::REDO,
                                "Rehacer".into(),
                                TEXT_MUTED,
                                Box::new(move |s, _| s.engine.edit_command(tid, "redo")),
                            ))
                            .child(make_row(
                                "ctx-cut".into(),
                                icons::SCISSORS,
                                "Cortar".into(),
                                TEXT_MUTED,
                                Box::new(move |s, _| s.engine.edit_command(tid, "cut")),
                            ))
                            .child(make_row(
                                "ctx-copy-e".into(),
                                icons::COPY,
                                "Copiar".into(),
                                TEXT_MUTED,
                                Box::new(move |s, _| s.engine.edit_command(tid, "copy")),
                            ))
                            .child(make_row(
                                "ctx-paste".into(),
                                icons::CLIPBOARD,
                                "Pegar".into(),
                                TEXT_MUTED,
                                Box::new(move |s, _| s.engine.edit_command(tid, "paste")),
                            ))
                            .child(make_row(
                                "ctx-selall".into(),
                                icons::CHECK,
                                "Seleccionar todo".into(),
                                TEXT_MUTED,
                                Box::new(move |s, _| s.engine.edit_command(tid, "select_all")),
                            ))
                    })
                    .child(sep())
                    .child(make_row(
                        "ctx-tr".into(),
                        icons::LANGUAGES,
                        format!("Traducir al {}", lang_display_name(lang)),
                        accent,
                        Box::new(move |s, cx| {
                            s.translate_popup_open = true;
                            s.start_in_place_translate_active(cx);
                        }),
                    ))
                    .child(make_row(
                        "ctx-theme".into(),
                        match theme_mode {
                            PageThemeMode::Auto => icons::CONTRAST,
                            PageThemeMode::Dark => icons::MOON,
                            PageThemeMode::Light => icons::SUN,
                        },
                        format!("Tema web: {} → {}", theme_mode.label(), theme_mode.next().label()),
                        TEXT_MUTED,
                        Box::new(|s, cx| s.cycle_active_page_theme(cx)),
                    ))
                    .child(make_row(
                        "ctx-bm".into(),
                        icons::BOOKMARK,
                        "Guardar en marcadores".into(),
                        TEXT_MUTED,
                        Box::new(|s, cx| s.bookmark_active_tab(None, cx)),
                    ))
                    .child(make_row(
                        "ctx-devtools".into(),
                        icons::CODE_DEVTOOLS,
                        "Inspeccionar elemento".into(),
                        TEXT_MUTED,
                        Box::new(move |s, _| s.engine.inspect_element_at(tid, cx_pt, cy_pt)),
                    )),
            )
            .into_any_element()
    }
}
