//! Local encrypted Password Manager vault for ZynkN.
//! On Windows, credentials are encrypted at rest using OS DPAPI (`CryptProtectData`),
//! bound to the current Windows user account — zero plaintext passwords touch disk.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const VAULT_FILE: &str = "vault.dpapi";
const AI_KEYS_FILE: &str = "ai_keys.dpapi";
const VAULT_LOCK_FILE: &str = "vault_lock.json";
const DEFAULT_PBKDF2_ITERS: u64 = 120_000;

/// Optional session Master Password gate stored beside `vault.dpapi` (PBKDF2-HMAC-SHA256).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultLockConfig {
    pub salt_hex: String,
    pub iterations: u64,
    pub hash_hex: String,
    #[serde(default = "default_auto_lock_mins")]
    pub auto_lock_mins: u64,
}

fn default_auto_lock_mins() -> u64 {
    15
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(hex: &str) -> Option<Vec<u8>> {
    let h = hex.trim();
    if h.len() % 2 != 0 {
        return None;
    }
    (0..h.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&h[i..i + 2], 16).ok())
        .collect()
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(target_os = "windows")]
fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u64) -> Result<[u8; 32]> {
    use windows::Win32::Security::Cryptography::{
        BCRYPT_ALG_HANDLE, BCRYPT_ALG_HANDLE_HMAC_FLAG, BCRYPT_SHA256_ALGORITHM,
        BCryptCloseAlgorithmProvider, BCryptDeriveKeyPBKDF2, BCryptOpenAlgorithmProvider,
    };
    let mut alg = BCRYPT_ALG_HANDLE::default();
    let status = unsafe {
        BCryptOpenAlgorithmProvider(
            &mut alg,
            BCRYPT_SHA256_ALGORITHM,
            None,
            BCRYPT_ALG_HANDLE_HMAC_FLAG,
        )
    };
    if status.is_err() {
        bail!("BCryptOpenAlgorithmProvider failed: {status:?}");
    }
    let mut out = [0u8; 32];
    let res = unsafe {
        BCryptDeriveKeyPBKDF2(alg, Some(password), Some(salt), iterations, &mut out, 0)
    };
    let _ = unsafe { BCryptCloseAlgorithmProvider(alg, 0) };
    if res.is_err() {
        bail!("BCryptDeriveKeyPBKDF2 failed: {res:?}");
    }
    Ok(out)
}

#[cfg(not(target_os = "windows"))]
fn pbkdf2_hmac_sha256(_password: &[u8], _salt: &[u8], _iterations: u64) -> Result<[u8; 32]> {
    bail!("PBKDF2 master lock is currently supported on Windows")
}

pub fn load_lock_config(profile_dir: &Path) -> Option<VaultLockConfig> {
    std::fs::read_to_string(profile_dir.join(VAULT_LOCK_FILE))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

pub fn is_master_lock_enabled(profile_dir: &Path) -> bool {
    load_lock_config(profile_dir).is_some()
}

pub fn enable_master_password(profile_dir: &Path, password: &str, auto_lock_mins: u64) -> Result<VaultLockConfig> {
    if password.chars().count() < 6 {
        bail!("La contraseña maestra debe tener al menos 6 caracteres.");
    }
    let mut salt = [0u8; 16];
    fill_csprng(&mut salt);
    let mut pw_bytes = password.as_bytes().to_vec();
    let dk = pbkdf2_hmac_sha256(&pw_bytes, &salt, DEFAULT_PBKDF2_ITERS);
    zeroize_bytes(&mut pw_bytes);
    let mut derived = dk?;
    let cfg = VaultLockConfig {
        salt_hex: hex_encode(&salt),
        iterations: DEFAULT_PBKDF2_ITERS,
        hash_hex: hex_encode(&derived),
        auto_lock_mins: auto_lock_mins.clamp(1, 120),
    };
    zeroize_bytes(&mut derived);
    std::fs::create_dir_all(profile_dir)?;
    let raw = serde_json::to_string_pretty(&cfg)?;
    let p = profile_dir.join(VAULT_LOCK_FILE);
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, raw)?;
    std::fs::rename(&tmp, &p)?;
    Ok(cfg)
}

pub fn verify_master_password(profile_dir: &Path, password: &str) -> bool {
    let Some(cfg) = load_lock_config(profile_dir) else {
        return true;
    };
    let (Some(salt), Some(expected)) = (hex_decode(&cfg.salt_hex), hex_decode(&cfg.hash_hex)) else {
        return false;
    };
    let mut pw_bytes = password.as_bytes().to_vec();
    let dk = pbkdf2_hmac_sha256(&pw_bytes, &salt, cfg.iterations.max(10_000));
    zeroize_bytes(&mut pw_bytes);
    match dk {
        Ok(mut got) => {
            let ok = ct_eq(&got, &expected);
            zeroize_bytes(&mut got);
            ok
        }
        Err(_) => false,
    }
}

pub fn update_auto_lock_mins(profile_dir: &Path, mins: u64) -> Result<()> {
    if let Some(mut cfg) = load_lock_config(profile_dir) {
        cfg.auto_lock_mins = mins.clamp(1, 120);
        let raw = serde_json::to_string_pretty(&cfg)?;
        std::fs::write(profile_dir.join(VAULT_LOCK_FILE), raw)?;
    }
    Ok(())
}

pub fn disable_master_password(profile_dir: &Path, current_password: &str) -> Result<()> {
    if !verify_master_password(profile_dir, current_password) {
        bail!("Contraseña maestra incorrecta.");
    }
    let p = profile_dir.join(VAULT_LOCK_FILE);
    if p.exists() {
        std::fs::remove_file(&p)?;
    }
    Ok(())
}

/// Result of reading the encrypted password vault, distinguishing missing vs corrupt files so
/// callers never silently wipe an undecryptable vault on subsequent saves.
#[derive(Debug)]
pub enum VaultLoadResult {
    Entries(Vec<VaultEntry>),
    Missing,
    Corrupt(String),
}

/// Best-effort volatile zeroization for sensitive plaintext byte buffers in RAM.
fn zeroize_bytes(buf: &mut [u8]) {
    for b in buf.iter_mut() {
        unsafe { std::ptr::write_volatile(b, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

fn write_dpapi_atomic(path: &Path, mut plain: Vec<u8>) -> Result<()> {
    let enc_res = dpapi_protect(&plain);
    zeroize_bytes(&mut plain);
    let encrypted = enc_res?;
    if path.exists() {
        let bak = path.with_extension("dpapi.bak");
        let _ = std::fs::copy(path, &bak);
    }
    let tmp = path.with_extension("dpapi.tmp");
    std::fs::write(&tmp, &encrypted)
        .with_context(|| format!("failed to write {}", tmp.display()))?;
    std::fs::rename(&tmp, path)
        .with_context(|| format!("failed to replace {}", path.display()))?;
    Ok(())
}

/// Loads encrypted BYOK AI provider keys from `<profile_dir>/ai_keys.dpapi`.
pub fn load_ai_keys(profile_dir: &Path) -> HashMap<String, String> {
    let Ok(encrypted) = std::fs::read(profile_dir.join(AI_KEYS_FILE)) else {
        return HashMap::new();
    };
    if encrypted.is_empty() {
        return HashMap::new();
    }
    match dpapi_unprotect(&encrypted) {
        Ok(mut plain) => {
            let parsed = serde_json::from_slice(&plain).unwrap_or_default();
            zeroize_bytes(&mut plain);
            parsed
        }
        Err(_) => HashMap::new(),
    }
}

/// Encrypts and writes BYOK AI provider keys atomically using OS DPAPI (with `.bak` backup).
pub fn save_ai_keys(profile_dir: &Path, keys: &HashMap<String, String>) -> Result<()> {
    std::fs::create_dir_all(profile_dir)?;
    let plain = serde_json::to_vec(keys)?;
    write_dpapi_atomic(&profile_dir.join(AI_KEYS_FILE), plain)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VaultEntry {
    pub id: u64,
    pub site: String,
    pub username: String,
    pub password: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub updated_at: String,
}

fn vault_path(profile_dir: &Path) -> PathBuf {
    profile_dir.join(VAULT_FILE)
}

/// Loads and decrypts all saved vault entries while reporting corrupt/undecryptable states explicitly.
pub fn load_vault_checked(profile_dir: &Path) -> VaultLoadResult {
    let path = vault_path(profile_dir);
    if !path.exists() {
        return VaultLoadResult::Missing;
    }
    let encrypted = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) => return VaultLoadResult::Corrupt(format!("No se pudo leer vault.dpapi: {err}")),
    };
    if encrypted.is_empty() {
        return VaultLoadResult::Missing;
    }
    match dpapi_unprotect(&encrypted) {
        Ok(mut plain) => {
            let parsed = serde_json::from_slice::<Vec<VaultEntry>>(&plain);
            zeroize_bytes(&mut plain);
            match parsed {
                Ok(entries) => VaultLoadResult::Entries(entries),
                Err(err) => {
                    VaultLoadResult::Corrupt(format!("Contenido JSON inválido en vault.dpapi: {err}"))
                }
            }
        }
        Err(err) => {
            tracing::warn!("Could not decrypt password vault: {err}");
            VaultLoadResult::Corrupt(format!("No se pudo descifrar vault.dpapi: {err}"))
        }
    }
}

/// Loads and decrypts all saved vault entries from `<profile_dir>/vault.dpapi`.
pub fn load_vault(profile_dir: &Path) -> Vec<VaultEntry> {
    match load_vault_checked(profile_dir) {
        VaultLoadResult::Entries(entries) => entries,
        VaultLoadResult::Missing | VaultLoadResult::Corrupt(_) => Vec::new(),
    }
}

/// Encrypts and writes all vault entries atomically to `<profile_dir>/vault.dpapi` with `.bak`.
pub fn save_vault(profile_dir: &Path, entries: &[VaultEntry]) -> Result<()> {
    std::fs::create_dir_all(profile_dir)
        .with_context(|| format!("failed to create profile dir {}", profile_dir.display()))?;
    let plain = serde_json::to_vec(entries).context("failed to serialize vault")?;
    write_dpapi_atomic(&vault_path(profile_dir), plain)
}

/// Returns `(score 0..=4, spanish label)` evaluating password strength.
pub fn password_strength(pw: &str) -> (u8, &'static str) {
    if pw.is_empty() {
        return (0, "Vacía");
    }
    let len = pw.chars().count();
    let has_lower = pw.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = pw.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = pw.chars().any(|c| c.is_ascii_digit());
    let has_sym = pw.chars().any(|c| !c.is_ascii_alphanumeric());
    let classes = [has_lower, has_upper, has_digit, has_sym]
        .into_iter()
        .filter(|&b| b)
        .count();

    let mut score = 0u8;
    if len >= 8 {
        score += 1;
    }
    if len >= 12 {
        score += 1;
    }
    if classes >= 3 {
        score += 1;
    }
    if len >= 16 && classes >= 4 {
        score += 1;
    }
    let label = match score {
        0 => "Muy débil",
        1 => "Débil",
        2 => "Aceptable",
        3 => "Fuerte",
        _ => "Excelente",
    };
    (score, label)
}

/// Returns entry IDs whose password is shared with at least one other entry.
pub fn find_reused_passwords(entries: &[VaultEntry]) -> HashSet<u64> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for e in entries {
        if !e.password.is_empty() {
            *counts.entry(e.password.as_str()).or_insert(0) += 1;
        }
    }
    entries
        .iter()
        .filter(|e| !e.password.is_empty() && counts.get(e.password.as_str()).copied().unwrap_or(0) > 1)
        .map(|e| e.id)
        .collect()
}

/// Generates a cryptographically secure random password using OS CSPRNG.
pub fn generate_password(len: usize, include_symbols: bool) -> String {
    const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
    const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    const DIGITS: &[u8] = b"23456789";
    const SYMS: &[u8] = b"!@#$%^&*-_=+?";

    let target_len = len.clamp(12, 64);
    let mut alphabet = Vec::with_capacity(96);
    alphabet.extend_from_slice(LOWER);
    alphabet.extend_from_slice(UPPER);
    alphabet.extend_from_slice(DIGITS);
    if include_symbols {
        alphabet.extend_from_slice(SYMS);
    }

    let mut rand_bytes = vec![0u8; target_len + 8];
    fill_csprng(&mut rand_bytes);

    let mut chars: Vec<char> = Vec::with_capacity(target_len);
    // Guarantee at least one character from each enabled class.
    chars.push(LOWER[rand_bytes[0] as usize % LOWER.len()] as char);
    chars.push(UPPER[rand_bytes[1] as usize % UPPER.len()] as char);
    chars.push(DIGITS[rand_bytes[2] as usize % DIGITS.len()] as char);
    if include_symbols {
        chars.push(SYMS[rand_bytes[3] as usize % SYMS.len()] as char);
    }
    let start_idx = chars.len();
    for i in start_idx..target_len {
        let b = rand_bytes[(i + 4) % rand_bytes.len()] as usize;
        chars.push(alphabet[b % alphabet.len()] as char);
    }
    // Fisher-Yates shuffle
    for i in (1..chars.len()).rev() {
        let j = rand_bytes[i % rand_bytes.len()] as usize % (i + 1);
        chars.swap(i, j);
    }
    chars.into_iter().collect()
}

#[cfg(target_os = "windows")]
fn fill_csprng(buf: &mut [u8]) {
    use windows::Win32::Security::Cryptography::{
        BCRYPT_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
    };
    let status = unsafe {
        BCryptGenRandom(
            Some(BCRYPT_ALG_HANDLE::default()),
            buf,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status.is_err() {
        // Should never happen on Windows 10/11, but ensure deterministic non-panic fallback avoided.
        tracing::error!("BCryptGenRandom failed: {:?}", status);
    }
}

#[cfg(not(target_os = "windows"))]
fn fill_csprng(_buf: &mut [u8]) {}

#[cfg(target_os = "windows")]
fn dpapi_protect(plain: &[u8]) -> Result<Vec<u8>> {
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData,
    };
    use windows::core::w;

    let input = CRYPT_INTEGER_BLOB {
        cbData: plain.len() as u32,
        pbData: plain.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptProtectData(
            &input,
            w!("ZynkN Password Vault"),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if let Err(err) = ok {
        bail!("DPAPI CryptProtectData failed: {err}");
    }
    let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let out = slice.to_vec();
    let _ = unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(output.pbData.cast()))) };
    Ok(out)
}

#[cfg(target_os = "windows")]
fn dpapi_unprotect(cipher: &[u8]) -> Result<Vec<u8>> {
    use windows::Win32::Foundation::LocalFree;
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptUnprotectData,
    };

    let input = CRYPT_INTEGER_BLOB {
        cbData: cipher.len() as u32,
        pbData: cipher.as_ptr() as *mut u8,
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if let Err(err) = ok {
        bail!("DPAPI CryptUnprotectData failed: {err}");
    }
    let slice = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) };
    let out = slice.to_vec();
    let _ = unsafe { LocalFree(Some(windows::Win32::Foundation::HLOCAL(output.pbData.cast()))) };
    Ok(out)
}

#[cfg(not(target_os = "windows"))]
fn dpapi_protect(_plain: &[u8]) -> Result<Vec<u8>> {
    bail!("DPAPI encryption is only available on Windows")
}

#[cfg(not(target_os = "windows"))]
fn dpapi_unprotect(_cipher: &[u8]) -> Result<Vec<u8>> {
    bail!("DPAPI decryption is only available on Windows")
}

/// Extracts a normalized lowercase hostname strictly from an `https://` URL.
/// Returns `None` for `http://`, `file://`, `zynkn://`, credentials in URLs, or malformed hosts.
fn strict_https_host(url: &str) -> Option<String> {
    let rest = url.trim().strip_prefix("https://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = authority.split(':').next()?.trim().to_ascii_lowercase();
    if host.is_empty() || !host.contains('.') && host != "localhost" {
        return None;
    }
    Some(host.strip_prefix("www.").unwrap_or(&host).to_string())
}

/// Normalizes a saved vault `site` string to a bare lowercase host (stripping scheme/path/`www.`).
fn normalized_entry_host(site: &str) -> Option<String> {
    let s = site.trim().to_ascii_lowercase();
    let without = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(&s);
    let authority = without.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let host = authority.split(':').next()?.trim();
    if host.is_empty() {
        return None;
    }
    Some(host.strip_prefix("www.").unwrap_or(host).to_string())
}

/// Returns true ONLY when `page_url` is strictly `https://` AND its host matches `entry_site`
/// identically (ignoring a single leading `www.`). Never matches `http://`, `file://`, lookalikes,
/// or unrelated subdomains.
pub fn exact_https_origin_matches(page_url: &str, entry_site: &str) -> bool {
    let Some(page_host) = strict_https_host(page_url) else {
        return false;
    };
    let Some(entry_host) = normalized_entry_host(entry_site) else {
        return false;
    };
    page_host == entry_host
}

/// Returns all vault entries eligible for strict exact-origin HTTPS autofill on `page_url`.
pub fn matching_vault_entries<'a>(entries: &'a [VaultEntry], page_url: &str) -> Vec<&'a VaultEntry> {
    entries
        .iter()
        .filter(|e| exact_https_origin_matches(page_url, &e.site))
        .collect()
}

/// Builds a safe, JSON-escaped autofill script that fills only visible username/password inputs
/// in the top-level document (never cross-origin iframes) and dispatches `input`/`change` events.
pub fn build_autofill_js(username: &str, password: &str) -> String {
    let u = serde_json::to_string(username).unwrap_or_else(|_| "\"\"".to_string());
    let p = serde_json::to_string(password).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        r#"(function(){{
  var u = {u}, p = {p};
  if (location.protocol !== 'https:') return 'blocked_insecure';
  var passInputs = Array.from(document.querySelectorAll('input[type="password"]')).filter(function(el){{
    return el.offsetParent !== null && !el.disabled && !el.readOnly;
  }});
  if (passInputs.length === 0) return 'no_password_field';
  var pw = passInputs[0];
  var form = pw.form || document;
  var userInputs = Array.from(form.querySelectorAll('input[type="email"], input[type="text"], input[name*="user" i], input[name*="mail" i], input[autocomplete="username"]')).filter(function(el){{
    return el.offsetParent !== null && !el.disabled && !el.readOnly && el !== pw;
  }});
  function setNative(el, val){{
    var desc = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value');
    if (desc && desc.set) desc.set.call(el, val); else el.value = val;
    el.dispatchEvent(new Event('input', {{ bubbles: true }}));
    el.dispatchEvent(new Event('change', {{ bubbles: true }}));
  }}
  if (userInputs.length > 0 && u) setNative(userInputs[0], u);
  setNative(pw, p);
  return 'filled';
}})()"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autofill_matches_only_exact_https_origin() {
        assert!(exact_https_origin_matches("https://github.com/login", "github.com"));
        assert!(exact_https_origin_matches("https://www.github.com/login", "https://github.com"));
        assert!(!exact_https_origin_matches("http://github.com/login", "github.com"));
        assert!(!exact_https_origin_matches("https://evil-github.com/login", "github.com"));
        assert!(!exact_https_origin_matches("https://github.com.evil.com/login", "github.com"));
        assert!(!exact_https_origin_matches("https://sub.github.com/login", "github.com"));
        assert!(!exact_https_origin_matches("https://user@github.com/login", "github.com"));
        assert!(!exact_https_origin_matches("file:///C:/login.html", "github.com"));
        let js = build_autofill_js("alice\"test", "s3cr'et");
        assert!(js.contains("location.protocol !== 'https:'"));
        assert!(js.contains("alice\\\"test"));
    }

    #[test]
    fn strength_reuse_and_generator_work() {
        assert_eq!(password_strength("").0, 0);
        assert!(password_strength("abc123").0 <= 1);
        let strong = generate_password(20, true);
        assert_eq!(strong.chars().count(), 20);
        assert_eq!(password_strength(&strong).0, 4);

        let entries = vec![
            VaultEntry {
                id: 1,
                site: "github.com".into(),
                username: "a".into(),
                password: "same-password-1!".into(),
                notes: String::new(),
                updated_at: String::new(),
            },
            VaultEntry {
                id: 2,
                site: "google.com".into(),
                username: "b".into(),
                password: "same-password-1!".into(),
                notes: String::new(),
                updated_at: String::new(),
            },
            VaultEntry {
                id: 3,
                site: "rust-lang.org".into(),
                username: "c".into(),
                password: strong,
                notes: String::new(),
                updated_at: String::new(),
            },
        ];
        let reused = find_reused_passwords(&entries);
        assert!(reused.contains(&1));
        assert!(reused.contains(&2));
        assert!(!reused.contains(&3));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn dpapi_round_trip() {
        let secret = b"ZynkN-vault-secret-check-123";
        let enc = dpapi_protect(secret).expect("encrypt");
        assert_ne!(enc.as_slice(), secret.as_slice());
        let mut dec = dpapi_unprotect(&enc).expect("decrypt");
        assert_eq!(dec.as_slice(), secret.as_slice());
        zeroize_bytes(&mut dec);
        assert!(dec.iter().all(|&b| b == 0));
    }

    #[test]
    fn load_vault_checked_distinguishes_missing_and_corrupt() {
        let dir = std::env::temp_dir().join(format!("zynkn-vault-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(matches!(load_vault_checked(&dir), VaultLoadResult::Missing));
        std::fs::write(dir.join(VAULT_FILE), b"not-valid-dpapi-ciphertext").unwrap();
        assert!(matches!(load_vault_checked(&dir), VaultLoadResult::Corrupt(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn master_password_lock_verifies_and_rejects_wrong() {
        let dir = std::env::temp_dir().join(format!("zynkn-lock-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!is_master_lock_enabled(&dir));
        enable_master_password(&dir, "mi-clave-super-segura", 15).unwrap();
        assert!(is_master_lock_enabled(&dir));
        assert!(verify_master_password(&dir, "mi-clave-super-segura"));
        assert!(!verify_master_password(&dir, "otra-clave-erronea"));
        assert!(disable_master_password(&dir, "mal").is_err());
        disable_master_password(&dir, "mi-clave-super-segura").unwrap();
        assert!(!is_master_lock_enabled(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
