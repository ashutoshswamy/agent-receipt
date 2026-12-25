//! Finished tasks, read from the logs Claude Code and Codex keep. Nothing is ever written.
//! Scanning, line parsing and turn tracking come from dynmac's `usage.rs`.
//!
//! A task is one prompt and everything the agent did until it finished answering.

use chrono::DateTime;
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

/// A prompt after this much silence starts a new task even if the last one never ended,
/// because the agent was most likely killed. In milliseconds.
const STALLED: i64 = 10 * 60 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    Codex,
}

/// Tokens of one request. The four prompt counts do not overlap.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Usage {
    pub model: String,
    pub input: u64,
    pub write: u64,
    pub write_1h: u64,
    pub read: u64,
    pub output: u64,
}

/// Times are Unix milliseconds.
#[derive(Clone, Debug)]
pub struct Task {
    pub agent: Agent,
    pub start: i64,
    /// None until it is finished.
    pub end: Option<i64>,
    pub folder: Option<PathBuf>,
    /// The edit that touched a file, and the file.
    files: HashSet<(String, String)>,
    /// Ran a shell command, whose edits the logs often leave out.
    shell: bool,
    /// By message or response id, since logs repeat them.
    usage: HashMap<String, Usage>,
    /// Interrupted or failed.
    stopped: bool,
}

impl Task {
    pub fn new(agent: Agent, start: i64) -> Self {
        Task {
            agent,
            start,
            end: None,
            folder: None,
            files: HashSet::new(),
            shell: false,
            usage: HashMap::new(),
            stopped: false,
        }
    }

    /// None if files may have changed without the logs saying so.
    pub fn files(&self) -> Option<usize> {
        let count = self.files.iter().map(|(_, path)| path).collect::<HashSet<_>>().len();
        (count > 0 || !self.shell).then_some(count)
    }

    pub fn usage(&self) -> impl Iterator<Item = &Usage> {
        self.usage.values()
    }

    /// The folder it was started in, unless that is just the home folder.
    fn enter(&mut self, first: &Path, cwd: &Path, home: &Path) {
        let hidden = cwd.iter().any(|part| part.to_string_lossy().starts_with('.'));
        if first != home {
            self.folder = Some(first.to_owned());
        } else if self.folder.is_none() || (!hidden && cwd != home) {
            self.folder = Some(cwd.to_owned());
        }
    }

    /// Adds the tokens and files of one Claude message.
    fn claude_message(&mut self, v: &Value) {
        let m = &v["message"];
        for block in m["content"].as_array().into_iter().flatten() {
            let path = &block["input"];
            let path = path["file_path"].as_str().or(path["notebook_path"].as_str());
            match (block["type"].as_str(), block["name"].as_str(), block["id"].as_str(), path) {
                (
                    Some("tool_use"),
                    Some("Edit" | "MultiEdit" | "Write" | "NotebookEdit"),
                    Some(id),
                    Some(path),
                ) => {
                    self.files.insert((id.to_owned(), path.to_owned()));
                }
                (Some("tool_use"), Some("Bash" | "PowerShell"), ..) => self.shell = true,
                (Some("tool_result"), ..) if block["is_error"] == true => {
                    self.files.retain(|(id, _)| block["tool_use_id"] != id.as_str());
                }
                _ => {}
            }
        }
        // What a shell command changed, as Claude Code itself noticed.
        let changed = v["toolUseResult"]["bashEditDiff"]["changedFiles"].as_array();
        for path in changed.into_iter().flatten().filter_map(Value::as_str) {
            self.files.insert((String::new(), path.to_owned()));
        }
        let (Some(id), Some(model), u) = (m["id"].as_str(), m["model"].as_str(), &m["usage"]) else {
            return;
        };
        if v["type"] != "assistant" || model == "<synthetic>" {
            return;
        }
        // These are billed at other rates, so they must not match the price table.
        let fast = if u["speed"] == "fast" { " fast" } else { "" };
        let us = if u["inference_geo"] == "us" { " us" } else { "" };
        let write_1h = num(&u["cache_creation"], "ephemeral_1h_input_tokens");
        let usage = Usage {
            model: format!("{model}{fast}{us}"),
            input: num(u, "input_tokens"),
            write: num(u, "cache_creation_input_tokens").saturating_sub(write_1h),
            write_1h,
            read: num(u, "cache_read_input_tokens"),
            output: num(u, "output_tokens"),
        };
        // A message is logged once per content block; the last entry is the most complete.
        self.usage.insert(id.to_owned(), usage);
    }
}

/// The latest finished tasks, newest first.
pub fn latest(home: &Path, count: usize) -> Vec<Task> {
    let mut logs = Vec::new();
    for (agent, root) in [(Agent::Claude, ".claude/projects"), (Agent::Codex, ".codex/sessions")] {
        let mut files = Vec::new();
        walk(&home.join(root), &mut files);
        logs.extend(files.into_iter().map(|(path, modified)| (modified, agent, path)));
    }
    logs.retain(|(.., path)| !path.iter().any(|p| p == "subagents"));
    logs.sort_by_key(|(modified, ..)| -modified);

    let (mut claude, mut codex) = (Vec::new(), HashMap::new());
    let mut found: Vec<Task> = Vec::new();
    for (modified, agent, path) in logs {
        // Older logs hold neither later tasks nor subagents of the ones found.
        if found.len() == count && found.iter().all(|t| t.start > modified) {
            break;
        }
        match agent {
            Agent::Claude => claude.extend(claude_session(&path, home)),
            Agent::Codex => codex_session(lines(&path), home, &mut codex),
        }
        let mut done: Vec<&Task> = claude
            .iter()
            .chain(codex.values())
            .filter(|t| t.end.is_some() && !t.usage.is_empty())
            .collect();
        done.sort_by_key(|t| (-t.end.unwrap_or(0), t.start));
        // Forked sessions start with a copy of the original.
        done.dedup_by_key(|t| (t.end, t.start));
        found = done.into_iter().take(count).cloned().collect();
    }
    found
}

fn claude_session(path: &Path, home: &Path) -> Vec<Task> {
    let mut tasks = claude_tasks(lines(path), home);
    let mut agents = Vec::new();
    walk(&path.with_extension("").join("subagents"), &mut agents);
    for (path, _) in agents {
        let messages: Vec<Value> = lines(&path).filter_map(|l| claude_line(&l)).collect();
        // A subagent belongs to the task that launched it, even if it outlives it.
        let Some(began) = messages.iter().find_map(|v| millis(&v["timestamp"])) else { continue };
        if let Some(task) = tasks.iter_mut().rfind(|t| t.start <= began) {
            messages.iter().for_each(|v| task.claude_message(v));
        }
    }
    tasks
}

fn claude_line(line: &str) -> Option<Value> {
    if !line.contains(r#""type":"assistant""#) && !line.contains(r#""type":"user""#) {
        return None;
    }
    let v: Value = serde_json::from_str(line).ok()?;
    (v["type"] == "assistant" || v["type"] == "user").then_some(v)
}

fn claude_tasks(lines: impl Iterator<Item = String>, home: &Path) -> Vec<Task> {
    let mut tasks: Vec<Task> = Vec::new();
    let (mut first, mut last) = (None, 0);
    for v in lines.filter_map(|l| claude_line(&l)) {
        let Some(at) = millis(&v["timestamp"]) else { continue };
        let main = v["isSidechain"] != true;
        if main && prompted(&v) {
            let fresh = tasks.last().is_none_or(|t| {
                t.end.is_some() || t.stopped || t.usage.is_empty() || at - last > STALLED
            });
            if fresh {
                tasks.push(Task::new(Agent::Claude, at));
            }
        }
        last = at;
        // Work without a new prompt, such as after a background command, continues the task.
        let Some(task) = tasks.last_mut() else { continue };
        task.claude_message(&v);
        if !main {
            continue;
        }
        if let Some(cwd) = v["cwd"].as_str().map(Path::new) {
            task.enter(first.get_or_insert(cwd.to_owned()), cwd, home);
        }
        if v["type"] == "assistant" {
            match v["message"]["stop_reason"].as_str() {
                _ if v["isApiErrorMessage"] == true => task.stopped = true,
                Some("end_turn" | "stop_sequence") => task.end = Some(at),
                Some("max_tokens" | "refusal") => task.stopped = true,
                _ => {}
            }
        } else if text(&v).is_some_and(|t| t.starts_with("[Request interrupted")) {
            task.stopped = true;
        }
    }
    tasks
}

fn text(v: &Value) -> Option<&str> {
    let content = &v["message"]["content"];
    content.as_str().or_else(|| content.as_array()?.iter().find_map(|b| b["text"].as_str()))
}

/// Whether the user typed this message, rather than a tool, a hook or Claude Code itself.
fn prompted(v: &Value) -> bool {
    let mut blocks = v["message"]["content"].as_array().into_iter().flatten();
    if v["type"] != "user"
        || v["isMeta"] == true
        || v["isCompactSummary"] == true
        || blocks.any(|b| b["type"] == "tool_result")
    {
        return false;
    }
    let text = text(v).unwrap_or_default();
    match v["origin"]["kind"].as_str() {
        _ if text.starts_with("[Request interrupted") => false,
        Some(kind) => kind == "human",
        // Text in tags is injected, for example the output of a local command.
        None => !text.starts_with('<'),
    }
}

/// Adds the turns of one Codex log to `tasks`, by turn id. Turns of subagents and reviewers
/// have logs of their own and name the turn they work for as their root.
fn codex_session(
    lines: impl Iterator<Item = String>,
    home: &Path,
    tasks: &mut HashMap<String, Task>,
) {
    const KINDS: [&str; 7] = [
        "session_meta",
        "turn_context",
        "token_usage_record",
        "thread_settings_applied",
        "FileChange",
        "CommandExecution",
        r#""task_"#,
    ];
    let (mut first, mut tier) = (None, String::new());
    let (mut roots, mut models) = (HashMap::new(), HashMap::new());
    for line in lines.filter(|l| KINDS.iter().any(|k| l.contains(k))) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        let (Some(at), p) = (millis(&v["timestamp"]), &v["payload"]) else { continue };
        let cwd = p["cwd"].as_str().map(PathBuf::from);
        if v["type"] == "session_meta" {
            first = first.or(cwd);
            continue;
        }
        if p["type"] == "thread_settings_applied" {
            // Other tiers have other rates, so they must not match the price table.
            tier = match p["thread_settings"]["service_tier"].as_str() {
                None | Some("default" | "standard" | "auto") => String::new(),
                Some(tier) => format!(" {tier}"),
            };
            continue;
        }
        let Some(turn) = p["turn_id"].as_str() else { continue };
        if let Some(root) = p["root_turn_id"].as_str() {
            roots.insert(turn.to_owned(), root.to_owned());
        }
        let root = roots.get(turn).map_or(turn, |r| r);
        let task = tasks
            .entry(root.to_owned())
            .or_insert_with(|| Task::new(Agent::Codex, i64::MAX));

        match (v["type"].as_str(), p["type"].as_str()) {
            (Some("turn_context"), _) => {
                let model = p["model"].as_str().unwrap_or_default();
                models.insert(turn.to_owned(), format!("{model}{tier}"));
                if let (true, Some(cwd)) = (root == turn, cwd) {
                    task.enter(first.get_or_insert(cwd.clone()), &cwd, home);
                }
            }
            // The totals in `token_count` events leave out the requests that compact the context.
            (Some("token_usage_record"), _) => {
                let (Some(id), u) = (p["response_id"].as_str(), &p["usage"]) else { continue };
                let (read, write) =
                    (num(u, "cached_input_tokens"), num(u, "cache_write_input_tokens"));
                let usage = Usage {
                    model: models.get(turn).cloned().unwrap_or_default(),
                    input: num(u, "input_tokens").saturating_sub(read + write),
                    write,
                    write_1h: 0,
                    read,
                    output: num(u, "output_tokens"),
                };
                task.usage.insert(id.to_owned(), usage);
            }
            (_, Some("item_completed")) if p["item"]["type"] == "CommandExecution" => {
                task.shell = true;
            }
            (_, Some("item_completed")) if p["item"]["status"] == "completed" => {
                for path in p["item"]["changes"].as_object().into_iter().flat_map(|c| c.keys()) {
                    task.files.insert((String::new(), path.clone()));
                }
            }
            (_, Some("task_started")) if root == turn => task.start = at,
            (_, Some("task_complete")) if root == turn => task.end = Some(at),
            _ => {}
        }
    }
}

fn millis(timestamp: &Value) -> Option<i64> {
    Some(DateTime::parse_from_rfc3339(timestamp.as_str()?).ok()?.timestamp_millis())
}

fn num(v: &Value, key: &str) -> u64 {
    v[key].as_u64().unwrap_or(0)
}

fn lines(path: &Path) -> impl Iterator<Item = String> + use<> {
    let reader = File::open(path).ok().map(BufReader::new);
    reader
        .into_iter()
        .flat_map(|r| r.split(b'\n').map_while(Result::ok))
        .map(|l| String::from_utf8_lossy(&l).into_owned())
}

/// All logs below `dir` and when they were last written.
fn walk(dir: &Path, out: &mut Vec<(PathBuf, i64)>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            walk(&path, out);
        } else if path.extension().is_some_and(|e| e == "jsonl")
            && let Ok(modified) = entry.metadata().and_then(|m| m.modified())
        {
            let age = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
            out.push((path, age.as_millis() as i64));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(seconds: i64) -> String {
        DateTime::from_timestamp(seconds, 0).unwrap().to_rfc3339()
    }

    fn claude(entries: &[Value]) -> Vec<Task> {
        claude_tasks(entries.iter().map(Value::to_string), Path::new("/Users/me"))
    }

    fn prompt(sec: i64, text: &str) -> Value {
        json!({"type": "user", "timestamp": at(sec), "cwd": "/Users/me/shop", "message": {"content": text}})
    }

    fn reply(sec: i64, id: &str, output: u64, stop: &str) -> Value {
        json!({"type": "assistant", "timestamp": at(sec), "cwd": "/Users/me/shop", "message": {
            "id": id, "model": "claude-opus-5-6", "stop_reason": stop,
            "content": [{"type": "tool_use", "id": id, "name": "Edit", "input": {"file_path": "/a"}}],
            "usage": {
                "input_tokens": 1, "cache_creation_input_tokens": 10, "cache_read_input_tokens": 100,
                "output_tokens": output, "cache_creation": {"ephemeral_1h_input_tokens": 7},
            },
        }})
    }

    #[test]
    fn claude_counts_repeated_messages_once() {
        let tasks = claude(&[
            prompt(1, "fix it"),
            reply(2, "a", 5, "tool_use"),
            reply(3, "a", 9, "tool_use"),
            reply(4, "b", 5, "end_turn"),
            reply(5, "b", 5, "end_turn"),
        ]);
        assert_eq!(tasks.len(), 1);
        let t = &tasks[0];
        assert_eq!((t.start, t.end, t.files()), (1000, Some(5000), Some(1)));
        let want = |output| Usage {
            model: "claude-opus-5-6".into(),
            input: 1,
            write: 3,
            write_1h: 7,
            read: 100,
            output,
        };
        assert_eq!(t.usage.len(), 2);
        assert_eq!((&t.usage["a"], &t.usage["b"]), (&want(9), &want(5)));
    }

    #[test]
    fn claude_splits_tasks_at_prompts() {
        // The edit failed, but a shell command changed two files.
        let result = json!({"type": "user", "timestamp": at(13), "message": {"content": [
            {"type": "tool_result", "tool_use_id": "c", "is_error": true},
        ]}, "toolUseResult": {"bashEditDiff": {"changedFiles": ["/b", "/c"]}}});
        let tasks = claude(&[
            prompt(1, "one"),
            reply(2, "a", 1, "end_turn"),
            prompt(3, "<task-notification>"),
            reply(4, "b", 1, "end_turn"),
            prompt(5, "two"),
            reply(6, "x", 1, "tool_use"),
            prompt(7, "[Request interrupted by user]"),
            prompt(11, "three"),
            reply(12, "c", 1, "tool_use"),
            result,
            reply(5000, "d", 1, "tool_use"),
        ]);
        let got: Vec<_> = tasks.iter().map(|t| (t.start, t.end, t.usage.len(), t.files())).collect();
        assert_eq!(got, [(1000, Some(4000), 2, Some(1)), (5000, None, 1, Some(1)), (11000, None, 2, Some(3))]);
    }

    #[test]
    fn unlogged_shell_edits_are_not_zero_files() {
        let mut t = Task::new(Agent::Claude, 0);
        assert_eq!(t.files(), Some(0));
        t.claude_message(&json!({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "id": "s", "name": "Bash", "input": {"command": "x"}},
        ]}}));
        assert_eq!(t.files(), None);
        t.files.insert((String::new(), "/a".into()));
        assert_eq!(t.files(), Some(1));

        let command = json!({"timestamp": at(1), "type": "event_msg", "payload": {
            "type": "item_completed", "turn_id": "t",
            "item": {"type": "CommandExecution", "status": "completed"},
        }});
        let mut tasks = HashMap::new();
        codex_session([command.to_string()].into_iter(), Path::new("/Users/me"), &mut tasks);
        assert_eq!(tasks["t"].files(), None);
    }

    #[test]
    fn codex_counts_repeated_records_once_and_adds_subagents() {
        let line = |sec: i64, kind: &str, payload: Value| {
            json!({"timestamp": at(sec), "type": kind, "payload": payload}).to_string()
        };
        let record = |turn: &str, id: &str| {
            line(3, "token_usage_record", json!({
                "turn_id": turn, "root_turn_id": "t", "response_id": id,
                "usage": {"input_tokens": 100, "cached_input_tokens": 70,
                    "cache_write_input_tokens": 10, "output_tokens": 5},
            }))
        };
        let context = |turn: &str, model: &str| {
            line(2, "turn_context", json!({"turn_id": turn, "root_turn_id": "t", "model": model, "cwd": "/w/shop"}))
        };
        let mut tasks = HashMap::new();
        let child = [context("c", "codex-auto-review"), record("c", "r2")];
        codex_session(child.into_iter(), Path::new("/Users/me"), &mut tasks);
        let event = |sec, kind: &str| line(sec, "event_msg", json!({"type": kind, "turn_id": "t"}));
        let main = [
            event(1, "task_started"),
            context("t", "gpt-6.2-sol"),
            record("t", "r1"),
            record("t", "r1"),
            event(9, "task_complete"),
        ];
        codex_session(main.into_iter(), Path::new("/Users/me"), &mut tasks);
        let t = &tasks["t"];
        assert_eq!((tasks.len(), t.start, t.end), (1, 1000, Some(9000)));
        let want = |model: &str| Usage {
            model: model.into(),
            input: 20,
            write: 10,
            write_1h: 0,
            read: 70,
            output: 5,
        };
        assert_eq!(t.usage.len(), 2);
        assert_eq!(t.usage["r1"], want("gpt-6.2-sol"));
        assert_eq!(t.usage["r2"], want("codex-auto-review"));
    }
}
