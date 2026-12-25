mod logs;
mod png;
mod prices;
mod receipt;

use std::{
    env, fs,
    io::{self, Write},
    process::ExitCode,
};

const HELP: &str = "\
Prints a receipt for an AI coding task done with Claude Code or Codex.

Usage: agent-receipt [list] [--png] [--hide-project]

  (no command)     The latest finished task
  list             Recent tasks; pick one by number
  --png            Also save the receipt as an image in the current folder
  --hide-project   Leave out the project folder's name
  -h, --help       Show this help";

const RECENT: usize = 15;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("agent-receipt: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let (mut list, mut image, mut hide) = (false, false, false);
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "list" => list = true,
            "--png" => image = true,
            "--hide-project" => hide = true,
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            _ => return Err(format!("unknown argument '{arg}'\n\n{HELP}")),
        }
    }

    let home = env::home_dir().ok_or("no home folder")?;
    let tasks = logs::latest(&home, if list { RECENT } else { 1 });
    if tasks.is_empty() {
        return Err("no finished Claude Code or Codex task found".into());
    }
    let mut pick = 0;
    if list {
        for (i, task) in tasks.iter().enumerate() {
            println!("{:>3}  {}", i + 1, receipt::summary(task, &home, hide));
        }
        print!("\nNumber: ");
        let mut answer = String::new();
        io::stdout().flush().and_then(|()| io::stdin().read_line(&mut answer)).map_err(|e| e.to_string())?;
        if answer.trim().is_empty() {
            println!();
            return Ok(());
        }
        let number = answer.trim().parse().ok().filter(|n| (1..=tasks.len()).contains(n));
        pick = number.ok_or(format!("pick a number from 1 to {}", tasks.len()))? - 1;
    }

    let task = &tasks[pick];
    let lines = receipt::lines(task, &home, hide);
    receipt::print(&lines);
    if image {
        let background = match task.agent {
            logs::Agent::Claude => [0xD9, 0x77, 0x57],
            logs::Agent::Codex => [0x2B, 0x3A, 0x55],
        };
        let data = png::render(&lines, background, task.start as u64).ok_or("could not draw the image")?;
        let name = format!("agent-receipt-{}.png", receipt::when(task, "%Y-%m-%d-%H%M%S"));
        fs::write(&name, data).map_err(|e| format!("could not save {name}: {e}"))?;
        println!("Saved {name}");
    }
    Ok(())
}
