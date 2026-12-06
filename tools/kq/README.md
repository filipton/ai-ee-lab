# kq

KUAIQU / Nice-Power bench PSU control over its TTL UART header

| | |
|---|---|
| Device | KUAIQU 30 V / 10 A supply from AliExpress, control PCB "BR300-CKXS REV 1.27", firmware `U4.0` |
| Link | USB-UART adapter (CH340 tested) on the board's GND/RX/TX header (3.3 V logic), 9600 8N1, ASCII frames, no line ending |
| Bridge | [`bridge/`](bridge/README.md): isolated XIAO RP2040 adapter (USB `aee1:0001`) with no GND link to the supply; `info`, `read`, `log` tested |
| Language | Python 3, needs `pyserial` |
| Status | Tested on one unit (see Tested) |

## Install

```sh
cd ~/projects/ai-ee-lab && ./install.sh kq
```

## Quick start

```sh
kq find                          # is a USB-UART adapter visible?
kq info                          # firmware, port
kq read                          # voltage, current, power, mode, status
kq set -V 5 -I 0.5               # setpoints; the output stays as it was
kq output on --yes               # output on
kq output off
kq log -d 10m -i 1 -o out.csv    # log for 10 minutes
```

## Commands

| Command | What it does |
|---|---|
| `guide` | Manual for AI agents (workflows, JSON fields, gotchas, safety) |
| `commands` | Every command with examples; `-j` = machine-readable spec |
| `skill` | The Claude Code `SKILL.md` (installed by `install.sh`) |
| `find` | List USB-UART adapters (no connection needed) |
| `info` | `model` and `serial` (always `null`: the protocol has no query for them), firmware, port, baud |
| `read` | Measured voltage, current, power, CV/CC mode, inferred status |
| `set` | `-V` voltage, `-I` current limit; wrapped in remote mode, back to local (`--keep-remote`) |
| `output on\|off` | Switch the output (`on` needs `--yes`) |
| `panel lock\|unlock` | Remote mode (knobs and buttons ignored) / local mode |
| `lock-buttons` | Lock OUTPUT/OVP/OCP buttons until power cycle (`--yes`) |
| `ovp <V>` / `ocp <A>` | Switch OVP/OCP on with a threshold (`--yes`); off and trip clearing on the panel or by a mains power cycle |
| `log` | Readings over time: `-d` duration, `-i` interval, `-o` CSV, `-n` count |
| `sniff` | Listen only, print every frame the supply sends |
| `raw` | Send raw frames, print all replies (non-read frames need `--yes`) |
| `relay [0\|1]` | The relay on the KQ bridge's D0 pad: no argument reads it, `1` energizes, `0` releases (`--yes`) |

Global options: `-j/--json`, `-p/--port` (or env `KQ_PORT`), `-v/--verbose` (frame traffic on
stderr), `--timeout` (reply timeout, default 3 s).

## Output

- `read -j`: `{"time", "voltage", "current", "mode": "cv"|"cc", "power", "status"}`
- `status`: `on`, `cc` (current-limited), `off`, `trip` (OVP/OCP tripped). Inferred from the
  readings, see Protocol notes.
- `log -j`: one JSON object per reading, then `{"summary": {"voltage": {...}, "current":
  {...}, "power": {...}, "status_counts", "energy_J", ...}}`
- `log -o file.csv`: columns `time, elapsed_s, voltage_V, current_A, power_W, mode, status`
- `relay -j`: `{"time", "level": 0|1, "relay": "energized"|"released", "port"}`; `level` is read
  back from the D0 pad.

## Mains power

Mains on/off and power cycles go through `lab power psu on|off|cycle --yes` (tools/lab): it
follows the bench wiring from the supply's mains input to the Home Assistant plug or the bridge
relay. No serial command clears a trip or switches OVP/OCP off, so a power cycle is the way to do
both without the panel (lab-gui: the Clear button). Tested 2026-12-06: a cycle cleared an OVP
trip (OVP 0.5 V set with `ovp`, output at 1 V) and an OCP trip (made with `M100000000`), and
the 0.5 V OVP was off afterwards (the output came up at 4.3 V without tripping). After a cycle the
output is off and the setpoints are the stored ones (4.3 V instead of the 1 V set over serial):
serial `set` values are not kept. The OCP trip made with `M100000000` read as status `off`
(voltage decaying to 0), not `trip`; `output on` gave 0 V until the cycle.

### OUTPUT flag and power stage

Measured 2026-12-06 with the ZT-703S logging the output every 0.2 s while frames were sent
(scripts: every printable function character with data `002000000`, then sequences), the
output off and 1 V / 50 mA stored. The panel showed OUTPUT off while a set frame had the output
live.

The firmware keeps the OUTPUT flag (the button light) apart from the power stage:

| Frame | OUTPUT flag | Power stage |
|---|---|---|
| `07` | on | on 0.75-1.15 s later, only if the flag was off |
| `08` | off | off, only if the flag was on |
| `H` | on | unchanged |
| `01` set voltage | unchanged | on ~1.3 s later (stores the voltage) |
| `03` set current | unchanged | on 1.0-1.15 s later (stores the limit) |
| `;` (any data) | unchanged | forced to ~0.47 V, also after `07` |

- Every enable is delayed. Measured with the scope on the output (ch1, 1 MΩ, 0.25 V rising
  trigger), sending `H` + `08` a set time after the frame, output off and drained before each
  run: after `07` the output rose when `H` + `08` came 1.15 s after it or later, not at 0.75 s
  or earlier; after `01` 1.35-1.45 s or later, not at 1.25 s or earlier (6 runs at 0.3 s);
  after `03` 1.15 s or later, not at 1.0 s or earlier. Once enabled, the output rose to 1 V in
  ~15 ms and 2 V in ~60 ms.
- `H` + `08` before the enable cancels it: no rise, and the set value is stored. `08` alone
  changes nothing while the flag is off; `H` + `08` switches the stage off from the normal on
  state too. Frames written back to back are dropped by the supply; ~30 ms after the previous
  reply works.
- A meter-based harness once saw `01` + `H` + `08` (frames ~0.15 s apart) reach 1.3-1.9 V. The
  scope did not reproduce it with the same lead-in (output on 2.2 s, `07` + `08`, then the
  frames), so it is taken as an artifact of that harness's meter timing.
- `09` with digits 0, 3-9 before `01`, `01` with address `001`, and first characters `1`, `C`,
  `A` behave like plain `01`. No other function character (`!` to `~`, data `002000000`;
  `: L G 5 Q R M` left out, see the factory code table) stores a voltage or drives the stage;
  `A`, `B`, `C`, `I`, `9` answer OK with no measured effect.
- The voltage reading follows the setpoint, not the terminals: after `01 000000` it read 0 V at
  once while the output decayed from 1 V.
- Seen after an `M100000000` frame had been sent; before it, `set` with the output off was never
  measured (only its acks), so whether that frame caused it is not known. A cycle with 30 s off
  did not change it.

kq follows this: `output off` sends `H` + `08`; `set` with the output off ends with `H` + `08`
~0.15 s after the set frame, so nothing reaches the output (scope: no trigger at 0.25 V in four
runs of `kq set -V 2..3`, one with `-I`).

### Output decay

The output caps drain through the supply's bleed and the load only. With the multimeter as the
load, 1 V fell to 0.15 V in ~7.5 s after `kq output off`, and the same after a 0 V setpoint
(`01 000000`): the supply has no active pull-down. A faster discharge needs a load, such as a
bleeder resistor across the output.

`kq relay` drives the relay module on the bridge's D0 pad (see `bridge/README.md`): it sends
`<!r1...>` (energize), `<!r0...>` (release) or `<!r?...>` (read) to the bridge, which answers
with the level read back from the pad. Wired through its NC contact, energized means mains off.

## Protocol notes

Frame: `<` + one ignored character (the PC sends `0`) + function + 9 data characters + `>`,
13 bytes, no checksum, no CR/LF. Per the vendor protocol sheet (VER:02, 2023-08-11) the data
is data 1 (3 digits) + data 2 (3 digits) + device address (3 digits). This unit answers address
`000` and `001` and ignores frames with any other address. Values are 6 digits in mV or mA
(5.000 V = `005000` + address `000`). Replies use function + 10 in effect: `<1F...>` where the
first character is `1` (CV) or `C` (CC). Set commands answer `<1FOK0000000>`.

| Function | Frame | Reply | Verified |
|---|---|---|---|
| 1 set voltage | `<01005000000>` | `<11OK0000000>` | yes |
| 2 read voltage | `<02000000000>` | `<12003900000>` (measured, mV) | yes; data digits ignored |
| 3 set current | `<03000500000>` | `<13OK0000000>` | yes |
| 4 read current | `<04000000000>` | `<14000000000>` / `<C4...>` (measured, mA) | yes; data digits ignored |
| 5 lock buttons | `<05000000000>` | none | yes: OUTPUT button dead and OVP/OCP buttons can only switch off, until power cycle; knobs and serial (incl. Q/R) still work; panel LEDs stop following serial on/off. Data digits 1-9 in any position change nothing |
| 6 firmware | `<06000000000>` | `<16U4.000000>` | yes; data digits ignored |
| 7 output on | `<07000000000>` | `<17OK0000000>` | yes (multimeter); data digits ignored. During a trip it lights the OUTPUT button, the output stays at 0 V |
| 8 output off | `<08000000000>` | `<18OK0000000>` | yes; data digits ignored. Acts only while the OUTPUT flag is on (see OUTPUT flag and power stage) |
| 9 remote / local | `<09100000000>` / `<09200000000>` | `<19OK0000000>` | yes; other digits are also acknowledged with no visible effect |
| Q OCP on | `<0Q005000000>` (5.000 A) | none | OCP light on; threshold meaning of the value not yet verified |
| R OVP on | `<0R005000000>` (5.000 V) | none | yes: OVP light on, no trip at 3.9 V, trip when the output was set to 6 V; value 0 trips at once |

Factory and test codes found by probing (function character minus `'0'` gives 10 = `:` ...
34 = `R`). Measured on this unit with a ZT-703S on the output and a camera on the panel:

| Code | Reply | Effect |
|---|---|---|
| `:` | `<1:OK0000000>` | output to 29.94 V within 0.4 s, also during a trip (panel keeps showing the trip); a set command ends it |
| `;` | `<1;OK0000000>` | output to ~0.47 V during a trip; no visible change with the output on |
| `I` | `<1IOK0000000>` | output slews to 1.53 V until the next set command; no effect during a trip |
| `L` | none | level depends on the value, not in mV: `000000` 3.43 V, `001000` 5.95 V, `002000` 5.27 V, `000100`-`000001` 6.6-6.7 V, `010000`/`020000`/`100000` ~2.5-2.8 V, `200000` 4.27 V (no settling time measured); no effect during an OCP trip; earlier during an OVP trip it switched the output stage on (3.4-3.9 V) |
| `M` | `<1MPASS00000>` for `000100` | factory test: `100000` trips OCP (panel `---- OCP ----`, beeps); `000000` and some other values switch the output stage on at the setpoint while the panel shows OFF, others switch it off again; no value clears a trip |
| `H` | `<1HOK0000000>` | OUTPUT flag on without switching the power stage; `H` + `08` switches off a stage driven with the flag off |
| `A`, `B`, `C` | `<1xOK0000000>` | no visible effect |
| `G` | none | endless display segment test (1.1.1.1, 2.2.2.2, ...); UART ignores all frames until a power cycle |

A forced output stage (`M`, `;`, `:`) stays live through a trip clear and a plain `08` while
the panel shows OFF (OUTPUT flag off, see OUTPUT flag and power stage); `07` + `08` ends it,
and so does `H` + `08` for a stage driven by a set frame (not yet tried on an `M` stage).
After `I ; H A B C` (each with the data variants below) a 1 / 3.9 / 10 / 20 V check measured
the same as before (10.027 V, 20.063 V), so none of them stored calibration in these tests.

Searched without finding a command that clears a trip, switches OVP/OCP off, reads their
state or silences the alarm:

- Normal state (output on, OVP 30 V and OCP 5 A on): function `0`, `2`, `4`, `6`-`9`, `D`, `E`,
  `F`, `J`, `K`, `N`-`P`, `S`-`Z`, `a`-`z`, `=`, `?`, `@`, each with data `000000` and a 1 or 2
  in each of the 6 value positions.
- OCP trip (made with `M100000000`): the same list plus `A`-`C`, `H`, `I`, `L`, `M`, `Q`, `R`,
  `;`, `:`; then every printable character except `1 3 5 G M Q R A B C H I L : ;` as function,
  `<` and `>` included, with each digit 1-9 in each of the 9 data positions; then every
  printable first character with the function codes `0`-`R` (the first character is ignored).
  `<` and `>` as function get no reply.
- Normal state again (output off, OVP 30 V and OCP 5 A on, camera on the OVP/OCP lights):
  every printable character except `1 3 5 G M I L : ;` as function, `Q`, `R`, `A`, `B`, `C`,
  `H` included, with each digit 1-9 in each of the 9 data positions; `Q R 7 8 9` with each
  letter A-Z/a-z in each value position. No light went off, no new reply.

Once, a fast block of `B`/`C` frames (60 ms apart) left the UART silent until a power cycle
while the panel kept working. The same frames one by one and the same block replayed did not
do it again. `B` answers with any address digits; the other codes only with `000`/`001`.

Status inference (no status query exists): the flag is `C` both when the output is off and
when a protection has tripped. A trip keeps the voltage reading steady at the last on-voltage;
a switched-off output decays to 0 V over ~15 s with no load. `status` = `trip` after three
steady samples near the last on-voltage.

Quirks:

- Only 9600 baud and only ASCII frames. Frames at other baud rates and binary Modbus RTU
  requests have left the UART unresponsive until a power cycle. The supply does not speak
  Modbus RTU.
- The vendor PC software "DC Power Supply Software V2.2.0" (LabVIEW 2018) builds frames from
  function codes 01 02 03 04 07 08 09 only (decoded from its embedded VIs); it has no OVP/OCP
  control.
- Replies lag by up to ~3 s while the panel is used; replies are matched by function code.
- About 1 reply in 1000 stays inside the supply until the next frame arrives (output off, nobody
  at the panel, two 10-minute runs at 5 readings/s: 3 of 6010 and 8 of 6000 requests). Normal
  replies complete 26-32 ms after the request is written. Timed byte by byte through the bridge,
  a held reply starts 2-5 ms after the next request and arrives at the 9600-baud byte rate
  (1.04 ms per byte), so the supply sends it only when the next frame comes in. Sending the
  request again releases it, but the repeat's own reply is then held and the stall repeats (13
  stalls needed 26 resends). After 0.3 s without a reply to a read-only request (02, 04, 06), kq
  sends the same frame to address 002, which the supply ignores: its bytes release the held reply
  and nothing new is held (10 min at 5 readings/s: 11 stalls, 11 nudges, each followed by normal
  replies; `-v` prints them). Other frames are not repeated.
- After an OVP/OCP trip the panel shows OVP/OCP (flashing, ~0.4 s) and beeps. The trip clears
  only on the panel: OUTPUT pressed while the output is off (with the output live the first
  press switches it off, the second clears). Clearing switches the protection that tripped off.
  One OVP trip set the voltage setpoint to 0; one made with `R` kept it.
- OVP and OCP trips give identical serial readings; only the panel shows which one
  (`---- OUP ----` / `---- OCP ----`).
- Panel-set OVP/OCP thresholds are the voltage/current setpoints. Over serial `ovp`/`ocp` (R/Q)
  switch them on with their own threshold; switching them off works only on the panel.
- During a trip the output terminals are at 0 V (measured), while the voltage reading stays at
  the last on-voltage.
- Setpoints cannot be read back, only measured values.
- With the adapter's GND connected, the real output has read 4.34 V on a multimeter while the
  supply reported 3.90 V, and readings alternated between 3.9 and 4.2-4.3 V; with GND
  disconnected the output was 3.9 V. Use a 3.3 V adapter and suspect the UART wiring
  (level, ground loop) when readings and a multimeter disagree.

## Safety

- `output on`, `set` while the output is on, `ovp`, `ocp`, `lock-buttons` and every non-read
  `raw` frame need `--yes`. `set` with the output off relies on `H` + `08` arriving within the
  ~1 s enable delay (OUTPUT flag and power stage); a hung USB link between the frames would let
  the output come on.
- `ovp`/`ocp` with a threshold below the present output or current trip at once; an OVP trip
  can set the voltage setpoint to 0.
- `lock-buttons` cannot be undone over serial: power-cycle the supply.
- `relay 0/1` need `--yes`: they cut or restore mains, and with it the output.
- Do not send the factory codes in normal use: `:` puts 30 V on the output and `;` 0.47 V, also
  during a trip; `I`, `L` set other levels; `M` trips OCP or switches the output stage on while
  the panel shows OFF (it survives a trip clear and a plain `08`); `G` locks up the UART.

## Tested

`relay`: read (text and JSON) and the `--yes` refusal on 2026-12-06; `<!r1...>`/`<!r0...>` with
the D0 pad read back (tested as `power --via relay` before `relay` replaced it), on the bridge
with no relay module fitted; `relay 1 --yes` / `relay 0 --yes` through `bridge1` on 2026-12-06 (the
supply kept answering: no module). Not tested yet: switching mains with a relay. A port held open
by another program: `kq: <port> is in use by another program` with `--port`, and "close the other
program" when every scanned port is in use (2026-12-06).

On the unit above with a CH340 adapter, no load except a multimeter and a 0.1 A short.

With `kq`: `find`, `info`, `read`, `set -V -I --yes` (acks; output measured 2026-12-06, see
OUTPUT flag and power stage), `set -I` / `set -V` with the output off (meter: no rise; scope: no
trigger at 0.25 V; the voltage was stored), `output off` with `H` + `08`, `panel lock/unlock`, `log` (CSV, JSON, Ctrl+C summary), `sniff`, `raw` (read frames,
`--yes` refusal), missing port error.

Also with `kq`: `output on/off` (multimeter: 0 V when off), an output stage forced on with
`M000000000` ended by `07` + `08` (multimeter 3.91 V -> decaying), `ovp 30 --yes` and `ocp 5 --yes` (camera: both
lights on), `trip` status during OVP trips (raw `R` frames), the `R`/`Q` behavior listed above.

The probing above ran from scratch scripts with the same frames: every frame followed by a
ZT-703S reading of the output, the supply's own readings and a phone camera picture of the
panel (7-segment text, CV/CC dots, OCP/OVP/OUTPUT lights); the fast trip search sent 20
frames between checks.

With the same frames from a prototype script, not yet through `kq`: `lock-buttons`, `trip`
status against a real OCP trip (same `StatusTracker` logic).

Not tested: USB unplug during `log`, loads above 0.1 A.
