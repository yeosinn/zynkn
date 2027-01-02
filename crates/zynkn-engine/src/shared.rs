//! Shared helpers used across browser backends (`webview2-backend` & `cef-backend`).

use std::path::{Path, PathBuf};
use zynkn_core::PageThemeMode;

pub const TRACKER_DOMAINS: &[&str] = &[
    // Ads & ad exchanges
    "doubleclick.net",
    "googlesyndication.com",
    "google-analytics.com",
    "googletagmanager.com",
    "adservice.google.com",
    "pagead2.googlesyndication.com",
    "adnxs.com",
    "criteo.com",
    "criteo.net",
    "outbrain.com",
    "taboola.com",
    "pubmatic.com",
    "rubiconproject.com",
    "openx.net",
    "casalemedia.com",
    "adsrvr.org",
    "adform.net",
    "advertising.com",
    "amazon-adsystem.com",
    "popads.net",
    "popcash.net",
    "propellerads.com",
    "adsterra.com",
    "exoclick.com",
    "juicyads.com",
    // Tracking & telemetry
    "scorecardresearch.com",
    "hotjar.com",
    "mixpanel.com",
    "amplitude.com",
    "segment.io",
    "analytics.tiktok.com",
    "ads.twitter.com",
    "pixel.advertising.com",
    "quantserve.com",
    "moatads.com",
    "fullstory.com",
    "clarity.ms",
    "mouseflow.com",
    "bugsnag.com",
    "bat.bing.com",
    "ads-twitter.com",
    "tr.snapchat.com",
    "sc-static.net",
    // Cryptominers & known malicious/phishing beacons
    "coinhive.com",
    "coin-hive.com",
    "jsecoin.com",
    "cryptoloot.pro",
    "minero.cc",
    "webminepool.com",
    "ppoi.org",
    "authedmine.com",
    // Extended EasyList-style ad networks & SSPs
    "smartadserver.com",
    "yieldmo.com",
    "teads.tv",
    "mgid.com",
    "revcontent.com",
    "bidswitch.net",
    "33across.com",
    "indexww.com",
    "lijit.com",
    "sharethrough.com",
    "media.net",
    "zedo.com",
    "serving-sys.com",
    "adroll.com",
    "malware-check.disconnect.me",
];

/// Cosmetic ad-slot hiding injected natively when the ZynkN Shield is enabled.
/// Replaces the legacy standalone `cosmetic-filter` extension so users keep a cleaner bar.
pub const COSMETIC_SHIELD_CSS: &str = ".adsbygoogle,ins.adsbygoogle,[id^='google_ads_'],[id^='div-gpt-ad'],iframe[src*='doubleclick.net'],iframe[src*='googlesyndication.com'],.taboola-widget,.outbrain-widget,.mgid-box{display:none !important}";

/// Lightweight GPU-off anomaly detector injected ONLY when WebView2 hardware acceleration is
/// disabled at startup (zero overhead in normal GPU-accelerated sessions).
pub const GPU_HEALTH_PROBE_JS: &str = r#"(function(){
  if (window.__zkGpuProbe) return;
  window.__zkGpuProbe = true;
  if (location.protocol !== 'http:' && location.protocol !== 'https:') return;
  const host = (location.hostname || '').replace(/^www\./, '');
  const sent = new Set();
  function send(kind, detail) {
    if (sent.has(kind)) return;
    sent.add(kind);
    try {
      window.chrome?.webview?.postMessage('__ZYNKN_GPU_WARN__:' + kind + '|' + host + '|' + detail);
    } catch (_) {}
  }
  // 1) WebGL context loss or software renderer fallback (SwiftShader / Basic Render)
  window.addEventListener('webglcontextlost', () => {
    send('webgl_lost', 'WebGL perdió el contexto en modo software');
  }, true);
  function probeWebGL() {
    try {
      const c = document.querySelector('canvas');
      if (!c) return;
      const gl = c.getContext('webgl2') || c.getContext('webgl');
      if (!gl) return;
      const ext = gl.getExtension('WEBGL_debug_renderer_info');
      if (ext) {
        const r = String(gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) || '');
        if (/swiftshader|software|basic render/i.test(r)) {
          send('software_webgl', 'Renderizado por CPU (' + r.slice(0, 42) + ')');
        }
      }
    } catch (_) {}
  }
  setTimeout(probeWebGL, 2800);
  // 2) Dropped video frames (>15% after >=90 frames)
  setInterval(() => {
    if (document.visibilityState !== 'visible') return;
    const vs = document.querySelectorAll('video');
    for (const v of vs) {
      if (v.paused || v.ended || !v.getVideoPlaybackQuality) continue;
      const q = v.getVideoPlaybackQuality();
      if (q.totalVideoFrames >= 90 && (q.droppedVideoFrames / q.totalVideoFrames) > 0.15) {
        const pct = Math.round((q.droppedVideoFrames / q.totalVideoFrames) * 100);
        send('dropped_frames', pct + '% de fotogramas perdidos en vídeo');
        break;
      }
    }
  }, 4500);
  // 3) Low rAF cadence (<18 FPS sustained for 4 s while playing media or interacting)
  let rafCount = 0;
  let rafStart = performance.now();
  let lowStreak = 0;
  function tick(now) {
    if (document.visibilityState === 'visible') {
      rafCount++;
      const dt = now - rafStart;
      if (dt >= 2000) {
        const fps = (rafCount * 1000) / dt;
        const hasMedia = !!document.querySelector('video:not([paused]), canvas');
        if (hasMedia && fps < 18 && fps > 0) {
          lowStreak++;
          if (lowStreak >= 2) {
            send('low_fps', 'Fluidez baja (~' + Math.round(fps) + ' FPS) sin aceleración GPU');
          }
        } else {
          lowStreak = 0;
        }
        rafCount = 0;
        rafStart = now;
      }
    } else {
      rafCount = 0;
      rafStart = now;
      lowStreak = 0;
    }
    if (!sent.has('low_fps')) requestAnimationFrame(tick);
  }
  setTimeout(() => requestAnimationFrame(tick), 3000);
})();"#;

/// Non-destructive Find-in-Page using the CSS Custom Highlight API (preserves React/Next.js DOMs)
/// with automatic `scrollIntoView` and match counter reported back via `postMessage`.
pub fn build_find_js(query: &str, case_sensitive: bool, delta: i32) -> String {
    let q_json = serde_json::to_string(query).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"(function(){{
  const q = {q_json};
  const cs = {case_sensitive};
  const delta = {delta};
  const post = (a, t) => {{ try {{ window.chrome?.webview?.postMessage('__ZYNKN_FIND__:' + a + '|' + t); }} catch(_){{}} }};
  const clear = () => {{
    try {{
      CSS.highlights?.delete('__zk_find');
      CSS.highlights?.delete('__zk_find_cur');
    }} catch(_) {{}}
    window.__zkFind = null;
  }};
  if (!q) {{ clear(); post(0, 0); return; }}
  let st = window.__zkFind;
  if (!st || st.q !== q || st.cs !== cs) {{
    clear();
    const ranges = [];
    const needle = cs ? q : q.toLowerCase();
    const walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT, {{
      acceptNode(n) {{
        const p = n.parentElement;
        if (!p) return NodeFilter.FILTER_REJECT;
        const tag = p.tagName;
        if (tag === 'SCRIPT' || tag === 'STYLE' || tag === 'NOSCRIPT' || tag === 'TEXTAREA') return NodeFilter.FILTER_REJECT;
        if (p.offsetParent === null && getComputedStyle(p).position !== 'fixed') return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      }}
    }});
    let node;
    while ((node = walker.nextNode()) && ranges.length < 500) {{
      const txt = node.nodeValue || '';
      const hay = cs ? txt : txt.toLowerCase();
      let from = 0;
      while (true) {{
        const idx = hay.indexOf(needle, from);
        if (idx === -1) break;
        const r = document.createRange();
        r.setStart(node, idx);
        r.setEnd(node, idx + q.length);
        ranges.push(r);
        from = idx + Math.max(1, needle.length);
        if (ranges.length >= 500) break;
      }}
    }}
    if (!document.getElementById('__zk_find_style')) {{
      const s = document.createElement('style');
      s.id = '__zk_find_style';
      s.textContent = '::highlight(__zk_find){{background:rgba(250,204,21,0.42);color:#0f172a;}}::highlight(__zk_find_cur){{background:#f97316;color:#fff;}}';
      document.head?.appendChild(s);
    }}
    st = {{ q, cs, ranges, idx: ranges.length ? 0 : -1 }};
    window.__zkFind = st;
  }} else if (st.ranges.length > 0 && delta !== 0) {{
    st.idx = (st.idx + delta + st.ranges.length) % st.ranges.length;
  }}
  if (st.ranges.length === 0) {{
    if (window.find) {{
      const ok = window.find(q, cs, delta < 0, true, false, false, false);
      post(ok ? 1 : 0, ok ? 1 : 0);
    }} else {{ post(0, 0); }}
    return;
  }}
  if (window.CSS && CSS.highlights && typeof Highlight !== 'undefined') {{
    CSS.highlights.set('__zk_find', new Highlight(...st.ranges));
    CSS.highlights.set('__zk_find_cur', new Highlight(st.ranges[st.idx]));
  }}
  try {{
    const r = st.ranges[st.idx];
    const el = r.startContainer.parentElement;
    if (el) el.scrollIntoView({{ block: 'center', behavior: 'smooth' }});
  }} catch(_) {{}}
  post(st.idx + 1, st.ranges.length);
}})();"#
    )
}

pub const CLEAR_FIND_JS: &str = r#"(function(){try{CSS.highlights?.delete('__zk_find');CSS.highlights?.delete('__zk_find_cur');}catch(_){}window.__zkFind=null;})();"#;

/// Clean visible text extractor for the optional ZynkN AI Sidecar (capped to 12 KB).
pub const EXTRACT_PAGE_TEXT_JS: &str = r#"(function(){
  try {
    const title = document.title || '';
    const url = location.href || '';
    const root = document.querySelector('main, article') || document.body;
    const raw = (root ? root.innerText : '').replace(/\n{3,}/g, '\n\n').trim().slice(0, 12000);
    window.chrome?.webview?.postMessage('__ZYNKN_PAGE_TEXT__:' + JSON.stringify({ title, url, text: raw }));
  } catch (_) {}
})();"#;

/// Persistent per-domain browser permissions (`Permitir` / `Bloquear` / `Preguntar`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PermissionDecision {
    Allow,
    Deny,
}

impl PermissionDecision {
    pub fn label(self) -> &'static str {
        match self {
            Self::Allow => "Permitir",
            Self::Deny => "Bloquear",
        }
    }
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct SitePermissionsConfig {
    /// Key: `"<domain>|<kind>"` where kind is `camera`, `microphone`, `notifications`, `geolocation`, `clipboard`.
    pub rules: std::collections::BTreeMap<String, PermissionDecision>,
}

impl SitePermissionsConfig {
    pub fn path(profile_dir: &Path) -> PathBuf {
        profile_dir.join("site_permissions.json")
    }

    pub fn load(profile_dir: &Path) -> Self {
        std::fs::read_to_string(Self::path(profile_dir))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, profile_dir: &Path) {
        let _ = std::fs::create_dir_all(profile_dir);
        if let Ok(raw) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(profile_dir), raw);
        }
    }

    pub fn get(&self, domain: &str, kind: &str) -> Option<PermissionDecision> {
        let key = format!("{}|{}", domain.to_lowercase(), kind.to_lowercase());
        self.rules.get(&key).copied()
    }

    pub fn set(&mut self, domain: &str, kind: &str, decision: Option<PermissionDecision>) {
        let key = format!("{}|{}", domain.to_lowercase(), kind.to_lowercase());
        match decision {
            Some(d) => {
                self.rules.insert(key, d);
            }
            None => {
                self.rules.remove(&key);
            }
        }
    }
}

pub fn extract_domain_raw(url: &str) -> String {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let host = rest.split('/').next().unwrap_or("");
    let clean = host.split(':').next().unwrap_or(host);
    clean.strip_prefix("www.").unwrap_or(clean).to_lowercase()
}

pub fn sanitize_domain(domain: &str) -> String {
    domain
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn is_suspicious_phishing_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let host = extract_domain_raw(&lower);
    if host.is_empty() || host.contains("localhost") || host == "127.0.0.1" {
        return false;
    }
    // Punycode lookalike / classic credential phishing heuristics
    if host.contains("xn--") && (host.contains("paypa") || host.contains("googl") || host.contains("steam") || host.contains("microsof") || host.contains("discor")) {
        return true;
    }
    let bad_combos = [
        ("paypal-", ".xyz"),
        ("steamcommunlty", ""),
        ("discorcl", ""),
        ("rnicrosoft", ""),
        ("login-verify-", ""),
        ("secure-account-update", ""),
    ];
    bad_combos
        .iter()
        .any(|(a, b)| host.contains(a) && (b.is_empty() || host.ends_with(b)))
}

pub fn is_tracker_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    if lower.contains("connect.facebook.net/") && lower.contains("fbevents.js") {
        return true;
    }
    if is_suspicious_phishing_url(&lower) {
        return true;
    }
    let host = extract_domain_raw(&lower);
    TRACKER_DOMAINS
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

pub fn should_upgrade_https(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split('/').next().unwrap_or("");
    let host_only = host.split(':').next().unwrap_or(host);
    !(host_only == "localhost"
        || host_only == "127.0.0.1"
        || host_only == "[::1]"
        || host_only.starts_with("192.168.")
        || host_only.starts_with("10."))
}

pub fn is_oauth_popup_url(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    [
        "accounts.google.",
        "github.com/login/oauth",
        "login.microsoftonline.",
        "login.live.",
        "appleid.apple.",
        "discord.com/oauth2",
        "api.twitter.com/oauth",
        "facebook.com/v",
    ]
    .iter()
    .any(|pat| lower.contains(pat))
}

pub fn default_downloads_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let dl = PathBuf::from(profile).join("Downloads");
        if dl.exists() {
            return dl;
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// Risk classification for downloaded filenames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadRisk {
    Safe,
    Executable(&'static str),
    DoubleExtension(&'static str),
}

const DANGEROUS_EXTS: &[&str] = &[
    "exe", "msi", "msp", "bat", "cmd", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh",
    "hta", "scr", "lnk", "pif", "reg", "cpl", "dll", "jar", "iso", "img", "com",
];

const DECOY_EXTS: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "rtf", "jpg", "jpeg", "png", "gif",
    "webp", "mp3", "mp4", "zip", "rar", "7z", "csv",
];

/// Sanitizes a suggested download filename against path traversal, reserved Windows device names,
/// illegal filesystem characters, and trailing dots/spaces.
pub fn sanitize_download_name(suggested_name: &str) -> String {
    let base = suggested_name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim();
    let mut cleaned: String = base
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control()
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    cleaned = cleaned.trim_end_matches(['.', ' ']).trim().to_string();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        return "descarga".to_string();
    }
    let stem_upper = cleaned
        .split('.')
        .next()
        .unwrap_or("")
        .to_ascii_uppercase();
    let is_reserved = matches!(
        stem_upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    );
    if is_reserved {
        cleaned.insert(0, '_');
    }
    cleaned
}

/// Detects executable downloads and deceptive double extensions like `factura.pdf.exe`.
pub fn classify_download_filename(name: &str) -> DownloadRisk {
    let clean = sanitize_download_name(name).to_ascii_lowercase();
    let parts: Vec<&str> = clean.split('.').filter(|p| !p.is_empty()).collect();
    if parts.len() < 2 {
        return DownloadRisk::Safe;
    }
    let last = *parts.last().unwrap();
    if let Some(&danger) = DANGEROUS_EXTS.iter().find(|&&e| e == last) {
        if parts.len() >= 3 {
            let prev = parts[parts.len() - 2];
            if DECOY_EXTS.contains(&prev) {
                return DownloadRisk::DoubleExtension(danger);
            }
        }
        return DownloadRisk::Executable(danger);
    }
    DownloadRisk::Safe
}

/// Flags Punycode (`xn--`) and mixed-script IDN hostnames that may spoof trusted sites.
pub fn detect_suspicious_idn(url: &str) -> Option<String> {
    let host = extract_domain_raw(url);
    if host.is_empty() {
        return None;
    }
    if host.split('.').any(|label| label.starts_with("xn--")) {
        return Some(format!("Dominio internacional codificado (Punycode): {host}"));
    }
    let has_latin = host.chars().any(|c| c.is_ascii_alphabetic());
    let has_cyrillic_or_greek = host.chars().any(|c| {
        let u = c as u32;
        (0x0370..=0x03FF).contains(&u) || (0x0400..=0x04FF).contains(&u)
    });
    if has_latin && has_cyrillic_or_greek {
        return Some(format!("Posible dominio homógrafo (alfabetos mezclados): {host}"));
    }
    None
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((hi << 4) | lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Converts a `file://` URL (stripping `?query` and `#hash`) into a normalized local `PathBuf`.
pub fn file_url_to_path(url: &str) -> Option<PathBuf> {
    let no_frag = url.split('#').next().unwrap_or(url);
    let no_query = no_frag.split('?').next().unwrap_or(no_frag);
    let rest = if let Some(r) = no_query.strip_prefix("file:///") {
        r
    } else if let Some(r) = no_query.strip_prefix("FILE:///") {
        r
    } else if let Some(r) = no_query.strip_prefix("file://localhost/") {
        r
    } else {
        return None;
    };
    let decoded = percent_decode_utf8(rest);
    if decoded.contains('\0') {
        return None;
    }
    let normalized = decoded.replace('/', "\\");
    let p = PathBuf::from(&normalized);
    if p.components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return None;
    }
    Some(p)
}

fn normalize_cmp_path(p: &Path) -> String {
    let raw = p
        .canonicalize()
        .unwrap_or_else(|_| p.to_path_buf())
        .to_string_lossy()
        .replace('/', "\\");
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    stripped.trim_end_matches('\\').to_ascii_lowercase()
}

/// Returns true ONLY when `source_url` points strictly to `<profile_dir>/welcome.html` or
/// `<profile_dir>/onboarding.html`.
pub fn is_trusted_welcome_source(source_url: &str, profile_dir: &Path) -> bool {
    let Some(src_path) = file_url_to_path(source_url) else {
        return false;
    };
    let cmp = normalize_cmp_path(&src_path);
    cmp == normalize_cmp_path(&profile_dir.join("welcome.html"))
        || cmp == normalize_cmp_path(&profile_dir.join("onboarding.html"))
}

/// If `source_url` points strictly inside `<extensions_dir>/<ext_id>/`, returns `<ext_id>`.
pub fn extract_trusted_ext_id(source_url: &str, extensions_dir: &Path) -> Option<String> {
    let src_path = file_url_to_path(source_url)?;
    let src_cmp = normalize_cmp_path(&src_path);
    let base_cmp = normalize_cmp_path(extensions_dir);
    let prefix = format!("{base_cmp}\\");
    let rel = src_cmp.strip_prefix(&prefix)?;
    let (ext_id, rest) = rel.split_once('\\')?;
    if ext_id.is_empty() || ext_id == "_shared" || rest.is_empty() {
        return None;
    }
    if ext_id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        Some(ext_id.to_string())
    } else {
        None
    }
}

pub fn unique_download_path(dir: &Path, suggested_name: &str) -> PathBuf {
    let safe_name = sanitize_download_name(suggested_name);
    let candidate = dir.join(&safe_name);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(&safe_name)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| safe_name.clone());
    let ext = Path::new(&safe_name)
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    for idx in 1..1000 {
        let next = dir.join(format!("{stem} ({idx}){ext}"));
        if !next.exists() {
            return next;
        }
    }
    candidate
}

pub fn build_theme_js(mode: PageThemeMode) -> String {
    match mode {
        PageThemeMode::Auto => {
            "(function(){const s=document.getElementById('__zynkn-theme-style');if(s)s.remove();const m=document.getElementById('__zynkn-color-scheme');if(m)m.remove();document.documentElement.style.colorScheme='';})();".to_string()
        }
        PageThemeMode::Dark => {
            "(function(){const sid='__zynkn-theme-style';const mid='__zynkn-color-scheme';const old=document.getElementById(sid);if(old)old.remove();let meta=document.getElementById(mid);if(!meta){meta=document.createElement('meta');meta.id=mid;meta.name='color-scheme';(document.head||document.documentElement).appendChild(meta);}meta.content='dark';document.documentElement.style.colorScheme='dark';const parseLum=el=>{if(!el)return null;const bg=getComputedStyle(el).backgroundColor;const m=bg&&bg.match(/rgba?\\((\\d+),\\s*(\\d+),\\s*(\\d+)(?:,\\s*([\\d.]+))?\\)/);if(!m)return null;if(m[4]!==undefined&&parseFloat(m[4])<=0.1)return null;return 0.2126*m[1]+0.7152*m[2]+0.0722*m[3];};const lum=parseLum(document.body)??parseLum(document.documentElement)??255;if(lum<138)return;const s=document.createElement('style');s.id=sid;s.textContent='html{transition:filter 180ms ease,background-color 180ms ease !important;filter:invert(0.90) hue-rotate(180deg) brightness(0.96) contrast(0.96) !important;background:#121318 !important;}img,video,picture,canvas,iframe,[role=\"img\"],[style*=\"background-image\"],.emoji{filter:invert(1) hue-rotate(180deg) brightness(1.04) contrast(1.02) !important;}img img,video *,picture *,iframe *{filter:none !important;}';(document.head||document.documentElement).appendChild(s);})();".to_string()
        }
        PageThemeMode::Light => {
            "(function(){const sid='__zynkn-theme-style';const mid='__zynkn-color-scheme';const old=document.getElementById(sid);if(old)old.remove();let meta=document.getElementById(mid);if(!meta){meta=document.createElement('meta');meta.id=mid;meta.name='color-scheme';(document.head||document.documentElement).appendChild(meta);}meta.content='light';document.documentElement.style.colorScheme='light';const parseLum=el=>{if(!el)return null;const bg=getComputedStyle(el).backgroundColor;const m=bg&&bg.match(/rgba?\\((\\d+),\\s*(\\d+),\\s*(\\d+)(?:,\\s*([\\d.]+))?\\)/);if(!m)return null;if(m[4]!==undefined&&parseFloat(m[4])<=0.1)return null;return 0.2126*m[1]+0.7152*m[2]+0.0722*m[3];};const lum=parseLum(document.body)??parseLum(document.documentElement)??255;if(lum>=138)return;const s=document.createElement('style');s.id=sid;s.textContent='html{transition:filter 180ms ease,background-color 180ms ease !important;filter:invert(0.94) hue-rotate(180deg) brightness(1.02) contrast(0.95) !important;background:#fafafa !important;}img,video,picture,canvas,iframe,[role=\"img\"],[style*=\"background-image\"],.emoji{filter:invert(1) hue-rotate(180deg) !important;}img img,video *,picture *,iframe *{filter:none !important;}';(document.head||document.documentElement).appendChild(s);})();".to_string()
        }
    }
}

pub const PIP_JS: &str = r#"(function(){
  const collect = (doc) => {
    const out = [];
    try { out.push(...doc.querySelectorAll('video')); } catch (_) {}
    try {
      for (const f of doc.querySelectorAll('iframe')) {
        try {
          if (f.contentDocument) out.push(...collect(f.contentDocument));
        } catch (_) {}
      }
    } catch (_) {}
    return out;
  };
  try {
    if (document.pictureInPictureElement) {
      document.exitPictureInPicture().catch(() => {});
      return;
    }
  } catch (_) {}
  const vids = collect(document).filter(v => v.readyState > 0 || v.src || v.currentSrc);
  const pick = vids.find(v => !v.paused && v.getBoundingClientRect().width > 120)
    || [...vids].sort((a, b) => {
      const ra = a.getBoundingClientRect(), rb = b.getBoundingClientRect();
      return (rb.width * rb.height) - (ra.width * ra.height);
    })[0];
  if (!pick) return;
  try { pick.removeAttribute('disablePictureInPicture'); } catch (_) {}
  if (pick.requestPictureInPicture) {
    pick.requestPictureInPicture().catch(() => {});
  }
})();"#;

pub fn build_translate_start_js(target_lang: &str, use_wv2_bridge: bool) -> String {
    let lang_json = serde_json::to_string(target_lang).unwrap_or_else(|_| "\"es\"".to_string());
    let emit_expr = if use_wv2_bridge {
        "if(window.chrome&&window.chrome.webview)window.chrome.webview.postMessage"
    } else {
        "console.debug"
    };
    format!(
        r#"(function(){{
  const targetLang = {lang_json};
  const emit = (msg) => {emit_expr}(msg);
  const SKIP = new Set(['SCRIPT','STYLE','NOSCRIPT','CODE','PRE','KBD','SAMP','TEXTAREA','INPUT','SELECT','SVG','MATH']);
  if (!window.__zynknOrigNodes) {{
    const walker = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT, {{
      acceptNode(n) {{
        const p = n.parentElement;
        if (!p || SKIP.has(p.tagName) || p.isContentEditable) return NodeFilter.FILTER_REJECT;
        const txt = (n.nodeValue || '').trim();
        if (txt.length < 2 || !/[a-zA-Z\u00C0-\u024F\u0400-\u04FF\u4E00-\u9FFF\u3040-\u30FF]/.test(txt)) return NodeFilter.FILTER_REJECT;
        const st = getComputedStyle(p);
        if (st.display === 'none' || st.visibility === 'hidden') return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      }}
    }});
    const nodes = [];
    const origs = [];
    let node;
    while ((node = walker.nextNode()) && nodes.length < 400) {{
      nodes.push(node);
      origs.push(node.nodeValue);
    }}
    window.__zynknOrigNodes = nodes;
    window.__zynknOrigTexts = origs;
  }}
  const origs = window.__zynknOrigTexts || [];
  const total = origs.length;
  if (total === 0) {{
    emit('__ZYNKN_TR_REQ__:' + JSON.stringify({{ lang: targetLang, total: 0, offset: 0, items: [] }}));
    return;
  }}
  window.__zynknApplyTrBatch = function(offset, arr) {{
    const nodes = window.__zynknOrigNodes || [];
    for (let i = 0; i < arr.length; i++) {{
      const n = nodes[offset + i];
      if (n && n.isConnected && typeof arr[i] === 'string') {{
        n.nodeValue = arr[i];
      }}
    }}
  }};
  window.__zynknRestoreOrig = function() {{
    const nodes = window.__zynknOrigNodes || [];
    const texts = window.__zynknOrigTexts || [];
    for (let i = 0; i < nodes.length; i++) {{
      if (nodes[i] && nodes[i].isConnected) nodes[i].nodeValue = texts[i];
    }}
    delete window.__zynknOrigNodes;
    delete window.__zynknOrigTexts;
  }};
  const CHUNK = 20;
  for (let off = 0; off < total; off += CHUNK) {{
    const slice = origs.slice(off, off + CHUNK).map(s => s.length > 600 ? s.slice(0, 600) : s);
    emit('__ZYNKN_TR_REQ__:' + JSON.stringify({{ lang: targetLang, total, offset: off, items: slice }}));
  }}
}})();"#
    )
}

pub const WV2_INIT_WATCHER_JS: &str = r#"
(function() {
  if (window.__zynknWv2Init) return;
  window.__zynknWv2Init = true;
  try {
    if (!navigator.globalPrivacyControl) {
      Object.defineProperty(navigator, 'globalPrivacyControl', { value: true, configurable: false });
    }
  } catch (_) {}
  const emit = (msg) => {
    try {
      if (window.chrome && window.chrome.webview) window.chrome.webview.postMessage(msg);
    } catch (_) {}
  };
  // Glance (Alt+Click any http/https link)
  window.addEventListener('click', function(e) {
    if (!e.altKey || e.button !== 0 || e.ctrlKey || e.metaKey) return;
    const a = e.target && e.target.closest ? e.target.closest('a[href]') : null;
    if (a && /^https?:\/\//i.test(a.href)) {
      e.preventDefault();
      e.stopPropagation();
      emit('__ZYNKN_GLANCE__:' + a.href);
    }
  }, true);

  // Media / volume watcher
  if (typeof window.__zynknVol !== 'number') window.__zynknVol = 1.0;
  let lastPayload = '';
  const audibleSet = new WeakSet();
  function mediaElements() { return [...document.querySelectorAll('video, audio')]; }
  function isLikelyAudible(el) {
    if (el.tagName === 'AUDIO') return true;
    if (el.muted || el.defaultMuted) return false;
    if (el.volume <= 0.005) return false;
    if (el.loop && el.autoplay && !el.controls) return false;
    return true;
  }
  function pickPrimary() {
    const els = mediaElements();
    for (const e of els) {
      if (!e.paused && !e.ended && e.readyState > 1 && isLikelyAudible(e)) {
        audibleSet.add(e);
        return e;
      }
    }
    for (const e of els) {
      if (audibleSet.has(e) && e.readyState > 0 && !e.ended) return e;
    }
    return null;
  }
  function emitState() {
    const target = pickPrimary();
    let payload = '0|0|0|0|0|0';
    if (target) {
      const playing = !target.paused && !target.ended && target.readyState > 1 && !target.muted && target.volume > 0.005;
      const paused = target.paused;
      const dur = Number(target.duration);
      const isLive = !isFinite(dur) || dur <= 0 || dur > 86400;
      const cur = Math.max(0, Number(target.currentTime || 0));
      payload = `1|${playing ? 1 : 0}|${paused ? 1 : 0}|${isLive ? 1 : 0}|${cur.toFixed(1)}|${isLive ? 0 : dur.toFixed(1)}`;
    }
    if (payload !== lastPayload) {
      lastPayload = payload;
      emit('__ZYNKN_MEDIA__:' + payload);
    }
  }
  window.__zynknEmitMedia = emitState;
  window.__zynknApplyVol = function() {
    const v = Math.max(0, Math.min(1, Number(window.__zynknVol ?? 1)));
    for (const el of mediaElements()) {
      try { if (!el.muted && Math.abs(el.volume - v) > 0.005) el.volume = v; } catch (_) {}
    }
    emitState();
  };
  function hook(el) {
    if (el.__zynknBound) return;
    el.__zynknBound = true;
    ['play', 'playing', 'pause', 'ended', 'volumechange', 'loadedmetadata', 'seeked'].forEach(ev => {
      el.addEventListener(ev, emitState, { passive: true });
    });
  }
  const scan = () => { mediaElements().forEach(hook); emitState(); };
  setInterval(scan, 1000);
  // Real per-tab JS heap + DOM node reporter for WebView2 RAM breakdown
  function emitHeap() {
    if (document.visibilityState !== 'visible') return;
    try {
      const mem = performance && performance.memory ? performance.memory.usedJSHeapSize : 0;
      const mb = mem > 0 ? (mem / 1048576) : 0;
      const nodes = document.getElementsByTagName('*').length || 0;
      const hasLiveVid = [...document.querySelectorAll('video')].some(v => !v.paused && !v.ended && v.videoWidth >= 320);
      emit(`__ZYNKN_HEAP__:${mb.toFixed(1)}|${nodes}|${hasLiveVid ? 1 : 0}`);
    } catch (_) {}
  }
  setInterval(emitHeap, 3500);
  setTimeout(emitHeap, 1800);
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', scan, { once: true });
  } else {
    scan();
  }
})();
"#;

/// Generates a sanitized, zero-PII beta diagnostic report safe to share in GitHub issues.
/// Never includes URLs, browsing history, emails, tokens, cookies, or passwords.
#[allow(clippy::too_many_arguments)]
pub fn sanitize_beta_report(
    version: &str,
    engine_label: &str,
    os_info: &str,
    gpu_on: bool,
    doh_label: &str,
    ui_mb: f64,
    tree_mb: f64,
    process_count: usize,
    tab_count: usize,
    sleeping_count: usize,
    blocked_requests: u64,
    process_failures: u64,
    recent_error_lines: &[String],
) -> String {
    let clean_errors: Vec<String> = recent_error_lines
        .iter()
        .rev()
        .take(12)
        .map(|line| redact_sensitive_tokens(line))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let mut out = String::new();
    out.push_str("=== ZynkN Reporte de Diagnóstico Beta (Sanitizado) ===\n");
    out.push_str(&format!("Versión: {version}\n"));
    out.push_str(&format!("Motor: {engine_label}\n"));
    out.push_str(&format!("Sistema: {os_info}\n"));
    out.push_str(&format!("GPU WebView2: {}\n", if gpu_on { "Activa" } else { "Desactivada (CPU)" }));
    out.push_str(&format!("DoH: {doh_label}\n"));
    out.push_str(&format!("RAM UI (GPUI): {ui_mb:.1} MB\n"));
    out.push_str(&format!("RAM Árbol total: {tree_mb:.1} MB ({process_count} procesos)\n"));
    out.push_str(&format!("Pestañas: {tab_count} ({sleeping_count} dormidas)\n"));
    out.push_str(&format!("Bloqueos escudo: {blocked_requests}\n"));
    out.push_str(&format!("Fallos de proceso: {process_failures}\n"));
    out.push_str("Privacidad: sin URLs, historial, correos, tokens ni contraseñas.\n");
    out.push_str("\n--- Últimos eventos técnicos (redactados) ---\n");
    if clean_errors.is_empty() {
        out.push_str("(Sin errores recientes)\n");
    } else {
        for line in clean_errors {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out
}

fn redact_sensitive_tokens(line: &str) -> String {
    let mut tokens = Vec::new();
    for tok in line.split_whitespace() {
        let lower = tok.to_ascii_lowercase();
        if lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("file://")
        {
            tokens.push("[URL_REDACTADA]".to_string());
        } else if tok.contains('@') && tok.contains('.') {
            tokens.push("[EMAIL_REDACTADO]".to_string());
        } else if lower.contains("bearer") || lower.contains("token=") || lower.contains("password=")
        {
            tokens.push("[SECRETO_REDACTADO]".to_string());
        } else {
            tokens.push(tok.to_string());
        }
    }
    tokens.join(" ")
}

#[cfg(test)]
mod security_tests {
    use super::*;

    #[test]
    fn sanitizes_beta_report_without_leaking_urls_emails_or_tokens() {
        let errs = vec![
            "PANIC loading https://secret.example.com/private?a=1 for alice@example.com".to_string(),
            "auth failed token=abc123def456".to_string(),
        ];
        let rep = sanitize_beta_report(
            "0.8.0",
            "WebView2",
            "Windows x64",
            true,
            "Cloudflare (1.1.1.1)",
            21.5,
            84.2,
            7,
            4,
            1,
            12,
            0,
            &errs,
        );
        assert!(rep.contains("0.8.0"));
        assert!(!rep.contains("secret.example.com"));
        assert!(!rep.contains("alice@example.com"));
        assert!(!rep.contains("abc123def456"));
        assert!(rep.contains("[URL_REDACTADA]"));
        assert!(rep.contains("[EMAIL_REDACTADO]"));
        assert!(rep.contains("[SECRETO_REDACTADO]"));
    }

    #[test]
    fn sanitizes_download_names_and_detects_risks() {
        assert_eq!(sanitize_download_name("../../evil.exe"), "evil.exe");
        assert_eq!(sanitize_download_name("CON.txt"), "_CON.txt");
        assert_eq!(sanitize_download_name("file.exe. . "), "file.exe");
        assert_eq!(sanitize_download_name("???"), "___");
        assert_eq!(sanitize_download_name("..."), "descarga");
        assert_eq!(classify_download_filename("reporte.pdf"), DownloadRisk::Safe);
        assert_eq!(
            classify_download_filename("setup.exe"),
            DownloadRisk::Executable("exe")
        );
        assert_eq!(
            classify_download_filename("factura.pdf.exe"),
            DownloadRisk::DoubleExtension("exe")
        );
    }

    #[test]
    fn detects_punycode_and_mixed_script_idn() {
        assert!(detect_suspicious_idn("https://github.com/yeosinn/zynkn").is_none());
        assert!(detect_suspicious_idn("https://xn--pypal-4ve.com/login").is_some());
        assert!(detect_suspicious_idn("https://p\u{0430}ypal.com/").is_some());
    }

    #[test]
    fn validates_trusted_ipc_sources_strictly() {
        let prof = Path::new(r"C:\Users\Test\ZynkN\.zynkn-profile");
        let exts = prof.join("extensions");
        assert!(is_trusted_welcome_source(
            "file:///C:/Users/Test/ZynkN/.zynkn-profile/welcome.html?step=2",
            prof
        ));
        assert!(is_trusted_welcome_source(
            "file:///C:/Users/Test/ZynkN/.zynkn-profile/onboarding.html?engine=WebView2",
            prof
        ));
        assert!(!is_trusted_welcome_source(
            "file:///C:/Users/Test/Downloads/onboarding.html",
            prof
        ));
        assert!(!is_trusted_welcome_source("https://evil.example/welcome.html", prof));
        assert!(!is_trusted_welcome_source(
            "file:///C:/Users/Test/Downloads/welcome.html",
            prof
        ));
        assert_eq!(
            extract_trusted_ext_id(
                "file:///C:/Users/Test/ZynkN/.zynkn-profile/extensions/youtube-zen/popup.html?theme=midnight",
                &exts
            )
            .as_deref(),
            Some("youtube-zen")
        );
        assert!(extract_trusted_ext_id(
            "file:///C:/Users/Test/ZynkN/.zynkn-profile/extensions/../evil/popup.html",
            &exts
        )
        .is_none());
        assert!(extract_trusted_ext_id(
            "https://evil.example/extensions/youtube-zen/popup.html",
            &exts
        )
        .is_none());
    }
}
