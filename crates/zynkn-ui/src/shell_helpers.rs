//! Pure utility helpers for text bounds, favicons, icons, URLs, and profile paths.

use crate::{BG_PILL_HOVER, ONBOARDING_HTML, TEXT_DIM, TEXT_MUTED, TEXT_PRIMARY, WELCOME_HTML, icons};
use gpui::{Image, ImageFormat, ImageSource, ObjectFit, div, img, prelude::*, px, rgb, rgba};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use zynkn_core::{GroupColor, SearchEngine, ThemePreset};
pub(crate) fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(idx, _)| idx)
        .unwrap_or(s.len())
}

pub(crate) fn word_bounds_around(s: &str, char_idx: usize) -> (usize, usize) {
    let chars: Vec<char> = s.chars().collect();
    if chars.is_empty() {
        return (0, 0);
    }
    let idx = char_idx.min(chars.len() - 1);
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    if !is_word(chars[idx]) {
        return (idx, idx + 1);
    }
    let mut start = idx;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    let mut end = idx + 1;
    while end < chars.len() && is_word(chars[end]) {
        end += 1;
    }
    (start, end)
}

pub(crate) fn extract_domain(url: &str) -> String {
    let lower = url.to_ascii_lowercase().replace('\\', "/");
    if lower.starts_with("file://") {
        let base = lower
            .split(['?', '#'])
            .next()
            .unwrap_or(&lower);
        if base.ends_with("/onboarding.html") || base == "file:///onboarding.html" {
            return "zynkn://bienvenida".to_string();
        }
        if base.ends_with("/welcome.html") || base == "file:///welcome.html" {
            return "zynkn://inicio".to_string();
        }
        if base.ends_with("/game.html") || base == "file:///game.html" {
            return "zynkn://juego".to_string();
        }
        return "Archivo local".to_string();
    }
    let without_scheme = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let host = without_scheme.split('/').next().unwrap_or(without_scheme);
    host.strip_prefix("www.").unwrap_or(host).to_string()
}

pub(crate) fn favicon_element(
    fav: Option<Arc<Image>>,
    size_px: f32,
    fallback_color: u32,
) -> gpui::AnyElement {
    if let Some(image) = fav {
        img(ImageSource::Image(image))
            .w(px(size_px))
            .h(px(size_px))
            .flex_shrink_0()
            .rounded(px(3.0))
            .object_fit(ObjectFit::Contain)
            .into_any_element()
    } else {
        icons::icon(icons::GLOBE, size_px, fallback_color).into_any_element()
    }
}

pub(crate) fn load_cached_favicons() -> HashMap<String, Arc<Image>> {
    let mut map = HashMap::new();
    let dir = resolve_profile_dir().join("favicons");
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("png") {
                if let (Some(stem), Ok(bytes)) = (
                    path.file_stem().and_then(|s| s.to_str()),
                    std::fs::read(&path),
                ) {
                    if !bytes.is_empty() {
                        map.insert(
                            stem.to_lowercase(),
                            Arc::new(Image::from_bytes(ImageFormat::Png, bytes)),
                        );
                    }
                }
            }
        }
    }
    map
}

pub(crate) fn svg_icon_btn(
    id: &'static str,
    svg_data: &'static [u8],
    icon_size: f32,
    enabled: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .w(px(28.0))
        .h(px(26.0))
        .rounded(px(7.0))
        .when(enabled, |el| el.hover(|s| s.bg(rgb(BG_PILL_HOVER))))
        .flex()
        .items_center()
        .justify_center()
        .when(enabled, |el| el.cursor_pointer())
        .child(icons::icon(
            svg_data,
            icon_size,
            if enabled { TEXT_MUTED } else { TEXT_DIM },
        ))
}

pub(crate) fn window_control_btn(
    id: &'static str,
    svg_data: &'static [u8],
    is_close: bool,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(36.0))
        .h(px(28.0))
        .rounded(px(6.0))
        .hover(move |s| {
            s.bg(if is_close {
                rgb(0xC42B1C)
            } else {
                rgba(0xFFFFFF16)
            })
        })
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .child(icons::icon(svg_data, 13.0, TEXT_PRIMARY))
}

/// Renders a tab pill wrapped with `on_children_prepainted` for 100% pixel-exact hover preview X!
#[allow(clippy::too_many_arguments)]

pub(crate) fn resolve_profile_dir() -> PathBuf {
    if cfg!(feature = "store-msix") {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let p = PathBuf::from(local).join("ZynkN").join("profile");
            let _ = std::fs::create_dir_all(&p);
            return p;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.to_string_lossy().to_ascii_lowercase().contains("\\windowsapps\\") {
                if let Ok(local) = std::env::var("LOCALAPPDATA") {
                    let p = PathBuf::from(local).join("ZynkN").join("profile");
                    let _ = std::fs::create_dir_all(&p);
                    return p;
                }
            }
            return dir.join(".zynkn-profile");
        }
    }
    PathBuf::from(".zynkn-profile")
}

pub(crate) fn is_onboarding_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase().replace('\\', "/");
    let base = lower.split(['?', '#']).next().unwrap_or(&lower);
    base.ends_with("/onboarding.html") || base == "file:///onboarding.html"
}

pub(crate) fn is_welcome_url(url: &str, welcome_url: &str) -> bool {
    let base = url.split(['?', '#']).next().unwrap_or(url);
    base == welcome_url || base.to_ascii_lowercase().ends_with("/welcome.html")
}

fn percent_encode_param(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                use std::fmt::Write;
                let _ = write!(&mut out, "%{b:02X}");
            }
        }
    }
    out
}

fn resolve_promo_video_url() -> Option<String> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("zynkn-promo.mp4"));
        }
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../website/assets/zynkn-promo.mp4"));
    for cand in candidates {
        if cand.exists() {
            let norm = cand.to_string_lossy().replace('\\', "/");
            return Some(format!("file:///{norm}"));
        }
    }
    None
}

pub(crate) fn format_welcome_url(
    base_url: &str,
    engine: SearchEngine,
    blocked: u64,
    saved_mb: u32,
) -> String {
    format!(
        "{base_url}?search_prefix={}&engine={}&blocked={blocked}&saved_mb={saved_mb}",
        percent_encode_param(engine.search_prefix()),
        percent_encode_param(zynkn_engine::active_engine_label()),
    )
}

pub(crate) fn format_onboarding_url(
    base_url: &str,
    theme: ThemePreset,
    accent: GroupColor,
    engine: SearchEngine,
    compact: bool,
    shield: bool,
    block_3pc: bool,
    https_only: bool,
    auto_sleep: bool,
    doh: zynkn_core::DohProvider,
) -> String {
    let theme_name = match theme {
        ThemePreset::ObsidianOled => "oled",
        ThemePreset::NordAurora => "nord",
        ThemePreset::CatppuccinMocha => "catppuccin",
        ThemePreset::SolarizedDaylight => "daylight",
        ThemePreset::CyberViolet => "cyber",
        ThemePreset::MidnightCosmic => "midnight",
    };
    let acc_name = match accent {
        GroupColor::Iris => "indigo",
        GroupColor::Slate => "indigo",
        GroupColor::Cyan => "cyan",
        GroupColor::Emerald => "emerald",
        GroupColor::Amber => "amber",
        GroupColor::Rose => "rose",
    };
    let eng_name = match engine {
        SearchEngine::Google => "google",
        SearchEngine::Brave => "brave",
        SearchEngine::Bing => "bing",
        SearchEngine::Startpage => "startpage",
        SearchEngine::Perplexity => "perplexity",
        SearchEngine::DuckDuckGo => "duckduckgo",
    };
    let doh_name = match doh {
        zynkn_core::DohProvider::Cloudflare => "cloudflare",
        zynkn_core::DohProvider::CloudflareSecurity => "cloudflare_security",
        zynkn_core::DohProvider::Quad9 => "quad9",
        zynkn_core::DohProvider::AdGuard => "adguard",
        zynkn_core::DohProvider::Auto => "auto",
    };
    let mut q = format!(
        "{base_url}?engine={}&theme={theme_name}&accent={acc_name}&search={eng_name}&compact={}&shield={}&third_party={}&https={}&sleep={}&doh={doh_name}",
        percent_encode_param(zynkn_engine::active_engine_label()),
        if compact { 1 } else { 0 },
        if shield { 1 } else { 0 },
        if block_3pc { 1 } else { 0 },
        if https_only { 1 } else { 0 },
        if auto_sleep { 1 } else { 0 },
    );
    if let Some(vid) = resolve_promo_video_url() {
        q.push_str("&video=");
        q.push_str(&percent_encode_param(&vid));
    }
    q
}

pub(crate) fn ensure_welcome_page(profile_dir: &PathBuf) -> (String, String) {
    let _ = std::fs::create_dir_all(profile_dir);
    let welcome_path = profile_dir.join("welcome.html");
    let _ = std::fs::write(&welcome_path, WELCOME_HTML);
    let onboarding_path = profile_dir.join("onboarding.html");
    let _ = std::fs::write(&onboarding_path, ONBOARDING_HTML);
    let w_norm = welcome_path.to_string_lossy().replace('\\', "/");
    let o_norm = onboarding_path.to_string_lossy().replace('\\', "/");
    (format!("file:///{w_norm}"), format!("file:///{o_norm}"))
}

pub(crate) fn error_log_path() -> PathBuf {
    resolve_profile_dir().join("logs").join("zynkn.log")
}

