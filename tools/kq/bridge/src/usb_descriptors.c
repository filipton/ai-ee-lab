#include <string.h>

#include "pico/unique_id.h"
#include "tusb.h"

// Private IDs: VID aee1 is not in the USB ID database (usb.ids), so lsusb shows this device's own
// strings. For this lab only, not for a product. kq looks for this ID.
#define USB_VID 0xAEE1
#define USB_PID 0x0001

static const tusb_desc_device_t device_descriptor = {
    .bLength = sizeof(tusb_desc_device_t),
    .bDescriptorType = TUSB_DESC_DEVICE,
    .bcdUSB = 0x0200,
    .bDeviceClass = TUSB_CLASS_MISC,
    .bDeviceSubClass = MISC_SUBCLASS_COMMON,
    .bDeviceProtocol = MISC_PROTOCOL_IAD,
    .bMaxPacketSize0 = CFG_TUD_ENDPOINT0_SIZE,
    .idVendor = USB_VID,
    .idProduct = USB_PID,
    .bcdDevice = 0x0100,
    .iManufacturer = 1,
    .iProduct = 2,
    .iSerialNumber = 3,
    .bNumConfigurations = 1,
};

const uint8_t *tud_descriptor_device_cb(void) {
    return (const uint8_t *)&device_descriptor;
}

enum { ITF_NUM_CDC = 0, ITF_NUM_CDC_DATA, ITF_NUM_TOTAL };

#define CONFIG_TOTAL_LEN (TUD_CONFIG_DESC_LEN + TUD_CDC_DESC_LEN)

static const uint8_t configuration_descriptor[] = {
    TUD_CONFIG_DESCRIPTOR(1, ITF_NUM_TOTAL, 0, CONFIG_TOTAL_LEN, 0, 100),
    TUD_CDC_DESCRIPTOR(ITF_NUM_CDC, 4, 0x81, 8, 0x02, 0x82, 64),
};

const uint8_t *tud_descriptor_configuration_cb(uint8_t index) {
    (void)index;
    return configuration_descriptor;
}

enum { STR_LANGID, STR_MANUFACTURER, STR_PRODUCT, STR_SERIAL, STR_INTERFACE, STR_COUNT };

static const char *const strings[STR_COUNT] = {
    [STR_MANUFACTURER] = "ai-ee-lab",
    [STR_PRODUCT] = "KQ UART Bridge",
    [STR_INTERFACE] = "KQ UART",
};

static uint16_t descriptor_buffer[33];

const uint16_t *tud_descriptor_string_cb(uint8_t index, uint16_t langid) {
    (void)langid;
    char serial[2 * PICO_UNIQUE_BOARD_ID_SIZE_BYTES + 1];
    const char *text;
    size_t length;

    if (index == STR_LANGID) {
        descriptor_buffer[1] = 0x0409;
        length = 1;
    } else if (index < STR_COUNT) {
        if (index == STR_SERIAL) {
            pico_get_unique_board_id_string(serial, sizeof(serial));
            text = serial;
        } else {
            text = strings[index];
        }
        length = strlen(text);
        if (length > 32) {
            length = 32;
        }
        for (size_t i = 0; i < length; ++i) {
            descriptor_buffer[i + 1] = (uint8_t)text[i];
        }
    } else {
        return NULL;
    }

    descriptor_buffer[0] = (uint16_t)((TUSB_DESC_STRING << 8) | (2 * length + 2));
    return descriptor_buffer;
}
