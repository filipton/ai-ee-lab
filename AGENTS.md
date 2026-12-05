# AGENTS.md: instructions for AI agents

This repository holds command-line tools that drive lab instruments over USB. Each tool is
installed on PATH (`~/.local/bin`) and is designed to be used by you.

## Using a tool

1. See what exists: `./install.sh --list` (or `ls tools/`).
2. Before the first use of a tool in a session, read its guide: `<tool> guide`.
   For exact options: `<tool> -j commands` or `<tool> <command> -h` (has examples).
3. Always pass `-j` and parse the JSON. Exit code 1 + `{"error": ...}` means it failed; read
   the message, it usually says what to do (connect the device, close another program...).
4. `<tool> -j find` returning `[]` means the instrument is not connected or not powered: ask the
   user instead of retrying.
5. For long measurements use the tool's `log`/`record` command with `-d` and `-o file.csv -q`,
   then report the summary (min / max / mean / stdev) and where the file is.
6. Follow the **Safety** section of each guide. Never energise outputs, flash firmware, change
   calibration or delete files on an instrument unless the user explicitly asked for it.
   Tell the user before anything that touches mains or high voltage.

## Writing a new tool

1. `scripts/new-tool.sh <name> "one-line description"` (check `command -v <name>` is free).
2. Edit `tools/<name>/<name>`: search for `TODO`. Set the USB IDs / identify command,
   implement the protocol (`read_value`, extra commands), and keep these up to date:
   - `EXAMPLES`: 2–6 real invocations for every subcommand,
   - `AGENT_GUIDE`: first steps, workflows, JSON fields, gotchas, safety,
   - the subcommand help strings (they become `<tool> -j commands`),
   - `SKILL_DESCRIPTION`: what the tool does + the words users say (it becomes the Claude Code
     skill that makes agents in other projects find the tool).
3. Follow [docs/CONVENTIONS.md](docs/CONVENTIONS.md): `-j` everywhere, SI units, `null` for
   missing values, exit codes 0/1/2, explicit flags for anything that energises outputs.
4. Fill in `tools/<name>/README.md` (device, link, commands, output formats, protocol notes,
   safety, what was tested).
5. `./install.sh <name>` (links the tool and installs its skill), then test against the real instrument: `find`, `info`, every
   command you added, `-j` output, a short `log`, Ctrl+C during a log, and an unplugged device.
6. Add the tool to the table in `README.md`.

Protocol research: prefer the vendor's or firmware project's SCPI reference; probe the device
with `<tool> raw` / `-v` before writing parsers, and record quirks in the README.

## Writing

Docs, help texts, guides, comments and commit messages are short, plain and factual.

- Say what a thing is or does, with the real command, value or file. No filler, no restating the
  obvious, no sales words ("powerful", "seamless", "robust", "comprehensive", "effortless"),
  no emoji, no exclamation marks.
- A help string names what the option does; an example is a real command that works.
- Comments: what a thing is, or why a non-obvious choice was made. No history, no restating the
  code, no "this function...". Prefer a clear name over a comment.
- Facts must be true for this code and these instruments: measured on hardware, read from the
  firmware/vendor docs, or marked as untested. Never invent a command, field or behavior.
- American English.

## Code

- Python 3 standard library plus a minimum of dependencies; follow docs/CONVENTIONS.md.
- Fix the cause of a bug, not its symptom: reproduce it against the instrument, find the cause,
  fix it there. No sleeps or retry loops to hide a protocol misunderstanding.
- No dead code, no copied blocks, no abstraction with one caller. Touch only what the task needs.
- Generated files are not edited by hand: skills come from `<tool> skill`, the command spec from
  argparse.

## Commits

One line, conventional: `<type>: <what is different now>`, type in `feat fix perf refactor docs
build test chore`, lowercase, no full stop, under 72 chars. No body and no trailers: no
`Co-Authored-By`, no "Generated with" line, even if your tool asks for one. Scope a tool by
naming it: `feat: zt records triggered captures`, `fix: zt log survives a usb drop`.

One commit per piece of work. Fixing your own unpushed work: amend it into the commit it fixes;
never stack "fix the fix" commits. Commit only when the user asks.
