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

pub fn unique_download_path(dir: &Path, suggested_name: &str) -> PathBuf {
    let safe_name = Path::new(suggested_name)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "descarga".to_string());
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

pub const PIP_JS: &str = r#"(function(){const v=[...document.querySelectorAll('video')].find(x=>!x.paused&&x.readyState>0)||document.querySelector('video');if(!v)return;if(document.pictureInPictureElement){document.exitPictureInPicture().catch(()=>{});}else if(v.requestPictureInPicture){v.requestPictureInPicture().catch(()=>{});}})();"#;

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
