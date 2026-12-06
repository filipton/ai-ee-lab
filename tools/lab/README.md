# lab

The bench as components: which instruments, adapters and switches exist, which are connected,
how each is reached, and what is permanently wired to what. Design and roadmap: [docs/lab.md](../../docs/lab.md).

| | |
|---|---|
| Reads | `benches/<LAB_BENCH>.toml` (or `LAB_FILE`), component types in `components/*.toml`, `.env` |
| Needs | Python 3.11+ (`tomllib`), pyserial |
| Status | Steps 1 to 3 of docs/lab.md: `status`, `detect`, `show`, `run`, `check`, `wire`, `power` (see Tested) |

## Setup

Pick the bench in `.env` at the repo root: `LAB_BENCH=filip` (reads `benches/filip.toml`).
`./install.sh lab` links the command and installs its skill.

## Commands

| Command | What it does |
|---|---|
| `lab status [NAME] [--no-probe]` | Every component: state, port, via, model, firmware, `replugged`. Runs each tool's `info` unless `--no-probe` |
| `lab detect [--write]` | USB serial devices matched to types; `--write` appends new ones (one matching type) to the bench file |
| `lab show [NAME]` | Components, their ports and what each port is wired to (temporary wires marked) |
| `lab check [--all-connected]` | Ground nets and issues (below); exit 2 when there is an error |
| `lab wire add A B [--note TEXT]`, `rm A B`, `list`, `clear` | Temporary wires: a probe clipped on for this session |
| `lab power NAME status\|on\|off\|cycle [--off-time S] [--yes]` | Mains of NAME through the switches wired upstream of its mains input (below); all but `status` need `--yes` |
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

How components are found:
- `usb-serial`: the USB device with the type's USB ID and the bench file's `serial`.
- `usb-serial-or-location`: the same, or the USB socket (`location`) for adapters without a serial.
- `wiring`: the component wired to this one's `reached_by` port that `provides = "serial-port"`
  (the supply through its bridge).
- `driver`: built into lab (`homeassistant`: state and `sensor.<name>_power`).

Ports are passed to tools as `/dev/serial/by-id/...` paths, which stay the same across replugs.
`status` keeps each device's USB bus and device number in `~/.local/state/ai-ee-lab/devices.json`
to report `replugged`.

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

## status states

`connected`, `disconnected`, `not answering` (adapter present, device silent), `ambiguous`
(several devices match), `mismatch` (the device reports another serial), `error` (a broken
bench entry, e.g. an unset `${VAR}`), and a switch's own `on` / `off`.

## Tested

2026-12-06 with `benches/filip.toml`: `status` (supply through bridge1 with firmware U4.0,
bridge1 and the ZT-703S by serial, plug3 on with 1.0 W), `-j status`, `status NAME`, `show`,
`show psu`, `detect`, `run psu -j read`, `run meter -j dmm`; a scratch bench file for a bridge
with a wrong serial (`disconnected`, also for the supply behind it), an adapter type with nothing
plugged in, an unset `${VAR}` (`error` for that entry only), an unknown type and a wire to a
missing component (refused with the reason); `replugged` after rebooting the bridge (1200 baud,
`picotool reboot`), cleared on the next status. Not tested: `detect --write`, `ambiguous`,
`mismatch`, `not answering`, nanovna and tinysa (not plugged in).

`power`, 2026-12-06: `status` on `benches/filip.toml` (plug3 on, 1 W), and on a scratch copy with
the bridge relay between plug3 and the supply (relay read through `kq relay`: released, so on);
the `--yes` refusal; `on --yes` refused by a `probe-on-mains` check error before switching; Home
Assistant unreachable (`mains: unknown` with the reason); `power meter` and `power bridge1`
refused (no mains input of their own); `cycle --yes` through plug3 (supply answered about 1 s
after mains on, output off), `off --yes` (supply `not answering` in `status`), `on --yes`
(answers, firmware U4.0, output off). Not tested: switching through the relay (no relay module
fitted).

`check` and `wire`, 2026-12-06, bridge1 and the meter on USB: `benches/filip.toml` gives no
issues; with `wire add meter.ch1 psu.out`, `isolation-bypassed` for bridge1 (path through the
meter's USB) and `pc-ground` for psu; `show psu` marks the wire temporary; `wire add` of an
existing wire and of an unknown port refused; a temporary wire whose port was renamed reports
`stale-wire` and is removed by `wire rm`. A scratch bench (CH340 on `psu.ttl`, meter on
`psu.out`, NanoVNA on `psu.out`, meter ch2 on a plug's output, a literal token, a duplicate
serial) with `--all-connected` gives `ground-loop`, `probe-on-mains` (error; warning with the
meter not on USB), `same-serial`, `kind-mismatch`, `literal-secret` and `no-serial`, exit 2; two switch outputs wired
together give `outputs-joined`.
