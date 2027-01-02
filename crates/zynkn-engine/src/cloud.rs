//! Lightweight WinHTTP client for ZynkN Accounts, Sync & Update manifest APIs.
//! Keeps zero external HTTP crate dependencies on Windows.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct ServerHealth {
    pub ok: bool,
    #[serde(default)]
    pub service: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub users: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateManifest {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub channel: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuthResponse {
    pub ok: bool,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub token: String,
    #[serde(default)]
    pub revision: i64,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SyncPullResponse {
    pub ok: bool,
    #[serde(default)]
    pub revision: i64,
    #[serde(default)]
    pub blob: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SyncPushResponse {
    pub ok: bool,
    #[serde(default)]
    pub revision: i64,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Serialize)]
struct AuthPayload<'a> {
    email: &'a str,
    password: &'a str,
    device_name: &'a str,
}

#[derive(Serialize)]
struct SyncPushPayload<'a> {
    blob: &'a str,
    #[serde(rename = "baseRevision")]
    base_revision: i64,
}

fn clean_base(base_url: &str) -> String {
    base_url.trim().trim_end_matches('/').to_string()
}

/// Checks `GET <base_url>/health` on a ZynkN Sync server.
/// Fetches a UTF-8 text resource (e.g. a `.user.js` or `.user.css` userscript) over HTTP(S)
/// via WinHTTP with a strict 1 MB cap so browser CORS never blocks importing community scripts.
pub fn fetch_url_text(url: &str) -> Result<String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") && !trimmed.starts_with("http://") {
        anyhow::bail!("Solo se permiten URLs http:// o https://");
    }
    let bytes = http_request("GET", trimmed, None, None)?;
    if bytes.len() > 1_048_576 {
        anyhow::bail!("El archivo supera el límite seguro de 1 MB");
    }
    String::from_utf8(bytes).context("El archivo no es texto UTF-8 válido")
}

fn is_cloud_metadata_host(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_ascii_lowercase();
    h == "169.254.169.254"
        || h == "metadata.google.internal"
        || h == "metadata.goog"
        || h == "instance-data"
}

fn is_private_or_reserved_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (o[0] == 100 && (64..=127).contains(&o[1]))
        }
        std::net::IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_private_or_reserved_ip(std::net::IpAddr::V4(mapped));
            }
            let seg0 = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg0 & 0xfe00) == 0xfc00
                || (seg0 & 0xffc0) == 0xfe80
        }
    }
}

fn is_private_or_reserved_host(host: &str) -> bool {
    let h = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if h.is_empty() || h == "localhost" || h.ends_with(".localhost") || is_cloud_metadata_host(&h) {
        return true;
    }
    if let Ok(ip) = h.parse::<std::net::IpAddr>() {
        return is_private_or_reserved_ip(ip);
    }
    false
}

/// Downloads a large HTTPS phishing domain feed (capped at 25 MB) for local hash compilation.
pub fn fetch_phishing_feed_text(url: &str) -> Result<String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") {
        bail!("El feed anti-phishing solo se descarga por HTTPS.");
    }
    let bytes = http_request_extra_opts(trimmed, "GET", &[], None, true, 25 * 1024 * 1024)?;
    String::from_utf8(bytes).context("El feed anti-phishing no es UTF-8 válido")
}

/// Checks if a URL host is allowed by a userscript's `@connect` allowlist.
/// Unconditionally blocks cloud metadata endpoints and blocks all private/loopback/reserved
/// hosts under `*` (including IPv4-mapped IPv6, link-local, CGNAT, and `localhost.`).
pub fn is_connect_allowed(url: &str, allowlist: &[String]) -> bool {
    let Ok((_, host, _, _)) = parse_url(url) else {
        return false;
    };
    let h = host
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if allowlist.is_empty() || h.is_empty() || is_cloud_metadata_host(&h) {
        return false;
    }
    let is_local = is_private_or_reserved_host(&h);
    allowlist.iter().any(|rule| {
        let r = rule.trim().trim_end_matches('.').to_ascii_lowercase();
        if r == "*" {
            return !is_local;
        }
        h == r || h.ends_with(&format!(".{r}"))
    })
}

/// Executes a sandboxed userscript `GM_xmlhttpRequest` via WinHTTP enforcing `@connect`
/// and disabling automatic redirects so a `302` cannot pivot into internal/loopback services.
pub fn fetch_url_for_userscript(
    method: &str,
    url: &str,
    body: Option<&str>,
    allowlist: &[String],
) -> Result<(u32, String)> {
    if !is_connect_allowed(url, allowlist) {
        bail!("Dominio no permitido por @connect de este userscript");
    }
    let m = method.trim().to_ascii_uppercase();
    if !matches!(m.as_str(), "GET" | "POST" | "HEAD") {
        bail!("Método HTTP no permitido: {m}");
    }
    let payload = body.filter(|b| !b.is_empty()).map(|b| b.as_bytes());
    let resp = http_request_extra_opts(url, &m, &[], payload, false, 1_048_576)?;
    Ok((200, String::from_utf8_lossy(&resp).into_owned()))
}

#[derive(Debug, Clone, Deserialize)]
pub struct RemoteExtensionSummary {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub category: String,
}

/// Queries `<base_url>/v1/extensions` to check for remote catalog updates cleanly.
pub fn fetch_remote_extensions_catalog(base_url: &str) -> Result<Vec<RemoteExtensionSummary>> {
    let target = format!("{}/v1/extensions", clean_base(base_url));
    let body = http_request("GET", &target, None, None)?;
    if let Ok(list) = serde_json::from_slice::<Vec<RemoteExtensionSummary>>(&body) {
        return Ok(list);
    }
    let val: serde_json::Value = serde_json::from_slice(&body)?;
    if let Some(arr) = val.get("extensions") {
        return serde_json::from_value(arr.clone()).context("invalid extensions array");
    }
    Ok(Vec::new())
}

/// Lightweight BYOK / Ollama chat completion over WinHTTP (0 MB extra RAM when unused).
pub fn call_ai_chat(
    provider: &str,
    endpoint_override: &str,
    model: &str,
    api_key: &str,
    system_prompt: &str,
    user_prompt: &str,
) -> Result<String> {
    let prov = provider.trim().to_ascii_lowercase();
    let trimmed_key = api_key.trim();
    let trimmed_ep = endpoint_override.trim().trim_end_matches('/');

    match prov.as_str() {
        "ollama" => {
            let base = if trimmed_ep.is_empty() {
                "http://127.0.0.1:11434"
            } else {
                trimmed_ep
            };
            let url = format!("{base}/api/chat");
            let m = if model.trim().is_empty() { "llama3.2" } else { model.trim() };
            let payload = serde_json::json!({
                "model": m,
                "stream": false,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ]
            });
            let body = http_request_extra(&url, "POST", &[], Some(&serde_json::to_vec(&payload)?))?;
            let val: serde_json::Value = serde_json::from_slice(&body)?;
            val.pointer("/message/content")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .context("Respuesta vacía de Ollama")
        }
        "gemini" => {
            if trimmed_key.is_empty() {
                bail!("Falta la API Key de Gemini (se guarda cifrada en ai_keys.dpapi)");
            }
            let m = if model.trim().is_empty() { "gemini-2.0-flash" } else { model.trim() };
            let url = format!(
                "https://generativelanguage.googleapis.com/v1beta/models/{m}:generateContent"
            );
            let payload = serde_json::json!({
                "systemInstruction": { "parts": [{ "text": system_prompt }] },
                "contents": [{ "role": "user", "parts": [{ "text": user_prompt }] }]
            });
            let headers = [("x-goog-api-key", trimmed_key)];
            let body = http_request_extra(&url, "POST", &headers, Some(&serde_json::to_vec(&payload)?))?;
            let val: serde_json::Value = serde_json::from_slice(&body)?;
            val.pointer("/candidates/0/content/parts/0/text")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .context("Respuesta vacía de Gemini")
        }
        "anthropic" => {
            if trimmed_key.is_empty() {
                bail!("Falta la API Key de Anthropic (se guarda cifrada en ai_keys.dpapi)");
            }
            let m = if model.trim().is_empty() { "claude-3-5-sonnet-latest" } else { model.trim() };
            let payload = serde_json::json!({
                "model": m,
                "max_tokens": 900,
                "system": system_prompt,
                "messages": [{ "role": "user", "content": user_prompt }]
            });
            let headers = [
                ("x-api-key", trimmed_key),
                ("anthropic-version", "2023-06-01"),
            ];
            let body = http_request_extra(
                "https://api.anthropic.com/v1/messages",
                "POST",
                &headers,
                Some(&serde_json::to_vec(&payload)?),
            )?;
            let val: serde_json::Value = serde_json::from_slice(&body)?;
            val.pointer("/content/0/text")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .context("Respuesta vacía de Anthropic")
        }
        _ => {
            // OpenAI / OpenAI-compatible
            let base = if trimmed_ep.is_empty() {
                "https://api.openai.com/v1"
            } else {
                trimmed_ep
            };
            let url = format!("{base}/chat/completions");
            let m = if model.trim().is_empty() { "gpt-4o-mini" } else { model.trim() };
            let payload = serde_json::json!({
                "model": m,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ]
            });
            let auth = if trimmed_key.is_empty() {
                String::new()
            } else {
                format!("Bearer {trimmed_key}")
            };
            let mut headers = Vec::new();
            if !auth.is_empty() {
                headers.push(("Authorization", auth.as_str()));
            }
            let body = http_request_extra(&url, "POST", &headers, Some(&serde_json::to_vec(&payload)?))?;
            let val: serde_json::Value = serde_json::from_slice(&body)?;
            val.pointer("/choices/0/message/content")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .context("Respuesta vacía del proveedor OpenAI-compatible")
        }
    }
}

pub fn check_server_health(base_url: &str) -> Result<ServerHealth> {
    let target = format!("{}/health", clean_base(base_url));
    let body = http_request("GET", &target, None, None)?;
    serde_json::from_slice(&body).context("invalid JSON from /health")
}

/// Fetches `GET <base_url>/v1/updates/latest.json` from a ZynkN Sync server.
const GITHUB_LATEST_MANIFEST_URL: &str =
    "https://github.com/yeosinn/zynkn/releases/latest/download/latest.json";

/// Checks `<base_url>/v1/updates/latest.json`, automatically falling back to the
/// `latest.json` asset attached to GitHub Releases (so auto-updates keep working even when
/// Cloudflare IPs are ISP-blocked during live match hours).
pub fn check_for_updates(base_url: &str) -> Result<UpdateManifest> {
    let target = format!("{}/v1/updates/latest.json", clean_base(base_url));
    if let Ok(body) = http_request("GET", &target, None, None)
        && let Ok(m) = serde_json::from_slice::<UpdateManifest>(&body)
    {
        return Ok(m);
    }
    let gh_body = http_request_extra_opts(GITHUB_LATEST_MANIFEST_URL, "GET", &[], None, true, 64 * 1024)?;
    serde_json::from_slice(&gh_body)
        .context("invalid JSON from GitHub Releases fallback latest.json")
}

/// Registers a new ZynkN account (`POST /v1/auth/register`).
pub fn register_account(base_url: &str, email: &str, password: &str) -> Result<AuthResponse> {
    let target = format!("{}/v1/auth/register", clean_base(base_url));
    let payload = serde_json::to_vec(&AuthPayload {
        email: email.trim(),
        password,
        device_name: "ZynkN Windows",
    })?;
    let body = http_request("POST", &target, None, Some(&payload))?;
    serde_json::from_slice(&body).context("invalid JSON from /v1/auth/register")
}

/// Logs in to an existing ZynkN account (`POST /v1/auth/login`).
pub fn login_account(base_url: &str, email: &str, password: &str) -> Result<AuthResponse> {
    let target = format!("{}/v1/auth/login", clean_base(base_url));
    let payload = serde_json::to_vec(&AuthPayload {
        email: email.trim(),
        password,
        device_name: "ZynkN Windows",
    })?;
    let body = http_request("POST", &target, None, Some(&payload))?;
    serde_json::from_slice(&body).context("invalid JSON from /v1/auth/login")
}

/// Revokes the active session token (`POST /v1/auth/logout`).
pub fn logout_account(base_url: &str, token: &str) -> Result<()> {
    let target = format!("{}/v1/auth/logout", clean_base(base_url));
    let _ = http_request("POST", &target, Some(token), Some(b"{}"))?;
    Ok(())
}

/// Uploads the serialized browser session snapshot (`PUT /v1/sync`).
pub fn sync_push(
    base_url: &str,
    token: &str,
    blob: &str,
    base_revision: i64,
) -> Result<SyncPushResponse> {
    let target = format!("{}/v1/sync", clean_base(base_url));
    let payload = serde_json::to_vec(&SyncPushPayload {
        blob,
        base_revision,
    })?;
    let body = http_request("PUT", &target, Some(token), Some(&payload))?;
    serde_json::from_slice(&body).context("invalid JSON from PUT /v1/sync")
}

/// Downloads the latest browser session snapshot (`GET /v1/sync`).
pub fn sync_pull(base_url: &str, token: &str) -> Result<SyncPullResponse> {
    let target = format!("{}/v1/sync", clean_base(base_url));
    let body = http_request("GET", &target, Some(token), None)?;
    serde_json::from_slice(&body).context("invalid JSON from GET /v1/sync")
}

/// Returns true when `remote` is a strictly newer `major.minor.patch` version than `current`.
pub fn is_newer_version(current: &str, remote: &str) -> bool {
    let parse = |v: &str| -> (u32, u32, u32) {
        let clean = v.trim().trim_start_matches(['v', 'V']);
        let mut parts = clean.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    parse(remote) > parse(current)
}

/// Downloads an installer/update file directly to `dest_path` using WinHTTP streaming
/// and verifies its SHA-256 digest when `expected_sha256` is provided.
#[cfg(target_os = "windows")]
pub fn download_update_installer(
    url: &str,
    dest_path: &std::path::Path,
    expected_sha256: Option<&str>,
) -> Result<()> {
    use std::io::Write;
    use windows::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
        WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    };
    use windows::Win32::Security::Cryptography::{
        BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE, BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS,
        BCRYPT_SHA256_ALGORITHM, BCryptCloseAlgorithmProvider, BCryptCreateHash,
        BCryptDestroyHash, BCryptFinishHash, BCryptHashData, BCryptOpenAlgorithmProvider,
    };
    use windows::core::{PCWSTR, w};

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let (https, host, port, path) = parse_url(url)?;
    if !https {
        bail!("Las actualizaciones solo se descargan por HTTPS.");
    }
    if let Some(parent) = dest_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp_path = dest_path.with_extension("exe.part");
    let mut file = std::fs::File::create(&tmp_path)
        .with_context(|| format!("failed to create {}", tmp_path.display()))?;

    unsafe {
        let session = WinHttpOpen(
            w!("ZynkN-Updater/0.1"),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            bail!("WinHttpOpen failed");
        }
        let _ = WinHttpSetTimeouts(session, 10000, 10000, 15000, 60000);

        let conn = WinHttpConnect(session, PCWSTR(to_wide(&host).as_ptr()), port, 0);
        if conn.is_null() {
            let _ = WinHttpCloseHandle(session);
            bail!("No se pudo conectar con {host}:{port}");
        }
        let flags = if https {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let req = WinHttpOpenRequest(
            conn,
            w!("GET"),
            PCWSTR(to_wide(&path).as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if req.is_null() {
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            bail!("WinHttpOpenRequest failed");
        }

        let sent = WinHttpSendRequest(req, None, None, 0, 0, 0);
        let recv = sent.is_ok() && WinHttpReceiveResponse(req, std::ptr::null_mut()).is_ok();
        if !recv {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            let _ = std::fs::remove_file(&tmp_path);
            bail!("No se recibió respuesta del servidor de actualizaciones");
        }

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut status_len,
            std::ptr::null_mut(),
        );
        if status >= 400 {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            let _ = std::fs::remove_file(&tmp_path);
            bail!("Error descargando actualización (HTTP {status})");
        }

        let mut alg = BCRYPT_ALG_HANDLE::default();
        let mut hash = BCRYPT_HASH_HANDLE::default();
        let hash_ok = BCryptOpenAlgorithmProvider(
            &mut alg,
            BCRYPT_SHA256_ALGORITHM,
            None,
            BCRYPT_OPEN_ALGORITHM_PROVIDER_FLAGS(0),
        )
        .is_ok()
            && BCryptCreateHash(alg, &mut hash, None, None, 0).is_ok();

        let mut total_bytes = 0u64;
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let chunk_len = avail.min(64 * 1024) as usize;
            let mut chunk = vec![0u8; chunk_len];
            let mut read: u32 = 0;
            if WinHttpReadData(req, chunk.as_mut_ptr().cast(), chunk_len as u32, &mut read)
                .is_err()
                || read == 0
            {
                break;
            }
            let slice = &chunk[..read as usize];
            file.write_all(slice)?;
            if hash_ok {
                let _ = BCryptHashData(hash, slice, 0);
            }
            total_bytes += read as u64;
            if total_bytes > 512 * 1024 * 1024 {
                break;
            }
        }
        file.flush()?;
        drop(file);

        let computed_hex = if hash_ok {
            let mut digest = [0u8; 32];
            let ok = BCryptFinishHash(hash, &mut digest, 0).is_ok();
            let _ = BCryptDestroyHash(hash);
            let _ = BCryptCloseAlgorithmProvider(alg, 0);
            if ok {
                Some(digest.iter().map(|b| format!("{b:02x}")).collect::<String>())
            } else {
                None
            }
        } else {
            None
        };

        let _ = WinHttpCloseHandle(req);
        let _ = WinHttpCloseHandle(conn);
        let _ = WinHttpCloseHandle(session);

        if total_bytes < 1024 * 1024 {
            let _ = std::fs::remove_file(&tmp_path);
            bail!("Archivo de actualización incompleto ({total_bytes} bytes).");
        }
        let exp = expected_sha256
            .map(str::trim)
            .filter(|s| zynkn_core::is_valid_sha256_hex(s));
        let Some(exp_hex) = exp else {
            let _ = std::fs::remove_file(&tmp_path);
            bail!("Falta un SHA-256 válido (64 hex) en el manifiesto de actualización.");
        };
        let Some(got) = computed_hex else {
            let _ = std::fs::remove_file(&tmp_path);
            bail!("No se pudo verificar el hash SHA-256 de la descarga.");
        };
        if !got.eq_ignore_ascii_case(exp_hex) {
            let _ = std::fs::remove_file(&tmp_path);
            bail!("SHA-256 no coincide (descarga rechazada por seguridad).");
        }
    }

    let _ = std::fs::remove_file(dest_path);
    std::fs::rename(&tmp_path, dest_path)
        .with_context(|| format!("failed to move {} to {}", tmp_path.display(), dest_path.display()))?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn download_update_installer(
    _url: &str,
    _dest_path: &std::path::Path,
    _expected_sha256: Option<&str>,
) -> Result<()> {
    bail!("In-app updater is only available on Windows")
}

fn parse_url(url: &str) -> Result<(bool, String, u16, String)> {
    let trimmed = url.trim();
    let (https, rest) = if let Some(r) = trimmed.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix("http://") {
        (false, r)
    } else {
        bail!("URL must start with http:// or https://");
    };
    let (host_port, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if host_port.is_empty() {
        bail!("URL is missing a host");
    }
    let default_port = if https { 443 } else { 80 };
    let (host, port) = if let Some((h, p)) = host_port.rsplit_once(':') {
        let port = p.parse::<u16>().context("invalid port in URL")?;
        (h.to_string(), port)
    } else {
        (host_port.to_string(), default_port)
    };
    Ok((https, host, port, path.to_string()))
}

#[cfg(target_os = "windows")]
fn http_request(
    method: &str,
    url: &str,
    bearer_token: Option<&str>,
    json_body: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let auth = bearer_token
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .map(|t| format!("Bearer {t}"));
    let mut extra = Vec::new();
    if let Some(ref a) = auth {
        extra.push(("Authorization", a.as_str()));
    }
    http_request_extra(url, method, &extra, json_body)
}

#[cfg(target_os = "windows")]
fn http_request_extra(
    url: &str,
    method: &str,
    extra_headers: &[(&str, &str)],
    json_body: Option<&[u8]>,
) -> Result<Vec<u8>> {
    http_request_extra_opts(url, method, extra_headers, json_body, true, 5 * 1024 * 1024)
}

#[cfg(target_os = "windows")]
fn http_request_extra_opts(
    url: &str,
    method: &str,
    extra_headers: &[(&str, &str)],
    json_body: Option<&[u8]>,
    allow_redirects: bool,
    max_bytes: usize,
) -> Result<Vec<u8>> {
    use windows::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
        WINHTTP_DISABLE_REDIRECTS, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
        WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
        WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen,
        WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData,
        WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
    };
    use windows::core::{PCWSTR, w};

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let (https, host, port, path) = parse_url(url)?;
    let method_w = to_wide(method);
    let host_w = to_wide(&host);
    let path_w = to_wide(&path);

    unsafe {
        let session = WinHttpOpen(
            w!("ZynkN/0.5"),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            bail!("WinHttpOpen failed");
        }
        let _ = WinHttpSetTimeouts(session, 5000, 5000, 12000, 30000);

        let conn = WinHttpConnect(session, PCWSTR(host_w.as_ptr()), port, 0);
        if conn.is_null() {
            let _ = WinHttpCloseHandle(session);
            bail!("Could not connect to {host}:{port}");
        }

        let flags = if https {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let req = WinHttpOpenRequest(
            conn,
            PCWSTR(method_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        );
        if req.is_null() {
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            bail!("WinHttpOpenRequest failed");
        }

        if !allow_redirects {
            let disable_bytes = WINHTTP_DISABLE_REDIRECTS.to_ne_bytes();
            let _ = WinHttpSetOption(
                Some(req),
                WINHTTP_OPTION_DISABLE_FEATURE,
                Some(&disable_bytes),
            );
        }

        let mut header_str = String::new();
        if json_body.is_some() {
            header_str.push_str("Content-Type: application/json\r\n");
        }
        for (k, v) in extra_headers {
            if !k.trim().is_empty() && !v.trim().is_empty() {
                header_str.push_str(&format!("{}: {}\r\n", k.trim(), v.trim()));
            }
        }
        if !header_str.is_empty() {
            let hdr_w: Vec<u16> = header_str.encode_utf16().collect();
            let _ = WinHttpAddRequestHeaders(
                req,
                &hdr_w,
                WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
            );
        }

        let body_ptr = json_body.map(|b| b.as_ptr().cast());
        let body_len = json_body.map(|b| b.len() as u32).unwrap_or(0);
        let sent = WinHttpSendRequest(req, None, body_ptr, body_len, body_len, 0);
        let recv = sent.is_ok() && WinHttpReceiveResponse(req, std::ptr::null_mut()).is_ok();
        if !recv {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            bail!("Server did not respond ({host}:{port})");
        }

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            req,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut status_len,
            std::ptr::null_mut(),
        );

        let mut buf = Vec::new();
        loop {
            let mut avail: u32 = 0;
            if WinHttpQueryDataAvailable(req, &mut avail).is_err() || avail == 0 {
                break;
            }
            let chunk_len = avail.min(64 * 1024) as usize;
            let mut chunk = vec![0u8; chunk_len];
            let mut read: u32 = 0;
            if WinHttpReadData(req, chunk.as_mut_ptr().cast(), chunk_len as u32, &mut read)
                .is_err()
                || read == 0
            {
                break;
            }
            buf.extend_from_slice(&chunk[..read as usize]);
            if buf.len() > max_bytes {
                buf.truncate(max_bytes);
                break;
            }
        }

        let _ = WinHttpCloseHandle(req);
        let _ = WinHttpCloseHandle(conn);
        let _ = WinHttpCloseHandle(session);

        if status >= 400 {
            let msg = serde_json::from_slice::<serde_json::Value>(&buf)
                .ok()
                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(str::to_string))
                .unwrap_or_else(|| format!("HTTP {status}"));
            bail!("{msg} ({status})");
        }

        Ok(buf)
    }
}

#[cfg(not(target_os = "windows"))]
fn http_request(
    _method: &str,
    _url: &str,
    _bearer_token: Option<&str>,
    _json_body: Option<&[u8]>,
) -> Result<Vec<u8>> {
    bail!("WinHTTP client is only available on Windows")
}

#[cfg(not(target_os = "windows"))]
fn http_request_extra(
    _url: &str,
    _method: &str,
    _extra_headers: &[(&str, &str)],
    _json_body: Option<&[u8]>,
) -> Result<Vec<u8>> {
    bail!("WinHTTP client is only available on Windows")
}

#[cfg(not(target_os = "windows"))]
fn http_request_extra_opts(
    _url: &str,
    _method: &str,
    _extra_headers: &[(&str, &str)],
    _json_body: Option<&[u8]>,
    _allow_redirects: bool,
    _max_bytes: usize,
) -> Result<Vec<u8>> {
    bail!("WinHTTP client is only available on Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_urls_and_compares_versions() {
        let (https, host, port, path) = parse_url("https://n.zynkapp.es/health").unwrap();
        assert!(https);
        assert_eq!(host, "n.zynkapp.es");
        assert_eq!(port, 443);
        assert_eq!(path, "/health");

        let (https2, host2, port2, path2) = parse_url("http://127.0.0.1:18420").unwrap();
        assert!(!https2);
        assert_eq!(host2, "127.0.0.1");
        assert_eq!(port2, 18420);
        assert_eq!(path2, "/");

        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("1.0.0", "0.9.9"));
    }

    #[test]
    fn ssrf_allowlist_blocks_private_loopback_and_metadata() {
        let wild = vec!["*".to_string()];
        assert!(is_connect_allowed("https://api.github.com/repos", &wild));
        for blocked in [
            "http://127.0.0.1:18420/health",
            "http://127.0.0.2/secret",
            "http://localhost./api",
            "http://sub.localhost/api",
            "http://10.0.0.1/",
            "http://172.20.0.5/",
            "http://192.168.1.1/",
            "http://169.254.169.254/latest/meta-data/",
            "http://metadata.google.internal/",
            "http://0.0.0.0/",
            "http://[::1]:8080/",
            "http://[::ffff:127.0.0.1]/",
        ] {
            assert!(
                !is_connect_allowed(blocked, &wild),
                "Expected SSRF block for {blocked}"
            );
        }
        let explicit_meta = vec!["169.254.169.254".to_string(), "metadata.google.internal".to_string()];
        assert!(!is_connect_allowed("http://169.254.169.254/", &explicit_meta));
        assert!(!is_connect_allowed("http://metadata.google.internal/", &explicit_meta));
    }
}
