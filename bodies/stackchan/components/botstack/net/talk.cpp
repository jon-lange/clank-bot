#include "net/talk.h"

namespace net {

Touched Talk::touch(bool speaker_busy, int64_t now_us) {
    if (phase_ == Phase::Lost) {
        return Touched::Nothing;
    }
    const bool interrupts = phase_ == Phase::Speaking || (speaker_busy && phase_ != Phase::Idle);
    if (!interrupts && now_us - touched_at_ < kOneTouchUs) {
        return Touched::Same;
    }
    touched_at_ = now_us;
    if (permission_ == Permission::Given && !interrupts) {
        permission_ = Permission::None;
        microphone_ = false;
        return Touched::Stop;
    }
    if (permission_ != Permission::Given) {
        permission_ = Permission::Asked;
        asked_at_ = now_us;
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
