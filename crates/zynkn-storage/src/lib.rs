//! Persistence interfaces for ZynkN (SQLite + FTS5 + vectors planned in Hito 1/2).

use serde::{Deserialize, Serialize};
use thiserror::Error;
use zynkn_core::TabId;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub visit_count: u32,
    pub last_visited_epoch_secs: u64,
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("storage I/O error: {0}")]
    Io(String),
}

pub trait StorageStore: Send + Sync {
    fn record_visit(&mut self, tab_id: TabId, url: &str, title: &str, epoch_secs: u64) -> Result<(), StorageError>;
    fn search_history(&self, query: &str, limit: usize) -> Result<Vec<HistoryEntry>, StorageError>;
}

/// Lightweight in-memory store used during Hito 0 before SQLite + FTS5 lands.
#[derive(Default)]
pub struct InMemoryStore {
    history: Vec<HistoryEntry>,
}

impl StorageStore for InMemoryStore {
    fn record_visit(&mut self, _tab_id: TabId, url: &str, title: &str, epoch_secs: u64) -> Result<(), StorageError> {
        if let Some(entry) = self.history.iter_mut().find(|e| e.url == url) {
            entry.visit_count += 1;
            entry.title = title.to_string();
            entry.last_visited_epoch_secs = epoch_secs;
        } else {
            self.history.push(HistoryEntry {
                url: url.to_string(),
                title: title.to_string(),
                visit_count: 1,
                last_visited_epoch_secs: epoch_secs,
            });
        }
        Ok(())
    }

    fn search_history(&self, query: &str, limit: usize) -> Result<Vec<HistoryEntry>, StorageError> {
        let q = query.to_lowercase();
        Ok(self
            .history
            .iter()
            .filter(|e| e.url.to_lowercase().contains(&q) || e.title.to_lowercase().contains(&q))
            .take(limit)
            .cloned()
            .collect())
    }
}
