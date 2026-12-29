use std::path::PathBuf;

fn main() {
    let source = "../../assets/logo.png";
    println!("cargo:rerun-if-changed={source}");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let logo = image::open(source).unwrap().thumbnail(256, 256).into_rgba8();
    std::fs::write(out.join("logo.rgba"), logo.as_raw()).unwrap();
    #[cfg(windows)]
    windows_resources(&logo, &out);
    #[cfg(target_os = "macos")]
    swift_notch(&out);
}

/// Compiles the notch, which is drawn in SwiftUI, into a library this program links in.
#[cfg(target_os = "macos")]
fn swift_notch(out: &std::path::Path) {
    use std::process::Command;
    const OLDEST_MACOS: &str = "26.0";
    println!("cargo:rerun-if-changed=macos");
    let mut sources: Vec<PathBuf> = std::fs::read_dir("macos")
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "swift"))
        .collect();
    sources.sort();
    let found = Command::new("xcrun").args(["--sdk", "macosx", "--show-sdk-path"]).output().unwrap();
    let sdk = String::from_utf8(found.stdout).unwrap().trim().to_string();
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64".to_string(),
        other => other.to_string(),
    };
    let status = Command::new("xcrun")
        .args(["swiftc", "-emit-library", "-static", "-parse-as-library", "-O", "-swift-version", "6"])
        .args(["-module-name", "BuaIsland", "-sdk", &sdk])
        .args(["-target", &format!("{arch}-apple-macosx{OLDEST_MACOS}")])
        .arg("-o")
        .arg(out.join("libbua_island.a"))
        .args(&sources)
        .status()
        .expect("Xcode's swiftc is needed to build the notch");
    assert!(status.success(), "The Swift part of the notch did not compile");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-search=native={sdk}/usr/lib/swift");
    println!("cargo:rustc-link-lib=static=bua_island");
    // Rust links without the compiler's support library, which optimised SwiftUI code calls to check
    // the version of macOS.
    let found = Command::new("xcrun").args(["clang", "--print-resource-dir"]).output().unwrap();
    let resources = String::from_utf8(found.stdout).unwrap().trim().to_string();
    println!("cargo:rustc-link-arg={resources}/lib/darwin/libclang_rt.osx.a");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}

#[cfg(windows)]
fn windows_resources(logo: &image::RgbaImage, out: &std::path::Path) {
    let ico = out.join("buadive.ico");
    logo.save(&ico).unwrap();
    winresource::WindowsResource::new()
        .set_icon(ico.to_str().unwrap())
        .set("ProductName", "Titan")
        .set("FileDescription", "Titan")
        .compile().unwrap();
}
