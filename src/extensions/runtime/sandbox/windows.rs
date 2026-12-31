//! Create the worker with an AppContainer token, no capabilities, no child
//! processes and an explicit inheritance list. The executable and its DLLs
//! must be readable by the container. Never loosen the installation's ACLs.
//!
//! https://learn.microsoft.com/windows/win32/secauthz/implementing-an-appcontainer
use std::ffi::OsStr;
use std::io::{PipeReader, PipeWriter};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{from_ref, null, null_mut};

use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation, TRUE};
use windows_sys::Win32::Security::Isolation::{
    CreateAppContainerProfile, DeleteAppContainerProfile,
};
use windows_sys::Win32::Security::{FreeSid, PSID, SECURITY_CAPABILITIES};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessW, DeleteProcThreadAttributeList,
    EXTENDED_STARTUPINFO_PRESENT, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
    PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
    PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, PROCESS_INFORMATION, STARTF_USESTDHANDLES,
    STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
};

fn last_error() -> String {
    std::io::Error::last_os_error().to_string()
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

struct Profile {
    name: Vec<u16>,
    sid: PSID,
}

impl Profile {
    fn create() -> Result<Self, String> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        // Give every process a private object namespace, even on restart.
        // On name collision, never reuse or remove a preexisting profile.
        let name = wide(OsStr::new(&format!(
            "Heion.Ext.{}.{:x}.{}",
            std::process::id(),
            super::super::now_ms(),
            NEXT.fetch_add(1, Ordering::Relaxed),
        )));
        let mut sid = null_mut();
        // SAFETY: name is a terminated UTF-16 string. No capability array
        // is supplied. The SID is owned by Profile only after success.
        let result = unsafe {
            CreateAppContainerProfile(
                name.as_ptr(),
                name.as_ptr(),
                name.as_ptr(),
                null(),
                0,
                &mut sid,
            )
        };
        if result < 0 {
            return Err(format!("Cannot create AppContainer ({result:#x})"));
        }
        Ok(Self { name, sid })
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        // SAFETY: only resources returned by successful creation are freed.
        unsafe {
            FreeSid(self.sid);
            DeleteAppContainerProfile(self.name.as_ptr());
        }
    }
}

struct Attributes(Vec<usize>);

impl Attributes {
    fn new() -> Result<Self, String> {
        const COUNT: u32 = 3;
        let mut bytes = 0;
        // SAFETY: the documented sizing call takes a null attribute list.
        unsafe { InitializeProcThreadAttributeList(null_mut(), COUNT, 0, &mut bytes) };
        if bytes == 0 {
            return Err(last_error());
        }
        let mut storage = vec![0usize; bytes.div_ceil(size_of::<usize>())];
        // SAFETY: storage is pointer-aligned, spans at least bytes, and never
        // resizes. The list is dropped before the allocation is released.
        let result = unsafe {
            InitializeProcThreadAttributeList(storage.as_mut_ptr().cast(), COUNT, 0, &mut bytes)
        };
        if result == 0 {
            return Err(last_error());
        }
        Ok(Self(storage))
    }

    fn ptr(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.0.as_mut_ptr().cast()
    }

    // SAFETY: the value must match the key and live until the list is deleted.
    unsafe fn push<T>(&mut self, key: u32, value: &T) -> Result<(), String> {
        // SAFETY: the caller keeps the typed attribute alive until drop.
        let ok = unsafe {
            UpdateProcThreadAttribute(
                self.ptr(),
                0,
                key as usize,
                from_ref(value).cast(),
                size_of::<T>(),
                null_mut(),
                null(),
            )
        };
        if ok == 0 {
            return Err(last_error());
        }
        Ok(())
    }
}

impl Drop for Attributes {
    fn drop(&mut self) {
        // SAFETY: the allocation belongs to this initialized list.
        unsafe { DeleteProcThreadAttributeList(self.ptr()) };
    }
}

pub(crate) struct Child {
    process: OwnedHandle,
    _profile: Profile,
}

impl Drop for Child {
    fn drop(&mut self) {
        // SAFETY: CreateProcessW provided the live, owned process handle.
        // The temporary profile outlives the process and closes last.
        unsafe {
            TerminateProcess(self.process.as_raw_handle(), 1);
            WaitForSingleObject(self.process.as_raw_handle(), 2000);
        }
    }
}

pub(crate) fn spawn(exe: &OsStr) -> Result<(Child, PipeWriter, PipeReader), String> {
    let browser = std::path::Path::new(exe);
    if !browser.is_absolute() {
        return Err("Expected an absolute browser executable path".into());
    }
    let worker = browser.with_file_name("heion-extension-host.exe");
    let path = wide(worker.as_os_str());
    let mut args = std::ffi::OsString::from("\"");
    args.push(worker);
    args.push("\" --heion-webextension-host");
    let mut command = wide(&args);
    let root = std::env::var_os("SystemRoot").ok_or("Missing Windows system root")?;
    // CreateProcessW resolves the AppContainer profile under LOCALAPPDATA.
    // Keep the environment sorted, double-terminated and limited to these paths.
    let local = std::env::var_os("LOCALAPPDATA").ok_or("Missing Windows local app data path")?;
    let mut environment: Vec<_> = "LOCALAPPDATA=".encode_utf16().collect();
    environment.extend(wide(&local));
    environment.extend("SystemRoot=".encode_utf16());
    environment.extend(root.encode_wide());
    environment.extend([0, 0]);
    let directory = wide(&root);

    let profile = Profile::create()?;
    let capabilities = SECURITY_CAPABILITIES {
        AppContainerSid: profile.sid,
        ..Default::default()
    };
    let (reader, input) = std::io::pipe().map_err(|e| e.to_string())?;
    let (output, writer) = std::io::pipe().map_err(|e| e.to_string())?;
    let stderr = std::fs::OpenOptions::new()
        .write(true)
        .open("NUL")
        .map_err(|e| e.to_string())?;
    let handles = [
        reader.as_raw_handle(),
        writer.as_raw_handle(),
        stderr.as_raw_handle(),
    ];
    for handle in handles {
        // SAFETY: these are valid child pipe ends or NUL, owned until spawn.
        if unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT, HANDLE_FLAG_INHERIT) } == 0 {
            return Err(last_error());
        }
    }
    const RESTRICT_CHILD_PROCESSES: u32 = 1;
    let mut attributes = Attributes::new()?;
    // SAFETY: these are the documented types of the three attributes.
    // The values and the backing SID and handles outlive the attribute list.
    unsafe {
        attributes.push(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &capabilities)?;
        attributes.push(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &handles)?;
        attributes.push(
            PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY,
            &RESTRICT_CHILD_PROCESSES,
        )?;
    }
    let mut startup = STARTUPINFOEXW::default();
    startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    startup.StartupInfo.hStdInput = handles[0];
    startup.StartupInfo.hStdOutput = handles[1];
    startup.StartupInfo.hStdError = handles[2];
    startup.lpAttributeList = attributes.ptr();
    let mut info = PROCESS_INFORMATION::default();
    // SAFETY: explicit executable path and mutable command are terminated.
    // The environment is double-terminated. EXTENDED_STARTUPINFO_PRESENT
    // identifies the enclosing struct. All buffers live through this call.
    let created = unsafe {
        CreateProcessW(
            path.as_ptr(),
            command.as_mut_ptr(),
            null(),
            null(),
            TRUE,
            EXTENDED_STARTUPINFO_PRESENT | CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT,
            environment.as_ptr().cast(),
            directory.as_ptr(),
            &startup.StartupInfo,
            &mut info,
        )
    };
    if created == 0 {
        return Err(format!(
            "Cannot start the extension AppContainer: {}",
            last_error()
        ));
    }
    drop(attributes);
    // SAFETY: a successful creation transfers both handles to this caller.
    let process = unsafe {
        drop(OwnedHandle::from_raw_handle(info.hThread));
        OwnedHandle::from_raw_handle(info.hProcess)
    };
    Ok((
        Child {
            process,
            _profile: profile,
        },
        input,
        output,
    ))
}
