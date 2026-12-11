use chrono::{DateTime, Datelike, Local, NaiveTime, TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum OutputFormat {
    #[default]
    Obsidian,
    HTML,
    PDF,
}

impl OutputFormat {
    pub fn display_name(&self) -> &'static str {
        match self {
            OutputFormat::Obsidian => "Obsidian Notes (.md)",
            OutputFormat::HTML => "HTML File (.html)",
            OutputFormat::PDF => "PDF Document (.pdf)",
        }
    }

    pub fn file_extension(&self) -> &'static str {
        match self {
            OutputFormat::Obsidian => ".md",
            OutputFormat::HTML => ".html",
            OutputFormat::PDF => ".pdf",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LectureMode {
    #[default]
    MissedLecture,
    AttendedLecture,
}

impl LectureMode {
    pub fn display_name(&self) -> &'static str {
        match self {
            LectureMode::MissedLecture => "Missed Lecture (Detailed)",
            LectureMode::AttendedLecture => "Attended Lecture (Concise)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NoteLanguage {
    #[default]
    Auto,
    English,
    Danish,
}

impl NoteLanguage {
    pub fn display_name(&self) -> &'static str {
        match self {
            NoteLanguage::Auto => "Auto (Match Slides)",
            NoteLanguage::English => "English",
            NoteLanguage::Danish => "Dansk (Danish)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SlideProcessingMode {
    #[default]
    TextOnly,
    OcrEnhanced,
    VisionAI,
}

impl SlideProcessingMode {
    pub fn display_name(&self) -> &'static str {
        match self {
            SlideProcessingMode::TextOnly => "Text Only (Fast)",
            SlideProcessingMode::OcrEnhanced => "OCR Enhanced (Local)",
            SlideProcessingMode::VisionAI => "Vision AI (Images)",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            SlideProcessingMode::TextOnly => "Extracts text from PDF — fast, minimal tokens",
            SlideProcessingMode::OcrEnhanced => {
                "Runs local OCR on slide images — catches screenshots & embedded text"
            }
            SlideProcessingMode::VisionAI => {
                "Sends slide images directly to Gemini — understands diagrams & charts (uses more tokens)"
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadedBook {
    pub file_name: String,
    pub file_path: String,
    #[serde(default)]
    pub chapter_info: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationRequest {
    pub course_name: String,
    pub format: OutputFormat,
    pub mode: LectureMode,
    pub language: NoteLanguage,
    pub extra_notes: String,
    pub output_path: String,
    pub selected_model_id: String,
    pub enable_thinking: bool,
    pub output_token_limit: Option<i32>,
    pub supports_thinking: Option<bool>,
    pub slide_processing: SlideProcessingMode,
    pub slides_path: String,
    pub slides_file_name: String,
    pub book_files: Vec<UploadedBook>,
    pub skipped_slides: HashSet<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenUsage {
    pub input_tokens: i64,
    pub output_tokens: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenerationResult {
    pub markdown_content: String,
    pub slide_image_paths: Vec<String>,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub output_file_path: String,
    pub session_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressUpdate {
    pub message: String,
    pub percentage: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiModelInfo {
    pub id: String,
    pub display_name: String,
    pub is_free: bool,
    pub output_token_limit: Option<i32>,
    pub input_token_limit: Option<i32>,
    pub supports_thinking: bool,
    pub is_deprecated: bool,
    pub pricing_summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelValidationResult {
    pub is_key_valid: bool,
    pub validation_message: String,
    pub models: Vec<GeminiModelInfo>,
}

/// Token usage record — PascalCase aliases preserve 100% compatibility when importing legacy settings.json.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenRecord {
    #[serde(alias = "timestamp", rename = "Timestamp")]
    pub timestamp: String,
    #[serde(alias = "inputTokens", alias = "input_tokens", rename = "InputTokens")]
    pub input_tokens: i64,
    #[serde(alias = "outputTokens", alias = "output_tokens", rename = "OutputTokens")]
    pub output_tokens: i64,
}

/// Persisted application settings — compatible with original LectureSmith schema for one-time read-only import.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "apiKey",
        rename = "ApiKey"
    )]
    pub api_key: Option<String>,

    #[serde(default, alias = "encryptedApiKey", rename = "EncryptedApiKey")]
    pub encrypted_api_key: String,

    #[serde(default, alias = "lastOutputPath", rename = "LastOutputPath")]
    pub last_output_path: String,

    #[serde(
        default = "default_preferred_model",
        alias = "preferredModelId",
        rename = "PreferredModelId"
    )]
    pub preferred_model_id: String,

    #[serde(
        default = "default_theme",
        alias = "themePreference",
        rename = "ThemePreference"
    )]
    pub theme_preference: String,

    #[serde(default, alias = "courseHistory", rename = "CourseHistory")]
    pub course_history: Vec<String>,

    #[serde(default, alias = "tokenUsageHistory", rename = "TokenUsageHistory")]
    pub token_usage_history: Vec<TokenRecord>,
}

fn default_preferred_model() -> String {
    "gemini-4-hydrogen".to_string()
}

fn default_theme() -> String {
    "Dark".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            api_key: None,
            encrypted_api_key: String::new(),
            last_output_path: String::new(),
            preferred_model_id: default_preferred_model(),
            theme_preference: default_theme(),
            course_history: Vec::new(),
            token_usage_history: Vec::new(),
        }
    }
}

impl AppSettings {
    pub fn tokens_this_week(&self) -> i64 {
        let now = Local::now();
        let days_since_monday = now.weekday().num_days_from_monday() as i64;
        let start_date = now.date_naive() - chrono::Duration::days(days_since_monday);
        let start_of_week = Local
            .from_local_datetime(&start_date.and_time(NaiveTime::MIN))
            .earliest()
            .unwrap_or(now);

        self.token_usage_history
            .iter()
            .filter_map(|rec| parse_timestamp(&rec.timestamp).map(|dt| (dt, rec)))
            .filter(|(dt, _)| *dt >= start_of_week)
            .map(|(_, rec)| rec.input_tokens + rec.output_tokens)
            .sum()
    }

    pub fn tokens_this_month(&self) -> i64 {
        let now = Local::now();
        let start_date = now.date_naive().with_day(1).unwrap_or(now.date_naive());
        let start_of_month = Local
            .from_local_datetime(&start_date.and_time(NaiveTime::MIN))
            .earliest()
            .unwrap_or(now);

        self.token_usage_history
            .iter()
            .filter_map(|rec| parse_timestamp(&rec.timestamp).map(|dt| (dt, rec)))
            .filter(|(dt, _)| *dt >= start_of_month)
            .map(|(_, rec)| rec.input_tokens + rec.output_tokens)
            .sum()
    }
}

pub fn parse_timestamp(raw: &str) -> Option<DateTime<Local>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some(dt.with_timezone(&Local));
    }
    // Handle .NET DateTime formats like "2026-11-25T13:20:00.1234567+01:00" or without timezone
    if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S%.f") {
        return Local.from_local_datetime(&naive).earliest();
    }
    if let Ok(naive) = chrono::NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S") {
        return Local.from_local_datetime(&naive).earliest();
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    #[serde(alias = "content", rename = "Content")]
    pub content: String,
    #[serde(alias = "isUser", alias = "is_user", rename = "IsUser")]
    pub is_user: bool,
    #[serde(default = "now_iso", alias = "timestamp", rename = "Timestamp")]
    pub timestamp: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistorySession {
    #[serde(alias = "id", rename = "Id")]
    pub id: String,
    #[serde(default = "now_iso", alias = "timestamp", rename = "Timestamp")]
    pub timestamp: String,
    #[serde(default, alias = "courseName", alias = "course_name", rename = "CourseName")]
    pub course_name: String,
    #[serde(default, alias = "lectureTitle", alias = "lecture_title", rename = "LectureTitle")]
    pub lecture_title: String,
    #[serde(default, alias = "slidesFileName", alias = "slides_file_name", rename = "SlidesFileName")]
    pub slides_file_name: String,
    #[serde(default, alias = "outputFilePath", alias = "output_file_path", rename = "OutputFilePath")]
    pub output_file_path: String,
    #[serde(default, alias = "format", rename = "Format", deserialize_with = "deserialize_output_format")]
    pub format: OutputFormat,
    #[serde(default, alias = "mode", rename = "Mode", deserialize_with = "deserialize_lecture_mode")]
    pub mode: LectureMode,
    #[serde(default, alias = "markdownContent", alias = "markdown_content", rename = "MarkdownContent")]
    pub markdown_content: String,
    #[serde(default, alias = "chatHistory", alias = "chat_history", rename = "ChatHistory")]
    pub chat_history: Vec<ChatMessage>,
}

/// Handles both string ("Obsidian"/"HTML"/"PDF") and legacy C# integer enum (0/1/2) formats!
fn deserialize_output_format<'de, D>(deserializer: D) -> Result<OutputFormat, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Number(n) => match n.as_u64() {
            Some(0) => Ok(OutputFormat::Obsidian),
            Some(1) => Ok(OutputFormat::HTML),
            Some(2) => Ok(OutputFormat::PDF),
            _ => Ok(OutputFormat::Obsidian),
        },
        serde_json::Value::String(s) => match s.to_lowercase().as_str() {
            "obsidian" => Ok(OutputFormat::Obsidian),
            "html" => Ok(OutputFormat::HTML),
            "pdf" => Ok(OutputFormat::PDF),
            _ => Ok(OutputFormat::Obsidian),
        },
        _ => Ok(OutputFormat::Obsidian),
    }
}

/// Handles both string ("MissedLecture"/"AttendedLecture") and legacy C# integer enum (0/1) formats!
fn deserialize_lecture_mode<'de, D>(deserializer: D) -> Result<LectureMode, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    match val {
        serde_json::Value::Number(n) => match n.as_u64() {
            Some(0) => Ok(LectureMode::MissedLecture),
            Some(1) => Ok(LectureMode::AttendedLecture),
            _ => Ok(LectureMode::MissedLecture),
        },
        serde_json::Value::String(s) => match s.to_lowercase().as_str() {
            "missedlecture" | "missed" => Ok(LectureMode::MissedLecture),
            "attendedlecture" | "attended" => Ok(LectureMode::AttendedLecture),
            _ => Ok(LectureMode::MissedLecture),
        },
        _ => Ok(LectureMode::MissedLecture),
    }
}

pub fn now_iso() -> String {
    Local::now().to_rfc3339()
}

/// Frontend-facing snapshot of settings & telemetry (never leaks plaintext key unnecessarily except when requested).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateSnapshot {
    pub has_api_key: bool,
    pub api_key: String,
    pub last_output_path: String,
    pub preferred_model_id: String,
    pub theme_preference: String,
    pub course_history: Vec<String>,
    pub tokens_this_week: i64,
    pub tokens_this_month: i64,
    pub total_generations: usize,
    pub imported_from_legacy: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistorySessionDto {
    pub id: String,
    pub timestamp: String,
    pub course_name: String,
    pub lecture_title: String,
    pub slides_file_name: String,
    pub output_file_path: String,
    pub file_exists: bool,
    pub format: OutputFormat,
    pub mode: LectureMode,
    pub markdown_content: String,
    pub chat_history: Vec<ChatMessageDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessageDto {
    pub content: String,
    pub is_user: bool,
    pub timestamp: String,
}

impl From<&ChatMessage> for ChatMessageDto {
    fn from(m: &ChatMessage) -> Self {
        Self {
            content: m.content.clone(),
            is_user: m.is_user,
            timestamp: m.timestamp.clone(),
        }
    }
}

impl From<&HistorySession> for HistorySessionDto {
    fn from(s: &HistorySession) -> Self {
        let exists = !s.output_file_path.trim().is_empty()
            && std::path::Path::new(&s.output_file_path).exists();
        Self {
            id: s.id.clone(),
            timestamp: s.timestamp.clone(),
            course_name: s.course_name.clone(),
            lecture_title: s.lecture_title.clone(),
            slides_file_name: s.slides_file_name.clone(),
            output_file_path: s.output_file_path.clone(),
            file_exists: exists,
            format: s.format,
            mode: s.mode,
            markdown_content: s.markdown_content.clone(),
            chat_history: s.chat_history.iter().map(ChatMessageDto::from).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideThumbnail {
    pub slide_number: u32,
    pub image_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenEstimate {
    pub estimated_tokens: i64,
    pub slide_count: usize,
    pub includes_vision: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheCleanupResult {
    pub file_count: usize,
    pub bytes_freed: u64,
    pub message: String,
}
