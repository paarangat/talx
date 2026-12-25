fn main() {
    let target = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    let mut attributes = tauri_build::Attributes::new();

    if target == "windows" && msvc {
        // Tauri gives this manifest to the app alone. Without it tests end before they start,
        // because Windows then loads an old library that lacks a function Tauri needs.
        let folder = std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo");
        let manifest = format!("{folder}/windows-app-manifest.xml");
        println!("cargo:rerun-if-changed={manifest}");
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{manifest}");
        println!("cargo:rustc-link-arg=/WX");
        attributes =
            attributes.windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest());
    }
    if target == "macos" {
        // The recorder uses a function that only newer versions of macOS have, and asks before it
        // does. Linked weakly, Talx also starts on the older ones.
        println!("cargo:rustc-link-arg=-Wl,-weak_framework,CoreAudio");
        // The speech engine asks for the version of macOS through a function of clang. Rust has its
        // own copy, but a release build drops it before the engine is linked.
        if let Some(runtime) = clang_runtime() {
            println!("cargo:rustc-link-arg={runtime}");
        }
    }

    tauri_build::try_build(attributes).expect("the settings in tauri.conf.json are not right");
}

/// The library that clang links by itself, and Rust does not.
fn clang_runtime() -> Option<String> {
    let output = std::process::Command::new("clang").arg("--print-search-dirs").output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let folder = text.lines().find_map(|line| line.strip_prefix("libraries: ="))?.split(':').next()?;
    let library = format!("{folder}/lib/darwin/libclang_rt.osx.a");
    std::path::Path::new(&library).exists().then_some(library)
}
