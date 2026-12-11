use crate::models::{GenerationRequest, GenerationResult, OutputFormat};
use crate::paths::AppPaths;
use anyhow::{anyhow, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use once_cell::sync::Lazy;
use pulldown_cmark::{html, Options, Parser};
use regex::Regex;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tokio_util::sync::CancellationToken;

static OBSIDIAN_IMG_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"!\[\[([^\]]+)\]\]").unwrap());
static IMG_SRC_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"(?i)(<img\s+[^>]*?src=")([^"]+)(")"#).unwrap());

pub fn normalize_obsidian_images(markdown: &str) -> String {
    OBSIDIAN_IMG_RE
        .replace_all(markdown, |caps: &regex::Captures| {
            format!("![Slide]({})", caps[1].trim())
        })
        .into_owned()
}

pub async fn export_notes(
    result: &GenerationResult,
    req: &GenerationRequest,
    ct: &CancellationToken,
) -> Result<String> {
    let out_dir = PathBuf::from(&req.output_path);
    fs::create_dir_all(&out_dir)?;

    let raw_course = if req.course_name.trim().is_empty() {
        Path::new(&req.slides_file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Lecture")
    } else {
        req.course_name.trim()
    };
    let safe_course = AppPaths::sanitize_file_name(Some(raw_course), "Lecture");
    let base_name = format!("{safe_course} - Notes");

    if req.format == OutputFormat::Obsidian {
        let slides_out = out_dir.join("slides");
        fs::create_dir_all(&slides_out)?;

        for img in &result.slide_image_paths {
            if ct.is_cancelled() {
                return Err(anyhow!("Generation was cancelled."));
            }
            let src = Path::new(img);
            if !src.exists() {
                return Err(anyhow!("Missing extracted slide image '{img}'."));
            }
            let file_name = src
                .file_name()
                .ok_or_else(|| anyhow!("Invalid image path"))?;
            copy_with_retry(src, &slides_out.join(file_name))?;
        }

        let out_file = unique_file_path(&out_dir, &base_name, ".md");
        fs::write(&out_file, &result.markdown_content)?;
        return Ok(out_file.to_string_lossy().into_owned());
    }

    // HTML & PDF embed slide images directly — stage in temp so OutputPath stays clean
    let staging_dir = AppPaths::temp_dir().join(format!("export_{}", uuid::Uuid::new_v4().simple()));
    let staging_slides = staging_dir.join("slides");
    fs::create_dir_all(&staging_slides)?;

    let export_res = async {
        for img in &result.slide_image_paths {
            if ct.is_cancelled() {
                return Err(anyhow!("Generation was cancelled."));
            }
            let src = Path::new(img);
            if src.exists() {
                if let Some(name) = src.file_name() {
                    let _ = fs::copy(src, staging_slides.join(name));
                }
            }
        }

        match req.format {
            OutputFormat::HTML => {
                let out_file = unique_file_path(&out_dir, &base_name, ".html");
                let body = render_markdown_to_self_contained_html(&result.markdown_content, &staging_dir)?;
                let full_doc = build_html_document(&base_name, &body, false);
                fs::write(&out_file, full_doc)?;
                Ok(out_file.to_string_lossy().into_owned())
            }
            OutputFormat::PDF => {
                export_pdf(&result.markdown_content, &out_dir, &base_name, &staging_dir, ct).await
            }
            OutputFormat::Obsidian => unreachable!(),
        }
    }
    .await;

    let _ = fs::remove_dir_all(&staging_dir);
    export_res
}

fn unique_file_path(dir: &Path, base_name: &str, ext: &str) -> PathBuf {
    let candidate = dir.join(format!("{base_name}{ext}"));
    if !candidate.exists() {
        return candidate;
    }
    let mut counter = 1usize;
    loop {
        let next = dir.join(format!("{base_name} ({counter}){ext}"));
        if !next.exists() {
            return next;
        }
        counter += 1;
    }
}

fn copy_with_retry(src: &Path, dst: &Path) -> Result<()> {
    for attempt in 1..=3 {
        if fs::copy(src, dst).is_ok()
            && fs::metadata(dst).map(|m| m.len() > 0).unwrap_or(false)
        {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(120 * attempt));
    }
    Err(anyhow!("Failed to copy slide image to '{}'", dst.display()))
}

/// Protects `$$...$$` and `$...$` LaTeX math (outside code fences and inline code spans)
/// from Markdown emphasis (`_`, `*`) and backslash escaping before running pulldown-cmark.
fn protect_math_blocks(markdown: &str) -> (String, Vec<String>) {
    let mut placeholders: Vec<String> = Vec::new();
    let mut out = String::with_capacity(markdown.len());
    let bytes = markdown.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len {
        // 1. Skip fenced code blocks (``` or ~~~) verbatim
        if (i == 0 || bytes[i - 1] == b'\n')
            && (markdown[i..].starts_with("```") || markdown[i..].starts_with("~~~"))
        {
            let fence = &markdown[i..i + 3];
            let start = i;
            i += 3;
            while i < len {
                if bytes[i] == b'\n' && i + 1 < len && markdown[i + 1..].starts_with(fence) {
                    i += 1 + 3;
                    while i < len && bytes[i] != b'\n' {
                        i += 1;
                    }
                    break;
                }
                i += 1;
            }
            out.push_str(&markdown[start..i]);
            continue;
        }

        // 2. Skip inline code spans (`...`) verbatim
        if bytes[i] == b'`' {
            let start = i;
            let mut ticks = 0;
            while i < len && bytes[i] == b'`' {
                ticks += 1;
                i += 1;
            }
            let close_seq = "`".repeat(ticks);
            if let Some(rel) = markdown[i..].find(&close_seq) {
                i += rel + ticks;
            } else {
                i = len;
            }
            out.push_str(&markdown[start..i]);
            continue;
        }

        // 3. Protect display math $$...$$
        if markdown[i..].starts_with("$$") && (i == 0 || bytes[i - 1] != b'\\') {
            if let Some(rel_end) = markdown[i + 2..].find("$$") {
                let raw_math = &markdown[i..i + 2 + rel_end + 2];
                let idx = placeholders.len();
                placeholders.push(html_escape(raw_math));
                out.push_str(&format!("@@LSMATH{idx}@@"));
                i = i + 2 + rel_end + 2;
                continue;
            }
        }

        // 4. Protect inline math $...$ (Pandoc/GFM rules, preserving currency like "$50 and $20")
        if bytes[i] == b'$'
            && (i == 0 || bytes[i - 1] != b'\\')
            && i + 1 < len
            && bytes[i + 1] != b'$'
            && !bytes[i + 1].is_ascii_whitespace()
        {
            let mut j = i + 1;
            let mut found_close = None;
            while j < len {
                if bytes[j] == b'\n' || bytes[j] == b'\r' {
                    break;
                }
                if bytes[j] == b'$' && bytes[j - 1] != b'\\' {
                    let prev_ok = !bytes[j - 1].is_ascii_whitespace();
                    let next_ok = j + 1 >= len || (!bytes[j + 1].is_ascii_alphanumeric() && bytes[j + 1] != b'$');
                    if prev_ok && next_ok {
                        found_close = Some(j);
                    }
                    break;
                }
                j += 1;
            }
            if let Some(end_j) = found_close {
                let raw_math = &markdown[i..=end_j];
                let idx = placeholders.len();
                placeholders.push(html_escape(raw_math));
                out.push_str(&format!("@@LSMATH{idx}@@"));
                i = end_j + 1;
                continue;
            }
        }

        // Advance by one UTF-8 character safely
        let ch = markdown[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    (out, placeholders)
}

fn restore_math_blocks(mut html: String, placeholders: &[String]) -> String {
    for (idx, math_html) in placeholders.iter().enumerate() {
        let token = format!("@@LSMATH{idx}@@");
        html = html.replace(&token, math_html);
    }
    html
}

fn render_markdown_to_self_contained_html(markdown: &str, image_base_dir: &Path) -> Result<String> {
    let normalized = normalize_obsidian_images(markdown);
    let (protected, math_blocks) = protect_math_blocks(&normalized);

    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(&protected, opts);
    let mut html_body = String::with_capacity(normalized.len() * 2);
    html::push_html(&mut html_body, parser);

    let restored = restore_math_blocks(html_body, &math_blocks);
    Ok(embed_images_as_base64(&restored, image_base_dir))
}

fn embed_images_as_base64(html: &str, base_dir: &Path) -> String {
    let mut cache: HashMap<String, String> = HashMap::new();

    for caps in IMG_SRC_RE.captures_iter(html) {
        let orig = caps[2].to_string();
        if cache.contains_key(&orig) {
            continue;
        }
        let full = base_dir.join(orig.replace('/', std::path::MAIN_SEPARATOR_STR));
        if let Ok(bytes) = fs::read(&full) {
            let mime = match full
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_lowercase())
                .as_deref()
            {
                Some("jpg") | Some("jpeg") => "image/jpeg",
                Some("gif") => "image/gif",
                Some("svg") => "image/svg+xml",
                _ => "image/png",
            };
            cache.insert(orig, format!("data:{mime};base64,{}", B64.encode(bytes)));
        }
    }

    if cache.is_empty() {
        return html.to_string();
    }

    IMG_SRC_RE
        .replace_all(html, |caps: &regex::Captures| {
            let src = &caps[2];
            if let Some(data_uri) = cache.get(src) {
                format!("{}{data_uri}{}", &caps[1], &caps[3])
            } else {
                caps[0].to_string()
            }
        })
        .into_owned()
}

fn find_headless_browsers() -> Vec<PathBuf> {
    let mut candidates = vec![
        PathBuf::from(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"),
        PathBuf::from(r"C:\Program Files\Microsoft\Edge\Application\msedge.exe"),
        PathBuf::from(r"C:\Program Files\Google\Chrome\Application\chrome.exe"),
        PathBuf::from(r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe"),
    ];
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(PathBuf::from(&local).join(r"Microsoft\Edge\Application\msedge.exe"));
        candidates.push(PathBuf::from(&local).join(r"Google\Chrome\Application\chrome.exe"));
    }
    candidates.into_iter().filter(|p| p.exists()).collect()
}

async fn export_pdf(
    markdown: &str,
    out_dir: &Path,
    base_name: &str,
    staging_dir: &Path,
    ct: &CancellationToken,
) -> Result<String> {
    let output_file = unique_file_path(out_dir, base_name, ".pdf");
    let browsers = find_headless_browsers();
    if browsers.is_empty() {
        return Err(anyhow!(
            "No Chromium/Edge browser found for PDF printing. Try HTML or Obsidian export."
        ));
    }

    let temp_html = std::env::temp_dir().join(format!(
        "LectureSmith_PDF_{}.html",
        uuid::Uuid::new_v4().simple()
    ));
    let temp_pdf = std::env::temp_dir().join(format!(
        "LectureSmith_OUT_{}.pdf",
        uuid::Uuid::new_v4().simple()
    ));

    let html_body = render_markdown_to_self_contained_html(markdown, staging_dir)?;
    let printable = build_html_document(base_name, &html_body, true);
    fs::write(&temp_html, printable)?;

    // Properly percent-encode spaces/special characters in file URI
    let raw_uri = temp_html
        .to_string_lossy()
        .replace('\\', "/")
        .replace(' ', "%20")
        .replace('#', "%23");
    let file_uri = format!("file:///{raw_uri}");

    let mut last_error = String::new();

    for browser in browsers {
        if ct.is_cancelled() {
            let _ = fs::remove_file(&temp_html);
            let _ = fs::remove_file(&temp_pdf);
            return Err(anyhow!("Generation was cancelled."));
        }

        let temp_profile = std::env::temp_dir().join(format!(
            "LectureSmith_Browser_{}",
            uuid::Uuid::new_v4().simple()
        ));
        let _ = fs::create_dir_all(&temp_profile);
        let _ = fs::remove_file(&temp_pdf);

        let browser_clone = browser.clone();
        let pdf_clone = temp_pdf.clone();
        let profile_clone = temp_profile.clone();
        let uri_clone = file_uri.clone();

        let run_res = tokio::task::spawn_blocking(move || {
            #[cfg(windows)]
            use std::os::windows::process::CommandExt;
            use std::process::Stdio;

            let mut cmd = Command::new(&browser_clone);
            cmd.arg("--headless=new")
                .arg("--disable-gpu")
                .arg("--no-first-run")
                .arg("--no-default-browser-check")
                .arg("--disable-extensions")
                .arg("--no-pdf-header-footer")
                .arg("--run-all-compositor-stages-before-draw")
                .arg("--virtual-time-budget=8000")
                .arg(format!("--user-data-dir={}", profile_clone.display()))
                .arg(format!("--print-to-pdf={}", pdf_clone.display()))
                .arg(&uri_clone)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            #[cfg(windows)]
            cmd.creation_flags(0x08000000);

            cmd.output()
        });

        let outcome = tokio::select! {
            _ = ct.cancelled() => {
                let _ = fs::remove_file(&temp_html);
                let _ = fs::remove_file(&temp_pdf);
                let _ = fs::remove_dir_all(&temp_profile);
                return Err(anyhow!("Generation was cancelled."));
            }
            res = tokio::time::timeout(std::time::Duration::from_secs(120), run_res) => res,
        };

        let _ = fs::remove_dir_all(&temp_profile);

        if temp_pdf.exists() && fs::metadata(&temp_pdf).map(|m| m.len() > 0).unwrap_or(false) {
            fs::copy(&temp_pdf, &output_file)?;
            let _ = fs::remove_file(&temp_pdf);
            let _ = fs::remove_file(&temp_html);
            return Ok(output_file.to_string_lossy().into_owned());
        }

        match outcome {
            Ok(Ok(Ok(out))) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                last_error = format!(
                    "{} exited ({}): {}",
                    browser.file_name().and_then(|s| s.to_str()).unwrap_or("browser"),
                    out.status,
                    stderr.lines().last().unwrap_or("no output produced")
                );
            }
            Ok(Ok(Err(e))) => last_error = format!("Failed to launch browser: {e}"),
            Ok(Err(e)) => last_error = format!("Browser task panicked: {e}"),
            Err(_) => last_error = "Headless PDF generation timed out after 120s.".to_string(),
        }
    }

    let _ = fs::remove_file(&temp_html);
    let _ = fs::remove_file(&temp_pdf);
    Err(anyhow!(
        "Headless browser PDF generation failed to produce output file. ({last_error})"
    ))
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn build_html_document(title: &str, body_content: &str, print_only: bool) -> String {
    let safe_title = html_escape(title);
    let styles = if print_only {
        r#"
        body { font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Inter", "Segoe UI", sans-serif; color: #18181b; background: #ffffff; line-height: 1.7; font-size: 13.5px; }
        h1 { color: #09090b; font-size: 22px; font-weight: 700; letter-spacing: -0.02em; margin: 22px 0 10px; border-bottom: 1px solid #e4e4e7; padding-bottom: 8px; page-break-after: avoid; }
        h2 { color: #18181b; font-size: 17px; font-weight: 650; letter-spacing: -0.015em; margin: 22px 0 8px; border-bottom: 1px solid #f4f4f5; padding-bottom: 4px; page-break-after: avoid; }
        h3 { color: #27272a; font-size: 14.5px; font-weight: 600; margin: 16px 0 6px; page-break-after: avoid; }
        blockquote { border-left: 3px solid #71717a; background: #fafafa; padding: 10px 16px; margin: 12px 0; border-radius: 0 8px 8px 0; page-break-inside: avoid; }
        code { background: #f4f4f5; color: #18181b; padding: 2px 5px; border-radius: 4px; font-size: 0.88em; font-family: "JetBrains Mono", "Cascadia Code", Consolas, monospace; }
        pre { background: #fafafa; border: 1px solid #e4e4e7; border-radius: 8px; padding: 12px; margin: 12px 0; overflow-x: auto; page-break-inside: avoid; }
        pre code { background: none; padding: 0; }
        th { background: #f4f4f5; color: #18181b; font-weight: 600; }
        th, td { border: 1px solid #e4e4e7; padding: 8px 12px; text-align: left; font-size: 12.5px; }
        img { display: block; max-width: 94%; margin: 14px auto; border-radius: 8px; border: 1px solid #e4e4e7; page-break-inside: avoid; }
        hr { border: none; border-top: 1px solid #e4e4e7; margin: 20px 0; }
        "#
    } else {
        r#"
        :root { --bg: #0b0b0d; --surface: #141417; --card: #18181c; --text: #e4e4e7; --muted: #a1a1aa; --border: rgba(255,255,255,0.09); }
        @media (prefers-color-scheme: light) {
            :root { --bg: #ffffff; --surface: #f5f5f7; --card: #fafafa; --text: #18181b; --muted: #52525b; --border: rgba(0,0,0,0.09); }
        }
        body { font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Inter", "Segoe UI", sans-serif; background: var(--bg); color: var(--text); line-height: 1.75; padding: 3rem 1.5rem; max-width: 780px; margin: 0 auto; -webkit-font-smoothing: antialiased; }
        h1 { font-size: 2rem; font-weight: 700; letter-spacing: -0.025em; margin: 0 0 1.25rem; border-bottom: 1px solid var(--border); padding-bottom: 0.75rem; }
        h2 { font-size: 1.35rem; font-weight: 650; letter-spacing: -0.02em; margin: 2.25rem 0 0.75rem; }
        h3 { font-size: 1.1rem; font-weight: 600; margin: 1.5rem 0 0.5rem; }
        img { max-width: 100%; border-radius: 10px; border: 1px solid var(--border); margin: 1.25rem 0; }
        blockquote { border-left: 3px solid var(--muted); padding: 0.75rem 1.15rem; margin: 1.1rem 0; background: var(--surface); border-radius: 0 8px 8px 0; }
        code { background: var(--surface); padding: 2px 6px; border-radius: 5px; font-size: 0.88em; font-family: "JetBrains Mono", "Cascadia Code", Consolas, monospace; }
        pre { background: var(--surface); padding: 1rem 1.15rem; border-radius: 10px; overflow-x: auto; border: 1px solid var(--border); margin: 1rem 0; }
        pre code { background: none; padding: 0; }
        th, td { border: 1px solid var(--border); padding: 0.6rem 0.9rem; text-align: left; }
        th { background: var(--surface); font-weight: 600; }
        hr { border: none; border-top: 1px solid var(--border); margin: 2rem 0; }
        @media print {
            body { background: #fff !important; color: #18181b !important; padding: 0 !important; max-width: 100% !important; }
        }
        "#
    };

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <title>{safe_title}</title>
  <script>
    window.MathJax = {{
      tex: {{ inlineMath: [['$', '$'], ['\\(', '\\)']], displayMath: [['$$', '$$'], ['\\[', '\\]']], processEscapes: true }},
      options: {{ skipHtmlTags: ['script', 'noscript', 'style', 'textarea', 'pre', 'code'] }}
    }};
  </script>
  <script id="MathJax-script" async src="https://cdn.jsdelivr.net/npm/mathjax@3/es5/tex-chtml.js"></script>
  <style>
    @page {{ size: A4; margin: 18mm 16mm; }}
    * {{ box-sizing: border-box; }}
    p {{ margin: 0.75rem 0; }}
    ul, ol {{ margin: 0.65rem 0; padding-left: 1.5rem; }}
    li {{ margin: 0.3rem 0; }}
    table {{ width: 100%; border-collapse: collapse; margin: 1.15rem 0; page-break-inside: avoid; }}
    {styles}
  </style>
</head>
<body>
{body_content}
</body>
</html>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_obsidian_images_converts_wikilinks() {
        let input = "See below:\n![[slides/slide_01.png]]\nDone.";
        let out = normalize_obsidian_images(input);
        assert!(out.contains("![Slide](slides/slide_01.png)"));
    }

    #[test]
    fn html_export_preserves_latex_underscores_and_backslashes() {
        let md = r#"Plug in $\hat{p}_{1,\text{obs}}$, $\hat{p}_{2,\text{obs}}$, and the pooled estimate $\hat{p}_{\text{pool}}$:

$$Z_{\text{obs}} = \frac{\hat{p}_{1,\text{obs}} - \hat{p}_{2,\text{obs}}}{\sqrt{\hat{p}_{\text{pool}}(1 - \hat{p}_{\text{pool}})\left(\frac{1}{n_1} + \frac{1}{n_2}\right)}}$$

And code `foo_bar` stays code while $50 and $20 stays currency."#;

        let html = render_markdown_to_self_contained_html(md, Path::new(".")).unwrap();
        assert!(!html.contains("<em>"), "underscores inside math must not become <em>: {html}");
        assert!(html.contains(r"$\hat{p}_{1,\text{obs}}$"), "got: {html}");
        assert!(html.contains(r"$$Z_{\text{obs}} = \frac{\hat{p}_{1,\text{obs}}"), "got: {html}");
        assert!(html.contains("<code>foo_bar</code>"), "got: {html}");
        assert!(html.contains("$50 and $20"), "got: {html}");
    }

    #[tokio::test]
    async fn export_pdf_produces_valid_pdf_file() {
        let out_dir = std::env::temp_dir().join(format!(
            "ls_pdf_export_test_{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&out_dir).unwrap();
        let ct = CancellationToken::new();
        let md = "# Statistics Lecture\n\n## Slide 1 — Sampling\n\nFormula: $Z = \\frac{\\hat{p}_1 - \\hat{p}_2}{SE}$.\n";
        let pdf_path = export_pdf(md, &out_dir, "Statistik ÆØÅ - Notes", &out_dir, &ct)
            .await
            .expect("export_pdf should produce a valid PDF");
        let bytes = fs::read(&pdf_path).expect("read generated pdf");
        assert!(bytes.len() > 2000, "pdf too small: {}", bytes.len());
        assert!(bytes.starts_with(b"%PDF-"), "file does not start with %PDF-");
        let _ = fs::remove_dir_all(&out_dir);
    }
}
