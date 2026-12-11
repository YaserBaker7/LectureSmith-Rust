use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let icon_path = manifest_dir.join("..").join("src-tauri").join("icons").join("icon.ico");
    let release_dir = manifest_dir.join("..").join("release");
    let app_exe = release_dir.join("LectureSmith.exe");
    let wv2_dll = release_dir.join("WebView2Loader.dll");
    let pdfium_dll = release_dir.join("pdfium.dll");

    println!("cargo:rerun-if-changed={}", icon_path.display());
    println!("cargo:rerun-if-changed={}", app_exe.display());
    println!("cargo:rerun-if-changed={}", wv2_dll.display());
    println!("cargo:rerun-if-changed={}", pdfium_dll.display());

    // Deterministic build fingerprint from embedded payload sizes & mtimes
    let mut fp = String::from("v5");
    for p in [&app_exe, &wv2_dll, &pdfium_dll] {
        if let Ok(meta) = fs::metadata(p) {
            let len = meta.len();
            let secs = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            fp.push_str(&format!("-{:x}{:x}", len, secs & 0xffff));
        }
    }
    println!("cargo:rustc-env=LS_BUILD_FINGERPRINT={fp}");

    // Copy icon into OUT_DIR so windres sees a clean space-free local path
    let local_icon = out_dir.join("icon.ico");
    fs::copy(&icon_path, &local_icon).expect("failed to copy icon.ico into OUT_DIR");
    let icon_escaped = local_icon.to_string_lossy().replace('\\', "/");
    let rc_content = format!(
        r#"1 ICON "{icon_escaped}"
1 VERSIONINFO
FILEVERSION 5,0,0,0
PRODUCTVERSION 5,0,0,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "FileDescription", "LectureSmith Rust Edition"
      VALUE "FileVersion", "5.0.0.0"
      VALUE "InternalName", "LectureSmithRust"
      VALUE "OriginalFilename", "LectureSmithRust.exe"
      VALUE "ProductName", "LectureSmith"
      VALUE "ProductVersion", "5.0.0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );

    let rc_file = out_dir.join("launcher.rc");
    let res_lib = out_dir.join("liblauncher_res.a");
    fs::write(&rc_file, rc_content).expect("failed to write launcher.rc");

    let status = Command::new("windres")
        .arg(&rc_file)
        .arg("-O")
        .arg("coff")
        .arg("-o")
        .arg(&res_lib)
        .status()
        .expect("failed to run windres");
    assert!(status.success(), "windres exited with non-zero status");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static=launcher_res");
}
