//! ZynkN lightweight native extension system (Manifest v1).
//! Loads unpacked extensions from `<profile>/extensions/<id>/manifest.json`.
//! Strictly restricted to matching `http(s)` origins — never injected into `file://` or `zynkn://`.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_matches")]
    pub matches: Vec<String>,
    #[serde(default)]
    pub css: Vec<String>,
    #[serde(default)]
    pub js: Vec<String>,
}

fn default_matches() -> Vec<String> {
    vec!["<all_urls>".to_string()]
}

#[derive(Debug, Clone)]
pub struct LoadedExtension {
    pub manifest: ExtensionManifest,
    pub dir: PathBuf,
    css_contents: Vec<String>,
    js_contents: Vec<String>,
}

/// Ensures the extensions folder exists and seeds a disabled sample extension for contributors.
pub fn ensure_extensions_dir(profile_dir: &Path) -> PathBuf {
    let dir = profile_dir.join("extensions");
    let _ = std::fs::create_dir_all(&dir);

    let sample_dir = dir.join("clean-focus");
    let sample_manifest = sample_dir.join("manifest.json");
    if !sample_manifest.exists() {
        let _ = std::fs::create_dir_all(&sample_dir);
        let manifest = r#"{
  "id": "clean-focus",
  "name": "Modo Lectura Sutil",
  "version": "1.0.0",
  "author": "ZynkN Community",
  "description": "Extensión de ejemplo: suaviza el scroll y añade un sutil halo al enfocar campos de texto.",
  "matches": ["<all_urls>"],
  "css": ["style.css"],
  "js": ["content.js"]
}
"#;
        let css = r#"/* Ejemplo de CSS para extensiones ZynkN */
html { scroll-behavior: smooth !important; }
input:focus, textarea:focus {
  outline: 2px solid rgba(224, 108, 138, 0.55) !important;
  outline-offset: 2px !important;
}
"#;
        let js = r#"// Ejemplo de Content Script para extensiones ZynkN (sandbox aislado por sitio)
if (!window.__zynknCleanFocusLoaded) {
  window.__zynknCleanFocusLoaded = true;
}
"#;
        let _ = std::fs::write(sample_manifest, manifest);
        let _ = std::fs::write(sample_dir.join("style.css"), css);
        let _ = std::fs::write(sample_dir.join("content.js"), js);
    }

    // Extension 2: YouTube Zen (hides Shorts & homepage clutter, opt-in)
    let yt_dir = dir.join("youtube-zen");
    let yt_manifest = yt_dir.join("manifest.json");
    if !yt_manifest.exists() {
        let _ = std::fs::create_dir_all(&yt_dir);
        let _ = std::fs::write(
            yt_manifest,
            r#"{
  "id": "youtube-zen",
  "name": "YouTube Zen",
  "version": "1.0.0",
  "author": "ZynkN Community",
  "description": "Oculta Shorts y distracciones de la portada de YouTube para una vista más limpia.",
  "matches": ["*://*.youtube.com/*"],
  "css": ["style.css"],
  "js": []
}
"#,
        );
        let _ = std::fs::write(
            yt_dir.join("style.css"),
            r#"ytd-rich-section-renderer:has(ytd-rich-shelf-renderer[is-shorts]),
ytd-reel-shelf-renderer,
a[title="Shorts"] {
  display: none !important;
}
"#,
        );
    }

    // Extension 3: Dark Sleek Scrollbars (subtle thin rounded scrollbars across all sites)
    let sb_dir = dir.join("dark-scrollbar");
    let sb_manifest = sb_dir.join("manifest.json");
    if !sb_manifest.exists() {
        let _ = std::fs::create_dir_all(&sb_dir);
        let _ = std::fs::write(
            sb_manifest,
            r#"{
  "id": "dark-scrollbar",
  "name": "Barras de Scroll Finas",
  "version": "1.0.0",
  "author": "ZynkN Community",
  "description": "Sustituye las barras gruesas por barras finas y redondeadas estilo ZynkN.",
  "matches": ["<all_urls>"],
  "css": ["style.css"],
  "js": []
}
"#,
        );
        let _ = std::fs::write(
            sb_dir.join("style.css"),
            r#"::-webkit-scrollbar { width: 8px; height: 8px; }
::-webkit-scrollbar-track { background: transparent; }
::-webkit-scrollbar-thumb {
  background: rgba(160, 168, 190, 0.32);
  border-radius: 999px;
}
::-webkit-scrollbar-thumb:hover { background: rgba(224, 108, 138, 0.65); }
"#,
        );
    }

    dir
}

/// Reads all valid unpacked extensions from `extensions_dir`.
pub fn load_extensions(extensions_dir: &Path) -> Vec<LoadedExtension> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(extensions_dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let manifest_path = path.join("manifest.json");
        let Ok(raw) = std::fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Ok(manifest) = serde_json::from_str::<ExtensionManifest>(&raw) else {
            tracing::warn!("Invalid extension manifest: {}", manifest_path.display());
            continue;
        };
        let mut css_contents = Vec::new();
        for rel in &manifest.css {
            if is_safe_rel(rel) {
                if let Ok(content) = std::fs::read_to_string(path.join(rel)) {
                    css_contents.push(content);
                }
            }
        }
        let mut js_contents = Vec::new();
        for rel in &manifest.js {
            if is_safe_rel(rel) {
                if let Ok(content) = std::fs::read_to_string(path.join(rel)) {
                    js_contents.push(content);
                }
            }
        }
        out.push(LoadedExtension {
            manifest,
            dir: path,
            css_contents,
            js_contents,
        });
    }
    out.sort_by(|a, b| a.manifest.name.cmp(&b.manifest.name));
    out
}

fn is_safe_rel(rel: &str) -> bool {
    !rel.contains("..") && !Path::new(rel).is_absolute()
}

/// Builds a combined JS injection string for all enabled extensions matching `url`.
pub fn build_injection_script(
    exts: &[LoadedExtension],
    disabled_ids: &HashSet<String>,
    url: &str,
) -> Option<String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return None;
    }
    let mut bundle = String::new();
    for ext in exts {
        if disabled_ids.contains(&ext.manifest.id) {
            continue;
        }
        if !ext
            .manifest
            .matches
            .iter()
            .any(|pat| url_matches_pattern(url, pat))
        {
            continue;
        }
        for css in &ext.css_contents {
            if let Ok(css_json) = serde_json::to_string(css) {
                let id_json = serde_json::to_string(&format!("__zynkn-ext-{}", ext.manifest.id))
                    .unwrap_or_else(|_| "\"__zynkn-ext\"".to_string());
                bundle.push_str(&format!(
                    "(function(){{try{{if(!document.getElementById({id_json})){{const s=document.createElement('style');s.id={id_json};s.textContent={css_json};(document.head||document.documentElement).appendChild(s);}}}}catch(_){{}}}})();\n"
                ));
            }
        }
        for js in &ext.js_contents {
            bundle.push_str("(function(){try{\n");
            bundle.push_str(js);
            bundle.push_str("\n}catch(e){console.warn('[ZynkN ext]', e);}})();\n");
        }
    }
    if bundle.is_empty() {
        None
    } else {
        Some(bundle)
    }
}

pub fn url_matches_pattern(url: &str, pattern: &str) -> bool {
    let pat = pattern.trim();
    if pat == "*" || pat == "<all_urls>" {
        return true;
    }
    let parts: Vec<&str> = pat.split('*').collect();
    if parts.len() == 1 {
        return url == pat;
    }
    let mut cursor = url;
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty() {
            continue;
        }
        if i == 0 {
            if let Some(rest) = cursor.strip_prefix(part) {
                cursor = rest;
            } else {
                return false;
            }
        } else if let Some(idx) = cursor.find(part) {
            cursor = &cursor[idx + part.len()..];
        } else {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_common_extension_patterns() {
        assert!(url_matches_pattern("https://www.youtube.com/watch?v=1", "<all_urls>"));
        assert!(url_matches_pattern("https://www.youtube.com/watch?v=1", "*://*.youtube.com/*"));
        assert!(!url_matches_pattern("https://github.com/rust-lang", "*://*.youtube.com/*"));
    }
}
