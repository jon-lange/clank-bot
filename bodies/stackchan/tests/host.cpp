#include <cmath>
#include <cstdio>
#include <fstream>
#include <map>
#include <random>
#include <sstream>
#include <string>
#include <vector>

#include "../components/botstack/audio/echo_delay.h"
#include "../components/botstack/face/words.h"
#include "../components/botstack/net/pairing.h"
#include "../components/botstack/net/talk.h"
#include "../main/motor_power.h"

using net::Phase;
using net::Talk;
using net::Touched;

static int wrong = 0;

static void check(bool holds, const char* what) {
    if (!holds) {
        std::printf("WRONG: %s\n", what);
        wrong++;
    }
}

static Talk ready() {
    Talk talk;
    talk.connected();
    return talk;
}

static Talk talking() {
    Talk talk = ready();
    talk.touch(false, 0);
    talk.computer_says(Phase::Listening, true, 1);
    return talk;
}

static void the_computer_cannot_open_the_microphone() {
    for (Phase phase : {Phase::Idle, Phase::Listening, Phase::Thinking, Phase::Speaking}) {
        Talk talk = ready();
        talk.computer_says(phase, true, 1);
        check(!talk.microphone(), "the computer opened the microphone without a touch");
    }
}

static void a_touch_opens_it_for_one_talk() {
    Talk talk = ready();
    check(talk.touch(false, 0) == Touched::Start, "a touch starts a talk");
    check(!talk.microphone(), "a touch alone opens nothing");
    talk.computer_says(Phase::Idle, false, 1);
    talk.computer_says(Phase::Listening, true, 2);
    check(talk.microphone(), "a touch lets the computer listen, also after a late idle");
    talk.computer_says(Phase::Thinking, false, 3);
    check(!talk.microphone(), "the computer can close it");
    talk.computer_says(Phase::Speaking, true, 4);
    check(talk.microphone(), "it opens again within the same talk");
    talk.computer_says(Phase::Idle, true, 5);
    check(!talk.microphone(), "idle closes it, whatever else the message says");
    talk.computer_says(Phase::Listening, true, 6);
    check(!talk.microphone(), "the next talk needs its own touch");
}

static void a_second_touch_ends_it() {
    Talk talk = talking();
    check(talk.touch(false, Talk::kOneTouchUs) == Touched::Stop, "a touch while listening stops");
    check(!talk.microphone(), "stopping closes the microphone at once");
    talk.computer_says(Phase::Listening, true, Talk::kOneTouchUs + 1);
    check(!talk.microphone(), "a late message cannot open it again");
}

static void petting_his_head_is_one_touch() {
    Talk talk = ready();
    check(talk.touch(false, 0) == Touched::Start, "the first contact starts a talk");
    check(talk.touch(false, 30'000) == Touched::Same, "a contact before his answer asked twice");
    talk.computer_says(Phase::Listening, true, 60'000);
    check(talk.touch(false, 200'000) == Touched::Same && talk.microphone(), "the second contact ended the talk");
    talk.computer_says(Phase::Speaking, false, 250'000);
    check(talk.touch(true, 300'000) == Touched::Interrupt, "he can always be silenced at once");
    talk.computer_says(Phase::Idle, false, 350'000);
    check(talk.touch(false, 400'000) == Touched::Same, "the same contact began a new talk");
    check(talk.touch(false, 400'000 + Talk::kOneTouchUs) == Touched::Start, "a later touch starts one");
}

static void a_slow_stroke_is_one_touch_until_the_hand_is_gone() {
    Talk talk = ready();
    check(talk.touch(false, 0) == Touched::Start, "the first contact starts a talk");
    talk.lifted(600'000);
    talk.computer_says(Phase::Listening, true, 650'000);
    for (int64_t landed : {750'000, 1'500'000, 2'250'000}) {
        check(talk.touch(false, landed) == Touched::Same && talk.microphone(), "a slow stroke ended its own talk");
        talk.lifted(landed + 600'000);
    }
    check(talk.touch(false, 2'850'000 + Talk::kOneTouchUs) == Touched::Stop, "a touch after the stroke ends the talk");
    check(!talk.microphone(), "the microphone stayed open");
}

static void tapping_without_a_pause_still_ends_the_talk() {
    Talk talk = talking();
    int64_t now = 0;
    while (talk.microphone() && now < 10'000'000) {
        talk.touch(false, now += 200'000);
    }
    check(now <= Talk::kLongestStrokeUs, "someone who taps and taps is not obeyed");
    check(talk.touch(false, now + 200'000) == Touched::Same, "the next tap began another talk");
}

static int64_t open_until_the_body_closes_it(Talk& talk, int64_t now, int64_t give_up) {
    while (talk.microphone() && now < give_up) {
        now += 200'000;
        talk.computer_says(Phase::Listening, true, now);
    }
    return now;
}

static void a_computer_that_never_stops_listening_is_cut_off() {
    Talk talk = talking();
    const int64_t closed = open_until_the_body_closes_it(talk, 0, 4 * Talk::kLongestListeningUs);
    check(!talk.microphone() && closed <= Talk::kLongestListeningUs + 200'000, "it listened without an end");
    check(closed >= Talk::kLongestListeningUs, "it was closed too soon");
    for (Phase phase : {Phase::Listening, Phase::Thinking, Phase::Speaking, Phase::Idle, Phase::Listening}) {
        talk.computer_says(phase, true, closed + 1'000'000);
        check(!talk.microphone(), "the computer opened it again by itself");
    }
    check(talk.touch(false, closed + 2'000'000) == Touched::Start, "a new touch asks again");
    talk.computer_says(Phase::Listening, true, closed + 2'100'000);
    check(talk.microphone(), "a new touch opens it again");
}

static void a_silent_computer_is_cut_off_too_and_is_told_once() {
    Talk talk = talking();
    check(!talk.tick(Talk::kLongestListeningUs - 1'000'000) && talk.microphone(), "it was closed too soon");
    check(talk.tick(Talk::kLongestListeningUs + 1) && !talk.microphone(), "nobody closed it");
    check(!talk.tick(Talk::kLongestListeningUs + 2), "the computer is told twice");
}

static void closing_it_for_a_moment_does_not_win_more_time() {
    Talk talk = talking();
    int64_t now = 0, open = 0;
    while (open < 2 * Talk::kLongestListeningUs) {
        talk.computer_says(Phase::Listening, true, now += 1'000'000);
        if (!talk.microphone()) {
            break;
        }
        talk.computer_says(Phase::Thinking, false, now += 5'000'000);
        open += 5'000'000;
    }
    check(open <= Talk::kLongestListeningUs + 5'000'000, "listening in pieces has no limit");
}

static void a_whole_talk_ends_even_if_he_keeps_speaking() {
    Talk talk = talking();
    int64_t now = 0;
    while (now < 2 * Talk::kLongestTalkUs) {
        talk.computer_says(Phase::Speaking, false, now += 10'000'000);
        talk.computer_says(Phase::Listening, true, now += 10'000'000);
        if (!talk.microphone()) {
            break;
        }
    }
    check(now >= Talk::kLongestTalkUs && now <= Talk::kLongestTalkUs + 20'000'000, "a talk has no end");
}

static void a_touch_interrupts_speech() {
    Talk talk = talking();
    talk.computer_says(Phase::Speaking, false, 2);
    check(talk.touch(true, 3) == Touched::Interrupt, "a touch while he speaks interrupts");
    talk.computer_says(Phase::Listening, true, 4);
    check(talk.microphone(), "the talk goes on after an interruption");
}

static void a_touch_closes_an_open_microphone_even_if_he_just_spoke() {
    Talk talk = talking();
    talk.computer_says(Phase::Speaking, false, 1'000'000);
    talk.computer_says(Phase::Listening, true, 2'000'000);
    check(talk.touch(true, 3'000'000) == Touched::Stop, "a touch while he listens again does not stop him");
    check(!talk.microphone(), "the microphone waits for the computer to close it");
}

static void an_old_touch_is_no_permission() {
    Talk talk = ready();
    talk.touch(false, 0);
    talk.computer_says(Phase::Listening, true, Talk::kAnswerWithinUs + 1);
    check(!talk.microphone(), "a touch from long ago opened the microphone");
    check(talk.touch(false, Talk::kAnswerWithinUs + 2) == Touched::Start, "touching again asks again");
}

static void a_lost_link_closes_it() {
    Talk talk = talking();
    talk.lost();
    check(!talk.microphone(), "a lost link left the microphone open");
    check(talk.touch(false, 2) == Touched::Nothing, "a touch without a link asks nothing");
    talk.connected();
    talk.computer_says(Phase::Listening, true, 3);
    check(!talk.microphone(), "a new link brought the old permission back");
}

static void muted_closes_it() {
    Talk talk = talking();
    talk.set_muted(true);
    check(!talk.microphone(), "muted left the microphone open");
    talk.set_muted(false);
    check(talk.microphone(), "the talk goes on after unmuting");
}

static std::string block(const std::string& text) { return text + std::string(net::kPairingBytes - text.size(), '\xff'); }

static void a_pairing_is_whole_or_nothing() {
    const std::string key(64, 'a'), url = "wss://192.0.2.1:7777/botstack/v1";
    const std::string certificate = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    const auto pairing = net::read_pairing(block("clank-body 1\n" + url + "\n" + key + "\n" + certificate));
    check(pairing && pairing->url == url && pairing->key == key && pairing->certificate == certificate, "a good pairing");
    const std::string bad[] = {
        "",
        "clank-body 2\n" + url + "\n" + key + "\n" + certificate,
        "clank-body 1\nws://192.0.2.1/botstack/v1\n" + key + "\n" + certificate,
        "clank-body 1\n" + url + "\r\n" + key + "\n" + certificate,
        "clank-body 1\n" + url + "\n" + key.substr(1) + "\n" + certificate,
        "clank-body 1\n" + url + "\n" + key.substr(1) + "\"\n" + certificate,
        "clank-body 1\n" + url + "\n" + key + "\n",
        "clank-body 1\n" + url + "\n" + key + "\n" + certificate + certificate,
        "clank-body 1\n" + url + "\n" + key + "\n" + certificate.substr(0, 40),
    };
    for (const auto& text : bad) {
        check(!net::read_pairing(block(text)), "a broken pairing was accepted");
    }
}

struct Room {
    std::vector<float> played = std::vector<float>(audio::kEnvRing), mic = std::vector<float>(audio::kEnvRing);
    std::vector<float> voice;
    Room() {
        std::mt19937 random(7);
        for (int i = 0; i < 4000; i++) {
            voice.push_back((float)(random() % 1000));
        }
    }
    uint64_t hear(uint64_t opened_at, uint64_t blocks, int echo) {
        const uint64_t now = opened_at + blocks;
        for (uint64_t b = now - audio::kEnvRing; b < now; b++) {
            played[b % audio::kEnvRing] = voice[b];
        }
        std::fill(mic.begin(), mic.end(), 0.0f);
        for (uint64_t b = 0; b < blocks; b++) {
            mic[b % audio::kEnvRing] = 0.3f * voice[opened_at + b - echo] + 5;
        }
        return now * audio::kBlock;
    }
};

static void the_echo_is_measured_again_after_opening() {
    Room room;
    audio::EchoDelay delay;
    uint64_t played = room.hear(1200, 400, 9);
    check(delay.measure(room.mic.data(), 400, room.played.data(), played), "the echo is found");
    check(delay.offset() == (1200 - 9 + 1) * (int64_t)audio::kBlock, "the first offset is right");
    delay.forget();
    check(!delay.known() && delay.milliseconds() == -1, "closing the microphone forgets the delay");
    played = room.hear(2500, 200, 12);
    check(delay.measure(room.mic.data(), 200, room.played.data(), played), "found again 2 seconds after opening");
    check(delay.offset() == (2500 - 12 + 1) * (int64_t)audio::kBlock, "the new offset is right");
}

static void silence_gives_no_delay() {
    Room room;
    audio::EchoDelay delay;
    const uint64_t played = room.hear(1200, 400, 9);
    std::fill(room.mic.begin(), room.mic.end(), 1.0f);
    check(!delay.measure(room.mic.data(), 400, room.played.data(), played) && !delay.known(), "silence has no echo");
    check(!delay.measure(room.mic.data(), 0, room.played.data(), played), "nothing heard yet");
}

static void the_sign_never_hides_an_open_microphone() {
    using face::Trouble;
    using face::sign_text;
    for (Trouble trouble : {Trouble::NoWifi, Trouble::NotPaired, Trouble::Refused, Trouble::Busy, Trouble::Lost, Trouble::NoSound}) {
        const std::string words = sign_text({.trouble = trouble});
        check(!words.empty(), "trouble has words");
        check(sign_text({.microphone = true, .trouble = trouble}) == "Microphone on. " + words, "one of the two was hidden");
    }
    check(sign_text({}).empty(), "nothing to say");
    check(sign_text({.motors = true}) == "Motors may have power", "the motor switch did not answer");
    check(sign_text({.muted = true, .sending = "Words to Grok"}) == "Muted. Words to Grok", "what leaves is shown");
}

static void captions_use_letters_the_screen_has() {
    check(face::readable("Don\u2019t \u201cworry\u201d\u2026\nIt\u2014s 20\u00b0") == "Don't \"worry\"... It-s 20\u00b0", "marks");
    check(face::readable("Fr\u00e9d\u00e9ric f\u00fcr \u00c5sa") == "Frederic fur Asa", "accents");
    check(face::readable("hi \U0001F600\u4f60!") == "hi !", "letters it cannot draw are left out");
    check(face::readable("a\xf0\x9f") == "a" && face::readable("\xff\x80z").back() == 'z', "broken text");
    check(face::readable(std::string(5000, 'x')).size() == 200, "a long text is cut");
}

static std::string file(const std::string& path) {
    std::ifstream in(path);
    std::stringstream text;
    text << in.rdbuf();
    check(!text.str().empty(), path.c_str());
    return text.str();
}

static void every_mood_of_clank_has_a_face(const std::string& body) {
    const std::string state = file(body + "/../../crates/clank/src/state.rs"), bloub = file(body + "/components/botstack/face/bloub.cpp");
    int moods = 0;
    for (size_t at = 0; (at = state.find("\", Mood::", at)) != std::string::npos; at++) {
        const size_t start = state.rfind('"', at - 1) + 1;
        const std::string mood = state.substr(start, at - start);
        const char* expression = face::expression_for(mood);
        check(expression != nullptr, ("no face for " + mood).c_str());
        check(expression == nullptr || bloub.find("{\"" + std::string(expression) + "\"") != std::string::npos, "no such face");
        moods++;
    }
    check(moods == 13, "the moods in state.rs were not found");
    check(face::expression_for("excite") == nullptr, "an unknown mood is ignored");
}

static double number_after(const std::string& text, const std::string& name) {
    const size_t at = text.find(name);
    check(at != std::string::npos, name.c_str());
    return at == std::string::npos ? 1e9 : std::stod(text.substr(at + name.size()));
}

static void the_limits_leave_room_for_his_longest_talk(const std::string& body) {
    const std::string clank = body + "/../../crates/clank/src/";
    const double longest = number_after(file(clank + "audio/ears.rs"), "const LONGEST: f32 = ");
    const double turns = 1 + number_after(file(clank + "robot/mind.rs"), "const MOST_TURNS: usize = ");
    const double minute_for_an_answer = 60;
    check(Talk::kLongestListeningUs / 1e6 >= 3 * longest, "Clank may listen longer than the body allows");
    check(Talk::kLongestTalkUs / 1e6 >= 2 * turns * (longest + minute_for_an_answer), "his longest talk is cut off");
}

static void the_motors_only_ever_lose_power() {
    for (int before = 0; before < 256; before++) {
        std::map<uint8_t, uint8_t> chip = {{0x03, before}, {0x05, before}, {0x09, before}, {0x0B, before}};
        bool powered = false;
        const auto read = [&](uint8_t reg, uint8_t& value) { return value = chip.at(reg), true; };
        const auto write = [&](uint8_t reg, int value) {
            chip.at(reg) = (uint8_t)value;
            powered = powered || ((chip[0x03] & 1) && (chip[0x05] & 1));
            return true;
        };
        check(head::cut_motor_power(read, write), "the chip answered");
        check(!powered && (chip[0x05] & 1) == 0 && (chip[0x03] & 1) == 1, "the motors got power");
        check((chip[0x05] & 0xFE) == (before & 0xFE), "another output changed");
        check(chip[0x09] % 2 == 0 && chip[0x0B] % 2 == 1, "the line is pulled down");
    }
    const auto dead = [](uint8_t, uint8_t&) { return false; };
    check(!head::cut_motor_power(dead, [](uint8_t, int) { return true; }), "a silent chip is reported");
}

int main(int, char** arguments) {
    the_computer_cannot_open_the_microphone();
    a_touch_opens_it_for_one_talk();
    a_second_touch_ends_it();
    petting_his_head_is_one_touch();
    a_slow_stroke_is_one_touch_until_the_hand_is_gone();
    tapping_without_a_pause_still_ends_the_talk();
    a_computer_that_never_stops_listening_is_cut_off();
    a_silent_computer_is_cut_off_too_and_is_told_once();
    closing_it_for_a_moment_does_not_win_more_time();
    a_whole_talk_ends_even_if_he_keeps_speaking();
    a_touch_interrupts_speech();
    a_touch_closes_an_open_microphone_even_if_he_just_spoke();
    an_old_touch_is_no_permission();
    a_lost_link_closes_it();
    muted_closes_it();
    a_pairing_is_whole_or_nothing();
    the_echo_is_measured_again_after_opening();
    silence_gives_no_delay();
    the_sign_never_hides_an_open_microphone();
    captions_use_letters_the_screen_has();
    every_mood_of_clank_has_a_face(arguments[1]);
    the_limits_leave_room_for_his_longest_talk(arguments[1]);
    the_motors_only_ever_lose_power();
    std::printf(wrong ? "%d wrong\n" : "the body's logic holds\n", wrong);
    return wrong != 0;
}
