//! What a receipt says. The terminal and the image both print these lines.

use crate::{
    logs::{Agent, Task},
    prices,
};
use chrono::{DateTime, Local};
use std::{collections::HashMap, path::Path};

/// Characters per line.
const WIDTH: usize = 38;

pub enum Line {
    Title(String),
    Center(String),
    /// Label and value.
    Pair(&'static str, String),
    /// Label, tokens and cost.
    Item(&'static str, String, String),
    Total(&'static str, String),
    Rule,
}

/// Everything on a receipt goes through here, so nothing else from the logs can end up on one.
pub fn lines(task: &Task, home: &Path, hide_project: bool) -> Vec<Line> {
    let (tokens, cost) = totals(task);
    let mut lines = vec![
        Line::Title("AGENT RECEIPT".into()),
        Line::Center(agent(task).into()),
        Line::Rule,
    ];
    if !hide_project {
        lines.push(Line::Pair("PROJECT", fit(&project(task, home), WIDTH - 10)));
    }
    lines.extend([
        Line::Pair("DATE", when(task, "%b %-d, %Y %H:%M")),
        Line::Pair("TIME TAKEN", took(task)),
        Line::Pair("MODEL", model(task)),
        Line::Pair("FILES TOUCHED", task.files().map_or("not recorded".into(), |n| n.to_string())),
        Line::Rule,
    ]);
    for (i, label) in ["INPUT", "OUTPUT", "CACHE WRITE", "CACHE READ"].into_iter().enumerate() {
        let cost = cost.map_or_else(|| "-".into(), |c| usd(c[i]));
        lines.push(Line::Item(label, human(tokens[i]), cost));
    }
    lines.push(Line::Rule);
    lines.push(Line::Pair("TOTAL TOKENS", human(tokens.iter().sum())));
    if let Some(cost) = cost {
        lines.extend([
            Line::Total("EST. COST", usd(cost.iter().sum())),
            Line::Rule,
            Line::Center(format!("Estimate at API prices of {}.", prices::CHECKED)),
            Line::Center("Subscribers don't pay per token.".into()),
        ]);
    } else {
        lines.extend([
            Line::Total("EST. COST", "n/a".into()),
            Line::Rule,
            Line::Center("No API price known for a model used.".into()),
        ]);
    }
    lines
}

pub fn print(lines: &[Line]) {
    println!();
    for line in lines {
        let text = match line {
            Line::Title(s) | Line::Center(s) => format!("{s:^WIDTH$}"),
            Line::Pair(label, value) | Line::Total(label, value) => {
                format!("{label}{value:>width$}", width = WIDTH - label.len())
            }
            Line::Item(label, tokens, cost) => format!("{label:<12}{tokens:>13}{cost:>13}"),
            Line::Rule => "-".repeat(WIDTH),
        };
        println!("  {}", text.trim_end());
    }
    println!();
}

/// One line of `agent-receipt list`.
pub fn summary(task: &Task, home: &Path, hide_project: bool) -> String {
    let project = if hide_project { String::new() } else { fit(&project(task, home), 24) };
    let cost = totals(task).1.map_or_else(|| "n/a".into(), |c| usd(c.iter().sum()));
    let (when, took) = (when(task, "%b %e %H:%M"), took(task));
    format!("{when}  {:<11}  {project:<24}  {took:>8}  {cost:>8}", agent(task))
}

pub fn agent(task: &Task) -> &'static str {
    match task.agent {
        Agent::Claude => "Claude Code",
        Agent::Codex => "Codex",
    }
}

/// Input, output, cache write and cache read. No cost if any model has no known price.
fn totals(task: &Task) -> ([u64; 4], Option<[f64; 4]>) {
    let (mut tokens, mut cost) = ([0; 4], Some([0.0; 4]));
    for u in task.usage() {
        let add = [u.input, u.output, u.write + u.write_1h, u.read];
        tokens = std::array::from_fn(|i| tokens[i] + add[i]);
        cost = cost.zip(prices::cost(u)).map(|(a, b)| std::array::from_fn(|i| a[i] + b[i]));
    }
    (tokens, cost)
}

/// The model that wrote most. Names not in the price table can be paths or account ids of custom
/// deployments, so they are not shown.
fn model(task: &Task) -> String {
    let mut output: HashMap<&str, u64> = HashMap::new();
    for u in task.usage() {
        *output.entry(prices::listed(&u.model).unwrap_or("other")).or_default() += u.output;
    }
    let main = output.iter().max_by_key(|(name, n)| (**n, **name)).map_or("other", |(name, _)| name);
    let more = output.len().saturating_sub(1);
    if more == 0 { main.to_owned() } else { format!("{main} +{more}") }
}

/// The name of the project folder, never the user's.
fn project(task: &Task, home: &Path) -> String {
    let Some(folder) = &task.folder else { return "unknown folder".into() };
    let worktree = |p: &&Path| p.ends_with(".claude/worktrees");
    let folder = folder.ancestors().find(worktree).and_then(|p| p.ancestors().nth(2)).unwrap_or(folder);
    // Folders next to the home folder belong to other users, unless home is at the top, like /root.
    let users = home.parent().filter(|p| p.parent().is_some());
    if folder == home || (users.is_some() && folder.parent() == users) {
        return "home folder".into();
    }
    let name = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let (project, user) = (name(folder), name(home).to_lowercase());
    if !user.is_empty() && project.to_lowercase().contains(&user) {
        return "(hidden)".into();
    }
    project.chars().filter(|c| !c.is_control()).collect()
}

fn fit(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        return s.to_owned();
    }
    s.chars().take(width - 1).chain(['…']).collect()
}

pub fn when(task: &Task, format: &str) -> String {
    let at = DateTime::from_timestamp_millis(task.end.unwrap_or(task.start)).unwrap_or_default();
    at.with_timezone(&Local).format(format).to_string()
}

fn took(task: &Task) -> String {
    let s = (task.end.unwrap_or(task.start) - task.start).max(0) / 1000;
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m {:02}s", s / 60, s % 60),
        _ => format!("{}h {:02}m", s / 3600, s / 60 % 60),
    }
}

fn usd(cost: f64) -> String {
    if cost > 0.0 && cost < 0.005 { "<$0.01".into() } else { format!("${cost:.2}") }
}

/// 950, 12.3K, 4.5M
fn human(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..999_950 => format!("{:.1}K", n as f64 / 1e3),
        999_950..999_950_000 => format!("{:.1}M", n as f64 / 1e6),
        _ => format!("{:.1}B", n as f64 / 1e9),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn never_shows_paths_or_the_username() {
        let home = Path::new("/Users/jane");
        let name = |folder: &str| {
            let mut task = Task::new(Agent::Claude, 0);
            task.folder = Some(PathBuf::from(folder));
            project(&task, home)
        };
        assert_eq!(name("/Users/jane/code/shop"), "shop");
        assert_eq!(name("/Users/jane/code/shop/.claude/worktrees/x1"), "shop");
        assert_eq!(name("/Users/jane"), "home folder");
        assert_eq!(name("/Users/other"), "home folder");
        assert_eq!(name("/Users/jane/Jane.github.io"), "(hidden)");
        #[cfg(windows)]
        {
            let home = Path::new(r"C:\Users\jane");
            let name = |folder: &str| {
                let mut task = Task::new(Agent::Claude, 0);
                task.folder = Some(PathBuf::from(folder));
                project(&task, home)
            };
            assert_eq!(name(r"C:\Users\jane\shop\.claude\worktrees\x1"), "shop");
            assert_eq!(name(r"C:\Users\other"), "home folder");
            assert_eq!(name(r"D:\jane-site"), "(hidden)");
        }
        let mut task = Task::new(Agent::Claude, 0);
        task.folder = Some(PathBuf::from("/app"));
        assert_eq!(project(&task, Path::new("/root")), "app");
        assert_eq!(name("/w/a\u{1b}[31m"), "a[31m");
    }
}
