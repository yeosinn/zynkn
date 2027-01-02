//! Floating right-side Bookmarks drawer popup (BookmarksPopup).

use crate::icons;
use crate::popups::popup_close_btn;
use crate::{
    SuggestionAction, ZynknShell, extract_domain, favicon_element,
};
use gpui::{
    Context, FocusHandle, FontWeight, Image, KeyDownEvent, MouseButton, SharedString, WeakEntity,
    Window, div, prelude::*, px, rgb, rgba,
};
use raw_window_handle::HasWindowHandle;
use std::sync::Arc;
use zynkn_engine::NativeParentHandle;

pub const BOOKMARKS_POPUP_WIDTH: f32 = 332.0;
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
        if !self.captured_hwnd {
            if let Ok(wh) = HasWindowHandle::window_handle(window) {
                if let Some(hwnd) = NativeParentHandle::from_raw(wh.as_raw()) {
                    self.captured_hwnd = true;
                    let _ = self.shell.update(cx, |shell, _| {
                        shell.register_bookmarks_popup_hwnd(hwnd);
                    });
                }
            }
        }
        let Some(shell_entity) = self.shell.upgrade() else {
            return div().size_full().bg(rgba(0x00000000)).into_any_element();
        };
        crate::theme_rt::set_active_palette(shell_entity.read_with(cx, |s, _| s.effective_palette()));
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
                    .bg(rgb(crate::theme_rt::bg_panel()))
                    .border_1()
                    .border_color(rgb(crate::theme_rt::border_strong()))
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
                                            .text_color(rgb(crate::theme_rt::text_primary()))
                                            .child("Marcadores"),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(1.0))
                                            .rounded_full()
                                            .bg(rgb(crate::theme_rt::bg_pill()))
                                            .text_xs()
                                            .text_color(rgb(crate::theme_rt::text_dim()))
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
                                    .bg(rgb(crate::theme_rt::bg_pill()))
                                    .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                    .whitespace_nowrap()
                                    .cursor_pointer()
                                    .child(icons::icon(icons::FOLDER_PLUS, 13.0, crate::theme_rt::text_muted()))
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
                                        .bg(rgb(crate::theme_rt::bg_panel()))
                                        .border_1()
                                        .border_color(rgb(accent))
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .text_color(if folder_name.is_empty() {
                                            rgb(crate::theme_rt::text_dim())
                                        } else {
                                            rgb(crate::theme_rt::text_primary())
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
                                    .bg(rgb(crate::theme_rt::bg_panel()))
                                    .border_1()
                                    .border_color(if is_sel {
                                        rgba((fc << 8) | 0x66)
                                    } else {
                                        rgb(crate::theme_rt::border_subtle())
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
                                            .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill())))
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
                                                crate::theme_rt::text_dim(),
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
                                                    .text_color(rgb(crate::theme_rt::text_primary()))
                                                    .child(folder.name),
                                            )
                                            .child(
                                                div()
                                                    .px(px(5.0))
                                                    .rounded_full()
                                                    .bg(rgba(0xFFFFFF0E))
                                                    .text_xs()
                                                    .text_color(rgb(crate::theme_rt::text_dim()))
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
                                                        crate::theme_rt::text_muted(),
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
                                                        crate::theme_rt::text_dim(),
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
                                        .text_color(rgb(crate::theme_rt::text_dim()))
                                        .child("Sin carpeta"),
                                )
                                .child(
                                    div()
                                        .rounded(px(10.0))
                                        .bg(rgb(crate::theme_rt::bg_panel()))
                                        .border_1()
                                        .border_color(rgb(crate::theme_rt::border_subtle()))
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
    let sh_copy = shell.clone();
    let sh_del = shell;
    let url_open = url.clone();
    let url_copy = url.clone();
    let url_disp = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(&url)
        .to_string();
    div()
        .id(SharedString::from(format!("pbm-{}", bm_id.0)))
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            let _ = sh_open.update(cx, |s, cx| {
                s.pending_suggestion_action = Some(SuggestionAction::Navigate(url_open.clone()));
                s.bookmarks_drawer_open = false;
                cx.notify();
            });
        })
        .h(px(40.0))
        .pl(px(if indented { 20.0 } else { 8.0 }))
        .pr(px(6.0))
        .rounded(px(7.0))
        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill())))
        .flex()
        .items_center()
        .gap(px(7.0))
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
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child(label),
                )
                .child(
                    div()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_xs()
                        .text_color(rgb(crate::theme_rt::text_dim()))
                        .child(url_disp),
                ),
        )
        .child(
            div()
                .id(SharedString::from(format!("pbm-copy-{}", bm_id.0)))
                .flex_shrink_0()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(url_copy.clone()));
                    let _ = sh_copy.update(cx, |s, cx| {
                        s.push_toast(
                            crate::ToastSeverity::Info,
                            "Enlace copiado",
                            url_copy.clone(),
                            None,
                            Some(std::time::Duration::from_secs(3)),
                            cx,
                        );
                    });
                })
                .w(px(22.0))
                .h(px(22.0))
                .rounded(px(5.0))
                .hover(|s| s.bg(rgba(0xFFFFFF1E)))
                .flex()
                .items_center()
                .justify_center()
                .child(icons::icon(icons::COPY, 11.0, crate::theme_rt::text_muted())),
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
                .child(icons::icon(icons::CLOSE_X, 10.5, crate::theme_rt::text_dim())),
        )
}
