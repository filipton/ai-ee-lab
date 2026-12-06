# kq bridge

Isolated USB-UART bridge for the KQ supply's TTL header: a Seeed XIAO RP2040 running this
firmware, plus two PC817 optocouplers. The XIAO's USB-C port becomes the supply's USB port.

| | |
|---|---|
| Board | Seeed XIAO RP2040 |
| USB | CDC ACM, `aee1:0001` (private VID, not in usb.ids), product "KQ UART Bridge", serial = RP2040 unique ID |
| UART | UART0, TX on GP0 (pad D6), RX on GP1 (pad D7), fixed 9600 8N1 |
| Relay | GP26 (pad D0), input of a relay module that switches the supply's mains (optional) |
| Status | Tested on one supply: `info`, `read`, `log`; relay pin without a relay (see Tested) |

Why this exists:
- **Backfeed:** a plain adapter's idle-high TX powers the supply's MCU through its RX pin. With
  the supply switched off, the MCU then stays half on.
- **Ground loop:** the header GND is the supply's output minus. A plain adapter ties it to the PC
  ground and has shifted the real output (see `../README.md`, Notes).

The optocouplers carry the data across, and no wire connects the two grounds.

## Firmware

```sh
cd tools/kq/bridge
cmake -S . -B build          # needs Pico SDK 2.x (PICO_SDK_PATH) and arm-none-eabi-gcc
cmake --build build -j
```

To flash, put the XIAO in boot mode. Once this firmware is on it, set the port to 1200 baud:
`stty -F /dev/ttyACM0 1200` (use the port `kq -j find` shows). The first time, hold B and press
R, or hold B while plugging it in. Then run `picotool load -x build/kq_bridge.uf2`, or copy the
`.uf2` to the `RPI-RP2` drive. After that `kq -j find` lists it.

Behavior:
- The UART always runs at 9600 8N1, whatever rate the host program asks for: the supply's UART
  has locked up after frames at other rates.
- Only frames reach the supply: `<`, 11 printable characters (`!` to `~`, not `>`), `>`. Every
  other byte from the host is dropped, because the supply's UART has locked up until a power
  cycle on other input.
- Frames that start with `<!` are for the bridge and never reach the supply. `<!r1xxxxxxxx>`
  drives D0 high (relay energized), `<!r0xxxxxxxx>` low, `<!r` with any other character only
  reads it. The reply is the same frame with that character replaced by the level read back from
  the pad (`0` or `1`). Other `<!` frames are dropped. kq pads with `00000002`: through a plain
  adapter the supply ignores such a frame (lowercase function, address 002).
- `<!pBBBBBBPxx>` starts raw mode: the UART runs at baud `BBBBBB` with parity `P` (`N`, `E`,
  `O`), every host byte goes to it unfiltered and every received byte to the host, error bytes
  included. The reply is the frame with the baud the UART really runs at (`<!p004799E00>` for
  4800). Raw mode ends when the host drops DTR or sets a line coding, which every program does
  when it opens the port, so the next `kq` finds the frame filter at 9600 again. Raw bytes at
  other rates lock up the supply's UART until a mains power cycle. For probing a bootloader.
- Setting the port to 1200 baud reboots the XIAO into its USB bootloader (`RPI-RP2`).
- Bytes from the supply reach the host only while a program has the port open (DTR set), so
  `kq` never reads stale frames.
- Bytes with a framing, parity or break error are dropped. A supply powering down reads as a
  break.
- LEDs (active low): green = USB configured by the host, blue = flashes for each byte received
  from the supply.

## Schematic

![schematic](schematic.svg)

`schematic.svg` is drawn by hand. The optocoupler symbols show the real pin numbers.

## Relay (optional)

A relay module on D0 lets `kq relay` and `lab power psu off|on|cycle` switch the supply's mains
(and so clear a trip) without a smart plug. Use a 1-channel 5 V module with high-level trigger (or an H/L jumper set to
H), transistor driver and flyback diode, contacts rated 10 A 250 VAC (e.g. SRD-05VDC-SL-C).
Low-level-trigger modules often do not switch fully off from a 3.3 V high.

| Module | XIAO |
|---|---|
| VCC | 5V (USB power, coil about 70-90 mA) |
| GND | GND |
| IN | D0 |

Switch the supply's mains through the NC (normally closed) contact: relay released = supply
powered. D0 is an input with a pull-down whenever the firmware is not running (reset, bootloader,
USB unplugged, PC off), so the supply then runs normally. A reflash releases the relay.

The contacts and their wiring carry mains: keep them away from the XIAO, the optocouplers and the
USB side, and unplug the supply before working on them. The relay is not in `schematic.svg`.

## Parts

All parts are through-hole. There are no SMD parts.

| Ref | Part | Note |
|---|---|---|
| U1 | Seeed XIAO RP2040 | |
| U2, U3 | PC817B, DIP-4 | pin 1 is next to the dot |
| R1 | 470 Ω, or two 1 kΩ in parallel | U2 LED current about 4 mA |
| R2 | 1 kΩ | pull-up on PSU RX to the supply's 3.3 V |
| R4 | 1 kΩ | U3 LED current about 2 mA, from PSU TX |
| R5 | 4.7 kΩ | pull-down on D7 |
| J1 | wires to the supply's header: 3V3 (marked 5V), GND, RX, TX | |

PC817 pins, top view, dot at top left. In the schematic U2 sits this way round. U3 is turned
180°, so its LED (pins 1, 2) faces the supply and its dot is at the bottom right.

```
  1 A (anode)    o---  4 C (collector)
  2 K (cathode)  ----  3 E (emitter)
```

## Wiring, pin by pin

USB side (XIAO only):

| From | To |
|---|---|
| XIAO 3V3 | R1 one end |
| R1 other end | U2 pin 1 (A) |
| XIAO D6 | U2 pin 2 (K) |
| XIAO 3V3 | U3 pin 4 (C) |
| XIAO D7 | U3 pin 3 (E) |
| XIAO D7 | R5 one end |
| R5 other end | XIAO GND |

Supply side (supply header only):

| From | To |
|---|---|
| PSU RX | U2 pin 4 (C) |
| PSU 3V3 (marked 5V) | R2, R2 other end to U2 pin 4 |
| PSU GND | U2 pin 3 (E) |
| PSU TX | R4 one end |
| R4 other end | U3 pin 1 (A) |
| PSU GND | U3 pin 2 (K) |

There is no wire between XIAO GND and PSU GND, and none between the XIAO 3V3/5V and the supply.

How it works:
- **XIAO → supply (U2):** D6 idles high, so the LED is off and R2 holds PSU RX at 3.3 V.
  When D6 goes low, the LED turns on and the transistor pulls PSU RX to about 0.2 V.
  The PC817 switches slower the larger its load resistor (datasheet fig. 10: rise time about
  6 µs at 100 Ω, about 70 µs at 4.7 kΩ). A bit at 9600 baud is 104 µs, so R2 is 1 kΩ, and R1
  gives enough LED current (about 4 mA, CTR at least 130%) to pull that 3.3 mA low.
- **Supply → XIAO (U3):** PSU TX idles high and powers the LED through R4, so the transistor
  conducts and D7 sits at about 3 V. When TX goes low, the LED turns off and R5 pulls D7 low.
  This line needs no supply-side power.
- **Supply off:** its 3.3 V and TX are dead, so nothing from USB reaches its MCU. D7 reads low (a
  break), which the firmware drops.

## Before you connect it

- **Header pins:** on the tested BR300-CKXS board the header pin marked 5V carries the 3.3 V
  logic supply (measured about 3 V). Measure yours against header GND with the supply on, and
  check which pins are GND, RX and TX. The order in the schematic is only a label.
- **Isolation:** keep the XIAO, its USB shell and its wires away from the supply's board and
  ground. The isolation is only as good as the gap between the two sides.

## Tested

On the BR300-CKXS unit in `../README.md`, with the circuit above on a XIAO RP2040, output off,
nobody at the panel:

- Firmware builds with Pico SDK 2.3.1 and arm-none-eabi-gcc 16.2, with no warnings under
  `-Wall -Wextra -Werror`. It enumerates as `aee1:0001`, and `kq -j find` lists it.
- `stty -F /dev/ttyACM0 1200` reboots into `RPI-RP2`; `picotool load -x` then flashes it.
- `kq info` (firmware `U4.0`), `kq read`, `kq log`. 10 minutes of `kq log -i 0.2` (6001
  replies) with no gaps: the 11 replies the supply held back (see `../README.md`, Notes) were each
  released by kq's address-002 nudge.
- Byte timing through the bridge: replies complete 26-32 ms after the request is written, and
  bytes arrive 1.04 ms apart (9600 baud), so the bridge passes them on as they come.
- Raw mode (2026-12-06): the reply gives the real rate (1199, 2400, 4799, 9600, 19199); at 9600
  8N1 a frame passes unfiltered and gets its reply; after the port is closed `kq info` works
  through the frame filter again.
- Bootloader probe with raw mode (2026-12-06): `0x7F` sent every 8 ms from before mains on
  (through `lab power`) until 6 s after, at 1200 8N1, 2400 8N1/8E1, 4800 8E1, 9600 8N1/8E1 and
  19200 8E1. The MCU sent nothing back (only the 0x00 of the power-down break), so no STC ISP
  ROM answers on this UART; the MCU type is still unknown.
- First builds that failed:
  - A divider (4.7 kΩ to the "5V" pin, 10 kΩ to GND). That pin is 3.3 V, so PSU RX idled at
    about 2.2 V and the supply never answered.
  - R2 4.7 kΩ and R1 1 kΩ. With U2's slow edges the supply lost a byte (1 in 471 frames in
    one run) and from then on answered one frame late.
- Backfeed: with USB connected and the supply switched off, its MCU goes fully off (checked by
  the user on the panel).
- Frame filter: reflashing over 1200 baud with the supply on, then AT commands, every byte value
  but `<`, and malformed frames sent to the port; the supply answered `info` and `read` after
  each. Not tested: whether the same input locks up the supply without the filter.
- Relay pin, no module fitted: `<!r1...>` and `<!r0...>` are answered with D0 read back as 1 and
  0, the level holds between kq runs, `<!x...>` gets no reply, and the supply keeps answering.
- Not tested yet: switching a relay module, output voltage against a multimeter with the bridge
  connected, readings with the output on, unplugging USB during a log.
