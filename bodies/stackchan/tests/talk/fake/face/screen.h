#pragma once

#include <string>

#include "face/words.h"

namespace bloub {
enum class State { Idle, Listening, Thinking, Speaking };
enum class Animation { Alert };
}  // namespace bloub

namespace face {

class Screen {
public:
    void set_state(bloub::State state);
    void play(bloub::Animation) {}
    void set_mood(const std::string& mood);
    void set_caption(const std::string& text);
    void set_sending(const std::string& text);
    void set_trouble(Trouble trouble);
    void set_muted(bool muted);
};

}  // namespace face
