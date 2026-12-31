//! Seatbelt applies to the dedicated helper only. A fixed, deny-by-default
//! profile keeps extension data out of policy compilation. This legacy API
//! is deprecated by Apple. Fail closed if the OS no longer accepts it.
use std::ffi::{CStr, CString, OsStr, c_char, c_int};
use std::io::{PipeReader, PipeWriter};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::ptr::null_mut;

unsafe extern "C" {
    fn sandbox_init(profile: *const c_char, flags: u64, message: *mut *mut c_char) -> c_int;
    fn sandbox_free_error(message: *mut c_char);
}

pub(crate) fn enter() -> Result<(), String> {
    let policy = c"(version 1) (deny default)";
    let mut message = std::ptr::null_mut();
    // SAFETY: policy is a static C string and message receives the optional
    // owned error string. This is called once before any guest data is read.
    let result = unsafe { sandbox_init(policy.as_ptr(), 0, &mut message) };
    if result == 0 {
        return Ok(());
    }
    if message.is_null() {
        return Err("Cannot activate the macOS extension sandbox".into());
    }
    // SAFETY: sandbox_init returned a non-null C string with a matching
    // sandbox_free_error deallocator. Copy before releasing it exactly once.
    let reason = unsafe {
        let reason = CStr::from_ptr(message).to_string_lossy().into_owned();
        sandbox_free_error(message);
        reason
    };
    Err(reason)
}

pub(crate) struct Child(libc::pid_t);

impl Drop for Child {
    fn drop(&mut self) {
        // SAFETY: this PID came from a successful posix_spawn. Only this
        // owner reaps it. Wait even if the child has already exited.
        unsafe {
            libc::kill(self.0, libc::SIGKILL);
            while libc::waitpid(self.0, null_mut(), 0) < 0
                && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
            {
            }
        }
    }
}

fn check(code: c_int) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(std::io::Error::from_raw_os_error(code).to_string())
    }
}

struct Attributes(libc::posix_spawnattr_t);
impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: only constructed after successful initialization.
        unsafe { libc::posix_spawnattr_destroy(&mut self.0) };
    }
}

struct Actions(libc::posix_spawn_file_actions_t);
impl Drop for Actions {
    fn drop(&mut self) {
        // SAFETY: only constructed after successful initialization.
        unsafe { libc::posix_spawn_file_actions_destroy(&mut self.0) };
    }
}

pub(crate) fn spawn(exe: &OsStr) -> Result<(Child, PipeWriter, PipeReader), String> {
    let path = CString::new(exe.as_bytes()).map_err(|e| e.to_string())?;
    let argv = [
        path.as_ptr().cast_mut(),
        c"--heion-webextension-host".as_ptr().cast_mut(),
        null_mut(),
    ];
    // Unbundled builds can depend on the local media SDK. Keep all other
    // browser environment variables out of the helper.
    let fallback = std::env::var_os("DYLD_FALLBACK_LIBRARY_PATH")
        .map(|value| {
            let mut env = b"DYLD_FALLBACK_LIBRARY_PATH=".to_vec();
            env.extend_from_slice(value.as_bytes());
            CString::new(env)
        })
        .transpose()
        .map_err(|e| e.to_string())?;
    let env = [
        fallback
            .as_ref()
            .map_or(null_mut(), |v| v.as_ptr().cast_mut()),
        null_mut(),
    ];
    let (reader, input) = std::io::pipe().map_err(|e| e.to_string())?;
    let (output, writer) = std::io::pipe().map_err(|e| e.to_string())?;
    let mut pid = 0;
    // Seatbelt cannot revoke access to already-open files or sockets.
    // CLOEXEC_DEFAULT admits only the descriptors listed in these actions.
    // SAFETY: both opaque objects are initialized before use. The pipe ends,
    // paths and null-terminated pointer arrays live through posix_spawn.
    unsafe {
        let mut attrs = null_mut();
        check(libc::posix_spawnattr_init(&mut attrs))?;
        let mut attrs = Attributes(attrs);
        check(libc::posix_spawnattr_setflags(
            &mut attrs.0,
            libc::POSIX_SPAWN_CLOEXEC_DEFAULT as libc::c_short,
        ))?;
        let mut actions = null_mut();
        check(libc::posix_spawn_file_actions_init(&mut actions))?;
        let mut actions = Actions(actions);
        check(libc::posix_spawn_file_actions_adddup2(
            &mut actions.0,
            reader.as_raw_fd(),
            0,
        ))?;
        check(libc::posix_spawn_file_actions_adddup2(
            &mut actions.0,
            writer.as_raw_fd(),
            1,
        ))?;
        check(libc::posix_spawn_file_actions_addopen(
            &mut actions.0,
            2,
            c"/dev/null".as_ptr(),
            libc::O_WRONLY,
            0,
        ))?;
        check(libc::posix_spawn(
            &mut pid,
            path.as_ptr(),
            &actions.0,
            &attrs.0,
            argv.as_ptr(),
            env.as_ptr(),
        ))?;
    }
    Ok((Child(pid), input, output))
}
