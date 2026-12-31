// SPDX-License-Identifier: MIT
// Taken out of audio.cpp of my-botstack, Copyright (c) 2026 Frédéric Alix, and changed; see LICENSE.
#include "audio/echo_delay.h"

#include <algorithm>
#include <cmath>

namespace audio {

// Normalised cross-correlation of the microphone and played envelopes over the
// last 3 s, for delays around the I2S queue. The offset (reference index =
// microphone index + offset) is one block early so the reference leads the echo.
bool EchoDelay::measure(const float* mic_env, uint64_t mic_blocks, const float* played_env, uint64_t played_samples) {
    const uint64_t played_blocks = played_samples / kBlock;
    // Played samples are written about kTxQueue ahead of the speaker.
    const int64_t ahead = (int64_t)played_samples - (int64_t)(mic_blocks * kBlock) - (int64_t)kTxQueue;
    const int64_t guess = ahead / (int64_t)kBlock;
    const uint64_t window = std::min<uint64_t>(mic_blocks, kEnvWindow);
    float best = 0;
    int64_t best_k = 0;
    for (int64_t k = guess - 15; k <= guess + 10; k++) {
        double sx = 0, sy = 0, sxx = 0, syy = 0, sxy = 0;
        int n = 0;
        for (uint64_t b = mic_blocks - window; b < mic_blocks; b++) {
            const int64_t pb = (int64_t)b + k;
            if (pb < 0 || (uint64_t)pb >= played_blocks || played_blocks - pb >= kEnvRing) {
                continue;
            }
            const double x = mic_env[b % kEnvRing], y = played_env[pb % kEnvRing];
            sx += x, sy += y, sxx += x * x, syy += y * y, sxy += x * y;
            n++;
        }
        if (n < (int)kEnvWindow / 2) {
            continue;
        }
        const double cov = sxy - sx * sy / n, vx = sxx - sx * sx / n, vy = syy - sy * sy / n;
        const float r = vx > 0 && vy > 0 ? (float)(cov / std::sqrt(vx * vy)) : 0;
        if (r > best) {
            best = r;
            best_k = k;
        }
    }
    // A first match calibrates; later ones must be clear to move it (the end of
    // a reply, mostly silence, correlates poorly).
    if (best < (known_ ? 0.75f : 0.5f)) {
        return false;
    }
    known_ = true;
    offset_ = (best_k + 1) * (int64_t)kBlock;
    // The delay between writing a sample and hearing it back.
    milliseconds_ = (int)((ahead - best_k * (int64_t)kBlock + (int64_t)kTxQueue) * 1000 / 16000);
    return true;
}

}  // namespace audio
