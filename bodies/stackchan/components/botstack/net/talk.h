#pragma once

#include <cstdint>

namespace net {

enum class Phase : uint8_t { Lost, Idle, Listening, Thinking, Speaking };
enum class Touched : uint8_t { Nothing, Same, Start, Stop, Interrupt };

class Talk {
public:
    static constexpr int64_t kAnswerWithinUs = 10'000'000;
    /// A finger that comes back this soon after it lifted is still the same touch, such as petting his head.
    /// Interrupting him is never held back.
    static constexpr int64_t kOneTouchUs = 400'000;
    /// Tapping on and on counts again after this, so it always ends a talk.
    static constexpr int64_t kLongestStrokeUs = 3'000'000;
    /// How long the microphone may be open without him speaking in between. Clank listens for 20 s at most.
    static constexpr int64_t kLongestListeningUs = 60'000'000;
    /// How long one touch lets the computer open the microphone at all.
    static constexpr int64_t kLongestTalkUs = 3600'000'000;

    /// A finger landed at that moment.
    Touched touch(bool speaker_busy, int64_t landed_us);
    void lifted(int64_t now_us) { last_contact_ = now_us; }
    /// Often, also when nothing happens. True when a limit just closed the open microphone.
    bool tick(int64_t now_us);
    void connected();
    void lost();
    void computer_says(Phase phase, bool microphone, int64_t now_us);
    void set_muted(bool muted) { muted_ = muted; }

    Phase phase() const { return phase_; }
    bool muted() const { return muted_; }
    bool microphone() const { return microphone_ && !muted_; }

private:
    enum class Permission : uint8_t { None, Asked, Given };

    Phase phase_ = Phase::Lost;
    Permission permission_ = Permission::None;
    int64_t asked_at_ = 0;
    int64_t last_contact_ = -kOneTouchUs;
    int64_t stroke_began_ = 0;
    int64_t open_for_ = 0;  // the microphone, since the touch or since he last spoke
    int64_t ticked_at_ = 0;
    bool microphone_ = false;
    bool muted_ = false;
};

}  // namespace net
