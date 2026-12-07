use std::{env, fs, path::PathBuf};

fn version<'a>(lock: &'a str, name: &str) -> &'a str {
    let header = format!("name = \"{name}\"\nversion = \"");
    lock.split("[[package]]\n")
        .filter_map(|entry| entry.strip_prefix(&header))
        .find_map(|entry| entry.split_once('"').map(|(version, _)| version))
        .unwrap_or_else(|| panic!("missing {name} version in Cargo.lock"))
}

fn main() {
    println!("cargo:rustc-check-cfg=cfg(servo_tooltip)");
    println!("cargo:rerun-if-env-changed=HEION_SERVO_CHECKOUT");
    // The release key the Linux updater checks feeds against.
    println!("cargo:rerun-if-env-changed=HEION_UPDATE_PUBLIC_KEY");
    if let Some(checkout) = env::var_os("HEION_SERVO_CHECKOUT") {
        let delegate = PathBuf::from(checkout).join("components/servo/webview_delegate.rs");
        println!("cargo:rerun-if-changed={}", delegate.display());
        if fs::read_to_string(delegate)
            .is_ok_and(|source| source.contains("Tooltip(TooltipControl)"))
        {
            println!("cargo:rustc-cfg=servo_tooltip");
        }
    }

    println!("cargo:rerun-if-changed=Cargo.lock");
    let lock = fs::read_to_string("Cargo.lock").expect("read Cargo.lock");
    for (name, variable) in [
        ("servo", "HEION_SERVO_VERSION"),
        ("egui", "HEION_EGUI_VERSION"),
        ("winit", "HEION_WINIT_VERSION"),
    ] {
        println!("cargo:rustc-env={variable}={}", version(&lock, name));
    }
}
