//! Process memory (working set) for metrics and benchmarks.

/// Returns (current, peak) resident memory in bytes, when the platform exposes it.
#[cfg(windows)]
pub fn process_memory() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    // SAFETY: we pass a correctly sized, zeroed struct owned by this frame.
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) != 0 {
            Some((c.WorkingSetSize as u64, c.PeakWorkingSetSize as u64))
        } else {
            None
        }
    }
}

#[cfg(target_os = "linux")]
pub fn process_memory() -> Option<(u64, u64)> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let field = |k: &str| -> Option<u64> {
        s.lines()
            .find(|l| l.starts_with(k))
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|v| v.parse::<u64>().ok())
            .map(|kb| kb * 1024)
    };
    Some((field("VmRSS:")?, field("VmHWM:")?))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn process_memory() -> Option<(u64, u64)> {
    None
}
