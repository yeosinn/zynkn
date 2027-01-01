//! Built-in cosmic offline, network, TLS, DNS, and HTTP 4xx/5xx error pages for ZynkN.
//! All pages are 100% self-contained (zero external requests), HTML-escaped against XSS,
//! and visually aligned with ZynkN's Midnight Cosmic design system.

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

fn describe_error(kind: ErrorPageKind, domain: &str, code_label: &str) -> (&'static str, &'static str, String, &'static str, &'static str, bool, bool) {
    let dom = if domain.is_empty() { "el sitio" } else { domain };
    match kind {
        ErrorPageKind::Offline => (
            "SIN CONEXIÓN",
            "#22d3ee",
            "Se perdió la conexión a Internet".to_string(),
            "Parece que no hay Wi-Fi ni red disponible ahora mismo. Revisa tu conexión o pulsa Espacio para jugar mientras vuelve la señal.",
            "ERR_INTERNET_DISCONNECTED",
            true,
            false,
        ),
        ErrorPageKind::DnsNotFound => (
            "DNS NO ENCONTRADO",
            "#8b7cff",
            format!("No pudimos encontrar «{dom}»"),
            "El servidor DNS no devolvió ninguna dirección para este dominio. Comprueba si hay alguna errata en la URL o búscalo directamente.",
            "ERR_NAME_NOT_RESOLVED",
            false,
            true,
        ),
        ErrorPageKind::CannotConnect => (
            "SIN RESPUESTA DEL SERVIDOR",
            "#f59e0b",
            format!("No se pudo conectar con «{dom}»"),
            "El servidor rechazó la conexión, se reinició o no está accesible ahora mismo. Inténtalo de nuevo en unos segundos.",
            code_label_static(code_label, "ERR_CONNECTION_FAILED"),
            false,
            false,
        ),
        ErrorPageKind::Timeout => (
            "TIEMPO AGOTADO",
            "#f59e0b",
            format!("«{dom}» tardó demasiado en responder"),
            "La conexión expiró antes de recibir datos. Puede deberse a una red lenta, un cortafuegos o una caída temporal del servicio.",
            "ERR_CONNECTION_TIMED_OUT",
            false,
            false,
        ),
        ErrorPageKind::RedirectLoop => (
            "BUCLE DE REDIRECCIONES",
            "#f59e0b",
            format!("«{dom}» redirigió demasiadas veces"),
            "El servidor envió una cadena infinita de redirecciones. Prueba a limpiar las cookies de este sitio o volver más tarde.",
            "ERR_TOO_MANY_REDIRECTS",
            false,
            false,
        ),
        ErrorPageKind::TlsBlocked => (
            "BLOQUEO DE SEGURIDAD TLS",
            "#f43f5e",
            "Tu conexión no es privada".to_string(),
            "ZynkN bloqueó esta página porque su certificado TLS está caducado, revocado o no coincide con el dominio. No continúes si no confías plenamente en la red.",
            code_label_static(code_label, "ERR_CERT_INVALID"),
            false,
            false,
        ),
        ErrorPageKind::HttpStatus(404) => (
            "HTTP 404",
            "#8b7cff",
            "Esta página no existe".to_string(),
            "El enlace puede estar roto, caducado o la página se movió a otra dirección.",
            "HTTP_404_NOT_FOUND",
            false,
            true,
        ),
        ErrorPageKind::HttpStatus(403) => (
            "HTTP 403",
            "#f59e0b",
            "Acceso denegado".to_string(),
            "El servidor entendió tu petición, pero no tienes permiso para ver este recurso.",
            "HTTP_403_FORBIDDEN",
            false,
            false,
        ),
        ErrorPageKind::HttpStatus(401) => (
            "HTTP 401",
            "#f59e0b",
            "Autenticación requerida".to_string(),
            "Este sitio requiere iniciar sesión o credenciales válidas para continuar.",
            "HTTP_401_UNAUTHORIZED",
            false,
            false,
        ),
        ErrorPageKind::HttpStatus(429) => (
            "HTTP 429",
            "#f59e0b",
            "Demasiadas peticiones".to_string(),
            "El servidor está limitando temporalmente las solicitudes desde tu red. Espera un momento y reintenta.",
            "HTTP_429_TOO_MANY_REQUESTS",
            false,
            false,
        ),
        ErrorPageKind::HttpStatus(code) if code >= 500 => (
            "ERROR DEL SERVIDOR",
            "#f43f5e",
            format!("El servidor respondió con un error ({code})"),
            "No es un fallo de tu PC ni de ZynkN: el propio sitio está experimentando problemas internos o mantenimiento.",
            code_label_static(code_label, "HTTP_5XX_SERVER_ERROR"),
            false,
            false,
        ),
        ErrorPageKind::HttpStatus(_) => (
            "ERROR HTTP",
            "#8b7cff",
            "No se pudo cargar la página".to_string(),
            "El servidor devolvió un código de error inesperado.",
            code_label_static(code_label, "HTTP_ERROR"),
            false,
            false,
        ),
        ErrorPageKind::Generic(_) => (
            "ERROR DE RED",
            "#8b7cff",
            "No se pudo abrir esta página".to_string(),
            "Ocurrió un error al intentar establecer la conexión. Revisa la dirección o inténtalo de nuevo.",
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
        ErrorPageKind::TlsBlocked => format!(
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

/// Builds a complete self-contained HTML page for offline/network/TLS/DNS errors.
pub fn build_error_page_html(kind: ErrorPageKind, failed_url: &str, code_label: &str) -> String {
    let domain = extract_domain_raw(failed_url);
    let safe_url = safe_http_url(failed_url);
    let (badge, accent, title, body, code_str, show_game, show_search) =
        describe_error(kind, &domain, code_label);
    let svg = icon_svg(kind, accent);
    let esc_title = escape_html(&title);
    let esc_body = escape_html(body);
    let esc_url = escape_html(failed_url);
    let esc_code = escape_html(code_str);
    let retry_json = safe_js_json(safe_url.as_deref().unwrap_or(""));
    let search_url = format!(
        "https://duckduckgo.com/?q={}",
        encode_query_component(if domain.is_empty() { failed_url } else { &domain })
    );
    let search_json = safe_js_json(&search_url);

    let is_tls = matches!(kind, ErrorPageKind::TlsBlocked);
    let primary_btn = if is_tls {
        r#"<button class="btn pri" onclick="history.back()">Volver a un sitio seguro</button>"#.to_string()
    } else if safe_url.is_some() {
        r#"<button class="btn pri" onclick="zkRetry()">Reintentar</button>"#.to_string()
    } else {
        r#"<button class="btn pri" onclick="history.back()">Volver atrás</button>"#.to_string()
    };

    let secondary_btn = if is_tls {
        String::new()
    } else {
        r#"<button class="btn" onclick="history.back()">Volver atrás</button>"#.to_string()
    };

    let search_btn = if show_search {
        r#"<button class="btn" onclick="zkSearch()">Buscar en DuckDuckGo</button>"#.to_string()
    } else {
        String::new()
    };

    let game_html = if show_game {
        r#"<div class="game-wrap">
  <div class="game-hdr"><span>Comet Dodge · Mini-juego offline</span><span id="zk-score">0 · Mejor: 0</span></div>
  <canvas id="zk-game" width="520" height="140"></canvas>
  <div class="game-hint">Pulsa <kbd>Espacio</kbd>, <kbd>↑</kbd> o haz clic en el espacio para esquivar asteroides</div>
</div>"#
    } else {
        ""
    };

    let game_js = if show_game {
        r#"
(function(){
  const cv = document.getElementById('zk-game');
  if (!cv) return;
  const ctx = cv.getContext('2d');
  const scoreEl = document.getElementById('zk-score');
  let best = 0;
  try { best = parseInt(localStorage.getItem('zk_comet_best') || '0', 10) || 0; } catch (_) {}
  let running = false, over = false, shipY = 70, vy = 0, score = 0, rocks = [], tick = 0;
  function reset(){ shipY = 70; vy = 0; score = 0; rocks = []; tick = 0; over = false; running = true; }
  function boost(){ if (!running || over) reset(); vy = -4.8; }
  window.addEventListener('keydown', e => { if (e.code === 'Space' || e.code === 'ArrowUp') { e.preventDefault(); boost(); } });
  cv.addEventListener('pointerdown', boost);
  function loop(){
    ctx.clearRect(0, 0, cv.width, cv.height);
    ctx.fillStyle = 'rgba(255,255,255,0.45)';
    for (let i = 0; i < 18; i++) {
      const sx = ((i * 97 - tick * (running ? 1.5 : 0.3)) % cv.width + cv.width) % cv.width;
      ctx.fillRect(sx, (i * 43) % cv.height, 1.5, 1.5);
    }
    if (running && !over) {
      tick++;
      vy += 0.24;
      shipY = Math.max(12, Math.min(cv.height - 12, shipY + vy));
      if (tick % Math.max(28, 52 - Math.floor(score / 150)) === 0) {
        rocks.push({ x: cv.width + 14, y: 18 + Math.random() * (cv.height - 36), r: 7 + Math.random() * 9, v: 3.4 + score / 450 });
      }
      rocks.forEach(r => { r.x -= r.v; });
      rocks = rocks.filter(r => r.x > -24);
      for (const r of rocks) {
        const dx = r.x - 68, dy = r.y - shipY;
        if (dx * dx + dy * dy < (r.r + 7) * (r.r + 7)) { over = true; running = false; if (score > best) { best = score; try { localStorage.setItem('zk_comet_best', String(best)); } catch (_) {} } }
      }
      score++;
    }
    // Ship
    ctx.save();
    ctx.translate(68, shipY);
    ctx.fillStyle = '#22d3ee';
    ctx.beginPath(); ctx.moveTo(11, 0); ctx.lineTo(-8, -6); ctx.lineTo(-5, 0); ctx.lineTo(-8, 6); ctx.closePath(); ctx.fill();
    ctx.restore();
    // Rocks
    rocks.forEach(r => {
      ctx.fillStyle = '#8b7cff';
      ctx.beginPath(); ctx.arc(r.x, r.y, r.r, 0, Math.PI * 2); ctx.fill();
      ctx.strokeStyle = 'rgba(255,255,255,0.25)'; ctx.lineWidth = 1; ctx.stroke();
    });
    if (!running) {
      ctx.fillStyle = 'rgba(255,255,255,0.82)';
      ctx.font = '600 13px Inter, system-ui, sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(over ? '¡Impacto! Pulsa Espacio o clic para reintentar' : 'Pulsa Espacio o clic para despegar', cv.width / 2, cv.height / 2 + 4);
    }
    if (scoreEl) scoreEl.textContent = `${score} · Mejor: ${best}`;
    requestAnimationFrame(loop);
  }
  loop();
})();
"#
    } else {
        ""
    };

    let auto_online_js = if matches!(kind, ErrorPageKind::Offline) && safe_url.is_some() {
        "window.addEventListener('online', () => setTimeout(zkRetry, 400));"
    } else {
        ""
    };
    let retry_js = if is_tls {
        String::new()
    } else {
        format!(
            "const TARGET_URL = {retry_json};\nfunction zkRetry(){{ if (TARGET_URL && /^https?:\\/\\//i.test(TARGET_URL)) window.location.href = TARGET_URL; else history.back(); }}"
        )
    };

    format!(
        r#"<!doctype html>
<html lang="es">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; connect-src 'none';" />
<title>{esc_title} — ZynkN</title>
<style>
  :root {{ --bg:#0d0e14; --card:#141620; --border:rgba(255,255,255,0.10); --text:#f3f5fa; --muted:#9aa3b5; --accent:{accent}; }}
  * {{ box-sizing:border-box; margin:0; padding:0; }}
  html,body {{ height:100%; background:radial-gradient(circle at 20% 10%, color-mix(in srgb,var(--accent) 16%, transparent), transparent 46%), radial-gradient(circle at 80% 85%, rgba(139,124,255,0.10), transparent 44%), var(--bg); color:var(--text); font-family:Inter,'Segoe UI',system-ui,sans-serif; display:grid; place-items:center; overflow:hidden; }}
  #zk-stars {{ position:fixed; inset:0; width:100%; height:100%; pointer-events:none; }}
  .card {{ position:relative; z-index:1; width:min(580px,calc(100vw - 36px)); background:color-mix(in srgb,var(--card) 92%, transparent); border:1px solid var(--border); border-radius:20px; padding:32px; box-shadow:0 28px 80px rgba(0,0,0,0.55); backdrop-filter:blur(16px); }}
  .top {{ display:flex; align-items:center; gap:14px; margin-bottom:18px; }}
  .ico {{ width:56px; height:56px; border-radius:15px; display:grid; place-items:center; background:color-mix(in srgb,var(--accent) 14%, transparent); border:1px solid color-mix(in srgb,var(--accent) 34%, transparent); flex-shrink:0; }}
  .badge {{ display:inline-block; font-size:11px; font-weight:700; letter-spacing:0.08em; color:var(--accent); background:color-mix(in srgb,var(--accent) 14%, transparent); border:1px solid color-mix(in srgb,var(--accent) 30%, transparent); padding:3px 9px; border-radius:999px; margin-bottom:8px; }}
  h1 {{ font-size:22px; font-weight:700; letter-spacing:-0.02em; line-height:1.25; }}
  p {{ margin-top:10px; font-size:14px; line-height:1.6; color:var(--muted); }}
  .url {{ margin-top:14px; padding:9px 12px; border-radius:10px; background:rgba(255,255,255,0.04); border:1px solid var(--border); font-family:'JetBrains Mono',Consolas,monospace; font-size:12px; color:#cbd5e1; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }}
  .actions {{ display:flex; flex-wrap:wrap; gap:10px; margin-top:22px; }}
  .btn {{ height:38px; padding:0 16px; border-radius:10px; border:1px solid var(--border); background:rgba(255,255,255,0.06); color:var(--text); font-weight:600; font-size:13.5px; cursor:pointer; transition:transform .12s, background .15s, border-color .15s; }}
  .btn:hover {{ background:rgba(255,255,255,0.11); border-color:rgba(255,255,255,0.22); }}
  .btn:active {{ transform:scale(0.98); }}
  .btn.pri {{ background:var(--accent); border-color:var(--accent); color:#0b0c12; }}
  .btn.pri:hover {{ filter:brightness(1.08); }}
  .code {{ margin-top:18px; font-family:Consolas,monospace; font-size:11.5px; color:#64748b; }}
  .game-wrap {{ margin-top:20px; border-radius:12px; border:1px solid var(--border); background:rgba(7,8,13,0.72); padding:10px 12px; }}
  .game-hdr {{ display:flex; justify-content:space-between; font-size:11.5px; color:var(--muted); margin-bottom:6px; font-weight:600; }}
  #zk-game {{ width:100%; height:130px; display:block; border-radius:8px; cursor:pointer; }}
  .game-hint {{ margin-top:6px; font-size:11px; color:#64748b; text-align:center; }}
  kbd {{ background:rgba(255,255,255,0.08); border:1px solid var(--border); border-radius:4px; padding:1px 5px; font-size:10.5px; color:var(--text); }}
</style>
</head>
<body>
<canvas id="zk-stars"></canvas>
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
  const stars = Array.from({{ length: 48 }}, () => ({{ x: Math.random(), y: Math.random(), r: 0.7 + Math.random() * 1.4, a: 0.25 + Math.random() * 0.55 }}));
  for (const s of stars) {{ x.fillStyle = `rgba(226,232,240,${{s.a}})`; x.beginPath(); x.arc(s.x * c.width, s.y * c.height, s.r, 0, Math.PI * 2); x.fill(); }}
}})();
{game_js}
</script>
</body>
</html>"#
    )
}

/// Builds a JS snippet that renders a non-destructive full-screen ZynkN overlay for HTTP 404/403/5xx
/// responses — only auto-covering bare server error pages (short body), and always offering a
/// "Ver página original" button so custom site error pages (GitHub, Vercel, SPAs) stay intact.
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
    fn offline_page_includes_game_and_online_retry() {
        let html = build_error_page_html(
            ErrorPageKind::Offline,
            "https://www.youtube.com/",
            "ERR_INTERNET_DISCONNECTED",
        );
        assert!(html.contains("Comet Dodge"));
        assert!(html.contains("addEventListener('online'"));
        assert!(html.contains("zkRetry"));
    }

    #[test]
    fn tls_page_has_no_bypass_button() {
        let html = build_error_page_html(
            ErrorPageKind::TlsBlocked,
            "https://expired.badssl.com/",
            "ERR_CERT_DATE_INVALID",
        );
        assert!(html.contains("Volver a un sitio seguro"));
        assert!(!html.contains("zkRetry()"));
    }

    #[test]
    fn http_overlay_targets_bare_404_and_502() {
        let js404 = build_http_error_overlay_js(404, "https://example.com/missing");
        assert!(js404.contains("\"bareOnly\":true"));
        assert!(js404.contains("HTTP_404_NOT_FOUND"));
        let js502 = build_http_error_overlay_js(502, "https://example.com/down");
        assert!(js502.contains("\"bareOnly\":false"));
        assert!(js502.contains("HTTP_502_BAD_GATEWAY"));
    }
}
