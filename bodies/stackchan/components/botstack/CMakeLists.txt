idf_component_register(
    SRCS "audio/audio.cpp" "audio/echo_delay.cpp" "audio/opus.cpp" "audio/resampler.cpp"
         "face/bloub.cpp" "face/screen.cpp" "face/words.cpp"
         "net/link.cpp" "net/pairing.cpp" "net/talk.cpp" "net/wifi.cpp"
    INCLUDE_DIRS "."
    REQUIRES esp_timer nvs_flash esp_wifi esp_netif json esp_app_format
)
