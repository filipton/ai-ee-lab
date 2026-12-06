# lab

The bench as components: which instruments, adapters and switches exist, which are connected,
how each is reached, and what is permanently wired to what. Design and roadmap: [docs/lab.md](../../docs/lab.md).

| | |
|---|---|
| Reads | `benches/<LAB_BENCH>.toml` (or `LAB_FILE`), component types in `components/*.toml`, `.env` |
| Needs | Python 3.11+ (`tomllib`), pyserial |
| Status | Steps 1 to 6 of docs/lab.md: `status`, `detect`, `show`, `run`, `check`, `wire`, `power`, `install`, `update` (see Tested) |

## Setup

Pick the bench in `.env` at the repo root: `LAB_BENCH=filip` (reads `benches/filip.toml`).
`./install.sh` links the tools and lab, then runs `lab install` (below). After editing the bench
file, run `lab install` again.

## Commands

| Command | What it does |
|---|---|
| `lab status [NAME] [--no-probe]` | Every component: state, port, via, model, firmware, `replugged`. Runs each tool's `info` unless `--no-probe` |
| `lab detect [--write]` | USB serial devices matched to types; `--write` appends new ones (one matching type) to the bench file |
| `lab show [NAME] [--svg FILE]` | Components, their ports and what each port is wired to (temporary wires marked); `--svg` draws the bench (below) |
| `lab check [--all-connected]` | Ground nets and issues (below); exit 2 when there is an error |
| `lab wire add A B [--note TEXT]`, `rm A B`, `list`, `clear` | Temporary wires: a probe clipped on for this session |
| `lab power NAME status\|on\|off\|cycle [--off-time S] [--yes]` | Mains of NAME through the switches wired upstream of its mains input (below); all but `status` need `--yes` |
| `lab install [--dry-run] [--uninstall] [--no-skill]` | A command per component, builds, the `lab-bench` skill (below); exit 2 when something was refused |
| `lab update NAME [--source S] [--channel stable\|prerelease] [--file F] [--fetch] [--force] [--yes]` | Firmware of NAME and of what it is reached through; without `--yes` a version check, `--fetch` downloads or builds the file (docs/lab.md, Updates) |
| `lab backup [NAME] [--label L] [--image]` | Settings and calibration of NAME (or of every component that can) through its tool, into `~/.local/share/ai-ee-lab/backups/<bench>/<name>/`; `--image` reads the whole flash of an STM32 DFU device (it restarts) |
| `lab restore NAME [--file F] [--image] [--list] [--yes]` | What differs from the newest backup (or F); `--yes` writes it back; `--image --yes` writes the newest flash image back over DFU |
| `lab calibration [NAME] [--recorded]` | Age of each calibration (unchanged since it was first seen in a backup), range, warnings; exit 2 on a warning (docs/lab.md, Calibration age) |
| `lab seq list\|show\|run NAME [--set P=V] [-o DIR] [-q] [--yes]` | Sequences in `sequences/` (docs/lab.md, Sequences): `rf-check` (tinySA level and NanoVNA SWR per frequency), `psu-steps` (supply steps read back by the meter and the supply) |
| `lab measure [QUANTITY [POINT]] [--using NAME] [--freq F] [--all]` | Measures with the instrument wired to POINT (`psu.out`), else the component reading its own port; without arguments lists what can be measured where (docs/lab.md, Measuring by role) |
| `lab run NAME ARGS...` | Runs the component's tool against its device: `lab run psu -j read` -> `kq -p <port> -j read` |
| `lab guide`, `lab -j commands`, `lab skill` | Agent interface, as in every tool |

## Bench file

```toml
[psu]                         # a component: the key is its name
type = "kuaiqu-psu"           # components/kuaiqu-psu.toml

[bridge1]
type = "kq-bridge"
serial = "4150324E30363318"   # USB serial; "location" (USB socket, e.g. "1-9.2") for adapters without one

[plug3]
type = "ha-switch"
url = "${HA_URL}"             # ${VAR} from .env or the environment; "$$" is a literal "$"
token = "${HA_TOKEN}"
entity = "switch.plug3"

[[wire]]                      # a permanent connection between two ports
from = "bridge1.uart"
to = "psu.ttl"
```

## Component types

`components/<type>.toml`: `name`, `roles`, `identify` (`usb-serial`, `usb-serial-or-location`,
`wiring`, `driver`), `usb` IDs (with an optional `manufacturer` prefix or `product` name hint),
`[tool]` (`name`, `args` with `{port}` / `{serial}`), `[actions]` (`identify` = the tool command
that returns the common `info` fields), `[ports.<name>]` (`kind`, `dir`, `ground`, `provides`),
`[update]`, and for grounds:
- `ground` on a port: the component's ground domain it sits on (`host`, `probe`, `out`...).
- `isolated = [["host", "target"]]`: domains the component keeps apart (the bridge's optocouplers).
- `ground_ties = [{ domains = ["host", "probe"], when = "usb-connected" }]`: domains joined inside
  the component; `when` makes it apply only while the component is on USB (the ZT-703S).

and for mains switching, on a port:
- `switch = "driver"`: the component's built-in driver switches it (`ha-switch`).
- `switch = { on, off, state, key, on_value }`: tool subcommands, run as `<tool> -j <args> ...`;
  the port is on when the state reply's `key` field equals `on_value` (the bridge relay).
- `from = "relay.in"`: mains reaches this port from that input, so `lab power` keeps walking
  upstream past it.

and for finding and installing:
- `shared_serials = ["400"]`: USB serials the firmware gives every unit (NanoVNA-D reports the
  ChibiOS version). `detect --write` stores no serial for them: the device is found by USB ID and
  product name and checked with its `info`; two plugged in at once are `ambiguous`.
- `[tool] build = "cargo build --release"`, `exe = "target/release/foo"`: `lab install` runs the
  build in `tools/<name>` and links `exe` as `<name>`, for tools that are not a script.

How components are found:
- `usb-serial`: the USB device with the type's USB ID and the bench file's `serial`.
- `usb-serial-or-location`: the same, or the USB socket (`location`) for adapters without a serial.
- `wiring`: the component wired to this one's `reached_by` port that `provides = "serial-port"`
  (the supply through its bridge).
- `driver`: built into lab (`homeassistant`: state and `sensor.<name>_power`).

Ports are passed to tools as `/dev/serial/by-id/...` paths, which stay the same across replugs.
`status` keeps each device's USB bus and device number in `~/.local/state/ai-ee-lab/devices.json`
to report `replugged`.

## Drawing

`lab show --svg bench.svg` (`-` for stdout) draws the bench for people: the computer on the left,
then columns that follow the wires (outputs feed inputs). Each box has the name, type, serial (or
how it is found) and the state from a live status, with inputs on the left edge and outputs on the
right. Wires are colored by kind (legend); temporary wires and USB links of unplugged components
are dashed. Wires that skip a column run in lanes under the boxes. Rendered and checked with
cairosvg on 2026-12-06 for `benches/filip.toml` and a copy with an unplugged adapter.

## check

Ground domains are joined by wires (both ends with a `ground`), by `ground_ties`, and, for each
component on USB, its `usb` port's domain to the computer's ground. A net is a set of ports at one
ground. Issues, most severe first:

| Code | Level | When |
|---|---|---|
| `probe-on-mains` | error, warning | a `probe` port wired to a `mains` port; error while the probe's ground is the computer's |
| `same-serial` | error | two components with one serial |
| `isolation-bypassed` | warning | the two sides of an `isolated` pair are joined, the computer included; `path` says how |
| `ground-loop` | warning | a net reaches the computer through the USB of two or more components |
| `kind-mismatch` | warning | a wire between different kinds (a `probe` fits any) |
| `outputs-joined` | warning | a wire between two `dir = "out"` ports |
| `stale-wire` | warning | a temporary wire to a port the bench file no longer has |
| `literal-secret` | warning | a `token`/`password`/`secret`/`api_key` value, or a JWT, written into the bench file |
| `no-serial` | info, warning | a USB component without `serial` or `location`; warning when another of its type exists |
| `pc-ground` | info | ports at the computer's ground, and through which component |

"On USB" means found now; `--all-connected` counts every USB component as plugged in.
Temporary wires live in `~/.local/state/ai-ee-lab/wires.json`, keyed by bench file.

## power

`lab power psu ...` starts at the supply's mains input (the one `kind = "mains"`, `dir = "in"`
port) and follows the wire to its source, through `from` ports, until the wiring ends. Every
port with a `switch` on the way counts, nearest first.

- `status`: each switch's state; `mains` is `on` when all are on, `off` when one is off.
- `off`: the nearest switch that answers; the ones that did not are listed in `skipped`.
- `on`: every switch on, from the wall in. `cycle`: off, `--off-time` (3 s), on.
- `on` and `cycle` refuse while `lab check` reports an error, then wait up to 30 s for the
  component to answer (its `identify` action) and run its `read` action.
- The refusal without `--yes` and every reply list what is wired to the component's outputs.

## install

`lab install` links a command per component that has a tool into `BIN_DIR` (default
`~/.local/bin`): a link to lab, which runs as `lab run NAME` when called by that name, so
`psu -j read` is `kq -p <psu's port> -j read` and `meter -j dmm` is `zt --serial <serial> -j dmm`.
It refuses a name that is not a command name (lowercase letters, digits, `-`, `_`), a tool in
`tools/`, or a name `command -v` finds elsewhere, and says what has it. A component named after its
own tool (`nanovna` of type nanovna) gets no link: the tool finds the single device itself. Links of components no
longer in the bench file are removed. Then it writes the `lab-bench` skill (components, commands,
how each is found, permanent wiring, mains paths) into `SKILL_DIRS` (default `~/.claude/skills`
and `$CLAUDE_CONFIG_DIR/skills`), marked as generated; a skill of that name it did not write is
left alone. `--uninstall` removes the component commands and the skill.

## update

Methods (`[update] method`): `rp2040-uf2` (the bridge, built from the repo), `tool` (the ZT-703S:
`zt update FILE`), `stm32-dfu` (NanoVNA, tinySA: the tool's `reset --dfu`, then `dfu-util`).
Firmware comes from `--file` or the type's sources (`[[update.source]]`, tried in order, or the
one `--source` names): GitHub releases or a mirror with the same API (`repo`), a fixed `url`, a
web folder (`index`: the tinySA's), or a build from a git repo (`git`, with `patches` applied
before the build), on the channel `stable` or `prerelease`; cached in `~/.cache/ai-ee-lab/firmware`.
Bench settings per component: `channel`, `source`, `mirror` (API base URL), `patches` (paths
relative to the bench file, or URLs). Needs: picotool (rp2040-uf2), dfu-util (stm32-dfu), the Pico
SDK for the bridge build, git, make and arm-none-eabi-gcc for the NanoVNA and tinySA builds.

```toml
[nanovna]
type = "nanovna"
source = "source"                        # build NanoVNA-D from git instead of its releases
channel = "prerelease"                   # the head of master, not the newest tag
patches = ["patches/nanovna-menu.patch"] # applied with git apply before make
```

An `stm32-dfu` update reads the whole flash into a `.flash.bin` image first (firmware, settings,
calibration); `lab restore NAME --image --yes` writes it back, after reading the flash as it is
then into another image. `lab backup NAME --image` reads one without an update.

With `--yes`, a component whose type has a `backup` action is backed up before it is flashed
(`--no-backup` skips it); after the update lab runs the tool's restore dry run against that backup
and reports what differs. `lab restore NAME --yes` writes it back. Types name the actions:
`[actions] backup = "backup"`, `restore = "restore"` (zt, nanovna, tinysa; see each tool's README
for what it saves and what it cannot write back).

## status states

`connected`, `disconnected`, `not answering` (adapter present, device silent or its port held by
another program), `ambiguous` (several devices match), `mismatch` (the device reports another
serial than its USB serial, or than the `serial` in the bench file for a device reached through
wiring; `lab run` then checks it and refuses), `error` (a broken bench entry, e.g. an unset
`${VAR}`), and a switch's own `on` / `off`.

## Tested

2026-12-06 with `benches/filip.toml`: `status` (supply through bridge1 with firmware U4.0,
bridge1 and the ZT-703S by serial, plug3 on with 1.0 W), `-j status`, `status NAME`, `show`,
`show psu`, `detect`, `run psu -j read`, `run meter -j dmm`; a scratch bench file for a bridge
with a wrong serial (`disconnected`, also for the supply behind it), an adapter type with nothing
plugged in, an unset `${VAR}` (`error` for that entry only), an unknown type and a wire to a
missing component (refused with the reason); `replugged` after rebooting the bridge (1200 baud,
`picotool reboot`), cleared on the next status. `not answering`: the supply with plug3 off, and
with the bridge's port held open (exclusive) by another process (kq says the port is in use).
`mismatch`, simulated (the supply reports no serial): a scratch bench with `serial = "PSU-A"` on
psu and kq's info replaced to report `PSU-B`: `status` reports it, `lab run psu` refuses with
exit 1, a matching serial runs. Not tested with real devices: `ambiguous`; with simulated device
lists (two NanoVNAs with serial 400, two tinySAs with one serial: "unplug all but one").

nanovna and tinysa, 2026-12-06: `detect --write` added `tinysa` by serial and `nanovna` without
one (its serial is the shared "400"); the tinySA, which has the NanoVNA's USB ID, does not count
as a second NanoVNA (product name); `status` with model and firmware from each tool's info
(NanoVNA-H 1.2.50, tinySA v0.3ZS304 tinySA_v1.4-345-gf38c7d7). The first device of a type gets
the type name, the next one a number (`tinysa2` when `tinysa` is taken).

`install`, 2026-12-06: `psu`, `bridge1`, `meter` linked and run (`psu -j read`, `meter -j info`,
`bridge1 -j relay`); `tinysa` and `nanovna`, named after their tools, get no link and run as
the tools themselves; in a scratch
bin dir, refusals for `ls` (/usr/bin/ls), `kq` (a tool) and `Bad Name`, a removed component's
link deleted, `--uninstall`; a throwaway type with `build`/`exe` built and linked, and a failing
build refused; `./install.sh` running `lab install`, and `./install.sh --uninstall` removing the
component commands and the `lab-bench` skill.

`power`, 2026-12-06: `status` on `benches/filip.toml` (plug3 on, 1 W), and on a scratch copy with
the bridge relay between plug3 and the supply (relay read through `kq relay`: released, so on);
the `--yes` refusal; `on --yes` refused by a `probe-on-mains` check error before switching; Home
Assistant unreachable (`mains: unknown` with the reason); `power meter` and `power bridge1`
refused (no mains input of their own); `cycle --yes` through plug3 (supply answered about 1 s
after mains on, output off), `off --yes` (supply `not answering` in `status`), `on --yes`
(answers, firmware U4.0, output off). Not tested: switching through the relay (no relay module
fitted). `kq relay 1 --yes` on bridge1 (energized) left the supply answering for 4 s, then
`relay 0`: the relay module is not fitted, so the bench file keeps plug3 wired to psu.mains.

`update`, 2026-12-06, checks only (nothing flashed): meter 0.23.17 against the stable and the
prerelease channel of bve/OpenOSC (0.23.18, newer); `--file` with a 0.22.21 package (zt's check:
Recovery installs on request); nanovna 1.2.50 against DiSlord/NanoVNA-D (1.2.46, not newer);
a non-.bin file refused; psu (plan for
bridge1); a mirror without the repo (HTTP 404 reported) and an asset regex no release matches.
Then with `--yes`: `lab update psu --yes` rebuilt and flashed bridge1 (3 s; `relay` answered,
`status` reported it replugged, the supply answered through it); `lab update meter --yes` installed
OpenOSC 0.23.18 from the stable release with a backup first, and the comparison afterwards found
no difference.

Sources and DFU, 2026-12-06: tinysa against its web folder (v1.4-345-gf38c7d7 on stable and
prerelease, the beta/ folder holds v1.3-315, not newer); `--source nope` refused with the names;
git sources: NanoVNA-D stable 1.2.46 (newest tag), prerelease 1.2.52 (main.c at master, newer than
the installed 1.2.50), tinySA prerelease v1.4-345-gf38c7d7; `--fetch` built both (4 s and 11 s with
make -j) and downloaded the web .bin; a patch from the component's `patches` applied (cached under
its hash), a file that is not a patch refused. `backup nanovna --image` (131072 bytes, back in
6 s); `restore nanovna --image --yes` wrote it back (33 s) and the image read before it was
identical; `update nanovna --source source --channel prerelease --yes` flashed 1.2.52 (30 s) with a
backup and an image first: calibration arrays and settings identical afterwards. `update tinysa
--force --yes` wrote the web build over DFU (33 s), settings kept; the image read before it held the
web build byte for byte.

`backup` and `restore`, 2026-12-06: `lab backup` for meter, tinysa and nanovna; `restore` dry
runs for each; `lab restore meter --yes` after changing two values; `restore psu` refused (no
restore action).

`measure`, 2026-12-06, meter.dmm wired to psu.out for the session: the list (13 entries);
`voltage psu.out` read by the meter (0.058 V, output off), `--all` adds the supply's 0.0 V;
`current psu.out` takes the supply's readback and names the meter as `--using` only; `resistance`
without `--using` refused with the reason; `level tinysa --freq 100M` (-93 dBm), `impedance
--freq 14.2M` (open port1), `swr` without `--freq` refused; an unknown quantity and a point no
instrument reads refused.

`calibration`, 2026-12-06: meter, tinysa and nanovna seeded from their backups (since 20:00), a
second check kept no duplicate backup, `--recorded`; warnings simulated with a scratch state
folder (66 days old with a 30-day limit, not applied, sweep 10 kHz-1.5 GHz outside 50 kHz-900 MHz):
exit 2, and `status` shows them.

`seq`, 2026-12-06: `list`, `show` (nested steps, components, energizing steps); `run rf-check`
(3 rows in 15 s, CSV and summary), `--set freq=...`, Ctrl+C during the loop (partial row kept,
`interrupted`), a failing step followed by an `always` step (ran; the next normal step skipped;
exit 1), a sequence given as a file path. `run psu-steps` without `--yes` refused; not run with
`--yes` yet (it switches the supply output on).

`check` and `wire`, 2026-12-06, bridge1 and the meter on USB: `benches/filip.toml` gives no
issues; with `wire add meter.ch1 psu.out`, `isolation-bypassed` for bridge1 (path through the
meter's USB) and `pc-ground` for psu; `show psu` marks the wire temporary; `wire add` of an
existing wire and of an unknown port refused; a temporary wire whose port was renamed reports
`stale-wire` and is removed by `wire rm`. A scratch bench (CH340 on `psu.ttl`, meter on
`psu.out`, NanoVNA on `psu.out`, meter ch2 on a plug's output, a literal token, a duplicate
serial) with `--all-connected` gives `ground-loop`, `probe-on-mains` (error; warning with the
meter not on USB), `same-serial`, `kind-mismatch`, `literal-secret` and `no-serial`, exit 2; two switch outputs wired
together give `outputs-joined`.
