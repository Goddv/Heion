//! Standalone Windows entry point. An AppContainer cannot depend on the
//! browser's app-local media DLLs when run from a portable installation.
// Do not allocate a console under a restricted token. The supervisor passes
// both standard streams explicitly with STARTF_USESTDHANDLES.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() -> Result<(), String> {
    if std::env::args_os().nth(1).as_deref()
        != Some(std::ffi::OsStr::new("--heion-webextension-host"))
    {
        return Err("This helper is launched by Heion.".into());
    }
    enter()?;
    heion_extension_host::pipe::serve()
}

// Other platforms use the browser executable with their own sandbox entry.
#[cfg(not(windows))]
fn main() -> std::process::ExitCode {
    std::process::ExitCode::FAILURE
}

#[cfg(windows)]
fn enter() -> Result<(), String> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr::null_mut;
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_QUERY, TokenIsAppContainer};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    // Refuse the helper switch when invoked directly without containment.
    let mut raw = null_mut();
    // SAFETY: the pseudo-handle is current and raw points to writable storage.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw) } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    // SAFETY: OpenProcessToken succeeded and transferred an owned handle.
    let token = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut container: u32 = 0;
    let mut written = 0;
    // SAFETY: TokenIsAppContainer returns a DWORD in the supplied buffer.
    let success = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenIsAppContainer,
            (&raw mut container).cast(),
            size_of::<u32>() as u32,
            &mut written,
        )
    };
    if success == 0 || container == 0 {
        return Err("Missing AppContainer token".into());
    }
    Ok(())
}
