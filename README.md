# ai-ee-lab

AI-first command-line tools for the electronics lab: each tool drives one instrument over USB
so that AI agents (and people) can measure, log and capture things from a terminal.
[`lab-gui`](gui/README.md) shows the bench in a window and drives each instrument through the
same tools.

Every tool explains itself: `<tool> guide` is a manual written for agents, `<tool> -j commands`
lists every command as JSON, every subcommand's `-h` has examples, and `-j` gives JSON output.
Each tool also installs a **Claude Code skill**, so an agent in any project picks the right tool
when you say "measure the 3.3 V rail" or "log the battery for an hour".

## Tools

| Tool | Instrument | What it does |
|---|---|---|
| [`zt`](tools/zt/README.md) | ZOYI ZT-703S scopemeter (OpenOSC firmware) | Multimeter readings and logging, scope measurements, waveform capture/recording, settings, screenshots, FFT, generator, raw SCPI |
| [`kq`](tools/kq/README.md) | KUAIQU / Nice-Power bench supply (Borui BR300-CKXS board) via UART | Read V/I/P and output status, set voltage and current limit, output on/off, panel lock, logging, frame sniffing, the bridge relay |
| [`nanovna`](tools/nanovna/README.md) | NanoVNA-H vector network analyzer | S11/S21 sweeps, SWR, impedance, Touchstone export, L/C match, resonance, cable, crystal, filter analyses, TDR, CW generator, logging, screenshots, all settings, touch-menu control, SD card, calibration |
| [`lab`](tools/lab/README.md) | The whole bench (`benches/*.toml`, `components/*.toml`) | Which components exist and are connected, serials, ports, permanent and temporary wiring, ground loops (`lab check`), mains on/off and power cycles through the wiring (`lab power`), firmware updates from GitHub releases with a backup first (`lab update`), settings and calibration backups (`lab backup`, `lab restore`); runs a component's tool against the right device. Design: [docs/lab.md](docs/lab.md) |
| [`tinysa`](tools/tinysa/README.md) | tinySA spectrum analyzer / signal generator | Spectrum scans, peaks, noise floor, harmonics/THD, zero span, logging, device MEASURE modes, RF generator with modulation and sweep, CAL output, markers, traces, screenshots, all settings, touch-menu control, level correction |

`./install.sh --list` shows what is installed.

## Install

```sh
cd ~/projects/ai-ee-lab
./install.sh              # link all tools into ~/.local/bin, check deps and PATH
./install.sh zt           # just one tool
./install.sh --list       # what's there and what's installed
./install.sh --uninstall  # remove the links and generated skills again
./install.sh --no-skills  # tools only, no Claude Code skills
```

The installer symlinks `tools/<name>/<name>` into `~/.local/bin` (override with
`BIN_DIR=...`), so editing a tool in the repo takes effect immediately. It checks each tool's
`requirements.txt`, warns about name clashes (`--force` to replace), checks that
`~/.local/bin` is on your `PATH` (and offers to add it to your shell rc, or `--add-path`),
runs every tool's `--help` as a smoke test, and installs the skills: each tool's `<tool> skill`
output plus the `ai-ee-lab` meta-skill (which lists all tools and tells agents to build new
instrument tools here) go into `~/.claude/skills` and `$CLAUDE_CONFIG_DIR/skills` (override
with `SKILL_DIRS="..."`). Generated skills are marked, and skills it did not write are never
touched. Restart running Claude Code sessions to pick up new skills.

With a bench chosen (`LAB_BENCH` in `.env`), the installer ends with `lab install`: a command per
component of the bench (`psu -j read`, `meter -j dmm`), refused when the name is taken, and the
`lab-bench` skill that tells agents in any project what is on the bench and how it is wired.

Local settings (addresses, tokens) go in `.env` at the repo root: copy `.env.example`. Git
ignores `.env`; environment variables of the same name override it.

## Using a tool

```sh
zt guide                  # read this first if you are an agent
zt -j commands            # machine-readable command list
zt -j dmm                 # JSON reading
zt log -d 10m -o v.csv    # log for 10 minutes
```

## Adding a tool

```sh
scripts/new-tool.sh psu "Bench PSU control over UART"
$EDITOR tools/psu/psu tools/psu/README.md     # fill in the TODOs
./install.sh psu
psu guide
```

The template (`templates/python-serial-tool`) gives a working serial CLI with device
auto-detection, exclusive port access, JSON output, timed logging with CSV and summaries,
clean Ctrl+C handling, reconnect on USB drops, and the agent interface (`guide`, `commands`,
`skill`, examples). Rules every tool follows: [docs/CONVENTIONS.md](docs/CONVENTIONS.md).
Agents that create tools: read [AGENTS.md](AGENTS.md).

## Layout

```
ai-ee-lab/
├── install.sh                 link tools into ~/.local/bin, check deps and PATH
├── AGENTS.md                  instructions for AI agents using or writing tools
├── docs/CONVENTIONS.md        the contract every tool follows
├── docs/lab.md                design of lab: the bench as components, ports and wires
├── components/                component types (ports, USB IDs, tool, update method)
├── benches/                   bench files: components and permanent wires (LAB_BENCH picks one)
├── scripts/new-tool.sh        scaffold a tool from a template
├── skills/ai-ee-lab/          meta-skill template (tool table filled in by install.sh)
├── templates/
│   └── python-serial-tool/    template: serial instrument CLI (SCPI / ASCII)
└── tools/
    ├── zt/                    ZOYI ZT-703S (OpenOSC)
    ├── kq/                    KUAIQU / Nice-Power bench supply
    │   └── bridge/            isolated USB-UART bridge firmware (XIAO RP2040) and schematic
    ├── lab/                   the bench: status, detect, show, check, wire, power, install, update, backup, run
    ├── nanovna/               NanoVNA-H vector network analyzer
    └── tinysa/                tinySA spectrum analyzer / signal generator
```
