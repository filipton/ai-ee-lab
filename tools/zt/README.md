# zt — ZOYI ZT-703S (OpenOSC) from the command line

`zt` controls a ZOYI ZT-703S scopemeter running the [OpenOSC](https://github.com/bve/OpenOSC)
firmware over USB, without any GUI: multimeter readings and logging, scope measurements,
waveform capture and recording, scope settings, screenshots, FFT, the signal generator, files
on the meter, the protocol decoder, and raw SCPI.

It finds the meter by itself, switches between the scope and multimeter screens when a command
needs it, and prints plain text or JSON (`-j`), so it works for people, scripts and AI agents.

| | |
|---|---|
| Device | ZOYI ZT-703S (should also work on the ZT-706S and clones such as ANENG AOS03) |
| Firmware | OpenOSC; tested with 0.23.17 (needs 0.21.9+ for waveform frames, 0.22.10+ for some features) |
| Link | USB CDC serial `/dev/ttyACM*`, USB ID `0483:572a`, manufacturer `OpenOSC` |
| Language | Python 3, one file; needs `pyserial` (Pillow optional, for PNG screenshots) |
| Status | Tested against real hardware on 2026-12-05 (see [Tested](#tested)) |

## Install

```sh
cd ~/projects/ai-ee-lab && ./install.sh zt
```

On the meter: **Settings → Files & USB → USB controller: Enabled**, and **Settings → Device →
Performance → Run mode: 200/100**. USB data is switched off in the faster 280/140 and 360/90
modes. Plug it straight into the PC, not through a hub.

## Quick start

```sh
zt find                              # is the meter on USB?
zt info                              # firmware, mode, capabilities
zt dmm                               # 3.911 V  [DC volts]
zt dmm -f res                        # switch to resistance, then read (OL = open)
zt log -d 10m -i 0.5 -o volts.csv    # multimeter log for 10 minutes + summary
zt meas                              # scope: freq, Vpp, RMS, mean, min, max, duty
zt wave -o cap.csv                   # one waveform (both channels) to CSV
zt shot screen.png                   # screenshot of the meter's display
```

## Commands

### General

| Command | What it does |
|---|---|
| `zt guide` | Manual for AI agents: first steps, workflows, JSON fields, gotchas, safety |
| `zt commands` | Every command with examples; `zt -j commands` = full machine-readable spec |
| `zt skill` | The Claude Code `SKILL.md` for zt (installed by `install.sh`) |
| `zt find` | List OpenOSC meters on USB (no connection) |
| `zt info` | Port, serial number, firmware, mode, `SYST:CAP?` capabilities |
| `zt mode [scope\|dmm\|gen]` | Show or change the screen. Scope ↔ multimeter re-connects USB; `zt` waits for it |
| `zt scpi CMD [CMD ...]` | Raw SCPI. Queries (header ending in `?`, e.g. `SYST:DMM:CONT? LOGGING`) print the reply, commands print `ok` or the error. Binary replies: `--raw-out FILE` |

### Multimeter (switches to the multimeter screen if needed)

| Command | What it does |
|---|---|
| `zt dmm` | One reading |
| `zt dmm -f FUNC` | Select a function first, wait for a settled reading |
| `zt dmm -r auto\|N` | Auto range or range index N (`--ranges` lists them) |
| `zt dmm --hold on --rel off` | HOLD / relative |
| `zt dmm --hold-mode MAN\|DEL\|STAB\|AUTO` | What HOLD does |
| `zt dmm -f temp --tc-type J --cold-junction 22 --temp-unit C` | Thermocouple type, manual cold junction (°C or `NONE`), screen unit |
| `zt dmm-stats [--reset]` | The meter's own count/min/max/avg |
| `zt log` | Log readings: `-d 10m` duration (default until Ctrl+C), `-i 0.5` interval, `-o file.csv`, `-f FUNC`, `-n N` readings, `-q` quiet, `--all` keep repeats |

Functions: `vdc vac mvdc mvac adc aac madc maac res cap cont diode temp`
(aliases: `v dcv acv mv a ma ohm r c beep d t`). Values are SI: volts, amps, ohms, farads, °C.
The meter produces about 3 readings per second; `log` records each new reading once.

### Oscilloscope (switches to the scope screen if needed)

| Command | What it does |
|---|---|
| `zt meas [-c 1\|2\|1,2] [--rec]` | Measurements per channel (screen window, or the whole record with `--rec`); without `-c` a channel that is off is `null` |
| `zt meas-log -d 1h -i 5 -o m.csv` | Log measurements; `--field vpp` picks the summary field |
| `zt wave -o cap.csv` | Waveform of the enabled channels, 4000 points (decimated) |
| `zt wave --full` | Every sample of the record |
| `zt wave --peak` | Min/max decimation, keeps narrow glitches |
| `zt wave --envelope 1000` | Min/max envelope of the whole record in 1000 buckets |
| `zt wave --single [--trigger-timeout 30s] [--resume]` | Arm a single capture, wait for the trigger, read it |
| `zt record -o DIR -d 60 -i 2` | A waveform every 2 s into `DIR/frame_00001.csv …` + `DIR/index.jsonl` |
| `zt record -o DIR --single -n 20` | Save the next 20 triggered captures |
| `zt scope run\|stop\|single\|force\|auto` | Capture control (`auto` = Auto Setup) |
| `zt scope status` | Trigger state, sweep, sample rate, counters |
| `zt scope settings` | Timebase, trigger, memory depth, per-channel settings |
| `zt scope set ...` | Change settings (below) |
| `zt fft [-o fft.csv] [--top 5]` | The spectrum of the scope's FFT view (`zt menu display FFTSOURCE CH1` turns it on; the first spectrum comes after one acquisition, which `fft` waits for) |
| `zt decode [--proto UART] [--set UART:BAUD=9600] [--data] [-o dec.csv] [--save]` | Protocol decoder: protocol, settings (`DEC:<KEY> <VALUE>`), decoded events, CSV saved on the meter |
| `zt counter [-c 1\|2]` | Hardware frequency counter and its quality |
| `zt action savecsv\|saveraw\|centerchannels\|resetpan\|triggermidpoint\|armsingle` | Analyze actions; `savecsv`/`saveraw` store the capture in `CAPTURES/` |
| `zt bode status\|open\|run\|stop\|data\|save\|exit` | Bode sweep; `run --yes --wait 5m -o bode.csv`; setup rows with `zt menu bode`. The Bode panel needs CH2 on: with it off `BODE:ACT OPEN` answers `-221 Settings conflict` |

`zt scope set` options: `--tdiv 1ms`, `--toffs 2ms`, `--on1 on|off`, `--vdiv1 500mV`,
`--offs1 0.2`, `--coup1 DC|AC|GND`, `--probe1 10` (same with `2` for CH2),
`--trig-src 1|2`, `--trig-level 1.2`, `--trig-slope POS|NEG`, `--trig-sweep AUTO|NORM|SING`,
`--trig-pos 25`, `--mdep 16k`, `--roll on|off`, `--trig-mode EDGE|PULS|RUNT|SLOP|VID`,
`--trig-when ANY|LESS|GRE|INS|OUTS`, `--trig-tmin 1us`, `--trig-tmax 10us`, `--trig-high 2`,
`--trig-low 0.8`, `--trig-pol POS|NEG`, `--nrej on|off`, `--video-std PAL|NTSC`,
`--video-sync FIEL|ODD|EVEN|ALIN|LINE`, `--video-line 21`, `--interleave ON|OFF|AUTO`,
`--bwl1 on|off`. Numbers accept SI suffixes (`500mV`, `1ms`, `16k`).

### Recording on the meter (USB can be unplugged)

| Command | What it does |
|---|---|
| `zt rec start` / `zt rec stop` | CSV logging: every reading to `LOGS/DMMnnnnn.CSV` (about 3/s, file limit 1 MiB) |
| `zt rec start --session [--mode Interval\|Event] [--interval '10 s'] [--duration '8 h'] [--band '5.0 %']` | Session log: statistics per interval, or a record per change, to `LOGS/SESnnnnn.CSV` (limit 4 MiB) |
| `zt rec stop --session` | End the session log |
| `zt rec status` | CSV logging on/off, session settings, power-off timer, files in `LOGS` |
| `zt rec pull [FILE] [-o out.csv]` | Download a log (default: the newest) and summarize it |

With USB plugged in, the probe COM is connected to the PC ground. For floating circuits: `zt rec
start`, unplug USB, measure, plug USB back in, `zt rec stop`, `zt rec pull`. The meter does not
power itself off while a log runs. The session start/stop row is a toggle whose state SCPI
cannot read: `zt rec` watches the `LOGS` folder (a file appears when a session ends) to detect
and correct a session it started or stopped by mistake. Switching to the scope ends a session
log (firmware rule).

### Other

| Command | What it does |
|---|---|
| `zt shot [file.png]` | Screenshot (320×240; PNG needs Pillow, otherwise BMP) |
| `zt gen [--func SIN\|SQU\|TRI\|HALF\|POS\|RAMP\|ARB] [--freq 1k] [--duty 50] [--on\|--off]` | Signal generator. The output only turns on with an explicit `--on` |
| `zt gen --arb table.csv [--arb-rate 20k]` | Load an arbitrary table: 2-1024 codes 0-4095, separated by newlines, commas or spaces |
| `zt gen --startup OFF\|REST --level DED\|LOW\|HIGH\|CUST --low-code N --high-code N --drive FACT\|PWM` | Output at power-on, level profile and DAC codes, square drive (ZT703S) |
| `zt files [SCREENSHOTS\|LOGS\|CAPTURES\|DECODE\|FRA]` | Files stored on the meter |
| `zt pull FOLDER/FILE [dest]` | Download one of them |
| `zt rm FOLDER/FILE --yes` | Delete one of them |
| `zt menu MENU [ROW [VALUE]] [--run]` | Any on-screen menu row: `display ch1 ch2 acq meas dmm bode colors scope-layout gen-layout dmm-layout`. No row lists all rows; a choice is set by name (`'10 s'`, `Hann`), index, number or on/off |
| `zt settings [PATH [VALUE]] [--keys]` | `settings.json` values (`SYST:SET`); no path lists all paths |
| `zt key KEY [--ms 1200]` | Press a panel key: `F1-F4 MENU UP DOWN LEFT RIGHT MODE HOLD AUTO REL` |
| `zt sys [--power-off MIN] [--display-off S] [--dim PCT] [--remote on\|off] [--clock 200\|280\|360] [--parallel on\|off] [--diag]` | Idle timers, remote mode, performance profile, parallel mode; `--diag` adds stalls, boot times, performance, memory |
| `zt cal` | Calibration status and factory record (read only) |
| `zt backup [-o FILE]` | Every `SYST:SET` setting, the setup rows of the display, channel, acquisition, measurement, Bode and DMM menus, the calibration record and the file lists as JSON |
| `zt restore FILE [--yes]` | Writes back the settings and menu rows that differ; the dry run lists them (it switches screens to read the menus and returns to the one it started on) |
| `zt update FILE.OSC [--yes]` | Install an OpenOSC package; without `--yes` only checks the file and the meter (Recovery / firmware notes) |

### Global options

| Option | |
|---|---|
| `-j, --json` | JSON output: one object per line; errors as `{"error": "..."}` |
| `-p, --port /dev/ttyACM0` | Skip auto-detection (env `ZT_PORT`) |
| `-s, --serial SN` | Pick one of several meters by USB serial (env `ZT_SERIAL`) |
| `--no-switch` | Fail instead of changing between scope and multimeter mode |
| `-v, --verbose` | Print SCPI traffic to stderr |
| `--timeout 10` | Reply timeout in seconds |

Durations: `30`, `30s`, `10m`, `2h`, `1h30m`. Exit code 0 = success, 1 = error (message on stderr,
or JSON on stdout with `-j`), 2 = a settings command was partly refused.

## Output formats

`zt -j dmm`
```json
{"time": "2026-12-05T15:58:09.582+01:00", "func": "vdc", "value": 3.905, "unit": "V",
 "status": "ok", "range": 2, "auto_range": true, "hold": false, "rel": false, "seq": 745, "t_us": 299299000}
```
`status` is `ok`, `overload` (shown as OL; `value` is null) or `no_reading`.

`zt log -o f.csv` columns: `time, elapsed_s, func, value, unit, status, range, auto_range, hold, rel, seq`.
With `-j` it prints one reading per line and ends with
`{"summary": {"count", "invalid", "min", "max", "mean", "stdev", "first", "last", "pk_pk", "func", "unit", "duration_s", "rows", "file"}}`.

`zt -j meas` → `{"time": ..., "ch1": {...}, "ch2": {...}}` with per channel:
`freq_hz, vpp, rms, period_s, mean, min, max, ac_rms, duty_pct, rising_edges, counter_hz,
amplitude, top, bottom, clipped, freq_source` (null when not measurable).

`zt wave -o f.csv` columns: `t_s, ch1_v, ch2_v` (envelope: `t_s, ch1_min_v, ch1_max_v, ...`).
`zt -j wave` prints a summary per channel (`points, dt_s, span_s, t0_s, vmin, vmax, vmean`);
add `--data` to include the samples.

`zt record` writes one CSV per frame and `index.jsonl` with the same summary per frame.

## Recipes

```sh
# How stable is a supply rail over an hour?
zt log -f vdc -d 1h -i 1 -o rail.csv

# Agent-friendly: one JSON reading, parse "value"
zt -j dmm | jq .value

# Capture the next glitch below 3.0 V on CH1
zt scope set --trig-src 1 --trig-slope NEG --trig-level 3.0 --tdiv 100us
zt wave --single --peak --trigger-timeout 10m -o glitch.csv

# Frequency of a PWM signal every 10 s for 30 minutes
zt meas-log -c 1 -i 10 -d 30m --field freq_hz -o pwm.csv

# Fast transfers: lower the memory depth
zt scope set --mdep 16k
```

## How it works

- Finds `/dev/ttyACM*` with USB ID `0483:572a` and manufacturer `OpenOSC`, opens it exclusively,
  and checks `*IDN?` (`OpenOSC,<profile>,<serial>,<version>`). Profile `DS1052` = scope screen,
  `XDM1041` = multimeter screen. Switching between them (`SYST:MODE`) re-enumerates USB: the
  meter can drop off before the command's flush returns (EIO, seen 2026-12-06), which `zt` treats
  as the switch starting, then reconnects.
- Multimeter: `CONF:*` selects the function; readings come from `SYST:DMM:RES?`
  (function code, value, status, range, auto, hold, rel, sequence, timestamp).
- Scope: settings via `ACQ:SETT?` / `ACQ:STAT?`; measurements via `WAV:SNAP` + `WAV:MEAS?`.
  `WAV:MEAS?` waits about 1.0 s for the acquisition in progress and answers `NAN` with error
  -230 when it takes longer (512K points at 327 kS/s is 1.6 s per frame); `zt meas` asks again
  until a frame is done. `ACQ:STAT?` progress is `running,frame number,points,0`.
  waveforms via `WAV:FRAM?` / `WAV:ENV?` (one binary block for all channels).
  Volts = `(byte − yorig − yref) × yinc` from the preamble.
- Screenshots via `DISP:DATA?` (BMP block).
- If USB drops during a log or recording, `zt` reconnects and continues.

The SCPI reference is in the OpenOSC wiki (*SCPI Reference*) and `docs/SCPI_DESKTOP.md` in
the OpenOSC repository; offline copies are in `~/zt703s-firmware/docs/`.

## Troubleshooting

| Symptom | Fix |
|---|---|
| `no OpenOSC meter found` | Meter on and running OpenOSC (not Recovery)? USB controller *Enabled*, run mode *200/100*? Try another cable/port |
| `... is in use by another program` | Close zoyi_gui, the OpenOSC Panel browser tab or another `zt` |
| Frequent disconnects, `error -71` in `journalctl -k` | Cable or connector. Avoid hubs |
| `meas` shows `--` for frequency | No periodic signal in the window; widen `--tdiv` or check the trigger |
| `wave --single` times out | No trigger: check source, level and slope (`zt scope settings`) |
| `fft` fails | Turn the FFT view on: `zt menu display FFTSOURCE CH1` (or Analyze → Display → FFT) |
| Slow `wave`/`record` | Lower the memory depth (`zt scope set --mdep 16k`) or use `--points` |

## Safety

The USB port is **not isolated** from the probe inputs: probe ground is connected to the PC's
ground. Never measure mains or floating circuits while the meter is plugged into the PC. The
generator output never turns on unless `zt gen --on` is given, and `zt bode run` (which drives
it) needs `--yes`. `zt rm` needs `--yes`. `zt update FILE --yes` installs firmware (without `--yes` it only checks);
calibration runs (`SYST:CAL:ZERO/GAIN/INT`) are left out on purpose; `zt cal` only reads.

## Tested

Against a ZT-703S with OpenOSC 0.23.17: `find`, `info`, `mode` both ways, `dmm` with function
changes, `log`, `dmm-stats`, `meas`, `meas-log`, `wave` (decimated, `--full`, `--envelope`,
`--single` timeout), `record`, `scope set/status/settings/run`, `shot`, `gen` (status only),
`files`, `scpi`. Not yet tested: `decode`, `pull`, `gen --on`, `scope auto`.

With OpenOSC 0.23.18 (2026-12-06): `fft` right after turning the FFT view on and with it off,
`meas` at 512K points (1.6 s frames, 6 of 6 runs) and on a stopped scope, `meas` with CH2 off,
`bode open` with CH2 off (error naming `--on2 on`), `scope run` with a setting (refused).

2026-12-06, same meter: `rec start/stop/status/pull` (a 6 s CSV log of 20 readings; session log
start, start while running (saved the running one first), stop, stop with none running (the
session it started was ended and reported), `pull` of both kinds), `menu` (list dmm, display,
bode; set a choice by name; a bad name lists the choices), `settings` (list, read, `--keys`),
`key HOLD`, `dmm --hold-mode`, `sys`, `sys --diag`, `cal`, `counter`, `bode status/open/data/exit`
(output stayed off), `scope set` with `--trig-mode --nrej --interleave --bwl1 --bwl2` (current
values), `gen` status and `--arb` (64 codes, output stayed off), `decode --set`, `action resetpan`,
`rm` refusal without `--yes`, `scpi` with a query that takes an argument. Not tested: `bode run`,
`rm --yes`, `key MODE`, `sys --parallel/--clock/--remote`, `decode --save`, the other trigger modes,
`dmm --tc-type/--cold-junction`, unplugging USB while `rec` runs.

## Recovery / firmware notes

`zt update OpenOSC-Firmware-ZT703S-vX.OSC` follows OpenOSC's `scripts/scpi_flash.py`: it reads the
version inside the package (format 2 header, then bytes 32-63 of the image) and asks
`SYST:REC:INST?` (read only; `1,1` = Recovery installs on request). With `--yes` it uploads the
package in 512-byte `MMEM:UPL:DATA` blocks (error queue checked every 64), compares
`MMEM:UPL:END?` with the size and CRC-32, sends `SYST:REC:INST "<name>"`, waits for the meter to
leave USB (30 s) and return (120 s), and checks that the same serial reports the package's
version. JSON: `file, package_version, installed_version, newer, serial, bytes, updated`.
Recovery checks that the package is for this board and shows the reason on screen if it refuses.
Tested 2026-12-06: the check without `--yes` with 0.23.17 and 0.22.21 packages on 0.23.17, and the
file name refusal. `lab update meter --yes` on 2026-12-06: 0.23.17 to 0.23.18 (stable release
download, backup, upload, install, back with the same serial) in 70 s; afterwards every setting
and menu row matched the backup.

`zt backup` reads 34 settings and 96 menu rows in about 5 s. `zt restore` tested with brightness
and the DMM digit font changed (both and the dependent LOOKPRESET row written back; a second run
finds nothing). Strings are written quoted, Booleans as ON/OFF.

Hold **F2** at power-on (or `zt scpi SYST:REC`) for OpenOSC Recovery; hold **F1** for the stock
updater. Original firmware for reverting: `~/zt703s-firmware/stock/ZOYI-703S-FW-V1.6.27.ZTK`.
