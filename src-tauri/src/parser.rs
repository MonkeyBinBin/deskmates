// src-tauri/src/parser.rs
//
// Schema verified against real session files (2026-05-18):
//
// Claude Code (~/.claude/projects/**/*.jsonl):
//   conversation line: { "type":"user"|"assistant", "message":{ "role":..., "usage":{...} } }
//   meta line:         { "type":"file-history-snapshot" | "ai-title" | ... }
//
// Codex (~/.codex/sessions/**/*.jsonl):
//   conversation line: { "type":"response_item", "payload":{ "type":"message", "role":..., "content":[...] } }
//   token line:        { "type":"event_msg", "payload":{ "type":"token_count", "info":{ "total_token_usage":{...} } } }
//   other meta:        anything else

use crate::model::Usage;
use serde_json::Value;

/// What a single JSONL line represents.
#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    /// A real conversation turn. `ts` = epoch seconds parsed from the line's
    /// own `timestamp` field (0 if absent/unparseable).
    Message { role: String, ts: u64 },
    /// A token-count record (Codex) — not a turn, but carries usage.
    TokenCount,
    /// Codex: `event_msg` / `task_started`. Definitive "agent is now working".
    /// More reliable than last-message-role for Codex because Codex streams
    /// assistant messages mid-task, so the role-based inference always says
    /// `waiting` even when a task is actively running.
    TaskStart { ts: u64 },
    /// Codex: `event_msg` / `task_complete`. Definitive "task finished".
    TaskComplete { ts: u64 },
    /// Snapshot / title / reasoning / anything non-conversational.
    Meta,
}

/// Parse an ISO-8601 / RFC3339 UTC timestamp ("2026-05-18T01:22:17.735Z")
/// to epoch seconds. Minimal hand-roll to avoid a chrono dependency.
fn parse_ts(s: &str) -> u64 {
    // Expect: YYYY-MM-DDor"T"HH:MM:SS(.fff)?Z
    let b = s.as_bytes();
    if b.len() < 19 {
        return 0;
    }
    let num = |range: std::ops::Range<usize>| -> i64 {
        s.get(range).and_then(|x| x.parse().ok()).unwrap_or(0)
    };
    let (y, mon, d) = (num(0..4), num(5..7), num(8..10));
    let (h, mi, sec) = (num(11..13), num(14..16), num(17..19));
    if y < 1970 {
        return 0;
    }
    // days since 1970-01-01 (civil-from-days, Howard Hinnant's algorithm)
    let y = if mon <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if mon > 2 { mon - 3 } else { mon + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    (days * 86400 + h * 3600 + mi * 60 + sec).max(0) as u64
}

/// Classify one line. The scanner walks backwards and stops at the first
/// `Message` — meta/token lines are skipped for status inference.
pub fn classify(line: &str) -> Line {
    let v: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => return Line::Meta,
    };
    let top = v.get("type").and_then(Value::as_str).unwrap_or("");
    let ts = v
        .get("timestamp")
        .and_then(Value::as_str)
        .map(parse_ts)
        .unwrap_or(0);

    match top {
        // --- Claude Code conversation lines ---
        "user" | "assistant" => {
            let role = v
                .get("message")
                .and_then(|m| m.get("role"))
                .and_then(Value::as_str)
                .unwrap_or(top); // fall back to top-level type
            Line::Message {
                role: role.to_string(),
                ts,
            }
        }
        // --- Codex conversation lines ---
        "response_item" => {
            let payload = v.get("payload");
            let is_message = payload
                .and_then(|p| p.get("type"))
                .and_then(Value::as_str)
                == Some("message");
            if is_message {
                let role = payload
                    .and_then(|p| p.get("role"))
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                Line::Message {
                    role: role.to_string(),
                    ts,
                }
            } else {
                // response_item can also be reasoning / tool_call etc.
                Line::Meta
            }
        }
        // --- Codex event records ---
        "event_msg" => {
            let payload_type = v
                .get("payload")
                .and_then(|p| p.get("type"))
                .and_then(Value::as_str)
                .unwrap_or("");
            match payload_type {
                "token_count" => Line::TokenCount,
                "task_started" => Line::TaskStart { ts },
                "task_complete" => Line::TaskComplete { ts },
                _ => Line::Meta,
            }
        }
        // --- everything else: file-history-snapshot, ai-title, ... ---
        _ => Line::Meta,
    }
}

/// Extract usage from a single line, whichever tool produced it.
/// Claude Code: assistant line  -> message.usage
/// Codex:       event_msg/token -> payload.info.total_token_usage
pub fn extract_usage(line: &str) -> Option<Usage> {
    let v: Value = serde_json::from_str(line).ok()?;
    let top = v.get("type").and_then(Value::as_str).unwrap_or("");

    let usage_obj: Value = if top == "event_msg" {
        // Codex cumulative counter
        v.get("payload")?
            .get("info")?
            .get("total_token_usage")?
            .clone()
    } else {
        // Claude Code per-message usage
        v.get("message")?.get("usage")?.clone()
    };

    let pick = |keys: &[&str]| -> Option<u64> {
        for k in keys {
            if let Some(n) = usage_obj.get(*k).and_then(Value::as_u64) {
                return Some(n);
            }
        }
        None
    };

    Some(Usage {
        input: pick(&["input_tokens", "prompt_tokens"]),
        output: pick(&["output_tokens", "completion_tokens"]),
        cache_read: pick(&["cache_read_input_tokens", "cached_input_tokens"]),
        cache_write: pick(&["cache_creation_input_tokens"]),
    })
}

/// All non-empty lines, oldest -> newest.
pub fn split_lines(content: &str) -> Vec<&str> {
    content.lines().filter(|l| !l.trim().is_empty()).collect()
}
