use crate::crypto::{protect_secret, unprotect_secret};
use crate::models::{AppSettings, AppStateSnapshot, TokenRecord};
use crate::paths::AppPaths;
use std::fs;
use std::sync::Mutex;

pub struct SettingsStore {
    inner: Mutex<AppSettings>,
    imported_from_legacy: Mutex<bool>,
}

impl SettingsStore {
    pub fn load_or_import() -> Self {
        let target = AppPaths::settings_file();
        let mut imported = false;

        let settings = if target.exists() {
            Self::read_settings_file(&target, true)
        } else {
            let legacy = AppPaths::legacy_settings_file();
            if legacy.exists() {
                // One-time read-only import from original LectureSmith — never writes to legacy path!
                let mut s = Self::read_settings_file(&legacy, false);
                Self::migrate_plaintext_key(&mut s);
                imported = true;
                let _ = Self::persist_settings(&s);
                s
            } else {
                AppSettings::default()
            }
        };

        Self {
            inner: Mutex::new(settings),
            imported_from_legacy: Mutex::new(imported),
        }
    }

    fn read_settings_file(path: &std::path::Path, backup_if_corrupt: bool) -> AppSettings {
        match fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<AppSettings>(&raw) {
                Ok(mut s) => {
                    if Self::migrate_plaintext_key(&mut s) && backup_if_corrupt {
                        let _ = Self::persist_settings(&s);
                    }
                    s
                }
                Err(_) => {
                    if backup_if_corrupt {
                        AppPaths::backup_corrupt_file(path);
                    }
                    AppSettings::default()
                }
            },
            Err(_) => AppSettings::default(),
        }
    }

    fn migrate_plaintext_key(s: &mut AppSettings) -> bool {
        if let Some(plain) = s.api_key.clone() {
            if !plain.trim().is_empty() && s.encrypted_api_key.trim().is_empty() {
                s.encrypted_api_key = protect_secret(plain.trim());
                s.api_key = None;
                return true;
            }
        }
        false
    }

    pub fn get_api_key(&self) -> String {
        let guard = self.inner.lock().unwrap();
        if !guard.encrypted_api_key.trim().is_empty() {
            let decrypted = unprotect_secret(&guard.encrypted_api_key);
            if !decrypted.trim().is_empty() {
                return decrypted;
            }
        }
        if let Some(ref plain) = guard.api_key {
            if !plain.trim().is_empty() {
                return plain.trim().to_string();
            }
        }
        // Fallback to environment variables
        std::env::var("GEMINI_API_KEY")
            .or_else(|_| std::env::var("GOOGLE_API_KEY"))
            .map(|k| k.trim().to_string())
            .unwrap_or_default()
    }

    pub fn set_api_key(&self, api_key: &str) {
        let mut guard = self.inner.lock().unwrap();
        let trimmed = api_key.trim();
        guard.encrypted_api_key = if trimmed.is_empty() {
            String::new()
        } else {
            protect_secret(trimmed)
        };
        guard.api_key = None;
        let _ = Self::persist_settings(&guard);
    }

    pub fn set_theme(&self, theme: &str) {
        let mut guard = self.inner.lock().unwrap();
        guard.theme_preference = if theme.eq_ignore_ascii_case("light") {
            "Light".to_string()
        } else {
            "Dark".to_string()
        };
        let _ = Self::persist_settings(&guard);
    }

    pub fn set_preferred_model(&self, model_id: &str) {
        let mut guard = self.inner.lock().unwrap();
        guard.preferred_model_id = model_id.to_string();
        let _ = Self::persist_settings(&guard);
    }

    pub fn set_last_output_path(&self, path: &str) {
        let mut guard = self.inner.lock().unwrap();
        guard.last_output_path = path.to_string();
        let _ = Self::persist_settings(&guard);
    }

    pub fn add_course(&self, course: &str) {
        let trimmed = course.trim();
        if trimmed.is_empty() {
            return;
        }
        let mut guard = self.inner.lock().unwrap();
        if !guard.course_history.iter().any(|c| c == trimmed) {
            guard.course_history.insert(0, trimmed.to_string());
            let _ = Self::persist_settings(&guard);
        }
    }

    pub fn remove_course(&self, course: &str) {
        let mut guard = self.inner.lock().unwrap();
        guard.course_history.retain(|c| c != course);
        let _ = Self::persist_settings(&guard);
    }

    pub fn record_tokens(&self, input_tokens: i64, output_tokens: i64) {
        let mut guard = self.inner.lock().unwrap();
        guard.token_usage_history.push(TokenRecord {
            timestamp: crate::models::now_iso(),
            input_tokens,
            output_tokens,
        });
        if guard.token_usage_history.len() > 1000 {
            let excess = guard.token_usage_history.len() - 1000;
            guard.token_usage_history.drain(0..excess);
        }
        let _ = Self::persist_settings(&guard);
    }

    pub fn reset_all(&self) {
        let mut guard = self.inner.lock().unwrap();
        *guard = AppSettings::default();
        *self.imported_from_legacy.lock().unwrap() = false;

        // Only clean LectureSmithRust directories — NEVER touch original LectureSmith or user notes!
        for dir in [
            AppPaths::app_data_dir(),
            AppPaths::local_app_data_dir(),
            AppPaths::temp_dir(),
        ] {
            if dir.exists()
                && dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|n| n.eq_ignore_ascii_case("LectureSmithRust"))
                    .unwrap_or(false)
            {
                let _ = fs::remove_dir_all(&dir);
            }
        }
        let _ = Self::persist_settings(&guard);
    }

    pub fn snapshot(&self) -> AppStateSnapshot {
        let api_key = self.get_api_key();
        let guard = self.inner.lock().unwrap();
        let imported = *self.imported_from_legacy.lock().unwrap();
        AppStateSnapshot {
            has_api_key: !api_key.trim().is_empty(),
            api_key,
            last_output_path: guard.last_output_path.clone(),
            preferred_model_id: guard.preferred_model_id.clone(),
            theme_preference: guard.theme_preference.clone(),
            course_history: guard.course_history.clone(),
            tokens_this_week: guard.tokens_this_week(),
            tokens_this_month: guard.tokens_this_month(),
            total_generations: guard.token_usage_history.len(),
            imported_from_legacy: imported,
        }
    }

    fn persist_settings(settings: &AppSettings) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(settings)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        AppPaths::write_all_text_atomic(&AppPaths::settings_file(), &json)
    }
}
