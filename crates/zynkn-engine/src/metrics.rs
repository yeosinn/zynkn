//! Cross-platform process-tree memory metrics for ZynkN's live RAM HUD.

#[derive(Debug, Clone, Copy, Default)]
pub struct MemorySnapshot {
    pub ui_process_ram_mb: f64,
    pub total_tree_ram_mb: f64,
    pub process_count: usize,
}

#[cfg(target_os = "windows")]
pub fn sample_process_tree_memory() -> MemorySnapshot {
    use std::collections::{HashMap, HashSet};
    use std::mem::size_of;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX2};
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };

    unsafe fn private_working_set_mb(pid: u32) -> Option<f64> {
        let handle = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ,
                false,
                pid,
            )
            .or_else(|_| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid))
            .ok()?
        };
        let mut counters = PROCESS_MEMORY_COUNTERS_EX2::default();
        counters.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        let ok = unsafe {
            GetProcessMemoryInfo(
                handle,
                (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(),
                size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
            )
        };
        let _ = unsafe { CloseHandle(handle) };
        ok.ok()?;
        let bytes = if counters.PrivateWorkingSetSize > 0 {
            counters.PrivateWorkingSetSize
        } else {
            counters.WorkingSetSize
        };
        Some(bytes as f64 / (1024.0 * 1024.0))
    }

    let root_pid = unsafe { GetCurrentProcessId() };
    let ui_ram = unsafe { private_working_set_mb(root_pid) }.unwrap_or(0.0);

    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if let Ok(snap) = snapshot {
        let mut entry = PROCESSENTRY32W::default();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        if unsafe { Process32FirstW(snap, &mut entry) }.is_ok() {
            loop {
                children
                    .entry(entry.th32ParentProcessID)
                    .or_default()
                    .push(entry.th32ProcessID);
                if unsafe { Process32NextW(snap, &mut entry) }.is_err() {
                    break;
                }
            }
        }
        let _ = unsafe { CloseHandle(snap) };
    }

    let mut visited = HashSet::new();
    let mut stack = vec![root_pid];
    let mut total_ram = 0.0;
    let mut count = 0usize;

    while let Some(pid) = stack.pop() {
        if !visited.insert(pid) {
            continue;
        }
        if let Some(mb) = unsafe { private_working_set_mb(pid) } {
            total_ram += mb;
            count += 1;
        }
        if let Some(kids) = children.get(&pid) {
            for &kid in kids {
                stack.push(kid);
            }
        }
    }

    MemorySnapshot {
        ui_process_ram_mb: ui_ram,
        total_tree_ram_mb: total_ram,
        process_count: count,
    }
}

#[cfg(not(target_os = "windows"))]
pub fn sample_process_tree_memory() -> MemorySnapshot {
    MemorySnapshot::default()
}
