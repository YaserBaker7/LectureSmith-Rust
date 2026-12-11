use crate::paths::AppPaths;
use anyhow::{anyhow, Result};
use rayon::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio_util::sync::CancellationToken;

const TRAINED_DATA_URL: &str =
    "https://github.com/tesseract-ocr/tessdata/raw/main/eng.traineddata";

fn find_tesseract_exe() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from(r"C:\Program Files\Tesseract-OCR\tesseract.exe"),
        PathBuf::from(r"C:\Program Files (x86)\Tesseract-OCR\tesseract.exe"),
    ];
    for c in candidates {
        if c.exists() {
            return Some(c);
        }
    }
    // Check PATH
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let exe = dir.join("tesseract.exe");
            if exe.exists() {
                return Some(exe);
            }
        }
    }
    None
}

fn find_tessdata_dir() -> Option<PathBuf> {
    let candidates = [
        AppPaths::tessdata_dir(),
        AppPaths::legacy_local_app_data_dir().join("tessdata"),
        PathBuf::from(r"C:\Program Files\Tesseract-OCR\tessdata"),
        PathBuf::from(r"C:\Program Files (x86)\Tesseract-OCR\tessdata"),
    ];
    candidates
        .into_iter()
        .find(|d| d.join("eng.traineddata").exists())
}

pub async fn ensure_ocr_ready<F>(mut on_status: F, ct: &CancellationToken) -> Result<()>
where
    F: FnMut(String),
{
    if find_tesseract_exe().is_none() {
        // Native Windows WinRT OCR requires no downloads
        return Ok(());
    }
    if find_tessdata_dir().is_some() {
        return Ok(());
    }

    let dir = AppPaths::tessdata_dir();
    fs::create_dir_all(&dir)?;
    let target = dir.join("eng.traineddata");
    let temp = dir.join(format!("eng.traineddata.{}.tmp", uuid::Uuid::new_v4().simple()));

    on_status("Downloading Tesseract OCR language data...".to_string());
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(300))
        .build()?;

    let resp = tokio::select! {
        _ = ct.cancelled() => return Err(anyhow!("Generation was cancelled.")),
        res = client.get(TRAINED_DATA_URL).send() => res?,
    };
    if !resp.status().is_success() {
        return Err(anyhow!(
            "Failed to download eng.traineddata (HTTP {}).",
            resp.status()
        ));
    }

    let bytes = tokio::select! {
        _ = ct.cancelled() => return Err(anyhow!("Generation was cancelled.")),
        b = resp.bytes() => b?,
    };
    fs::write(&temp, &bytes)?;
    if fs::rename(&temp, &target).is_err() {
        fs::copy(&temp, &target)?;
        let _ = fs::remove_file(&temp);
    }
    on_status("Tesseract OCR language data ready.".to_string());
    Ok(())
}

/// Runs fast parallel local OCR over slide PNGs using Tesseract (if installed) or native Windows WinRT OCR.
pub fn extract_text_from_images_sync<F>(
    image_paths: &[String],
    on_progress: F,
    ct: &CancellationToken,
) -> Result<Vec<String>>
where
    F: Fn(usize, usize) + Send + Sync,
{
    if image_paths.is_empty() {
        return Ok(Vec::new());
    }

    let total = image_paths.len();
    let completed = AtomicUsize::new(0);
    let tesseract_exe = find_tesseract_exe();
    let tessdata_dir = find_tessdata_dir();

    let results: Vec<Result<String>> = image_paths
        .par_iter()
        .map(|path| {
            if ct.is_cancelled() {
                return Err(anyhow!("Generation was cancelled."));
            }

            let text = if let (Some(ref exe), Some(ref td)) = (&tesseract_exe, &tessdata_dir) {
                run_tesseract_single(exe, td, Path::new(path)).unwrap_or_else(|_| {
                    run_windows_ocr_single(Path::new(path)).unwrap_or_default()
                })
            } else {
                run_windows_ocr_single(Path::new(path)).unwrap_or_default()
            };

            let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
            on_progress(done, total);
            Ok(text)
        })
        .collect();

    let mut out = Vec::with_capacity(total);
    for r in results {
        out.push(r?);
    }
    Ok(out)
}

fn run_tesseract_single(exe: &Path, tessdata: &Path, image_path: &Path) -> Result<String> {
    #[cfg(windows)]
    use std::os::windows::process::CommandExt;

    let mut cmd = Command::new(exe);
    cmd.arg(image_path)
        .arg("stdout")
        .arg("--tessdata-dir")
        .arg(tessdata)
        .arg("-l")
        .arg("eng");

    #[cfg(windows)]
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW

    let output = cmd.output()?;
    if !output.status.success() {
        return Err(anyhow!("tesseract failed"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(windows)]
fn run_windows_ocr_single(image_path: &Path) -> Result<String> {
    use windows::core::HSTRING;
    use windows::Graphics::Imaging::BitmapDecoder;
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::{FileAccessMode, StorageFile};

    let full_path = fs::canonicalize(image_path).unwrap_or_else(|_| image_path.to_path_buf());
    let path_str = full_path.to_string_lossy().replace(r"\\?\", "");

    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path_str))?.get()?;
    let stream = file.OpenAsync(FileAccessMode::Read)?.get()?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.get()?;
    let bitmap = decoder.GetSoftwareBitmapAsync()?.get()?;

    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| anyhow!("Windows OCR engine unavailable: {e}"))?;
    let ocr_res = engine.RecognizeAsync(&bitmap)?.get()?;
    Ok(ocr_res.Text()?.to_string().trim().to_string())
}

#[cfg(not(windows))]
fn run_windows_ocr_single(_image_path: &Path) -> Result<String> {
    Ok(String::new())
}
