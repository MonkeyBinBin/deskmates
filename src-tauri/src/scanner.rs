// src-tauri/src/scanner.rs
// Walks the two session roots, builds the Vec<SessionView> the office renders.

use crate::model::*;
use crate::parser::{classify, extract_usage, split_lines, Line};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

struct Source {
    agent: Agent,
    root: PathBuf,
    /// Exact-match process names. NO -f / full-cmdline matching:
    /// `pgrep -f codex` falsely matches anything whose cmdline contains
    /// "codex" — including session file paths. -x only.
    proc_names: &'static [&'static str],
}

fn sources() -> Vec<Source> {
    let home = dirs::home_dir().expect("no home dir");
    vec![
        Source {
            agent: Agent::ClaudeCode,
            root: home.join(".claude").join("projects"),
            proc_names: &["claude"],
        },
        Source {
            agent: Agent::Codex,
            root: home.join(".codex").join("sessions"),
            proc_names: &["codex"],
        },
    ]
}

fn collect_jsonl(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    if depth == 0 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_jsonl(&p, depth - 1, out);
        } else if p.extension().map(|e| e == "jsonl").unwrap_or(false) {
            out.push(p);
        }
    }
}

fn mtime_age_sec(p: &Path) -> u64 {
    match fs::metadata(p).and_then(|m| m.modified()) {
        Ok(t) => {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs();
            let then = t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
            now.saturating_sub(then)
        }
        Err(_) => u64::MAX,
    }
}

/// Exact-match only. -x matches the process *name*, never the cmdline,
/// so a session path containing "codex" can't cause a false positive.
fn proc_running(names: &[&str]) -> bool {
    use std::process::Command;
    for name in names {
        let ok = Command::new("pgrep")
            .arg("-x")
            .arg(name)
            .output()
            .map(|o| !o.stdout.is_empty())
            .unwrap_or(false);
        if ok {
            return true;
        }
    }
    false
}

/// Derive a human-readable project name from the session path / contents.
/// Claude Code: <root>/<project-slug>/<uuid>.jsonl  -> parent dir name.
///   The slug looks like "-Users-thisisbinbin-Projects-ai-uiux-demo";
///   take the trailing segment as the friendly name.
/// Codex:       parse session_meta line's `payload.cwd`, take basename.
///   Falls back to the rollout timestamp stem if cwd is unavailable.
fn project_name(agent: Agent, path: &Path, lines: &[&str]) -> String {
    match agent {
        Agent::ClaudeCode => {
            let raw = path
                .parent()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "unknown".into());
            // "-Users-thisisbinbin-Projects-ai-uiux-demo" -> "ai-uiux-demo"
            raw.rsplit("-Projects-")
                .next()
                .unwrap_or(&raw)
                .to_string()
        }
        Agent::Codex => {
            // session_meta is typically the first line. cwd is the absolute
            // path of the workspace the session was launched in.
            if let Some(cwd) = codex_cwd(lines) {
                let basename = Path::new(&cwd)
                    .file_name()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or(cwd);
                if !basename.is_empty() {
                    return basename;
                }
            }
            // Fallback: rollout timestamp stem.
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "unknown".into());
            stem.strip_prefix("rollout-")
                .unwrap_or(&stem)
                .chars()
                .take(19)
                .collect()
        }
    }
}

/// Extract `payload.cwd` from the first `session_meta` line of a Codex
/// session. Scans up to the first 10 lines — session_meta is usually line 1
/// but be lenient in case future versions reorder.
fn codex_cwd(lines: &[&str]) -> Option<String> {
    use serde_json::Value;
    for line in lines.iter().take(10) {
        let v: Value = serde_json::from_str(line).ok()?;
        if v.get("type").and_then(Value::as_str) == Some("session_meta") {
            return v
                .get("payload")
                .and_then(|p| p.get("cwd"))
                .and_then(Value::as_str)
                .map(|s| s.to_string());
        }
    }
    None
}

/// Walk lines newest -> oldest, return (role, timestamp) of the first real
/// Message. Skips file-history-snapshot / ai-title / token_count / reasoning.
fn last_message(lines: &[&str]) -> Option<(String, u64)> {
    for line in lines.iter().rev() {
        if let Line::Message { role, ts } = classify(line) {
            return Some((role, ts));
        }
    }
    None
}

/// Codex-specific running detector. Walk newest -> oldest and return the
/// first task event seen:
///   TaskStart  with no later TaskComplete → Some((true, ts))   running
///   TaskComplete                          → Some((false, ts))  done
///   neither found                         → None               unknown
///
/// Why this exists: Codex streams `role: "assistant"` messages mid-task,
/// so last-message-role can never see the original user instruction during
/// long tool-using runs. `task_started` / `task_complete` are emitted as
/// definitive bookends — much more reliable.
fn codex_task_state(lines: &[&str]) -> Option<(bool, u64)> {
    for line in lines.iter().rev() {
        match classify(line) {
            Line::TaskStart { ts } => return Some((true, ts)),
            Line::TaskComplete { ts } => return Some((false, ts)),
            _ => continue,
        }
    }
    None
}

/// Latest usage record. Codex emits cumulative token_count lines; Claude Code
/// puts per-message usage on assistant lines. Either way, the last one wins.
fn latest_usage(lines: &[&str]) -> Usage {
    for line in lines.iter().rev() {
        match classify(line) {
            Line::TokenCount => {
                if let Some(u) = extract_usage(line) {
                    return u;
                }
            }
            Line::Message { ref role, .. } if role == "assistant" => {
                if let Some(u) = extract_usage(line) {
                    return u;
                }
            }
            _ => {}
        }
    }
    Usage::default()
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Full scan -> the desk list. Offline sessions older than ACTIVE_AFTER_SEC
/// are dropped (they become an aggregate count in the UI instead).
pub fn scan_all() -> Vec<SessionView> {
    let mut views = Vec::new();
    let now = now_epoch();

    for src in sources() {
        let running = proc_running(src.proc_names);
        let mut files = Vec::new();
        collect_jsonl(&src.root, 6, &mut files);

        for path in files {
            // mtime is a cheap pre-filter only — a file mtime-fresh but
            // conversationally stale (snapshot writes) still gets parsed;
            // the real age comes from the conversation line below.
            let mtime_age = mtime_age_sec(&path);
            if mtime_age > ACTIVE_AFTER_SEC * 4 {
                continue; // very old, skip the read entirely
            }
            let content = match fs::read_to_string(&path) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let lines = split_lines(&content);
            if lines.is_empty() {
                continue;
            }

            // role + timestamp of the last *real* message, skipping meta lines
            let (last_role, last_ts) = match last_message(&lines) {
                Some(x) => x,
                None => continue, // file had only meta lines — ignore
            };

            // age from the conversation line's own timestamp; fall back to
            // mtime if the line carried no parseable timestamp.
            let age = if last_ts > 0 {
                now.saturating_sub(last_ts)
            } else {
                mtime_age
            };
            if age > ACTIVE_AFTER_SEC {
                continue; // not an active desk
            }

            let usage = latest_usage(&lines);

            // Status inference is agent-specific. Codex streams assistant
            // messages mid-task, so the role-based heuristic in `infer_status`
            // mis-detects active runs as `waiting`. Use Codex's explicit
            // task_started/task_complete events instead when available.
            let status = match src.agent {
                Agent::Codex => {
                    if !running {
                        Status::Offline
                    } else {
                        match codex_task_state(&lines) {
                            Some((true, task_ts)) => {
                                // task_started with no later task_complete
                                let task_age = if task_ts > 0 {
                                    now.saturating_sub(task_ts)
                                } else {
                                    age
                                };
                                // Stale task_started (>IDLE_AFTER_SEC) probably
                                // means a crashed / abandoned run — fall back.
                                if task_age <= IDLE_AFTER_SEC {
                                    Status::Running
                                } else {
                                    infer_status(age, &last_role, running)
                                }
                            }
                            _ => infer_status(age, &last_role, running),
                        }
                    }
                }
                Agent::ClaudeCode => infer_status(age, &last_role, running),
            };

            views.push(SessionView {
                id: path.to_string_lossy().into_owned(),
                agent: src.agent,
                project: project_name(src.agent, &path, &lines),
                status,
                age_sec: age,
                proc_running: running,
                usage,
            });
        }
    }

    views.sort_by_key(|v| v.age_sec);
    views
}
