#include <fcntl.h>
#include <unistd.h>

#include <algorithm>
#include <chrono>
#include <string>

#include "audio/audio.h"
#include "audio/opus.h"
#include "esp_event.h"
#include "esp_log.h"
#include "esp_timer.h"
#include "net/link.h"
#include "net/wifi.h"

namespace {

constexpr int kPacketMs = 60;
std::string question;

void tell(const std::string& news) {
    const std::string line = news + "\n";
    if (write(STDOUT_FILENO, line.data(), line.size()) < 0) {
        _exit(1);
    }
}

std::string take(size_t count) {
    std::string bytes(count, '\0');
    for (size_t got = 0; got < count;) {
        const ssize_t more = read(STDIN_FILENO, bytes.data() + got, count - got);
        if (more == 0) {
            _exit(0);
        }
        if (more < 0) {
            vTaskDelay(pdMS_TO_TICKS(5));
        } else {
            got += more;
        }
    }
    return bytes;
}

int packet_us(const uint8_t* packet, size_t size) {
    constexpr int kSilk[] = {10000, 20000, 40000, 60000};
    const int kind = packet[0] >> 3, how_many = packet[0] & 3;
    const int one = kind < 12 ? kSilk[kind % 4] : kind < 16 ? 10000 << kind % 2 : 2500 << kind % 4;
    return one * (how_many == 0 ? 1 : how_many < 3 ? 2 : size > 1 ? packet[1] & 0x3F : 0);
}

}  // namespace

extern "C" int64_t esp_timer_get_time() {
    const auto now = std::chrono::steady_clock::now().time_since_epoch();
    return std::chrono::duration_cast<std::chrono::microseconds>(now).count();
}

namespace audio {

size_t Audio::read_mic(int16_t* samples, size_t most, TickType_t wait) {
    if (!open_.load() || wait == 0) {
        return 0;
    }
    vTaskDelay(pdMS_TO_TICKS(most * 1000 / kMicRate));
    std::fill(samples, samples + most, 0);
    return most;
}

void Audio::set_microphone(bool wanted) {
    if (open_.exchange(wanted) != wanted) {
        tell(wanted ? "microphone on" : "microphone off");
    }
}

void Audio::play(const int16_t*, size_t count) {
    const int64_t now = esp_timer_get_time();
    plays_until_us_.store(std::max(now, plays_until_us_.load()) + (int64_t)count * 1000000 / kSpeakerRate);
    tell("sound " + std::to_string(count));
}

void Audio::stop_playback() {
    if (queued_ms() > 0) {
        tell("silent");
    }
    plays_until_us_.store(0);
}

int Audio::queued_ms() const { return (int)(std::max<int64_t>(0, plays_until_us_.load() - esp_timer_get_time()) / 1000); }

bool OpusEncoder::open(int sample_rate, int) {
    frame_samples_ = sample_rate * kPacketMs / 1000;
    return true;
}

bool OpusEncoder::encode(const int16_t*, std::vector<uint8_t>& packet) {
    packet.assign(question.begin(), question.end());
    return true;
}

bool OpusDecoder::open(int) { return true; }

bool OpusDecoder::decode(const uint8_t* packet, size_t size, std::vector<int16_t>& pcm) {
    pcm.assign((size_t)packet_us(packet, size) * kSpeakerRate / 1000000, 0);
    return true;
}

}  // namespace audio

namespace face {

void Screen::set_state(bloub::State state) {
    constexpr const char* kNames[] = {"idle", "listening", "thinking", "speaking"};
    tell(std::string("face ") + kNames[(int)state]);
}

void Screen::set_mood(const std::string& mood) {
    tell((expression_for(mood) != nullptr ? "mood " : "unknown mood ") + mood);
}

void Screen::set_caption(const std::string& text) { tell("caption " + readable(text)); }

void Screen::set_sending(const std::string& text) { tell("sending " + text); }

void Screen::set_trouble(Trouble trouble) { tell("trouble " + sign_text({.trouble = trouble})); }

void Screen::set_muted(bool muted) { tell(muted ? "muted" : "not muted"); }

}  // namespace face

namespace net {

bool wifi_connected() { return true; }
std::string mac_address() { return "02:00:00:00:00:01"; }

}  // namespace net

extern "C" void app_main() {
    esp_log_level_set("*", ESP_LOG_NONE);
    ESP_ERROR_CHECK(esp_event_loop_create_default());
    fcntl(STDIN_FILENO, F_SETFL, fcntl(STDIN_FILENO, F_GETFL) | O_NONBLOCK);
    const auto pairing = net::read_pairing(take(net::kPairingBytes));
    question = take((unsigned char)take(1)[0]);
    if (!pairing) {
        tell("no pairing");
        _exit(1);
    }
    static audio::Audio sound;
    static face::Screen screen;
    static net::Link computer(sound, screen, "[]");
    computer.start(*pairing);
    xTaskCreate(
        [](void*) {
            while (!computer.tried()) {
                vTaskDelay(pdMS_TO_TICKS(10));
            }
            tell("first try over");
            vTaskDelete(nullptr);
        },
        "tried", 8192, nullptr, 1, nullptr);
    while (true) {
        take(1);
        computer.touch(esp_timer_get_time());
        computer.lifted();
    }
}
