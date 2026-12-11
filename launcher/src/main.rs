#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const APP_EXE: &[u8] = include_bytes!("../../release/LectureSmith.exe");
const WV2_DLL: &[u8] = include_bytes!("../../release/WebView2Loader.dll");
const PDFIUM_DLL: &[u8] = include_bytes!("../../release/pdfium.dll");
const BUILD_FP: &str = env!("LS_BUILD_FINGERPRINT");

fn runtime_root() -> PathBuf {
    let base = env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| env::temp_dir());
    base.join("LectureSmithRust").join("runtime")
}

fn ensure_file(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Ok(meta) = fs::metadata(path) {
        if meta.len() == data.len() as u64 {
            return Ok(());
        }
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data)?;
    if fs::rename(&tmp, path).is_err() {
        fs::copy(&tmp, path)?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

fn cleanup_old_runtimes(root: &Path, current_dir: &Path) {
    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() && p != current_dir {
                let _ = fs::remove_dir_all(&p);
            }
        }
    }
}

fn main() {
    let root = runtime_root();
    let dir = root.join(BUILD_FP);
    if fs::create_dir_all(&dir).is_err() {
        return;
    }

    let exe_path = dir.join("LectureSmith.exe");
    let wv2_path = dir.join("WebView2Loader.dll");
    let pdfium_path = dir.join("pdfium.dll");

    if ensure_file(&exe_path, APP_EXE).is_err()
        || ensure_file(&wv2_path, WV2_DLL).is_err()
        || ensure_file(&pdfium_path, PDFIUM_DLL).is_err()
    {
        return;
    }

    cleanup_old_runtimes(&root, &dir);

    let args: Vec<String> = env::args().skip(1).collect();
    let _ = Command::new(&exe_path)
        .args(args)
        .current_dir(&dir)
        .spawn();
}
