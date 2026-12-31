#pragma once

#include "esp_err.h"

struct wifi_ap_record_t {
    int rssi;
};
inline esp_err_t esp_wifi_sta_get_ap_info(wifi_ap_record_t*) { return ESP_FAIL; }

#define xTaskCreatePinnedToCoreWithCaps(run, name, stack, self, priority, handle, core, memory) \
    xTaskCreate(run, name, stack, self, 6, handle)
