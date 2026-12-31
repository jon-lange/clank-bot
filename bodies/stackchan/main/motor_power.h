#pragma once

#include <cstdint>

namespace head {

constexpr uint8_t kExpanderAddress = 0x6F;
constexpr uint8_t kVersion = 0x02;
constexpr uint8_t kDirection = 0x03;
constexpr uint8_t kOutput = 0x05;
constexpr uint8_t kPullUp = 0x09;
constexpr uint8_t kPullDown = 0x0B;
constexpr uint8_t kMotorPower = 1 << 0;

template <typename Read, typename Write>
bool cut_motor_power(Read read, Write write) {
    const auto change = [&](uint8_t reg, bool on) {
        uint8_t value = 0;
        return read(reg, value) && write(reg, on ? value | kMotorPower : value & ~kMotorPower);
    };
    return change(kOutput, false) && change(kPullUp, false) && change(kPullDown, true) && change(kDirection, true);
}

}  // namespace head
