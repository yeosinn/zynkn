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
    #[serde(default)]
    pub popup: Option<String>,
    #[serde(default)]
    pub category: String,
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

    seed_extended_catalog(&dir);
    dir
}

/// Seeds the expanded v0.3.0 catalog of 10 native extensions (with HTML/CSS/JS popups!).
pub fn seed_extended_catalog(dir: &Path) {
    let write_if_missing = |sub: &str, file: &str, content: &str| {
        let folder = dir.join(sub);
        let p = folder.join(file);
        if !p.exists() {
            let _ = std::fs::create_dir_all(&folder);
            let _ = std::fs::write(p, content);
        }
    };
    let overwrite_manifest_for_popup = |sub: &str, content: &str| {
        let folder = dir.join(sub);
        let p = folder.join("manifest.json");
        let needs = std::fs::read_to_string(&p)
            .map(|r| !r.contains("\"popup\""))
            .unwrap_or(true);
        if needs {
            let _ = std::fs::create_dir_all(&folder);
            let _ = std::fs::write(p, content);
        }
    };

    let popup_css = r#"*{box-sizing:border-box;margin:0;padding:0;font-family:"Segoe UI",system-ui,sans-serif}
body{background:#121319;color:#f3f4f6;padding:12px;font-size:12.5px}
h3{font-size:13.5px;margin-bottom:4px;font-weight:650}
p{color:#9ca3af;font-size:11.5px;margin-bottom:10px;line-height:1.4}
.btn{display:flex;align-items:center;justify-content:center;width:100%;height:32px;border-radius:8px;border:1px solid #2e313c;background:#23252c;color:#f3f4f6;font-size:12px;font-weight:600;cursor:pointer;margin-top:6px;transition:.15s}
.btn:hover{background:#2e313c}
.btn.pri{background:#8b7cff;color:#0b0c12;border:none}
.btn.pri:hover{filter:brightness(1.08)}
.row{display:flex;gap:6px;margin-top:6px}
input[type=range]{width:100%;accent-color:#e06c8a;margin:6px 0}
.val{font-weight:700;color:#e06c8a}"#;

    let bridge_js = |id: &str| {
        format!(
            r#"function runActive(js){{const m='__ZYNKN_EXT__:{id}:'+JSON.stringify({{type:'exec',js}});if(window.chrome&&window.chrome.webview)window.chrome.webview.postMessage(m);}}"#
        )
    };

    // 1. YouTube Zen (with interactive popup!)
    overwrite_manifest_for_popup(
        "youtube-zen",
        r#"{
  "id": "youtube-zen",
  "name": "YouTube Zen",
  "version": "2.0.0",
  "author": "ZynkN",
  "category": "Productividad",
  "description": "Oculta Shorts, comentarios y recomendaciones con interruptores rápidos en su popup.",
  "matches": ["*://*.youtube.com/*"],
  "css": ["style.css"],
  "js": [],
  "popup": "popup.html"
}
"#,
    );
    write_if_missing(
        "youtube-zen",
        "popup.html",
        &format!(
            r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>YouTube Zen</title><style>{popup_css}</style></head><body>
<h3>YouTube Zen</h3><p>Limpia distracciones en la pestaña activa de YouTube.</p>
<button class="btn pri" onclick="runActive(`document.querySelectorAll('#comments,ytd-comments').forEach(e=>e.style.display=e.style.display==='none'?'':'none')`)">Alternar comentarios</button>
<button class="btn" onclick="runActive(`document.querySelectorAll('#related').forEach(e=>e.style.display=e.style.display==='none'?'':'none')`)">Alternar barra lateral</button>
<button class="btn" onclick="runActive(`document.querySelectorAll('ytd-rich-section-renderer:has(ytd-rich-shelf-renderer[is-shorts]),ytd-reel-shelf-renderer').forEach(e=>e.style.display='none')`)">Ocultar Shorts ahora</button>
<script>{}</script></body></html>"#,
            bridge_js("youtube-zen")
        ),
    );

    // 2. Dark Scrollbar & Dimmer
    overwrite_manifest_for_popup(
        "dark-scrollbar",
        r#"{
  "id": "dark-scrollbar",
  "name": "Scroll Fino & Brillo",
  "version": "2.0.0",
  "author": "ZynkN",
  "category": "Visual",
  "description": "Barras de scroll redondeadas y regulador de brillo por pestaña.",
  "matches": ["<all_urls>"],
  "css": ["style.css"],
  "js": [],
  "popup": "popup.html"
}
"#,
    );
    write_if_missing(
        "dark-scrollbar",
        "popup.html",
        &format!(
            r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Scroll Fino & Brillo</title><style>{popup_css}</style></head><body>
<h3>Regulador de brillo</h3><body>
<h3>Regulador de brillo</h3><p>Ajusta la luminosidad de la página actual: <span class="val" id="v">100%</span></p>
<input type="range" min="45" max="115" value="100" id="r" />
<button class="btn" onclick="setB(100)">Restablecer (100%)</button>
<script>{}function setB(x){{document.getElementById('r').value=x;document.getElementById('v').textContent=x+'%';runActive(`document.documentElement.style.filter='${{x==100?'':'brightness('+(x/100)+')'}}'`);}}
document.getElementById('r').addEventListener('input',e=>setB(e.target.value));</script></body></html>"#,
            bridge_js("dark-scrollbar")
        ),
    );

    // 3. Video Speed Controller
    write_if_missing(
        "video-speed",
        "manifest.json",
        r#"{
  "id": "video-speed",
  "name": "Velocidad de Vídeo",
  "version": "1.0.0",
  "author": "ZynkN",
  "category": "Multimedia",
  "description": "Controla la velocidad de cualquier vídeo HTML5 (0.5× a 4×) desde su popup.",
  "matches": ["<all_urls>"],
  "css": [],
  "js": [],
  "popup": "popup.html"
}
"#,
    );
    write_if_missing(
        "video-speed",
        "popup.html",
        &format!(
            r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Velocidad de Vídeo</title><style>{popup_css}</style></head><body>
<h3>Velocidad HTML5</h3><body>
<h3>Velocidad HTML5</h3><p>Velocidad actual: <span class="val" id="v">1.0×</span></p>
<div class="row">
  <button class="btn" onclick="sp(0.75)">0.75×</button>
  <button class="btn pri" onclick="sp(1)">1×</button>
  <button class="btn" onclick="sp(1.5)">1.5×</button>
</div>
<div class="row">
  <button class="btn" onclick="sp(2)">2×</button>
  <button class="btn" onclick="sp(2.5)">2.5×</button>
  <button class="btn" onclick="sp(3.5)">3.5×</button>
</div>
<script>{}function sp(v){{document.getElementById('v').textContent=v+'×';runActive(`document.querySelectorAll('video').forEach(x=>x.playbackRate=${{v}})`);}}</script></body></html>"#,
            bridge_js("video-speed")
        ),
    );

    // 4. Audio Booster 200%
    write_if_missing(
        "audio-boost",
        "manifest.json",
        r#"{
  "id": "audio-boost",
  "name": "Audio Booster 200%",
  "version": "1.0.0",
  "author": "ZynkN",
  "category": "Multimedia",
  "description": "Amplifica el volumen de la pestaña activa hasta un 200 % con Web Audio API.",
  "matches": ["<all_urls>"],
  "css": [],
  "js": [],
  "popup": "popup.html"
}
"#,
    );
    write_if_missing(
        "audio-boost",
        "popup.html",
        &format!(
            r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Audio Booster 200%</title><style>{popup_css}</style></head><body>
<h3>Audio Booster</h3><body>
<h3>Audio Booster</h3><p>Ganancia activa: <span class="val" id="v">100%</span></p>
<input type="range" min="100" max="200" step="10" value="100" id="r" />
<button class="btn" onclick="setG(100)">Normal (100%)</button>
<script>{}function setG(p){{document.getElementById('r').value=p;document.getElementById('v').textContent=p+'%';const g=p/100;runActive(`(function(){{if(!window.__zynknGain){{const m=document.querySelector('video,audio');if(!m)return;const ctx=new (window.AudioContext||window.webkitAudioContext)();const src=ctx.createMediaElementSource(m);const gn=ctx.createGain();src.connect(gn);gn.connect(ctx.destination);window.__zynknGain=gn;}}window.__zynknGain.gain.value=${{g}};}})()`);}}
document.getElementById('r').addEventListener('input',e=>setG(e.target.value));</script></body></html>"#,
            bridge_js("audio-boost")
        ),
    );

    // 5. Twitch Theater+
    write_if_missing(
        "twitch-theater",
        "manifest.json",
        r#"{
  "id": "twitch-theater",
  "name": "Twitch Theater+",
  "version": "1.0.0",
  "author": "ZynkN",
  "category": "Multimedia",
  "description": "Oculta paneles promocionales y alterna el chat en directos de Twitch.",
  "matches": ["*://*.twitch.tv/*"],
  "css": ["style.css"],
  "js": [],
  "popup": "popup.html"
}
"#,
    );
    write_if_missing(
        "twitch-theater",
        "style.css",
        r#"[data-a-target="top-nav-get-bits-button"],.community-highlight-stack__scroll-area{display:none !important}"#,
    );
    write_if_missing(
        "twitch-theater",
        "popup.html",
        &format!(
            r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Twitch Theater+</title><style>{popup_css}</style></head><body>
<h3>Twitch Theater+</h3><body>
<h3>Twitch Theater+</h3><p>Controles limpios para el directo abierto.</p>
<button class="btn pri" onclick="runActive(`const b=document.querySelector('[aria-label*=\"chat\" i],[data-a-target=\"right-column__toggle-collapse-btn\"]');if(b)b.click();`)">Mostrar / Ocultar chat</button>
<button class="btn" onclick="runActive(`const t=document.querySelector('[data-a-target=\"player-theatre-mode-button\"]');if(t)t.click();`)">Alternar modo teatro</button>
<script>{}</script></body></html>"#,
            bridge_js("twitch-theater")
        ),
    );

    // 6. Auto-Dark OLED
    write_if_missing(
        "oled-dark",
        "manifest.json",
        r#"{
  "id": "oled-dark",
  "name": "OLED Negro Puro",
  "version": "1.0.0",
  "author": "ZynkN",
  "category": "Visual",
  "description": "Aplica fondo #000 puro en GitHub, Reddit, X y Wikipedia para pantallas OLED.",
  "matches": ["*://*.github.com/*","*://*.reddit.com/*","*://*.x.com/*","*://*.wikipedia.org/*"],
  "css": ["style.css"],
  "js": []
}
"#,
    );
    write_if_missing(
        "oled-dark",
        "style.css",
        r#"html,body{background:#000000 !important}"#,
    );

    // 7. Cosmetic Ad Filter
    write_if_missing(
        "cosmetic-filter",
        "manifest.json",
        r#"{
  "id": "cosmetic-filter",
  "name": "Filtro Cosmético",
  "version": "1.0.0",
  "author": "ZynkN",
  "category": "Privacidad",
  "description": "Oculta huecos vacíos de anuncios y avisos de cookies flotantes comunes.",
  "matches": ["<all_urls>"],
  "css": ["style.css"],
  "js": []
}
"#,
    );
    write_if_missing(
        "cosmetic-filter",
        "style.css",
        r#".adsbygoogle,ins.adsbygoogle,[id^="google_ads_"],[id^="div-gpt-ad"],.cookie-banner,#onetrust-banner-sdk,.cc-window{display:none !important}"#,
    );

    // 8. Pomodoro Cósmico
    write_if_missing(
        "pomodoro-timer",
        "manifest.json",
        r#"{
  "id": "pomodoro-timer",
  "name": "Pomodoro Cósmico",
  "version": "1.0.0",
  "author": "ZynkN",
  "category": "Productividad",
  "description": "Temporizador minimalista 25/5 directo en tu barra de extensiones.",
  "matches": ["<all_urls>"],
  "css": [],
  "js": [],
  "popup": "popup.html"
}
"#,
    );
    write_if_missing(
        "pomodoro-timer",
        "popup.html",
        &format!(
            r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Pomodoro Cósmico</title><style>{popup_css}.clock{{font-size:34px;font-weight:750;text-align:center;margin:10px 0;letter-spacing:-1px}}</style></head><body>
<h3>Pomodoro Cósmico</h3><div class="clock" id="c">25:00</div>
<div class="row"><button class="btn pri" onclick="toggle()" id="b">Iniciar</button><button class="btn" onclick="reset(25)">25m</button><button class="btn" onclick="reset(5)">5m</button></div>
<script>let left=1500,t=null;function draw(){{const m=String(Math.floor(left/60)).padStart(2,'0'),s=String(left%60).padStart(2,'0');document.getElementById('c').textContent=m+':'+s;}}
function reset(min){{clearInterval(t);t=null;left=min*60;document.getElementById('b').textContent='Iniciar';draw();}}
function toggle(){{if(t){{clearInterval(t);t=null;document.getElementById('b').textContent='Seguir';return;}}document.getElementById('b').textContent='Pausar';t=setInterval(()=>{{if(left>0){{left--;draw();}}else{{clearInterval(t);t=null;document.getElementById('b').textContent='¡Hecho!';}}}},1000);}}</script></body></html>"#
        ),
    );

    // 9. Modo Lectura (instant clean article reader toggle!)
    write_if_missing(
        "reader-mode",
        "manifest.json",
        r#"{
  "id": "reader-mode",
  "name": "Modo Lectura",
  "version": "1.0.0",
  "author": "ZynkN",
  "category": "Productividad",
  "description": "Simplifica artículos largos para leer cómodo en modo oscuro o sepia.",
  "matches": ["<all_urls>"],
  "css": [],
  "js": [],
  "popup": "popup.html"
}
"#,
    );
    write_if_missing(
        "reader-mode",
        "popup.html",
        &format!(
            r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Modo Lectura</title><style>{popup_css}</style></head><body>
<h3>Modo Lectura</h3><body>
<h3>Modo Lectura</h3><p>Limpia barras y ajusta el ancho de texto del artículo.</p>
<button class="btn pri" onclick="runActive(`document.querySelectorAll('nav,aside,footer,header').forEach(e=>e.style.display='none');document.body.style.maxWidth='720px';document.body.style.margin='0 auto';document.body.style.padding='32px';document.body.style.fontSize='18px';document.body.style.lineHeight='1.65';`)">Activar lectura limpia</button>
<button class="btn" onclick="runActive(`location.reload()`)">Restaurar página</button>
<script>{}</script></body></html>"#,
            bridge_js("reader-mode")
        ),
    );

    // 10. Notas Rápidas (Scratchpad offline!)
    write_if_missing(
        "quick-notes",
        "manifest.json",
        r#"{
  "id": "quick-notes",
  "name": "Notas Rápidas",
  "version": "1.0.0",
  "author": "ZynkN",
  "category": "Productividad",
  "description": "Bloc de notas persistente en tu barra de extensiones (guardado automático).",
  "matches": ["<all_urls>"],
  "css": [],
  "js": [],
  "popup": "popup.html"
}
"#,
    );
    write_if_missing(
        "quick-notes",
        "popup.html",
        &format!(
            r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>Notas Rápidas</title><style>{popup_css}textarea{{width:100%;height:165px;border-radius:10px;border:1px solid #2e313c;background:#0d0e14;color:#f3f4f6;padding:9px;font-size:12px;resize:none;outline:none}}</style></head><body>
<h3>Notas rápidas</h3><textarea id="n" placeholder="Escribe algo… se guarda solo."></textarea>
<script>const el=document.getElementById('n');el.value=localStorage.getItem('zynkn_notes')||'';el.addEventListener('input',()=>localStorage.setItem('zynkn_notes',el.value));</script></body></html>"#
        ),
    );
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
