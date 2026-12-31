//! Fast CSP/CORS-free page translation using WinHTTP + Google Translate `gtx` endpoint.
//! Keeps zero external HTTP crate dependencies on Windows.

use anyhow::{Result, bail};

const BATCH_SEP: &str = "\n\u{2063}\u{2063}\n";

/// Translates a batch of text nodes from auto-detected source language to `target_lang`.
/// Returns a Vec of the exact same length as `texts`.
pub fn translate_batch(texts: &[String], target_lang: &str) -> Result<Vec<String>> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    if texts.len() == 1 {
        return Ok(vec![translate_single(&texts[0], target_lang)?]);
    }
    let joined = texts.join(BATCH_SEP);
    let translated_joined = translate_single(&joined, target_lang)?;
    let parts: Vec<&str> = translated_joined.split("\u{2063}\u{2063}").collect();
    if parts.len() == texts.len() {
        return Ok(parts
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                let trimmed = s.trim_matches(|c| c == '\n' || c == '\r');
                if trimmed.is_empty() && !texts[i].trim().is_empty() {
                    texts[i].clone()
                } else {
                    preserve_outer_whitespace(&texts[i], trimmed)
                }
            })
            .collect());
    }

    // Safe fallback if the translator altered delimiter count: translate items individually.
    let mut out = Vec::with_capacity(texts.len());
    for item in texts {
        if item.trim().is_empty() {
            out.push(item.clone());
        } else {
            let t = translate_single(item, target_lang).unwrap_or_else(|_| item.clone());
            out.push(preserve_outer_whitespace(item, t.trim()));
        }
    }
    Ok(out)
}

fn preserve_outer_whitespace(orig: &str, translated: &str) -> String {
    let lead = if orig.starts_with(char::is_whitespace) {
        " "
    } else {
        ""
    };
    let trail = if orig.ends_with(char::is_whitespace) {
        " "
    } else {
        ""
    };
    format!("{lead}{translated}{trail}")
}

fn translate_single(text: &str, target_lang: &str) -> Result<String> {
    if text.trim().is_empty() {
        return Ok(text.to_string());
    }
    let encoded_q = url_encode(text);
    let encoded_tl = url_encode(target_lang);
    let path = format!(
        "/translate_a/single?client=gtx&sl=auto&tl={encoded_tl}&dt=t&q={encoded_q}"
    );
    let body = https_get_translate(&path)?;
    parse_gtx_response(&body)
}

fn parse_gtx_response(bytes: &[u8]) -> Result<String> {
    let val: serde_json::Value = serde_json::from_slice(bytes)?;
    let Some(segments) = val.get(0).and_then(|v| v.as_array()) else {
        bail!("unexpected translation payload");
    };
    let mut out = String::new();
    for seg in segments {
        if let Some(piece) = seg.get(0).and_then(|v| v.as_str()) {
            out.push_str(piece);
        }
    }
    Ok(out)
}

pub fn url_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for b in input.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn https_get_translate(path: &str) -> Result<Vec<u8>> {
    use windows::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE, WinHttpCloseHandle,
        WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
    };
    use windows::core::{PCWSTR, w};

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe {
        let session = WinHttpOpen(
            w!("ZynkN/1.0"),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            bail!("WinHttpOpen failed");
        }
        let _ = WinHttpSetTimeouts(session, 5000, 5000, 6000, 8000);

        let connect = WinHttpConnect(session, w!("translate.googleapis.com"), 443, 0);
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            bail!("WinHttpConnect failed");
        }

        let wide_path = to_wide(path);
        let request = WinHttpOpenRequest(
            connect,
            w!("GET"),
            PCWSTR(wide_path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            bail!("WinHttpOpenRequest failed");
        }

        let sent = WinHttpSendRequest(request, None, None, 0, 0, 0);
        let ok = sent.is_ok() && WinHttpReceiveResponse(request, std::ptr::null_mut()).is_ok();
        let mut out = Vec::new();
        if ok {
            loop {
                let mut avail: u32 = 0;
                if WinHttpQueryDataAvailable(request, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let mut chunk = vec![0u8; avail as usize];
                let mut read: u32 = 0;
                if WinHttpReadData(
                    request,
                    chunk.as_mut_ptr().cast(),
                    avail,
                    &mut read,
                )
                .is_err()
                    || read == 0
                {
                    break;
                }
                chunk.truncate(read as usize);
                out.extend_from_slice(&chunk);
            }
        }

        let _ = WinHttpCloseHandle(request);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);

        if !ok || out.is_empty() {
            bail!("translation request failed");
        }
        Ok(out)
    }
}

#[cfg(not(target_os = "windows"))]
fn https_get_translate(_path: &str) -> Result<Vec<u8>> {
    bail!("in-place translation currently implemented for Windows")
}
