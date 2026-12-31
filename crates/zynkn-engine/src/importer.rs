//! Browser data importer for ZynkN.
//! Supports automatic read-only import of bookmarks (with folders) and history from
//! Google Chrome, Perplexity Comet, Microsoft Edge, Brave, Opera, and Mozilla Firefox,
//! plus standard Netscape `bookmarks.html` files and RFC-4180 password CSV exports
//! (stored encrypted in ZynkN's local Windows DPAPI vault).
//!
//! Security note: We intentionally do NOT read or bypass App-Bound Encryption (`v20`)
//! cookies or `Login Data` databases. Password migration uses official browser CSV exports.

use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

const MAX_HISTORY_IMPORT: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserKind {
    Chrome,
    Comet,
    Edge,
    Brave,
    Opera,
    Firefox,
}

impl BrowserKind {
    pub fn display_brand(self) -> &'static str {
        match self {
            Self::Chrome => "Google Chrome",
            Self::Comet => "Comet",
            Self::Edge => "Microsoft Edge",
            Self::Brave => "Brave",
            Self::Opera => "Opera",
            Self::Firefox => "Mozilla Firefox",
        }
    }

    pub fn is_firefox(self) -> bool {
        matches!(self, Self::Firefox)
    }
}

#[derive(Debug, Clone)]
pub struct DetectedProfile {
    pub id: String,
    pub kind: BrowserKind,
    pub display_name: String,
    pub path: PathBuf,
    pub has_bookmarks: bool,
    pub has_history: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedBookmark {
    pub folder: Option<String>,
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedHistoryItem {
    pub title: String,
    pub url: String,
}

#[derive(Debug, Clone, Default)]
pub struct ImportBundle {
    pub bookmarks: Vec<ImportedBookmark>,
    pub history: Vec<ImportedHistoryItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CsvPasswordRow {
    pub site: String,
    pub username: String,
    pub password: String,
    pub notes: String,
}

/// Scans standard OS locations for installed Chromium/Comet/Firefox profiles.
pub fn detect_browser_profiles() -> Vec<DetectedProfile> {
    let mut out = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let local = PathBuf::from(local);
            scan_chromium_root(&mut out, BrowserKind::Chrome, &local.join("Google/Chrome/User Data"));
            scan_chromium_root(&mut out, BrowserKind::Comet, &local.join("Perplexity/Comet/User Data"));
            scan_chromium_root(&mut out, BrowserKind::Comet, &local.join("Comet/User Data"));
            scan_chromium_root(&mut out, BrowserKind::Edge, &local.join("Microsoft/Edge/User Data"));
            scan_chromium_root(
                &mut out,
                BrowserKind::Brave,
                &local.join("BraveSoftware/Brave-Browser/User Data"),
            );
        }
        if let Ok(roaming) = std::env::var("APPDATA") {
            let roaming = PathBuf::from(roaming);
            scan_single_chromium_dir(
                &mut out,
                BrowserKind::Opera,
                "Opera",
                &roaming.join("Opera Software/Opera Stable"),
            );
            scan_single_chromium_dir(
                &mut out,
                BrowserKind::Opera,
                "Opera GX",
                &roaming.join("Opera Software/Opera GX Stable"),
            );
            scan_firefox_root(&mut out, &roaming.join("Mozilla/Firefox/Profiles"));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(home) = std::env::var("HOME") {
            let home = PathBuf::from(home);
            scan_chromium_root(&mut out, BrowserKind::Chrome, &home.join(".config/google-chrome"));
            scan_chromium_root(&mut out, BrowserKind::Brave, &home.join(".config/BraveSoftware/Brave-Browser"));
            scan_firefox_root(&mut out, &home.join(".mozilla/firefox"));
        }
    }
    out
}

fn scan_chromium_root(out: &mut Vec<DetectedProfile>, kind: BrowserKind, root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let mut dirs: Vec<(String, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "Default" || name.starts_with("Profile ") {
            dirs.push((name, p));
        }
    }
    dirs.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, p) in dirs {
        let label = format!("{} ({name})", kind.display_brand());
        scan_single_chromium_dir(out, kind, &label, &p);
    }
}

fn scan_single_chromium_dir(
    out: &mut Vec<DetectedProfile>,
    kind: BrowserKind,
    display_name: &str,
    dir: &Path,
) {
    if !dir.is_dir() {
        return;
    }
    let has_bookmarks = dir.join("Bookmarks").is_file();
    let has_history = dir.join("History").is_file();
    if !has_bookmarks && !has_history {
        return;
    }
    let id = format!("{}-{}", kind.display_brand(), dir.to_string_lossy());
    if out.iter().any(|p| p.id == id) {
        return;
    }
    out.push(DetectedProfile {
        id,
        kind,
        display_name: display_name.to_string(),
        path: dir.to_path_buf(),
        has_bookmarks,
        has_history,
    });
}

fn scan_firefox_root(out: &mut Vec<DetectedProfile>, root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let places = p.join("places.sqlite");
        if places.is_file() {
            let name = entry.file_name().to_string_lossy().into_owned();
            found.push((name, p));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, p) in found {
        let short = name.split('.').nth(1).unwrap_or(&name);
        out.push(DetectedProfile {
            id: format!("Firefox-{}", p.to_string_lossy()),
            kind: BrowserKind::Firefox,
            display_name: format!("Firefox ({short})"),
            path: p,
            has_bookmarks: true,
            has_history: true,
        });
    }
}

/// Imports bookmarks and/or history from a detected browser profile without modifying it.
pub fn import_from_profile(
    profile: &DetectedProfile,
    want_bookmarks: bool,
    want_history: bool,
) -> Result<ImportBundle> {
    let mut bundle = ImportBundle::default();
    if profile.kind.is_firefox() {
        let places = profile.path.join("places.sqlite");
        if !places.is_file() {
            bail!("No se encontró places.sqlite en {}", profile.path.display());
        }
        let snap = snapshot_sqlite_file(&places)?;
        let res = read_firefox_places(&snap.path, want_bookmarks, want_history);
        drop(snap);
        bundle = res?;
    } else {
        if want_bookmarks {
            let bm_path = profile.path.join("Bookmarks");
            if bm_path.is_file() {
                let raw = std::fs::read_to_string(&bm_path)
                    .with_context(|| format!("No se pudo leer {}", bm_path.display()))?;
                bundle.bookmarks = parse_chromium_bookmarks_json(&raw)?;
            }
        }
        if want_history {
            let hist_path = profile.path.join("History");
            if hist_path.is_file() {
                let snap = snapshot_sqlite_file(&hist_path)?;
                let res = read_chromium_history(&snap.path);
                drop(snap);
                bundle.history = res?;
            }
        }
    }
    Ok(bundle)
}

/// Parses Chromium / Comet / Edge / Brave / Opera JSON `Bookmarks` file content.
pub fn parse_chromium_bookmarks_json(raw: &str) -> Result<Vec<ImportedBookmark>> {
    let val: Value = serde_json::from_str(raw).context("Formato de Bookmarks JSON no válido")?;
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    if let Some(roots) = val.get("roots").and_then(Value::as_object) {
        for (key, node) in roots {
            let root_prefix = match key.as_str() {
                "bookmark_bar" => None,
                "other" => Some("Otros marcadores".to_string()),
                "synced" => Some("Sincronizados".to_string()),
                _ => continue,
            };
            walk_chromium_bm_node(node, root_prefix.as_deref(), &mut out, &mut seen);
        }
    }
    Ok(out)
}

fn walk_chromium_bm_node(
    node: &Value,
    folder: Option<&str>,
    out: &mut Vec<ImportedBookmark>,
    seen: &mut HashSet<String>,
) {
    let kind = node.get("type").and_then(Value::as_str).unwrap_or("");
    if kind == "url" {
        let Some(url) = node.get("url").and_then(Value::as_str) else {
            return;
        };
        if !is_http_url(url) || !seen.insert(url.to_string()) {
            return;
        }
        let title = node
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(url)
            .to_string();
        out.push(ImportedBookmark {
            folder: folder.map(str::to_string),
            title,
            url: url.to_string(),
        });
        return;
    }

    if let Some(children) = node.get("children").and_then(Value::as_array) {
        let node_name = node
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        let next_folder = if is_generic_root_name(node_name) || node_name.is_empty() {
            folder.map(str::to_string)
        } else if let Some(parent) = folder {
            Some(format!("{parent} / {node_name}"))
        } else {
            Some(node_name.to_string())
        };
        for child in children {
            walk_chromium_bm_node(child, next_folder.as_deref(), out, seen);
        }
    }
}

fn is_generic_root_name(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    matches!(
        l.as_str(),
        "bookmarks bar"
            | "barra de marcadores"
            | "other bookmarks"
            | "otros marcadores"
            | "mobile bookmarks"
            | "marcadores del móvil"
            | "favorites bar"
            | "barra de favoritos"
            | "bookmarks"
            | "marcadores"
    )
}

/// Parses a Netscape `bookmarks.html` export (supported by Chrome, Comet, Firefox, Edge, Safari).
pub fn parse_bookmarks_html(html: &str) -> Vec<ImportedBookmark> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut folder_stack: Vec<String> = Vec::new();
    let mut pending_folder: Option<String> = None;

    for raw_line in html.lines() {
        let line = raw_line.trim();
        let upper = line.to_ascii_uppercase();

        if upper.contains("<DL>") || upper.starts_with("<DL ") {
            if let Some(f) = pending_folder.take() {
                folder_stack.push(f);
            }
            continue;
        }
        if upper.contains("</DL>") {
            pending_folder = None;
            if !folder_stack.is_empty() {
                folder_stack.pop();
            }
            continue;
        }
        if let Some(name) = extract_tag_inner_ci(line, "H3") {
            let decoded = decode_html_entities(name.trim());
            if !decoded.is_empty() && !is_generic_root_name(&decoded) {
                pending_folder = Some(decoded);
            } else {
                pending_folder = None;
            }
            continue;
        }
        if let Some(href) = extract_attr_ci(line, "HREF") {
            let url = decode_html_entities(href.trim());
            if !is_http_url(&url) || !seen.insert(url.clone()) {
                continue;
            }
            let title = extract_tag_inner_ci(line, "A")
                .map(|t| decode_html_entities(t.trim()))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| url.clone());
            let folder = if folder_stack.is_empty() {
                None
            } else {
                Some(folder_stack.join(" / "))
            };
            out.push(ImportedBookmark { folder, title, url });
        }
    }
    out
}

/// Parses an exported password CSV from Chrome/Comet/Edge/Brave, Firefox, or Bitwarden.
pub fn parse_passwords_csv(raw: &str) -> Result<Vec<CsvPasswordRow>> {
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    let rows = parse_rfc4180_csv(raw);
    if rows.is_empty() {
        bail!("El archivo CSV está vacío.");
    }
    let headers: Vec<String> = rows[0]
        .iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    let find_col = |names: &[&str]| -> Option<usize> {
        headers.iter().position(|h| names.contains(&h.as_str()))
    };

    let url_col = find_col(&["url", "login_uri", "website", "uri", "origin"]);
    let name_col = find_col(&["name", "title"]);
    let user_col = find_col(&["username", "login_username", "user", "email"]);
    let pass_col = find_col(&["password", "login_password", "pass"]);
    let note_col = find_col(&["note", "notes", "extra"]);

    let Some(pass_idx) = pass_col else {
        bail!("No se encontró la columna de contraseña (password / login_password) en el CSV.");
    };

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for r in rows.iter().skip(1) {
        let get = |idx: Option<usize>| -> String {
            idx.and_then(|i| r.get(i))
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };
        let password = r
            .get(pass_idx)
            .map(|s| s.to_string())
            .unwrap_or_default();
        if password.is_empty() {
            continue;
        }
        let raw_url = get(url_col);
        let raw_name = get(name_col);
        let site = if !raw_url.is_empty() {
            raw_url
        } else if !raw_name.is_empty() {
            raw_name
        } else {
            continue;
        };
        let username = get(user_col);
        let notes = get(note_col);
        let dedupe_key = (site.to_lowercase(), username.to_lowercase(), password.clone());
        if !seen.insert(dedupe_key) {
            continue;
        }
        out.push(CsvPasswordRow {
            site,
            username,
            password,
            notes,
        });
    }
    Ok(out)
}

fn parse_rfc4180_csv(input: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' if field.is_empty() => in_quotes = true,
                ',' => {
                    row.push(std::mem::take(&mut field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(std::mem::take(&mut field));
                    if row.iter().any(|s| !s.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    if row.iter().any(|s| !s.is_empty()) {
                        rows.push(std::mem::take(&mut row));
                    } else {
                        row.clear();
                    }
                }
                _ => field.push(c),
            }
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if row.iter().any(|s| !s.is_empty()) {
            rows.push(row);
        }
    }
    rows
}

fn is_http_url(url: &str) -> bool {
    let l = url.trim().to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://")
}

fn extract_attr_ci<'a>(line: &'a str, attr: &str) -> Option<&'a str> {
    let upper = line.to_ascii_uppercase();
    let needle = format!("{attr}=\"");
    let start = upper.find(&needle)? + needle.len();
    let rest = &line[start..];
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn extract_tag_inner_ci<'a>(line: &'a str, tag: &str) -> Option<&'a str> {
    let upper = line.to_ascii_uppercase();
    let open = format!("<{tag}");
    let open_pos = upper.find(&open)?;
    let after_gt = upper[open_pos..].find('>')? + open_pos + 1;
    let close = format!("</{tag}>");
    let close_pos = upper[after_gt..].find(&close)? + after_gt;
    Some(&line[after_gt..close_pos])
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
}

struct TempSqliteSnapshot {
    path: PathBuf,
    sidecars: Vec<PathBuf>,
}

impl Drop for TempSqliteSnapshot {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        for p in &self.sidecars {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn snapshot_sqlite_file(src: &Path) -> Result<TempSqliteSnapshot> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let base = std::env::temp_dir().join(format!("zynkn_imp_{}_{nanos}.sqlite", std::process::id()));
    std::fs::copy(src, &base)
        .with_context(|| format!("No se pudo copiar {} (¿bloqueado?)", src.display()))?;
    let mut sidecars = Vec::new();
    for ext in ["-wal", "-shm"] {
        let s = PathBuf::from(format!("{}{}", src.display(), ext));
        if s.is_file() {
            let dst = PathBuf::from(format!("{}{}", base.display(), ext));
            if std::fs::copy(&s, &dst).is_ok() {
                sidecars.push(dst);
            }
        }
    }
    Ok(TempSqliteSnapshot {
        path: base,
        sidecars,
    })
}

#[cfg(target_os = "windows")]
mod winsqlite {
    use anyhow::{Result, bail};
    use std::ffi::{CStr, CString, c_char, c_int, c_void};
    use std::path::Path;
    use windows::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::core::{PCSTR, w};

    const SQLITE_OK: c_int = 0;
    const SQLITE_ROW: c_int = 100;
    const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;

    type OpenV2Fn = unsafe extern "system" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
    type CloseFn = unsafe extern "system" fn(*mut c_void) -> c_int;
    type PrepareV2Fn = unsafe extern "system" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;
    type StepFn = unsafe extern "system" fn(*mut c_void) -> c_int;
    type FinalizeFn = unsafe extern "system" fn(*mut c_void) -> c_int;
    type ColumnTextFn = unsafe extern "system" fn(*mut c_void, c_int) -> *const c_char;
    type ColumnInt64Fn = unsafe extern "system" fn(*mut c_void, c_int) -> i64;

    pub struct SqliteDb {
        module: HMODULE,
        db: *mut c_void,
        close: CloseFn,
        prepare_v2: PrepareV2Fn,
        step: StepFn,
        finalize: FinalizeFn,
        column_text: ColumnTextFn,
        column_int64: ColumnInt64Fn,
    }

    impl SqliteDb {
        pub fn open_readonly(path: &Path) -> Result<Self> {
            unsafe {
                let module = LoadLibraryW(w!("winsqlite3.dll"))
                    .map_err(|e| anyhow::anyhow!("winsqlite3.dll no disponible: {e}"))?;
                macro_rules! load_sym {
                    ($name:expr, $ty:ty) => {{
                        match GetProcAddress(module, PCSTR($name.as_ptr())) {
                            Some(f) => std::mem::transmute::<_, $ty>(f),
                            None => {
                                let _ = FreeLibrary(module);
                                bail!("Falta símbolo SQLite");
                            }
                        }
                    }};
                }
                let open_v2: OpenV2Fn = load_sym!(b"sqlite3_open_v2\0", OpenV2Fn);
                let close: CloseFn = load_sym!(b"sqlite3_close\0", CloseFn);
                let prepare_v2: PrepareV2Fn = load_sym!(b"sqlite3_prepare_v2\0", PrepareV2Fn);
                let step: StepFn = load_sym!(b"sqlite3_step\0", StepFn);
                let finalize: FinalizeFn = load_sym!(b"sqlite3_finalize\0", FinalizeFn);
                let column_text: ColumnTextFn = load_sym!(b"sqlite3_column_text\0", ColumnTextFn);
                let column_int64: ColumnInt64Fn = load_sym!(b"sqlite3_column_int64\0", ColumnInt64Fn);

                let c_path = CString::new(path.to_string_lossy().as_bytes())?;
                let mut db: *mut c_void = std::ptr::null_mut();
                let rc = open_v2(c_path.as_ptr(), &mut db, SQLITE_OPEN_READONLY, std::ptr::null());
                if rc != SQLITE_OK || db.is_null() {
                    if !db.is_null() {
                        let _ = close(db);
                    }
                    let _ = FreeLibrary(module);
                    bail!("sqlite3_open_v2 falló (código {rc})");
                }
                Ok(Self {
                    module,
                    db,
                    close,
                    prepare_v2,
                    step,
                    finalize,
                    column_text,
                    column_int64,
                })
            }
        }

        pub fn query_rows<F>(&self, sql: &str, mut on_row: F) -> Result<()>
        where
            F: FnMut(&RowReader<'_>),
        {
            let c_sql = CString::new(sql)?;
            let mut stmt: *mut c_void = std::ptr::null_mut();
            unsafe {
                let rc = (self.prepare_v2)(self.db, c_sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut());
                if rc != SQLITE_OK || stmt.is_null() {
                    bail!("sqlite3_prepare_v2 falló (código {rc})");
                }
                while (self.step)(stmt) == SQLITE_ROW {
                    let reader = RowReader {
                        db: self,
                        stmt,
                    };
                    on_row(&reader);
                }
                let _ = (self.finalize)(stmt);
            }
            Ok(())
        }
    }

    pub struct RowReader<'a> {
        db: &'a SqliteDb,
        stmt: *mut c_void,
    }

    impl RowReader<'_> {
        pub fn text(&self, col: c_int) -> String {
            unsafe {
                let ptr = (self.db.column_text)(self.stmt, col);
                if ptr.is_null() {
                    String::new()
                } else {
                    CStr::from_ptr(ptr).to_string_lossy().into_owned()
                }
            }
        }

        pub fn int64(&self, col: c_int) -> i64 {
            unsafe { (self.db.column_int64)(self.stmt, col) }
        }
    }

    impl Drop for SqliteDb {
        fn drop(&mut self) {
            unsafe {
                let _ = (self.close)(self.db);
                let _ = FreeLibrary(self.module);
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn read_chromium_history(db_path: &Path) -> Result<Vec<ImportedHistoryItem>> {
    let db = winsqlite::SqliteDb::open_readonly(db_path)?;
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let sql = format!(
        "SELECT url, COALESCE(title, '') FROM urls WHERE url LIKE 'http%' ORDER BY last_visit_time DESC LIMIT {MAX_HISTORY_IMPORT}"
    );
    db.query_rows(&sql, |row| {
        let url = row.text(0);
        if is_http_url(&url) && seen.insert(url.clone()) {
            let title = row.text(1);
            items.push(ImportedHistoryItem {
                title: if title.trim().is_empty() {
                    url.clone()
                } else {
                    title
                },
                url,
            });
        }
    })?;
    Ok(items)
}

#[cfg(not(target_os = "windows"))]
fn read_chromium_history(_db_path: &Path) -> Result<Vec<ImportedHistoryItem>> {
    Ok(Vec::new())
}

#[cfg(target_os = "windows")]
fn read_firefox_places(
    db_path: &Path,
    want_bookmarks: bool,
    want_history: bool,
) -> Result<ImportBundle> {
    let db = winsqlite::SqliteDb::open_readonly(db_path)?;
    let mut bundle = ImportBundle::default();

    if want_bookmarks {
        let mut folders: HashMap<i64, (i64, String)> = HashMap::new();
        db.query_rows(
            "SELECT id, parent, COALESCE(title, '') FROM moz_bookmarks WHERE type = 2",
            |row| {
                let id = row.int64(0);
                let parent = row.int64(1);
                let title = row.text(2).trim().to_string();
                folders.insert(id, (parent, title));
            },
        )?;
        let resolve_folder = |mut pid: i64| -> Option<String> {
            let mut parts = Vec::new();
            let mut guard = 0;
            while let Some((next_p, title)) = folders.get(&pid) {
                guard += 1;
                if guard > 12 {
                    break;
                }
                let lower = title.to_ascii_lowercase();
                if !title.is_empty()
                    && !matches!(
                        lower.as_str(),
                        "root" | "menu" | "toolbar" | "tags" | "unfiled" | "mobile"
                    )
                    && !is_generic_root_name(title)
                {
                    parts.push(title.clone());
                }
                if *next_p == pid || *next_p <= 1 {
                    break;
                }
                pid = *next_p;
            }
            if parts.is_empty() {
                None
            } else {
                parts.reverse();
                Some(parts.join(" / "))
            }
        };

        let mut seen = HashSet::new();
        db.query_rows(
            "SELECT b.parent, COALESCE(b.title, ''), p.url FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id WHERE b.type = 1 AND p.url LIKE 'http%'",
            |row| {
                let url = row.text(2);
                if !is_http_url(&url) || !seen.insert(url.clone()) {
                    return;
                }
                let title = row.text(1).trim().to_string();
                let folder = resolve_folder(row.int64(0));
                bundle.bookmarks.push(ImportedBookmark {
                    folder,
                    title: if title.is_empty() { url.clone() } else { title },
                    url,
                });
            },
        )?;
    }

    if want_history {
        let mut seen = HashSet::new();
        let sql = format!(
            "SELECT url, COALESCE(title, '') FROM moz_places WHERE url LIKE 'http%' AND visit_count > 0 ORDER BY last_visit_date DESC LIMIT {MAX_HISTORY_IMPORT}"
        );
        db.query_rows(&sql, |row| {
            let url = row.text(0);
            if is_http_url(&url) && seen.insert(url.clone()) {
                let title = row.text(1).trim().to_string();
                bundle.history.push(ImportedHistoryItem {
                    title: if title.is_empty() { url.clone() } else { title },
                    url,
                });
            }
        })?;
    }

    Ok(bundle)
}

#[cfg(not(target_os = "windows"))]
fn read_firefox_places(
    _db_path: &Path,
    _want_bookmarks: bool,
    _want_history: bool,
) -> Result<ImportBundle> {
    Ok(ImportBundle::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chromium_bookmarks_json_with_folders() {
        let sample = r#"{
            "roots": {
                "bookmark_bar": {
                    "type": "folder",
                    "name": "Bookmarks Bar",
                    "children": [
                        { "type": "url", "name": "GitHub", "url": "https://github.com/" },
                        {
                            "type": "folder",
                            "name": "Dev",
                            "children": [
                                { "type": "url", "name": "Rust", "url": "https://www.rust-lang.org/" },
                                { "type": "url", "name": "Skip", "url": "chrome://settings" }
                            ]
                        }
                    ]
                },
                "other": {
                    "type": "folder",
                    "name": "Other Bookmarks",
                    "children": [
                        { "type": "url", "name": "Twitch", "url": "https://www.twitch.tv/" }
                    ]
                }
            }
        }"#;
        let items = parse_chromium_bookmarks_json(sample).unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].folder, None);
        assert_eq!(items[0].title, "GitHub");
        assert_eq!(items[1].folder.as_deref(), Some("Dev"));
        assert_eq!(items[1].url, "https://www.rust-lang.org/");
        assert_eq!(items[2].folder.as_deref(), Some("Otros marcadores"));
    }

    #[test]
    fn parses_netscape_bookmarks_html() {
        let html = r#"
<!DOCTYPE NETSCAPE-Bookmark-file-1>
<DL><p>
    <DT><H3>Bookmarks Bar</H3>
    <DL><p>
        <DT><A HREF="https://github.com/?a=1&amp;b=2">GitHub &amp; Code</A>
        <DT><H3>Streaming</H3>
        <DL><p>
            <DT><A HREF="https://www.twitch.tv/">Twitch</A>
        </DL><p>
    </DL><p>
</DL><p>
"#;
        let items = parse_bookmarks_html(html);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].folder, None);
        assert_eq!(items[0].title, "GitHub & Code");
        assert_eq!(items[0].url, "https://github.com/?a=1&b=2");
        assert_eq!(items[1].folder.as_deref(), Some("Streaming"));
    }

    #[test]
    fn parses_chrome_and_firefox_password_csvs() {
        let chrome = "\u{feff}name,url,username,password,note\nGitHub,https://github.com,jordi,\"pa,ss\"\"word!\",\"dev key\"\nEmpty,https://x.com,u,,n\n";
        let rows = parse_passwords_csv(chrome).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].site, "https://github.com");
        assert_eq!(rows[0].username, "jordi");
        assert_eq!(rows[0].password, "pa,ss\"word!");
        assert_eq!(rows[0].notes, "dev key");

        let ff = "\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\"\n\"https://twitch.tv\",\"moon\",\"s3cr3t!\",\"\",\"https://twitch.tv\"\n";
        let ff_rows = parse_passwords_csv(ff).unwrap();
        assert_eq!(ff_rows.len(), 1);
        assert_eq!(ff_rows[0].site, "https://twitch.tv");
        assert_eq!(ff_rows[0].username, "moon");
        assert_eq!(ff_rows[0].password, "s3cr3t!");
    }
}
