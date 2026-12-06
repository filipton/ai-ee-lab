# lab-gui

A desktop window for the bench: the wiring drawn from `lab show`, and a panel per instrument that
drives it through its tool (`lab run NAME -j ...`). Rust with GPUI (`gpui-kit`); the Python tools
stay the backend.

## Build and run

```sh
cargo build -p lab-gui          # toolchain pinned in rust-toolchain.toml (nightly-2026-12-01)
target/debug/lab-gui            # uses the bench lab uses (LAB_BENCH in .env)
cargo test -p lab-gui
```

`lab` must be on PATH (`./install.sh`).

## What it shows

- Overview: instruments as cards in rows by what they are wired to, signal flowing left to right.
  Wires are colored by port kind; dashed wires are temporary (`lab wire`). USB is a badge on the
  card. Switches and adapters wired to an instrument (a smart plug on its mains, a UART bridge)
  are not drawn on their own: their name, state and power sit next to the port they serve, and
  their controls in that instrument's panel (Attached). Only ones wired to no instrument are
  listed separately.
- Supply (kq): voltage, current, power, output state and CV/CC from `log -i 0.5`; voltage and
  current over the last 2 minutes; setpoints, OVP/OCP thresholds, output on/off; mains on, off
  and cycle through `lab power`. No serial command clears a trip or switches OVP/OCP off, so the
  Clear button and Cycle power-cycle the mains; the supply then comes back with the output off
  and its stored setpoints, and the panel sends the setpoints it applied again.
- Meter (zt): multimeter functions with a live reading, min/max/mean and a trend; scope waveform
  and measurements; the meter's own screen.
- tinySA: spectrum sweep with peaks and noise floor; its screen.
- NanoVNA: S11 return loss and SWR, Smith chart, S21; its screen.

## How it talks to the instruments

`backend.rs` runs one worker thread per component. A live stream (the tool's `log`) runs as a
child process; a command pauses it (SIGTERM), runs `lab run NAME -j ...` and restarts it, so
only one process holds the port at a time. `lab status --no-probe` every 5 s keeps the USB
states current without opening ports the panels hold.

## Tested (2026-12-06, X11, NVIDIA)

Overview with the bench filip; psu panel live readings; meter V DC live; tinySA sweep 1-350 MHz;
NanoVNA sweep 1-900 MHz with S11, SWR, Smith and S21. Not yet clicked through: the Clear and
Cycle buttons, OVP/OCP buttons, scope tab, screen tabs. The power cycle behavior behind Clear was
measured with `lab power psu cycle` (tools/kq/README.md).
