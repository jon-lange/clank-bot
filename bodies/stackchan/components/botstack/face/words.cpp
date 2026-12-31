#include "face/words.h"

#include <utility>

namespace face {
namespace {

constexpr size_t kMostLetters = 200;
constexpr std::pair<const char*, const char*> kMoods[] = {
    {"neutral", "neutre"},   {"happy", "heureux"},     {"curious", "curieux"}, {"surprised", "surpris"},
    {"sleepy", "somnolent"}, {"sad", "triste"},        {"love", "excite"},     {"smug", "fier"},
    {"offended", "colere"},  {"doubtful", "mefiant"},  {"playful", "hilare"},  {"amused", "hilare"},
    {"relieved", "heureux"},
};
constexpr char kFromC0[] = "AAAAAAACEEEEIIIIDNOOOOOxOUUUUYTsaaaaaaaceeeeiiiidnooooo/ouuuuyty";

char32_t take_letter(const std::string& text, size_t& at) {
    const auto first = (unsigned char)text[at++];
    const int more = first < 0x80 ? 0 : first >= 0xF0 ? 3 : first >= 0xE0 ? 2 : first >= 0xC0 ? 1 : 0;
    char32_t letter = more == 0 ? first : first & (0x3F >> more);
    for (int i = 0; i < more && at < text.size() && ((unsigned char)text[at] & 0xC0) == 0x80; ++i) {
        letter = letter << 6 | ((unsigned char)text[at++] & 0x3F);
    }
    return letter;
}

std::string drawable(char32_t letter) {
    if (letter == '\n' || letter == '\t' || letter == 0xA0) {
        return " ";
    }
    if (letter >= ' ' && letter < 0x7F) {
        return std::string(1, (char)letter);
    }
    if (letter >= 0xC0 && letter <= 0xFF) {
        return std::string(1, kFromC0[letter - 0xC0]);
    }
    switch (letter) {
        case 0xB0: return "\xC2\xB0";
        case 0x2018: case 0x2019: return "'";
        case 0x201C: case 0x201D: return "\"";
        case 0x2013: case 0x2014: return "-";
        case 0x2026: return "...";
        default: return "";
    }
}

const char* trouble_text(Trouble trouble) {
    switch (trouble) {
        case Trouble::NoWifi: return "No Wi-Fi";
        case Trouble::NotPaired: return "Not paired yet";
        case Trouble::Refused: return "Your computer doesn't know me";
        case Trouble::Busy: return "Another robot is connected";
        case Trouble::Lost: return "Can't reach your computer";
        case Trouble::NoSound: return "Sound doesn't start";
        case Trouble::None: break;
    }
    return "";
}

}  // namespace

const char* expression_for(const std::string& mood) {
    for (const auto& [ours, bloub] : kMoods) {
        if (mood == ours) {
            return bloub;
        }
    }
    return nullptr;
}

std::string readable(const std::string& utf8) {
    std::string text;
    for (size_t at = 0; at < utf8.size() && text.size() < kMostLetters;) {
        text += drawable(take_letter(utf8, at));
    }
    return text;
}

std::string sign_text(const Signs& signs) {
    std::string all;
    for (const std::string& one : {std::string(signs.microphone ? "Microphone on" : ""),
                                   std::string(signs.motors ? "Motors may have power" : ""),
                                   std::string(trouble_text(signs.trouble)), std::string(signs.muted ? "Muted" : ""),
                                   readable(signs.sending)}) {
        all += (all.empty() || one.empty() ? "" : ". ") + one;
    }
    return all;
}

}  // namespace face
