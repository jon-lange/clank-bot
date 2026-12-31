#include "net/talk.h"

#include <algorithm>

namespace net {

Touched Talk::touch(bool speaker_busy, int64_t landed_us) {
    if (phase_ == Phase::Lost) {
        return Touched::Nothing;
    }
    const bool interrupts = phase_ == Phase::Speaking || (speaker_busy && phase_ != Phase::Idle);
    const bool same = landed_us - last_contact_ < kOneTouchUs && landed_us - stroke_began_ < kLongestStrokeUs;
    last_contact_ = std::max(last_contact_, landed_us);
    if (!same) {
        stroke_began_ = landed_us;
    } else if (!interrupts) {
        return Touched::Same;
    }
    asked_at_ = landed_us;
    if (permission_ == Permission::Given && !interrupts) {
        permission_ = Permission::None;
        microphone_ = false;
        return Touched::Stop;
    }
    if (permission_ != Permission::Given) {
        permission_ = Permission::Asked;
    }
    return interrupts ? Touched::Interrupt : Touched::Start;
}

void Talk::connected() {
    lost();
    phase_ = Phase::Idle;
}

void Talk::lost() { *this = Talk(); }

void Talk::computer_says(Phase phase, bool microphone, int64_t now_us) {
    phase_ = phase;
    const bool too_late = now_us - asked_at_ > kAnswerWithinUs;
    if (permission_ == Permission::Asked && too_late) {
        permission_ = Permission::None;
    } else if (permission_ == Permission::Asked && phase != Phase::Idle) {
        permission_ = Permission::Given;
    } else if (permission_ == Permission::Given && phase == Phase::Idle) {
        permission_ = Permission::None;
    }
    microphone_ = microphone && permission_ == Permission::Given;
}

}  // namespace net
