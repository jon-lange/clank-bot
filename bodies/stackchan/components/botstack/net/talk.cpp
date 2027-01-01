#include "net/talk.h"

#include <algorithm>

namespace net {

Touched Talk::touch(bool speaker_busy, int64_t landed_us) {
    if (phase_ == Phase::Lost) {
        return Touched::Nothing;
    }
    const bool interrupts = phase_ == Phase::Speaking || (speaker_busy && phase_ != Phase::Idle && !microphone_);
    const bool same = landed_us - last_contact_ < kOneTouchUs && landed_us - stroke_began_ < kLongestStrokeUs;
    last_contact_ = std::max(last_contact_, landed_us);
    if (!same) {
        stroke_began_ = landed_us;
    } else if (!interrupts) {
        return Touched::Same;
    }
    asked_at_ = landed_us;
    open_for_ = 0;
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

bool Talk::tick(int64_t now_us) {
    if (microphone()) {
        open_for_ += now_us - ticked_at_;
    }
    ticked_at_ = now_us;
    if (permission_ != Permission::Given || (open_for_ < kLongestListeningUs && now_us - asked_at_ < kLongestTalkUs)) {
        return false;
    }
    permission_ = Permission::None;
    const bool was_open = microphone_;
    microphone_ = false;
    return was_open;
}

void Talk::computer_says(Phase phase, bool microphone, int64_t now_us) {
    tick(now_us);
    if (phase == Phase::Speaking && phase_ != Phase::Speaking) {
        open_for_ = 0;
    }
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
