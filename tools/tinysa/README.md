# tinysa

Controls a tinySA spectrum analyzer and signal generator over USB: scans with peak, noise-floor
and harmonic analysis, the device MEASURE modes, the generator, every shell setting, and the
touch menu for the settings that have no shell command.

| | |
|---|---|
| Device | tinySA (basic) hardware v0.3ZS304, firmware tinySA_v1.4-345-gf38c7d7 (STM32F072, 290 points) |
| Link | USB CDC `/dev/ttyACM*`, `0483:5740`; text shell with `ch> ` prompt, CR line end |
| Language | Python 3, needs `pyserial` |
| Status | tested on one tinySA, also with a NanoVNA-H carrier on the LOW input; see *Tested* for what is not |

## Install

```sh
cd ~/projects/ai-ee-lab && ./install.sh tinysa
```

## Quick start

```sh
tinysa find                                # is the device visible?
tinysa status                              # sweep, RBW, attenuation, mode, battery
tinysa scan 100M                           # level at one frequency
tinysa -j scan 88M 108M -N 1000 -q         # peaks and noise floor as JSON
tinysa scan 9M 100M -N 2000 -q --harmonics 10M   # harmonics and THD
tinysa gen 100M --level -30 --on           # signal generator, LOW output
tinysa gen --off                           # back to the analyzer
tinysa shot screen.png                     # screenshot
```

## Commands

| Command | What it does |
|---|---|
| `guide`, `commands`, `skill` | Agent manual, machine-readable command list, Claude Code skill |
| `find` | tinySA serial ports, without opening them |
| `info` | Model and hardware version, firmware version, build time, platform |
| `status` | Sweep, paused, mode (input / low_output / high_output), RBW, attenuation, sweep time, averaging, external gain, traces, markers, channel power, battery and its offset, IF, 10 MHz reference, zero level, UART baud, device id |
| `scan` | Levels in dBm over a range (`-N` up to 30000), at one frequency, or zero span (start = stop); does not change the device sweep |
| `read` | The trace the device shows now (measured, stored or raw), in its unit |
| `log` | Repeated scans: peak level, its frequency, noise floor per row |
| `measure` | Device MEASURE mode (`harmonic oip3 phase_noise snr 3db_width occupied_width am fm thd channel_power linear off`) with its values; returns markers and channel power |
| `shot` | Screenshot as PNG |
| `set` | Sweep (start/stop/points, center/span, CW), RBW, attenuation, sweep time, sweep accuracy, sample repeat, spur removal, trigger and level, level line, external gain, LOW/HIGH input, device id; IF, 10 MHz reference, battery offset, zero level with `--yes`; reads back |
| `gen` | Generator on LOW or HIGH output: frequency, level, output sweep (span, time, level change), modulation AM / NFM / WFM / external; energises only with `--on`; `--off` returns to the analyzer |
| `calout` | CAL output at 30, 15, 10, 4, 3, 2 or 1 MHz, or off |
| `trace` | List traces; unit, scale, reference level, averaging / hold; copy, subtract, freeze, view; values |
| `marker` | List markers; move to a frequency or index, peak search, delta, noise, tracking, trace, averaging, show/hide |
| `pause`, `resume` | Stop / restart the sweep (`resume --count N`: N sweeps, then paused) |
| `single` | N sweeps, or with `--trigger-level` the next sweep that reaches the level, then paused, with a timeout |
| `save`, `recall` | Store / load settings in flash slot 0..4, or load the defaults (need `--yes`) |
| `config` | `save` the configuration to flash, `clear` it (need `--yes`) |
| `serial` | UART header: show/set baud, save it, send text and read the reply |
| `correction` | Level offsets and the four frequency correction tables; change with `--yes` |
| `color` | List the display palette; set one color |
| `selftest` | Start the device self test (CAL output connected to the LOW input) |
| `ui` | Touch menu: `open`, `menu N [N..]`, `text VALUE`, `tap X Y`, `close`, `touchcal` (`--yes`), `touchtest`; `--shot` saves a screenshot after the action |
| `reset` | Reboot, or `--dfu` for the flash bootloader (needs `--yes`) |
| `backup [-o FILE]` | Status (sweep, tuning), level offsets and the four correction tables as JSON |
| `restore FILE [--yes]` | Writes back the values that differ: sweep, external gain, device id, battery offset, 10 MHz reference, zero level, level offsets, correction points. RBW, attenuation and IF are kept in the file but not restored (status cannot tell a fixed value from auto) |
| `raw` | Text shell commands (`help` lists them) |

Global options: `-j/--json`, `-p/--port` (or env `TINYSA_PORT`), `-v/--verbose`, `--timeout`.

## Output

- Point (`scan`, `read`): `freq_hz`, `level`, `unit` (`sample` in zero span).
- Summary (last line): `start_hz`, `stop_hz`, `points`, `step_hz`, `unit`, `peak_level`, `peak_hz`,
  `min_level`, `mean_level` (power mean for dB units), `noise_floor` (median), `peaks[]` with
  `freq_hz`, `level`, `above_floor_db`; with `--harmonics F0`: `harmonics[]` (`n`, `freq_hz`,
  `level`, `dbc`), `thd_percent`, `thd_db`.
- `-o file.csv`: `freq_hz,level_<unit>`, replaced. `log -o` appends `time, elapsed_s, peak_dbm,
  peak_hz, noise_floor_dbm`.
- `measure`: `mode`, `values`, `markers[]` (`marker`, `index`, `freq_hz`, `value`),
  `channel_power_dbm[]` for `channel_power` and `snr`.

## Analyses

- Peaks: local maxima at least `--threshold` dB (default 10) above the median level, at least 3
  points apart, strongest first.
- Harmonics: the strongest point within 2 points of each k*F0 inside the scan; THD =
  sqrt(sum of the harmonic powers) / fundamental power.
- `measure` uses the firmware's own measurements. The firmware computes channel power as the mean
  power over each third of the sweep times (channel width / RBW).

## Touch menu

The firmware's `menu` command invokes menu items by number, counted from 1 at the top of the top
menu, up to 4 levels: `ui menu 3 2` is FREQUENCY > STOP. A keypad item opened this way waits
for `text VALUE` (`ui text 300M`; units G M k m u) and does not block other commands. `ui open`
taps the plot at the point farthest from anything drawn, so the top menu appears without moving
a marker; in generator mode the menu fills the screen and `ui open` does not tap.

Top menu (measured): 1 PAUSE, 2 PRESET, 3 FREQUENCY, 4 LEVEL, 5 TRACE, 6 DISPLAY, 7 MARKER,
8 MEASURE, 9 CONFIG, 10 MODE.

| Menu | Items |
|---|---|
| PRESET | LOAD STARTUP, EMPTY 1..4, LOAD DEFAULTS, SAVE SETTINGS, STORE |
| FREQUENCY | START, STOP, CENTER, SPAN, ZERO SPAN, RBW, SHIFT FREQ, MARKER > CENTER |
| LEVEL | REF LEVEL, SCALE/DIV, ATTENUATE, UNIT, EXT GAIN, TRIGGER, LISTEN |
| TRACE | TRACE 1, ENABLE, FREEZE, CALC OFF, NORMALIZE, SUBTRACT OFF, TRACE > TRACE |
| DISPLAY | PAUSE SWEEP, WATERFALL, BIG NUMBER, DRAW LINE, SWEEP TIME, SWEEP POINTS, SWEEP ACCURACY, ROTATE DISPLAY |
| MARKER | MODIFY MARKERS, MARKER OPS, SEARCH MARKER, RESET MARKERS, 2 MARKERS, 4 MARKERS |
| MEASURE | OFF, HARMONIC, OIP3, PHASE NOISE, SNR, -3dB WIDTH, OCCUPIED WIDTH, MORE |
| CONFIG | TOUCH, SELF TEST, LEVEL CAL, VERSION, SPUR REMOVAL, SAMPLE REP, DFU, MORE |
| MODE | low input, high input, low output, high output (icons) |

Each list ends with BACK. LEVEL CAL (firmware `menu_calibrate`): connect HIGH and LOW, then CALIBRATE
or RESET CALIBRATION.

## Protocol notes

- Commands end in CR. The device echoes the line, prints the reply, then `ch> `. A bad value is
  answered with the usage text; the tool reports it as an error. Many setters print their
  current value after the usage line when sent without arguments (`rbw`, `attenuate`,
  `sweeptime`, `if`, `zero`, `ext_gain`, `calc`).
- `scanraw <start> <stop> <points>`: `{`, then per point `x` and a little-endian uint16, then `}`
  followed directly by `ch> `. Level in dBm = value / 32 - zero level (`zero`, 128). Point i is
  at start + i * (stop - start) / points, so the tool asks for stop + one step to end on stop.
  RBW auto = 2 x the point spacing (2.6 kHz..600 kHz). It does not change or pause the device
  sweep. 3000 points over 0-350 MHz: 2.2 s.
- `abort` runs in the shell thread and stops a running `scanraw`; its echo arrives inside the
  binary data, so the tool keeps the points before it and drains the rest.
- `capture`: 320x240 RGB565 big endian, 153600 bytes.
- Commands flagged `CMD_WAIT_MUTEX` run in the sweep thread; `level`, `output`, `status`,
  `text` run in the shell thread. `wait` and `waitscan` block the shell thread until the sweeps
  finish; with trigger single and no signal that is until the jog button is pressed (only the
  button sets `break_execute`), and USB writes then block. The tool uses `resume N` and polls
  `status`, refuses bare `wait` and `waitscan` in `raw`, and has a write timeout.
- `resume N` sets a sweep count next to the run flag; `status` says Paused only when both are
  clear, so on a running sweep `resume N` never pauses. `waitscan` sends `pause` first; the tool
  does the same before `resume N`.
- The MEASURE modes average 4 sweeps and move their markers while the average builds; `measure`
  reads after 5 sweeps (`--sweeps`). THD %, width and SNR are drawn on the screen only.
- After `selftest` the screen keeps "Touch screen to continue" (neither a remote nor a real touch
  closes it), and the analyzer stays in a test state: the 0 Hz spur reads about 0 dBm instead of
  -30 dBm, auto attenuation picks 30 dB, `recall defaults` does not clear it. A power cycle does;
  the level calibration is kept.
- Trigger single is one-shot: when it fires, the firmware sets the trigger to `T_DONE` (pause after
  this sweep), and a later `trigger <level>` keeps it there. `single --trigger-level` sends
  `trigger single` before the level each time.
- `output on` sent right after `mode`, `freq` or `level` is lost (measured; the output stays off);
  after a sweep-thread command (`vbat`) it holds. `gen` sends `vbat` before `output on`.
- A mode change runs `reset_settings`: the sweep, attenuation and markers go back to the mode's
  defaults and the generator output starts off.
- `level` prints its range only in a generator mode (`-76..-6` LOW, `-38..13` HIGH); the tool reads
  the mode from that. LOW and HIGH input are not distinguishable from the shell.
- `trace` prints dBuV with a space and the font's micro sign (0x1d) as `dB V`; the tool reads it
  as dBuV. Its "frozen" field is never printed (missing printf argument).
- `measure fm` accepts a modulation frequency of 1..2.5 kHz only (`menu_measure_acb`); outside it
  the device shows "Incorrect input" and turns the measurement off.
- `menu` with keypad items: the keypad waits for `text`; WAIT_MUTEX commands sent while a keypad
  opened by touch is waiting get `keypad active`.
- USB product strings tell devices with the shared `0483:5740` ID apart: `tinySA` /
  `tinysa.org` here, `NanoVNA-H` / `nanovna.com` for a NanoVNA. Ports that name another product
  are skipped; generic ChibiOS names are probed with `info`.

## Safety

- Maximum input +10 dBm on LOW, +20 dBm on HIGH, no DC (tinySA specification). Use an
  attenuator for transmitters.
- `gen --on` energises the LOW or HIGH output, `calout` the CAL output.
- Need `--yes`: `save`, `recall`, `config save`, `config clear` (erases the level and touch
  calibration), `serial --save`, `correction --set/--reset/--offset`,
  `set --if-freq/--ref-freq/--vbat-offset/--zero`, `ui touchcal`, `reset`.
- `raw` refuses `capture`, `scanraw`, `refresh`, `touchtest`, `touchcal`, `dump`, `waitscan` and
  bare `wait`, and sends anything else, including `clearconfig 1234` and `reset`.

## Tested

2026-12-06, `backup` (level offsets, 40 correction points) and `restore`: external gain and the
LOW level offset changed, restored with `--yes`, a second run found nothing.

NanoVNA-H PORT1 (10 MHz CW, `nanovna cw 10M --on`) to the tinySA LOW input: fundamental -1.1 dBm,
fine scan peak at 9 999 248 Hz (501 Hz steps), odd
harmonics at -8.7 / -13.3 / -16.9 / -19.9 dBc (square wave: -9.5 / -14.0 / -16.9 / -19.1),
even ones below -49 dBc, THD 46 % (square wave: 48 %). `single --trigger-level -20` returned
after one sweep; `--trigger-level 5` timed out after 5 s and left the device paused and responsive.
Device MEASURE modes on the 10 MHz carrier: harmonic -1.1 dBm, 2nd -58.7 dBc, 3rd -8.7 dBc, 4th
-53.3 dBc (tool scan: -58.4 / -8.7 / -52.8); THD 46.6 % over 0-100 MHz (tool scan 46.0 %); channel
power -1.6 dBm in a 10 kHz channel with -44 dBm beside it, SNR 42.6 dB; phase noise -81.4 dBc/Hz
at 9.9 kHz; -3 dB width 3.46 kHz (the 3 kHz RBW filter).
LOW input match, measured by the NanoVNA with the tinySA paused: SWR 1.06-1.12 from 50 kHz to
350 MHz, the same at 0 and 10 dB attenuation; while the tinySA sweeps, single readings jump up
to SWR 2.2.
NanoVNA carrier at 10 / 50 / 100 / 200 / 300 MHz, read with 500 Hz steps: peak within -0.5..+1 kHz
of the set frequency at every frequency (the two references agree within about 3 ppm at
300 MHz), level flat within 1.6 dB (combined NanoVNA output and tinySA response).

On a tinySA v0.3ZS304, firmware tinySA_v1.4-345-gf38c7d7, nothing connected to the ports, a
NanoVNA on the same PC: `find` (NanoVNA skipped), `info`, `status`, `scan` (1, 3, 290, 3000 points,
zero span, Ctrl+C during a 20000-point scan), `read` (measured, stored), `log` (point and range,
CSV), every `measure` mode with values (results only of noise), `shot`, `set` (sweep, center/span,
RBW, attenuation, sweep time, accuracy, repeat, spur, trigger, external gain, bad values, the
`--yes` guard), `gen` (LOW and HIGH, AM, NFM, output sweep, `--on` checked on the screen 4 of 4
times, level range check, `--off`), `calout`, `trace` (unit, scale, reference, averaging, values),
`marker` (frequency, peak, delta, off), `pause`, `resume`, `single`, `measure` on a real signal,
`selftest` (12 of 12 pass, CAL to LOW), `recall defaults`, `color`, `serial`, `correction`
(read), `ui` (open, menu, text, close), the `--yes` guards, `raw`, a device whose shell is stuck.

Not tested: generator and CAL output levels,
`save`, `recall 0..4`, `config save/clear`, `serial --save`, `correction` changes,
`ui touchcal`, `ui touchtest`, `ui tap`, `reset`, a USB unplug during `log`.
