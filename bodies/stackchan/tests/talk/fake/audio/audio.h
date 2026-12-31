#pragma once

#include <atomic>
#include <cstddef>
#include <cstdint>

#include "freertos/FreeRTOS.h"
#include "freertos/task.h"

#define xTaskCreatePinnedToCoreWithCaps(run, name, stack, self, priority, handle, core, memory) \
    xTaskCreate(run, name, stack, self, 6, handle)

namespace audio {

constexpr int kMicRate = 16000;
constexpr int kSpeakerRate = 24000;

class Audio {
public:
    size_t read_mic(int16_t* samples, size_t most, TickType_t wait);
    void set_microphone(bool wanted);
    void play(const int16_t* samples, size_t count);
    void stop_playback();
    int queued_ms() const;
    bool playing() const { return queued_ms() > 0; }
    void take_levels(float&, float&) {}
    void take_reference(float&, int&, int&) {}
    int echo_delay_ms() const { return -1; }

private:
    std::atomic<bool> open_{false};
    std::atomic<int64_t> plays_until_us_{0};
};

}  // namespace audio
