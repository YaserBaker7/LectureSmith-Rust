use crate::models::{parse_timestamp, ChatMessage, HistorySession, HistorySessionDto};
use crate::paths::AppPaths;
use std::fs;
use std::sync::Mutex;

pub struct HistoryStore {
    cache: Mutex<Vec<HistorySession>>,
}

impl HistoryStore {
    pub fn load_or_import() -> Self {
        let target = AppPaths::history_file();
        let sessions = if target.exists() {
            Self::read_history(&target, true)
        } else {
            let legacy = AppPaths::legacy_history_file();
            if legacy.exists() {
                // One-time read-only import from original LectureSmith
                let imported = Self::read_history(&legacy, false);
                let _ = Self::persist(&imported);
                imported
            } else {
                Vec::new()
            }
        };

        Self {
            cache: Mutex::new(sessions),
        }
    }

    fn read_history(path: &std::path::Path, backup_if_corrupt: bool) -> Vec<HistorySession> {
        match fs::read_to_string(path) {
            Ok(raw) => match serde_json::from_str::<Vec<HistorySession>>(&raw) {
                Ok(mut list) => {
                    Self::sort_newest_first(&mut list);
                    list
                }
                Err(_) => {
                    if backup_if_corrupt {
                        AppPaths::backup_corrupt_file(path);
                    }
                    Vec::new()
                }
            },
            Err(_) => Vec::new(),
        }
    }

    fn sort_newest_first(list: &mut [HistorySession]) {
        list.sort_by(|a, b| {
            let ta = parse_timestamp(&a.timestamp);
            let tb = parse_timestamp(&b.timestamp);
            tb.cmp(&ta)
        });
    }

    pub fn list(&self) -> Vec<HistorySessionDto> {
        let guard = self.cache.lock().unwrap();
        guard.iter().map(HistorySessionDto::from).collect()
    }

    pub fn get(&self, session_id: &str) -> Option<HistorySession> {
        let guard = self.cache.lock().unwrap();
        guard.iter().find(|s| s.id == session_id).cloned()
    }

    pub fn save_session(&self, session: HistorySession) {
        let mut guard = self.cache.lock().unwrap();
        if let Some(existing) = guard.iter_mut().find(|s| s.id == session.id) {
            *existing = session;
        } else {
            guard.insert(0, session);
        }
        Self::sort_newest_first(&mut guard);
        let _ = Self::persist(&guard);
    }

    pub fn append_chat_exchange(&self, session_id: &str, user_msg: ChatMessage, ai_msg: ChatMessage) {
        let mut guard = self.cache.lock().unwrap();
        if let Some(existing) = guard.iter_mut().find(|s| s.id == session_id) {
            existing.chat_history.push(user_msg);
            existing.chat_history.push(ai_msg);
            let _ = Self::persist(&guard);
        }
    }

    pub fn delete_session(&self, session_id: &str) {
        let mut guard = self.cache.lock().unwrap();
        let before = guard.len();
        guard.retain(|s| s.id != session_id);
        if guard.len() != before {
            let _ = Self::persist(&guard);
        }
    }

    pub fn clear(&self) {
        let mut guard = self.cache.lock().unwrap();
        guard.clear();
        let _ = fs::remove_file(AppPaths::history_file());
    }

    fn persist(sessions: &[HistorySession]) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(sessions)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        AppPaths::write_all_text_atomic(&AppPaths::history_file(), &json)
    }
}
