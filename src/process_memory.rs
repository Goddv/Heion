//! How much memory Heion is using, for the tab management page.
//!
//! The engine runs in Heion's own process, so this is pages and chrome
//! together. Use Activity Monitor's footprint on macOS, the resident set
//! on Linux and the working set on Windows. The latter two include shared pages.

/// The process's memory footprint in bytes, where the system will say.
pub fn footprint() -> Option<u64> {
    imp::footprint()
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::c_int;

    /// `struct rusage_info_v0` from `<sys/resource.h>`.
    #[repr(C)]
    #[derive(Default)]
    struct RusageInfoV0 {
        uuid: [u8; 16],
        user_time: u64,
        system_time: u64,
        pkg_idle_wkups: u64,
        interrupt_wkups: u64,
        pageins: u64,
        wired_size: u64,
        resident_size: u64,
        phys_footprint: u64,
        proc_start_abstime: u64,
        proc_exit_abstime: u64,
    }

    const RUSAGE_INFO_V0: c_int = 0;

    unsafe extern "C" {
        fn proc_pid_rusage(pid: c_int, flavor: c_int, buffer: *mut RusageInfoV0) -> c_int;
    }

    pub fn footprint() -> Option<u64> {
        let mut info = RusageInfoV0::default();
        let pid = c_int::try_from(std::process::id()).ok()?;
        // SAFETY: `info` is a live, writable `rusage_info_v0`, which is what
        // the V0 flavour fills, and nothing else holds it.
        let status = unsafe { proc_pid_rusage(pid, RUSAGE_INFO_V0, &mut info) };
        (status == 0).then_some(info.phys_footprint)
    }
}

#[cfg(target_os = "linux")]
mod imp {
    pub fn footprint() -> Option<u64> {
        super::linux_rss(&std::fs::read_to_string("/proc/self/status").ok()?)
    }
}

/// Linux reports VmRSS in KiB even on kernels with 16 or 64 KiB pages.
#[cfg(any(target_os = "linux", test))]
fn linux_rss(status: &str) -> Option<u64> {
    let rss = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))?;
    rss.trim()
        .strip_suffix("kB")?
        .trim_end()
        .parse::<u64>()
        .ok()?
        .checked_mul(1024)
}

#[cfg(target_os = "windows")]
mod imp {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::GetCurrentProcess;

    pub fn footprint() -> Option<u64> {
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let mut counters = PROCESS_MEMORY_COUNTERS {
            cb: size,
            ..Default::default()
        };
        // SAFETY: the current process pseudo-handle needs no close. The buffer
        // is writable for exactly the size passed and lives through the call.
        unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &raw mut counters, size) }.ok()?;
        Some(counters.WorkingSetSize as u64)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
mod imp {
    pub fn footprint() -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
    fn reads_a_plausible_footprint() {
        let bytes = super::footprint().expect("the system reports a footprint");
        assert!(bytes > 1 << 20, "{bytes} bytes is too little for a process");
    }

    #[test]
    fn linux_reads_resident_bytes_independently_of_page_size() {
        let status = "VmSize:\t  500000 kB\nVmRSS:\t    1536 kB\nRssAnon:\t  900 kB\n";
        assert_eq!(super::linux_rss(status), Some(1536 * 1024));
        for invalid in [
            "VmSize: 1 kB",
            "VmRSS: 4 MB",
            "VmRSS: 18446744073709551615 kB",
        ] {
            assert_eq!(super::linux_rss(invalid), None);
        }
    }
}
