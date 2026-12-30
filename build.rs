use std::{env, fs, path::PathBuf};

fn version<'a>(lock: &'a str, name: &str) -> &'a str {
    let header = format!("name = \"{name}\"\nversion = \"");
    lock.split("[[package]]\n")
        .filter_map(|entry| entry.strip_prefix(&header))
        .find_map(|entry| entry.split_once('"').map(|(version, _)| version))
        .unwrap_or_else(|| panic!("missing {name} version in Cargo.lock"))
}

/// Parse and optimise the two upstream lists once on the build machine.
/// Every tab shares the resulting read-only rules, with no first-run download.
fn build_filter_lists() {
    use std::io::Read;
    let mut filters = adblock::FilterSet::new(false);
    for list in ["easylist", "easyprivacy"] {
        let path = format!("assets/filter-lists/{list}.txt.gz");
        println!("cargo:rerun-if-changed={path}");
        let mut text = String::new();
        let file = fs::File::open(&path).expect("bundled filter list");
        flate2::read::GzDecoder::new(file)
            .read_to_string(&mut text)
            .expect("decompress filter list");
        assert!(text.starts_with("[Adblock Plus") && text.lines().count() > 10_000);
        filters.add_filter_list(text, Default::default());
    }
    let engine = adblock::Engine::new_with_filter_set(filters);
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("filters.dat");
    fs::write(output, engine.serialize()).expect("write content filters");
}

fn main() {
    build_filter_lists();
    println!("cargo:rustc-check-cfg=cfg(servo_tooltip)");
    println!("cargo:rustc-check-cfg=cfg(servo_tab_volume)");
    println!("cargo:rustc-check-cfg=cfg(servo_capture)");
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
    if let Ok(source) = fs::read_to_string(webview) {
        if source.contains("pub fn set_volume(") {
            println!("cargo:rustc-cfg=servo_tab_volume");
        }
        if source.contains("pub fn capture_devices(") && source.contains("pub fn stop_capture(") {
            println!("cargo:rustc-cfg=servo_capture");
        }
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows_resources();
    }

    #[cfg(target_os = "macos")]
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=src/aerial/player.m");
        println!("cargo:rerun-if-changed=src/macos_capture.m");
        cc::Build::new()
            .file("src/aerial/player.m")
            .file("src/macos_capture.m")
            .flag("-fobjc-arc")
            .compile("heion_avfoundation");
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
