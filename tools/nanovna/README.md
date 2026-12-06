# nanovna

Controls a NanoVNA-H over USB: S11/S21 measurements, the device's MEASURE analyses, TDR,
every shell setting, and the touch menu for the settings that have no shell command.

| | |
|---|---|
| Device | NanoVNA-H (STM32F072, 101 points), firmware 1.2.50 (DiSlord based, tested below); 1.2.52 built from NanoVNA-D master by `lab update` since 2026-12-06 |
| Link | USB CDC `/dev/ttyACM*`, `0483:5740`; text shell with `ch> ` prompt, CR line end |
| Language | Python 3, needs `pyserial` |
| Status | tested on one NanoVNA-H with open ports; see *Tested* for what is not |

## Install

```sh
cd ~/projects/ai-ee-lab && ./install.sh nanovna
```

## Quick start

```sh
nanovna find                               # is the device visible?
nanovna status                             # sweep, bandwidth, calibration, battery, clock
nanovna scan 14.2M                         # SWR and impedance at one frequency
nanovna -j scan 1M 30M -q                  # summary of a 101-point sweep as JSON
nanovna scan 50k 900M -N 401 -o wide.s1p   # Touchstone file, 4 segments of 101 points
nanovna measure lc 14.2M                   # L-network that matches the load to 50 ohm
nanovna tdr --vf 0.66                      # distance to cable faults
nanovna shot screen.png                    # screenshot
nanovna ui menu --shot m.png               # open the touch menu (then ui item N, ui type ...)
```

## Commands

| Command | What it does |
|---|---|
| `guide`, `commands`, `skill` | Agent manual, machine-readable command list, Claude Code skill |
| `find` | NanoVNA serial ports, without opening them |
| `info` | Board, firmware version, build time, platform, points per scan, LCD size |
| `status` | Sweep, bandwidth, power, calibration, edelay, S21 offset, smooth, harmonic threshold, IF offset, TCXO, battery and its offset, UART baud, device clock, traces, markers |
| `scan` | S11 and S21 over a range (`-N` points, more than 101 in segments) or at one frequency; restores the device sweep |
| `read` | The sweep the device is showing now, read without changing anything |
| `log` | Repeated scans: best SWR, its frequency, R, X, S21 maximum per row |
| `measure` | `lc`, `resonance`, `cable`, `lcshunt`, `lcseries`, `xtal`, `filter` on a scan or the device sweep |
| `tdr` | Time-domain S11: reflections with distance, impedance after each, impedance profile CSV |
| `shot` | Screenshot as PNG |
| `set` | Sweep (start/stop/points or center/span, jog step), IF bandwidth, power, S11 electrical delay, S21 offset, smoothing, on-screen measure mode, time-domain display (on/off, impulse/step/bandpass, window); IF offset, harmonic threshold, TCXO, battery offset with `--yes`; reads back |
| `trace` | List traces; change format (30 formats), channel, scale, reference, Smith marker format; hide |
| `marker` | List markers; move to a frequency or index; show/hide one or all |
| `cw` | Continuous carrier on CH0 (`--on`), back to sweeping (`--off`) |
| `pause`, `resume` | Stop / restart the continuous sweep |
| `cal` | Calibration step: `reset open short load isoln thru done` (need `--yes`), `on`/`off` |
| `save`, `recall` | Store / load sweep and calibration in flash slot 0..4 (need `--yes`) |
| `config` | Flags `auto avg mode grid dot bk flip separator tif` (0/1); `save` and `clear` (need `--yes`) |
| `serial` | UART header: show/set baud, save it, switch the shell between USB and UART, send text and read the reply |
| `time` | Device clock: read, `--sync` to the host, `--set`, `--ppm` trim |
| `sd` | SD card: `list`, `get` (download), `delete` (needs `--yes`) |
| `color` | List the 32-entry display palette with names; set one color |
| `msg` | Message box on the device screen for N seconds |
| `ui` | Touch screen: `state`, `menu`, `item N`, `tap X Y`, `type TEXT --pad P`, `close`, `touchcal` (`--yes`), `touchtest`; `--shot` saves a screenshot after the action |
| `reset` | Reboot (waits for the device to come back), or `--dfu` for the flash bootloader (needs `--yes`) |
| `backup [-o FILE]` | Sweep, bandwidth, power, delay, smoothing, hardware tuning and the five calibration arrays (`data 2`-`6` with `frequencies`) as JSON |
| `restore FILE [--yes]` | Writes back the backup's settings that differ (hardware tuning included); the shell has no command that writes calibration data (NanoVNA-D `cal` takes `load|open|short|thru|isoln|done|on|off|reset`), so a lost calibration is reported; `cal` again, or write back a flash image (`lab backup NAME --image`, `lab restore NAME --image`) |
| `raw` | Text shell commands (`help` lists them) |

Global options: `-j/--json`, `-p/--port` (or env `NANOVNA_PORT`), `-v/--verbose`, `--timeout`.

## Output

- Point (`scan`, `read`): `freq_hz`, `s11_re`, `s11_im`, `s11_db`, `s11_phase_deg`, `swr` (null when
  abs(S11) >= 1), `r_ohm`, `x_ohm`, `l_series_h` / `c_series_f`, `s21_re`, `s21_im`, `s21_db`,
  `s21_phase_deg`.
- Summary (last line): `s11_min_hz`, `swr_min`, `r_ohm`, `x_ohm`, `swr2_low_hz`/`swr2_high_hz`,
  `resonances_hz`, `s21_max_db/hz`, `s21_min_db/hz`, `s21_3db_low_hz`/`s21_3db_high_hz` (null when
  S21 < -50 dB).
- `-o x.s1p` / `x.s2p`: Touchstone `# HZ S RI R 50`; S12 and S22 written as 0 (not measured).
  `-o x.csv`: point fields as columns. Both replace the file. `log -o` appends.
- `tdr`: `peaks[]` with `distance_m`, `time_s`, `reflection` (signed impulse; + = higher impedance),
  `z_after_ohm`; `resolution_m`, `range_m`. `-o` CSV: `time_s, distance_m, impulse, step, z_ohm`.
- `ui`: `mode` (`normal`, `menu`, `keypad`), `menu_buttons`, `file` with `--shot`.

## Analyses

`measure` uses the formulas of the firmware's `measure.c`, in double precision, with linear
interpolation between points (the firmware interpolates parabolically).

| Mode | Connection | Result |
|---|---|---|
| `lc` | load on CH0 | L-network solutions (source shunt, series, load shunt) to match `--r0` at `--at` or the best-match point |
| `resonance` | load on CH0 | frequencies where X = 0 with R and X, or the point of smallest abs(X) |
| `cable` | open-ended cable on CH0 | quarter-wave frequency, electrical length, length (`--vf`) or VF (`--length`), Z0, one-way loss fitted as a + b sqrt(f) + c f |
| `lcseries` | DUT in series CH0 -> CH1 | fs, Rm, Lm, Cm, Q from the S21 peak and the +-45 degree points |
| `xtal` | crystal in series CH0 -> CH1 | as `lcseries` plus fp, df, Cp |
| `lcshunt` | DUT from a through line to ground | f, R, L, C, Q from the S21 notch |
| `filter` | filter CH0 -> CH1 | type, center, -3/-6 dB bandwidth, Q, -3/-6/-10/-20 dB points per side, roll-off |

S21 modes return `"found": false` when S21 stays below -50 dB.

`tdr` follows `transform_domain()` in `main.c`: Kaiser window (beta 0 / 6 / 13), lowpass with the
scan on k*f1 (k = 1..N) and DC extrapolated from the first two points, mirrored spectrum,
inverse FFT, step = running sum. Unlike the firmware, the running sum starts with the
negative-time half, so an open end steps to 1 instead of about 0.5. Only the first half of the
output (positive time) is reported. `--start` gives bandpass mode (magnitude only, no impedance).

All analyses were checked against synthetic circuits (series and shunt RLC, crystal with Cp,
75 ohm cable, 2nd-order bandpass, 5 m 75 ohm open line for TDR); on real parts: a 20 cm cable (`cable`,
`tdr`) and a whip antenna (`resonance`, `lc`).

## Touch menu

The firmware has settings with no shell command (velocity factor, measure R, port Z
renormalization, calibration load R, SD card saving, marker search/tracking, USB serial UID ...).
`ui` reaches them by remote touch (`touch`/`release`):

- `ui menu` taps the plot at the point farthest from anything drawn (found in a screenshot), so
  the tap cannot grab a marker; the firmware reopens the last used submenu.
- `ui item N` finds the buttons by their 1 px borders and taps button N (0 = top).
- `ui type TEXT --pad P` taps keys on the keypad that is open; P is the layout the value uses
  (`freq`, `ufloat`, `percent`, `float`, `mfloat`, `mkufloat`, `nfloat`, `text`, see `keypads_*` in
  `ui.c`). A value is applied with a unit key or the keypad's enter key (x1 / ENTER / %).
- Verified: main menu DISPLAY, MARKER, STIMULUS, CALIBRATE, RECALL, MEASURE, SD CARD, CONFIG,
  PAUSE SWEEP; DISPLAY > TRANSFORM > VELOCITY F. with the percent pad.

## Protocol notes

- Commands end in CR. The device echoes the line, prints the reply, then `ch> `. At most 4
  arguments and 63 characters per line; `"..."` quotes an argument.
- `scan <start> <stop> <points> 135` (mask 0x87) replies `uint16 mask, uint16 points`, then per
  point `uint32 Hz, float32 S11 re/im, float32 S21 re/im` (little endian). 101 points: 0.32 s at
  1 kHz bandwidth. It leaves the sweep paused on the scanned range; the tool sends
  `sweep <start> <stop> <points>` and `resume` afterwards (run/pause state is not readable). 1
  point divides by zero in the firmware; the tool scans 2 and keeps one.
- `capture`: 320x240 RGB565 big endian, 153600 bytes, 0.9 s. `sd_read`: `uint32 size` then the file;
  `err: ...` text instead when there is no card or file.
- `scan`, `capture`, `cal`, `touch` run in the sweep thread, which also runs the touch UI. While a
  menu or keypad is open they wait; the timeout error says so. A timed-out scan still runs later
  and leaves the sweep paused; the tool prints the `raw` command that restores it.
- A touch breaks the running sweep, and the plot is redrawn only after the next complete sweep.
  The tool sends `cal` (status only, runs in the sweep thread after a complete sweep) after each
  tap, before the next tap or screenshot. Without it a second tap can arrive while the UI still
  handles the first and is lost, and a screenshot shows a half-drawn screen.
- `sweep span X` sets CW and `sweep cw X` sets the span: the word list `start|stop|center|span|cw`
  and the enum `ST_START, ST_STOP, ST_CENTER, ST_CW, ST_SPAN` differ. `set --center/--span` sends
  start/stop.
- Changing the sweep range moves the markers (`update_marker_index`). `marker <n>` alone also
  selects that marker. Hiding the active marker hides the trace header. `trace <n> <format>`
  makes trace n the current one.
- `config` flags and the transform state are write-only from the shell.
- `usart_cfg <baud>` changes RAM only; `saveconfig` (or the menu's SAVE CONFIG) keeps it. The baud
  rate applies to the UART header; USB ignores it. `config connection 1` moves the shell to the
  UART at once, so the switch cannot be saved over USB; the menu or a power cycle brings USB back.
- `msg` with delay 0 waits for a touch in the sweep thread; the tool always passes a delay.
  `touchtest` blocks until the jog button is pressed. `touchcal` needs real touches (remote
  touches bypass the calibration).
- `edelay` takes and prints picoseconds for S11; `edelay s21 <v>` sets 0 (firmware bug).
- `save`/`recall` usage text prints garbage (swapped printf arguments); the F072 build has 5 slots.
- USB product strings tell devices with the shared `0483:5740` ID apart: `NanoVNA-H` /
  `nanovna.com` here, `tinySA` / `tinysa.org` for a tinySA (both report serial `400`). Ports that
  name another product are skipped; generic ChibiOS names are probed with `info`.

## Safety

- The ports must not see DC, a powered circuit or transmitter power: use a DC block and an
  attenuator. `cw --on` puts a continuous carrier on CH0.
- Need `--yes`: `cal` steps other than `on`/`off`, `save`, `recall`, `config save`, `config clear`
  (erases every calibration and the touch calibration), `serial --save`, `serial --connection`,
  `set --if-offset/--threshold/--tcxo/--vbat-offset`, `sd delete`, `ui touchcal`, `reset`.
- `raw` refuses `capture`, `scan_bin`, `sd_read`, `refresh`, `touchtest` and binary `scan`, and
  sends anything else, including `clearconfig` and `reset`.

## Tested

2026-12-06, `backup` (101 points of all five calibration arrays) and `restore`: bandwidth and
electrical delay changed, the dry run listed both, `--yes` set them back, a second run found
nothing.

On a NanoVNA-H, firmware 1.2.50 (build May 16 2026), ports open, calibration loaded, a tinySA on
the same PC: `find` (tinySA skipped), `info`, `status`, `scan` (1, 101, 401 points, `.s1p`),
`read`, `log` (`-n`, Ctrl+C, CSV), every `measure` mode, `tdr` (lowpass and bandpass, CSV),
`shot`, `set` (sweep, center/span, bandwidth, smooth, transform display, measure mode, TCXO
guard and write of the same value), `trace`, `marker` (frequency, index, on/off), `cw` on/off,
`pause`/`resume`, `config separator`, `serial` (baud, send, guards), `time --sync`, `sd` (no card),
`color`, `msg`, `ui` (menu, item, type on the percent pad, close, state, screenshots), `cal on/off`,
the `--yes` guards, `raw`, a missing port, a port held by another program, a scan interrupted with
Ctrl+C.

`set --power` and `cw`, read with a tinySA on CH0 (dBm at 10 / 50 / 100 / 200 / 300 MHz):
2 mA -10.6 / -10.9 / -11.0 / -11.4 / -10.3, 4 mA -4.6 / -4.9 / -5.0 / -5.4 / -4.3,
6 mA -1.6 / -1.9 / -2.0 / -2.9 / -1.3, 8 mA 0.4 / 0.6 / 0.5 / 0.1 / 1.2, auto -2.1 / -1.9 / -2.0 /
-1.9 / -1.3; carrier frequency within -0.5..+1 kHz of the setting (tinySA 500 Hz steps).

A 30 cm whip antenna on CH0: best SWR 1.66 at 287.5 MHz (Z 68.4 - j23.7), SWR <= 2 from 282.8 to
294.2 MHz, X = 0 at 328.3 MHz (R 102) and 349.5 MHz (R 204); SWR 50 at 100 MHz. `measure lc 288M`
gave series 20.4 nH + 2.95 pF across the antenna (or series 14.9 pF + 40 nH); checked by hand,
the first network turns 69.9 - j22.9 into 50.0 + j0.0.

Not tested: `cal` collection steps, `save`, `recall`, `config save`, `config clear`,
`serial --save`, `serial --connection`, `sd get/delete` with a card, `ui touchcal`, `ui touchtest`,
`reset`, a USB unplug during `log`, the S21 analyses (`lcseries`, `lcshunt`, `xtal`, `filter`) on real parts.
