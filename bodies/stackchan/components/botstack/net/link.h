// SPDX-License-Identifier: MIT
//
// The always-on link to Clank on the owner's computer (../../../PROTOCOL.md).
//
// The WebSocket stays open while the robot has power. It trusts one
// certificate only, the one from the pairing, under the fixed name
// "clank.local-body". When nothing has come from the computer for a while, or
// Wi-Fi is gone, the link counts as lost: the microphone closes, the speaker
// falls silent, the screen says so, and the robot tries again (after 1, 2, 4,
// then every 8 s) for as long as it takes. It never restarts for that.
//
// The computer drives the robot: `state` sets the face and closes the
// microphone, or opens it when talk.h allows that: only in a talk that a touch
// on this body started. `speech` frames the voice packets (`cancel` stops them
// at once), `mood`, `caption`, `sign` and `sending` change the screen.
// Anything else is ignored.
//
// A touch: idle -> `talk start`; listening or thinking -> `talk stop`;
// speaking -> `interrupt` and the speaker stops at once. When talk.h closes a
// microphone that was open too long, the computer gets `talk stop` too.
#pragma once

#include <atomic>
#include <mutex>
#include <string>

#include "audio/audio.h"
#include "esp_websocket_client.h"
#include "face/screen.h"
#include "freertos/FreeRTOS.h"
#include "freertos/queue.h"
#include "net/pairing.h"
#include "net/talk.h"

namespace net {

class Link {
public:
    /// `features` is the JSON array the hello sends.
    Link(audio::Audio& sound, face::Screen& screen, std::string features)
        : sound_(sound), screen_(screen), features_(std::move(features)) {}
    void start(Pairing pairing);
    /// A finger landed on the screen or the head at that moment; any task. Silences the speaker at once.
    void touch(int64_t landed_us);
    /// It is gone again.
    void lifted();
    /// The first try to reach the computer is over: it answered, or it could not be reached.
    bool tried() const { return tried_.load(); }

private:
    enum class Kind : uint8_t {
        Touch, Lifted, Connected, Disconnected, Hello, State, SpeechStart, SpeechEnd, SpeechCancel, Muted
    };
    struct Event {
        Kind kind;
        Phase phase = Phase::Lost;
        bool on = false;  // State: the computer wants the microphone; Muted: he is; Touch: the speaker was playing
        int64_t at = 0;   // Touch, Lifted: when
    };

    static void on_ws(void* self, esp_event_base_t base, int32_t id, void* data);
    static void control_task(void* self);
    static void mic_task(void* self);
    static void voice_task(void* self);

    void post(const Event& event);
    void handle(const Event& event);
    void handle_touch(bool speaker_busy, int64_t landed_us);
    void on_text(const std::string& text);
    void send_text(const std::string& text);
    void obey_talk();
    void connect();
    void disconnect();
    void stop_voice();
    bool drained() const;
    bool silent_too_long(int64_t now) const;

    audio::Audio& sound_;
    face::Screen& screen_;
    std::string features_;
    Pairing pairing_;
    std::string headers_;
    Talk talk_;  // control task only
    // Atomic so the WebSocket task can check it without the lock: it holds the
    // client's own lock while it delivers events, and the mic task holds ours
    // while it sends.
    std::atomic<esp_websocket_client_handle_t> client_{nullptr};
    std::mutex client_lock_;  // the mic task sends while the control task may close
    std::atomic<QueueHandle_t> events_{nullptr};
    QueueHandle_t voice_ = nullptr;
    std::atomic<bool> mic_on_{false};
    std::atomic<bool> online_{false};      // the computer said hello
    std::atomic<bool> tried_{false};
    std::atomic<face::Trouble> trouble_{face::Trouble::Lost};  // why there is no link
    std::atomic<bool> voice_open_{false};  // between `speech start` and its end or a touch
    std::atomic<bool> decoding_{false};    // the voice task holds a packet
    bool played_pending_ = false;          // `speech end` came; say `played` once drained
    int64_t hello_deadline_ = 0;           // microseconds; 0 = none
    int64_t reconnect_at_ = 0;             // microseconds; 0 = none
    std::atomic<int64_t> heard_us_{0};     // last frame from the computer, pongs included
    int backoff_ms_ = 1000;
    std::string text_buffer_;
    uint8_t frame_opcode_ = 0;
};

}  // namespace net
