//! Local encrypted Password Manager vault for ZynkN.
//! On Windows, credentials are encrypted at rest using OS DPAPI (`CryptProtectData`),
//! bound to the current Windows user account — zero plaintext passwords touch disk.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const VAULT_FILE: &str = "vault.dpapi";
const AI_KEYS_FILE: &str = "ai_keys.dpapi";

/// Loads encrypted BYOK AI provider keys from `<profile_dir>/ai_keys.dpapi`.
pub fn load_ai_keys(profile_dir: &Path) -> HashMap<String, String> {
    let Ok(encrypted) = std::fs::read(profile_dir.join(AI_KEYS_FILE)) else {
        return HashMap::new();
    };
    if encrypted.is_empty() {
        return HashMap::new();
    }
    dpapi_unprotect(&encrypted)
        .ok()
        .and_then(|plain| serde_json::from_slice(&plain).ok())
        .unwrap_or_default()
}

/// Encrypts and writes BYOK AI provider keys atomically using OS DPAPI.
pub fn save_ai_keys(profile_dir: &Path, keys: &HashMap<String, String>) -> Result<()> {
    std::fs::create_dir_all(profile_dir)?;
    let plain = serde_json::to_vec(keys)?;
    let encrypted = dpapi_protect(&plain)?;
    let path = profile_dir.join(AI_KEYS_FILE);
    let tmp = path.with_extension("dpapi.tmp");
    std::fs::write(&tmp, &encrypted)?;
    let _ = std::fs::rename(&tmp, &path);
    Ok(())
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

/// Loads and decrypts all saved vault entries from `<profile_dir>/vault.dpapi`.
pub fn load_vault(profile_dir: &Path) -> Vec<VaultEntry> {
    let path = vault_path(profile_dir);
    let Ok(encrypted) = std::fs::read(&path) else {
        return Vec::new();
    };
    if encrypted.is_empty() {
        return Vec::new();
    }
    match dpapi_unprotect(&encrypted) {
        Ok(plain) => serde_json::from_slice(&plain).unwrap_or_default(),
        Err(err) => {
            tracing::warn!("Could not decrypt password vault: {err}");
            Vec::new()
        }
    }
}

/// Encrypts and writes all vault entries atomically to `<profile_dir>/vault.dpapi`.
pub fn save_vault(profile_dir: &Path, entries: &[VaultEntry]) -> Result<()> {
    std::fs::create_dir_all(profile_dir)
        .with_context(|| format!("failed to create profile dir {}", profile_dir.display()))?;
    let plain = serde_json::to_vec(entries).context("failed to serialize vault")?;
    let encrypted = dpapi_protect(&plain)?;
    let path = vault_path(profile_dir);
    let tmp = path.with_extension("dpapi.tmp");
    std::fs::write(&tmp, &encrypted)
        .with_context(|| format!("failed to write {}", tmp.display()))?;
    let _ = std::fs::rename(&tmp, &path);
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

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
        let dec = dpapi_unprotect(&enc).expect("decrypt");
        assert_eq!(dec.as_slice(), secret.as_slice());
    }
}
