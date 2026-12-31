//! Lightweight WinHTTP client for ZynkN Sync Server health and update manifest checks.
//! Keeps zero external HTTP crate dependencies on Windows.

use anyhow::{Context, Result, bail};
use serde::Deserialize;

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

/// Checks `GET <base_url>/health` on a ZynkN Sync server.
pub fn check_server_health(base_url: &str) -> Result<ServerHealth> {
    let target = format!("{}/health", base_url.trim().trim_end_matches('/'));
    let body = http_get(&target)?;
    let health: ServerHealth =
        serde_json::from_slice(&body).context("invalid JSON from /health")?;
    Ok(health)
}

/// Fetches `GET <base_url>/v1/updates/latest.json` from a ZynkN Sync server.
pub fn check_for_updates(base_url: &str) -> Result<UpdateManifest> {
    let target = format!(
        "{}/v1/updates/latest.json",
        base_url.trim().trim_end_matches('/')
    );
    let body = http_get(&target)?;
    let manifest: UpdateManifest =
        serde_json::from_slice(&body).context("invalid JSON from /v1/updates/latest.json")?;
    Ok(manifest)
}

/// Returns true when `remote` is a strictly newer `major.minor.patch` version than `current`.
pub fn is_newer_version(current: &str, remote: &str) -> bool {
    let parse = |v: &str| -> (u32, u32, u32) {
        let clean = v.trim().trim_start_matches(['v', 'V']);
        let mut parts = clean
            .split('.')
            .map(|p| p.parse::<u32>().unwrap_or(0));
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
fn http_get(url: &str) -> Result<Vec<u8>> {
    use windows::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
        WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle,
        WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
        WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
        WinHttpSetTimeouts,
    };
    use windows::core::{PCWSTR, w};

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let (https, host, port, path) = parse_url(url)?;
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
        let _ = WinHttpSetTimeouts(session, 4000, 4000, 4000, 6000);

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
            w!("GET"),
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

        let sent = WinHttpSendRequest(req, None, None, 0, 0, 0);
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
        if status >= 400 {
            let _ = WinHttpCloseHandle(req);
            let _ = WinHttpCloseHandle(conn);
            let _ = WinHttpCloseHandle(session);
            bail!("HTTP {status} from {host}");
        }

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
            if buf.len() > 2 * 1024 * 1024 {
                break;
            }
        }

        let _ = WinHttpCloseHandle(req);
        let _ = WinHttpCloseHandle(conn);
        let _ = WinHttpCloseHandle(session);
        Ok(buf)
    }
}

#[cfg(not(target_os = "windows"))]
fn http_get(_url: &str) -> Result<Vec<u8>> {
    bail!("WinHTTP client is only available on Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_urls_and_compares_versions() {
        let (https, host, port, path) = parse_url("https://sync.zynkn.dev/health").unwrap();
        assert!(https);
        assert_eq!(host, "sync.zynkn.dev");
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
