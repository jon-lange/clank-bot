#pragma once

#include <cstddef>
#include <optional>
#include <string>

namespace net {

constexpr size_t kPairingBytes = 4096;
constexpr const char* kComputerName = "clank.local-body";

struct Pairing {
    std::string url;
    std::string key;
    std::string certificate;
};

std::optional<Pairing> read_pairing(const std::string& block);

}  // namespace net
