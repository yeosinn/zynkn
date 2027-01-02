//! Flagship v0.8.0 native GPU views:
//! - Full `zynkn://descargas` manager (instant search, category filters, retry, open folder, delete)
//! - Full `zynkn://historial` manager (instant search, clear range/all, open/copy/delete)
//! - Offline pure-Rust QR Code card rendered via GPUI pixel-crisp matrix + `.svg` export

use crate::icons;
use crate::{ZynknShell};
use gpui::{ClipboardItem, Context, FontWeight, SharedString, div, prelude::*, px, rgb, rgba};
use zynkn_core::qr::QrCode;
use zynkn_engine::DownloadInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DownloadFilter {
    All,
    Docs,
    Images,
    Media,
    Apps,
    Other,
}

impl DownloadFilter {
    pub(crate) const ALL: &[Self] = &[
        Self::All,
        Self::Docs,
        Self::Images,
        Self::Media,
        Self::Apps,
        Self::Other,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => "Todos",
            Self::Docs => "Docs",
            Self::Images => "Imágenes",
            Self::Media => "Media",
            Self::Apps => "Apps",
            Self::Other => "Otros",
        }
    }

    pub(crate) fn matches(self, file_name: &str) -> bool {
        if self == Self::All {
            return true;
        }
        let ext = file_name
            .rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let cat = match ext.as_str() {
            "pdf" | "doc" | "docx" | "txt" | "md" | "csv" | "xlsx" | "pptx" | "json" | "xml" => {
                Self::Docs
            }
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "svg" | "bmp" | "ico" => Self::Images,
            "mp4" | "mkv" | "webm" | "mov" | "mp3" | "wav" | "flac" | "ogg" | "m4a" => Self::Media,
            "exe" | "msi" | "zip" | "7z" | "rar" | "tar" | "gz" | "dmg" | "appimage" => Self::Apps,
            _ => Self::Other,
        };
        cat == self
    }
}

fn fmt_bytes(b: i64) -> String {
    if b <= 0 {
        return "0 B".to_string();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let bf = b as f64;
    if bf >= GB {
        format!("{:.2} GB", bf / GB)
    } else if bf >= MB {
        format!("{:.1} MB", bf / MB)
    } else if bf >= KB {
        format!("{:.0} KB", bf / KB)
    } else {
        format!("{b} B")
    }
}

/// Full native `zynkn://descargas` dashboard with instant search & category filters.
pub(crate) fn render_downloads_full_view(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let q = shell.downloads_search.trim().to_ascii_lowercase();
    let filter = shell.downloads_filter;
    let filtered: Vec<DownloadInfo> = shell
        .downloads
        .iter()
        .rev()
        .filter(|d| filter.matches(&d.file_name))
        .filter(|d| {
            q.is_empty()
                || d.file_name.to_ascii_lowercase().contains(&q)
                || d.url.to_ascii_lowercase().contains(&q)
        })
        .cloned()
        .collect();
    let search_focused = shell.active_sys_field == 20;

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Folder bar
        .child(
            div()
                .w_full()
                .p(px(13.0))
                .rounded(px(12.0))
                .bg(rgb(crate::theme_rt::bg_panel()))
                .border_1()
                .border_color(rgb(crate::theme_rt::border_subtle()))
                .flex()
                .items_center()
                .justify_between()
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
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child("Carpeta de descargas"),
                        )
                        .child(
                            div()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_dim()))
                                .child(shell.downloads_dir.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("dlf-change-dir")
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| s.pick_downloads_folder(cx)))
                                .child("Cambiar carpeta"),
                        )
                        .child(
                            div()
                                .id("dlf-clear-done")
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(rgb(crate::theme_rt::bg_pill()))
                                .hover(|s| s.bg(rgba(0xEF444433)))
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_muted()))
                                .cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.downloads.retain(|d| d.is_in_progress);
                                    s.session_dirty = true;
                                    cx.notify();
                                }))
                                .child("Limpiar completadas"),
                        ),
                ),
        )
        // Search + category filter pills
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .id("dlf-search-box")
                        .w_full()
                        .h(px(34.0))
                        .px(px(11.0))
                        .rounded(px(9.0))
                        .bg(rgb(crate::theme_rt::bg_panel()))
                        .border_1()
                        .border_color(rgb(if search_focused { accent } else { crate::theme_rt::border_subtle() }))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .cursor_text()
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.active_sys_field = 20;
                            s.settings_input_focus = true;
                            cx.notify();
                        }))
                        .child(icons::icon(icons::SEARCH, 13.0, crate::theme_rt::text_dim()))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_xs()
                                .text_color(rgb(if shell.downloads_search.is_empty() {
                                    crate::theme_rt::text_dim()
                                } else {
                                    crate::theme_rt::text_primary()
                                }))
                                .child(if shell.downloads_search.is_empty() {
                                    "Buscar por nombre o enlace…".to_string()
                                } else if search_focused {
                                    format!("{}|", shell.downloads_search)
                                } else {
                                    shell.downloads_search.clone()
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .children(DownloadFilter::ALL.iter().copied().map(|f| {
                            let active = f == filter;
                            div()
                                .id(SharedString::from(format!("dlf-cat-{}", f.label())))
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded_full()
                                .bg(rgb(if active { accent } else { crate::theme_rt::bg_pill() }))
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(if active { 0x0E0F12 } else { crate::theme_rt::text_muted() }))
                                .cursor_pointer()
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.downloads_filter = f;
                                    cx.notify();
                                }))
                                .child(f.label())
                        })),
                ),
        )
        // Rows
        .when(filtered.is_empty(), |el| {
            el.child(
                div()
                    .p(px(28.0))
                    .rounded(px(12.0))
                    .bg(rgb(crate::theme_rt::bg_panel()))
                    .border_1()
                    .border_color(rgb(crate::theme_rt::border_subtle()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(rgb(crate::theme_rt::text_dim()))
                    .child("No hay descargas que coincidan con el filtro actual."),
            )
        })
        .children(filtered.into_iter().map(|d| {
            let id = d.id;
            let url_copy = d.url.clone();
            let url_retry = d.url.clone();
            let full_path = d.full_path.clone();
            let pct = if d.total_bytes > 0 {
                ((d.received_bytes as f64 / d.total_bytes as f64) * 100.0).clamp(0.0, 100.0) as f32
            } else if d.is_complete {
                100.0
            } else {
                0.0
            };
            let status_txt = if d.is_complete {
                format!("Completada · {}", fmt_bytes(d.total_bytes.max(d.received_bytes)))
            } else if d.is_canceled {
                "Cancelada".to_string()
            } else if d.total_bytes > 0 {
                format!(
                    "{pct:.0}% · {} / {}",
                    fmt_bytes(d.received_bytes),
                    fmt_bytes(d.total_bytes)
                )
            } else {
                format!("Descargando · {}", fmt_bytes(d.received_bytes))
            };
            let status_color = if d.is_complete {
                0x34D399
            } else if d.is_canceled {
                0xF87171
            } else {
                accent
            };

            div()
                .p(px(12.0))
                .rounded(px(11.0))
                .bg(rgb(crate::theme_rt::bg_panel()))
                .border_1()
                .border_color(rgb(crate::theme_rt::border_subtle()))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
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
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(crate::theme_rt::text_primary()))
                                        .child(d.file_name.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(status_color))
                                        .child(status_txt),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .when(!full_path.is_empty(), |row| {
                                    row.child(
                                        div()
                                            .id(SharedString::from(format!("dlf-open-{id}")))
                                            .px(px(8.0))
                                            .py(px(5.0))
                                            .rounded(px(7.0))
                                            .bg(rgb(crate::theme_rt::bg_pill()))
                                            .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                            .text_xs()
                                            .text_color(rgb(crate::theme_rt::text_primary()))
                                            .cursor_pointer()
                                            .on_click(move |_, _, _| {
                                                crate::settings_view::open_path_in_shell(&full_path);
                                            })
                                            .child("Carpeta"),
                                    )
                                })
                                .child(
                                    div()
                                        .id(SharedString::from(format!("dlf-copy-{id}")))
                                        .px(px(8.0))
                                        .py(px(5.0))
                                        .rounded(px(7.0))
                                        .bg(rgb(crate::theme_rt::bg_pill()))
                                        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_muted()))
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                url_copy.clone(),
                                            ));
                                        })
                                        .child("URL"),
                                )
                                .when(d.is_canceled || d.is_complete, |row| {
                                    row.child(
                                        div()
                                            .id(SharedString::from(format!("dlf-retry-{id}")))
                                            .px(px(8.0))
                                            .py(px(5.0))
                                            .rounded(px(7.0))
                                            .bg(rgb(crate::theme_rt::bg_pill()))
                                            .hover(|s| s.bg(rgba((accent << 8) | 0x33)))
                                            .text_xs()
                                            .text_color(rgb(accent))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                s.open_url_in_new_tab(&url_retry, cx);
                                            }))
                                            .child("Reintentar"),
                                    )
                                })
                                .child(
                                    div()
                                        .id(SharedString::from(format!("dlf-del-{id}")))
                                        .px(px(7.0))
                                        .py(px(5.0))
                                        .rounded(px(7.0))
                                        .hover(|s| s.bg(rgba(0xEF444433)))
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.downloads.retain(|x| x.id != id);
                                            s.session_dirty = true;
                                            cx.notify();
                                        }))
                                        .child(icons::icon(icons::CLOSE_X, 11.0, crate::theme_rt::text_dim())),
                                ),
                        ),
                )
                .when(d.is_in_progress, |el| {
                    el.child(
                        div()
                            .w_full()
                            .h(px(4.0))
                            .rounded_full()
                            .bg(rgb(crate::theme_rt::bg_pill()))
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(pct / 100.0))
                                    .bg(rgb(accent)),
                            ),
                    )
                })
        }))
}

/// Full native `zynkn://historial` view with instant search, copy, open, and clear actions.
pub(crate) fn render_history_full_view(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let q = shell.history_search.trim().to_ascii_lowercase();
    let total = shell.history_items.len();
    let filtered: Vec<(usize, String, String)> = shell
        .history_items
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, item)| {
            q.is_empty()
                || item.title.to_ascii_lowercase().contains(&q)
                || item.url.to_ascii_lowercase().contains(&q)
        })
        .take(150)
        .map(|(i, item)| (i, item.title.clone(), item.url.clone()))
        .collect();
    let search_focused = shell.active_sys_field == 21;

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .id("hist-search-box")
                        .flex_1()
                        .min_w_0()
                        .h(px(34.0))
                        .px(px(11.0))
                        .rounded(px(9.0))
                        .bg(rgb(crate::theme_rt::bg_panel()))
                        .border_1()
                        .border_color(rgb(if search_focused { accent } else { crate::theme_rt::border_subtle() }))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .cursor_text()
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.active_sys_field = 21;
                            s.settings_input_focus = true;
                            cx.notify();
                        }))
                        .child(icons::icon(icons::SEARCH, 13.0, crate::theme_rt::text_dim()))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_xs()
                                .text_color(rgb(if shell.history_search.is_empty() {
                                    crate::theme_rt::text_dim()
                                } else {
                                    crate::theme_rt::text_primary()
                                }))
                                .child(if shell.history_search.is_empty() {
                                    format!("Buscar en {total} entradas del historial…")
                                } else if search_focused {
                                    format!("{}|", shell.history_search)
                                } else {
                                    shell.history_search.clone()
                                }),
                        ),
                )
                .child(
                    div()
                        .id("hist-clear-20")
                        .px(px(10.0))
                        .h(px(34.0))
                        .rounded(px(9.0))
                        .bg(rgb(crate::theme_rt::bg_pill()))
                        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                        .flex()
                        .items_center()
                        .text_xs()
                        .text_color(rgb(crate::theme_rt::text_muted()))
                        .cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| {
                            let drop_n = 20.min(s.history_items.len());
                            let keep = s.history_items.len() - drop_n;
                            s.history_items.truncate(keep);
                            s.session_dirty = true;
                            cx.notify();
                        }))
                        .child("Borrar últimas 20"),
                )
                .child(
                    div()
                        .id("hist-clear-all")
                        .px(px(10.0))
                        .h(px(34.0))
                        .rounded(px(9.0))
                        .bg(rgba(0xEF444424))
                        .hover(|s| s.bg(rgba(0xEF444440)))
                        .flex()
                        .items_center()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(0xFCA5A5))
                        .cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.history_items.clear();
                            s.session_dirty = true;
                            cx.notify();
                        }))
                        .child("Borrar todo"),
                ),
        )
        .when(filtered.is_empty(), |el| {
            el.child(
                div()
                    .p(px(28.0))
                    .rounded(px(12.0))
                    .bg(rgb(crate::theme_rt::bg_panel()))
                    .border_1()
                    .border_color(rgb(crate::theme_rt::border_subtle()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_xs()
                    .text_color(rgb(crate::theme_rt::text_dim()))
                    .child("Sin entradas en el historial para esta búsqueda."),
            )
        })
        .children(filtered.into_iter().map(|(orig_idx, title, url)| {
            let url_open = url.clone();
            let url_copy = url.clone();
            let disp_title = if title.trim().is_empty() {
                url.clone()
            } else {
                title
            };
            div()
                .id(SharedString::from(format!("hist-row-{orig_idx}")))
                .px(px(11.0))
                .py(px(8.0))
                .rounded(px(10.0))
                .bg(rgb(crate::theme_rt::bg_panel()))
                .border_1()
                .border_color(rgb(crate::theme_rt::border_subtle()))
                .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill())))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .cursor_pointer()
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.open_url_in_new_tab(&url_open, cx);
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgb(crate::theme_rt::text_primary()))
                                .child(disp_title),
                        )
                        .child(
                            div()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_dim()))
                                .child(url),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            div()
                                .id(SharedString::from(format!("hist-copy-{orig_idx}")))
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .bg(rgb(crate::theme_rt::bg_pill_hover()))
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_muted()))
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        url_copy.clone(),
                                    ));
                                })
                                .child("Copiar"),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("hist-del-{orig_idx}")))
                                .px(px(6.0))
                                .py(px(4.0))
                                .rounded(px(6.0))
                                .hover(|s| s.bg(rgba(0xEF444433)))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    cx.stop_propagation();
                                    if orig_idx < s.history_items.len() {
                                        s.history_items.remove(orig_idx);
                                        s.session_dirty = true;
                                        cx.notify();
                                    }
                                }))
                                .child(icons::icon(icons::CLOSE_X, 11.0, crate::theme_rt::text_dim())),
                        ),
                )
        }))
}

/// Renders a razor-sharp offline QR code matrix using GPUI rectangles (zero network APIs).
pub(crate) fn render_qr_matrix_card(url: &str, cell_px: f32) -> gpui::AnyElement {
    let Some(qr) = QrCode::encode_bytes(url.as_bytes()) else {
        return div()
            .p(px(12.0))
            .rounded(px(10.0))
            .bg(rgb(crate::theme_rt::bg_pill()))
            .text_xs()
            .text_color(rgb(crate::theme_rt::text_dim()))
            .child("URL demasiado larga para QR compacto (máx. 134 bytes).")
            .into_any_element();
    };
    let size = qr.size;
    let rows: Vec<gpui::Div> = (0..size)
        .map(|r| {
            let cells: Vec<gpui::Div> = (0..size)
                .map(|c| {
                    let dark = qr.is_dark(r, c);
                    div()
                        .w(px(cell_px))
                        .h(px(cell_px))
                        .bg(rgb(if dark { 0x0E0F12 } else { 0xFFFFFF }))
                })
                .collect();
            div().flex().flex_row().children(cells)
        })
        .collect();
    div()
        .p(px(10.0))
        .rounded(px(10.0))
        .bg(rgb(0xFFFFFF))
        .flex()
        .flex_col()
        .children(rows)
        .into_any_element()
}
