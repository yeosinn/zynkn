//! Native Win32 COM file & folder dialogs (`IFileOpenDialog`), replacing child `powershell.exe`
//! spawns for instant response, zero console flashes, and cleaner antivirus heuristics.

#[cfg(target_os = "windows")]
pub fn pick_file_native(title: &str, filter_label: &str, filter_spec: &str) -> Result<String, String> {
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    };
    use windows::core::{HSTRING, PCWSTR};

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("No se pudo abrir el selector nativo: {e}"))?;
        let opts = dialog.GetOptions().unwrap_or_default();
        let _ = dialog.SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST);
        let _ = dialog.SetTitle(&HSTRING::from(title));
        let lbl_w = to_wide(filter_label);
        let spec_w = to_wide(filter_spec);
        let specs = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(lbl_w.as_ptr()),
            pszSpec: PCWSTR(spec_w.as_ptr()),
        }];
        let _ = dialog.SetFileTypes(&specs);
        if dialog.Show(None).is_err() {
            return Err("CANCELLED".to_string());
        }
        let item = dialog.GetResult().map_err(|_| "CANCELLED".to_string())?;
        let pwstr = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|e| format!("No se pudo leer la ruta: {e}"))?;
        let path = pwstr.to_string().map_err(|e| e.to_string());
        CoTaskMemFree(Some(pwstr.0.cast()));
        let p = path?;
        if p.trim().is_empty() {
            Err("CANCELLED".to_string())
        } else {
            Ok(p)
        }
    }
}

#[cfg(target_os = "windows")]
pub fn pick_folder_native(title: &str, initial_dir: Option<&str>) -> Result<String, String> {
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree,
    };
    use windows::Win32::UI::Shell::{
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem,
        SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
    };
    use windows::core::HSTRING;

    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
                .map_err(|e| format!("No se pudo abrir el selector de carpeta: {e}"))?;
        let opts = dialog.GetOptions().unwrap_or_default();
        let _ = dialog.SetOptions(opts | FOS_FORCEFILESYSTEM | FOS_PICKFOLDERS);
        let _ = dialog.SetTitle(&HSTRING::from(title));
        if let Some(dir) = initial_dir.map(str::trim).filter(|d| !d.is_empty()) {
            if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(dir), None) {
                let _ = dialog.SetFolder(&item);
            }
        }
        if dialog.Show(None).is_err() {
            return Err("CANCELLED".to_string());
        }
        let item = dialog.GetResult().map_err(|_| "CANCELLED".to_string())?;
        let pwstr = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|e| format!("No se pudo leer la carpeta: {e}"))?;
        let path = pwstr.to_string().map_err(|e| e.to_string());
        CoTaskMemFree(Some(pwstr.0.cast()));
        let p = path?;
        if p.trim().is_empty() {
            Err("CANCELLED".to_string())
        } else {
            Ok(p)
        }
    }
}

#[cfg(not(target_os = "windows"))]
pub fn pick_file_native(
    _title: &str,
    _filter_label: &str,
    _filter_spec: &str,
) -> Result<String, String> {
    Err("CANCELLED".to_string())
}

#[cfg(not(target_os = "windows"))]
pub fn pick_folder_native(_title: &str, _initial_dir: Option<&str>) -> Result<String, String> {
    Err("CANCELLED".to_string())
}
