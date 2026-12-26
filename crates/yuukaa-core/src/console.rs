use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

pub const DEFAULT_CONSOLE_CAPACITY: usize = 1_000;
const MAX_REPL_HISTORY: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsoleLevel {
    Log,
    Info,
    Warn,
    Error,
    Debug,
    Blocked,
    Net,
}

impl ConsoleLevel {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "info" => Self::Info,
            "warn" | "warning" => Self::Warn,
            "error" | "err" => Self::Error,
            "debug" => Self::Debug,
            "blocked" | "blk" | "shield" => Self::Blocked,
            "net" | "network" => Self::Net,
            _ => Self::Log,
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Self::Log => "LOG",
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERR",
            Self::Debug => "DBG",
            Self::Blocked => "BLK",
            Self::Net => "NET",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsoleEntry {
    pub id: u64,
    pub timestamp: String,
    pub level: ConsoleLevel,
    pub message: String,
    pub source: String,
}

/// Bounded in-memory console log buffer per tab (prevents RAM growth on noisy sites).
#[derive(Debug, Clone)]
pub struct ConsoleBuffer {
    capacity: usize,
    next_id: u64,
    entries: VecDeque<ConsoleEntry>,
    error_count: u64,
    repl_history: Vec<String>,
}

impl Default for ConsoleBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_CONSOLE_CAPACITY)
    }
}

impl ConsoleBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity: capacity.max(10),
            next_id: 1,
            entries: VecDeque::new(),
            error_count: 0,
            repl_history: Vec::new(),
        }
    }

    pub fn push(
        &mut self,
        timestamp: impl Into<String>,
        level: ConsoleLevel,
        message: impl Into<String>,
        source: impl Into<String>,
    ) -> ConsoleEntry {
        let entry = ConsoleEntry {
            id: self.next_id,
            timestamp: timestamp.into(),
            level,
            message: message.into(),
            source: source.into(),
        };
        self.next_id += 1;
        if level == ConsoleLevel::Error {
            self.error_count += 1;
        }
        if self.entries.len() >= self.capacity
            && let Some(old) = self.entries.pop_front()
            && old.level == ConsoleLevel::Error
            && self.error_count > 0
        {
            self.error_count -= 1;
        }
        self.entries.push_back(entry.clone());
        entry
    }

    pub fn error_count(&self) -> u64 {
        self.error_count
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.error_count = 0;
    }

    pub fn filter(&self, level: Option<ConsoleLevel>, search: &str) -> Vec<&ConsoleEntry> {
        let q = search.trim().to_ascii_lowercase();
        self.entries
            .iter()
            .filter(|e| level.is_none_or(|lvl| e.level == lvl))
            .filter(|e| {
                q.is_empty()
                    || e.message.to_ascii_lowercase().contains(&q)
                    || e.source.to_ascii_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn format_copy_all(&self) -> String {
        self.entries
            .iter()
            .map(|e| format!("{} {:<4} {} ({})", e.timestamp, e.level.tag(), e.message, e.source))
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn record_repl(&mut self, cmd: impl Into<String>) {
        let c = cmd.into();
        if c.trim().is_empty() {
            return;
        }
        if self.repl_history.last() != Some(&c) {
            self.repl_history.push(c);
            if self.repl_history.len() > MAX_REPL_HISTORY {
                self.repl_history.remove(0);
            }
        }
    }

    pub fn repl_history(&self) -> &[String] {
        &self.repl_history
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_caps_memory_and_tracks_error_badge() {
        let mut buf = ConsoleBuffer::new(10);
        for i in 0..15 {
            let lvl = if i < 6 {
                ConsoleLevel::Error
            } else {
                ConsoleLevel::Log
            };
            buf.push("12:00:00", lvl, format!("msg {i}"), "app.js");
        }
        assert_eq!(buf.len(), 10);
        // Only entry id 6 (index 5) remains as an Error after evicting first 5.
        assert_eq!(buf.error_count(), 1);
        assert_eq!(buf.filter(Some(ConsoleLevel::Error), "").len(), 1);
        assert_eq!(buf.filter(None, "msg 14").len(), 1);
    }
}
