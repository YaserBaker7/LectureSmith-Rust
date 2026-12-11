pub mod catalog;
pub mod commands;
pub mod crypto;
pub mod exporter;
pub mod gemini;
pub mod generator;
pub mod history;
pub mod math_formatter;
pub mod models;
pub mod ocr;
pub mod paths;
pub mod pdf;
pub mod prompts;
pub mod settings;

use commands::AppState;
use paths::AppPaths;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    AppPaths::run_background_temp_cleanup();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::get_initial_state,
            commands::validate_and_load_models,
            commands::set_theme,
            commands::set_preferred_model,
            commands::set_last_output_path,
            commands::remove_course,
            commands::estimate_tokens,
            commands::get_slide_thumbnails,
            commands::start_generation,
            commands::cancel_generation,
            commands::list_history,
            commands::delete_history_session,
            commands::resolve_slide_images_for_output,
            commands::send_chat_message,
            commands::copy_to_clipboard,
            commands::open_file,
            commands::open_folder_select,
            commands::cleanup_cache,
            commands::reset_all_data,
        ])
        .run(tauri::generate_context!())
        .expect("error while running LectureSmith");
}
