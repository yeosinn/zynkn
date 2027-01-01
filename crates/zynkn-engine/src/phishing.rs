//! Zero-telemetry, 3-layer local Anti-Phishing Shield for ZynkN.
//!
//! Layer 1: Compact sorted 64-bit FNV-1a hash blocklist (`phishing_hashes.bin`, ~8 B/domain),
//!          compatible with MIT-licensed `Phishing.Database` (`phishing-domains-ACTIVE.txt`).
//!          Zero visited URLs are ever sent off-device.
//! Layer 2: Local brand-impersonation heuristics (confusable/homograph skeleton + Levenshtein)
//!          against top targeted brands, plus URL tricks (`@` authority spoof, raw IP login,
//!          excessive brand subdomains, and risky TLDs paired with brand names).
//! Layer 3: User-controlled allowlist (`phishing_allowlist.json`) for rare false positives.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Official MIT-licensed active phishing domains feed (`Phishing.Database`).
pub const PHISHING_DATABASE_URL: &str =
    "https://phish.co.za/latest/phishing-domains-ACTIVE.txt";

const HASH_FILE: &str = "phishing_hashes.bin";
const ALLOWLIST_FILE: &str = "phishing_allowlist.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhishingVerdict {
    Clean,
    BlocklistHit(String),
    UrlTrick(String),
    BrandImpersonation { brand: String, reason: String },
}

impl PhishingVerdict {
    pub fn is_blocked(&self) -> bool {
        !matches!(self, Self::Clean)
    }

    pub fn reason(&self) -> Option<String> {
        match self {
            Self::Clean => None,
            Self::BlocklistHit(d) => Some(format!(
                "El dominio «{d}» figura en la lista local de sitios de phishing activos."
            )),
            Self::UrlTrick(msg) => Some(msg.clone()),
            Self::BrandImpersonation { brand, reason } => {
                Some(format!("Posible suplantación de «{brand}»: {reason}."))
            }
        }
    }
}

/// Brand entry: `(canonical brand keyword, official domain roots)`.
const PROTECTED_BRANDS: &[(&str, &[&str])] = &[
    ("paypal", &["paypal.com", "paypal.me", "paypalobjects.com"]),
    ("google", &["google.com", "google.es", "googleapis.com", "googleusercontent.com", "gstatic.com", "goo.gl", "google.co.uk"]),
    ("microsoft", &["microsoft.com", "live.com", "outlook.com", "office.com", "microsoftonline.com", "windows.com", "azure.com"]),
    ("apple", &["apple.com", "icloud.com", "mzstatic.com"]),
    ("github", &["github.com", "github.io", "githubusercontent.com", "githubassets.com"]),
    ("steamcommunity", &["steamcommunity.com", "steampowered.com", "steamstatic.com"]),
    ("discord", &["discord.com", "discordapp.com", "discord.gg", "discordapp.net"]),
    ("amazon", &["amazon.com", "amazon.es", "amazon.co.uk", "amazon.de", "amazon.fr", "amazonaws.com", "amzn.to"]),
    ("netflix", &["netflix.com", "nflxvideo.net", "nflxext.com"]),
    ("twitch", &["twitch.tv", "jtvnw.net", "twitchcdn.net"]),
    ("instagram", &["instagram.com", "cdninstagram.com"]),
    ("facebook", &["facebook.com", "fb.com", "fbcdn.net", "meta.com"]),
    ("whatsapp", &["whatsapp.com", "whatsapp.net"]),
    ("spotify", &["spotify.com", "scdn.co"]),
    ("binance", &["binance.com", "binance.us"]),
    ("coinbase", &["coinbase.com"]),
    ("metamask", &["metamask.io"]),
    ("santander", &["bancosantander.es", "santander.com", "santander.es"]),
    ("caixabank", &["caixabank.es", "caixabank.com", "imagin.com"]),
    ("mercadopago", &["mercadopago.com", "mercadopago.es", "mercadopago.com.ar", "mercadopago.com.mx"]),
    ("mercadolibre", &["mercadolibre.com", "mercadolibre.es", "mercadolibre.com.ar", "mercadolibre.com.mx"]),
    ("dropbox", &["dropbox.com", "dropboxusercontent.com"]),
    ("cloudflare", &["cloudflare.com", "cloudflare-dns.com", "pages.dev", "workers.dev"]),
    ("openai", &["openai.com", "chatgpt.com"]),
    ("anthropic", &["anthropic.com", "claude.ai"]),
    ("adobe", &["adobe.com", "adobe.io"]),
];

const RISKY_TLDS: &[&str] = &[
    "xyz", "top", "click", "loan", "tk", "ml", "ga", "cf", "gq", "zip", "mov", "work", "rest",
    "icu", "cam", "support", "buzz",
];

const LOGIN_WORDS: &[&str] = &[
    "login", "signin", "verify", "secure", "account", "update", "wallet", "password", "auth",
    "unlock", "suspend", "confirm", "banking", "recuperar", "verificar",
];

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x00000100000001b3);
    }
    h
}

/// Compact local anti-phishing database with O(log N) domain lookups.
#[derive(Debug, Clone, Default)]
pub struct PhishingDb {
    sorted_hashes: Vec<u64>,
    allowlist: HashSet<String>,
}

impl PhishingDb {
    pub fn hashes_path(profile_dir: &Path) -> PathBuf {
        profile_dir.join(HASH_FILE)
    }

    pub fn allowlist_path(profile_dir: &Path) -> PathBuf {
        profile_dir.join(ALLOWLIST_FILE)
    }

    pub fn load(profile_dir: &Path) -> Self {
        let sorted_hashes = std::fs::read(Self::hashes_path(profile_dir))
            .ok()
            .filter(|b| b.len() >= 8 && b.len() % 8 == 0)
            .map(|bytes| {
                bytes
                    .chunks_exact(8)
                    .map(|c| u64::from_le_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
                    .collect()
            })
            .unwrap_or_default();

        let allowlist = std::fs::read_to_string(Self::allowlist_path(profile_dir))
            .ok()
            .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
            .map(|v| v.into_iter().map(|d| d.to_ascii_lowercase()).collect())
            .unwrap_or_default();

        Self {
            sorted_hashes,
            allowlist,
        }
    }

    pub fn len(&self) -> usize {
        self.sorted_hashes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sorted_hashes.is_empty()
    }

    pub fn allow_domain(&mut self, domain: &str, profile_dir: &Path) {
        let clean = normalize_host(domain);
        if clean.is_empty() {
            return;
        }
        self.allowlist.insert(clean);
        let list: Vec<&String> = self.allowlist.iter().collect();
        if let Ok(raw) = serde_json::to_string_pretty(&list) {
            let _ = std::fs::create_dir_all(profile_dir);
            let _ = std::fs::write(Self::allowlist_path(profile_dir), raw);
        }
    }

    /// Compiles a newline-delimited domain list (like `Phishing.Database`) into a compact
    /// sorted binary hash file (`phishing_hashes.bin`) and returns how many unique domains were indexed.
    pub fn compile_from_domain_text(profile_dir: &Path, text: &str) -> Result<usize, String> {
        let mut hashes: Vec<u64> = Vec::new();
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let h = normalize_host(t);
            if h.len() < 4 || !h.contains('.') || h == "localhost" {
                continue;
            }
            hashes.push(fnv1a_64(h.as_bytes()));
        }
        hashes.sort_unstable();
        hashes.dedup();
        let count = hashes.len();
        if count == 0 {
            return Err("La lista no contenía dominios válidos.".to_string());
        }
        std::fs::create_dir_all(profile_dir).map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity(count * 8);
        for val in &hashes {
            out.extend_from_slice(&val.to_le_bytes());
        }
        let path = Self::hashes_path(profile_dir);
        let tmp = path.with_extension("bin.tmp");
        std::fs::write(&tmp, &out).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        Ok(count)
    }

    fn in_blocklist(&self, host: &str) -> bool {
        if self.sorted_hashes.is_empty() {
            return false;
        }
        // Check exact host and parent suffixes (so evil.phish.com hits phish.com too)
        let mut cur = host;
        loop {
            let hash = fnv1a_64(cur.as_bytes());
            if self.sorted_hashes.binary_search(&hash).is_ok() {
                return true;
            }
            match cur.split_once('.') {
                Some((_, parent)) if parent.contains('.') => cur = parent,
                _ => break,
            }
        }
        false
    }

    /// Evaluates a top-level `http(s)` URL against all 3 local anti-phishing layers.
    pub fn check_url(&self, url: &str) -> PhishingVerdict {
        let trimmed = url.trim();
        let Some(rest) = trimmed
            .strip_prefix("https://")
            .or_else(|| trimmed.strip_prefix("http://"))
        else {
            return PhishingVerdict::Clean;
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        let path_q = &rest[authority.len()..];
        let host = normalize_host(authority.rsplit('@').next().unwrap_or(authority));
        if host.is_empty()
            || host == "localhost"
            || host == "127.0.0.1"
            || host == "::1"
            || host.ends_with(".local")
            || self.allowlist.contains(&host)
        {
            return PhishingVerdict::Clean;
        }

        // Layer 1: compact blocklist hash lookup
        if self.in_blocklist(&host) {
            return PhishingVerdict::BlocklistHit(host);
        }

        // Layer 2a: `@` authority spoofing (e.g. https://paypal.com@evil.xyz)
        if let Some((userinfo, _)) = authority.split_once('@') {
            let ui = userinfo.to_ascii_lowercase();
            if ui.contains('.') || PROTECTED_BRANDS.iter().any(|(b, _)| ui.contains(b)) {
                return PhishingVerdict::UrlTrick(format!(
                    "La URL intenta ocultar el dominio real («{host}») usando «@»."
                ));
            }
        }

        // Layer 2b: raw IPv4 address hosting a login/verify page
        if host.parse::<std::net::Ipv4Addr>().is_ok() {
            let pq = path_q.to_ascii_lowercase();
            if LOGIN_WORDS.iter().any(|w| pq.contains(w)) {
                return PhishingVerdict::UrlTrick(format!(
                    "Página de inicio de sesión o verificación servida desde una IP sin dominio ({host})."
                ));
            }
            return PhishingVerdict::Clean;
        }

        // Layer 2c: brand impersonation & homograph skeleton
        let labels: Vec<&str> = host.split('.').filter(|l| !l.is_empty()).collect();
        if labels.len() < 2 {
            return PhishingVerdict::Clean;
        }
        let tld = *labels.last().unwrap();
        let reg_domain = format!("{}.{tld}", labels[labels.len() - 2]);
        let reg_label = labels[labels.len() - 2];
        let skel_reg = confusable_skeleton(reg_label);
        let sub_joined = if labels.len() > 2 {
            labels[..labels.len() - 2].join(".")
        } else {
            String::new()
        };
        let skel_sub = confusable_skeleton(&sub_joined);

        for &(brand, official_roots) in PROTECTED_BRANDS {
            if is_official_domain(&host, official_roots) {
                continue;
            }
            let skel_brand = confusable_skeleton(brand);
            // Subdomain spoofing: e.g. paypal.com.login.verify.evil.xyz
            if !sub_joined.is_empty()
                && (skel_sub.contains(&format!("{skel_brand}.com"))
                    || skel_sub.contains(&format!("{skel_brand}.es"))
                    || (labels.len() >= 4
                        && skel_sub.contains(&skel_brand)
                        && LOGIN_WORDS.iter().any(|w| skel_sub.contains(w) || skel_reg.contains(w))))
            {
                return PhishingVerdict::BrandImpersonation {
                    brand: brand.to_string(),
                    reason: format!("subdominio engañoso bajo «{reg_domain}»"),
                };
            }
            // Risky TLD + brand keyword directly in registrable label
            if RISKY_TLDS.contains(&tld) && skel_reg.contains(&skel_brand) {
                return PhishingVerdict::BrandImpersonation {
                    brand: brand.to_string(),
                    reason: format!("dominio «{reg_domain}» combina la marca con una extensión de alto riesgo (.{tld})"),
                };
            }
            // Typosquatting / homograph skeleton match on registrable label (e.g. paypa1, steamcommunlty, rnicrosoft)
            if brand.len() >= 6 {
                let exact_skel = skel_reg == skel_brand;
                let dist = levenshtein(&skel_reg, &skel_brand);
                let has_non_ascii_spoof = host.chars().any(|c| !c.is_ascii()) || host.contains("xn--");
                if (exact_skel && reg_label != brand)
                    || (dist == 1 && reg_label != brand && reg_label.len() >= brand.len().saturating_sub(1))
                    || (has_non_ascii_spoof && skel_reg.contains(&skel_brand))
                {
                    return PhishingVerdict::BrandImpersonation {
                        brand: brand.to_string(),
                        reason: format!("dominio muy similar al oficial («{reg_domain}»)"),
                    };
                }
            }
            // Compound phishing domains like `paypal-secure-login.com`
            if skel_reg.contains(&skel_brand)
                && reg_label.contains('-')
                && LOGIN_WORDS.iter().any(|w| skel_reg.contains(w))
            {
                return PhishingVerdict::BrandImpersonation {
                    brand: brand.to_string(),
                    reason: format!("dominio sospechoso de verificación de cuenta («{reg_domain}»)"),
                };
            }
        }

        PhishingVerdict::Clean
    }
}

fn normalize_host(raw: &str) -> String {
    let no_port = if raw.starts_with('[') {
        raw.split(']').next().unwrap_or(raw).trim_start_matches('[')
    } else {
        raw.split(':').next().unwrap_or(raw)
    };
    no_port.trim().trim_end_matches('.').to_lowercase()
}

fn is_official_domain(host: &str, roots: &[&str]) -> bool {
    roots
        .iter()
        .any(|r| host == *r || host.ends_with(&format!(".{r}")))
}

fn confusable_skeleton(s: &str) -> String {
    let pre = s.replace("rn", "m").replace("vv", "w").replace("cl", "d");
    let mut out = String::with_capacity(pre.len());
    for ch in pre.chars() {
        let mapped = match ch {
            '0' => 'o',
            '1' | 'l' | '!' | '|' => 'i',
            '3' => 'e',
            '4' => 'a',
            '5' => 's',
            '7' => 't',
            // Cyrillic & Greek common confusables
            '\u{0430}' | '\u{03B1}' => 'a',
            '\u{0435}' | '\u{03B5}' => 'e',
            '\u{043E}' | '\u{03BF}' => 'o',
            '\u{0440}' | '\u{03C1}' => 'p',
            '\u{0441}' => 'c',
            '\u{0443}' => 'y',
            '\u{0445}' => 'x',
            '\u{0456}' | '\u{03B9}' => 'i',
            '\u{043D}' | '\u{03BD}' => 'n',
            other => other,
        };
        out.push(mapped);
    }
    out
}

fn levenshtein(a: &str, b: &str) -> usize {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let (m, n) = (ac.len(), bc.len());
    if m.abs_diff(n) > 2 {
        return 3;
    }
    let mut prev: Vec<usize> = (0..=n).collect();
    let mut curr = vec![0usize; n + 1];
    for i in 1..=m {
        curr[0] = i;
        for j in 1..=n {
            let cost = if ac[i - 1] == bc[j - 1] { 0 } else { 1 };
            curr[j] = (prev[j] + 1)
                .min(curr[j - 1] + 1)
                .min(prev[j - 1] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_legitimate_official_domains_and_local() {
        let db = PhishingDb::default();
        for ok in [
            "https://www.paypal.com/signin",
            "https://github.com/yeosinn/zynkn",
            "https://docs.github.com/",
            "https://mail.google.com/",
            "https://store.steampowered.com/",
            "https://discord.com/app",
            "https://www.twitch.tv/",
            "http://localhost:3000/login",
            "http://127.0.0.1:8080/signin",
            "https://example.org/",
        ] {
            assert_eq!(db.check_url(ok), PhishingVerdict::Clean, "False positive on {ok}");
        }
    }

    #[test]
    fn catches_typosquats_homographs_and_url_tricks() {
        let db = PhishingDb::default();
        for bad in [
            "https://paypa1.com/login",
            "https://p\u{0430}ypal.com/signin",
            "https://rnicrosoft.com/auth",
            "https://steamcommunlty.com/trade",
            "https://discorcl.com/gift",
            "https://paypal.com@evil.xyz/login",
            "https://paypal.com.verify.login.evil.top/",
            "https://netflix-verify-account.com/",
            "https://amazon-update.xyz/",
            "http://185.220.101.4/login",
        ] {
            assert!(
                db.check_url(bad).is_blocked(),
                "Expected phishing block for {bad}"
            );
        }
    }

    #[test]
    fn compiles_and_queries_compact_hash_blocklist() {
        let dir = std::env::temp_dir().join(format!("zynkn-phish-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let feed = "# comment\nbad-login-demo.net\nsteal-crypto.org\n";
        let n = PhishingDb::compile_from_domain_text(&dir, feed).unwrap();
        assert_eq!(n, 2);
        let mut db = PhishingDb::load(&dir);
        assert!(matches!(
            db.check_url("https://sub.bad-login-demo.net/"),
            PhishingVerdict::BlocklistHit(_)
        ));
        db.allow_domain("sub.bad-login-demo.net", &dir);
        assert_eq!(
            db.check_url("https://sub.bad-login-demo.net/"),
            PhishingVerdict::Clean
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
