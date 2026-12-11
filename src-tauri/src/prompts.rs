use crate::models::{GenerationRequest, LectureMode, NoteLanguage, OutputFormat, SlideProcessingMode};
use once_cell::sync::Lazy;
use regex::Regex;

pub const FOLLOW_UP_CHAT_SYSTEM_PROMPT: &str =
    "You are a helpful academic study assistant. The student has generated lecture notes and wants to ask follow-up questions. \
    Answer clearly and concisely, referencing the lecture notes when relevant. \
    If the student asks about something not covered in the notes, explicitly mention that and still provide an accurate explanation.";

static EXPLICIT_PAGE_RANGE_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)(?:pages?|pp?\.?)\s*(\d+)\s*[-–]\s*(\d+)").unwrap());
static BARE_RANGE_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(\d+)\s*[-–]\s*(\d+)").unwrap());

pub fn build_system_prompt(req: &GenerationRequest, total_slides: usize) -> String {
    let mut sb = String::with_capacity(2048);
    sb.push_str("You are a university professor generating comprehensive lecture notes for a student.\n\n");
    sb.push_str("CONTEXT:\n");

    if !req.course_name.trim().is_empty() {
        sb.push_str(&format!("- Course: {}\n", req.course_name.trim()));
    }
    sb.push_str("- Student: University student\n");
    sb.push_str(&format!("- Mode: {}\n", req.mode.display_name()));
    sb.push_str(&format!("- Total Slides in Deck: {total_slides}\n\n"));

    sb.push_str("LANGUAGE:\n");
    sb.push_str(language_instruction(req.language));
    sb.push_str("\n\n");

    sb.push_str(mode_instruction(req.mode));
    sb.push_str("\n\n");

    match req.slide_processing {
        SlideProcessingMode::VisionAI => {
            sb.push_str("SLIDE IMAGES:\n");
            sb.push_str("- Actual slide images are attached for inspection.\n");
            sb.push_str("- Use them to understand diagrams, illustrations, code screenshots, and visual content.\n\n");
        }
        SlideProcessingMode::OcrEnhanced => {
            sb.push_str("SLIDE TEXT:\n");
            sb.push_str("- Slide text combines PDF extraction with local OCR output.\n");
            sb.push_str("- OCR text may contain minor recognition artifacts — interpret using surrounding context.\n\n");
        }
        SlideProcessingMode::TextOnly => {}
    }

    sb.push_str("YOUR TASK:\n");
    sb.push_str(&format!(
        "For EACH slide in the lecture presentation (from Slide 1 through the final Slide {total_slides}):\n"
    ));
    sb.push_str("1. Write a heading with the slide number and title: '## Slide X — Title'\n");
    sb.push_str("2. Include the slide image reference (syntax specified below)\n");
    sb.push_str("3. Provide the explanation based on the selected mode\n");
    sb.push_str("4. If reference book content was provided, integrate relevant book knowledge into your explanation\n");
    sb.push_str(&format!(
        "5. DO NOT skip any slides — cover every single one from Slide 1 to Slide {total_slides} (unless marked as SKIPPED)\n\n"
    ));

    sb.push_str("CRITICAL COMPLETENESS REQUIREMENT:\n");
    sb.push_str(&format!(
        "- There are exactly {total_slides} slides in this presentation.\n"
    ));
    sb.push_str(&format!(
        "- You MUST write an explanation section for EVERY SINGLE SLIDE from Slide 1 all the way to Slide {total_slides}.\n"
    ));
    sb.push_str(&format!(
        "- DO NOT stop early under any circumstances. Reach '## Slide {total_slides}' before writing the summary table.\n"
    ));
    sb.push_str(&format!(
        "- Writing the Key Concepts Summary table before covering all {total_slides} slides is strictly forbidden.\n\n"
    ));

    append_format_instructions(&mut sb, req.format);

    sb.push_str("\nEXPLANATION CLARITY & SIMPLIFICATION:\n");
    sb.push_str("- Break down dense academic terminology using intuitive, accessible language.\n");
    sb.push_str("- When introducing formal definitions from slides, follow with a plain-language clarification so the student builds real intuition.\n");

    sb.push_str("\nVISUAL ELEMENTS (Diagrams, Figures, Charts):\n");
    sb.push_str("- Do NOT recreate diagrams using ASCII art or box-drawing characters.\n");
    sb.push_str("- Reference the figure on the slide ('As shown in the diagram on Slide X...') and explain its conceptual meaning, flow, and key takeaways.\n");

    if !req.skipped_slides.is_empty() {
        sb.push_str("\nSKIPPED SLIDES:\n");
        sb.push_str("- Some slides are marked as [SKIPPED].\n");
        sb.push_str("- For SKIPPED slides: include the heading (## Slide X — [Topic]) and write ONLY 'Skipped' underneath.\n");
        sb.push_str("- Still use skipped slide content as background context when explaining other slides.\n");
    }

    sb.push_str("\nSTART with a title header (# heading) and a brief overview section.\n");
    sb.push_str("END with a Key Concepts Summary table formatted as a valid markdown table:\n");
    sb.push_str("| Concept | Description |\n|---|---|\n| [Name] | [Details] |\n");
    sb.push_str("Do NOT leave out the divider row (|---|---|) and do NOT put empty lines between table rows.\n");

    if !req.extra_notes.trim().is_empty() {
        sb.push_str("\nADDITIONAL INSTRUCTIONS FROM STUDENT:\n");
        sb.push_str(req.extra_notes.trim());
        sb.push('\n');
    }

    sb
}

pub struct ExtractedBook {
    pub file_name: String,
    pub chapter_info: String,
    pub start_page: usize,
    pub pages: Vec<String>,
}

pub fn build_user_content(
    slide_texts: &[String],
    books: &[ExtractedBook],
    req: &GenerationRequest,
    start_slide_number: usize,
) -> String {
    let mut sb = String::with_capacity(4096);
    let is_continuation = start_slide_number > 1;

    if is_continuation {
        sb.push_str(&format!(
            "=== REMAINING LECTURE SLIDES (Slides {} to {}) ===\n",
            start_slide_number,
            slide_texts.len()
        ));
    } else {
        sb.push_str("=== LECTURE SLIDES ===\n");
    }
    sb.push_str(&format!("Total slides: {}\n\n", slide_texts.len()));

    let start_idx = start_slide_number.saturating_sub(1);
    for (idx, raw) in slide_texts.iter().enumerate().skip(start_idx) {
        let slide_num = (idx + 1) as u32;
        let text = raw.trim();

        if req.skipped_slides.contains(&slide_num) {
            sb.push_str(&format!("--- SLIDE {slide_num} [SKIPPED] ---\n"));
            sb.push_str(text);
            sb.push_str("\n[NOTE: This slide is SKIPPED — include heading but write only 'Skipped' in the output]\n\n");
        } else {
            sb.push_str(&format!("--- SLIDE {slide_num} ---\n"));
            if text.is_empty() {
                sb.push_str("[Visual slide: contains diagram, illustration, or graphic without machine-readable text — provide a concise overview heading for this slide]\n\n");
            } else {
                sb.push_str(text);
                sb.push_str("\n\n");
            }
        }
    }

    if !books.is_empty() {
        sb.push_str("\n=== REFERENCE BOOK CONTENT ===\n");
        for book in books {
            sb.push_str(&format!("\n--- BOOK: {} ---\n", book.file_name));
            if !book.chapter_info.trim().is_empty() {
                sb.push_str(&format!("Chapter/Section: {}\n", book.chapter_info.trim()));
            }
            sb.push('\n');
            for (i, page_text) in book.pages.iter().enumerate() {
                sb.push_str(&format!("[Page {}]\n{}\n\n", book.start_page + i, page_text.trim()));
            }
        }
    }

    sb
}

/// Extracts start/end page numbers from strings like "Ch 1-2, p305-340", "pages 12–45", or "305-340".
pub fn parse_page_range(chapter_info: &str) -> (Option<usize>, Option<usize>) {
    if chapter_info.trim().is_empty() {
        return (None, None);
    }

    let caps = EXPLICIT_PAGE_RANGE_RE
        .captures(chapter_info)
        .or_else(|| BARE_RANGE_RE.captures(chapter_info));

    if let Some(c) = caps {
        let s = c[1].parse::<usize>().ok().filter(|&v| v > 0);
        let e = c[2].parse::<usize>().ok().filter(|&v| v > 0);
        return (s, e);
    }
    (None, None)
}

fn mode_instruction(mode: LectureMode) -> &'static str {
    match mode {
        LectureMode::MissedLecture => {
            "The student MISSED this lecture entirely. Provide very detailed, professor-style explanations for every single slide. \
            Think: 'What would the professor have said for this slide?' Include context, examples, and connections to the textbook. \
            The student should feel as if they attended the lecture after reading your notes."
        }
        LectureMode::AttendedLecture => {
            "The student ATTENDED this lecture but wants organized notes for review. Provide concise but comprehensive notes \
            focusing on key points, definitions, and important concepts. Keep explanations shorter and more to-the-point."
        }
    }
}

fn language_instruction(lang: NoteLanguage) -> &'static str {
    match lang {
        NoteLanguage::Auto => {
            "Write your notes in the SAME language as the lecture slides. If the slides are in Danish, write in Danish. If in English, write in English."
        }
        NoteLanguage::English => {
            "Write ALL notes in English, regardless of the language of the input slides."
        }
        NoteLanguage::Danish => {
            "Skriv ALLE noter på dansk, uanset sproget i input-slides. Write ALL notes in Danish. Keep slide headings as '## Slide X — [Dansk Titel]'."
        }
    }
}

fn append_format_instructions(sb: &mut String, format: OutputFormat) {
    match format {
        OutputFormat::Obsidian => {
            sb.push_str("OUTPUT FORMAT: Obsidian-compatible Markdown\n");
            sb.push_str("- Use Obsidian image syntax: ![[slides/slide_XX.png]]\n");
            sb.push_str("- Use standard markdown headers, lists, tables, blockquotes\n");
            sb.push_str("- Use callouts like '> [!tip]' for tips and '> [!important]' for key points\n");
            sb.push_str("- For math formulas, use $...$ for inline math and $$...$$ for display equations\n");
        }
        OutputFormat::HTML => {
            sb.push_str("OUTPUT FORMAT: Clean Markdown (converted to self-contained HTML)\n");
            sb.push_str("- Use standard markdown image syntax: ![Slide X](slides/slide_XX.png)\n");
            sb.push_str("- Use standard markdown headers, bold, italic, lists, tables, and code blocks\n");
            sb.push_str("- For math formulas, use $...$ for inline math and $$...$$ for display equations\n");
        }
        OutputFormat::PDF => {
            sb.push_str("OUTPUT FORMAT: Clean Markdown (rendered to printable PDF)\n");
            sb.push_str("- Use standard markdown image syntax: ![Slide X](slides/slide_XX.png)\n");
            sb.push_str("- Use markdown headers (# ## ###), lists, blockquotes, tables, and code blocks\n");
            sb.push_str("- For math formulas, use $...$ for inline math and $$...$$ for display equations\n");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_page_range_extracts_correctly_without_misreading_chapters() {
        assert_eq!(parse_page_range("Ch 1-2, p305-340"), (Some(305), Some(340)));
        assert_eq!(parse_page_range("Chapter 10, pages 12–45"), (Some(12), Some(45)));
        assert_eq!(parse_page_range("305-340"), (Some(305), Some(340)));
        assert_eq!(parse_page_range(""), (None, None));
    }
}
