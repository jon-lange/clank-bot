#pragma once

#include <cstdint>
#include <string>

namespace face {

enum class Trouble : uint8_t { None, NoWifi, NotPaired, Refused, Busy, Lost };

const char* expression_for(const std::string& mood);
std::string readable(const std::string& utf8);
const char* sign_text(Trouble trouble, bool microphone_open, bool muted);

}  // namespace face
