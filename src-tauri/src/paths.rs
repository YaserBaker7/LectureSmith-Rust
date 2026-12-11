use chrono::Local;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub struct AppPaths;

impl AppPaths {
    /// Separate data folder for the Rust version (%APPDATA%\LectureSmithRust)
    /// so the original C# LectureSmith app data is never modified or deleted.
    pub fn app_data_dir() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            PathBuf::from(appdata).join("LectureSmithRust")
        } else if let Some(base) = directories::BaseDirs::new() {
            base.config_dir().join("LectureSmithRust")
        } else {
            PathBuf::from(".lecturesmith-rust")
        }
    }

    /// Read-only legacy data folder (%APPDATA%\LectureSmith) used solely for one-time import.
    pub fn legacy_app_data_dir() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            PathBuf::from(appdata).join("LectureSmith")
        } else if let Some(base) = directories::BaseDirs::new() {
            base.config_dir().join("LectureSmith")
        } else {
            PathBuf::from(".lecturesmith-legacy")
        }
    }

    pub fn local_app_data_dir() -> PathBuf {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            PathBuf::from(local).join("LectureSmithRust")
        } else if let Some(base) = directories::BaseDirs::new() {
            base.data_local_dir().join("LectureSmithRust")
        } else {
            PathBuf::from(".lecturesmith-rust-local")
        }
    }

    pub fn legacy_local_app_data_dir() -> PathBuf {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            PathBuf::from(local).join("LectureSmith")
        } else {
            PathBuf::from(".lecturesmith-legacy-local")
        }
    }

    pub fn temp_dir() -> PathBuf {
        std::env::temp_dir().join("LectureSmithRust")
    }

    pub fn settings_file() -> PathBuf {
        Self::app_data_dir().join("settings.json")
    }

    pub fn history_file() -> PathBuf {
        Self::app_data_dir().join("history.json")
    }

    pub fn legacy_settings_file() -> PathBuf {
        Self::legacy_app_data_dir().join("settings.json")
    }

    pub fn legacy_history_file() -> PathBuf {
        Self::legacy_app_data_dir().join("history.json")
    }

    pub fn tessdata_dir() -> PathBuf {
        Self::local_app_data_dir().join("tessdata")
    }

    /// Strips invalid Windows/POSIX filename characters and ensures a safe non-empty filename.
    pub fn sanitize_file_name(name: Option<&str>, fallback: &str) -> String {
        let Some(raw) = name else {
            return fallback.to_string();
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return fallback.to_string();
        }

        const INVALID: &[char] = &['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
        let mut out = String::with_capacity(trimmed.len());
        for ch in trimmed.chars() {
            if INVALID.contains(&ch) || (ch as u32) < 32 {
                out.push('_');
            } else {
                out.push(ch);
            }
        }

        let cleaned = out.trim().trim_end_matches('.');
        if cleaned.is_empty() {
            fallback.to_string()
        } else {
            cleaned.to_string()
        }
    }

    /// Computes a deterministic 16-hex-character key for a file based on canonical path, size, and mtime.
    pub fn compute_file_cache_key(file_path: &str, variant: &str) -> String {
        let abs = fs::canonicalize(file_path).unwrap_or_else(|_| PathBuf::from(file_path));
        let path_upper = abs.to_string_lossy().to_uppercase();

        let (size, mtime_nanos) = match fs::metadata(&abs) {
            Ok(meta) => {
                let len = meta.len();
                let nanos = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                (len, nanos)
            }
            Err(_) => (0, 0),
        };

        let payload = format!("{path_upper}|{size}|{mtime_nanos}|{variant}");
        let hash = Sha256::digest(payload.as_bytes());
        hex::encode_upper(&hash[..8])
    }

    /// Atomically writes UTF-8 text via a sibling temporary file + rename.
    pub fn write_all_text_atomic(target: &Path, content: &str) -> std::io::Result<()> {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }

        let temp_name = format!(
            "{}.{}.tmp",
            target
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("file"),
            Uuid::new_v4().simple()
        );
        let temp_path = target.with_file_name(temp_name);

        let write_result = fs::write(&temp_path, content.as_bytes());
        if let Err(err) = write_result {
            let _ = fs::remove_file(&temp_path);
            return Err(err);
        }

        // On Windows, fs::rename replaces existing target if we remove/replace cleanly
        #[cfg(windows)]
        {
            if let Err(_) = fs::rename(&temp_path, target) {
                let _ = fs::copy(&temp_path, target)?;
                let _ = fs::remove_file(&temp_path);
            }
        }
        #[cfg(not(windows))]
        {
            if let Err(err) = fs::rename(&temp_path, target) {
                let _ = fs::remove_file(&temp_path);
                return Err(err);
            }
        }

        Ok(())
    }

    pub fn backup_corrupt_file(path: &Path) {
        if !path.exists() {
            return;
        }
        let stamp = Local::now().format("%Y%m%d%H%M%S");
        let backup = PathBuf::from(format!("{}.corrupt.{stamp}.bak", path.display()));
        let _ = fs::copy(path, backup);
    }

    /// Sweeps temporary slide cache folders older than 24 hours on startup.
    pub fn run_background_temp_cleanup() {
        std::thread::spawn(|| {
            let temp = Self::temp_dir();
            let Ok(entries) = fs::read_dir(&temp) else {
                return;
            };
            let cutoff = std::time::SystemTime::now()
                .checked_sub(std::time::Duration::from_secs(24 * 60 * 60))
                .unwrap_or(std::time::UNIX_EPOCH);

            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if let Ok(meta) = entry.metadata() {
                        if let Ok(modified) = meta.modified() {
                            if modified < cutoff {
                                let _ = fs::remove_dir_all(&path);
                            }
                        }
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_file_name_handles_invalid_chars_and_fallback() {
        assert_eq!(
            "CS101_ Intro _ Basics",
            AppPaths::sanitize_file_name(Some("CS101: Intro / Basics"), "Lecture")
        );
        assert_eq!("Lecture", AppPaths::sanitize_file_name(Some("   "), "Lecture"));
        assert_eq!("Lecture", AppPaths::sanitize_file_name(None, "Lecture"));
    }

    #[test]
    fn compute_file_cache_key_is_deterministic_and_distinct() {
        let k1 = AppPaths::compute_file_cache_key(r"C:\CourseA\Lecture1.pdf", "full");
        let k1_again = AppPaths::compute_file_cache_key(r"C:\CourseA\Lecture1.pdf", "full");
        let k2 = AppPaths::compute_file_cache_key(r"C:\CourseB\Lecture1.pdf", "full");
        let k_prev = AppPaths::compute_file_cache_key(r"C:\CourseA\Lecture1.pdf", "preview");

        assert_eq!(k1, k1_again);
        assert_ne!(k1, k2);
        assert_ne!(k1, k_prev);
        assert_eq!(k1.len(), 16);
    }
}
