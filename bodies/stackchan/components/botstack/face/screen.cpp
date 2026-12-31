#include "face/screen.h"

namespace face {
namespace {

constexpr int kFaceHeight = 178;
constexpr int kFaceSize = 140;
constexpr int kMargin = 8;
constexpr int kCaptionHeight = 52;
constexpr uint32_t kRefreshMs = 50;

lv_obj_t* text_label(lv_obj_t* root, const lv_font_t* font) {
    lv_obj_t* label = lv_label_create(root);
    lv_obj_set_style_text_color(label, lv_color_white(), 0);
    lv_obj_set_style_text_font(label, font, 0);
    lv_label_set_text(label, "");
    return label;
}

}  // namespace

void Screen::build(lv_obj_t* root) {
    lv_obj_t* stage = lv_obj_create(root);
    lv_obj_set_size(stage, lv_pct(100), kFaceHeight);
    lv_obj_align(stage, LV_ALIGN_TOP_MID, 0, 0);
    lv_obj_set_style_border_width(stage, 0, 0);
    lv_obj_set_style_radius(stage, 0, 0);
    lv_obj_set_style_pad_all(stage, 0, 0);
    lv_obj_remove_flag(stage, LV_OBJ_FLAG_CLICKABLE);
    lv_obj_update_layout(root);
    face_.init(stage, kFaceSize);
    lv_obj_set_style_bg_color(root, lv_obj_get_style_bg_color(stage, LV_PART_MAIN), 0);

    sign_ = text_label(root, &lv_font_montserrat_14);
    lv_obj_align(sign_, LV_ALIGN_TOP_LEFT, kMargin, kMargin);
    caption_ = text_label(root, &lv_font_montserrat_20);
    lv_obj_set_size(caption_, lv_obj_get_width(root) - 2 * kMargin, kCaptionHeight);
    lv_label_set_long_mode(caption_, LV_LABEL_LONG_MODE_DOTS);
    lv_obj_set_style_text_align(caption_, LV_TEXT_ALIGN_CENTER, 0);
    lv_obj_align(caption_, LV_ALIGN_BOTTOM_MID, 0, -kMargin / 2);
    lv_timer_create(refresh, kRefreshMs, this);
}

void Screen::refresh(lv_timer_t* timer) {
    auto* self = static_cast<Screen*>(lv_timer_get_user_data(timer));
    std::lock_guard<std::mutex> lock(self->lock_);
    if (!self->changed_) {
        return;
    }
    self->changed_ = false;
    lv_label_set_text(self->sign_, sign_text(self->trouble_, self->microphone_, self->muted_));
    lv_label_set_text(self->caption_, self->text_.c_str());
    self->face_.set_microphone(self->microphone_);
}

void Screen::set_mood(const std::string& mood) {
    if (const char* expression = expression_for(mood)) {
        face_.set_expression(bloub::find_expression(expression));
    }
}

void Screen::set_caption(const std::string& text) {
    const std::string shown = readable(text);
    std::lock_guard<std::mutex> lock(lock_);
    changed_ = changed_ || shown != text_;
    text_ = shown;
}

void Screen::set_trouble(Trouble trouble) {
    if (trouble != Trouble::None) {
        set_mood("sad");
    }
    std::lock_guard<std::mutex> lock(lock_);
    changed_ = changed_ || trouble != trouble_;
    trouble_ = trouble;
}

void Screen::set_muted(bool muted) {
    std::lock_guard<std::mutex> lock(lock_);
    changed_ = changed_ || muted != muted_;
    muted_ = muted;
}

void Screen::set_microphone(bool open) {
    std::lock_guard<std::mutex> lock(lock_);
    changed_ = changed_ || open != microphone_;
    microphone_ = open;
}

void Screen::show_now(const char* text) {
    lv_label_set_text(caption_, text);
    lv_refr_now(nullptr);
}

}  // namespace face
