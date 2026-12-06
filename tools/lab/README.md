# lab

The bench as components: which instruments, adapters and switches exist, which are connected,
how each is reached, and what is permanently wired to what. Design and roadmap: [docs/lab.md](../../docs/lab.md).

| | |
|---|---|
| Reads | `benches/<LAB_BENCH>.toml` (or `LAB_FILE`), component types in `components/*.toml`, `.env` |
| Needs | Python 3.11+ (`tomllib`), pyserial |
| Status | Step 1 of docs/lab.md: `status`, `detect`, `show`, `run` (see Tested) |

## Setup

Pick the bench in `.env` at the repo root: `LAB_BENCH=filip` (reads `benches/filip.toml`).
`./install.sh lab` links the command and installs its skill.

## Commands

| Command | What it does |
|---|---|
| `lab status [NAME] [--no-probe]` | Every component: state, port, via, model, firmware, `replugged`. Runs each tool's `info` unless `--no-probe` |
| `lab detect [--write]` | USB serial devices matched to types; `--write` appends new ones (one matching type) to the bench file |
| `lab show [NAME]` | Components, their ports and what each port is wired to |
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
`[update]`.

How components are found:
- `usb-serial`: the USB device with the type's USB ID and the bench file's `serial`.
- `usb-serial-or-location`: the same, or the USB socket (`location`) for adapters without a serial.
- `wiring`: the component wired to this one's `reached_by` port that `provides = "serial-port"`
  (the supply through its bridge).
- `driver`: built into lab (`homeassistant`: state and `sensor.<name>_power`).

Ports are passed to tools as `/dev/serial/by-id/...` paths, which stay the same across replugs.
`status` keeps each device's USB bus and device number in `~/.local/state/ai-ee-lab/devices.json`
to report `replugged`.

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
