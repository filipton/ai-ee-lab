# lab: the bench as components (design)

Status: step 1 of the migration is implemented (tools/lab, components/, benches/filip.toml);
the files there are the reference for the format. Decisions taken are under Decisions.

## Goal

One file describes the bench: which components exist, how each is reached, and what is wired to
what. From it, `lab`:

- tells an agent what the bench has, what is connected right now and what is missing;
- runs a tool against the right device (two scopes, two supplies);
- switches mains, resets or updates a component by following the wiring;
- warns about ground links, mains and live outputs before something is energized.

Each tool keeps working on its own, without the file (auto-detect, flags, env). `lab` adds the
bench knowledge on top. Someone with other hardware writes their own file from the same component
types.

## Concepts

**Component type** (`components/<type>.toml`, in git): what a kind of thing is. Its ports, how
to recognize it on USB, which tool drives it, how it is updated, which of its grounds are tied
together. Written once per kind of hardware, reused by everyone who owns one.

**Component** (`lab.toml`, per bench): one physical thing on this bench. Type, name, and what
tells it apart from others of the same type (USB serial, Home Assistant entity).

**Port**: a named input or output of a component: `psu.mains` (mains input), `psu.out` (the DC
output), `psu.ttl` (UART header), `bridge1.usb`, `meter.ch1`. A port has a kind (`mains`,
`dc`, `uart-ttl`, `usb`, `probe`, `relay-contact` ...), a direction (in, out or both) and a
ground domain (below).

**Action**: something a component does, declared in its type: `on`, `off`, `read`, `update`.
An action runs a tool command (`kq -p {port} relay 1`) or a driver built into `lab` (the Home
Assistant REST call). A component needs no tool of its own.

**Wire**: a link between two ports. Wires in `lab.toml` are permanent (soldered, screwed, plugged
in for good). Temporary wires (a probe clipped on for this session) go into a state file through
`lab wire add` and are cleared with `lab wire clear`, so an agent knows what is clipped on now.

**Ground domain**: a set of points at the same potential. A type declares which of its ports
share a ground and which are isolated (the bridge's USB side and supply side are two domains; the
ZT-703S ties probe COM to USB ground while USB is plugged in). Wires join domains. `lab check`
then finds links nobody intended, such as the supply's output minus reaching PC ground through a
meter on USB.

## Example: this bench

```toml
# lab.toml
[psu]
type = "kuaiqu-psu"
note = "BR300-CKXS, firmware U4.0"

[bridge1]
type = "kq-bridge"
serial = "4150324E30363318"

[plug3]
type = "ha-switch"
url = "${HA_URL}"                # from .env or the environment
token = "${HA_TOKEN}"
entity = "switch.plug3"          # a literal value

[meter]
type = "zt703s"
serial = "0048001E3033511239313831"

[[wire]]
from = "plug3.out"
to = "bridge1.relay.in"          # relay not fitted yet: then plug3.out -> psu.mains

[[wire]]
from = "bridge1.relay.nc"
to = "psu.mains"

[[wire]]
from = "bridge1.uart"
to = "psu.ttl"
```

```toml
# components/kq-bridge.toml
name = "KQ UART Bridge (XIAO RP2040, 2x PC817)"
usb = [{ vid = 0xaee1, pid = 0x0001 }]
tool = "kq"                      # the tool that talks through it
isolated = [["host", "target"]]  # lab check reports a path that joins them

[ports.usb]
kind = "usb"
ground = "host"

[ports.uart]
kind = "uart-ttl"
ground = "target"                # optocoupled: a separate domain from "host"

[ports."relay.in"]
kind = "mains"
dir = "in"

[ports."relay.nc"]
kind = "mains"
dir = "out"                      # closed while the relay is released
from = "relay.in"                # mains passes from relay.in
# tool subcommands, run as kq -j -p {port} <...>; the state reply's "relay" field is
# "released" while the contact is closed
switch = { on = "relay 0 --yes", off = "relay 1 --yes", state = "relay", key = "relay", on_value = "released" }

[update]
method = "rp2040-uf2"            # build from the repo, 1200-baud reboot, picotool load -x
dir = "tools/kq/bridge"
build = ["cmake -S . -B build", "cmake --build build -j"]
uf2 = "build/kq_bridge.uf2"
verify = "relay"                 # tool command that must answer afterwards
```

```toml
# components/ha-switch.toml: no tool, lab's built-in Home Assistant driver
name = "Home Assistant switch (smart plug)"
driver = "homeassistant"
settings = ["url", "token", "entity"]

[ports.out]
kind = "mains"
dir = "out"
switch = "driver"                # state, and power in W when sensor.<name>_power exists
```

```toml
# components/zt703s.toml (excerpt)
usb = [{ vid = 0x0483, pid = 0x572a, manufacturer = "OpenOSC" }]
tool = "zt"
ground_ties = [{ domains = ["host", "probe"], when = "usb-connected" }]

[ports.ch1]
kind = "probe"
ground = "probe"

[update]
method = "tool"                  # zt update FILE: MMEM:UPL:DATA, then SYST:REC:INST
command = "update {file}"

[update.source]                  # GitHub releases, or a mirror with the same API (api = ...)
repo = "bve/OpenOSC"
asset = "OpenOSC-Firmware-{model}-v[0-9.]+\\.OSC"
```

## Commands

| Command | Does |
|---|---|
| `lab status` | Every component: connected, disconnected, or not detectable (passive, network); for things behind another (the supply behind the bridge) whether they answer. `-j` for agents |
| `lab detect` | Scans USB, matches devices to types, lists unknown ones; `--write` adds them to `lab.toml` |
| `lab show [NAME]` | The wiring for agents: components, ports, wires (permanent and temporary) and ground domains as text or JSON. Answers "what is wired to `psu.out`?" and "how does mains reach `psu`?" |
| `lab check` | Ground nets through wires, type ties and USB; reports isolation bypassed, ground loops through two USB cables, probes on mains, mismatched ports, literal secrets, serial-less adapters |
| `lab run NAME ARGS...` | Runs the component's tool against that device: `lab run psu read` -> `kq -p /dev/ttyACM0 read` |
| `lab power NAME on\|off\|cycle --yes` | Follows `NAME.mains` upstream to the nearest switch (relay, then plug) and uses it |
| `lab update NAME [--source S] [--channel stable\|prerelease] [--file F] [--fetch] [--force] [--yes]` | Updates NAME and what it is reached through (the supply has no update; its bridge has). Without `--yes` it compares the installed version with the newest release |
| `lab backup [NAME] [--image]` / `lab restore NAME [--image] [--yes]` | Settings and calibration through the tool, or the whole flash of an STM32 DFU device |
| `lab wire add A B` / `rm` / `list` / `clear` | Temporary wires for this session |
| `lab calibration [NAME] [--recorded]` | How old each calibration is and whether it covers the sweep (below) |
| `lab seq list` / `show NAME` / `run NAME [--set P=V] [--yes]` | Named sequences of steps with saved results (below) |
| `lab measure [QUANTITY [POINT]] [--using NAME] [--freq F] [--all]` | Measures with whichever instrument can, at a point of the wiring (below) |
| `lab install` | Builds tools that need it, links them, adds a command per component (below), writes a bench skill (components, wiring, what is connected, which commands to use) |

`lab status` is the first thing an agent runs. Example:

```json
{"components": [
  {"name": "bridge1", "type": "kq-bridge", "state": "connected", "port": "/dev/ttyACM0"},
  {"name": "psu", "type": "kuaiqu-psu", "state": "connected", "via": "bridge1", "firmware": "U4.0"},
  {"name": "meter", "type": "zt703s", "state": "disconnected",
   "hint": "not on USB: plugged in and switched on? (it may be recording on its own: zt rec)"},
  {"name": "plug3", "type": "ha-switch", "state": "on", "power_w": 1.0}
]}
```

## Identity: which device is which

A bench file never stores `/dev/ttyACM0`: Linux hands out those names in plug-in order, so after a
replug `ttyACM0` can be another device. A component is found by what identifies it, looked up
again on every command (listing USB devices takes milliseconds):

| How | Example | Used for |
|---|---|---|
| USB serial number | bridge `4150324E30363318` (RP2040 unique ID), ZT-703S `0048001E3033511239313831` | devices that report one |
| USB port path | `1-9.2` (that socket on that hub) | adapters without a serial (a CH340 reports none); stays right only while it stays in that socket |
| Wiring | `psu.ttl` wired to `bridge1.uart` | things with no USB of their own: the supply is whatever is wired to that bridge |

`lab` passes tools the stable path (`/dev/serial/by-id/usb-ai-ee-lab_KQ_UART_Bridge_4150324E30363318-if00`)
or the serial (`zt --serial ...`), never a `ttyACM` name it found earlier.

Every KQ bridge already has a unique USB serial: the firmware uses the RP2040's factory unique ID,
so a second bridge built from the same firmware is told apart with no setup. Names such as `psu1`
live only in the bench file, mapped to that serial.

The rule, per component:

- It reports a serial of its own (USB serial, or `*IDN?`): found by that serial.
- It has none (the KQ supply: its protocol has no serial query, only firmware `U4.0`): found
  through what it is permanently wired to. `psu1` is the supply on the bridge with serial
  `4150324E30363318`; built into the supply's case, the bridge serial names the supply.
- It reports one and sits behind an adapter that has one too: the adapter's serial finds the
  port, the device's serial confirms what is on it. A mismatch (the adapter was moved to another
  device) makes `lab status` report `mismatch`, and `lab run` refuses that component.

A type says which applies: `identify = "usb-serial" | "reported-serial" | "wiring"`.

After opening, `lab` checks that the device answers as the type expects: `*IDN?` reports the same
serial as USB for the ZT-703S; a supply answers the firmware query (`U4.0`). The supply has no
serial number of its own, so moving the bridge to another supply is a change to the bench file.

Two identical serial-less adapters (two CH340s) are told apart only by socket; `lab check` says so,
and `lab status` reports a component as ambiguous rather than guessing. Some firmware gives every
unit the same USB serial (NanoVNA-D: "400", the ChibiOS version); a type lists it in
`shared_serials`, the bench stores no serial for it, and two plugged in at once are ambiguous.

`lab status` records each device's USB bus and device number (`/sys/bus/usb/devices/*/devnum`).
The number goes up on every enumeration, so the next `status` can report "replugged or reset since
the last check" (a meter that was unplugged to record on its own, a bridge that was reflashed).

## Common interface

Every component answers the same questions in the same JSON, whether a tool or a driver inside
`lab` stands behind it. Two layers:

**Every component** (a tool command, or a built-in driver for things like `ha-switch`):

| Action | JSON |
|---|---|
| `identify` | `{"model", "serial", "firmware", "port", "via"}`; `null` where the device has none (the KQ supply: `serial` null, `via` "bridge1") |
| `status` | `{"state": "connected" \| "disconnected" \| "off" \| "mismatch" \| "ambiguous", "detail"}` |
| `update` | only where the type declares an update method |

For tools this is `<tool> -j info`, with those field names. Today they differ: `kq info` gives
`port`, `firmware`, `baud` (no `serial`, `model`), `zt info` has the model only inside
`capabilities`. The fields get added to docs/CONVENTIONS.md and to each tool; extra fields stay.

**Roles**, declared by the type, each with fixed action names and JSON:

| Role | Actions | Examples |
|---|---|---|
| `mains-switch` | `on`, `off`, `state` -> `{"state": "on"\|"off", "power_w"}` | `ha-switch`, `kq-bridge` relay |
| `supply` | `read` -> `{"voltage", "current", "power", "status"}`, `set`, `output` | `kuaiqu-psu` |
| `meter` | `read` -> `{"value", "unit", "status"}`, `log` | `zt703s` |
| `scope` | `meas`, `wave` | `zt703s` |
| `vna`, `spectrum` | `sweep`, `scan` | `nanovna`, `tinysa` |

A type maps each role action to a tool command (`read = "kq -j -p {port} read"`) or a built-in
driver. `lab` and agents then use roles, not tools: `lab power` takes any `mains-switch` up the
wiring, a test script reads any `meter`. A new component that fills a role works with everything
that uses the role, whatever language its tool is written in.

## Power through the wiring

The supply type declares a `mains` input and nothing about how it is switched. `lab power psu off`
walks from `psu.mains` upstream over the wires, through ports that pass mains on (`from`), and
collects every port with a `switch` (here `bridge1.relay.nc`, then `plug3.out`). `off` switches
the nearest one that answers, `on` switches all of them on, `cycle` = off, wait, on; `on` and
`cycle` then wait until the component answers again and read it, and refuse while `lab check`
reports an error. The same works for anything with a mains input. The bridge relay on its own is
`kq relay [0|1]`.

## Updates

A type's `[update]` names the method:

| Method | Does |
|---|---|
| `rp2040-uf2` | builds `dir` with the `build` steps, opens the port at 1200 baud (BOOTSEL), `picotool load -x uf2`, waits for the device, runs `verify` |
| `tool` | runs the tool's `command` with the firmware file (`zt update FILE --yes`) |
| `stm32-dfu` | runs the tool's `enter` command (`reset --dfu --yes`), reads the whole flash into a `.flash.bin` image, `dfu-util -s <flash start>:leave -D file.bin`, waits for the device and checks its version. The flash start and size come from the bootloader (`dfu-util -l`) |

The file comes from `--file`, or from the type's sources: one `[update.source]` table or several
`[[update.source]]`, each with a `name` and one of:

| Key | Source |
|---|---|
| `repo` | GitHub's releases API, or a mirror with the same API (Gitea/Forgejo: `api = "https://host/api/v1"`, or the component's `mirror` setting); `asset` is a regex for the file (`{model}` is the model the device reports) |
| `url` | a fixed file |
| `index` | a web folder listing files (tinySA: `http://athome.kaashoek.com/tinySA/DFU/`); `asset` with a `(?P<version>...)` group; `prerelease_index` is read too on the prerelease channel |
| `git` | builds from source: `build` steps and the `artifact` they make; the newest version tag on the stable channel, the head of `ref` on the prerelease channel. The version is `git describe --tags`, or `version = {file, pattern}` read from the source (NanoVNA-D sets it in main.c). `patches` (paths relative to `components/`, or URLs) and the component's `patches` setting (relative to the bench file) are applied with `git apply` before the build |

Without `--source` (or the component's `source` setting) the sources are tried in order and the
first that answers is used; a `git` source only when the type has no other. Versions compare as
dotted numbers plus the commits after a tag (`1.4-345-gf38c7d7` is newer than `1.4`). The channel is
`stable` or `prerelease`, from `--channel` or the component's `channel` setting. Downloads and
builds are kept in `~/.cache/ai-ee-lab/firmware`, checkouts in `~/.cache/ai-ee-lab/src`. Without
`--yes` nothing is flashed (`--fetch` downloads or builds the file); with it, firmware that is not
newer than the installed one is skipped unless `--force`.

Before flashing, lab runs the component's `backup` action (settings, menu setups, calibration
data as JSON in `~/.local/share/ai-ee-lab/backups/<bench>/<name>/`), and afterwards the tool's
restore dry run against that backup, so the reply says whether the update changed anything.
`lab restore NAME --yes` writes the differing values back; `lab backup` and `lab restore` also work
on their own. What a tool cannot write back (NanoVNA calibration arrays: its shell has no command
for it) is in the flash image of an `stm32-dfu` device: `lab backup NAME --image` reads one,
`lab restore NAME --image --yes` writes it back (firmware, settings and calibration as they were),
after reading the current flash into another image.

## Measuring by role

A type lists what it measures: `[measure.voltage] port = "dmm", run = "dmm -f vdc", value = "value",
unit = "V"` (`value` is a JSON path such as `summary.swr_min`, or a list of them; `{freq}` in `run`
takes `--freq`). `lab measure voltage psu.out` finds the components whose measuring port is
`psu.out` or is wired to it, and reads the first: an instrument wired to the point before a
component reading its own port (the meter on `psu.out` before the supply's readback). Scripts and
agents name what they want measured and where, not which device. A measurement that depends on
how leads are placed (meter current in series, resistance on an unpowered point) has
`explicit = "why"` and runs only with `--using NAME`.

## Calibration age

A type's `[calibration]` names the backup fields that hold the calibration (`keys`), and
optionally the calibrated frequencies (`range`), the sweep (`sweep`), whether it is applied
(`applied`) and `max_age_days` (the bench's `cal_max_age_days` overrides it). Every backup records
the fingerprint of those fields in `~/.local/state/ai-ee-lab/calibration.json` with when it was
first and last seen; a component without a record starts from its older backups. The devices
store no calibration date, so the age is a lower bound: the calibration is unchanged since it
was first seen. `lab calibration` takes a fresh reading (keeping the backup only when the
calibration changed) and warns about age, a calibration that is not applied, or a sweep outside
the calibrated range; `lab status` repeats the recorded warnings.

## Sequences

`sequences/NAME.toml` is a measurement procedure in terms of the bench: `[params]` and `[[step]]`
entries. A step is one of `run = "psu set --voltage {v} --yes"` (a component's tool, JSON reply),
`measure = "voltage psu.out"` (lab measure; `freq`, `using`), `power = "psu cycle"`,
`wait = 0.5`, or `each = "v"` with `steps = [...]` over a list param; `as = "name"` keeps a
result, `always = true` marks a cleanup step that runs after a failure or Ctrl+C. `lab seq run`
writes `run.json` (params, every step with its reply or error, results, summary) and `rows.csv`
(one row per `each` value) to `~/.local/share/ai-ee-lab/runs/<bench>/NAME-<time>/`, and reports
min, max, mean and stdev of each numeric column. Steps that switch mains or an output (power,
`--yes`, `--on`) make the whole sequence need `--yes` and a `lab check` without errors.
`--set v=1,2,3` overrides a param for one run.

## Per-component commands

`lab install` puts a command named after each component on PATH: `psu read` runs
`kq -p <psu's /dev/serial/by-id path> read`, `psu2 read` the second supply. Before linking, it checks the name
against every command on PATH (`command -v`) and its own links; on a clash it refuses and names
the program that has the name, so the component can be renamed. The tool commands (`kq`, `zt`)
stay as they are; a component named after its own tool (`tinysa` of type tinysa) gets no link,
since the tool finds the single device itself.

## Languages

`lab` is Python (standard library). A component's tool can be in any language: the contract is
the tool conventions (`-j`, `guide`, `commands`, `skill`), not the language. A type that needs a
build says so:

```toml
[tool]
name = "foo"
build = "cargo build --release"  # run in the tool's folder by lab install
exe = "target/release/foo"
```

The desktop GUI (`gui/`, Rust, [gui/README.md](../gui/README.md)) reads the bench with `lab show`
and `lab status` and drives instruments with `lab run` and `lab power`, so it works with any tool
that follows the conventions.

## How tools fit in

Tools do not read `lab.toml`. `lab` resolves a component to a tool and its flags (`--port`,
`--serial`) and runs it. A new tool becomes a component by adding a
type file that names it. The installer still links every tool, so `kq read` keeps working on a
bench with one supply.

`components/` holds types for everything in `tools/`, plus types without a tool: `ha-switch`,
`ch340` (a plain UART adapter, not isolated: its GND ties `usb` and `uart` together), a DUT board,
a probe.

## Files

| File | In git | Holds |
|---|---|---|
| `components/*.toml` | yes | component types |
| `benches/<name>.toml` | yes | a bench; `benches/filip.toml` is this one |
| `.env` | no (ignored) | secrets and per-machine values, and `LAB_BENCH=filip` to pick the bench |
| `~/.local/state/ai-ee-lab/wires.json` | no | temporary wires |
| `~/.local/state/ai-ee-lab/calibration.json` | no | calibration fingerprints and when they were seen |
| `sequences/*.toml` | yes | measurement sequences (`lab seq`) |
| `~/.local/share/ai-ee-lab/runs/` | no | sequence runs: run.json, rows.csv |
| `~/.local/share/ai-ee-lab/backups/` | no | component backups and flash images (`lab backup`, and before each update) |
| `~/.cache/ai-ee-lab/firmware/` | no | downloaded and built firmware |
| `~/.cache/ai-ee-lab/src/` | no | git checkouts of firmware built from source |

TOML is read with Python's `tomllib` (standard library, 3.11+); no YAML dependency.

Any string value in a bench file can be literal (`entity = "switch.plug3"`) or take values from
the environment and `.env`: `token = "${HA_TOKEN}"`, `"$$"` for a literal `$`. A missing variable
is an error that names it. `lab check` warns about values that look like tokens or passwords, so
a bench file can be committed safely.

## Safety rules lab enforces

- `power`, `update` and anything that energizes need `--yes`, as in the tools.
- Before `power on` or an output on: list what is wired (permanent and temporary) to the output
  and to the mains path.
- `check` warns when a path (wires, ties, the computer through USB) joins two ground domains a
  type marks as isolated, and reports a `probe` port on `mains` (an error while the probe's
  ground is the computer's).

## Migration

1. `lab` with `status`, `detect`, `show`, `run`, and types for kq, kq-bridge, ch340, zt,
   nanovna, tinysa, ha-switch. The `identify` fields in CONVENTIONS.md and in each tool's `info`.
2. Ground domains and `check`; `wire add/rm/list/clear`. (done)
3. `power` through the wiring, the `ha-switch` driver, `kq relay`; then `kq power` is removed. (done)
4. `install`: builds, per-component commands with the clash check, the bench skill. (done)
5. `update` (kq-bridge first, then OpenOSC). (done; also the NanoVNA and tinySA over STM32 DFU,
   and firmware from GitHub releases or a mirror, stable or prerelease channel)
6. `lab show --svg FILE`: the same wiring drawn for people. (done) Each component box shows its name,
   type, serial (or socket) and state (connected, disconnected), so the drawing also
   tells which physical device is which.

## Decisions (2026-12-06)

1. Switches are components with actions, not tools: `ha-switch` uses a driver inside `lab`.
   The supply only has a mains input; `lab power` follows the wiring.
2. Each component gets a command of its own name; `lab install` refuses names that clash.
3. Bench files hold no secrets: literals or `${VAR}` from `.env`/the environment. Bench files
   are committed under `benches/`.
4. The wiring is for agents first: `lab show -j` and the bench skill carry every component,
   port and wire from step 1. A drawing of the same data comes last, for people (an agent that
   reads images can use it too). A type may carry `icon` (an SVG symbol with its port
   positions) from the start, so components can be drawn later with their real pins and wires
   instead of labels. tscircuit was tried for the bridge schematic: it needs bun and replaced
   traces with net labels, so a small renderer of our own is the default plan.
