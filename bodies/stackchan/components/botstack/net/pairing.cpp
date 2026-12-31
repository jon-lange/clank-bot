#include "net/pairing.h"

#include <algorithm>
#include <cctype>

namespace net {
namespace {

constexpr const char* kFirstLine = "clank-body 1";
constexpr const char* kBegin = "-----BEGIN CERTIFICATE-----\n";
constexpr const char* kEnd = "-----END CERTIFICATE-----\n";

std::string take_line(std::string& text) {
    const size_t end = text.find('\n');
    if (end == std::string::npos) {
        return "";
    }
    const std::string line = text.substr(0, end);
    text.erase(0, end + 1);
    return line;
}

bool is_key(const std::string& key) {
    return key.size() == 64 && std::all_of(key.begin(), key.end(), [](unsigned char c) { return std::isxdigit(c); });
}

bool is_url(const std::string& url) {
    const bool plain = std::all_of(url.begin(), url.end(), [](unsigned char c) { return c > ' ' && c < 0x7f; });
    return plain && url.rfind("wss://", 0) == 0 && url.size() > 6;
}

bool is_one_certificate(const std::string& text) {
    const std::string begin = kBegin, end = kEnd;
    return text.size() > begin.size() + end.size() && text.rfind(begin, 0) == 0 &&
           text.find(begin, 1) == std::string::npos && text.find(end) == text.size() - end.size();
}

}  // namespace

std::optional<Pairing> read_pairing(const std::string& block) {
    std::string text = block.substr(0, block.find('\xff'));
    if (text.size() == block.size() || take_line(text) != kFirstLine) {
        return std::nullopt;
    }
    Pairing pairing;
    pairing.url = take_line(text);
    pairing.key = take_line(text);
    pairing.certificate = text;
    if (!is_url(pairing.url) || !is_key(pairing.key) || !is_one_certificate(pairing.certificate)) {
        return std::nullopt;
    }
    return pairing;
}

}  // namespace net
