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
  .zk-floor { position:absolute; left:0; right:0; bottom:18px; height:2px; background:linear-gradient(90deg, transparent, rgba(148,163,184,0.22) 18%, rgba(148,163,184,0.22) 82%, transparent); }
  .zk-doodle-bl { position:absolute; left:24px; bottom:18px; width:276px; height:198px; }
  .zk-doodle-tr { position:absolute; right:26px; top:8px; width:188px; height:164px; transform-origin:50% 0%; animation:zk-sway 5.4s ease-in-out infinite; }
  .zk-bob { animation:zk-bob 3.1s ease-in-out infinite; transform-origin:center; }
  .zk-bob-slow { animation:zk-bob 4.2s ease-in-out infinite; transform-origin:center; }
  .zk-blink { animation:zk-blink 4.2s ease-in-out infinite; }
  .zk-spark { animation:zk-spark 1.5s ease-in-out infinite alternate; transform-origin:center; }
  .zk-steam { animation:zk-steam 3.2s ease-out infinite; }
  .zk-steam-2 { animation:zk-steam 3.2s ease-out 1.1s infinite; }
  .zk-steam-3 { animation:zk-steam 3.2s ease-out 2.1s infinite; }
  @keyframes zk-sway { 0%,100% { transform:rotate(-2.4deg); } 50% { transform:rotate(2.4deg); } }
  @keyframes zk-bob { 0%,100% { transform:translateY(0); } 50% { transform:translateY(-7px); } }
  @keyframes zk-blink { 0%,46%,52%,100% { opacity:1; } 49% { opacity:0.15; } }
  @keyframes zk-spark { 0% { opacity:0.35; transform:scale(0.92); } 100% { opacity:1; transform:scale(1.08); } }
  @keyframes zk-steam { 0% { opacity:0.0; transform:translateY(4px) scale(0.75); } 30% { opacity:0.55; } 100% { opacity:0; transform:translateY(-22px) scale(1.25); } }
  @media (prefers-reduced-motion: reduce) { .zk-doodle-tr, .zk-bob, .zk-bob-slow, .zk-blink, .zk-spark, .zk-steam, .zk-steam-2, .zk-steam-3 { animation:none; } }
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
    let (bl_inner, tr_inner) = match kind {
        ErrorPageKind::TlsBlocked | ErrorPageKind::PhishingBlocked => (
            // Original ZynkN Sentinel Prism Drone deflecting a phishing hook
            format!(
                r##"<!-- Subtle cosmic floor ridge -->
    <path d="M0 198 C34 176, 86 172, 138 182 C178 190, 214 184, 246 198 Z" fill="#131624" stroke="#23283d" stroke-width="2"/>
    <ellipse cx="86" cy="180" rx="28" ry="5" fill="{accent}" opacity="0.16"/>
    <!-- Sentinel drone -->
    <g class="zk-bob">
      <ellipse cx="86" cy="158" rx="14" ry="4" fill="{accent}" opacity="0.32"/>
      <path d="M62 104 L86 90 L110 104 L110 132 L86 146 L62 132 Z" fill="#1a1f32" stroke="{accent}" stroke-width="2.4" stroke-linejoin="round"/>
      <path d="M69 108 L86 98 L103 108 L103 128 L86 138 L69 128 Z" fill="#111524"/>
      <rect x="70" y="113" width="32" height="11" rx="5.5" fill="#090c14" stroke="{accent}" stroke-width="1.6"/>
      <circle class="zk-blink" cx="79" cy="118.5" r="2.3" fill="{accent}"/>
      <circle class="zk-blink" cx="93" cy="118.5" r="2.3" fill="{accent}"/>
      <path d="M86 90 L86 78" stroke="#64748b" stroke-width="2.2" stroke-linecap="round"/>
      <circle class="zk-spark" cx="86" cy="75" r="3.4" fill="{accent}"/>
      <!-- Small side fins -->
      <path d="M62 110 L50 116 L54 128 L62 126" fill="#232942" stroke="#394263" stroke-width="1.8" stroke-linejoin="round"/>
      <path d="M110 110 L122 116 L118 128 L110 126" fill="#232942" stroke="#394263" stroke-width="1.8" stroke-linejoin="round"/>
    </g>
    <!-- Curved hex barrier arc -->
    <path d="M138 66 C168 92, 168 144, 138 172" fill="none" stroke="{accent}" stroke-width="3" stroke-linecap="round" opacity="0.72"/>
    <path d="M148 76 C172 100, 172 138, 148 162" fill="none" stroke="{accent}" stroke-width="1.2" stroke-dasharray="6 5" opacity="0.45"/>
    <!-- Deflected hook arrow bouncing off -->
    <g class="zk-bob-slow">
      <path d="M196 108 L174 118 L184 126" fill="none" stroke="#94a3b8" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>
      <path d="M196 108 C210 100, 224 106, 222 118 C220 128, 208 130, 204 122" fill="none" stroke="#fb7185" stroke-width="2.6" stroke-linecap="round"/>
      <circle class="zk-spark" cx="164" cy="116" r="3" fill="#fbbf24"/>
      <line x1="166" y1="104" x2="173" y2="99" stroke="#fbbf24" stroke-width="2" stroke-linecap="round"/>
      <line x1="166" y1="130" x2="174" y2="136" stroke="{accent}" stroke-width="2" stroke-linecap="round"/>
    </g>"##
            ),
            // Minimal shield constellation
            format!(
                r##"<path d="M98 22 L134 38 L128 84 L98 106 L68 84 L62 38 Z" fill="#131624" fill-opacity="0.75" stroke="{accent}" stroke-width="2" stroke-linejoin="round"/>
    <path d="M98 44 L98 68" stroke="{accent}" stroke-width="3.4" stroke-linecap="round"/>
    <circle cx="98" cy="80" r="2.8" fill="{accent}"/>
    <circle class="zk-spark" cx="62" cy="38" r="2.8" fill="#e2e8f0"/>
    <circle cx="134" cy="38" r="2.5" fill="#e2e8f0"/>
    <circle class="zk-spark" cx="98" cy="22" r="3" fill="{accent}"/>
    <circle cx="98" cy="106" r="2.5" fill="#e2e8f0"/>
    <path d="M36 52 L62 38 M134 38 L162 28 M128 84 L158 98" stroke="{accent}" stroke-width="1.1" stroke-dasharray="3 4" opacity="0.5"/>
    <circle cx="36" cy="52" r="2" fill="#94a3b8"/>
    <circle cx="162" cy="28" r="2" fill="#94a3b8"/>
    <circle cx="158" cy="98" r="2" fill="#94a3b8"/>"##
            ),
        ),
        ErrorPageKind::Offline => (
            // Original ZynkN cozy sleeping observatory & Z-Orb drone
            format!(
                r##"<!-- Floating miniature cratered mound -->
    <path d="M8 198 C30 156, 86 144, 152 152 C202 158, 240 174, 260 198 Z" fill="#141826" stroke="#252c42" stroke-width="2"/>
    <ellipse cx="184" cy="176" rx="18" ry="5" fill="#0d101b"/>
    <ellipse cx="54" cy="178" rx="11" ry="3.2" fill="#0d101b"/>
    <!-- Cozy observatory dome -->
    <path d="M68 152 C68 118, 92 98, 122 98 C152 98, 174 118, 174 152 Z" fill="#1f2538" stroke="#334155" stroke-width="2.2"/>
    <rect x="64" y="148" width="114" height="10" rx="5" fill="#2a324a" stroke="#3d4766" stroke-width="1.8"/>
    <circle cx="104" cy="128" r="10" fill="#0c111d" stroke="{accent}" stroke-width="2"/>
    <circle cx="101" cy="125" r="2.6" fill="#bae6fd" opacity="0.65"/>
    <!-- Folded antenna dish -->
    <path d="M150 110 L166 94" stroke="#64748b" stroke-width="3" stroke-linecap="round"/>
    <path d="M158 84 C170 84, 178 92, 178 104" fill="none" stroke="#94a3b8" stroke-width="2.6" stroke-linecap="round"/>
    <circle cx="172" cy="90" r="2.5" fill="#f59e0b" opacity="0.7"/>
    <!-- Cute sleeping ZynkN mini-orb perched on top -->
    <g class="zk-bob-slow">
      <rect x="94" y="70" width="44" height="30" rx="15" fill="#252d44" stroke="{accent}" stroke-width="2"/>
      <rect x="101" y="76" width="30" height="14" rx="7" fill="#0b0f1a"/>
      <path d="M107 83 C109 86, 113 86, 115 83" stroke="{accent}" stroke-width="1.8" stroke-linecap="round" fill="none"/>
      <path d="M119 83 C121 86, 125 86, 127 83" stroke="{accent}" stroke-width="1.8" stroke-linecap="round" fill="none"/>
      <line x1="116" y1="70" x2="116" y2="62" stroke="#64748b" stroke-width="2" stroke-linecap="round"/>
      <circle cx="116" cy="60" r="2.6" fill="{accent}" opacity="0.75"/>
    </g>
    <!-- Gentle floating zZz -->
    <text class="zk-steam" x="140" y="64" font-family="Inter,Segoe UI,sans-serif" font-size="14" font-weight="700" fill="{accent}">z</text>
    <text class="zk-steam-2" x="152" y="50" font-family="Inter,Segoe UI,sans-serif" font-size="17" font-weight="700" fill="#94a3b8">Z</text>
    <text class="zk-steam-3" x="166" y="36" font-family="Inter,Segoe UI,sans-serif" font-size="12" font-weight="700" fill="{accent}" opacity="0.8">z</text>"##
            ),
            // Crescent moon with hanging origami stars
            format!(
                r##"<path d="M104 16 C82 22, 68 42, 72 64 C76 86, 98 100, 120 96 C106 94, 94 82, 92 66 C89 48, 96 28, 104 16 Z" fill="#fef3c7" stroke="#f59e0b" stroke-width="1.8" stroke-linejoin="round" opacity="0.92"/>
    <path d="M62 84 C62 76, 70 72, 77 74 C80 66, 90 62, 98 66 C106 60, 120 62, 126 70 C134 70, 140 76, 140 84 Z" fill="#1e2438" stroke="#334155" stroke-width="1.8" stroke-linejoin="round"/>
    <line x1="126" y1="84" x2="126" y2="112" stroke="#64748b" stroke-width="1.3"/>
    <path class="zk-spark" d="M126 112 L129 119 L136 121 L129 124 L126 131 L123 124 L116 121 L123 119 Z" fill="{accent}"/>
    <line x1="84" y1="84" x2="84" y2="104" stroke="#64748b" stroke-width="1.2"/>
    <path d="M84 104 L86 109 L91 111 L86 113 L84 118 L82 113 L77 111 L82 109 Z" fill="#fbbf24"/>"##
            ),
        ),
        ErrorPageKind::DnsNotFound | ErrorPageKind::HttpStatus(400..=499) => {
            let label = match kind {
                ErrorPageKind::HttpStatus(code) => format!("{code}"),
                _ => "DNS".to_string(),
            };
            let visor_glyph = match kind {
                ErrorPageKind::HttpStatus(401 | 403) => "lock",
                ErrorPageKind::HttpStatus(429) => "wait",
                _ => "lost",
            };
            let visor_inner = match visor_glyph {
                "lock" => format!(
                    r##"<rect x="92" y="109" width="12" height="9" rx="2" fill="{accent}"/><path d="M94.5 109 v-3 a3.5 3.5 0 0 1 7 0 v3" fill="none" stroke="{accent}" stroke-width="1.8"/>"##
                ),
                "wait" => format!(
                    r##"<path d="M93 105 h10 l-5 6 l5 6 h-10 l5 -6 z" fill="none" stroke="{accent}" stroke-width="1.7" stroke-linejoin="round"/>"##
                ),
                _ => format!(
                    r##"<circle class="zk-blink" cx="90" cy="111" r="2.7" fill="{accent}"/><circle class="zk-blink" cx="106" cy="111" r="2.7" fill="{accent}"/><path d="M95 117 Q98 114.5 101 117" stroke="{accent}" stroke-width="1.5" stroke-linecap="round" fill="none"/>"##
                ),
            };
            (
                // Original ZynkN Cosmic Probe Bot gazing at a drifting paper-plane comet & ringed planet
                format!(
                    r##"<!-- Distant ringed planet -->
    <circle cx="212" cy="54" r="18" fill="#1d2238" stroke="#313959" stroke-width="1.8"/>
    <ellipse cx="212" cy="54" rx="30" ry="7" transform="rotate(-14 212 54)" fill="none" stroke="{accent}" stroke-width="2" opacity="0.62"/>
    <path d="M188 58 C200 66, 224 62, 236 52" fill="none" stroke="{accent}" stroke-width="2" opacity="0.8"/>
    <!-- Curved dotted trajectory & paper-plane comet -->
    <path d="M142 96 C158 76, 178 96, 198 122 C214 142, 236 132, 250 112" fill="none" stroke="#64748b" stroke-width="1.8" stroke-dasharray="4 5" stroke-linecap="round"/>
    <g class="zk-bob-slow">
      <path d="M244 102 L262 94 L254 114 L251 106 Z" fill="#e2e8f0" stroke="{accent}" stroke-width="1.4" stroke-linejoin="round"/>
      <path d="M244 102 L251 106 L262 94" fill="#94a3b8"/>
    </g>
    <!-- Soft curved moon ridge -->
    <path d="M0 198 C28 164, 78 158, 134 170 C172 178, 212 182, 246 198 Z" fill="#141826" stroke="#262d45" stroke-width="2"/>
    <ellipse cx="98" cy="176" rx="30" ry="6" fill="{accent}" opacity="0.16"/>
    <!-- Original ZynkN Explorer Probe Bot -->
    <g class="zk-bob">
      <!-- Thruster glow -->
      <ellipse cx="98" cy="158" rx="14" ry="5" fill="{accent}" opacity="0.34"/>
      <path d="M90 144 L98 158 L106 144 Z" fill="{accent}" opacity="0.65"/>
      <!-- Little side antenna ears -->
      <line x1="78" y1="86" x2="72" y2="74" stroke="#64748b" stroke-width="2.4" stroke-linecap="round"/>
      <circle class="zk-spark" cx="71" cy="72" r="3.4" fill="#22d3ee"/>
      <line x1="118" y1="86" x2="124" y2="76" stroke="#64748b" stroke-width="2.4" stroke-linecap="round"/>
      <circle cx="125" cy="74" r="2.8" fill="#fbbf24"/>
      <!-- Sleek rounded capsule shell -->
      <rect x="68" y="86" width="60" height="54" rx="22" fill="#1e2438" stroke="{accent}" stroke-width="2.4"/>
      <path d="M78 92 C88 89, 108 89, 118 92" stroke="#ffffff" stroke-width="1.6" stroke-linecap="round" opacity="0.22"/>
      <!-- Visor screen -->
      <rect x="76" y="99" width="44" height="23" rx="11" fill="#090d16" stroke="#2c3550" stroke-width="1.8"/>
      {visor_inner}
      <!-- Floating glowing lantern/lens arm -->
      <path d="M128 120 C138 122, 144 118, 146 112" fill="none" stroke="#64748b" stroke-width="2.6" stroke-linecap="round"/>
      <circle cx="149" cy="108" r="10" fill="#111827" stroke="#22d3ee" stroke-width="2.4"/>
      <circle cx="146" cy="105" r="2.8" fill="#e0f2fe" opacity="0.8"/>
    </g>
    <!-- Little floating stars -->
    <circle class="zk-spark" cx="38" cy="106" r="2.2" fill="#e2e8f0"/>
    <circle cx="50" cy="64" r="1.8" fill="#fbbf24"/>
    <circle class="zk-spark" cx="158" cy="48" r="2" fill="#22d3ee"/>"##
                ),
                // Tilted floating orbital waypoint buoy with status code
                format!(
                    r##"<circle cx="102" cy="74" r="46" fill="{accent}" opacity="0.07"/>
    <circle cx="102" cy="74" r="34" fill="none" stroke="{accent}" stroke-width="1.3" stroke-dasharray="6 5" opacity="0.45"/>
    <g transform="rotate(-8 102 74)">
      <line x1="102" y1="16" x2="102" y2="42" stroke="#64748b" stroke-width="2.2" stroke-linecap="round"/>
      <circle class="zk-spark" cx="102" cy="15" r="4.2" fill="{accent}"/>
      <rect x="64" y="42" width="76" height="44" rx="12" fill="#161b2c" stroke="{accent}" stroke-width="2.2"/>
      <text x="102" y="70" text-anchor="middle" font-family="JetBrains Mono,Consolas,monospace" font-size="19" font-weight="800" fill="{accent}" letter-spacing="1">{label}</text>
      <path d="M90 86 L102 104 L114 86 Z" fill="#1f253b" stroke="#394366" stroke-width="1.8" stroke-linejoin="round"/>
      <circle cx="102" cy="109" r="3" fill="#22d3ee" opacity="0.75"/>
    </g>
    <circle class="zk-spark" cx="44" cy="46" r="2.2" fill="#fbbf24"/>
    <circle cx="158" cy="96" r="2.4" fill="#94a3b8"/>"##
                ),
            )
        }
        _ => {
            // Original ZynkN 5xx / network relay tower with steam puffs & hovering wrench drone
            let status_tag = match kind {
                ErrorPageKind::HttpStatus(code) => format!("{code}"),
                ErrorPageKind::Timeout => "TIME".to_string(),
                ErrorPageKind::RedirectLoop => "LOOP".to_string(),
                _ => "5XX".to_string(),
            };
            (
                format!(
                    r##"<!-- Cosmic platform mound -->
    <path d="M6 198 C34 166, 98 158, 174 166 C220 170, 250 182, 268 198 Z" fill="#141826" stroke="#262d45" stroke-width="2"/>
    <rect x="52" y="160" width="96" height="10" rx="5" fill="#232a40" stroke="#394366" stroke-width="1.8"/>
    <!-- Puffing comic steam clouds from overloaded server vent -->
    <circle class="zk-steam" cx="100" cy="68" r="10" fill="#cbd5e1" opacity="0.32"/>
    <circle class="zk-steam-2" cx="114" cy="56" r="13" fill="#94a3b8" opacity="0.28"/>
    <circle class="zk-steam-3" cx="94" cy="46" r="8" fill="#e2e8f0" opacity="0.24"/>
    <!-- Slightly tilted miniature relay server tower -->
    <g transform="rotate(-4 100 158)">
      <!-- Crooked antenna mast -->
      <path d="M100 76 L108 52" stroke="#64748b" stroke-width="3" stroke-linecap="round"/>
      <circle class="zk-spark" cx="109" cy="49" r="4.2" fill="{accent}"/>
      <!-- Top server unit -->
      <rect x="64" y="76" width="72" height="38" rx="9" fill="#1c2236" stroke="#394366" stroke-width="2.2"/>
      <line x1="75" y1="90" x2="105" y2="90" stroke="#0d111d" stroke-width="4" stroke-linecap="round"/>
      <line x1="75" y1="100" x2="105" y2="100" stroke="#0d111d" stroke-width="4" stroke-linecap="round"/>
      <circle class="zk-spark" cx="118" cy="90" r="3.2" fill="{accent}"/>
      <circle cx="126" cy="90" r="2.6" fill="#334155"/>
      <circle cx="118" cy="100" r="2.6" fill="#fbbf24"/>
      <circle class="zk-blink" cx="126" cy="100" r="2.6" fill="#22d3ee"/>
      <!-- Bottom server unit -->
      <rect x="60" y="118" width="80" height="42" rx="9" fill="#191f32" stroke="#394366" stroke-width="2.2"/>
      <line x1="72" y1="132" x2="108" y2="132" stroke="#0d111d" stroke-width="4" stroke-linecap="round"/>
      <line x1="72" y1="143" x2="108" y2="143" stroke="#0d111d" stroke-width="4" stroke-linecap="round"/>
      <circle class="zk-blink" cx="124" cy="132" r="3.2" fill="#f59e0b"/>
      <circle cx="124" cy="143" r="3.2" fill="{accent}" opacity="0.7"/>
      <!-- Small dangling spark cable -->
      <path d="M140 132 C152 132, 154 146, 162 148" fill="none" stroke="#64748b" stroke-width="2.4" stroke-linecap="round"/>
      <line class="zk-spark" x1="164" y1="142" x2="170" y2="138" stroke="#fbbf24" stroke-width="2" stroke-linecap="round"/>
      <line class="zk-spark" x1="166" y1="150" x2="173" y2="152" stroke="{accent}" stroke-width="2" stroke-linecap="round"/>
    </g>
    <!-- Cute hovering ZynkN mini repair drone holding a wrench -->
    <g class="zk-bob">
      <ellipse cx="196" cy="138" rx="12" ry="4" fill="#22d3ee" opacity="0.32"/>
      <rect x="174" y="96" width="44" height="32" rx="13" fill="#1f273d" stroke="#22d3ee" stroke-width="2.2"/>
      <rect x="181" y="103" width="30" height="14" rx="7" fill="#090d16"/>
      <circle class="zk-blink" cx="190" cy="110" r="2.4" fill="#22d3ee"/>
      <circle class="zk-blink" cx="202" cy="110" r="2.4" fill="#22d3ee"/>
      <!-- Little angled wrench held toward tower -->
      <g transform="rotate(-24 166 116)">
        <rect x="150" y="114" width="24" height="5" rx="2.5" fill="#cbd5e1" stroke="#0f172a" stroke-width="1.2"/>
        <circle cx="148" cy="116.5" r="6" fill="#cbd5e1" stroke="#0f172a" stroke-width="1.2"/>
        <rect x="142" y="114" width="6" height="5" fill="#0d0e14"/>
      </g>
      <path d="M196 96 L196 86" stroke="#64748b" stroke-width="2" stroke-linecap="round"/>
      <circle cx="196" cy="84" r="3" fill="#fbbf24"/>
    </g>"##
                ),
                // Broken satellite relay sending dashed fading waves + status tag
                format!(
                    r##"<circle cx="104" cy="64" r="44" fill="{accent}" opacity="0.06"/>
    <!-- Broken concentric radio waves -->
    <path d="M74 92 C60 80, 60 56, 74 44" fill="none" stroke="{accent}" stroke-width="2.2" stroke-dasharray="5 5" stroke-linecap="round" opacity="0.78"/>
    <path d="M60 104 C40 84, 40 50, 60 32" fill="none" stroke="{accent}" stroke-width="1.6" stroke-dasharray="4 7" stroke-linecap="round" opacity="0.45"/>
    <!-- Tilted satellite dish -->
    <g transform="rotate(14 114 68)">
      <path d="M98 44 C122 44, 134 62, 130 84 L96 76 Z" fill="#1d2438" stroke="#94a3b8" stroke-width="2.2" stroke-linejoin="round"/>
      <line x1="112" y1="62" x2="90" y2="54" stroke="#cbd5e1" stroke-width="2.2" stroke-linecap="round"/>
      <circle class="zk-spark" cx="88" cy="53" r="3.4" fill="{accent}"/>
      <rect x="122" y="64" width="22" height="12" rx="3" fill="#29324a" stroke="#475569" stroke-width="1.6"/>
      <line x1="144" y1="70" x2="156" y2="70" stroke="#64748b" stroke-width="2" stroke-linecap="round"/>
    </g>
    <!-- Small floating status pill -->
    <rect x="76" y="108" width="60" height="24" rx="12" fill="#161b2c" stroke="{accent}" stroke-width="1.8"/>
    <text x="106" y="124" text-anchor="middle" font-family="JetBrains Mono,Consolas,monospace" font-size="11.5" font-weight="800" fill="{accent}" letter-spacing="0.8">{status_tag}</text>"##
                ),
            )
        }
    };

    format!(
        r##"<div class="zk-art" aria-hidden="true">
  <div class="zk-floor"></div>
  <svg class="zk-doodle-bl" viewBox="0 0 276 198" fill="none">{bl_inner}</svg>
  <svg class="zk-doodle-tr" viewBox="0 0 188 164" fill="none">{tr_inner}</svg>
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
    let doodles_html = corner_doodles_svg(ErrorPageKind::HttpStatus(status), accent);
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
        "doodles": doodles_html,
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
      .bg{{position:fixed;inset:0;background:radial-gradient(circle at 20% 10%,${{d.accent}}24,transparent 48%),#0d0e14;display:grid;place-items:center;font-family:Inter,'Segoe UI',system-ui,sans-serif;color:#f3f5fa;overflow:hidden;}}
      .zk-art{{position:fixed;inset:0;pointer-events:none;z-index:0;overflow:hidden;}}
      .zk-floor{{position:absolute;left:0;right:0;bottom:18px;height:2px;background:linear-gradient(90deg,transparent,rgba(148,163,184,0.22) 18%,rgba(148,163,184,0.22) 82%,transparent);}}
      .zk-doodle-bl{{position:absolute;left:24px;bottom:18px;width:276px;height:198px;}}
      .zk-doodle-tr{{position:absolute;right:26px;top:8px;width:188px;height:164px;transform-origin:50% 0%;animation:zk-sway 5.4s ease-in-out infinite;}}
      .zk-bob{{animation:zk-bob 3.1s ease-in-out infinite;transform-origin:center;}}
      .zk-bob-slow{{animation:zk-bob 4.2s ease-in-out infinite;transform-origin:center;}}
      .zk-blink{{animation:zk-blink 4.2s ease-in-out infinite;}}
      .zk-spark{{animation:zk-spark 1.5s ease-in-out infinite alternate;transform-origin:center;}}
      .zk-steam{{animation:zk-steam 3.2s ease-out infinite;}}
      .zk-steam-2{{animation:zk-steam 3.2s ease-out 1.1s infinite;}}
      .zk-steam-3{{animation:zk-steam 3.2s ease-out 2.1s infinite;}}
      @keyframes zk-sway{{0%,100%{{transform:rotate(-2.4deg);}}50%{{transform:rotate(2.4deg);}}}}
      @keyframes zk-bob{{0%,100%{{transform:translateY(0);}}50%{{transform:translateY(-7px);}}}}
      @keyframes zk-blink{{0%,46%,52%,100%{{opacity:1;}}49%{{opacity:0.15;}}}}
      @keyframes zk-spark{{0%{{opacity:0.35;transform:scale(0.92);}}100%{{opacity:1;transform:scale(1.08);}}}}
      @keyframes zk-steam{{0%{{opacity:0;transform:translateY(4px) scale(0.75);}}30%{{opacity:0.55;}}100%{{opacity:0;transform:translateY(-22px) scale(1.25);}}}}
      @media (max-width:900px){{.zk-art{{opacity:0.35;}}.zk-doodle-bl{{transform:scale(0.75);transform-origin:left bottom;left:8px;}}.zk-doodle-tr{{transform:scale(0.75);transform-origin:right top;right:8px;}}}}
      @media (max-width:680px){{.zk-art{{display:none;}}}}
      .card{{position:relative;z-index:1;width:min(540px,calc(100vw - 32px));background:rgba(20,22,32,0.92);border:1px solid rgba(255,255,255,0.12);border-radius:18px;padding:30px;box-shadow:0 28px 80px rgba(0,0,0,0.6);backdrop-filter:blur(16px);}}
      .badge{{display:inline-block;font-size:11px;font-weight:700;letter-spacing:.08em;color:${{d.accent}};background:${{d.accent}}22;border:1px solid ${{d.accent}}55;padding:3px 9px;border-radius:999px;margin-bottom:10px;}}
      h1{{margin:0;font-size:22px;font-weight:700;letter-spacing:-.02em;}}
      p{{margin:10px 0 0;font-size:14px;line-height:1.58;color:#9aa3b5;}}
      .u{{margin-top:12px;padding:8px 11px;border-radius:9px;background:rgba(255,255,255,.04);border:1px solid rgba(255,255,255,.08);font:12px Consolas,monospace;color:#cbd5e1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;}}
      .acts{{display:flex;flex-wrap:wrap;gap:9px;margin-top:20px;}}
      button{{height:36px;padding:0 14px;border-radius:9px;border:1px solid rgba(255,255,255,.14);background:rgba(255,255,255,.06);color:#f3f5fa;font-weight:600;font-size:13px;cursor:pointer;}}
      button:hover{{background:rgba(255,255,255,.12);}}
      .pri{{background:${{d.accent}};border-color:${{d.accent}};color:#0b0c12;}}
      .code{{margin-top:16px;font:11px Consolas,monospace;color:#64748b;}}
    </style><div class="bg"><div class="art-slot"></div><div class="card"><span class="badge"></span><h1></h1><p></p><div class="u"></div><div class="acts"></div><div class="code"></div></div></div>`;
    sh.querySelector('.art-slot').innerHTML = d.doodles;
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
        assert!(js404.contains("zk-doodle-bl"));
        assert!(js404.contains(">404<"));
        let js502 = build_http_error_overlay_js(502, "https://example.com/down");
        assert!(js502.contains("\"bareOnly\":false"));
        assert!(js502.contains("zk-doodle-bl"));
        assert!(js502.contains(">502<"));
    }

    #[test]
    fn error_pages_use_original_zynkn_scenes() {
        let h404 = build_error_page_html(
            ErrorPageKind::HttpStatus(404),
            "https://example.com/missing",
            "HTTP_404_NOT_FOUND",
        );
        let h502 = build_error_page_html(
            ErrorPageKind::HttpStatus(502),
            "https://example.com/down",
            "HTTP_502_BAD_GATEWAY",
        );
        let h_off = build_error_page_html(
            ErrorPageKind::Offline,
            "https://example.com/",
            "ERR_INTERNET_DISCONNECTED",
        );
        for html in [&h404, &h502, &h_off] {
            assert!(!html.contains("void-cat"));
            assert!(!html.contains("star-astronaut"));
            assert!(html.contains("zk-doodle-bl"));
            assert!(html.contains("zk-doodle-tr"));
        }
        assert!(h404.contains("Explorer Probe Bot"));
        assert!(h502.contains("repair drone"));
        assert!(h_off.contains("observatory dome"));
    }
}
