#pragma once

#include <cstdint>
#include <string>

namespace face {

enum class Trouble : uint8_t { None, NoWifi, NotPaired, Refused, Busy, Lost, NoSound };

struct Signs {
    bool microphone = false;
    bool motors = false;
    Trouble trouble = Trouble::None;
    bool muted = false;
    std::string sending = {};
};

const char* expression_for(const std::string& mood);
std::string readable(const std::string& utf8);
std::string sign_text(const Signs& signs);

}  // namespace face
