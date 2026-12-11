use crate::gemini::{GeminiClient, ModelCallConfig};
use crate::models::{GenerationRequest, GenerationResult, ProgressUpdate, SlideProcessingMode};
use crate::ocr;
use crate::pdf;
use crate::prompts::{self, ExtractedBook};
use anyhow::{anyhow, Result};
use once_cell::sync::Lazy;
use regex::Regex;
use tokio_util::sync::CancellationToken;

static EXCESSIVE_NEWLINES_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(\r?\n){3,}").unwrap());
static SLIDE_HEADING_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?im)^\s*#{1,3}\s*(?:Slide|Slides|Dias)\s+(\d+)\b").unwrap());
static BOLD_SLIDE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\*\*(?:Slide|Slides|Dias)\s+(\d+)\b").unwrap());
static WARNING_LINE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?im)^\s*>\s*\[!WARNING\]\s*Generation was interrupted:.*$").unwrap());

pub trait GenerationCallbacks: Send + Sync {
    fn on_progress(&self, update: ProgressUpdate);
    fn on_live_chunk(&self, chunk: String);
    fn on_reset_preview(&self, markdown: String);
    fn on_slide_images_ready(&self, paths: Vec<String>);
}

pub async fn generate_lecture_notes(
    gemini: &GeminiClient,
    api_key: &str,
    req: &GenerationRequest,
    cb: &dyn GenerationCallbacks,
    ct: &CancellationToken,
) -> Result<GenerationResult> {
    let mut result = GenerationResult::default();
    let mut total_input_tokens: i64 = 0;
    let mut total_output_tokens: i64 = 0;

    // Step 1: Extract or reuse cached full-resolution slide images
    cb.on_progress(ProgressUpdate {
        message: "Preparing slides...".to_string(),
        percentage: 0,
    });

    if !req.slides_path.trim().is_empty() {
        let slides_path = req.slides_path.clone();
        let ct_clone = ct.clone();
        let image_paths = tokio::task::spawn_blocking(move || {
            pdf::get_or_extract_slides_sync(&slides_path, false, |_, _| {}, &ct_clone)
        })
        .await??;

        if ct.is_cancelled() {
            return Err(anyhow!("Generation was cancelled."));
        }
        result.slide_image_paths = image_paths.clone();
        cb.on_slide_images_ready(image_paths);
    }

    // Step 2: Extract text from slides
    cb.on_progress(ProgressUpdate {
        message: "Extracting text from slides...".to_string(),
        percentage: 12,
    });

    let mut slide_texts = if !req.slides_path.trim().is_empty() {
        let slides_path = req.slides_path.clone();
        let ct_clone = ct.clone();
        tokio::task::spawn_blocking(move || pdf::extract_text_sync(&slides_path, None, None, &ct_clone))
            .await??
    } else {
        Vec::new()
    };

    if ct.is_cancelled() {
        return Err(anyhow!("Generation was cancelled."));
    }

    // Step 2b: OCR Enhancement if requested
    if req.slide_processing == SlideProcessingMode::OcrEnhanced && !result.slide_image_paths.is_empty()
    {
        cb.on_progress(ProgressUpdate {
            message: "Preparing local OCR engine...".to_string(),
            percentage: 13,
        });
        ocr::ensure_ocr_ready(
            |msg| {
                cb.on_progress(ProgressUpdate {
                    message: msg,
                    percentage: 14,
                })
            },
            ct,
        )
        .await?;

        cb.on_progress(ProgressUpdate {
            message: "Running local OCR across slides...".to_string(),
            percentage: 15,
        });
        let img_paths = result.slide_image_paths.clone();
        let ct_clone = ct.clone();
        let ocr_texts = tokio::task::spawn_blocking(move || {
            ocr::extract_text_from_images_sync(&img_paths, |_, _| {}, &ct_clone)
        })
        .await??;

        if ct.is_cancelled() {
            return Err(anyhow!("Generation was cancelled."));
        }

        for i in 0..slide_texts.len().min(ocr_texts.len()) {
            let pdf_t = slide_texts[i].trim();
            let ocr_t = ocr_texts[i].trim();
            if !ocr_t.is_empty() && ocr_t != pdf_t {
                slide_texts[i] = if pdf_t.is_empty() {
                    format!("[OCR-extracted text:]\n{ocr_t}")
                } else {
                    format!("{pdf_t}\n\n[OCR-extracted text:]\n{ocr_t}")
                };
            }
        }
        for ocr_t in ocr_texts.iter().skip(slide_texts.len()) {
            slide_texts.push(format!("[OCR-extracted text:]\n{ocr_t}"));
        }
    }

    // Step 3: Extract reference book chapters with true page offsets
    cb.on_progress(ProgressUpdate {
        message: "Reading reference books...".to_string(),
        percentage: 20,
    });
    let mut books = Vec::new();
    for book in &req.book_files {
        if ct.is_cancelled() {
            return Err(anyhow!("Generation was cancelled."));
        }
        let (start_p, end_p) = prompts::parse_page_range(&book.chapter_info);
        let bpath = book.file_path.clone();
        let ct_clone = ct.clone();
        let pages = tokio::task::spawn_blocking(move || {
            pdf::extract_text_sync(&bpath, start_p, end_p, &ct_clone)
        })
        .await??;

        let actual_start = match (start_p, end_p) {
            (Some(s), Some(e)) => s.min(e).max(1),
            (Some(s), None) => s.max(1),
            _ => 1,
        };
        books.push(ExtractedBook {
            file_name: book.file_name.clone(),
            chapter_info: book.chapter_info.clone(),
            start_page: actual_start,
            pages,
        });
    }

    // Step 4: Build AI prompts
    cb.on_progress(ProgressUpdate {
        message: "Building structured prompt...".to_string(),
        percentage: 25,
    });
    let total_slides = slide_texts.len();
    let system_prompt = prompts::build_system_prompt(req, total_slides);
    let user_content = prompts::build_user_content(&slide_texts, &books, req, 1);

    let est_input_chars = system_prompt.len() + user_content.len();
    cb.on_progress(ProgressUpdate {
        message: format!(
            "Estimated input: ~{} tokens ({total_slides} slides)",
            est_input_chars / 4
        ),
        percentage: 28,
    });

    let call_cfg = ModelCallConfig {
        api_key: api_key.to_string(),
        model_id: req.selected_model_id.clone(),
        thinking_enabled: req.enable_thinking,
        output_token_limit: req.output_token_limit,
        supports_thinking: req.supports_thinking,
    };

    // Step 5: Initial Gemini generation pass
    let initial_images: &[String] = if req.slide_processing == SlideProcessingMode::VisionAI {
        &result.slide_image_paths
    } else {
        &[]
    };
    let (initial_text, initial_usage) = call_gemini_with_progress(
        gemini,
        &call_cfg,
        &system_prompt,
        &user_content,
        initial_images,
        cb,
        ct,
    )
    .await?;

    result.markdown_content = initial_text;
    total_input_tokens += resolve_token_count(initial_usage.input_tokens, est_input_chars);
    total_output_tokens +=
        resolve_token_count(initial_usage.output_tokens, result.markdown_content.len());

    // Step 6: Completeness check & Seamless Slide Rewind/Continuation
    if total_slides > 0 {
        let mut last_covered = find_highest_covered_slide(&result.markdown_content, total_slides);
        let mut final_truncated =
            last_covered >= total_slides && looks_truncated(&result.markdown_content);
        let mut continuation_attempt = 0usize;
        let mut stuck_retries = 0usize;
        const MAX_CONTINUATIONS: usize = 5;

        while (last_covered < total_slides || final_truncated)
            && continuation_attempt < MAX_CONTINUATIONS
        {
            if ct.is_cancelled() {
                return Err(anyhow!("Generation was cancelled."));
            }
            continuation_attempt += 1;

            let start_slide = if final_truncated {
                total_slides
            } else {
                last_covered.max(1)
            };

            result.markdown_content = strip_slide_and_beyond(&result.markdown_content, start_slide);

            let preview_prefix = if result.markdown_content.trim().is_empty() {
                String::new()
            } else {
                format!("{}\n\n", result.markdown_content.trim_end())
            };
            cb.on_reset_preview(preview_prefix);

            let pct = 30 + ((60.0 * (start_slide.saturating_sub(1)) as f64) / total_slides as f64) as u32;
            cb.on_progress(ProgressUpdate {
                message: format!("Resuming slide {start_slide} / {total_slides}"),
                percentage: pct.min(90),
            });

            let cont_user = prompts::build_user_content(&slide_texts, &books, req, start_slide);
            let prev_ctx = if result.markdown_content.trim().is_empty() {
                String::new()
            } else {
                format!(
                    "=== PREVIOUSLY GENERATED NOTES (Up to Slide {}) ===\n{}\n\n---\n\n",
                    start_slide.saturating_sub(1),
                    result.markdown_content
                )
            };

            let cont_prompt = format!(
                "{prev_ctx}You are continuing the lecture notes from where you left off. \
                The student already has notes through Slide {}. \
                There are {total_slides} slides total in this deck. \
                Now CONTINUE generating notes starting directly from Slide {start_slide} through Slide {total_slides}. \
                Maintain the exact same tone, depth, and formatting. \
                Start immediately with '## Slide {start_slide} — [Title]'. Do NOT repeat earlier slides or write a new intro. \
                Write the Key Concepts Summary table ONLY AFTER Slide {total_slides}.\n\n{cont_user}",
                start_slide.saturating_sub(1)
            );

            let remaining_images: Vec<String> =
                if req.slide_processing == SlideProcessingMode::VisionAI {
                    if result.slide_image_paths.len() >= total_slides {
                        result.slide_image_paths[start_slide.saturating_sub(1)..].to_vec()
                    } else {
                        result.slide_image_paths.clone()
                    }
                } else {
                    Vec::new()
                };

            match call_gemini_with_progress(
                gemini,
                &call_cfg,
                &system_prompt,
                &cont_prompt,
                &remaining_images,
                cb,
                ct,
            )
            .await
            {
                Ok((cont_text, cont_usage)) => {
                    total_input_tokens += resolve_token_count(
                        cont_usage.input_tokens,
                        system_prompt.len() + cont_prompt.len(),
                    );
                    total_output_tokens +=
                        resolve_token_count(cont_usage.output_tokens, cont_text.len());

                    if result.markdown_content.trim().is_empty() {
                        result.markdown_content = cont_text.trim_start().to_string();
                    } else {
                        result.markdown_content = format!(
                            "{}\n\n{}",
                            result.markdown_content.trim_end(),
                            cont_text.trim_start()
                        );
                    }
                }
                Err(e) => {
                    if ct.is_cancelled() {
                        return Err(e);
                    }
                    if continuation_attempt < MAX_CONTINUATIONS {
                        tokio::time::sleep(std::time::Duration::from_millis(
                            1500 * continuation_attempt as u64,
                        ))
                        .await;
                        continue;
                    }
                    return Err(e);
                }
            }

            let new_highest = find_highest_covered_slide(&result.markdown_content, total_slides);
            final_truncated =
                new_highest >= total_slides && looks_truncated(&result.markdown_content);

            if new_highest <= last_covered && new_highest > 0 && !final_truncated {
                stuck_retries += 1;
                if stuck_retries >= 2 {
                    break;
                }
            } else {
                stuck_retries = 0;
                last_covered = new_highest;
            }
        }

        // Auto-append Key Concepts Summary table if missing after all slides covered
        if last_covered >= total_slides
            && !result
                .markdown_content
                .to_lowercase()
                .contains("| concept |")
        {
            let summary_prompt = format!(
                "The lecture notes covering all {total_slides} slides are complete. \
                Write ONLY the final Key Concepts Summary table for this lecture. \
                Do not repeat any slide notes. Start directly with '## Key Concepts Summary' followed by the markdown table.\n\n{}",
                result.markdown_content
            );

            if let Ok((summary_text, summary_usage)) = call_gemini_with_progress(
                gemini,
                &call_cfg,
                &system_prompt,
                &summary_prompt,
                &[],
                cb,
                ct,
            )
            .await
            {
                total_input_tokens += resolve_token_count(
                    summary_usage.input_tokens,
                    system_prompt.len() + summary_prompt.len(),
                );
                total_output_tokens +=
                    resolve_token_count(summary_usage.output_tokens, summary_text.len());
                result.markdown_content = format!(
                    "{}\n\n{}",
                    result.markdown_content.trim_end(),
                    summary_text.trim_start()
                );
            }
        }
    }

    result.markdown_content = EXCESSIVE_NEWLINES_RE
        .replace_all(&result.markdown_content, "\n\n")
        .trim()
        .to_string();
    result.input_tokens = total_input_tokens;
    result.output_tokens = total_output_tokens;

    cb.on_progress(ProgressUpdate {
        message: "Notes generated successfully!".to_string(),
        percentage: 95,
    });

    Ok(result)
}

async fn call_gemini_with_progress(
    gemini: &GeminiClient,
    cfg: &ModelCallConfig,
    system_prompt: &str,
    user_content: &str,
    images: &[String],
    cb: &dyn GenerationCallbacks,
    ct: &CancellationToken,
) -> Result<(String, crate::models::TokenUsage)> {
    if !images.is_empty() {
        cb.on_progress(ProgressUpdate {
            message: format!("Sending {} slide images to Gemini...", images.len()),
            percentage: 30,
        });
    } else {
        cb.on_progress(ProgressUpdate {
            message: "Contacting Gemini...".to_string(),
            percentage: 30,
        });
    }

    let mut streamed_chars = 0usize;
    gemini
        .generate_stream(
            cfg,
            system_prompt,
            user_content,
            images,
            |chunk| {
                streamed_chars += chunk.len();
                let pct = 30 + ((60.0 * streamed_chars as f64) / (streamed_chars + 1200) as f64) as u32;
                cb.on_progress(ProgressUpdate {
                    message: "Writing notes...".to_string(),
                    percentage: pct.min(92),
                });
                cb.on_live_chunk(chunk);
            },
            ct,
        )
        .await
}

fn resolve_token_count(api_tokens: i64, char_fallback: usize) -> i64 {
    if api_tokens > 0 {
        api_tokens
    } else {
        (char_fallback / 4) as i64
    }
}

pub fn find_highest_covered_slide(markdown: &str, total_slides: usize) -> usize {
    if markdown.trim().is_empty() {
        return 0;
    }

    let clean = strip_premature_summary_table(markdown);
    let mut matches: Vec<usize> = SLIDE_HEADING_RE
        .captures_iter(clean)
        .filter_map(|c| c[1].parse::<usize>().ok())
        .collect();

    if matches.is_empty() {
        matches = BOLD_SLIDE_RE
            .captures_iter(clean)
            .filter_map(|c| c[1].parse::<usize>().ok())
            .collect();
    }
    if matches.is_empty() {
        return 0;
    }

    let max_allowed = total_slides.max(1);
    for &num in matches.iter().rev() {
        if num > 0 && num <= max_allowed && num <= matches.len() + 12 {
            return num;
        }
    }

    matches
        .into_iter()
        .filter(|&n| n <= max_allowed)
        .max()
        .unwrap_or(0)
}

pub fn looks_truncated(markdown: &str) -> bool {
    if markdown.trim().is_empty() {
        return false;
    }
    if markdown.to_lowercase().contains("| concept |") {
        return false;
    }
    let trimmed = markdown.trim_end();
    let Some(last) = trimmed.chars().last() else {
        return false;
    };
    !matches!(
        last,
        '.' | '!' | '?' | ':' | ')' | ']' | '|' | '`' | '*' | '"' | '\''
    )
}

pub fn strip_slide_and_beyond(markdown: &str, slide_number: usize) -> String {
    if markdown.trim().is_empty() {
        return String::new();
    }
    let cleaned = strip_premature_summary_table(markdown);
    let cleaned = WARNING_LINE_RE.replace_all(cleaned, "");
    let cleaned = cleaned.trim_end();

    let heading_re =
        Regex::new(&format!(r"(?im)^\s*#{{1,3}}\s*(?:Slide|Slides|Dias)\s+{slide_number}\b")).unwrap();
    if let Some(m) = heading_re.find(cleaned) {
        return cleaned[..m.start()].trim_end().to_string();
    }

    let bold_re = Regex::new(&format!(
        r"(?i)(?:#{{1,3}}\s*(?:Slide|Slides|Dias)|\*\*(?:Slide|Slides|Dias))\s+{slide_number}\b"
    ))
    .unwrap();
    if let Some(m) = bold_re.find(cleaned) {
        return cleaned[..m.start()].trim_end().to_string();
    }

    cleaned.to_string()
}

fn strip_premature_summary_table(markdown: &str) -> &str {
    let lower = markdown.to_lowercase();
    if let Some(last_table) = lower.rfind("| concept |") {
        if last_table > 0 && last_table > markdown.len().saturating_sub(4000) {
            let markers = ["## key concepts", "# key concepts", "## summary", "# summary"];
            for marker in markers {
                if let Some(h_idx) = lower[..last_table].rfind(marker) {
                    if h_idx > 0 && h_idx > markdown.len().saturating_sub(5000) {
                        return markdown[..h_idx].trim_end();
                    }
                }
            }
            return markdown[..last_table].trim_end();
        }
    }
    markdown.trim_end()
}

pub fn extract_lecture_title(markdown: &str) -> Option<String> {
    let re = Regex::new(r"(?m)^\s*#\s+(.+)$").unwrap();
    re.captures(markdown)
        .map(|c| c[1].trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_highest_covered_slide_handles_localized_and_premature_summary() {
        let md = r#"# Forelæsning
## Slide 1 — Intro
Tekst
## Dias 2 — Kernebegreb
Mere tekst
## Key Concepts Summary
| Concept | Description |
|---|---|
| X | Y |"#;

        assert_eq!(2, find_highest_covered_slide(md, 5));
        assert!(looks_truncated("## Slide 2 — Title\nThis sentence stops abruptly without"));
        assert!(!looks_truncated("## Slide 2 — Title\nThis sentence is complete."));
    }

    #[test]
    fn strip_slide_and_beyond_rewinds_cleanly() {
        let md = "# Title\n\n## Slide 1 — A\nDone.\n\n## Slide 2 — B\nHalf cut";
        assert_eq!("# Title\n\n## Slide 1 — A\nDone.", strip_slide_and_beyond(md, 2));
    }
}
