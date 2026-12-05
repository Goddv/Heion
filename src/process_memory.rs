//! How much memory Heion is using, for the tab management page.
//!
//! The engine runs in Heion's own process, so this is pages and chrome
//! together: the footprint the system charges the process, as Activity
//! Monitor's "Memory" column shows it on macOS.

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
    /// Resident set size, from `/proc/self/statm`, in pages of 4 KiB.
    pub fn footprint() -> Option<u64> {
        let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
        let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
        Some(pages * 4096)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod imp {
    pub fn footprint() -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn reads_a_plausible_footprint() {
        let bytes = super::footprint().expect("the system reports a footprint");
        assert!(bytes > 1 << 20, "{bytes} bytes is too little for a process");
    }
}
