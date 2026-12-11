use crate::paths::AppPaths;
use anyhow::{anyhow, Context, Result};
use once_cell::sync::Lazy;
use pdfium_render::prelude::*;
use regex::Regex;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tokio_util::sync::CancellationToken;

/// PDFium is not thread-safe; serialize all native PDFium calls cleanly.
static PDFIUM_LOCK: Lazy<Mutex<()>> = Lazy::new(|| Mutex::new(()));
static SLIDE_NUM_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\d+").unwrap());

fn bind_pdfium() -> Result<Pdfium> {
    let mut candidate_dirs: Vec<PathBuf> = Vec::new();

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidate_dirs.push(dir.to_path_buf());
            candidate_dirs.push(dir.join("resources"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidate_dirs.push(cwd.clone());
        candidate_dirs.push(cwd.join("resources"));
        candidate_dirs.push(cwd.join("src-tauri").join("resources"));
    }

    let mut last_err: Option<String> = None;
    for dir in &candidate_dirs {
        let lib_path = Pdfium::pdfium_platform_library_name_at_path(dir);
        if lib_path.exists() {
            match Pdfium::bind_to_library(&lib_path) {
                Ok(bindings) => return Ok(Pdfium::new(bindings)),
                Err(e) => last_err = Some(format!("{} -> {e}", lib_path.display())),
            }
        }
    }

    Pdfium::bind_to_system_library()
        .map(Pdfium::new)
        .map_err(|e| {
            if let Some(detail) = last_err {
                anyhow!("Could not load pdfium.dll ({detail}).")
            } else {
                anyhow!("Could not load pdfium.dll ({e}). Ensure pdfium.dll is in resources/.")
            }
        })
}

pub fn get_page_count(pdf_path: &str) -> Result<usize> {
    let _guard = PDFIUM_LOCK.lock().unwrap();
    let pdfium = bind_pdfium()?;
    let doc = pdfium
        .load_pdf_from_file(pdf_path, None)
        .with_context(|| format!("Failed to open PDF: {pdf_path}"))?;
    Ok(doc.pages().len() as usize)
}

pub fn extract_text_sync(
    pdf_path: &str,
    start_page: Option<usize>,
    end_page: Option<usize>,
    ct: &CancellationToken,
) -> Result<Vec<String>> {
    let _guard = PDFIUM_LOCK.lock().unwrap();
    let pdfium = bind_pdfium()?;
    let doc = pdfium
        .load_pdf_from_file(pdf_path, None)
        .with_context(|| format!("Failed to open PDF: {pdf_path}"))?;

    let page_count = doc.pages().len() as usize;
    if page_count == 0 {
        return Ok(Vec::new());
    }

    let mut start = start_page.unwrap_or(1).saturating_sub(1).min(page_count - 1);
    let mut end = end_page.unwrap_or(page_count).saturating_sub(1).min(page_count - 1);
    if end < start {
        std::mem::swap(&mut start, &mut end);
    }

    let mut pages = Vec::with_capacity(end - start + 1);
    for idx in start..=end {
        if ct.is_cancelled() {
            return Err(anyhow!("Generation was cancelled."));
        }
        let text = match doc.pages().get(idx as u16) {
            Ok(page) => page.text().map(|t| t.all()).unwrap_or_default(),
            Err(_) => String::new(),
        };
        pages.push(text);
    }
    Ok(pages)
}

pub fn get_slide_number(file_path: &Path) -> usize {
    let stem = file_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    SLIDE_NUM_RE
        .find(stem)
        .and_then(|m| m.as_str().parse::<usize>().ok())
        .unwrap_or(usize::MAX)
}

pub fn is_continuous_slide_sequence(paths: &[PathBuf], expected_total: usize) -> bool {
    if paths.len() != expected_total {
        return false;
    }
    for (i, path) in paths.iter().enumerate() {
        if get_slide_number(path) != i + 1 {
            return false;
        }
    }
    true
}

/// Deterministic, collision-free slide image caching for preview thumbnails (960px) and full exports (1920px).
pub fn get_or_extract_slides_sync<F>(
    pdf_path: &str,
    preview_quality: bool,
    mut on_progress: F,
    ct: &CancellationToken,
) -> Result<Vec<String>>
where
    F: FnMut(usize, usize),
{
    let variant = if preview_quality { "preview" } else { "full" };
    let cache_key = AppPaths::compute_file_cache_key(pdf_path, variant);
    let cache_dir = AppPaths::temp_dir().join(format!("{variant}_{cache_key}"));

    let expected_count = get_page_count(pdf_path)?;
    if expected_count == 0 {
        return Ok(Vec::new());
    }

    if cache_dir.exists() {
        let mut existing: Vec<PathBuf> = fs::read_dir(&cache_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("slide_") && n.ends_with(".png"))
                    .unwrap_or(false)
            })
            .collect();
        existing.sort_by_key(|p| get_slide_number(p));

        if is_continuous_slide_sequence(&existing, expected_count) {
            on_progress(expected_count, expected_count);
            return Ok(existing
                .into_iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect());
        }

        let _ = fs::remove_dir_all(&cache_dir);
    }

    fs::create_dir_all(&cache_dir)?;

    let target_width: i32 = if preview_quality { 960 } else { 1920 };
    let target_height: i32 = if preview_quality { 540 } else { 1080 };

    let _guard = PDFIUM_LOCK.lock().unwrap();
    let pdfium = bind_pdfium()?;
    let doc = pdfium
        .load_pdf_from_file(pdf_path, None)
        .with_context(|| format!("Failed to open PDF: {pdf_path}"))?;

    let page_count = doc.pages().len() as usize;
    let mut output_paths = Vec::with_capacity(page_count);

    for i in 0..page_count {
        if ct.is_cancelled() {
            return Err(anyhow!("Generation was cancelled."));
        }

        let image_path = cache_dir.join(format!("slide_{:02}.png", i + 1));
        let mut rendered = false;

        for attempt in 1..=3 {
            let cfg = if attempt == 3 && !preview_quality {
                PdfRenderConfig::new()
                    .set_target_width(960)
                    .set_maximum_height(540)
            } else {
                PdfRenderConfig::new()
                    .set_target_width(target_width)
                    .set_maximum_height(target_height)
                    .render_form_data(true)
                    .render_annotations(true)
            };

            if let Ok(page) = doc.pages().get(i as u16) {
                if let Ok(bitmap) = page.render_with_config(&cfg) {
                    let img = bitmap.as_image();
                    if img.save_with_format(&image_path, image::ImageFormat::Png).is_ok()
                        && fs::metadata(&image_path).map(|m| m.len() > 0).unwrap_or(false)
                    {
                        rendered = true;
                        break;
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(80 * attempt as u64));
        }

        if !rendered {
            return Err(anyhow!(
                "Could not extract slide {} from '{}'.",
                i + 1,
                Path::new(pdf_path)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or(pdf_path)
            ));
        }

        output_paths.push(image_path.to_string_lossy().into_owned());
        on_progress(i + 1, page_count);
    }

    Ok(output_paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_test_pdf() -> Vec<u8> {
        let content = b"BT /F1 18 Tf 72 720 Td (Hello LectureSmith Rust) Tj ET";
        let mut pdf = Vec::new();
        pdf.extend_from_slice(b"%PDF-1.4\n");
        let mut offsets = vec![0usize];

        let objs: Vec<Vec<u8>> = vec![
            b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
            b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n".to_vec(),
            b"4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_vec(),
            [
                format!("5 0 obj\n<< /Length {} >>\nstream\n", content.len()).into_bytes(),
                content.to_vec(),
                b"\nendstream\nendobj\n".to_vec(),
            ]
            .concat(),
        ];

        for obj in &objs {
            offsets.push(pdf.len());
            pdf.extend_from_slice(obj);
        }

        let xref_pos = pdf.len();
        pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len()).as_bytes());
        for off in offsets.iter().skip(1) {
            pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        pdf.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
                offsets.len()
            )
            .as_bytes(),
        );
        pdf
    }

    #[test]
    fn pdfium_loads_extracts_text_and_renders_png_slide() {
        let tmp_pdf = std::env::temp_dir().join(format!(
            "ls_pdfium_smoke_{}.pdf",
            uuid::Uuid::new_v4().simple()
        ));
        fs::write(&tmp_pdf, minimal_test_pdf()).expect("write test pdf");
        let pdf_str = tmp_pdf.to_string_lossy().into_owned();

        let count = get_page_count(&pdf_str).expect("get_page_count should succeed");
        assert_eq!(count, 1);

        let ct = CancellationToken::new();
        let texts = extract_text_sync(&pdf_str, None, None, &ct).expect("extract_text_sync");
        assert_eq!(texts.len(), 1);
        assert!(
            texts[0].contains("Hello LectureSmith Rust"),
            "extracted text was: {:?}",
            texts[0]
        );

        let slides =
            get_or_extract_slides_sync(&pdf_str, true, |_, _| {}, &ct).expect("render slide png");
        assert_eq!(slides.len(), 1);
        let png_meta = fs::metadata(&slides[0]).expect("slide png exists");
        assert!(png_meta.len() > 200, "slide png should be non-empty");

        let _ = fs::remove_file(&tmp_pdf);
        if let Some(parent) = Path::new(&slides[0]).parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }
}
