// SPDX-License-Identifier: MIT
#include "net/link.h"

#include <algorithm>
#include <cmath>
#include <cstring>
#include <vector>

#include "audio/opus.h"
#include "cJSON.h"
#include "esp_app_desc.h"
#include "esp_heap_caps.h"
#include "esp_log.h"
#include "esp_system.h"
#include "esp_timer.h"
#include "esp_wifi.h"
#include "net/wifi.h"

namespace net {
namespace {

const char* TAG = "link";
constexpr int64_t kHelloTimeoutUs = 6'000'000;
constexpr int kBackoffMinMs = 1000;
constexpr int kBackoffMaxMs = 8000;
// A WebSocket ping every 2 s, so even an idle link hears the computer (its
// pong) that often. Nothing for 7 s: the link is lost.
constexpr int kPingSec = 2;
constexpr int kPongTimeoutSec = 7;
constexpr int64_t kSilentUs = 7'000'000;
constexpr int kVoiceQueue = 48;  // packets of 60 ms: more than the computer sends ahead
constexpr uint32_t kControlStack = 12288;
constexpr uint32_t kMicStack = 40960;  // measured: 25.7 kB (Opus encode + TLS write)
constexpr uint32_t kVoiceStack = 32768;
constexpr int64_t kStatusUs = 60'000'000;

void log_stack_use(const char* name, uint32_t size, int& reported, int packets) {
    if (reported < 0 && packets >= 20) {
        reported = (int)(size - uxTaskGetStackHighWaterMark(nullptr));
        ESP_LOGI(TAG, "%s stack: %d of %u bytes used", name, reported, (unsigned)size);
    }
}

struct Packet {
    uint16_t size;
    uint8_t data[];
};

int64_t now_us() { return esp_timer_get_time(); }

const char* reset_reason_name(esp_reset_reason_t reason) {
    switch (reason) {
        case ESP_RST_POWERON: return "poweron";
        case ESP_RST_EXT: return "external";
        case ESP_RST_SW: return "software";
        case ESP_RST_PANIC: return "panic";
        case ESP_RST_INT_WDT: return "int_wdt";
        case ESP_RST_TASK_WDT: return "task_wdt";
        case ESP_RST_WDT: return "wdt";
        case ESP_RST_DEEPSLEEP: return "deepsleep";
        case ESP_RST_BROWNOUT: return "brownout";
        case ESP_RST_SDIO: return "sdio";
        default: return "unknown";
    }
}

/// This firmware's build: the first 8 bytes of its ELF SHA-256 in hex.
std::string own_build() {
    char hex[17];
    for (int i = 0; i < 8; ++i) {
        std::snprintf(hex + 2 * i, 3, "%02x", esp_app_get_description()->app_elf_sha256[i]);
    }
    return hex;
}

std::string string_of(const cJSON* message, const char* key) {
    const cJSON* item = cJSON_GetObjectItem(message, key);
    return cJSON_IsString(item) ? item->valuestring : "";
}

}  // namespace

void Link::start(Pairing pairing) {
    pairing_ = std::move(pairing);
    // Never log headers_: it carries the key.
    headers_ = "Device-Id: " + mac_address() + "\r\nAuthorization: Bearer " + pairing_.key + "\r\n";
    // transport_ws prints the whole upgrade request, key included, when its
    // write fails (an error-level log): silence it.
    esp_log_level_set("transport_ws", ESP_LOG_NONE);
    voice_ = xQueueCreate(kVoiceQueue, sizeof(Packet*));
    events_.store(xQueueCreate(32, sizeof(Event)));
    // Stacks in PSRAM: the WebSocket client needs the internal RAM for its task.
    // Sending goes through TLS in the caller's task, and the Opus encoder keeps
    // large arrays on the stack: the microphone task overflowed 8 kB and 24 kB.
    // The stack sizes are measured and logged after the first packets.
    xTaskCreatePinnedToCoreWithCaps(control_task, "link", kControlStack, this, 5, nullptr, 0, MALLOC_CAP_SPIRAM);
    // Core 1 runs the audio front end; encoding there too starved it.
    xTaskCreatePinnedToCoreWithCaps(mic_task, "mic_send", kMicStack, this, 6, nullptr, 0, MALLOC_CAP_SPIRAM);
    xTaskCreatePinnedToCoreWithCaps(voice_task, "voice", kVoiceStack, this, 7, nullptr, 0, MALLOC_CAP_SPIRAM);
}

void Link::touch() {
    // The control task can lag by most of a second while the robot speaks
    // (core 0 is nearly full): silence the speaker here, in the caller's task.
    const bool speaking = online_.load() && (voice_open_.load() || sound_.playing());
    if (speaking) {
        stop_voice();
    }
    post({Kind::Touch, Phase::Lost, speaking});
}

void Link::post(const Event& event) {
    // A touch can come before Wi-Fi is up and the link has started.
    QueueHandle_t events = events_.load();
    if (events != nullptr && xQueueSend(events, &event, 0) != pdTRUE) {
        // The lost event may have been the one that closes the microphone.
        ESP_LOGE(TAG, "too many events at once");
        mic_on_.store(false);
        sound_.set_microphone(false);
    }
}

bool Link::silent_too_long(int64_t now) const {
    return online_.load() && (!wifi_connected() || now - heard_us_.load() > kSilentUs);
}

void Link::control_task(void* arg) {
    auto* self = static_cast<Link*>(arg);
    self->connect();
    Event event;
    while (true) {
        // Poll faster while waiting for the speaker to drain.
        TickType_t wait = pdMS_TO_TICKS(self->played_pending_ ? 20 : 200);
        if (xQueueReceive(self->events_.load(), &event, wait) == pdTRUE) {
            self->handle(event);
        }
        const int64_t now = now_us();
        if (self->played_pending_ && self->drained()) {
            self->played_pending_ = false;
            self->send_text(R"({"type":"played"})");
        }
        if (self->hello_deadline_ != 0 && now > self->hello_deadline_) {
            ESP_LOGW(TAG, "no hello from the computer");
            self->disconnect();
        }
        if (self->silent_too_long(now)) {
            ESP_LOGW(TAG, "nothing heard from the computer");
            self->disconnect();
        }
        if (self->status_at_ != 0 && now > self->status_at_) {
            self->status_at_ = now + kStatusUs;
            self->send_status();
        }
        if (self->reconnect_at_ != 0 && now > self->reconnect_at_) {
            self->connect();
        }
    }
}

void Link::handle(const Event& event) {
    switch (event.kind) {
        case Kind::Touch:
            handle_touch(event.on);
            break;
        case Kind::Connected:
            ESP_LOGI(TAG, "connected; hello");
            send_text(R"({"type":"hello","protocol":"botstack/v1","firmware":")" +
                      std::string(esp_app_get_description()->project_name) + R"(","build":")" + own_build() +
                      R"(","mic":{"codec":"opus","rate":16000,"frame_ms":60},)"
                      R"("speaker":{"codec":"opus","rate":24000,"frame_ms":60},"features":)" + features_ + "}");
            break;
        case Kind::Hello:
            ESP_LOGI(TAG, "computer ready");
            hello_deadline_ = 0;
            backoff_ms_ = kBackoffMinMs;
            if (!online_.exchange(true)) {
                talk_.connected();
                screen_.set_trouble(face::Trouble::None);
                obey_talk();
            }
            send_status();
            status_at_ = now_us() + kStatusUs;
            break;
        case Kind::State:
            if (online_.load()) {
                talk_.computer_says(event.phase, event.on, now_us());
                obey_talk();
            }
            break;
        case Kind::Muted:
            talk_.set_muted(event.on);
            obey_talk();
            break;
        case Kind::SpeechStart:
            // A new speech before `played` replaces the one that ended.
            played_pending_ = false;
            break;
        case Kind::SpeechEnd:
            played_pending_ = true;
            break;
        case Kind::SpeechCancel:
            // The user talked over the robot. Silence now, then `played`.
            stop_voice();
            played_pending_ = true;
            break;
        case Kind::Disconnected:
            if (reconnect_at_ == 0) {
                ESP_LOGW(TAG, "link lost");
                disconnect();
            }
            break;
    }
}

void Link::handle_touch(bool speaker_busy) {
    const Touched touched = talk_.touch(speaker_busy, now_us());
    obey_talk();
    switch (touched) {
        case Touched::Nothing:
            screen_.play(bloub::Animation::Alert);
            break;
        case Touched::Start:
            send_text(R"({"type":"talk","action":"start"})");
            break;
        case Touched::Stop:
            stop_voice();
            send_text(R"({"type":"talk","action":"stop"})");
            break;
        case Touched::Interrupt:
            stop_voice();
            send_text(R"({"type":"interrupt"})");
            break;
    }
}

/// The robot's health for the computer.
void Link::send_status() {
    wifi_ap_record_t ap = {};
    const int rssi = esp_wifi_sta_get_ap_info(&ap) == ESP_OK ? ap.rssi : 0;
    cJSON* message = cJSON_CreateObject();
    cJSON_AddStringToObject(message, "type", "status");
    cJSON_AddNumberToObject(message, "rssi", rssi);
    cJSON_AddNumberToObject(message, "heap_internal", (double)heap_caps_get_free_size(MALLOC_CAP_INTERNAL));
    cJSON_AddNumberToObject(message, "heap_psram", (double)heap_caps_get_free_size(MALLOC_CAP_SPIRAM));
    cJSON_AddNumberToObject(message, "uptime_s", (double)(now_us() / 1000000));
    cJSON_AddStringToObject(message, "reset_reason", reset_reason_name(esp_reset_reason()));
    cJSON_AddStringToObject(message, "head", "none");
    cJSON_AddStringToObject(message, "camera", "none");
    char* text = cJSON_PrintUnformatted(message);
    send_text(text);
    cJSON_free(text);
    cJSON_Delete(message);
}

/// Makes the microphone and the face follow talk_.
void Link::obey_talk() {
    mic_on_.store(talk_.microphone());
    sound_.set_microphone(talk_.microphone());
    screen_.set_muted(talk_.muted());
    switch (talk_.phase()) {
        case Phase::Lost:
        case Phase::Idle:
            screen_.set_state(bloub::State::Idle);
            break;
        case Phase::Listening:
            screen_.set_state(talk_.microphone() ? bloub::State::Listening : bloub::State::Idle);
            break;
        case Phase::Thinking:
            screen_.set_state(bloub::State::Thinking);
            break;
        case Phase::Speaking:
            screen_.set_state(bloub::State::Speaking);
            break;
    }
}

void Link::connect() {
    reconnect_at_ = 0;
    if (!wifi_connected()) {
        // Wi-Fi reconnects on its own; try again later.
        screen_.set_trouble(face::Trouble::NoWifi);
        reconnect_at_ = now_us() + (int64_t)backoff_ms_ * 1000;
        return;
    }
    esp_websocket_client_config_t config = {};
    config.uri = pairing_.url.c_str();
    config.headers = headers_.c_str();
    config.buffer_size = 4096;
    config.cert_pem = pairing_.certificate.c_str();
    config.cert_common_name = kComputerName;
    config.disable_auto_reconnect = true;  // our own backoff
    config.task_stack = 8192;
    config.task_prio = 6;
    config.network_timeout_ms = 10000;
    config.ping_interval_sec = kPingSec;
    config.pingpong_timeout_sec = kPongTimeoutSec;
    esp_websocket_client_handle_t client = esp_websocket_client_init(&config);
    if (client == nullptr) {
        reconnect_at_ = now_us() + (int64_t)backoff_ms_ * 1000;
        return;
    }
    esp_websocket_register_events(client, WEBSOCKET_EVENT_ANY, on_ws, this);
    {
        std::lock_guard<std::mutex> lock(client_lock_);
        client_ = client;
    }
    text_buffer_.clear();
    frame_opcode_ = 0;
    trouble_.store(face::Trouble::Lost);
    hello_deadline_ = now_us() + kHelloTimeoutUs;
    if (esp_websocket_client_start(client) != ESP_OK) {
        disconnect();
    }
}

/// Close the socket and schedule the next attempt.
void Link::disconnect() {
    online_.store(false);
    talk_.lost();
    obey_talk();
    stop_voice();
    screen_.set_caption("");
    played_pending_ = false;
    hello_deadline_ = 0;
    status_at_ = 0;
    esp_websocket_client_handle_t client = nullptr;
    {
        std::lock_guard<std::mutex> lock(client_lock_);
        client = client_;
        client_ = nullptr;
    }
    if (client != nullptr) {
        esp_websocket_client_close(client, pdMS_TO_TICKS(1000));
        esp_websocket_client_destroy(client);
    }
    xQueueReset(events_.load());  // what the old connection still had to say
    // Here: the refusal of the upgrade has been reported by now.
    screen_.set_trouble(trouble_.load());
    ESP_LOGI(TAG, "reconnecting in %d ms", backoff_ms_);
    reconnect_at_ = now_us() + (int64_t)backoff_ms_ * 1000;
    backoff_ms_ = std::min(backoff_ms_ * 2, kBackoffMaxMs);
}

void Link::stop_voice() {
    voice_open_.store(false);
    Packet* packet;
    while (xQueueReceive(voice_, &packet, 0) == pdTRUE) {
        free(packet);
    }
    sound_.stop_playback();
}

bool Link::drained() const {
    return uxQueueMessagesWaiting(voice_) == 0 && !decoding_.load() && sound_.queued_ms() == 0;
}

void Link::send_text(const std::string& text) {
    std::lock_guard<std::mutex> lock(client_lock_);
    if (client_ != nullptr && esp_websocket_client_is_connected(client_)) {
        esp_websocket_client_send_text(client_, text.c_str(), text.size(), pdMS_TO_TICKS(1000));
    }
}

void Link::on_ws(void* arg, esp_event_base_t, int32_t id, void* event_data) {
    auto* self = static_cast<Link*>(arg);
    auto* data = static_cast<esp_websocket_event_data_t*>(event_data);
    if (data->client != self->client_.load()) {
        return;  // a client already closed
    }
    switch (id) {
        case WEBSOCKET_EVENT_CONNECTED:
            self->post({Kind::Connected});
            break;
        case WEBSOCKET_EVENT_DISCONNECTED:
        case WEBSOCKET_EVENT_CLOSED:
            self->post({Kind::Disconnected});
            break;
        case WEBSOCKET_EVENT_DATA: {
            self->heard_us_.store(now_us());  // any frame, pongs included
            // A frame may arrive in pieces; continuation frames keep the first opcode.
            if (data->op_code == 0x1 || data->op_code == 0x2) {
                self->frame_opcode_ = data->op_code;
            } else if (data->op_code != 0x0) {
                break;  // ping, pong, close
            }
            if (self->frame_opcode_ == 0x2) {
                // Voice: one Opus packet per message, small enough to come whole.
                if (data->payload_offset != 0 || data->data_len != data->payload_len || data->data_len <= 0) {
                    break;
                }
                if (!self->voice_open_.load()) {
                    break;  // after a touch, the rest of the speech is dropped
                }
                auto* packet = static_cast<Packet*>(malloc(sizeof(Packet) + data->data_len));
                if (packet == nullptr) {
                    break;
                }
                packet->size = data->data_len;
                std::memcpy(packet->data, data->data_ptr, data->data_len);
                if (xQueueSend(self->voice_, &packet, 0) != pdTRUE) {
                    free(packet);
                }
            } else if (self->frame_opcode_ == 0x1) {
                if (data->payload_offset == 0) {
                    self->text_buffer_.clear();
                }
                self->text_buffer_.append(data->data_ptr, data->data_len);
                if (data->payload_offset + data->data_len >= data->payload_len) {
                    self->on_text(self->text_buffer_);
                }
            }
            break;
        }
        case WEBSOCKET_EVENT_ERROR: {
            // The HTTP status of the upgrade: a refused key, or another body is in.
            const int status = data->error_handle.esp_ws_handshake_status_code;
            if (status == 401 || status == 403) {
                self->trouble_.store(face::Trouble::Refused);
            } else if (status == 409) {
                self->trouble_.store(face::Trouble::Busy);
            }
            break;
        }
        default:
            break;
    }
}

/// Runs in the WebSocket task. The screen is thread-safe; everything that sends
/// or changes the talk goes through the control task.
void Link::on_text(const std::string& text) {
    cJSON* message = cJSON_Parse(text.c_str());
    if (message == nullptr) {
        return;
    }
    const std::string kind = string_of(message, "type");
    const std::string value = string_of(message, "value");
    if (kind == "hello" && string_of(message, "protocol") == "botstack/v1") {
        // Here, not in the control task: a `mood` right after the hello must
        // not be overwritten.
        screen_.set_mood("neutral");
        post({Kind::Hello});
    } else if (kind == "state") {
        static const std::pair<const char*, Phase> phases[] = {
            {"idle", Phase::Idle}, {"listening", Phase::Listening}, {"thinking", Phase::Thinking}, {"speaking", Phase::Speaking}};
        for (const auto& [name, phase] : phases) {
            if (value == name) {
                post({Kind::State, phase, (bool)cJSON_IsTrue(cJSON_GetObjectItem(message, "mic"))});
            }
        }
    } else if (kind == "speech") {
        const std::string action = string_of(message, "action");
        if (action == "start") {
            // Set here, in the task that also receives the packets that follow.
            voice_open_.store(true);
            post({Kind::SpeechStart});
        } else if (action == "end") {
            post({Kind::SpeechEnd});
        } else if (action == "cancel") {
            voice_open_.store(false);  // drop packets already on their way
            post({Kind::SpeechCancel});
        }
    } else if (kind == "mood") {
        screen_.set_mood(value);
    } else if (kind == "caption") {
        screen_.set_caption(string_of(message, "text"));
    } else if (kind == "sign") {
        post({Kind::Muted, Phase::Lost, value == "muted"});
    } else if (kind == "animation") {
        const bloub::Animation animation = bloub::find_animation(value.c_str());
        if (animation != bloub::Animation::None) {
            screen_.play(animation);
        }
    }
    cJSON_Delete(message);
}

void Link::mic_task(void* arg) {
    auto* self = static_cast<Link*>(arg);
    audio::OpusEncoder encoder;
    if (!encoder.open(audio::kMicRate, 24000)) {
        // A PSRAM-stack task cannot delete itself; stay parked.
        vTaskSuspend(nullptr);
    }
    std::vector<int16_t> frame(encoder.frame_samples());
    std::vector<uint8_t> packet;
    size_t filled = 0;
    int used = -1, sent = 0;
    float mic_sq = 0;
    size_t mic_n = 0;
    while (true) {
        if (!self->mic_on_.load()) {
            // Nothing heard before the microphone closed may go out later.
            while (self->sound_.read_mic(frame.data(), frame.size(), 0) > 0) {
            }
            filled = 0;
            vTaskDelay(pdMS_TO_TICKS(20));
            continue;
        }
        filled += self->sound_.read_mic(frame.data() + filled, frame.size() - filled, pdMS_TO_TICKS(100));
        if (filled < frame.size()) {
            continue;
        }
        filled = 0;
        // Levels every ~2 s: what goes out, the raw microphone, the speaker
        // reference, and the echo canceller's output. While the robot speaks,
        // microphone minus AFE out is the echo removed.
        for (int16_t sample : frame) {
            mic_sq += (float)sample * sample;
        }
        mic_n += frame.size();
        if (mic_n >= audio::kMicRate * 2) {
            float rms = std::sqrt(mic_sq / mic_n) / 32768.0f;
            float raw = 0, clean = 0, ref = 0;
            int peak = 0, clipped = 0;
            self->sound_.take_levels(raw, clean);
            self->sound_.take_reference(ref, peak, clipped);
            auto db = [](float x) { return 20 * std::log10(std::max(x, 1e-6f)); };
            ESP_LOGI(TAG, "uplink%s: sent %.1f | mic %.1f, loopback %.1f (peak %d, clipped %d), AFE out %.1f dBFS, echo %d ms",
                     self->sound_.playing() ? " (playing)" : "", db(rms), db(raw), db(ref), peak, clipped, db(clean),
                     self->sound_.echo_delay_ms());
            mic_sq = 0;
            mic_n = 0;
        }
        if (!encoder.encode(frame.data(), packet)) {
            continue;
        }
        {
            std::lock_guard<std::mutex> lock(self->client_lock_);
            if (self->mic_on_.load() && self->client_ != nullptr && esp_websocket_client_is_connected(self->client_)) {
                esp_websocket_client_send_bin(self->client_, (const char*)packet.data(), packet.size(), pdMS_TO_TICKS(500));
            }
        }
        log_stack_use("mic_send", kMicStack, used, ++sent);
    }
}

void Link::voice_task(void* arg) {
    auto* self = static_cast<Link*>(arg);
    audio::OpusDecoder decoder;
    if (!decoder.open(audio::kSpeakerRate)) {
        // A PSRAM-stack task cannot delete itself; stay parked.
        vTaskSuspend(nullptr);
    }
    std::vector<int16_t> pcm;
    Packet* packet;
    int used = -1, decoded = 0;
    while (true) {
        // Peek, mark, then take: drained() never sees the packet in neither place.
        if (xQueuePeek(self->voice_, &packet, portMAX_DELAY) != pdTRUE) {
            continue;
        }
        self->decoding_.store(true);
        // A barge-in (stop_voice) may have taken and freed the peeked packet
        // meanwhile: only a packet received here is ours.
        if (xQueueReceive(self->voice_, &packet, 0) != pdTRUE) {
            self->decoding_.store(false);
            continue;
        }
        pcm.clear();
        if (self->voice_open_.load() && decoder.decode(packet->data, packet->size, pcm)) {
            self->sound_.play(pcm.data(), pcm.size());
            log_stack_use("voice", kVoiceStack, used, ++decoded);
        }
        free(packet);
        self->decoding_.store(false);
    }
}

}  // namespace net
