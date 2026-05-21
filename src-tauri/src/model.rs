// src-tauri/src/model.rs
// Shared data model: the "data contract" between Rust scanner and frontend.
// Mirrors the output of inspect-sessions.mjs.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Running,  // employee typing
    Waiting,  // employee looking at you, "?" — INFERRED, not a real signal
    Idle,     // slumped on desk / coffee
    Offline,  // desk empty, lights off
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Agent {
    ClaudeCode,
    Codex,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Usage {
    pub input: Option<u64>,
    pub output: Option<u64>,
    pub cache_read: Option<u64>,
    pub cache_write: Option<u64>,
}

/// One desk in the office. The frontend renders an array of these.
#[derive(Debug, Clone, Serialize)]
pub struct SessionView {
    pub id: String,          // session file path, stable key
    pub agent: Agent,
    pub project: String,     // desk nameplate
    pub status: Status,
    pub age_sec: u64,        // since the last *conversation* line's timestamp
    pub proc_running: bool,
    pub usage: Usage,
}

// --- status state machine ---------------------------------------------------
// Tunable thresholds. age_sec is measured from the last conversation line's
// own `timestamp` field — NOT the file mtime. Claude Code writes
// file-history-snapshot lines long after a session ends, which would poison
// an mtime-based age.
pub const IDLE_AFTER_SEC: u64 = 10 * 60; // proc alive but quiet this long => idle
pub const ACTIVE_AFTER_SEC: u64 = 30 * 60; // beyond this => not shown as a desk

/// Status inference.
///
/// Reality check: a CLI agent writes its assistant turn to JSONL only *after*
/// the turn completes. While it is actually working, the file is static.
/// So "running" cannot be detected from file freshness alone — the reliable
/// signal is: process alive AND the last conversation line is a user message
/// (instruction received, response not yet written).
///
///   proc down                          -> offline
///   last line = user      + proc up    -> running   (working on it)
///   last line = assistant              -> waiting   (responded, your move)
///   proc up, quiet > IDLE_AFTER_SEC     -> idle
///   proc up, recently active           -> waiting   (between turns)
pub fn infer_status(age_sec: u64, last_role: &str, proc_running: bool) -> Status {
    if !proc_running {
        return Status::Offline;
    }
    if last_role == "user" {
        return Status::Running; // instruction in, response pending
    }
    if age_sec > IDLE_AFTER_SEC {
        return Status::Idle;
    }
    Status::Waiting // assistant spoke last, or just between turns
}
