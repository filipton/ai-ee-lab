# TOOLNAME

One-line description of the tool.

| | |
|---|---|
| Device | TODO: make / model, firmware |
| Link | TODO: e.g. USB CDC `/dev/ttyACM*`, 115200 8N1, SCPI over LF |
| Language | Python 3, needs `pyserial` |
| Status | TODO: experimental / tested on … |

## Install

```sh
cd ~/projects/ai-ee-lab && ./install.sh TOOLNAME
```

## Quick start

```sh
TOOLNAME find                          # is the device visible?
TOOLNAME info                          # identify it
TOOLNAME read                          # one reading
TOOLNAME -j read                       # same, as JSON
TOOLNAME log -d 10m -i 1 -o out.csv    # log for 10 minutes
```

## Commands

| Command | What it does |
|---|---|
| `guide` | Manual for AI agents (workflows, JSON fields, gotchas, safety) |
| `commands` | Every command with examples; `-j` = machine-readable spec |
| `skill` | The Claude Code `SKILL.md` (installed by `install.sh`) |
| `find` | List matching serial ports (no connection needed) |
| `info` | Identify the device |
| `read` | One reading |
| `log` | Readings over time: `-d` duration, `-i` interval, `-o` CSV, `-n` count |
| `raw` | Send raw protocol commands |

Global options: `-j/--json`, `-p/--port` (or env `TOOLNAME_PORT`), `-v/--verbose`, `--timeout`.

## Output

- `read -j`: `{"time": "...", "value": 1.23, "unit": "V", "raw": "..."}`
- `log -j`: one JSON object per reading, then `{"summary": {...}}`
- `log -o file.csv`: columns `time, elapsed_s, value, unit`

## Protocol notes

TODO: commands used, reply formats, quirks (timing, baud, things that wedge the device).

## Safety

TODO: anything that can energise outputs or damage the device, and how the tool guards it.
