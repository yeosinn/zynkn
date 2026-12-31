//! Embeds `assets/zynkn.ico` into `zynkn.exe` on Windows using Windows SDK `rc.exe`.
//! Zero external build-dependency crates needed.

fn main() {
    println!("cargo:rerun-if-changed=assets/zynkn.rc");
    println!("cargo:rerun-if-changed=assets/zynkn.ico");

    #[cfg(target_os = "windows")]
    embed_windows_icon();
}

#[cfg(target_os = "windows")]
fn embed_windows_icon() {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    let manifest_dir = match std::env::var_os("CARGO_MANIFEST_DIR") {
        Some(d) => PathBuf::from(d),
        None => return,
    };
    let out_dir = match std::env::var_os("OUT_DIR") {
        Some(d) => PathBuf::from(d),
        None => return,
    };

    let rc_file = manifest_dir.join("assets").join("zynkn.rc");
    let ico_file = manifest_dir.join("assets").join("zynkn.ico");
    if !rc_file.exists() || !ico_file.exists() {
        println!("cargo:warning=zynkn.rc or zynkn.ico missing; exe icon not embedded");
        return;
    }

    let Some(rc_exe) = find_rc_exe() else {
        println!("cargo:warning=Windows SDK rc.exe not found; exe icon not embedded");
        return;
    };

    let res_file = out_dir.join("zynkn.res");
    let status = Command::new(rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&res_file)
        .arg(&rc_file)
        .status();

    match status {
        Ok(st) if st.success() && Path::new(&res_file).exists() => {
            println!("cargo:rustc-link-arg-bins={}", res_file.display());
        }
        Ok(st) => {
            println!("cargo:warning=rc.exe exited with status {st}; exe icon not embedded");
        }
        Err(err) => {
            println!("cargo:warning=failed to run rc.exe: {err}");
        }
    }
}

#[cfg(target_os = "windows")]
fn find_rc_exe() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;

    if let Ok(out) = std::process::Command::new("where.exe").arg("rc.exe").output() {
        if out.status.success() {
            if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(line.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }

    let kits_bin = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let entries = std::fs::read_dir(kits_bin).ok()?;
    let mut candidates: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path().join("x64").join("rc.exe"))
        .filter(|p| p.exists())
        .collect();
    candidates.sort();
    candidates.pop()
}
