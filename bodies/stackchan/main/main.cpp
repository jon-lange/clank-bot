// SPDX-License-Identifier: MIT
//
// Clank's StackChan body: his face, his voice and a microphone that opens only
// after a touch. The thinking happens on the owner's computer (../PROTOCOL.md).
//
// The USB flash puts it in ota_1, next to the StackChan firmware in ota_0
// (same partition table; NVS and assets are only read), and also goes back.
// Wi-Fi uses the networks the StackChan firmware saved. The camera has no code here, and the motors get no power.

#include "audio/audio.h"
#include "bsp/m5stack_core_s3.h"
#include "esp_app_desc.h"
#include "esp_heap_caps.h"
#include "esp_log.h"
#include "esp_ota_ops.h"
#include "esp_partition.h"
#include "esp_system.h"
#include "esp_timer.h"
#include "face/screen.h"
#include "freertos/FreeRTOS.h"
#include "freertos/task.h"
#include "head/touch.h"
#include "m5_codec.h"
#include "motor_power.h"
#include "net/link.h"
#include "net/wifi.h"
#include "nvs_flash.h"

#include <optional>
#include <string>

namespace {

const char* TAG = "clank";

constexpr uint32_t kHoldMs = 1000;  // longer is not a touch, so it opens nothing
constexpr uint32_t kTryAgainMs = 2000;
constexpr uint32_t kHealthMs = 60000;
constexpr uint32_t kSettleMs = 3000;  // the face and the sound have run for a while

// esp_codec_dev volume: 0.5 dB per step, 100 = 0 dB. 70 was too quiet across a room.
constexpr int kVolume = 90;
constexpr const char* kFeatures = R"(["head_touch","mood","caption","sign","sending","screen:rect-320x240"])";

face::Screen screen;
M5Codec codec;
audio::Audio sound(codec);
head::Touch head_touch;
net::Link computer(sound, screen, kFeatures);

int64_t landed_us = 0;  // LVGL's task only

void on_press(lv_event_t*) { landed_us = esp_timer_get_time(); }

/// LVGL tells of a short touch only once the finger is gone.
void on_touch(lv_event_t*) {
    computer.touch(landed_us);
    computer.lifted();
}

/// The face mouths the speaker level, and shows whether the microphone is on.
void follow_sound(void*) {
    while (true) {
        screen.set_speech_level(sound.speaker_level());
        screen.set_microphone(sound.microphone_open());
        vTaskDelay(pdMS_TO_TICKS(40));
    }
}

const char* reset_reason() {
    switch (esp_reset_reason()) {
        case ESP_RST_POWERON: return "power on";
        case ESP_RST_SW: return "restart";
        case ESP_RST_PANIC: return "panic";
        case ESP_RST_INT_WDT: return "interrupt watchdog";
        case ESP_RST_TASK_WDT: return "task watchdog";
        case ESP_RST_WDT: return "watchdog";
        case ESP_RST_BROWNOUT: return "brownout";
        case ESP_RST_DEEPSLEEP: return "deep sleep";
        case ESP_RST_USB: return "usb";
        default: return "other";
    }
}

/// One `health` line a minute, for long serial logs: a slow fall of `min` or `largest` is a leak or fragmentation.
void health(void*) {
    while (true) {
        vTaskDelay(pdMS_TO_TICKS(kHealthMs));
        const uint32_t up = (uint32_t)(esp_timer_get_time() / 1000000);
        ESP_LOGI(TAG,
                 "health: up %lus | internal free %u min %u largest %u | dma largest %u | psram free %u min %u "
                 "largest %u | tasks %u",
                 (unsigned long)up, (unsigned)heap_caps_get_free_size(MALLOC_CAP_INTERNAL),
                 (unsigned)heap_caps_get_minimum_free_size(MALLOC_CAP_INTERNAL),
                 (unsigned)heap_caps_get_largest_free_block(MALLOC_CAP_INTERNAL),
                 (unsigned)heap_caps_get_largest_free_block(MALLOC_CAP_DMA | MALLOC_CAP_INTERNAL),
                 (unsigned)heap_caps_get_free_size(MALLOC_CAP_SPIRAM),
                 (unsigned)heap_caps_get_minimum_free_size(MALLOC_CAP_SPIRAM),
                 (unsigned)heap_caps_get_largest_free_block(MALLOC_CAP_SPIRAM), (unsigned)uxTaskGetNumberOfTasks());
    }
}

/// The pairing that flash.sh wrote at the very end of this firmware's slot.
std::optional<net::Pairing> stored_pairing() {
    const esp_partition_t* slot = esp_ota_get_running_partition();
    std::string block(net::kPairingBytes, '\0');
    if (slot == nullptr || esp_partition_read(slot, slot->size - block.size(), block.data(), block.size()) != ESP_OK) {
        return std::nullopt;
    }
    return net::read_pairing(block);
}

/// Until this, any restart makes the bootloader go back to the StackChan firmware. It writes flash, so only
/// a task with its stack in internal memory may call it.
void keep_this_software() {
    const esp_err_t err = esp_ota_mark_app_valid_cancel_rollback();
    ESP_LOGI(TAG, "this software works and stays: %s", esp_err_to_name(err));
}

/// Wi-Fi in the background, so the face is up at once. It never gives up:
/// after a power cut the router can come back after the robot.
void network(void*) {
    std::optional<net::Pairing> pairing = stored_pairing();
    if (!pairing) {
        ESP_LOGW(TAG, "not paired: run flash.sh pair");
        screen.set_trouble(face::Trouble::NotPaired);
        vTaskDelay(pdMS_TO_TICKS(kSettleMs));
        keep_this_software();
        vTaskDelete(nullptr);
    }
    screen.set_mood("sleepy");
    while (!net::wifi_connect(net::saved_networks(), 60000)) {
        screen.set_trouble(face::Trouble::NoWifi);
        keep_this_software();
        vTaskDelay(pdMS_TO_TICKS(30000));
    }
    screen.set_trouble(face::Trouble::None);
    computer.start(std::move(*pairing));
    while (!computer.tried()) {
        vTaskDelay(pdMS_TO_TICKS(100));
    }
    keep_this_software();
    vTaskDelete(nullptr);
}

/// The StackChan firmware leaves the motors on, also through a restart.
bool cut_motors() {
    i2c_device_config_t config = {};
    config.dev_addr_length = I2C_ADDR_BIT_LEN_7;
    config.device_address = head::kExpanderAddress;
    config.scl_speed_hz = 100000;
    i2c_master_dev_handle_t expander = nullptr;
    if (bsp_i2c_init() != ESP_OK || i2c_master_bus_add_device(bsp_i2c_get_handle(), &config, &expander) != ESP_OK) {
        ESP_LOGE(TAG, "cannot reach the motor switch");
        return false;
    }
    const auto read = [expander](uint8_t reg, uint8_t& value) {
        return i2c_master_transmit_receive(expander, &reg, 1, &value, 1, 100) == ESP_OK;
    };
    const auto write = [expander](uint8_t reg, uint8_t value) {
        const uint8_t buffer[2] = {reg, value};
        return i2c_master_transmit(expander, buffer, sizeof(buffer), 100) == ESP_OK;
    };
    // The chip that holds the switch can be slow to start.
    uint8_t version = 0;
    for (int i = 0; i < 6 && !(read(head::kVersion, version) && version != 0 && version != 0xFF); ++i) {
        vTaskDelay(pdMS_TO_TICKS(200));
    }
    const bool cut = version != 0 && version != 0xFF && head::cut_motor_power(read, write);
    ESP_LOGI(TAG, "motor power: %s", cut ? "off" : "the switch does not answer");
    i2c_master_bus_rm_device(expander);
    return cut;
}

void cut_motors_later(void*) {
    do {
        vTaskDelay(pdMS_TO_TICKS(kTryAgainMs));
    } while (!cut_motors());
    screen.set_motors(false);
    vTaskDelete(nullptr);
}

bool start_screen() {
    if (bsp_display_start() == nullptr) {
        return false;
    }
    bsp_display_backlight_on();
    bsp_display_lock(0);
    lv_obj_t* root = lv_screen_active();
    screen.build(root);
    lv_obj_add_flag(root, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_add_event_cb(root, on_press, LV_EVENT_PRESSED, nullptr);
    lv_obj_add_event_cb(root, on_touch, LV_EVENT_SHORT_CLICKED, nullptr);
    if (lv_indev_t* touch = bsp_display_get_input_dev()) {
        lv_indev_set_long_press_time(touch, kHoldMs);
    }
    bsp_display_unlock();
    return true;
}

}  // namespace

extern "C" void app_main(void) {
    // The StackChan firmware's Wi-Fi and servo zeros live in NVS: never erase it here.
    esp_err_t err = nvs_flash_init();
    if (err != ESP_OK) {
        ESP_LOGE(TAG, "NVS unavailable (%s); continuing without it", esp_err_to_name(err));
    }

    const esp_partition_t* running = esp_ota_get_running_partition();
    ESP_LOGI(TAG, "Clank's body running from %s, reset: %s", running ? running->label : "?", reset_reason());

    const bool cut = cut_motors();
    const bool shows = start_screen();
    // Also without a screen: this closes a microphone that was left open.
    const bool sounds = sound.start(kVolume);
    if (!shows) {
        ESP_LOGE(TAG, "display start failed");
        return;
    }
    xTaskCreate(follow_sound, "follow", 3072, nullptr, 2, nullptr);
    if (!cut) {
        screen.set_motors(true);
        xTaskCreate(cut_motors_later, "motors", 3072, nullptr, 2, nullptr);
    }
    if (!sounds) {
        ESP_LOGE(TAG, "audio start failed");
        screen.set_trouble(face::Trouble::NoSound);
        while (sound.microphone_open() && !sound.close_microphone()) {
            vTaskDelay(pdMS_TO_TICKS(kTryAgainMs));
        }
        return;
    }
    // Touching the top of the head does what touching the screen does.
    if (!head_touch.start([] { computer.touch(esp_timer_get_time()); }, [] { computer.lifted(); })) {
        ESP_LOGE(TAG, "head touch unavailable");
    }
    xTaskCreate(network, "network", 6144, nullptr, 4, nullptr);
    xTaskCreatePinnedToCoreWithCaps(health, "health", 3072, nullptr, 1, nullptr, 0, MALLOC_CAP_SPIRAM);
    ESP_LOGI(TAG, "face running; free internal %u, PSRAM %u",
             (unsigned)heap_caps_get_free_size(MALLOC_CAP_INTERNAL),
             (unsigned)heap_caps_get_free_size(MALLOC_CAP_SPIRAM));
}
