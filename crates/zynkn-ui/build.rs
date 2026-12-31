fn main() {
    #[cfg(target_os = "windows")]
    {
        let rc_path = std::path::Path::new("assets/zynkn.rc");
        let ico_path = std::path::Path::new("assets/zynkn.ico");
        println!("cargo::rerun-if-changed={}", rc_path.display());
        println!("cargo::rerun-if-changed={}", ico_path.display());

        let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR missing");
        let res_path = std::path::Path::new(&out_dir).join("zynkn.res");

        let rc_exe = find_rc_exe();
        if let Some(rc) = rc_exe {
            let status = std::process::Command::new(rc)
                .args([
                    "/nologo",
                    "/fo",
                    &res_path.to_string_lossy(),
                    &rc_path.to_string_lossy(),
                ])
                .status();
            if let Ok(s) = status {
                if s.success() && res_path.exists() {
                    println!("cargo::rustc-link-arg-bin=zynkn={}", res_path.display());
                } else {
                    println!("cargo::warning=rc.exe failed to compile assets/zynkn.rc");
                }
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn find_rc_exe() -> Option<std::path::PathBuf> {
    let kits = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let entries = std::fs::read_dir(kits).ok()?;
    let mut candidates: Vec<std::path::PathBuf> = entries
        .flatten()
        .map(|e| e.path().join("x64").join("rc.exe"))
        .filter(|p| p.exists())
        .collect();
    candidates.sort();
    candidates.pop()
}
