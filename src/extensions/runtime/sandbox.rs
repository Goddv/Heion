//! The host waits for a successful containment handshake before sending
//! the package, its saved state, or any data from an open page.
//!
//! Only the two anonymous pipes are needed for communication. The helper is
//! never allowed to invoke another executable or open a network connection.
#[cfg(all(
    target_os = "linux",
    target_endian = "little",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
mod linux;
#[cfg(all(
    target_os = "linux",
    target_endian = "little",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
pub(super) use linux::enter;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(super) use macos::{Child, enter, spawn};

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub(super) use windows::{Child, enter, spawn};

#[cfg(not(any(
    all(
        target_os = "linux",
        target_endian = "little",
        any(target_arch = "x86_64", target_arch = "aarch64")
    ),
    target_os = "windows",
    target_os = "macos"
)))]
pub(super) fn enter() -> Result<(), String> {
    Err("No extension sandbox is available for this platform".into())
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub(super) struct Child(std::process::Child);

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
impl Drop for Child {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub(super) fn spawn(
    exe: &std::ffi::OsStr,
) -> Result<(Child, std::process::ChildStdin, std::process::ChildStdout), String> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(exe);
    cmd.arg("--heion-webextension-host")
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // Unbundled development builds may depend on the local media SDK.
    if let Some(value) = std::env::var_os("LD_LIBRARY_PATH") {
        cmd.env("LD_LIBRARY_PATH", value);
    }
    let mut child = Child(cmd.spawn().map_err(|e| e.to_string())?);
    let input = child.0.stdin.take().ok_or("Missing extension input pipe")?;
    let output = child
        .0
        .stdout
        .take()
        .ok_or("Missing extension output pipe")?;
    Ok((child, input, output))
}

#[cfg(all(
    test,
    any(
        target_os = "macos",
        all(
            target_os = "linux",
            target_endian = "little",
            any(target_arch = "x86_64", target_arch = "aarch64")
        )
    )
))]
mod tests {
    use std::io::ErrorKind;
    use std::process::Command;

    #[test]
    fn os_restricts_extension_child() {
        // Re-enter only this test in an expendable process. Never apply
        // process-wide limits to the caller's test suite.
        const PROBE: &str = "HEION_EXTENSION_SANDBOX_TEST";
        if std::env::var_os(PROBE).is_none() {
            let status = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "extensions::runtime::sandbox::tests::os_restricts_extension_child",
                    "--nocapture",
                ])
                .env(PROBE, "1")
                .status()
                .unwrap();
            assert_eq!(status.code(), Some(42));
            return;
        }
        super::enter().unwrap();
        assert_eq!(
            std::fs::File::open("/etc/hosts").unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
        assert_eq!(
            std::net::TcpListener::bind("127.0.0.1:0")
                .unwrap_err()
                .kind(),
            ErrorKind::PermissionDenied
        );
        assert_eq!(
            Command::new("/usr/bin/true").status().unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
        std::process::exit(42);
    }
}
