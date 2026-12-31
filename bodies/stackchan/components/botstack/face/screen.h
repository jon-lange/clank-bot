#pragma once

#include <mutex>
#include <string>

#include "face/bloub.h"
#include "face/words.h"
#include "lvgl.h"

namespace face {

class Screen {
public:
    void build(lv_obj_t* root);

    void set_state(bloub::State state) { face_.set_state(state); }
    void set_speech_level(float level) { face_.set_speech_level(level); }
    void play(bloub::Animation animation) { face_.play(animation); }
    void set_mood(const std::string& mood);
    void set_caption(const std::string& text);
    void set_trouble(Trouble trouble);
    void set_muted(bool muted);
    void set_microphone(bool open);
    void show_now(const char* text);

private:
    static void refresh(lv_timer_t* timer);

    bloub::Face face_;
    lv_obj_t* sign_ = nullptr;
    lv_obj_t* caption_ = nullptr;
    std::mutex lock_;
    std::string text_;
    Trouble trouble_ = Trouble::None;
    bool muted_ = false;
    bool microphone_ = false;
    bool changed_ = true;
};

}  // namespace face
