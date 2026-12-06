// USB CDC to UART bridge for the KQ supply's TTL header, on a Seeed XIAO RP2040.
// UART0: TX on GP0 (pad D6), RX on GP1 (pad D7), always 9600 8N1. Relay driver input on GP26
// (pad D0).

#include <stdbool.h>
#include <stdint.h>

#include "hardware/gpio.h"
#include "hardware/uart.h"
#include "pico/bootrom.h"
#include "pico/stdlib.h"
#include "tusb.h"

#define PSU_UART uart0
#define PSU_TX_PIN 0
#define PSU_RX_PIN 1
// The supply only speaks 9600. Frames at other rates have left its UART deaf until a power
// cycle, so the rate a host program asks for is ignored, except BOOT_BAUD.
#define PSU_BAUD 9600
// Setting the port to this rate (stty -F /dev/ttyACM0 1200) reboots into the USB bootloader.
#define BOOT_BAUD 1200
// Lets the SET_LINE_CODING control transfer finish before USB goes away.
#define BOOT_DELAY_MS 20

// XIAO RP2040 LEDs, active low.
#define LED_GREEN_PIN 16
#define LED_RED_PIN 17
#define LED_BLUE_PIN 25
#define RX_BLINK_MS 30

// Input of a high-level-trigger relay module. At reset and in the bootloader the pad is an input
// with a pull-down, so the relay is released whenever this firmware is not running.
#define RELAY_PIN 26

// A byte with a framing, parity or break flag is noise: the supply powering down pulls the
// line low through the optocoupler, which reads as a break.
#define UART_ERROR_BITS (UART_UARTDR_FE_BITS | UART_UARTDR_PE_BITS | UART_UARTDR_BE_BITS)

// The supply's UART has locked up until a power cycle on input that is not a frame (other baud
// rates, binary data, line glitches). Only frames of '<', 11 printable characters and '>' are
// passed to it; every other byte from the host is dropped.
#define FRAME_LEN 13
static uint8_t frame[FRAME_LEN];
static uint frame_len;

// Adds a host byte; returns true when it completes a frame in `frame`.
static bool frame_add(uint8_t byte) {
    if (byte == '<') {
        frame[0] = byte;
        frame_len = 1;
        return false;
    }
    if (frame_len == 0) {
        return false;
    }
    if (frame_len == FRAME_LEN - 1) {
        frame_len = 0;
        frame[FRAME_LEN - 1] = byte;
        return byte == '>';
    }
    if (byte < 0x21 || byte > 0x7e || byte == '>') {
        frame_len = 0;
        return false;
    }
    frame[frame_len++] = byte;
    return false;
}

// Raw mode: every host byte goes to the UART and every received byte to the host, at the rate
// and parity `<!p` set, for probing a bootloader. It ends when the host drops DTR or sets a line
// coding, which every program does when it opens the port.
static bool raw;
static volatile bool raw_stop;

static void raw_end(void) {
    raw = false;
    frame_len = 0;
    uart_set_baudrate(PSU_UART, PSU_BAUD);
    uart_set_format(PSU_UART, 8, 1, UART_PARITY_NONE);
}

// '<!p' + 6-digit baud + parity ('N', 'E', 'O') + 2 characters + '>': starts raw mode. The reply
// is the frame with the baud the UART really runs at.
static bool raw_start(void) {
    uint32_t baud = 0;
    for (int i = 3; i < 9; i++) {
        if (frame[i] < '0' || frame[i] > '9') {
            return false;
        }
        baud = baud * 10 + (frame[i] - '0');
    }
    uart_parity_t parity = frame[9] == 'E' ? UART_PARITY_EVEN : frame[9] == 'O' ? UART_PARITY_ODD : UART_PARITY_NONE;
    if (baud < 300 || baud > 1000000) {
        return false;
    }
    uint32_t real = uart_set_baudrate(PSU_UART, baud);
    uart_set_format(PSU_UART, 8, 1, parity);
    raw_stop = false;
    raw = true;
    for (int i = 8; i >= 3; i--) {
        frame[i] = '0' + real % 10;
        real /= 10;
    }
    return true;
}

// Frames '<!r' + level + 8 characters + '>' are for the bridge and never reach the supply.
// Level '1' energizes the relay, '0' releases it, any other character only reads it. The reply is
// the same frame with the level read back from the pad. Other '<!' frames are dropped.
// kq sends '<!r?00000002>': the lowercase function and address 002 make a supply that gets the
// frame through a plain adapter ignore it.
static void bridge_command(void) {
    if (frame[2] == 'p') {
        if (raw_start() && tud_cdc_connected()) {
            tud_cdc_write(frame, FRAME_LEN);
        }
        return;
    }
    if (frame[2] != 'r') {
        return;
    }
    if (frame[3] == '0' || frame[3] == '1') {
        gpio_put(RELAY_PIN, frame[3] == '1');
        // The pad input passes a two-stage synchronizer before gpio_get sees the new level.
        busy_wait_us_32(1);
    }
    frame[3] = gpio_get(RELAY_PIN) ? '1' : '0';
    if (tud_cdc_connected()) {
        tud_cdc_write(frame, FRAME_LEN);
    }
}

static absolute_time_t boot_at;
static bool boot_requested;

void tud_cdc_line_coding_cb(uint8_t instance, const cdc_line_coding_t *coding) {
    (void)instance;
    raw_stop = true;
    if (coding->bit_rate == BOOT_BAUD) {
        boot_requested = true;
        boot_at = make_timeout_time_ms(BOOT_DELAY_MS);
    }
}

void tud_cdc_line_state_cb(uint8_t instance, bool dtr, bool rts) {
    (void)instance;
    (void)rts;
    if (!dtr) {
        raw_stop = true;
    }
}

static void led_init(uint pin) {
    gpio_init(pin);
    gpio_put(pin, 1);
    gpio_set_dir(pin, GPIO_OUT);
}

int main(void) {
    led_init(LED_GREEN_PIN);
    led_init(LED_RED_PIN);
    led_init(LED_BLUE_PIN);
    gpio_init(RELAY_PIN);
    gpio_set_dir(RELAY_PIN, GPIO_OUT);

    uart_init(PSU_UART, PSU_BAUD);
    uart_set_format(PSU_UART, 8, 1, UART_PARITY_NONE);
    gpio_set_function(PSU_TX_PIN, GPIO_FUNC_UART);
    gpio_set_function(PSU_RX_PIN, GPIO_FUNC_UART);
    // TX sinks the U2 LED current (about 4 mA), more than the default 4 mA drive keeps low.
    gpio_set_drive_strength(PSU_TX_PIN, GPIO_DRIVE_STRENGTH_12MA);
    // The board has an external pull-down on RX (emitter-follower optocoupler output).
    gpio_disable_pulls(PSU_RX_PIN);

    tusb_init();

    absolute_time_t blue_off = nil_time;
    while (true) {
        tud_task();
        gpio_put(LED_GREEN_PIN, !tud_mounted());

        while (tud_cdc_available()) {
            uint8_t byte;
            tud_cdc_read(&byte, 1);
            if (raw) {
                uart_write_blocking(PSU_UART, &byte, 1);
                continue;
            }
            if (!frame_add(byte)) {
                continue;
            }
            if (frame[1] == '!') {
                bridge_command();
            } else {
                // Blocks only while two earlier frames still fill the 32-byte TX FIFO.
                uart_write_blocking(PSU_UART, frame, FRAME_LEN);
            }
        }

        // Bytes are only forwarded while a program has the port open (DTR set), so it never
        // reads frames that arrived before it opened the port.
        bool open = tud_cdc_connected();
        if (raw_stop) {
            raw_stop = false;
            if (raw) {
                raw_end();
            }
        }
        while (uart_is_readable(PSU_UART)) {
            uint32_t dr = uart_get_hw(PSU_UART)->dr;
            if ((dr & UART_ERROR_BITS) && !raw) {
                continue;
            }
            if (open) {
                tud_cdc_write_char((char)(dr & 0xff));
            }
            gpio_put(LED_BLUE_PIN, 0);
            blue_off = make_timeout_time_ms(RX_BLINK_MS);
        }
        if (open) {
            tud_cdc_write_flush();
        }
        if (time_reached(blue_off)) {
            gpio_put(LED_BLUE_PIN, 1);
        }
        if (boot_requested && time_reached(boot_at)) {
            reset_usb_boot(0, 0);
        }
    }
}
