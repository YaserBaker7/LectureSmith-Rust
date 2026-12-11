use crate::catalog::ModelCatalogService;
use crate::exporter;
use crate::gemini::{GeminiClient, ModelCallConfig};
use crate::generator::{self, GenerationCallbacks};
use crate::history::HistoryStore;
use crate::models::{
    now_iso, AppStateSnapshot, CacheCleanupResult, ChatMessage, GenerationRequest,
    GenerationResult, HistorySession, HistorySessionDto, ModelValidationResult, ProgressUpdate,
    SlideProcessingMode, SlideThumbnail, TokenEstimate, UploadedBook,
};
use crate::paths::AppPaths;
use crate::pdf;
use crate::prompts;
use crate::settings::SettingsStore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, State};
use tokio_util::sync::CancellationToken;

pub struct AppState {
    pub settings: SettingsStore,
    pub history: HistoryStore,
    pub catalog: ModelCatalogService,
    pub gemini: GeminiClient,
    pub active_generation_ct: Mutex<Option<CancellationToken>>,
    pub is_generating: Mutex<bool>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            settings: SettingsStore::load_or_import(),
            history: HistoryStore::load_or_import(),
            catalog: ModelCatalogService::new(),
            gemini: GeminiClient::new(),
            active_generation_ct: Mutex::new(None),
            is_generating: Mutex::new(false),
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ChatChunkEvent {
    stream_id: String,
    chunk: String,
}

struct TauriGenCallbacks {
    app: AppHandle,
}

impl GenerationCallbacks for TauriGenCallbacks {
    fn on_progress(&self, update: ProgressUpdate) {
        let _ = self.app.emit("generation:progress", update);
    }
    fn on_live_chunk(&self, chunk: String) {
        let _ = self.app.emit("generation:chunk", chunk);
    }
    fn on_reset_preview(&self, markdown: String) {
        let _ = self.app.emit("generation:reset_preview", markdown);
    }
    fn on_slide_images_ready(&self, paths: Vec<String>) {
        let _ = self.app.emit("generation:slides_ready", paths);
    }
}

#[tauri::command]
pub fn get_initial_state(state: State<'_, AppState>) -> AppStateSnapshot {
    state.settings.snapshot()
}

#[tauri::command]
pub async fn validate_and_load_models(
    state: State<'_, AppState>,
    api_key: String,
    persist: bool,
) -> Result<ModelValidationResult, String> {
    let trimmed = api_key.trim().to_string();
    let res = state.catalog.validate_and_fetch_models(&trimmed).await;
    if res.is_key_valid && persist {
        state.settings.set_api_key(&trimmed);
    }
    Ok(res)
}

#[tauri::command]
pub fn set_theme(state: State<'_, AppState>, theme: String) -> AppStateSnapshot {
    state.settings.set_theme(&theme);
    state.settings.snapshot()
}

#[tauri::command]
pub fn set_preferred_model(state: State<'_, AppState>, model_id: String) {
    if !model_id.trim().is_empty() {
        state.settings.set_preferred_model(model_id.trim());
    }
}

#[tauri::command]
pub fn set_last_output_path(state: State<'_, AppState>, path: String) {
    state.settings.set_last_output_path(path.trim());
}

#[tauri::command]
pub fn remove_course(state: State<'_, AppState>, course: String) -> AppStateSnapshot {
    state.settings.remove_course(&course);
    state.settings.snapshot()
}

#[tauri::command]
pub async fn estimate_tokens(
    slides_path: String,
    books: Vec<UploadedBook>,
    slide_processing: SlideProcessingMode,
) -> Result<TokenEstimate, String> {
    if slides_path.trim().is_empty() || !Path::new(&slides_path).exists() {
        return Err("Slides PDF not found.".to_string());
    }

    tokio::task::spawn_blocking(move || {
        let ct = CancellationToken::new();
        let slide_texts = pdf::extract_text_sync(&slides_path, None, None, &ct)
            .map_err(|e| e.to_string())?;
        let slide_count = slide_texts.len();
        let mut total_chars: usize = slide_texts.iter().map(|s| s.len()).sum();

        for book in &books {
            if !Path::new(&book.file_path).exists() {
                continue;
            }
            let (start_p, end_p) = prompts::parse_page_range(&book.chapter_info);
            if let Ok(pages) = pdf::extract_text_sync(&book.file_path, start_p, end_p, &ct) {
                total_chars += pages.iter().map(|p| p.len()).sum::<usize>();
            }
        }

        let mut estimated_tokens = (total_chars as i64) / 4 + 1500;
        let includes_vision = slide_processing == SlideProcessingMode::VisionAI;
        if includes_vision {
            estimated_tokens += (slide_count as i64) * 1000;
        }

        Ok(TokenEstimate {
            estimated_tokens,
            slide_count,
            includes_vision,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_slide_thumbnails(slides_path: String) -> Result<Vec<SlideThumbnail>, String> {
    if slides_path.trim().is_empty() || !Path::new(&slides_path).exists() {
        return Err("Slides PDF not found.".to_string());
    }

    tokio::task::spawn_blocking(move || {
        let ct = CancellationToken::new();
        let paths = pdf::get_or_extract_slides_sync(&slides_path, true, |_, _| {}, &ct)
            .map_err(|e| e.to_string())?;

        Ok(paths
            .into_iter()
            .enumerate()
            .map(|(i, p)| SlideThumbnail {
                slide_number: (i + 1) as u32,
                image_path: p,
            })
            .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn start_generation(
    app: AppHandle,
    state: State<'_, AppState>,
    req: GenerationRequest,
) -> Result<GenerationResult, String> {
    {
        let mut busy = state.is_generating.lock().unwrap();
        if *busy {
            return Err("Note generation is already in progress.".to_string());
        }
        *busy = true;
    }

    let ct = CancellationToken::new();
    {
        let mut active = state.active_generation_ct.lock().unwrap();
        *active = Some(ct.clone());
    }

    let api_key = state.settings.get_api_key();
    if api_key.trim().is_empty() {
        *state.is_generating.lock().unwrap() = false;
        *state.active_generation_ct.lock().unwrap() = None;
        return Err("Configure a valid Gemini API key in Settings first.".to_string());
    }

    if !req.course_name.trim().is_empty() {
        state.settings.add_course(&req.course_name);
    }
    if !req.output_path.trim().is_empty() {
        state.settings.set_last_output_path(&req.output_path);
    }
    if !req.selected_model_id.trim().is_empty() {
        state.settings.set_preferred_model(&req.selected_model_id);
    }

    let callbacks = TauriGenCallbacks { app: app.clone() };
    let gen_res =
        generator::generate_lecture_notes(&state.gemini, &api_key, &req, &callbacks, &ct).await;

    let final_res = match gen_res {
        Ok(mut result) => {
            callbacks.on_progress(ProgressUpdate {
                message: "Exporting notes...".to_string(),
                percentage: 96,
            });
            match exporter::export_notes(&result, &req, &ct).await {
                Ok(output_file) => {
                    result.output_file_path = output_file.clone();

                    let title = generator::extract_lecture_title(&result.markdown_content)
                        .unwrap_or_else(|| {
                            Path::new(&req.slides_file_name)
                                .file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Lecture Notes")
                                .to_string()
                        });

                    let session_id = uuid::Uuid::new_v4().simple().to_string();
                    let session = HistorySession {
                        id: session_id.clone(),
                        timestamp: now_iso(),
                        course_name: req.course_name.trim().to_string(),
                        lecture_title: title,
                        slides_file_name: req.slides_file_name.clone(),
                        output_file_path: output_file,
                        format: req.format,
                        mode: req.mode,
                        markdown_content: result.markdown_content.clone(),
                        chat_history: Vec::new(),
                    };
                    state.history.save_session(session);
                    state
                        .settings
                        .record_tokens(result.input_tokens, result.output_tokens);

                    result.session_id = session_id;

                    callbacks.on_progress(ProgressUpdate {
                        message: "Ready".to_string(),
                        percentage: 100,
                    });
                    Ok(result)
                }
                Err(e) => Err(format_generation_error(&e.to_string(), ct.is_cancelled())),
            }
        }
        Err(e) => Err(format_generation_error(&e.to_string(), ct.is_cancelled())),
    };

    *state.active_generation_ct.lock().unwrap() = None;
    *state.is_generating.lock().unwrap() = false;

    final_res
}

fn format_generation_error(msg: &str, was_cancelled: bool) -> String {
    if was_cancelled || msg.to_lowercase().contains("cancelled") {
        return "Generation cancelled.".to_string();
    }
    if msg.contains("503") || msg.to_lowercase().contains("high demand") {
        return "Selected model is experiencing temporary high demand (503). Try switching to another Gemini model."
            .to_string();
    }
    msg.to_string()
}

#[tauri::command]
pub fn cancel_generation(state: State<'_, AppState>) {
    if let Some(ref ct) = *state.active_generation_ct.lock().unwrap() {
        ct.cancel();
    }
}

#[tauri::command]
pub fn list_history(state: State<'_, AppState>) -> Vec<HistorySessionDto> {
    state.history.list()
}

#[tauri::command]
pub fn delete_history_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Vec<HistorySessionDto> {
    state.history.delete_session(&session_id);
    state.history.list()
}

#[tauri::command]
pub fn resolve_slide_images_for_output(output_file_path: String) -> Vec<String> {
    if output_file_path.trim().is_empty() {
        return Vec::new();
    }
    let Some(dir) = Path::new(&output_file_path).parent() else {
        return Vec::new();
    };
    let slides_dir = dir.join("slides");
    if !slides_dir.exists() {
        return Vec::new();
    }

    let mut files: Vec<PathBuf> = fs::read_dir(&slides_dir)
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
    files.sort_by_key(|p| pdf::get_slide_number(p));
    files
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSendRequest {
    pub stream_id: String,
    pub session_id: Option<String>,
    pub model_id: String,
    pub thinking_enabled: bool,
    pub output_token_limit: Option<i32>,
    pub supports_thinking: Option<bool>,
    pub lecture_markdown: String,
    pub history: Vec<ChatMessageInput>,
    pub message: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatMessageInput {
    pub content: String,
    pub is_user: bool,
    #[serde(default)]
    pub timestamp: String,
}

#[tauri::command]
pub async fn send_chat_message(
    app: AppHandle,
    state: State<'_, AppState>,
    req: ChatSendRequest,
) -> Result<String, String> {
    let api_key = state.settings.get_api_key();
    if api_key.trim().is_empty() || req.model_id.trim().is_empty() {
        return Err("Configure a valid API key and select a model in Settings first.".to_string());
    }

    let prev: Vec<ChatMessage> = req
        .history
        .into_iter()
        .map(|m| ChatMessage {
            content: m.content,
            is_user: m.is_user,
            timestamp: if m.timestamp.is_empty() {
                now_iso()
            } else {
                m.timestamp
            },
        })
        .collect();

    let cfg = ModelCallConfig {
        api_key,
        model_id: req.model_id,
        thinking_enabled: req.thinking_enabled,
        output_token_limit: req.output_token_limit,
        supports_thinking: req.supports_thinking,
    };

    let ct = CancellationToken::new();
    let stream_id = req.stream_id.clone();
    let app_clone = app.clone();

    let (reply, usage) = state
        .gemini
        .send_chat_stream(
            &cfg,
            prompts::FOLLOW_UP_CHAT_SYSTEM_PROMPT,
            &req.lecture_markdown,
            &prev,
            req.message.trim(),
            |chunk| {
                let _ = app_clone.emit(
                    "chat:chunk",
                    ChatChunkEvent {
                        stream_id: stream_id.clone(),
                        chunk,
                    },
                );
            },
            &ct,
        )
        .await
        .map_err(|e| e.to_string())?;

    if usage.input_tokens > 0 || usage.output_tokens > 0 {
        state
            .settings
            .record_tokens(usage.input_tokens, usage.output_tokens);
    }

    if let Some(ref sid) = req.session_id {
        if !sid.trim().is_empty() {
            state.history.append_chat_exchange(
                sid,
                ChatMessage {
                    content: req.message.trim().to_string(),
                    is_user: true,
                    timestamp: now_iso(),
                },
                ChatMessage {
                    content: reply.clone(),
                    is_user: false,
                    timestamp: now_iso(),
                },
            );
        }
    }

    Ok(reply)
}

#[tauri::command]
pub fn copy_to_clipboard(text: String) -> Result<(), String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    cb.set_text(text).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_file(path: String) -> Result<(), String> {
    if path.trim().is_empty() || !Path::new(&path).exists() {
        return Err("File no longer exists on disk.".to_string());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        Command::new("cmd")
            .args(["/C", "start", "", &path])
            .creation_flags(0x08000000)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn open_folder_select(path: String) -> Result<(), String> {
    if path.trim().is_empty() {
        return Err("No path specified.".to_string());
    }
    let cleaned = path.trim().replace('/', "\\");
    let win_path = cleaned.strip_prefix(r"\\?\").unwrap_or(&cleaned);
    let p = Path::new(win_path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if p.exists() {
            // explorer.exe requires `/select,"<path>"` (quotes around path only, NOT around `/select,`)
            Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{win_path}\""))
                .spawn()
                .map_err(|e| e.to_string())?;
        } else if let Some(parent) = p.parent() {
            if parent.exists() {
                Command::new("explorer.exe")
                    .arg(parent)
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub fn cleanup_cache(state: State<'_, AppState>) -> Result<CacheCleanupResult, String> {
    if *state.is_generating.lock().unwrap() {
        return Err("Wait for active note generation to finish before clearing cache.".to_string());
    }

    let temp_dir = AppPaths::temp_dir();
    if !temp_dir.exists() {
        return Ok(CacheCleanupResult {
            file_count: 0,
            bytes_freed: 0,
            message: "Cache is already empty.".to_string(),
        });
    }

    let (count, bytes) = count_dir_files(&temp_dir);
    fs::remove_dir_all(&temp_dir).map_err(|e| format!("Cleanup failed: {e}"))?;
    let mb = bytes as f64 / (1024.0 * 1024.0);

    Ok(CacheCleanupResult {
        file_count: count,
        bytes_freed: bytes,
        message: format!("Cleaned {count} cached files ({mb:.1} MB)."),
    })
}

fn count_dir_files(dir: &Path) -> (usize, u64) {
    let mut count = 0usize;
    let mut bytes = 0u64;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let (c, b) = count_dir_files(&path);
                count += c;
                bytes += b;
            } else if let Ok(meta) = entry.metadata() {
                count += 1;
                bytes += meta.len();
            }
        }
    }
    (count, bytes)
}

#[tauri::command]
pub fn reset_all_data(state: State<'_, AppState>) -> Result<AppStateSnapshot, String> {
    if *state.is_generating.lock().unwrap() {
        return Err("Cannot reset while generation is in progress.".to_string());
    }
    state.history.clear();
    state.settings.reset_all();
    Ok(state.settings.snapshot())
}
