#pragma once

#include <cstddef>
#include <cstdint>

namespace audio {

constexpr size_t kBlock = 160;
constexpr size_t kEnvRing = 1024;
constexpr size_t kEnvWindow = 300;
constexpr size_t kTxQueue = 6 * 240 * 2 / 3;

class EchoDelay {
public:
    void forget() { *this = EchoDelay(); }
    bool measure(const float* mic_env, uint64_t mic_blocks, const float* played_env, uint64_t played_samples);

    bool known() const { return known_; }
    int64_t offset() const { return offset_; }
    int milliseconds() const { return milliseconds_; }

private:
    bool known_ = false;
    int64_t offset_ = 0;
    int milliseconds_ = -1;
};

}  // namespace audio
