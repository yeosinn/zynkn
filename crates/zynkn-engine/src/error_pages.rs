//! Built-in cosmic offline, network, TLS, DNS, Phishing, and HTTP 4xx/5xx pages + Comet Dodge v2.
//! 100% self-contained (zero external requests), HTML-escaped against XSS, and aligned with
//! ZynkN's Midnight Cosmic design system.

use crate::shared::extract_domain_raw;

/// Categorized browser navigation error rendered with a custom ZynkN page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorPageKind {
    Offline,
    DnsNotFound,
    CannotConnect,
    Timeout,
    RedirectLoop,
    TlsBlocked,
    PhishingBlocked,
    HttpStatus(u16),
    Generic(i32),
}

/// Escapes untrusted text for safe insertion into HTML element bodies and attributes.
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

fn safe_http_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn safe_js_json(val: &str) -> String {
    serde_json::to_string(val)
        .unwrap_or_else(|_| "\"\"".to_string())
        .replace("</", "<\\/")
}

fn encode_query_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn describe_error(
    kind: ErrorPageKind,
    domain: &str,
    code_label: &str,
) -> (&'static str, &'static str, String, String, &'static str, bool, bool) {
    let dom = if domain.is_empty() { "el sitio" } else { domain };
    match kind {
        ErrorPageKind::Offline => (
            "SIN CONEXIÓN",
            "#22d3ee",
            "Se perdió la conexión a Internet".to_string(),
            "Parece que no hay Wi-Fi ni red disponible ahora mismo. Revisa tu conexión o pulsa Espacio para jugar a Comet Dodge mientras vuelve la señal.".to_string(),
            "ERR_INTERNET_DISCONNECTED",
            true,
            false,
        ),
        ErrorPageKind::DnsNotFound => (
            "DNS NO ENCONTRADO",
            "#8b7cff",
            format!("No pudimos encontrar «{dom}»"),
            "El servidor DNS no devolvió ninguna dirección para este dominio. Comprueba si hay alguna errata en la URL o búscalo directamente.".to_string(),
            "ERR_NAME_NOT_RESOLVED",
            false,
            true,
        ),
        ErrorPageKind::CannotConnect => (
            "SIN RESPUESTA DEL SERVIDOR",
            "#f59e0b",
            format!("No se pudo conectar con «{dom}»"),
            "El servidor rechazó la conexión, se reinició o no está accesible ahora mismo. Inténtalo de nuevo en unos segundos.".to_string(),
            code_label_static(code_label, "ERR_CONNECTION_FAILED"),
            false,
            false,
        ),
        ErrorPageKind::Timeout => (
            "TIEMPO AGOTADO",
            "#f59e0b",
            format!("«{dom}» tardó demasiado en responder"),
            "La conexión expiró antes de recibir datos. Puede deberse a una red lenta, un cortafuegos o una caída temporal del servicio.".to_string(),
            "ERR_CONNECTION_TIMED_OUT",
            false,
            false,
        ),
        ErrorPageKind::RedirectLoop => (
            "BUCLE DE REDIRECCIONES",
            "#f59e0b",
            format!("«{dom}» redirigió demasiadas veces"),
            "El servidor envió una cadena infinita de redirecciones. Prueba a limpiar las cookies de este sitio o volver más tarde.".to_string(),
            "ERR_TOO_MANY_REDIRECTS",
            false,
            false,
        ),
        ErrorPageKind::TlsBlocked => (
            "BLOQUEO DE SEGURIDAD TLS",
            "#f43f5e",
            "Tu conexión no es privada".to_string(),
            "ZynkN bloqueó esta página porque su certificado TLS está caducado, revocado o no coincide con el dominio. No continúes si no confías plenamente en la red.".to_string(),
            code_label_static(code_label, "ERR_CERT_INVALID"),
            false,
            false,
        ),
        ErrorPageKind::PhishingBlocked => (
            "ALERTA ANTI-PHISHING",
            "#f43f5e",
            "Sitio peligroso bloqueado por ZynkN".to_string(),
            if code_label.is_empty() {
                "Este sitio parece intentar suplantar a una marca legítima o robar tus contraseñas y datos bancarios.".to_string()
            } else {
                code_label.to_string()
            },
            "ZYNKN_PHISHING_SHIELD",
            false,
            false,
        ),
        ErrorPageKind::HttpStatus(404) => (
            "HTTP 404",
            "#8b7cff",
            "Esta página no existe".to_string(),
            "El enlace puede estar roto, caducado o la página se movió a otra dirección.".to_string(),
            "HTTP_404_NOT_FOUND",
            false,
            true,
        ),
        ErrorPageKind::HttpStatus(403) => (
            "HTTP 403",
            "#f59e0b",
            "Acceso denegado".to_string(),
            "El servidor entendió tu petición, pero no tienes permiso para ver este recurso.".to_string(),
            "HTTP_403_FORBIDDEN",
            false,
            false,
        ),
        ErrorPageKind::HttpStatus(401) => (
            "HTTP 401",
            "#f59e0b",
            "Autenticación requerida".to_string(),
            "Este sitio requiere iniciar sesión o credenciales válidas para continuar.".to_string(),
            "HTTP_401_UNAUTHORIZED",
            false,
            false,
        ),
        ErrorPageKind::HttpStatus(429) => (
            "HTTP 429",
            "#f59e0b",
            "Demasiadas peticiones".to_string(),
            "El servidor está limitando temporalmente las solicitudes desde tu red. Espera un momento y reintenta.".to_string(),
            "HTTP_429_TOO_MANY_REQUESTS",
            false,
            false,
        ),
        ErrorPageKind::HttpStatus(code) if code >= 500 => (
            "ERROR DEL SERVIDOR",
            "#f43f5e",
            format!("El servidor respondió con un error ({code})"),
            "No es un fallo de tu PC ni de ZynkN: el propio sitio está experimentando problemas internos o mantenimiento.".to_string(),
            code_label_static(code_label, "HTTP_5XX_SERVER_ERROR"),
            false,
            false,
        ),
        ErrorPageKind::HttpStatus(_) => (
            "ERROR HTTP",
            "#8b7cff",
            "No se pudo cargar la página".to_string(),
            "El servidor devolvió un código de error inesperado.".to_string(),
            code_label_static(code_label, "HTTP_ERROR"),
            false,
            false,
        ),
        ErrorPageKind::Generic(_) => (
            "ERROR DE RED",
            "#8b7cff",
            "No se pudo abrir esta página".to_string(),
            "Ocurrió un error al intentar establecer la conexión. Revisa la dirección o inténtalo de nuevo.".to_string(),
            code_label_static(code_label, "ERR_NETWORK_ERROR"),
            false,
            false,
        ),
    }
}

fn code_label_static(dynamic: &str, fallback: &'static str) -> &'static str {
    match dynamic {
        "ERR_CONNECTION_REFUSED" => "ERR_CONNECTION_REFUSED",
        "ERR_CONNECTION_RESET" => "ERR_CONNECTION_RESET",
        "ERR_ADDRESS_UNREACHABLE" => "ERR_ADDRESS_UNREACHABLE",
        "ERR_INVALID_HTTP_RESPONSE" => "ERR_INVALID_HTTP_RESPONSE",
        "ERR_CERT_COMMON_NAME_INVALID" => "ERR_CERT_COMMON_NAME_INVALID",
        "ERR_CERT_DATE_INVALID" => "ERR_CERT_DATE_INVALID",
        "ERR_CERT_REVOKED" => "ERR_CERT_REVOKED",
        "ERR_CERT_INVALID" => "ERR_CERT_INVALID",
        "HTTP_500_INTERNAL_SERVER_ERROR" => "HTTP_500_INTERNAL_SERVER_ERROR",
        "HTTP_502_BAD_GATEWAY" => "HTTP_502_BAD_GATEWAY",
        "HTTP_503_SERVICE_UNAVAILABLE" => "HTTP_503_SERVICE_UNAVAILABLE",
        "HTTP_504_GATEWAY_TIMEOUT" => "HTTP_504_GATEWAY_TIMEOUT",
        "HTTP_400_BAD_REQUEST" => "HTTP_400_BAD_REQUEST",
        _ => fallback,
    }
}

fn icon_svg(kind: ErrorPageKind, accent: &str) -> String {
    match kind {
        ErrorPageKind::Offline => format!(
            r#"<svg viewBox="0 0 24 24" width="32" height="32" fill="none" stroke="{accent}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><line x1="2" y1="2" x2="22" y2="22"/><path d="M8.5 16.5a5 5 0 0 1 7 0"/><path d="M2 8.82a15 15 0 0 1 4.17-2.65"/><path d="M10.66 5c4.01-.36 8.14.9 11.34 3.76"/><path d="M16.85 11.25a10 10 0 0 1 2.22 1.68"/><path d="M5 13a10 10 0 0 1 5.24-2.76"/><line x1="12" y1="20" x2="12.01" y2="20"/></svg>"#
        ),
        ErrorPageKind::TlsBlocked | ErrorPageKind::PhishingBlocked => format!(
            r#"<svg viewBox="0 0 24 24" width="32" height="32" fill="none" stroke="{accent}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/></svg>"#
        ),
        ErrorPageKind::HttpStatus(404) | ErrorPageKind::DnsNotFound => format!(
            r#"<svg viewBox="0 0 24 24" width="32" height="32" fill="none" stroke="{accent}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/><line x1="8" y1="11" x2="14" y2="11"/></svg>"#
        ),
        _ => format!(
            r#"<svg viewBox="0 0 24 24" width="32" height="32" fill="none" stroke="{accent}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/></svg>"#
        ),
    }
}

const COMET_DODGE_HTML: &str = r#"<div class="game-wrap">
  <div class="game-hdr">
    <span>Comet Dodge v2</span>
    <span class="game-meta"><span id="zk-score">0 · Mejor: 0</span><button id="zk-mute" class="mute-btn" type="button" title="Activar/silenciar audio retro">🔊</button></span>
  </div>
  <canvas id="zk-game" width="540" height="170"></canvas>
  <div class="game-hint">Pulsa <kbd>Espacio</kbd>, <kbd>↑</kbd> o clic para volar · Coge <span style="color:#fbbf24">★ +25</span> y <span style="color:#22d3ee">◈ Escudo</span></div>
</div>"#;

const COMET_DODGE_JS: &str = r#"
(function(){
  const cv = document.getElementById('zk-game');
  if (!cv) return;
  const ctx = cv.getContext('2d');
  const scoreEl = document.getElementById('zk-score');
  const muteBtn = document.getElementById('zk-mute');
  let best = 0, muted = false, audioCtx = null;
  try { best = parseInt(localStorage.getItem('zk_comet_best') || '0', 10) || 0; } catch (_) {}
  function beep(freq, dur, type='sine', vol=0.05){
    if (muted) return;
    try {
      if (!audioCtx) audioCtx = new (window.AudioContext || window.webkitAudioContext)();
      const o = audioCtx.createOscillator(), g = audioCtx.createGain();
      o.type = type; o.frequency.value = freq; g.gain.value = vol;
      o.connect(g); g.connect(audioCtx.destination);
      o.start(); g.gain.exponentialRampToValueAtTime(0.0001, audioCtx.currentTime + dur);
      o.stop(audioCtx.currentTime + dur);
    } catch (_) {}
  }
  if (muteBtn) muteBtn.addEventListener('click', (e) => {
    e.stopPropagation(); muted = !muted; muteBtn.textContent = muted ? '🔇' : '🔊';
  });
  let running = false, over = false, shipY = 85, vy = 0, score = 0, shield = 0, tick = 0;
  let rocks = [], pickups = [], particles = [], trail = [];
  function spawnParticles(x, y, col, n){
    for (let i = 0; i < n; i++) {
      const a = Math.random() * Math.PI * 2, sp = 1 + Math.random() * 3.8;
      particles.push({ x, y, vx: Math.cos(a) * sp, vy: Math.sin(a) * sp, life: 22 + Math.random() * 14, col });
    }
  }
  function reset(){
    shipY = cv.height / 2; vy = 0; score = 0; shield = 0; tick = 0;
    rocks = []; pickups = []; particles = []; trail = []; over = false; running = true;
    beep(420, 0.12, 'triangle', 0.04);
  }
  function boost(){
    if (!running || over) reset();
    vy = -4.7;
    beep(260, 0.06, 'sine', 0.025);
  }
  window.addEventListener('keydown', e => {
    if (e.code === 'Space' || e.code === 'ArrowUp') { e.preventDefault(); boost(); }
  });
  cv.addEventListener('pointerdown', boost);
  function drawRock(r){
    ctx.save(); ctx.translate(r.x, r.y); ctx.rotate(r.rot);
    ctx.fillStyle = '#6d5ce7'; ctx.strokeStyle = 'rgba(255,255,255,0.28)'; ctx.lineWidth = 1.2;
    ctx.beginPath();
    for (let i = 0; i < r.verts.length; i++) {
      const [vx, vy] = r.verts[i];
      if (i === 0) ctx.moveTo(vx, vy); else ctx.lineTo(vx, vy);
    }
    ctx.closePath(); ctx.fill(); ctx.stroke();
    ctx.fillStyle = 'rgba(13,14,20,0.35)';
    ctx.beginPath(); ctx.arc(-r.r * 0.25, -r.r * 0.2, r.r * 0.22, 0, Math.PI * 2); ctx.fill();
    ctx.restore();
  }
  function makeRock(speed){
    const r = 8 + Math.random() * 10, verts = [];
    for (let i = 0; i < 8; i++) {
      const a = (i / 8) * Math.PI * 2, rad = r * (0.78 + Math.random() * 0.3);
      verts.push([Math.cos(a) * rad, Math.sin(a) * rad]);
    }
    return { x: cv.width + 18, y: 18 + Math.random() * (cv.height - 36), r, v: speed, rot: 0, spin: (Math.random() - 0.5) * 0.06, verts };
  }
  function loop(){
    ctx.clearRect(0, 0, cv.width, cv.height);
    for (let i = 0; i < 24; i++) {
      const sp = running ? (1.2 + (i % 3) * 0.8) : 0.35;
      const sx = ((i * 83 - tick * sp) % cv.width + cv.width) % cv.width;
      ctx.fillStyle = `rgba(226,232,240,${0.25 + (i % 4) * 0.14})`;
      ctx.fillRect(sx, (i * 47) % cv.height, i % 5 === 0 ? 2 : 1.3, i % 5 === 0 ? 2 : 1.3);
    }
    if (running && !over) {
      tick++;
      const tier = Math.min(3.5, score / 420);
      vy += 0.23;
      shipY = Math.max(12, Math.min(cv.height - 12, shipY + vy));
      trail.push({ x: 56, y: shipY, life: 14 });
      if (tick % Math.max(24, 48 - Math.floor(score / 180)) === 0) rocks.push(makeRock(3.2 + tier));
      if (tick % 110 === 0) {
        pickups.push({ x: cv.width + 14, y: 24 + Math.random() * (cv.height - 48), v: 2.8 + tier * 0.5, kind: Math.random() < 0.24 ? 'shield' : 'star' });
      }
      rocks.forEach(r => { r.x -= r.v; r.rot += r.spin; });
      pickups.forEach(p => { p.x -= p.v; });
      rocks = rocks.filter(r => r.x > -28);
      pickups = pickups.filter(p => p.x > -20);
      for (let i = pickups.length - 1; i >= 0; i--) {
        const p = pickups[i], dx = p.x - 62, dy = p.y - shipY;
        if (dx * dx + dy * dy < 20 * 20) {
          if (p.kind === 'shield') { shield = 1; spawnParticles(p.x, p.y, '#22d3ee', 12); beep(660, 0.18, 'triangle', 0.05); }
          else { score += 25; spawnParticles(p.x, p.y, '#fbbf24', 10); beep(880, 0.1, 'sine', 0.05); }
          pickups.splice(i, 1);
        }
      }
      for (let i = rocks.length - 1; i >= 0; i--) {
        const r = rocks[i], dx = r.x - 62, dy = r.y - shipY;
        if (dx * dx + dy * dy < (r.r + 7) * (r.r + 7)) {
          if (shield > 0) {
            shield = 0; rocks.splice(i, 1); spawnParticles(r.x, r.y, '#22d3ee', 16); beep(320, 0.18, 'sawtooth', 0.05);
          } else {
            over = true; running = false; spawnParticles(62, shipY, '#f43f5e', 24); beep(110, 0.35, 'sawtooth', 0.06);
            if (score > best) { best = score; try { localStorage.setItem('zk_comet_best', String(best)); } catch (_) {} }
          }
        }
      }
      score++;
    }
    trail.forEach(t => { t.x -= 2.4; t.life--; });
    trail = trail.filter(t => t.life > 0);
    trail.forEach(t => {
      ctx.fillStyle = `rgba(34,211,238,${t.life / 20})`;
      ctx.beginPath(); ctx.arc(t.x, t.y, Math.max(1, t.life / 3.4), 0, Math.PI * 2); ctx.fill();
    });
    pickups.forEach(p => {
      ctx.save(); ctx.translate(p.x, p.y);
      ctx.fillStyle = p.kind === 'shield' ? '#22d3ee' : '#fbbf24';
      ctx.beginPath();
      if (p.kind === 'shield') { ctx.moveTo(0, -8); ctx.lineTo(7, 0); ctx.lineTo(0, 8); ctx.lineTo(-7, 0); }
      else { for (let i = 0; i < 5; i++) { const a = i * Math.PI * 2 / 5 - Math.PI / 2; ctx.lineTo(Math.cos(a) * 8, Math.sin(a) * 8); const b = a + Math.PI / 5; ctx.lineTo(Math.cos(b) * 3.6, Math.sin(b) * 3.6); } }
      ctx.closePath(); ctx.fill(); ctx.restore();
    });
    rocks.forEach(drawRock);
    particles.forEach(p => { p.x += p.vx; p.y += p.vy; p.life--; ctx.fillStyle = p.col; ctx.globalAlpha = Math.max(0, p.life / 30); ctx.fillRect(p.x, p.y, 2.5, 2.5); ctx.globalAlpha = 1; });
    particles = particles.filter(p => p.life > 0);
    ctx.save(); ctx.translate(62, shipY); ctx.rotate(Math.max(-0.45, Math.min(0.45, vy * 0.06)));
    if (shield > 0) { ctx.strokeStyle = 'rgba(34,211,238,0.8)'; ctx.lineWidth = 2; ctx.beginPath(); ctx.arc(0, 0, 14, 0, Math.PI * 2); ctx.stroke(); }
    ctx.fillStyle = '#22d3ee';
    ctx.beginPath(); ctx.moveTo(12, 0); ctx.lineTo(-8, -6.5); ctx.lineTo(-4.5, 0); ctx.lineTo(-8, 6.5); ctx.closePath(); ctx.fill();
    ctx.restore();
    if (!running) {
      ctx.fillStyle = 'rgba(243,245,250,0.88)';
      ctx.font = '600 13px Inter, system-ui, sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(over ? '¡Impacto! Pulsa Espacio o clic para reintentar' : 'Pulsa Espacio o clic para despegar', cv.width / 2 + 24, cv.height / 2 + 4);
    }
    if (scoreEl) scoreEl.textContent = `${score} · Mejor: ${best}${shield ? ' · ◈' : ''}`;
    requestAnimationFrame(loop);
  }
  loop();
})();
"#;

const ERROR_PAGE_CSS: &str = r#"
  :root { --bg:#0d0e14; --card:#141620; --border:rgba(255,255,255,0.10); --text:#f3f5fa; --muted:#9aa3b5; }
  * { box-sizing:border-box; margin:0; padding:0; }
  html { min-height:100%; background:radial-gradient(circle at 20% 10%, color-mix(in srgb,var(--accent) 16%, transparent), transparent 46%), radial-gradient(circle at 80% 85%, rgba(139,124,255,0.10), transparent 44%), var(--bg); }
  body { min-height:100vh; background:transparent; color:var(--text); font-family:Inter,'Segoe UI',system-ui,sans-serif; display:grid; place-items:center; overflow:hidden; }
  #zk-stars { position:fixed; inset:0; width:100%; height:100%; pointer-events:none; }
  .zk-art { position:fixed; inset:0; pointer-events:none; z-index:0; overflow:hidden; }
  .zk-floor { position:absolute; left:0; right:0; bottom:18px; height:2px; background:rgba(148,163,184,0.22); }
  .zk-doodle-bl { position:absolute; left:24px; bottom:18px; width:260px; height:190px; }
  .zk-doodle-tr { position:absolute; right:26px; top:-6px; width:156px; height:170px; transform-origin:68% 0%; animation:zk-sway 4.8s ease-in-out infinite; }
  .zk-bob { animation:zk-bob 2.6s ease-in-out infinite; transform-origin:center; }
  .zk-blink { animation:zk-blink 4.2s ease-in-out infinite; }
  .zk-spark { animation:zk-spark 1.2s ease-in-out infinite alternate; }
  @keyframes zk-sway { 0%,100% { transform:rotate(-3.5deg); } 50% { transform:rotate(3.5deg); } }
  @keyframes zk-bob { 0%,100% { transform:translateY(0); } 50% { transform:translateY(-6px); } }
  @keyframes zk-blink { 0%,46%,52%,100% { opacity:1; } 49% { opacity:0.15; } }
  @keyframes zk-spark { 0% { opacity:0.3; transform:scale(0.85); } 100% { opacity:1; transform:scale(1.15); } }
  @media (prefers-reduced-motion: reduce) { .zk-doodle-tr, .zk-bob, .zk-blink, .zk-spark { animation:none; } }
  @media (max-width: 900px) { .zk-art { opacity:0.35; } .zk-doodle-bl { transform:scale(0.75); transform-origin:left bottom; left:8px; } .zk-doodle-tr { transform:scale(0.75); transform-origin:right top; right:8px; } }
  @media (max-width: 680px) { .zk-art { display:none; } }
  .card { position:relative; z-index:1; width:min(600px,calc(100vw - 36px)); background:color-mix(in srgb,var(--card) 92%, transparent); border:1px solid var(--border); border-radius:20px; padding:30px; box-shadow:0 28px 80px rgba(0,0,0,0.55); backdrop-filter:blur(16px); }
  .top { display:flex; align-items:center; gap:14px; margin-bottom:18px; }
  .ico { width:56px; height:56px; border-radius:15px; display:grid; place-items:center; background:color-mix(in srgb,var(--accent) 14%, transparent); border:1px solid color-mix(in srgb,var(--accent) 34%, transparent); flex-shrink:0; }
  .badge { display:inline-block; font-size:11px; font-weight:700; letter-spacing:0.08em; color:var(--accent); background:color-mix(in srgb,var(--accent) 14%, transparent); border:1px solid color-mix(in srgb,var(--accent) 30%, transparent); padding:3px 9px; border-radius:999px; margin-bottom:8px; }
  h1 { font-size:22px; font-weight:700; letter-spacing:-0.02em; line-height:1.25; }
  p { margin-top:10px; font-size:14px; line-height:1.6; color:var(--muted); }
  .url { margin-top:14px; padding:9px 12px; border-radius:10px; background:rgba(255,255,255,0.04); border:1px solid var(--border); font-family:'JetBrains Mono',Consolas,monospace; font-size:12px; color:#cbd5e1; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
  .actions { display:flex; flex-wrap:wrap; gap:10px; margin-top:20px; }
  .btn { height:38px; padding:0 16px; border-radius:10px; border:1px solid var(--border); background:rgba(255,255,255,0.06); color:var(--text); font-weight:600; font-size:13.5px; cursor:pointer; transition:transform .12s, background .15s, border-color .15s; }
  .btn:hover { background:rgba(255,255,255,0.11); border-color:rgba(255,255,255,0.22); }
  .btn:active { transform:scale(0.98); }
  .btn.pri { background:var(--accent); border-color:var(--accent); color:#0b0c12; }
  .btn.pri:hover { filter:brightness(1.08); }
  .code { margin-top:16px; font-family:Consolas,monospace; font-size:11.5px; color:#64748b; }
  .game-wrap { margin-top:20px; border-radius:12px; border:1px solid var(--border); background:rgba(7,8,13,0.72); padding:10px 12px; }
  .game-hdr { display:flex; justify-content:space-between; align-items:center; font-size:11.5px; color:var(--muted); margin-bottom:6px; font-weight:600; }
  .game-meta { display:flex; align-items:center; gap:8px; }
  .mute-btn { background:rgba(255,255,255,0.06); border:1px solid var(--border); color:var(--text); border-radius:6px; padding:1px 6px; font-size:11px; cursor:pointer; }
  #zk-game { width:100%; height:158px; display:block; border-radius:8px; cursor:pointer; }
  .game-hint { margin-top:6px; font-size:11px; color:#64748b; text-align:center; }
  kbd { background:rgba(255,255,255,0.08); border:1px solid var(--border); border-radius:4px; padding:1px 5px; font-size:10.5px; color:var(--text); }
"#;

fn corner_doodles_svg(kind: ErrorPageKind, accent: &str) -> String {
    let is_security = matches!(kind, ErrorPageKind::TlsBlocked | ErrorPageKind::PhishingBlocked);
    let is_lost = matches!(kind, ErrorPageKind::DnsNotFound | ErrorPageKind::HttpStatus(404));
    let top_right_prop = if is_security {
        format!(
            r##"<path d="M54 96 l14 -7 14 7 v14 c0 10 -6 17 -14 21 -8 -4 -14 -11 -14 -21 z" fill="#1e1b2e" stroke="{accent}" stroke-width="2.5"/><path d="M68 100 v11 M68 117 v2" stroke="{accent}" stroke-width="2.6" stroke-linecap="round"/>"##
        )
    } else if is_lost {
        format!(
            r##"<circle cx="66" cy="112" r="14" fill="#141826" stroke="{accent}" stroke-width="3"/><line x1="56" y1="122" x2="46" y2="132" stroke="{accent}" stroke-width="4" stroke-linecap="round"/><circle cx="62" cy="108" r="3" fill="#fff" opacity="0.45"/>"##
        )
    } else {
        format!(
            r##"<path d="M66 94 C50 112, 34 108, 12 106" fill="none" stroke="#94a3b8" stroke-width="2.5" stroke-linecap="round"/><rect x="61" y="88" width="16" height="14" rx="3" fill="#334155" stroke="#0b0c12" stroke-width="2"/><line x1="77" y1="92" x2="84" y2="92" stroke="#cbd5e1" stroke-width="2.6" stroke-linecap="round"/><line x1="77" y1="98" x2="84" y2="98" stroke="#cbd5e1" stroke-width="2.6" stroke-linecap="round"/><circle class="zk-spark" cx="89" cy="95" r="3.5" fill="{accent}"/>"##
        )
    };
    let cat_eye = if is_security { "#fb7185" } else { accent };
    let spark_html = if is_security || is_lost {
        ""
    } else {
        r##"<g class="zk-spark"><line x1="168" y1="126" x2="176" y2="118" stroke="#22d3ee" stroke-width="2" stroke-linecap="round"/><line x1="176" y1="130" x2="182" y2="128" stroke="#fbbf24" stroke-width="2" stroke-linecap="round"/><circle cx="204" cy="120" r="2.2" fill="#22d3ee"/></g>"##
    };
    let question_glyph = if is_security { "!" } else { "?" };
    format!(
        r##"<div class="zk-art" aria-hidden="true">
  <div class="zk-floor"></div>
  <svg class="zk-doodle-bl" viewBox="0 0 260 190" fill="none">
    <!-- Floating ? / ! badge -->
    <text class="zk-bob" x="48" y="64" font-family="Space Grotesk,Segoe UI,sans-serif" font-size="38" font-weight="800" fill="#fbbf24" stroke="#0b0c12" stroke-width="2.5">{question_glyph}</text>
    <!-- Cute original ZynkN cosmic buddy at desk -->
    <path d="M40 100 C36 88, 28 84, 24 80 M58 98 C60 86, 66 82, 70 78" stroke="#fbbf24" stroke-width="3" stroke-linecap="round"/>
    <circle cx="24" cy="79" r="3.2" fill="#fbbf24"/><circle cx="70" cy="77" r="3.2" fill="#fbbf24"/>
    <path d="M18 188 C16 142, 24 102, 48 100 C70 98, 76 128, 74 146 C72 162, 62 170, 62 188 Z" fill="#f97316" stroke="#0b0c12" stroke-width="3" stroke-linejoin="round"/>
    <rect x="44" y="110" width="24" height="14" rx="7" fill="#0f172a" stroke="#0b0c12" stroke-width="2"/>
    <circle class="zk-blink" cx="52" cy="117" r="2.4" fill="#38bdf8"/><circle class="zk-blink" cx="61" cy="117" r="2.4" fill="#38bdf8"/>
    <!-- Tiny sleek desk & monitor -->
    <rect x="64" y="142" width="44" height="6" rx="2" fill="#cbd5e1" stroke="#0b0c12" stroke-width="2.4"/>
    <rect x="68" y="148" width="6" height="40" fill="#94a3b8" stroke="#0b0c12" stroke-width="2"/>
    <rect x="98" y="148" width="6" height="40" fill="#94a3b8" stroke="#0b0c12" stroke-width="2"/>
    <rect x="86" y="102" width="9" height="36" rx="2" fill="#334155" stroke="#0b0c12" stroke-width="2.5"/>
    <rect x="83" y="138" width="16" height="4" rx="1" fill="#475569"/>
    <rect x="88" y="106" width="2" height="28" rx="1" fill="{accent}"/>
    <!-- Cable running from desk to mischievous void-cat -->
    <path d="M98 186 C122 186, 134 186, 148 164 C154 152, 160 138, 166 130" stroke="#0b0c12" stroke-width="4" stroke-linecap="round"/>
    <path d="M98 186 C122 186, 134 186, 148 164 C154 152, 160 138, 166 130" stroke="#475569" stroke-width="1.8" stroke-linecap="round"/>
    <path d="M210 134 C222 146, 224 184, 260 186" stroke="#0b0c12" stroke-width="4" stroke-linecap="round"/>
    <path d="M210 134 C222 146, 224 184, 260 186" stroke="#475569" stroke-width="1.8" stroke-linecap="round"/>
    <!-- Mischievous original void-cat holding the unplugged ends -->
    <path d="M170 116 L176 130 L185 124 L196 124 L204 130 L210 116 L208 144 C208 156, 200 162, 198 168 L199 186 L191 186 L190 172 L184 172 L183 186 L175 186 L176 168 C174 162, 168 156, 168 144 Z" fill="#090a0f" stroke="#262a38" stroke-width="2.2" stroke-linejoin="round"/>
    <path d="M178 142 L186 146 L179 149 Z" fill="{cat_eye}"/>
    <path d="M202 142 L194 146 L201 149 Z" fill="{cat_eye}"/>
    {spark_html}
  </svg>
  <svg class="zk-doodle-tr" viewBox="0 0 156 170" fill="none">
    <!-- Hanging star-astronaut peeking upside-down -->
    <path d="M108 0 C112 24, 118 46, 102 68 C90 84, 70 86, 62 72 C56 60, 62 42, 74 30 C84 20, 88 8, 92 0 Z" fill="#facc15" stroke="#0b0c12" stroke-width="3" stroke-linejoin="round"/>
    <path d="M98 6 C96 28, 92 48, 86 64" stroke="#eab308" stroke-width="2.4" stroke-linecap="round"/>
    <path d="M74 36 C60 44, 52 54, 48 70" stroke="#0b0c12" stroke-width="3" stroke-linecap="round"/>
    <rect x="68" y="42" width="32" height="17" rx="8.5" transform="rotate(-24 84 50)" fill="#bae6fd" stroke="#0b0c12" stroke-width="2.6"/>
    <ellipse cx="78" cy="46" rx="5" ry="2.2" transform="rotate(-24 78 46)" fill="#ffffff" opacity="0.8"/>
    <path d="M112 44 C124 58, 128 74, 120 88" stroke="#facc15" stroke-width="8" stroke-linecap="round"/>
    <path d="M112 44 C124 58, 128 74, 120 88" stroke="#0b0c12" stroke-width="2.6" stroke-linecap="round"/>
    <circle cx="102" cy="86" r="2.2" fill="#facc15"/>
    {top_right_prop}
  </svg>
</div>"##
    )
}

/// Builds a complete self-contained HTML page for offline/network/TLS/DNS/Phishing errors.
pub fn build_error_page_html(kind: ErrorPageKind, failed_url: &str, code_label: &str) -> String {
    let domain = extract_domain_raw(failed_url);
    let safe_url = safe_http_url(failed_url);
    let (badge, accent, title, body, code_str, show_game, show_search) =
        describe_error(kind, &domain, code_label);
    let svg = icon_svg(kind, accent);
    let doodles = corner_doodles_svg(kind, accent);
    let esc_title = escape_html(&title);
    let esc_body = escape_html(&body);
    let esc_url = escape_html(failed_url);
    let esc_code = escape_html(code_str);
    let retry_json = safe_js_json(safe_url.as_deref().unwrap_or(""));
    let search_url = format!(
        "https://duckduckgo.com/?q={}",
        encode_query_component(if domain.is_empty() { failed_url } else { &domain })
    );
    let search_json = safe_js_json(&search_url);

    let is_security_block = matches!(kind, ErrorPageKind::TlsBlocked | ErrorPageKind::PhishingBlocked);
    let primary_btn = if is_security_block {
        r#"<button class="btn pri" onclick="history.back()">Volver a un sitio seguro</button>"#.to_string()
    } else if safe_url.is_some() {
        r#"<button class="btn pri" onclick="zkRetry()">Reintentar</button>"#.to_string()
    } else {
        r#"<button class="btn pri" onclick="history.back()">Volver atrás</button>"#.to_string()
    };

    let secondary_btn = if is_security_block {
        String::new()
    } else {
        r#"<button class="btn" onclick="history.back()">Volver atrás</button>"#.to_string()
    };

    let search_btn = if show_search {
        r#"<button class="btn" onclick="zkSearch()">Buscar en DuckDuckGo</button>"#.to_string()
    } else {
        String::new()
    };

    let game_html = if show_game { COMET_DODGE_HTML } else { "" };
    let game_js = if show_game { COMET_DODGE_JS } else { "" };
    let auto_online_js = if matches!(kind, ErrorPageKind::Offline) && safe_url.is_some() {
        "window.addEventListener('online', () => setTimeout(zkRetry, 400));"
    } else {
        ""
    };
    let retry_js = if is_security_block {
        String::new()
    } else {
        format!(
            "const TARGET_URL = {retry_json};\nfunction zkRetry(){{ if (TARGET_URL && /^https?:\\/\\//i.test(TARGET_URL)) window.location.href = TARGET_URL; else history.back(); }}"
        )
    };

    format!(
        r#"<!doctype html>
<html lang="es" style="--accent:{accent}">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; connect-src 'none';" />
<title>{esc_title} — ZynkN</title>
<style>{ERROR_PAGE_CSS}</style>
</head>
<body>
<canvas id="zk-stars"></canvas>
{doodles}
<main class="card">
  <div class="top">
    <div class="ico">{svg}</div>
    <div>
      <span class="badge">{badge}</span>
      <h1>{esc_title}</h1>
    </div>
  </div>
  <p>{esc_body}</p>
  <div class="url" title="{esc_url}">{esc_url}</div>
  <div class="actions">{primary_btn}{secondary_btn}{search_btn}</div>
  {game_html}
  <div class="code">ZynkN · {esc_code}</div>
</main>
<script>
{retry_js}
const SEARCH_URL = {search_json};
function zkSearch(){{ if (SEARCH_URL && /^https:\/\//i.test(SEARCH_URL)) window.location.href = SEARCH_URL; }}
{auto_online_js}
(function(){{
  const c = document.getElementById('zk-stars'), x = c.getContext('2d');
  const fit = () => {{ c.width = innerWidth; c.height = innerHeight; }};
  fit(); addEventListener('resize', fit);
  const stars = Array.from({{ length: 56 }}, () => ({{ x: Math.random(), y: Math.random(), r: 0.7 + Math.random() * 1.4, a: 0.25 + Math.random() * 0.55 }}));
  for (const s of stars) {{ x.fillStyle = `rgba(226,232,240,${{s.a}})`; x.beginPath(); x.arc(s.x * c.width, s.y * c.height, s.r, 0, Math.PI * 2); x.fill(); }}
}})();
{game_js}
</script>
</body>
</html>"#
    )
}

/// Builds the standalone playable `zynkn://juego` page featuring Comet Dodge v2.
pub fn build_game_page_html() -> String {
    format!(
        r##"<!doctype html>
<html lang="es" style="--accent:#22d3ee">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; connect-src 'none';" />
<title>Comet Dodge v2 — ZynkN</title>
<style>{ERROR_PAGE_CSS}</style>
</head>
<body>
<canvas id="zk-stars"></canvas>
<main class="card">
  <div class="top">
    <div class="ico"><svg viewBox="0 0 24 24" width="32" height="32" fill="none" stroke="#22d3ee" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 15 9 22 12 15 15 12 22 9 15 2 12 9 9 12 2"/></svg></div>
    <div>
      <span class="badge">ZYNKN ARCADE</span>
      <h1>Comet Dodge v2</h1>
    </div>
  </div>
  <p>Esquiva asteroides cósmicos, recoge estrellas doradas (+25) y consigue el escudo cian. 100 % offline, récord local y sonido retro sintetizado.</p>
  {COMET_DODGE_HTML}
  <div class="code">ZynkN · zynkn://juego</div>
</main>
<script>
(function(){{
  const c = document.getElementById('zk-stars'), x = c.getContext('2d');
  const fit = () => {{ c.width = innerWidth; c.height = innerHeight; }};
  fit(); addEventListener('resize', fit);
  const stars = Array.from({{ length: 64 }}, () => ({{ x: Math.random(), y: Math.random(), r: 0.7 + Math.random() * 1.4, a: 0.25 + Math.random() * 0.55 }}));
  for (const s of stars) {{ x.fillStyle = `rgba(226,232,240,${{s.a}})`; x.beginPath(); x.arc(s.x * c.width, s.y * c.height, s.r, 0, Math.PI * 2); x.fill(); }}
}})();
{COMET_DODGE_JS}
</script>
</body>
</html>"##
    )
}

/// Builds a JS snippet that renders a non-destructive full-screen ZynkN overlay for HTTP 404/403/5xx
/// responses — only auto-covering bare server error pages (short body), and always offering a
/// "Ver original" button so custom site error pages (GitHub, Vercel, SPAs) stay intact.
pub fn build_http_error_overlay_js(status: u16, url: &str) -> String {
    let domain = extract_domain_raw(url);
    let code_label = match status {
        400 => "HTTP_400_BAD_REQUEST",
        401 => "HTTP_401_UNAUTHORIZED",
        403 => "HTTP_403_FORBIDDEN",
        404 => "HTTP_404_NOT_FOUND",
        429 => "HTTP_429_TOO_MANY_REQUESTS",
        500 => "HTTP_500_INTERNAL_SERVER_ERROR",
        502 => "HTTP_502_BAD_GATEWAY",
        503 => "HTTP_503_SERVICE_UNAVAILABLE",
        504 => "HTTP_504_GATEWAY_TIMEOUT",
        _ => "HTTP_ERROR",
    };
    let (badge, accent, title, body, code_str, _, show_search) =
        describe_error(ErrorPageKind::HttpStatus(status), &domain, code_label);
    let search_url = format!(
        "https://duckduckgo.com/?q={}",
        encode_query_component(if domain.is_empty() { url } else { &domain })
    );
    let is_bare_only = status == 404 || status == 403 || status == 401;
    let payload = serde_json::json!({
        "status": status,
        "badge": badge,
        "accent": accent,
        "title": title,
        "body": body,
        "code": code_str,
        "url": url,
        "searchUrl": search_url,
        "showSearch": show_search,
        "bareOnly": is_bare_only,
    });
    let json_lit = payload.to_string().replace("</", "<\\/");
    format!(
        r#"(function(){{
  try {{
    if (document.getElementById('__zk_http_err')) return;
    const d = {json_lit};
    const bodyText = (document.body && document.body.innerText || '').trim();
    if (d.bareOnly && bodyText.length > 260) return;
    const host = document.createElement('div');
    host.id = '__zk_http_err';
    host.style.cssText = 'position:fixed;inset:0;z-index:2147483647;';
    const sh = host.attachShadow({{ mode: 'closed' }});
    sh.innerHTML = `<style>
      .bg{{position:fixed;inset:0;background:radial-gradient(circle at 20% 10%,${{d.accent}}24,transparent 48%),#0d0e14;display:grid;place-items:center;font-family:Inter,'Segoe UI',system-ui,sans-serif;color:#f3f5fa;}}
      .card{{width:min(540px,calc(100vw - 32px));background:#141620;border:1px solid rgba(255,255,255,0.12);border-radius:18px;padding:30px;box-shadow:0 28px 80px rgba(0,0,0,0.6);}}
      .badge{{display:inline-block;font-size:11px;font-weight:700;letter-spacing:.08em;color:${{d.accent}};background:${{d.accent}}22;border:1px solid ${{d.accent}}55;padding:3px 9px;border-radius:999px;margin-bottom:10px;}}
      h1{{margin:0;font-size:22px;font-weight:700;letter-spacing:-.02em;}}
      p{{margin:10px 0 0;font-size:14px;line-height:1.58;color:#9aa3b5;}}
      .u{{margin-top:12px;padding:8px 11px;border-radius:9px;background:rgba(255,255,255,.04);border:1px solid rgba(255,255,255,.08);font:12px Consolas,monospace;color:#cbd5e1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;}}
      .acts{{display:flex;flex-wrap:wrap;gap:9px;margin-top:20px;}}
      button{{height:36px;padding:0 14px;border-radius:9px;border:1px solid rgba(255,255,255,.14);background:rgba(255,255,255,.06);color:#f3f5fa;font-weight:600;font-size:13px;cursor:pointer;}}
      button:hover{{background:rgba(255,255,255,.12);}}
      .pri{{background:${{d.accent}};border-color:${{d.accent}};color:#0b0c12;}}
      .code{{margin-top:16px;font:11px Consolas,monospace;color:#64748b;}}
    </style><div class="bg"><div class="card"><span class="badge"></span><h1></h1><p></p><div class="u"></div><div class="acts"></div><div class="code"></div></div></div>`;
    sh.querySelector('.badge').textContent = d.badge;
    sh.querySelector('h1').textContent = d.title;
    sh.querySelector('p').textContent = d.body;
    const u = sh.querySelector('.u'); u.textContent = d.url; u.title = d.url;
    sh.querySelector('.code').textContent = 'ZynkN · ' + d.code;
    const acts = sh.querySelector('.acts');
    const b1 = document.createElement('button'); b1.className='pri'; b1.textContent='Reintentar'; b1.onclick=()=>location.reload(); acts.appendChild(b1);
    const b2 = document.createElement('button'); b2.textContent='Volver atrás'; b2.onclick=()=>history.back(); acts.appendChild(b2);
    if (d.showSearch) {{ const b3 = document.createElement('button'); b3.textContent='Buscar en DuckDuckGo'; b3.onclick=()=>location.href=d.searchUrl; acts.appendChild(b3); }}
    const b4 = document.createElement('button'); b4.textContent='Ver original'; b4.onclick=()=>host.remove(); acts.appendChild(b4);
    (document.body || document.documentElement).appendChild(host);
  }} catch (_) {{}}
}})();"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_xss_in_error_pages() {
        let html = build_error_page_html(
            ErrorPageKind::DnsNotFound,
            "https://evil.example/<script>alert(1)</script>",
            "ERR_NAME_NOT_RESOLVED",
        );
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("ERR_NAME_NOT_RESOLVED"));
    }

    #[test]
    fn offline_page_includes_game_v2_and_online_retry() {
        let html = build_error_page_html(
            ErrorPageKind::Offline,
            "https://www.youtube.com/",
            "ERR_INTERNET_DISCONNECTED",
        );
        assert!(html.contains("Comet Dodge v2"));
        assert!(html.contains("addEventListener('online'"));
        assert!(html.contains("zkRetry"));
        assert!(html.contains("zk-mute"));
        assert!(html.contains("zk-doodle-bl"));
        assert!(html.contains("zk-doodle-tr"));
    }

    #[test]
    fn tls_and_phishing_have_no_bypass_button() {
        for kind in [ErrorPageKind::TlsBlocked, ErrorPageKind::PhishingBlocked] {
            let html = build_error_page_html(kind, "https://paypa1.com/", "suplantación");
            assert!(html.contains("Volver a un sitio seguro"));
            assert!(!html.contains("zkRetry()"));
        }
    }

    #[test]
    fn game_page_and_http_overlay_work() {
        let game = build_game_page_html();
        assert!(game.contains("zynkn://juego"));
        assert!(game.contains("Comet Dodge v2"));
        let js404 = build_http_error_overlay_js(404, "https://example.com/missing");
        assert!(js404.contains("\"bareOnly\":true"));
        let js502 = build_http_error_overlay_js(502, "https://example.com/down");
        assert!(js502.contains("\"bareOnly\":false"));
    }
}
