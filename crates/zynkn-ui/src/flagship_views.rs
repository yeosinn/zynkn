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

#[cfg(target_os = "windows")]
fn local_offset_secs() -> i64 {
    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FileTimeToLocalFileTime(src: *const FileTime, dst: *mut FileTime) -> i32;
    }
    let now_u = crate::shell_types::now_unix_secs();
    let ticks = (now_u.saturating_add(11_644_473_600)).saturating_mul(10_000_000);
    let src = FileTime {
        low: ticks as u32,
        high: (ticks >> 32) as u32,
    };
    let mut dst = FileTime { low: 0, high: 0 };
    if unsafe { FileTimeToLocalFileTime(&src, &mut dst) } != 0 {
        let local_ticks = ((dst.high as u64) << 32) | (dst.low as u64);
        let local_secs = (local_ticks / 10_000_000).saturating_sub(11_644_473_600);
        local_secs as i64 - now_u as i64
    } else {
        0
    }
}

#[cfg(not(target_os = "windows"))]
fn local_offset_secs() -> i64 {
    0
}

/// Converts Unix day number to Gregorian `(year, month 1..=12, day 1..=31)` (Howard Hinnant).
fn civil_from_days(z_in: i64) -> (i64, u32, u32) {
    let z = z_in + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (y + i64::from(m <= 2), m as u32, d as u32)
}

fn day_header_label(day_num: i64, today_day: i64) -> String {
    if day_num < 0 {
        return "Anteriores (sin fecha)".to_string();
    }
    const WEEKDAYS: &[&str] = &["jueves", "viernes", "sábado", "domingo", "lunes", "martes", "miércoles"];
    const MONTHS: &[&str] = &[
        "enero", "febrero", "marzo", "abril", "mayo", "junio",
        "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre",
    ];
    let (y, m, d) = civil_from_days(day_num);
    let wd = WEEKDAYS[day_num.rem_euclid(7) as usize];
    let mo = MONTHS[(m.saturating_sub(1) as usize).min(11)];
    if day_num == today_day {
        format!("Hoy — {wd}, {d} de {mo} de {y}")
    } else if day_num == today_day - 1 {
        format!("Ayer — {wd}, {d} de {mo} de {y}")
    } else {
        format!("{wd}, {d} de {mo} de {y}")
    }
}

/// Full native `zynkn://historial` v2 grouped by day with checkboxes, `HH:MM`, favicons, and batch delete.
pub(crate) fn render_history_full_view(
    shell: &ZynknShell,
    accent: u32,
    cx: &mut Context<ZynknShell>,
) -> impl IntoElement {
    let q = shell.history_search.trim().to_ascii_lowercase();
    let total = shell.history_items.len();
    let search_focused = shell.active_sys_field == 21;
    let tz_off = local_offset_secs();
    let now_local = crate::shell_types::now_unix_secs() as i64 + tz_off;
    let today_day = now_local.div_euclid(86_400);
    let sel_count = shell.history_selected.len();

    // Group matching entries by local day (newest first)
    let mut groups: Vec<(i64, Vec<(usize, String, String, u64)>)> = Vec::new();
    for (orig_idx, item) in shell.history_items.iter().enumerate().rev() {
        if !q.is_empty()
            && !item.title.to_ascii_lowercase().contains(&q)
            && !item.url.to_ascii_lowercase().contains(&q)
        {
            continue;
        }
        let day_key = if item.visited_at == 0 {
            -1
        } else {
            (item.visited_at as i64 + tz_off).div_euclid(86_400)
        };
        if let Some(last) = groups.last_mut()
            && last.0 == day_key
        {
            last.1.push((orig_idx, item.title.clone(), item.url.clone(), item.visited_at));
        } else {
            groups.push((day_key, vec![(orig_idx, item.title.clone(), item.url.clone(), item.visited_at)]));
        }
        if groups.iter().map(|g| g.1.len()).sum::<usize>() >= 200 {
            break;
        }
    }

    let favicons = &shell.favicon_cache;

    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        // Search + Clear toolbar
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
                        .h(px(36.0))
                        .px(px(12.0))
                        .rounded(px(10.0))
                        .bg(rgb(crate::theme_rt::bg_panel()))
                        .border_1()
                        .border_color(rgb(if search_focused {
                            accent
                        } else {
                            crate::theme_rt::border_subtle()
                        }))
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
                        .id("hist-open-clear")
                        .px(px(12.0))
                        .h(px(36.0))
                        .rounded(px(10.0))
                        .bg(rgb(crate::theme_rt::bg_pill()))
                        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                        .border_1()
                        .border_color(rgb(crate::theme_rt::border_subtle()))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.settings_page = Some(crate::settings_view::SettingsSection::Privacy);
                            cx.notify();
                        }))
                        .child(icons::icon(icons::TRASH, 12.5, crate::theme_rt::text_muted()))
                        .child("Borrar datos"),
                ),
        )
        // Multi-select action bar (visible when >= 1 checkbox selected)
        .when(sel_count > 0, |el| {
            el.child(
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(10.0))
                    .bg(rgba((accent << 8) | 0x20))
                    .border_1()
                    .border_color(rgba((accent << 8) | 0x66))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(crate::theme_rt::text_primary()))
                            .child(format!("{sel_count} seleccionado(s)")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("hist-sel-cancel")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(crate::theme_rt::bg_pill()))
                                    .text_xs()
                                    .text_color(rgb(crate::theme_rt::text_muted()))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.history_selected.clear();
                                        cx.notify();
                                    }))
                                    .child("Cancelar"),
                            )
                            .child(
                                div()
                                    .id("hist-sel-delete")
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(7.0))
                                    .bg(rgb(0xEF4444))
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        let to_rm = std::mem::take(&mut s.history_selected);
                                        let mut idx = 0usize;
                                        s.history_items.retain(|_| {
                                            let keep = !to_rm.contains(&idx);
                                            idx += 1;
                                            keep
                                        });
                                        s.session_dirty = true;
                                        cx.notify();
                                    }))
                                    .child("Eliminar"),
                            ),
                    ),
            )
        })
        .when(groups.is_empty(), |el| {
            el.child(
                div()
                    .p(px(28.0))
                    .rounded(px(13.0))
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
        // Day-grouped cards matching clean Chrome-style history UX
        .children(groups.into_iter().map(|(day_key, entries)| {
            let header = day_header_label(day_key, today_day);
            let mut prev_ts: Option<u64> = None;
            let mut rows_el: Vec<gpui::AnyElement> = Vec::with_capacity(entries.len() * 2);
            for (orig_idx, title, url, ts) in entries {
                if let Some(p) = prev_ts
                    && ts > 0
                    && p > ts
                    && (p - ts) >= 600
                {
                    rows_el.push(
                        div()
                            .ml(px(48.0))
                            .w(px(1.5))
                            .h(px(10.0))
                            .bg(rgb(crate::theme_rt::border_strong()))
                            .into_any_element(),
                    );
                }
                prev_ts = Some(ts);
                let time_txt = if ts == 0 {
                    "--:--".to_string()
                } else {
                    let loc = (ts as i64 + tz_off).rem_euclid(86_400);
                    format!("{}:{:02}", loc / 3600, (loc % 3600) / 60)
                };
                let is_sel = shell.history_selected.contains(&orig_idx);
                let dom = crate::extract_domain(&url);
                let fav = favicons.get(&dom.to_ascii_lowercase()).cloned();
                let url_open = url.clone();
                let url_copy = url.clone();
                let disp_title = if title.trim().is_empty() {
                    dom.clone()
                } else {
                    title
                };
                rows_el.push(
                    div()
                        .id(SharedString::from(format!("hist-row-{orig_idx}")))
                        .h(px(34.0))
                        .px(px(10.0))
                        .rounded(px(8.0))
                        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill())))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.open_url_in_new_tab(&url_open, cx);
                        }))
                        // Checkbox
                        .child(
                            div()
                                .id(SharedString::from(format!("hist-chk-{orig_idx}")))
                                .w(px(16.0))
                                .h(px(16.0))
                                .flex_shrink_0()
                                .rounded(px(4.0))
                                .bg(if is_sel {
                                    rgb(accent)
                                } else {
                                    rgba(0x00000000)
                                })
                                .border_1()
                                .border_color(rgb(if is_sel {
                                    accent
                                } else {
                                    crate::theme_rt::border_strong()
                                }))
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    cx.stop_propagation();
                                    if !s.history_selected.remove(&orig_idx) {
                                        s.history_selected.insert(orig_idx);
                                    }
                                    cx.notify();
                                }))
                                .when(is_sel, |c| {
                                    c.child(icons::icon(icons::CHECK, 11.0, 0x0E0F12))
                                }),
                        )
                        // HH:MM timestamp
                        .child(
                            div()
                                .w(px(40.0))
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(rgb(crate::theme_rt::text_dim()))
                                .child(time_txt),
                        )
                        // Favicon
                        .child(crate::favicon_element(fav, 14.0, accent))
                        // Title + Domain inline
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .overflow_hidden()
                                .child(
                                    div()
                                        .max_w(gpui::relative(0.66))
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
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .text_color(rgb(crate::theme_rt::text_dim()))
                                        .child(dom),
                                ),
                        )
                        // Quick copy / remove
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .flex_shrink_0()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("hist-copy-{orig_idx}")))
                                        .p(px(4.0))
                                        .rounded(px(5.0))
                                        .hover(|s| s.bg(rgb(crate::theme_rt::bg_pill_hover())))
                                        .on_click(move |_, _, cx| {
                                            cx.stop_propagation();
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                url_copy.clone(),
                                            ));
                                        })
                                        .child(icons::icon(icons::COPY, 11.5, crate::theme_rt::text_dim())),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("hist-del-{orig_idx}")))
                                        .p(px(4.0))
                                        .rounded(px(5.0))
                                        .hover(|s| s.bg(rgba(0xEF444433)))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            cx.stop_propagation();
                                            if orig_idx < s.history_items.len() {
                                                s.history_items.remove(orig_idx);
                                                s.history_selected.clear();
                                                s.session_dirty = true;
                                                cx.notify();
                                            }
                                        }))
                                        .child(icons::icon(icons::CLOSE_X, 11.5, crate::theme_rt::text_dim())),
                                ),
                        )
                        .into_any_element(),
                );
            }

            div()
                .w_full()
                .p(px(14.0))
                .rounded(px(14.0))
                .bg(rgb(crate::theme_rt::bg_panel()))
                .border_1()
                .border_color(rgb(crate::theme_rt::border_subtle()))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .px(px(6.0))
                        .pb(px(8.0))
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(crate::theme_rt::text_primary()))
                        .child(header),
                )
                .children(rows_el)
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
