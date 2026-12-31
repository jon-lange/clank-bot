#pragma once

#include <cstdint>

namespace net {

enum class Phase : uint8_t { Lost, Idle, Listening, Thinking, Speaking };
enum class Touched : uint8_t { Nothing, Start, Stop, Interrupt };

class Talk {
public:
    static constexpr int64_t kAnswerWithinUs = 10'000'000;

    Touched touch(bool speaker_busy, int64_t now_us);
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
    bool microphone_ = false;
    bool muted_ = false;
};

}  // namespace net
