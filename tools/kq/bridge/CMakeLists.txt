cmake_minimum_required(VERSION 3.13)

set(PICO_BOARD seeed_xiao_rp2040 CACHE STRING "Board type")

include(pico_sdk_import.cmake)

project(kq_bridge C CXX ASM)

set(CMAKE_C_STANDARD 11)

pico_sdk_init()

add_executable(kq_bridge
    src/main.c
    src/usb_descriptors.c
)

target_include_directories(kq_bridge PRIVATE src)

target_compile_options(kq_bridge PRIVATE -Wall -Wextra -Werror)

target_link_libraries(kq_bridge PRIVATE
    pico_stdlib
    pico_unique_id
    hardware_uart
    tinyusb_device
)

pico_enable_stdio_usb(kq_bridge 0)
pico_enable_stdio_uart(kq_bridge 0)
pico_add_extra_outputs(kq_bridge)
