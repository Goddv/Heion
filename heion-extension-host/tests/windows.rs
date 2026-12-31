//! An ordinary Windows process must never receive the sandbox handshake.
#![cfg(windows)]

#[test]
fn direct_launch_cannot_start_a_worker() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_heion-extension-host"))
        .arg("--heion-webextension-host")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
}
