# agent-receipt

Coffee gets a receipt. Now AI coding does too.

agent-receipt prints a receipt for a task you gave to Claude Code or Codex: how long it took, which model did it, how many files it touched, how many tokens it used, and what those tokens would cost at API prices.

![A wall of paper receipts with a banner that says "Show your work"](screenshots/poster.jpg)

- **One command.** Run `agent-receipt` after a task and the receipt is in your terminal.
- **Made to share.** `--png` saves it as a 1080 × 1350 picture.
- **Nothing private on it.** No prompts, code, file names or full paths. One flag hides the project name too.
- **Offline.** It reads logs that are already on your computer. It never changes them and never goes online.
- **Mac, Windows and Linux.** The picture looks the same on all three.

## Install

It takes a few minutes, most of it waiting for Rust.

**You need** Claude Code or Codex with at least one finished task.

1. **Install Rust** 1.88 or later. Skip this if `cargo --version` already shows it.

   **Mac and Linux:**

   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

   On a Mac, accept the command line developer tools if macOS offers them. On Linux, you also need a C compiler: on Ubuntu or Debian, `sudo apt install build-essential`.

   **Windows:** run the installer from [rustup.rs](https://rustup.rs). If it offers to install the Visual Studio C++ Build Tools, accept.

   Then open a new terminal window.

2. **Get the code:**

   ```sh
   git clone https://github.com/ashutoshswamy/agent-receipt.git
   cd agent-receipt
   ```

3. **Install the command:**

   ```sh
   cargo install --path .
   ```

4. **Try it,** from any folder:

   ```sh
   agent-receipt
   ```

There is nothing to set up. It finds the logs of Claude Code and Codex by itself.

**Windows is new.** So far it has been tested under Wine, not on a Windows PC. If something looks wrong there, please report it.

**Update:** in the same folder, run `git pull` and step 3 again. **Uninstall:** `cargo uninstall agent-receipt`.

### If something goes wrong

| You see | Do this |
| --- | --- |
| `command not found: cargo` | Open a new terminal window. If it stays, do step 1 again. |
| `command not found: agent-receipt` | Open a new terminal window. If it stays, add the `.cargo/bin` folder in your home folder to your `PATH`. |
| An error that asks for a newer `rustc` | Run `rustup update`, then step 3 again. |
| `linker 'cc' not found` | On a Mac, run `xcode-select --install`. On Linux, install a C compiler. Then step 3 again. |
| `linker 'link.exe' not found` | Install the Visual Studio C++ Build Tools, then step 3 again. |
| `no finished Claude Code or Codex task found` | Let an agent finish a task on this computer, then try again. On Windows, tasks done inside WSL only show when you run agent-receipt inside WSL. |

## Use

| Command | What it does |
| --- | --- |
| `agent-receipt` | Prints the latest finished task |
| `agent-receipt list` | Shows recent tasks; type a number to print one |
| `--png` | Also saves the receipt as a picture in the current folder |
| `--hide-project` | Leaves out the project folder's name |
| `-h`, `--help` | Shows the help |

`--png` and `--hide-project` work with both commands.

### The latest task

<img src="screenshots/receipt.png" alt="Terminal running agent-receipt. The receipt for coffee-shop shows 12m 39s, claude-opus-5-6, 6 files touched, 2.5M tokens and an estimated cost of $1.63." width="460">

### Pick a task

<img src="screenshots/list.png" alt="Terminal running agent-receipt list. Six tasks with date, agent, project, time and cost. Number 2 is chosen and its receipt is printed below." width="680">

### Save a picture

`agent-receipt --png` saves a picture like these, 1080 × 1350:

<img src="sample/receipt.png" alt="Paper receipt on orange for a Claude Code task, estimated cost $1.63" width="340"> <img src="screenshots/codex.png" alt="Paper receipt on dark blue for a Codex task, estimated cost $0.63" width="340">

### Hide the project

<img src="screenshots/hide-project.png" alt="Terminal running agent-receipt --hide-project. The same receipt without the project line." width="460">

*The receipts on this page are made from invented data. The terminal pictures show the tool's real output in a drawn window.*

### What counts as a task

One prompt and everything the agent did until it finished answering, including the work of its subagents.

## Privacy

agent-receipt reads two folders, `.claude/projects` and `.codex/sessions` in your home folder. The only file it ever writes is the picture you ask for with `--png`.

The one thing on a receipt that comes from you is the name of the project folder. Use `--hide-project` to leave it out. If the name contains your username on the computer, the receipt says "(hidden)" instead.

## How exact is it?

- **The cost is an estimate, not a bill.** It applies API list prices to the logged tokens. If you have a subscription, you don't pay per token.
- **It can be a few percent low.** Claude Code makes some background requests that it does not log. Web search fees are not included.
- **Some tasks have no cost.** If a task used a model or speed that is not in the price table, the receipt shows its tokens only. Codex's automatic approval reviews are one such case.
- **Files touched** counts the edits the agent recorded. Files changed by a shell command can be missing, above all in Codex. If a task ran shell commands and no edits were logged, the receipt says "not recorded".
- **Older Codex versions** may not log tokens per request. Their tasks are left out. Versions 0.169 to 0.172 are known to work.
- **Moved log folders** are not found. If you changed `CLAUDE_CONFIG_DIR` or `CODEX_HOME`, those tasks are missing.

## Work on it

```sh
cargo test
cargo build --release
HOME="$PWD/sample" ./target/release/agent-receipt   # runs on the sample log
```

In PowerShell, set `$env:USERPROFILE = "$PWD\sample"` first and run `.\target\release\agent-receipt.exe`. Use a new window for it, because the setting stays.

| File | What is in it |
| --- | --- |
| [src/logs.rs](src/logs.rs) | Finds tasks in the logs and adds up their tokens |
| [src/prices.rs](src/prices.rs) | Every price, and the day they were checked |
| [src/receipt.rs](src/receipt.rs) | What the receipt says |
| [src/png.rs](src/png.rs) | Draws the picture |

**When a price changes,** edit the table in `src/prices.rs` and its `CHECKED` date. That date is printed on every receipt.

## Credits and license

The code is under the [MIT license](LICENSE). The picture uses the font [JetBrains Mono](https://www.jetbrains.com/lp/mono/), under the [SIL Open Font License](fonts/OFL.txt). The log reading is based on [dynmac](https://github.com/ashutoshswamy/dynmac).
