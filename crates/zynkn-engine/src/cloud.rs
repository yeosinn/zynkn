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
pub fn check_server_health(base_url: &str) -> Result<ServerHealth> {
    let target = format!("{}/health", clean_base(base_url));
    let body = http_request("GET", &target, None, None)?;
    serde_json::from_slice(&body).context("invalid JSON from /health")
}

/// Fetches `GET <base_url>/v1/updates/latest.json` from a ZynkN Sync server.
pub fn check_for_updates(base_url: &str) -> Result<UpdateManifest> {
    let target = format!("{}/v1/updates/latest.json", clean_base(base_url));
    let body = http_request("GET", &target, None, None)?;
    serde_json::from_slice(&body).context("invalid JSON from /v1/updates/latest.json")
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
    use windows::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
        WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_QUERY_FLAG_NUMBER,
        WINHTTP_QUERY_STATUS_CODE, WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect,
        WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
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
            w!("ZynkN/0.1"),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            bail!("WinHttpOpen failed");
        }
        let _ = WinHttpSetTimeouts(session, 5000, 5000, 6000, 10000);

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

        let mut header_str = String::new();
        if json_body.is_some() {
            header_str.push_str("Content-Type: application/json\r\n");
        }
        if let Some(tok) = bearer_token {
            if !tok.trim().is_empty() {
                header_str.push_str(&format!("Authorization: Bearer {}\r\n", tok.trim()));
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
            if buf.len() > 5 * 1024 * 1024 {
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
}
