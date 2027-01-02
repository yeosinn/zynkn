//! ZynkN native extension system (Manifest v2 + Store catalog + Userscripts `.user.js`/`.user.css`).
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
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default = "default_accent")]
    pub accent: String,
    #[serde(default)]
    pub verified: bool,
    #[serde(default)]
    pub is_userscript: bool,
    #[serde(default)]
    pub connect: Vec<String>,
}

fn default_matches() -> Vec<String> {
    vec!["<all_urls>".to_string()]
}
fn default_icon() -> String {
    "puzzle".to_string()
}
fn default_accent() -> String {
    "#8b7cff".to_string()
}

#[derive(Debug, Clone)]
pub struct LoadedExtension {
    pub manifest: ExtensionManifest,
    pub dir: PathBuf,
    css_contents: Vec<String>,
    js_contents: Vec<String>,
}

/// Complete offline-capable Store item containing its files so 1-click install works anytime.
#[derive(Debug, Clone)]
pub struct CatalogItem {
    pub manifest: ExtensionManifest,
    pub preinstalled: bool,
    pub css: Option<&'static str>,
    pub js: Option<&'static str>,
    pub popup_html: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserscriptMeta {
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub matches: Vec<String>,
    pub connect: Vec<String>,
}

pub const CATEGORIES: &[&str] = &[
    "Todas",
    "Multimedia",
    "Productividad",
    "Visual",
    "Privacidad",
    "Dev",
];

const SHARED_POPUP_CSS: &str = r#":root{
  --bg:#0e1018;--card:#171a26;--card-hi:#1f2333;--border:rgba(255,255,255,.10);
  --text:#f3f5fc;--muted:#9aa5bd;--dim:#6e7891;--accent:#8b7cff;--btn-fg:#08090f;
}
html[data-theme="oled"],body[data-theme="oled"]{--bg:#000000;--card:#0b0c10;--card-hi:#15171e;}
html[data-theme="nord"],body[data-theme="nord"]{--bg:#242933;--card:#2e3440;--card-hi:#3b4252;}
html[data-theme="catppuccin"],body[data-theme="catppuccin"]{--bg:#11111b;--card:#1e1e2e;--card-hi:#2a2c40;}
html[data-theme="cyber"],body[data-theme="cyber"]{--bg:#0b0618;--card:#180e30;--card-hi:#241546;}
html[data-theme="daylight"],body[data-theme="daylight"]{
  --bg:#f4f6fb;--card:#ffffff;--card-hi:#eef2f8;--border:rgba(15,23,42,.12);
  --text:#0f172a;--muted:#475569;--dim:#64748b;--btn-fg:#ffffff;
}
*{box-sizing:border-box;margin:0;padding:0;font-family:"Segoe UI",system-ui,-apple-system,sans-serif;}
html,body{background:var(--bg);color:var(--text);font-size:12.5px;min-height:100vh;}
body{padding:14px;display:flex;flex-direction:column;gap:10px;}
.hdr{display:flex;align-items:center;gap:10px;}
.ico{width:34px;height:34px;border-radius:10px;display:grid;place-items:center;
  background:color-mix(in srgb,var(--accent) 22%,transparent);
  border:1px solid color-mix(in srgb,var(--accent) 42%,transparent);color:var(--accent);
  font-weight:700;font-size:14px;flex-shrink:0;}
.hdr h1{font-size:14px;font-weight:700;line-height:1.15;}
.hdr small{display:block;font-size:11px;color:var(--dim);margin-top:1px;}
.card{background:var(--card);border:1px solid var(--border);border-radius:12px;padding:11px;display:flex;flex-direction:column;gap:8px;}
p.sub{color:var(--muted);font-size:11.6px;line-height:1.42;}
.btn{height:33px;padding:0 12px;border-radius:9px;border:1px solid var(--border);
  background:var(--card-hi);color:var(--text);font-size:12px;font-weight:600;
  cursor:pointer;display:inline-flex;align-items:center;justify-content:center;gap:6px;
  transition:filter .15s,border-color .15s,transform .12s;width:100%;}
.btn:hover{border-color:var(--accent);filter:brightness(1.06);}
.btn:active{transform:scale(.985);}
.btn.pri{background:var(--accent);color:var(--btn-fg);border-color:transparent;}
.row{display:flex;gap:7px;}
.row .btn{flex:1;}
.val{font-weight:700;color:var(--accent);}
input[type=range]{width:100%;accent-color:var(--accent);height:6px;cursor:pointer;}
textarea,input[type=text],select{width:100%;border-radius:9px;border:1px solid var(--border);
  background:var(--bg);color:var(--text);padding:8px 10px;font-size:12px;outline:none;}
textarea:focus,input[type=text]:focus,select:focus{border-color:var(--accent);}
textarea{min-height:150px;resize:vertical;line-height:1.45;}
.clock{font-size:40px;font-weight:750;text-align:center;letter-spacing:-1.5px;margin:4px 0;}
.pill{display:inline-flex;align-items:center;gap:5px;padding:3px 9px;border-radius:999px;
  background:color-mix(in srgb,var(--accent) 16%,transparent);color:var(--accent);font-size:10.5px;font-weight:650;}
.toast{position:fixed;left:14px;right:14px;bottom:12px;padding:7px 11px;border-radius:9px;
  background:var(--card-hi);border:1px solid var(--accent);color:var(--text);font-size:11.5px;
  text-align:center;opacity:0;pointer-events:none;transition:opacity .2s;}
.toast.show{opacity:1;}
.swatch-box{height:38px;border-radius:9px;border:1px solid var(--border);display:grid;place-items:center;font-weight:700;font-family:Consolas,monospace;font-size:12px;}
"#;

const SHARED_POPUP_JS: &str = r#"(function(){
  const p = new URLSearchParams(location.search);
  const th = p.get('theme') || 'midnight';
  const ac = p.get('accent');
  document.documentElement.dataset.theme = th;
  document.body.dataset.theme = th;
  if (ac && /^#[0-9a-fA-F]{6}$/.test(ac)) document.documentElement.style.setProperty('--accent', ac);
  window.zynknExec = function(extId, js){
    const m = '__ZYNKN_EXT__:' + extId + ':' + JSON.stringify({ type: 'exec', js });
    try { if (window.chrome && window.chrome.webview) window.chrome.webview.postMessage(m); } catch (_) {}
  };
  window.zynknToast = function(msg){
    let el = document.getElementById('__zk_toast');
    if (!el) { el = document.createElement('div'); el.id='__zk_toast'; el.className='toast'; document.body.appendChild(el); }
    el.textContent = msg; el.classList.add('show');
    clearTimeout(window.__zk_t); window.__zk_t = setTimeout(()=>el.classList.remove('show'), 1400);
  };
})();
"#;

fn safe_hex_color(raw: &str) -> &str {
    let t = raw.trim();
    if t.len() == 7 && t.starts_with('#') && t[1..].bytes().all(|b| b.is_ascii_hexdigit()) {
        t
    } else {
        "#8b7cff"
    }
}

fn wrap_popup(title: &str, icon_glyph: &str, accent: &str, subtitle: &str, body_html: &str) -> String {
    let esc_title = crate::error_pages::escape_html(title);
    let esc_icon = crate::error_pages::escape_html(icon_glyph);
    let esc_sub = crate::error_pages::escape_html(subtitle);
    let safe_accent = safe_hex_color(accent);
    format!(
        r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'none'; base-uri 'none'; form-action 'none'"><title>{esc_title}</title><link rel="stylesheet" href="../_shared/popup.css"></head><body style="--accent:{safe_accent}"><div class="hdr"><div class="ico">{esc_icon}</div><div><h1>{esc_title}</h1><small>{esc_sub}</small></div></div>{body_html}<script src="../_shared/popup.js"></script></body></html>"#
    )
}

fn manifest_obj(
    id: &str,
    name: &str,
    version: &str,
    category: &str,
    icon: &str,
    accent: &str,
    description: &str,
    matches: &[&str],
    has_css: bool,
    has_js: bool,
    has_popup: bool,
) -> ExtensionManifest {
    ExtensionManifest {
        id: id.to_string(),
        name: name.to_string(),
        version: version.to_string(),
        author: "ZynkN".to_string(),
        description: description.to_string(),
        matches: matches.iter().map(|s| s.to_string()).collect(),
        css: if has_css { vec!["style.css".into()] } else { vec![] },
        js: if has_js { vec!["content.js".into()] } else { vec![] },
        popup: if has_popup { Some("popup.html".into()) } else { None },
        category: category.to_string(),
        icon: icon.to_string(),
        accent: accent.to_string(),
        verified: true,
        is_userscript: false,
        connect: vec![],
    }
}

/// Complete curated catalog of 20 useful ZynkN extensions (5 preinstalled + 15 Store 1-click).
pub fn catalog() -> Vec<CatalogItem> {
    let mut items = Vec::with_capacity(20);

    // ===== 1..5 PREINSTALLED ESSENTIALS =====
    items.push(CatalogItem {
        manifest: manifest_obj(
            "youtube-zen", "YouTube Zen", "2.1.0", "Multimedia", "play", "#ef4444",
            "Oculta Shorts, comentarios y recomendaciones con interruptores rápidos.",
            &["*://*.youtube.com/*"], true, false, true,
        ),
        preinstalled: true,
        css: Some("ytd-rich-section-renderer:has(ytd-rich-shelf-renderer[is-shorts]),ytd-reel-shelf-renderer,a[title=\"Shorts\"]{display:none !important}"),
        js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "YouTube Zen", "▶", "#ef4444", "Foco limpio en YouTube",
            r#"<div class="card"><p class="sub">Limpia distracciones en la pestaña activa al instante.</p>
<button class="btn pri" onclick="zynknExec('youtube-zen',`document.querySelectorAll('#comments,ytd-comments').forEach(e=>e.style.display=e.style.display==='none'?'':'none')`);zynknToast('Comentarios alternados')">Alternar comentarios</button>
<button class="btn" onclick="zynknExec('youtube-zen',`document.querySelectorAll('#related').forEach(e=>e.style.display=e.style.display==='none'?'':'none')`);zynknToast('Barra lateral alternada')">Alternar barra lateral</button>
<button class="btn" onclick="zynknExec('youtube-zen',`document.querySelectorAll('ytd-rich-section-renderer:has(ytd-rich-shelf-renderer[is-shorts]),ytd-reel-shelf-renderer').forEach(e=>e.style.display='none')`);zynknToast('Shorts ocultados')">Ocultar Shorts ahora</button>
<button class="btn" onclick="zynknExec('youtube-zen',`document.querySelectorAll('#masthead-container').forEach(e=>e.style.display=e.style.display==='none'?'':'none')`);zynknToast('Cabecera alternada')">Alternar cabecera</button></div>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "video-speed", "Velocidad de Vídeo", "2.0.0", "Multimedia", "gauge", "#8b7cff",
            "Control preciso (0.25× a 4×) y saltos rápidos para cualquier vídeo HTML5.",
            &["<all_urls>"], false, false, true,
        ),
        preinstalled: true,
        css: None,
        js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Velocidad de Vídeo", "×", "#8b7cff", "Control universal HTML5",
            r#"<div class="card"><p class="sub">Velocidad actual: <span class="val" id="v">1.00×</span></p>
<input type="range" id="r" min="0.25" max="4" step="0.05" value="1" oninput="sp(this.value)">
<div class="row"><button class="btn" onclick="sp(0.75)">0.75×</button><button class="btn pri" onclick="sp(1)">1×</button><button class="btn" onclick="sp(1.5)">1.5×</button></div>
<div class="row"><button class="btn" onclick="sp(2)">2×</button><button class="btn" onclick="sp(2.5)">2.5×</button><button class="btn" onclick="sp(3.5)">3.5×</button></div>
<div class="row"><button class="btn" onclick="jump(-10)">−10 s</button><button class="btn" onclick="jump(10)">+10 s</button></div></div>
<script>function sp(v){v=Number(v);document.getElementById('r').value=v;document.getElementById('v').textContent=v.toFixed(2)+'×';zynknExec('video-speed',`document.querySelectorAll('video').forEach(x=>x.playbackRate=${v})`);}
function jump(d){zynknExec('video-speed',`document.querySelectorAll('video').forEach(x=>x.currentTime=Math.max(0,x.currentTime+(${d})))`);}</script>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "audio-boost", "Audio Booster 200%", "2.0.0", "Multimedia", "volume", "#f59e0b",
            "Amplifica sonido bajo hasta un 250 % con Web Audio API y botón Mute.",
            &["<all_urls>"], false, false, true,
        ),
        preinstalled: true,
        css: None,
        js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Audio Booster", "🔊", "#f59e0b", "Ganancia Web Audio API",
            r#"<div class="card"><p class="sub">Nivel de volumen: <span class="val" id="v">100%</span></p>
<input type="range" id="r" min="100" max="250" step="10" value="100" oninput="setG(this.value)">
<div class="row"><button class="btn" onclick="setG(100)">100%</button><button class="btn" onclick="setG(150)">150%</button><button class="btn pri" onclick="setG(200)">200%</button></div>
<button class="btn" onclick="zynknExec('audio-boost',`document.querySelectorAll('video,audio').forEach(m=>m.muted=!m.muted)`);zynknToast('Audio silenciado/activado')">Alternar Mute</button></div>
<script>function setG(p){document.getElementById('r').value=p;document.getElementById('v').textContent=p+'%';const g=p/100;zynknExec('audio-boost',`(function(){if(!window.__zkGain){const m=document.querySelector('video,audio');if(!m)return;const c=new (window.AudioContext||window.webkitAudioContext)();const s=c.createMediaElementSource(m);const gn=c.createGain();s.connect(gn);gn.connect(c.destination);window.__zkGain=gn;}window.__zkGain.gain.value=${g};})()`);}</script>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "twitch-theater", "Twitch Theater+", "2.0.0", "Multimedia", "tv", "#9146ff",
            "Oculta paneles promocionales y ofrece modo teatro y chat en 1 clic.",
            &["*://*.twitch.tv/*"], true, false, true,
        ),
        preinstalled: true,
        css: Some("[data-a-target=\"top-nav-get-bits-button\"],.community-highlight-stack__scroll-area{display:none !important}"),
        js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Twitch Theater+", "T", "#9146ff", "Directos más limpios",
            r#"<div class="card"><p class="sub">Controles rápidos sobre el directo abierto en Twitch.</p>
<button class="btn pri" onclick="zynknExec('twitch-theater',`const t=document.querySelector('[data-a-target=\"player-theatre-mode-button\"]');if(t)t.click();`)">Alternar modo teatro</button>
<button class="btn" onclick="zynknExec('twitch-theater',`const b=document.querySelector('[aria-label*=\"chat\" i],[data-a-target=\"right-column__toggle-collapse-btn\"]');if(b)b.click();`)">Mostrar / Ocultar chat</button>
<button class="btn" onclick="zynknExec('twitch-theater',`document.querySelectorAll('video').forEach(v=>v.muted=!v.muted)`)">Silenciar reproductor</button></div>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "quick-notes", "Notas Rápidas Pro", "2.0.0", "Productividad", "note", "#22d3ee",
            "Bloc de notas persistente con guardado automático y exportación .txt.",
            &["<all_urls>"], false, false, true,
        ),
        preinstalled: true,
        css: None,
        js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Notas Rápidas", "✎", "#22d3ee", "Guardado automático local",
            r#"<div class="card"><textarea id="n" placeholder="Apunta ideas, comandos o enlaces… se guarda solo."></textarea>
<div class="row"><button class="btn pri" onclick="cp()">Copiar todo</button><button class="btn" onclick="dl()">Exportar .txt</button><button class="btn" onclick="clr()">Limpiar</button></div></div>
<script>const el=document.getElementById('n');el.value=localStorage.getItem('zynkn_notes')||'';
el.addEventListener('input',()=>localStorage.setItem('zynkn_notes',el.value));
function cp(){navigator.clipboard?.writeText(el.value);zynknToast('Copiado al portapapeles');}
function clr(){if(confirm('¿Borrar la nota?')){el.value='';localStorage.removeItem('zynkn_notes');}}
function dl(){const a=document.createElement('a');a.href=URL.createObjectURL(new Blob([el.value],{type:'text/plain'}));a.download='zynkn-notas.txt';a.click();}</script>"#,
        ).into_boxed_str())),
    });

    // ===== 6..20 STORE-INSTALLABLE EXTENSIONS =====
    items.push(CatalogItem {
        manifest: manifest_obj(
            "pip-universal", "PiP Universal", "1.0.0", "Multimedia", "pip", "#ec4899",
            "Activa Picture-in-Picture en cualquier vídeo HTML5 aunque la web no tenga botón.",
            &["<all_urls>"], false, false, true,
        ),
        preinstalled: false, css: None, js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "PiP Universal", "⧉", "#ec4899", "Ventana flotante de vídeo",
            r#"<div class="card"><p class="sub">Extrae el vídeo principal de la pestaña activa a una ventana siempre visible.</p>
<button class="btn pri" onclick="zynknExec('pip-universal',`(async()=>{const v=[...document.querySelectorAll('video')].sort((a,b)=>b.clientWidth-a.clientWidth)[0];if(!v)return;v.removeAttribute('disablePictureInPicture');if(document.pictureInPictureElement)await document.exitPictureInPicture();else await v.requestPictureInPicture();})()`);zynknToast('PiP alternado')">Activar / Salir de PiP</button></div>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "frame-capture", "Captura de Fotograma", "1.0.0", "Multimedia", "camera", "#06b6d4",
            "Guarda el fotograma exacto de cualquier vídeo abierto como imagen PNG.",
            &["<all_urls>"], false, false, true,
        ),
        preinstalled: false, css: None, js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Captura de Fotograma", "◎", "#06b6d4", "Exportar frame en PNG",
            r#"<div class="card"><p class="sub">Extrae el fotograma actual del vídeo principal de la pestaña.</p>
<button class="btn pri" onclick="zynknExec('frame-capture',`(function(){const v=document.querySelector('video');if(!v||!v.videoWidth)return;try{const c=document.createElement('canvas');c.width=v.videoWidth;c.height=v.videoHeight;c.getContext('2d').drawImage(v,0,0);const a=document.createElement('a');a.href=c.toDataURL('image/png');a.download='zynkn-frame.png';a.click();}catch(e){alert('Esta web protege el vídeo (CORS/DRM).');}})()`);zynknToast('Intentando captura PNG')">Capturar frame actual</button></div>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "reader-mode", "Modo Lectura Pro", "2.0.0", "Productividad", "book", "#10b981",
            "Simplifica artículos largos en 3 paletas cómodas: Oscuro, Sepia y Papel.",
            &["<all_urls>"], false, false, true,
        ),
        preinstalled: false, css: None, js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Modo Lectura Pro", "Aa", "#10b981", "Lectura limpia sin barras",
            r#"<div class="card"><p class="sub">Aplica un formato editorial centrado en el artículo activo.</p>
<div class="row"><button class="btn pri" onclick="rm('#11131a','#e6eaf2')">Oscuro</button><button class="btn" onclick="rm('#f4ecd8','#3c3022')">Sepia</button><button class="btn" onclick="rm('#fafbfc','#111827')">Papel</button></div>
<button class="btn" onclick="zynknExec('reader-mode','location.reload()')">Restaurar página</button></div>
<script>function rm(bg,fg){zynknExec('reader-mode',`document.querySelectorAll('nav,aside,footer,header,.sidebar').forEach(e=>e.style.display='none');document.documentElement.style.background='${bg}';document.body.style.cssText='background:${bg};color:${fg};max-width:740px;margin:0 auto;padding:36px 24px;font-size:18px;line-height:1.7;';`);zynknToast('Modo lectura activado');}</script>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "pomodoro-timer", "Pomodoro Cósmico", "2.0.0", "Productividad", "timer", "#e06c8a",
            "Temporizador minimalista 25/5 y 50/10 con contador diario de sesiones.",
            &["<all_urls>"], false, false, true,
        ),
        preinstalled: false, css: None, js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Pomodoro Cósmico", "⏱", "#e06c8a", "Bloques de concentración",
            r#"<div class="card"><div class="clock" id="c">25:00</div>
<div style="text-align:center"><span class="pill" id="ses">Sesiones hoy: 0</span></div>
<div class="row"><button class="btn pri" id="b" onclick="tog()">Iniciar</button><button class="btn" onclick="rst(25)">25m</button><button class="btn" onclick="rst(50)">50m</button><button class="btn" onclick="rst(5)">5m</button></div></div>
<script>let left=1500,t=null,done=Number(localStorage.getItem('zk_pomo')||0);const ses=document.getElementById('ses');ses.textContent='Sesiones hoy: '+done;
function dr(){document.getElementById('c').textContent=String(Math.floor(left/60)).padStart(2,'0')+':'+String(left%60).padStart(2,'0');}
function rst(m){clearInterval(t);t=null;left=m*60;document.getElementById('b').textContent='Iniciar';dr();}
function tog(){if(t){clearInterval(t);t=null;document.getElementById('b').textContent='Seguir';return;}document.getElementById('b').textContent='Pausar';
t=setInterval(()=>{if(left>0){left--;dr();}else{clearInterval(t);t=null;done++;localStorage.setItem('zk_pomo',done);ses.textContent='Sesiones hoy: '+done;zynknToast('¡Sesión completada!');document.getElementById('b').textContent='Iniciar';}},1000);}</script>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "url-cleaner", "Enlace Limpio", "1.0.0", "Productividad", "link", "#38bdf8",
            "Elimina parámetros de rastreo (utm_*, fbclid, gclid, si=) de la barra actual.",
            &["<all_urls>"], false, true, true,
        ),
        preinstalled: false, css: None,
        js: Some("try{const u=new URL(location.href);const bad=['utm_source','utm_medium','utm_campaign','utm_term','utm_content','fbclid','gclid','mc_cid','mc_eid','igsh'];let ch=false;bad.forEach(k=>{if(u.searchParams.has(k)){u.searchParams.delete(k);ch=true;}});if(ch)history.replaceState(null,'',u.toString());}catch(_){}"),
        popup_html: Some(Box::leak(wrap_popup(
            "Enlace Limpio", "↗", "#38bdf8", "Adiós utm_, fbclid y gclid",
            r#"<div class="card"><p class="sub">Limpia los parámetros de seguimiento en la pestaña actual y copia el enlace limpio.</p>
<button class="btn pri" onclick="zynknExec('url-cleaner',`(function(){const u=new URL(location.href);['utm_source','utm_medium','utm_campaign','utm_term','utm_content','fbclid','gclid','si'].forEach(k=>u.searchParams.delete(k));history.replaceState(null,'',u.toString());navigator.clipboard?.writeText(u.toString());})()`);zynknToast('Enlace limpio copiado')">Limpiar y copiar URL</button></div>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "page-finder", "Buscador & Salto Rápido", "1.0.0", "Productividad", "search", "#a78bfa",
            "Resalta palabras en la página y salta al inicio o final con 1 clic.",
            &["<all_urls>"], false, false, true,
        ),
        preinstalled: false, css: None, js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Buscador Rápido", "⌕", "#a78bfa", "Navega páginas largas",
            r#"<div class="card"><input type="text" id="q" placeholder="Palabra a buscar…">
<button class="btn pri" onclick="const v=document.getElementById('q').value;if(v)zynknExec('page-finder',`window.find(${JSON.stringify(v)})`)">Buscar siguiente</button>
<div class="row"><button class="btn" onclick="zynknExec('page-finder','window.scrollTo({top:0,behavior:\"smooth\"})')">↑ Arriba</button><button class="btn" onclick="zynknExec('page-finder','window.scrollTo({top:document.body.scrollHeight,behavior:\"smooth\"})')">↓ Abajo</button></div></div>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "link-preview", "Inspector de Enlaces", "1.0.0", "Productividad", "eye", "#fbbf24",
            "Muestra el dominio real en cada enlace sospechoso o acortado al pasar el cursor.",
            &["<all_urls>"], false, true, false,
        ),
        preinstalled: false, css: None,
        js: Some("document.querySelectorAll('a[href]').forEach(a=>{if(!a.title&&a.href.startsWith('http')){try{const h=new URL(a.href).hostname;if(['bit.ly','t.co','tinyurl.com','cutt.ly','is.gd'].includes(h))a.title='Enlace acortado → '+h;}catch(_){}}});"),
        popup_html: None,
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "smart-dark", "Modo Oscuro Inteligente", "1.0.0", "Visual", "moon", "#6366f1",
            "Oscurece webs claras respetando colores de fotos, vídeos y logotipos.",
            &["<all_urls>"], true, false, true,
        ),
        preinstalled: false,
        css: Some("html{filter:invert(0.92) hue-rotate(180deg);background:#111 !important}img,video,picture,canvas,svg{filter:invert(1) hue-rotate(180deg)}"),
        js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Modo Oscuro", "☾", "#6366f1", "Inversión inteligente por página",
            r#"<div class="card"><p class="sub">Invierte fondos blancos conservando el color real de fotos y vídeos.</p>
<button class="btn pri" onclick="zynknExec('smart-dark',`const r=document.documentElement;if(r.style.filter){r.style.filter='';document.querySelectorAll('img,video').forEach(m=>m.style.filter='');}else{r.style.filter='invert(0.92) hue-rotate(180deg)';document.querySelectorAll('img,video').forEach(m=>m.style.filter='invert(1) hue-rotate(180deg)');}`)">Alternar en esta pestaña</button></div>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "brightness-warmth", "Brillo & Luz Nocturna", "1.0.0", "Visual", "sun", "#fb923c",
            "Ajusta brillo y calidez sepia por pestaña para descansar la vista de noche.",
            &["<all_urls>"], false, false, true,
        ),
        preinstalled: false, css: None, js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Brillo & Luz Nocturna", "☀", "#fb923c", "Confort visual por pestaña",
            r#"<div class="card"><p class="sub">Brillo: <span class="val" id="bv">100%</span></p><input type="range" id="b" min="40" max="120" value="100" oninput="upd()">
<p class="sub">Calidez sepia: <span class="val" id="sv">0%</span></p><input type="range" id="s" min="0" max="60" value="0" oninput="upd()">
<button class="btn" onclick="b.value=100;s.value=0;upd()">Restablecer</button></div>
<script>const b=document.getElementById('b'),s=document.getElementById('s');function upd(){document.getElementById('bv').textContent=b.value+'%';document.getElementById('sv').textContent=s.value+'%';const f=(b.value==100&&s.value==0)?'':`brightness(${b.value/100}) sepia(${s.value/100})`;zynknExec('brightness-warmth',`document.documentElement.style.filter='${f}'`);}</script>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "reading-typography", "Tipografía Cómoda", "1.0.0", "Visual", "type", "#14b8a6",
            "Ajusta tamaño de letra e interlineado al instante (ideal para lectura larga).",
            &["<all_urls>"], false, false, true,
        ),
        preinstalled: false, css: None, js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Tipografía Cómoda", "Tt", "#14b8a6", "Legibilidad personalizada",
            r#"<div class="card"><p class="sub">Escala de texto: <span class="val" id="v">100%</span></p>
<input type="range" id="r" min="85" max="145" step="5" value="100" oninput="setF(this.value)">
<div class="row"><button class="btn" onclick="setF(100)">Normal</button><button class="btn pri" onclick="setF(115)">Cómodo</button><button class="btn" onclick="setF(130)">Grande</button></div>
<button class="btn" onclick="zynknExec('reading-typography',`document.body.style.fontFamily='Verdana,Segoe UI,sans-serif';document.body.style.letterSpacing='0.03em';document.body.style.lineHeight='1.7';`)">Modo alta legibilidad</button></div>
<script>function setF(p){document.getElementById('r').value=p;document.getElementById('v').textContent=p+'%';zynknExec('reading-typography',`document.body.style.fontSize='${p}%'`);}</script>"#,
        ).into_boxed_str())),
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "minimal-scrollbars", "Barras Minimalistas", "1.0.0", "Visual", "sliders", "#94a3b8",
            "Sustituye barras gruesas por barras finas y redondeadas en toda la web.",
            &["<all_urls>"], true, false, false,
        ),
        preinstalled: false,
        css: Some("::-webkit-scrollbar{width:7px;height:7px}::-webkit-scrollbar-track{background:transparent}::-webkit-scrollbar-thumb{background:rgba(148,163,184,.36);border-radius:999px}::-webkit-scrollbar-thumb:hover{background:rgba(224,108,138,.72)}"),
        js: None, popup_html: None,
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "cookie-annoyance-blocker", "Anti-Cookies & Popups", "1.0.0", "Privacidad", "shield", "#34d399",
            "Oculta banners comunes de cookies y modales flotantes molestos.",
            &["<all_urls>"], true, false, false,
        ),
        preinstalled: false,
        css: Some(".cookie-banner,#onetrust-banner-sdk,.cc-window,#CybotCookiebotDialog,[id*='cookie-consent'],[class*='cookie-notice'],.didomi-popup-backdrop{display:none !important}html,body{overflow:auto !important}"),
        js: None, popup_html: None,
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "punycode-guard", "Guardia Anti-Phishing", "1.0.0", "Privacidad", "alert", "#f43f5e",
            "Muestra un aviso discreto si detecta dominios punycode o imitación de marca.",
            &["<all_urls>"], false, true, false,
        ),
        preinstalled: false, css: None,
        js: Some("try{const h=location.hostname.toLowerCase();if(h.includes('xn--')||/paypal-.*\\.xyz|steamcommunlty|discorcl|rnicrosoft/.test(h)){const b=document.createElement('div');b.style.cssText='position:fixed;top:0;left:0;right:0;z-index:2147483647;background:#dc2626;color:#fff;padding:10px;text-align:center;font:600 13px Segoe UI,sans-serif';b.textContent='⚠ Aviso ZynkN: dominio potencialmente sospechoso ('+h+')';document.documentElement.appendChild(b);}}catch(_){}"),
        popup_html: None,
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "json-formatter", "Formateador JSON", "1.0.0", "Dev", "code", "#0ea5e9",
            "Embellece automáticamente respuestas JSON puras con indentación y colores.",
            &["<all_urls>"], false, true, false,
        ),
        preinstalled: false, css: None,
        js: Some("try{const ct=document.contentType||'';if(ct.includes('json')){const raw=document.body.innerText;const obj=JSON.parse(raw);document.body.style.cssText='margin:0;padding:18px;background:#0d1117;color:#e6edf3;font:13px/1.55 Consolas,monospace;white-space:pre-wrap;';document.body.textContent=JSON.stringify(obj,null,2);}}catch(_){}"),
        popup_html: None,
    });

    items.push(CatalogItem {
        manifest: manifest_obj(
            "color-inspector", "Selector de Color", "1.0.0", "Dev", "droplet", "#d946ef",
            "Cuentagotas nativo para capturar cualquier color en pantalla y copiar su HEX.",
            &["<all_urls>"], false, false, true,
        ),
        preinstalled: false, css: None, js: None,
        popup_html: Some(Box::leak(wrap_popup(
            "Selector de Color", "◈", "#d946ef", "Cuentagotas nativo HEX",
            r#"<div class="card"><div class="swatch-box" id="box">#D946EF</div>
<button class="btn pri" onclick="pick()">Capturar color (EyeDropper)</button>
<p class="sub" id="info">Pulsa para elegir cualquier píxel y copiar su código HEX.</p></div>
<script>async function pick(){if(!window.EyeDropper){document.getElementById('info').textContent='EyeDropper no disponible.';return;}try{const r=await new EyeDropper().open();const h=r.sRGBHex.toUpperCase();document.getElementById('box').style.background=h;document.getElementById('box').textContent=h;navigator.clipboard?.writeText(h);zynknToast('Copiado '+h);}catch(_){}}</script>"#,
        ).into_boxed_str())),
    });

    items
}

pub fn ensure_extensions_dir(profile_dir: &Path) -> PathBuf {
    let dir = profile_dir.join("extensions");
    let _ = std::fs::create_dir_all(&dir);

    // Write shared themed popup design system
    let shared_dir = dir.join("_shared");
    let _ = std::fs::create_dir_all(&shared_dir);
    let _ = std::fs::write(shared_dir.join("popup.css"), SHARED_POPUP_CSS);
    let _ = std::fs::write(shared_dir.join("popup.js"), SHARED_POPUP_JS);

    // Clean up legacy useless placeholder extensions replaced by native Shield / Store v0.4.0
    for legacy in ["clean-focus", "oled-dark", "cosmetic-filter", "dark-scrollbar"] {
        let lp = dir.join(legacy);
        if lp.is_dir() {
            let _ = std::fs::remove_dir_all(lp);
        }
    }

    // Seed only the 5 preinstalled essentials (and repair old buggy popups missing _shared/popup.css)
    for item in catalog().into_iter().filter(|c| c.preinstalled) {
        let folder = dir.join(&item.manifest.id);
        let manifest_path = folder.join("manifest.json");
        let needs_seed = !manifest_path.exists()
            || std::fs::read_to_string(&manifest_path)
                .map(|r| !r.contains("\"icon\""))
                .unwrap_or(true);
        let needs_popup_fix = item.popup_html.is_some()
            && std::fs::read_to_string(folder.join("popup.html"))
                .map(|r| r.contains("<h3>") && r.matches("<body>").count() > 1 || !r.contains("../_shared/popup.css"))
                .unwrap_or(true);

        if needs_seed || needs_popup_fix {
            let _ = write_catalog_item(&dir, &item);
        }
    }

    dir
}

fn write_catalog_item(extensions_dir: &Path, item: &CatalogItem) -> Result<ExtensionManifest, String> {
    if !is_safe_id(&item.manifest.id) {
        return Err("ID de extensión inválido".to_string());
    }
    let folder = extensions_dir.join(&item.manifest.id);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&item.manifest).map_err(|e| e.to_string())?;
    std::fs::write(folder.join("manifest.json"), json).map_err(|e| e.to_string())?;
    if let Some(css) = item.css {
        std::fs::write(folder.join("style.css"), css).map_err(|e| e.to_string())?;
    }
    if let Some(js) = item.js {
        std::fs::write(folder.join("content.js"), js).map_err(|e| e.to_string())?;
    }
    if let Some(html) = item.popup_html {
        std::fs::write(folder.join("popup.html"), html).map_err(|e| e.to_string())?;
    }
    Ok(item.manifest.clone())
}

pub fn install_catalog_extension(extensions_dir: &Path, id: &str) -> Result<ExtensionManifest, String> {
    let item = catalog()
        .into_iter()
        .find(|c| c.manifest.id == id)
        .ok_or_else(|| format!("Extensión no encontrada en la tienda: {id}"))?;
    write_catalog_item(extensions_dir, &item)
}

pub fn uninstall_extension(extensions_dir: &Path, id: &str) -> Result<(), String> {
    if !is_safe_id(id) || id == "_shared" {
        return Err("ID de extensión inválido".to_string());
    }
    let folder = extensions_dir.join(id);
    if folder.is_dir() {
        std::fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn parse_userscript_header(source: &str) -> UserscriptMeta {
    let mut name = String::new();
    let mut version = "1.0.0".to_string();
    let mut author = "Comunidad".to_string();
    let mut description = "Userscript importado.".to_string();
    let mut matches = Vec::new();
    let mut connect = Vec::new();
    let mut in_header = false;
    for line in source.lines() {
        let t = line.trim();
        if t.contains("==UserScript==") || t.contains("==UserStyle==") {
            in_header = true;
            continue;
        }
        if t.contains("==/UserScript==") || t.contains("==/UserStyle==") {
            break;
        }
        if !in_header {
            continue;
        }
        let body = t.trim_start_matches("//").trim_start_matches('*').trim();
        if let Some(val) = body.strip_prefix("@name ") {
            name = val.trim().to_string();
        } else if let Some(val) = body.strip_prefix("@version ") {
            version = val.trim().to_string();
        } else if let Some(val) = body.strip_prefix("@author ") {
            author = val.trim().to_string();
        } else if let Some(val) = body.strip_prefix("@description ") {
            description = val.trim().to_string();
        } else if let Some(val) = body.strip_prefix("@match ").or_else(|| body.strip_prefix("@include ")) {
            let pat = val.trim();
            if !pat.is_empty() {
                matches.push(pat.to_string());
            }
        } else if let Some(val) = body.strip_prefix("@connect ") {
            let host = val.trim();
            if !host.is_empty() {
                connect.push(host.to_string());
            }
        }
    }
    if matches.is_empty() {
        matches.push("<all_urls>".to_string());
    }
    UserscriptMeta {
        name,
        version,
        author,
        description,
        matches,
        connect,
    }
}

fn slugify_id(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if (ch == '-' || ch == '_' || ch == ' ') && !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
        if out.len() >= 40 {
            break;
        }
    }
    let clean = out.trim_matches('-').to_string();
    if clean.is_empty() {
        "userscript".to_string()
    } else {
        clean
    }
}

pub fn install_userscript(
    extensions_dir: &Path,
    hint_name: &str,
    source: &str,
) -> Result<ExtensionManifest, String> {
    let meta = parse_userscript_header(source);
    let display_name = if meta.name.is_empty() {
        hint_name.trim_end_matches(".user.js").trim_end_matches(".js").to_string()
    } else {
        meta.name
    };
    let id = format!("us-{}", slugify_id(&display_name));
    let folder = extensions_dir.join(&id);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;

    let shim = format!(
        "// ZynkN GM_* compatibility shim (includes @connect-guarded GM_xmlhttpRequest)\n\
const _zkP='__zk_gm_{id}_';\n\
window.__zkXhrCb=window.__zkXhrCb||{{}};window.__zkXhrSeq=window.__zkXhrSeq||1;\n\
window.__zkXhrResolve=window.__zkXhrResolve||function(id,st,body,err){{const cb=window.__zkXhrCb[id];if(!cb)return;delete window.__zkXhrCb[id];if(err&&cb.onerror)cb.onerror({{error:err,status:st}});else if(cb.onload)cb.onload({{status:st,responseText:body,response:body}});}};\n\
function GM_addStyle(css){{const s=document.createElement('style');s.textContent=css;(document.head||document.documentElement).appendChild(s);return s;}}\n\
function GM_getValue(k,d){{try{{const v=localStorage.getItem(_zkP+k);return v===null?d:JSON.parse(v);}}catch(_){{return d;}}}}\n\
function GM_setValue(k,v){{try{{localStorage.setItem(_zkP+k,JSON.stringify(v));}}catch(_){{}}}}\n\
function GM_deleteValue(k){{try{{localStorage.removeItem(_zkP+k);}}catch(_){{}}}}\n\
function GM_xmlhttpRequest(opt){{const rid=window.__zkXhrSeq++;window.__zkXhrCb[rid]=opt||{{}};try{{window.chrome?.webview?.postMessage('__ZYNKN_EXT_XHR__:'+JSON.stringify({{ext_id:'{id}',req_id:rid,method:(opt&&opt.method)||'GET',url:(opt&&opt.url)||'',body:(opt&&opt.data)||''}}));}}catch(e){{window.__zkXhrResolve(rid,0,'',String(e));}}}}\n\n"
    );
    let manifest = ExtensionManifest {
        id: id.clone(),
        name: display_name,
        version: meta.version,
        author: meta.author,
        description: meta.description,
        matches: meta.matches,
        css: vec![],
        js: vec!["content.js".into()],
        popup: None,
        category: "Dev".to_string(),
        icon: "code".to_string(),
        accent: "#22d3ee".to_string(),
        verified: false,
        is_userscript: true,
        connect: meta.connect,
    };
    let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    std::fs::write(folder.join("manifest.json"), json).map_err(|e| e.to_string())?;
    std::fs::write(folder.join("content.js"), format!("{shim}{source}")).map_err(|e| e.to_string())?;
    Ok(manifest)
}

pub fn install_usercss(
    extensions_dir: &Path,
    hint_name: &str,
    css_source: &str,
) -> Result<ExtensionManifest, String> {
    let meta = parse_userscript_header(css_source);
    let display_name = if meta.name.is_empty() {
        hint_name.trim_end_matches(".user.css").trim_end_matches(".css").to_string()
    } else {
        meta.name
    };
    let id = format!("uc-{}", slugify_id(&display_name));
    let folder = extensions_dir.join(&id);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let manifest = ExtensionManifest {
        id,
        name: display_name,
        version: meta.version,
        author: meta.author,
        description: meta.description,
        matches: meta.matches,
        css: vec!["style.css".into()],
        js: vec![],
        popup: None,
        category: "Visual".to_string(),
        icon: "sun".to_string(),
        accent: "#a78bfa".to_string(),
        verified: false,
        is_userscript: true,
        connect: vec![],
    };
    let json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    std::fs::write(folder.join("manifest.json"), json).map_err(|e| e.to_string())?;
    std::fs::write(folder.join("style.css"), css_source).map_err(|e| e.to_string())?;
    Ok(manifest)
}

/// Reads all valid unpacked extensions from `extensions_dir` (skips `_shared`).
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
        if path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('_')) {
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

pub fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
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
        if !ext.manifest.matches.iter().any(|pat| url_matches_pattern(url, pat)) {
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
    if bundle.is_empty() { None } else { Some(bundle) }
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

/// Validates a relative path inside a Chrome extension manifest or archive (anti-Zip-Slip).
pub fn is_safe_archive_entry(entry: &str) -> bool {
    let trimmed = entry.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return false;
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return false;
    }
    // Reject Windows drive letters like C:\ or C:/
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return false;
    }
    for seg in trimmed.split(['/', '\\']) {
        if seg == ".." {
            return false;
        }
    }
    true
}

/// Strips a CRX2/CRX3 header (everything before the first `PK\x03\x04` local file header)
/// so a `.crx` archive can be inspected and extracted as a standard `.zip`.
pub fn strip_crx_header(bytes: &[u8]) -> Option<&[u8]> {
    let sig = [0x50u8, 0x4B, 0x03, 0x04];
    bytes.windows(4).position(|w| w == sig).map(|idx| &bytes[idx..])
}

/// Reads `(name, version, options_or_popup_rel_path)` from an unpacked Chrome MV2/MV3 folder.
pub fn parse_chrome_manifest(dir: &Path) -> Option<(String, String, String)> {
    let raw = std::fs::read_to_string(dir.join("manifest.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&raw).ok()?;
    let raw_name = v.get("name").and_then(|x| x.as_str()).unwrap_or("Extensión");
    let name = if raw_name.starts_with("__MSG_") {
        dir.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(raw_name)
            .to_string()
    } else {
        raw_name.to_string()
    };
    let version = v
        .get("version")
        .and_then(|x| x.as_str())
        .unwrap_or("1.0")
        .to_string();
    let cand = v
        .get("options_ui")
        .and_then(|o| o.get("page"))
        .and_then(|p| p.as_str())
        .or_else(|| v.get("options_page").and_then(|p| p.as_str()))
        .or_else(|| {
            v.get("action")
                .and_then(|a| a.get("default_popup"))
                .and_then(|p| p.as_str())
        })
        .or_else(|| {
            v.get("browser_action")
                .and_then(|a| a.get("default_popup"))
                .and_then(|p| p.as_str())
        })
        .unwrap_or("");
    let action_page = if is_safe_archive_entry(cand) {
        cand.trim_start_matches("./").replace('\\', "/")
    } else {
        String::new()
    };
    Some((name, version, action_page))
}

fn copy_dir_bounded(src: &Path, dst: &Path, total_bytes: &mut u64, limit: u64) -> anyhow::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let ft = entry.file_type()?;
        if ft.is_symlink() {
            continue;
        }
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if ft.is_dir() {
            copy_dir_bounded(&from, &to, total_bytes, limit)?;
        } else if ft.is_file() {
            let sz = entry.metadata()?.len();
            *total_bytes = total_bytes.saturating_add(sz);
            if *total_bytes > limit {
                anyhow::bail!("La extensión supera el límite de seguridad de 150 MB.");
            }
            std::fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn slugify_ext_folder(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = s.trim_matches('-');
    if trimmed.is_empty() {
        "chrome-ext".to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

/// Copies an unpacked Chrome extension folder into `<chrome_ext_root>/<slug>` after verifying
/// `manifest.json` exists, skipping symlinks, and bounding total size to 150 MB.
pub fn stage_chrome_extension_folder(source_dir: &Path, chrome_ext_root: &Path) -> anyhow::Result<(String, PathBuf)> {
    let (name, _ver, _page) = parse_chrome_manifest(source_dir)
        .ok_or_else(|| anyhow::anyhow!("La carpeta no contiene un manifest.json válido de Chrome."))?;
    std::fs::create_dir_all(chrome_ext_root)?;
    let slug = slugify_ext_folder(&name);
    let dest = chrome_ext_root.join(&slug);
    if dest.exists() {
        let _ = std::fs::remove_dir_all(&dest);
    }
    let mut total = 0u64;
    copy_dir_bounded(source_dir, &dest, &mut total, 150 * 1024 * 1024)?;
    Ok((name, dest))
}

/// Extracts a local `.zip` or `.crx` archive safely (anti-Zip-Slip check via `tar -tf` first)
/// and stages its unpacked folder into `<chrome_ext_root>/<slug>`.
pub fn stage_chrome_extension_archive(archive_path: &Path, chrome_ext_root: &Path) -> anyhow::Result<(String, PathBuf)> {
    let raw = std::fs::read(archive_path)?;
    if raw.len() > 80 * 1024 * 1024 {
        anyhow::bail!("El archivo .zip/.crx supera los 80 MB.");
    }
    let zip_bytes = strip_crx_header(&raw)
        .ok_or_else(|| anyhow::anyhow!("El archivo no contiene un paquete ZIP/CRX válido."))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let tmp_root = std::env::temp_dir().join(format!("zynkn-crx-{}-{stamp}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_root);
    std::fs::create_dir_all(&tmp_root)?;
    let tmp_zip = tmp_root.join("pkg.zip");
    let extract_dir = tmp_root.join("unpacked");
    std::fs::create_dir_all(&extract_dir)?;
    std::fs::write(&tmp_zip, zip_bytes)?;

    let list_out = std::process::Command::new("tar")
        .arg("-tf")
        .arg(&tmp_zip)
        .output();
    let Ok(list_out) = list_out else {
        let _ = std::fs::remove_dir_all(&tmp_root);
        anyhow::bail!("No se encontró `tar` del sistema para inspeccionar el archivo.");
    };
    if !list_out.status.success() {
        let _ = std::fs::remove_dir_all(&tmp_root);
        anyhow::bail!("El archivo ZIP/CRX está dañado o no se pudo leer.");
    }
    let listing = String::from_utf8_lossy(&list_out.stdout);
    for line in listing.lines() {
        if !line.trim().is_empty() && !is_safe_archive_entry(line) {
            let _ = std::fs::remove_dir_all(&tmp_root);
            anyhow::bail!("Archivo bloqueado por ruta insegura (Zip-Slip): {line}");
        }
    }
    let status = std::process::Command::new("tar")
        .arg("-xf")
        .arg(&tmp_zip)
        .arg("-C")
        .arg(&extract_dir)
        .status();
    if !matches!(status, Ok(st) if st.success()) {
        let _ = std::fs::remove_dir_all(&tmp_root);
        anyhow::bail!("No se pudo extraer el paquete ZIP/CRX.");
    }

    // Support both flat archives (`manifest.json` at root) and single wrapper folder.
    let manifest_dir = if extract_dir.join("manifest.json").exists() {
        extract_dir.clone()
    } else {
        std::fs::read_dir(&extract_dir)
            .ok()
            .and_then(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .find(|p| p.is_dir() && p.join("manifest.json").exists())
            })
            .ok_or_else(|| {
                let _ = std::fs::remove_dir_all(&tmp_root);
                anyhow::anyhow!("No se encontró manifest.json dentro del paquete.")
            })?
    };
    let res = stage_chrome_extension_folder(&manifest_dir, chrome_ext_root);
    let _ = std::fs::remove_dir_all(&tmp_root);
    res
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

    #[test]
    fn catalog_has_20_clean_extensions() {
        let items = catalog();
        assert_eq!(items.len(), 20);
        assert_eq!(items.iter().filter(|c| c.preinstalled).count(), 5);
        for item in &items {
            assert!(is_safe_id(&item.manifest.id), "unsafe id {}", item.manifest.id);
            if let Some(html) = item.popup_html {
                assert_eq!(html.matches("<body").count(), 1, "dup <body> in {}", item.manifest.id);
                assert!(html.contains("../_shared/popup.css"));
            }
        }
    }

    #[test]
    fn install_uninstall_and_userscript_parser() {
        let tmp = std::env::temp_dir().join(format!("zynkn_ext_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let ext_dir = ensure_extensions_dir(&tmp);
        assert_eq!(load_extensions(&ext_dir).len(), 5);
        install_catalog_extension(&ext_dir, "pomodoro-timer").unwrap();
        assert_eq!(load_extensions(&ext_dir).len(), 6);
        uninstall_extension(&ext_dir, "pomodoro-timer").unwrap();
        assert_eq!(load_extensions(&ext_dir).len(), 5);

        let src = "// ==UserScript==\n// @name Cool Script\n// @version 2.1\n// @match *://*.github.com/*\n// ==/UserScript==\nconsole.log('hi');";
        let m = install_userscript(&ext_dir, "cool.user.js", src).unwrap();
        assert_eq!(m.name, "Cool Script");
        assert!(m.is_userscript);
        assert!(m.matches.contains(&"*://*.github.com/*".to_string()));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn chrome_extension_helpers_validate_paths_and_crx() {
        assert!(is_safe_archive_entry("manifest.json"));
        assert!(is_safe_archive_entry("js/content.js"));
        assert!(!is_safe_archive_entry("../evil.dll"));
        assert!(!is_safe_archive_entry("a/../../evil.js"));
        assert!(!is_safe_archive_entry("/etc/passwd"));
        assert!(!is_safe_archive_entry("C:\\Windows\\system32"));
        assert_eq!(
            strip_crx_header(b"Cr24\x03\x00\x00\x00HEADER\x50\x4b\x03\x04ZIPDATA"),
            Some(&b"\x50\x4b\x03\x04ZIPDATA"[..])
        );
        let tmp = std::env::temp_dir().join(format!("zynkn_crx_test_{}", std::process::id()));
        let src = tmp.join("src_ext");
        let root = tmp.join("root");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("manifest.json"),
            r#"{"manifest_version":3,"name":"Test 7TV","version":"3.1.0","options_ui":{"page":"options.html"}}"#,
        )
        .unwrap();
        let (name, dest) = stage_chrome_extension_folder(&src, &root).unwrap();
        assert_eq!(name, "Test 7TV");
        assert!(dest.join("manifest.json").exists());
        let (mn, mv, mp) = parse_chrome_manifest(&dest).unwrap();
        assert_eq!((mn.as_str(), mv.as_str(), mp.as_str()), ("Test 7TV", "3.1.0", "options.html"));
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
