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
    println!("cargo:rustc-check-cfg=cfg(servo_tab_volume)");
    println!("cargo:rerun-if-env-changed=HEION_SERVO_CHECKOUT");
    // The release key the Linux updater checks feeds against.
    println!("cargo:rerun-if-env-changed=HEION_UPDATE_PUBLIC_KEY");

    // Windows packaging and plain Cargo builds use the sibling checkout
    // from .cargo/config.toml. Worktree builds can override it explicitly.
    let checkout = env::var_os("HEION_SERVO_CHECKOUT")
        .filter(|path| !path.is_empty())
        .unwrap_or_else(|| "../servo".into());
    let servo = PathBuf::from(checkout).join("components/servo");
    let delegate = servo.join("webview_delegate.rs");
    println!("cargo:rerun-if-changed={}", delegate.display());
    if fs::read_to_string(delegate).is_ok_and(|source| source.contains("Tooltip(TooltipControl)")) {
        println!("cargo:rustc-cfg=servo_tooltip");
    }
    let webview = servo.join("webview.rs");
    println!("cargo:rerun-if-changed={}", webview.display());
    if fs::read_to_string(webview).is_ok_and(|source| source.contains("pub fn set_volume(")) {
        println!("cargo:rustc-cfg=servo_tab_volume");
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_resources();
    }

    #[cfg(target_os = "macos")]
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/aerial/player.m");
        cc::Build::new()
            .file("src/aerial/player.m")
            .flag("-fobjc-arc")
            .compile("heion_aerial");
        for framework in [
            "AVFoundation",
            "CoreMedia",
            "CoreVideo",
            "CoreImage",
            "CoreGraphics",
            "Foundation",
        ] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }

    println!("cargo:rerun-if-changed=Cargo.lock");
    // Local Windows checkouts may use Git's automatic CRLF conversion.
    let lock = fs::read_to_string("Cargo.lock")
        .expect("read Cargo.lock")
        .replace("\r\n", "\n");
    for (name, variable) in [
        ("servo", "HEION_SERVO_VERSION"),
        ("egui", "HEION_EGUI_VERSION"),
        ("winit", "HEION_WINIT_VERSION"),
    ] {
        println!("cargo:rustc-env={variable}={}", version(&lock, name));
    }
}

/// Heion.exe's icon (resource 1, which the window and taskbar load), its
/// version information and its manifest.
#[cfg(windows)]
fn windows_resources() {
    use winresource::{VersionInfo, WindowsResource};

    println!("cargo:rerun-if-changed=assets/icon/heion.ico");
    println!("cargo:rerun-if-changed=assets/windows/heion.exe.manifest");
    // 0.2.6+1 is release 0.2.6.1; Windows keeps all four parts.
    let version = env::var("CARGO_PKG_VERSION")
        .expect("CARGO_PKG_VERSION")
        .replace('+', ".");
    let mut parts = version
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0));
    let mut packed = 0u64;
    for _ in 0..4 {
        packed = (packed << 16) | parts.next().unwrap_or(0);
    }
    let mut resource = WindowsResource::new();
    resource
        .set_icon_with_id("assets/icon/heion.ico", "1")
        .set_manifest_file("assets/windows/heion.exe.manifest")
        .set("ProductName", "Heion")
        .set("FileDescription", "Heion")
        .set("OriginalFilename", "Heion.exe")
        .set("LegalCopyright", "Mozilla Public License 2.0")
        .set("FileVersion", &version)
        .set("ProductVersion", &version)
        .set_version_info(VersionInfo::FILEVERSION, packed)
        .set_version_info(VersionInfo::PRODUCTVERSION, packed);
    resource
        .compile()
        .expect("compile Heion.exe's Windows resources");
}

/// Windows resources are compiled with the Windows SDK's resource compiler,
/// so a Windows build is a native one.
#[cfg(not(windows))]
fn windows_resources() {
    panic!("Heion builds for Windows on Windows only");
}
