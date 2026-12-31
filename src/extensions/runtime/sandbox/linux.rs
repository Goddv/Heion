//! Single-purpose seccomp policy for the extension interpreter. No open,
//! socket, process creation, ptrace or file-backed mappings. The two
//! inherited protocol fds are the only ones available to read and write.
use libc::{seccomp_data, sock_filter};
use std::mem::offset_of;

const ARCH: u32 = offset_of!(seccomp_data, arch) as u32;
const NUMBER: u32 = offset_of!(seccomp_data, nr) as u32;
const ARG0: u32 = offset_of!(seccomp_data, args) as u32;
const ARG2: u32 = ARG0 + 2 * 8;
const ARG3: u32 = ARG0 + 3 * 8;

const fn load(offset: u32) -> sock_filter {
    sock_filter {
        code: (libc::BPF_LD | libc::BPF_W | libc::BPF_ABS) as u16,
        jt: 0,
        jf: 0,
        k: offset,
    }
}

const fn ret(value: u32) -> sock_filter {
    sock_filter {
        code: (libc::BPF_RET | libc::BPF_K) as u16,
        jt: 0,
        jf: 0,
        k: value,
    }
}

const fn jump(op: u32, k: u32, jt: u8, jf: u8) -> sock_filter {
    sock_filter {
        code: (libc::BPF_JMP | op | libc::BPF_K) as u16,
        jt,
        jf,
        k,
    }
}

fn program() -> Vec<sock_filter> {
    use libc::{BPF_JEQ, BPF_JSET};
    // Linux audit ABI encodes the ELF machine, little endian and 64-bit.
    #[cfg(target_arch = "aarch64")]
    const ABI: u32 = 0xc0000000 | libc::EM_AARCH64 as u32;
    #[cfg(target_arch = "x86_64")]
    const ABI: u32 = 0xc0000000 | libc::EM_X86_64 as u32;
    let allow = ret(libc::SECCOMP_RET_ALLOW);
    let deny = ret(libc::SECCOMP_RET_ERRNO | libc::EPERM as u32);
    let mut code = vec![
        load(ARCH),
        jump(BPF_JEQ, ABI, 1, 0),
        ret(libc::SECCOMP_RET_KILL_PROCESS),
        load(NUMBER),
    ];
    // Each matched syscall returns a verdict. A miss skips the entire rule,
    // leaving the syscall number in the accumulator for the next comparison.
    let mut rule = |syscall: libc::c_long, instructions: &[sock_filter]| {
        code.push(jump(BPF_JEQ, syscall as u32, 0, instructions.len() as u8));
        code.extend_from_slice(instructions);
    };
    for nr in [libc::SYS_read, libc::SYS_readv] {
        rule(nr, &[load(ARG0), jump(BPF_JEQ, 0, 0, 1), allow, deny]);
    }
    for nr in [libc::SYS_write, libc::SYS_writev] {
        rule(nr, &[load(ARG0), jump(BPF_JEQ, 1, 0, 1), allow, deny]);
    }
    let no_exec = jump(BPF_JSET, libc::PROT_EXEC as u32, 0, 1);
    rule(libc::SYS_mprotect, &[load(ARG2), no_exec, deny, allow]);
    rule(
        libc::SYS_mmap,
        &[
            load(ARG2),
            no_exec,
            deny,
            load(ARG3),
            jump(BPF_JSET, libc::MAP_ANONYMOUS as u32, 0, 1),
            allow,
            deny,
        ],
    );
    for nr in [
        libc::SYS_brk,
        libc::SYS_madvise,
        libc::SYS_mremap,
        libc::SYS_munmap,
        libc::SYS_futex,
        libc::SYS_clock_gettime,
        libc::SYS_clock_getres,
        libc::SYS_gettimeofday,
        libc::SYS_getrandom,
        libc::SYS_getpid,
        libc::SYS_gettid,
        libc::SYS_sched_yield,
        libc::SYS_rt_sigreturn,
        libc::SYS_rt_sigprocmask,
        libc::SYS_sigaltstack,
        libc::SYS_exit,
        libc::SYS_exit_group,
    ] {
        rule(nr, &[allow]);
    }
    code.push(deny);
    code
}

pub(crate) fn enter() -> Result<(), String> {
    let mut code = program();
    let policy = libc::sock_fprog {
        len: code.len() as u16,
        filter: code.as_mut_ptr(),
    };
    // SAFETY: both prctl options take an integer value followed by three
    // zero arguments. These restrictions apply only to the new child.
    let ready = unsafe {
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0
            && libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) == 0
    };
    if !ready {
        return Err(std::io::Error::last_os_error().to_string());
    }
    // SAFETY: the kernel copies the BPF program during this synchronous
    // call. Both policy and its instruction buffer remain live throughout.
    let result = unsafe {
        libc::syscall(
            libc::SYS_seccomp,
            libc::SECCOMP_SET_MODE_FILTER,
            libc::SECCOMP_FILTER_FLAG_TSYNC,
            &policy,
        )
    };
    // TSYNC may also return the positive tid of a thread it could not
    // restrict. Never proceed with a partially filtered process.
    if result != 0 {
        return Err("Cannot activate the Linux extension sandbox".into());
    }
    Ok(())
}
