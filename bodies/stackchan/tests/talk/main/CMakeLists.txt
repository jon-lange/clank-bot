set(body "${CMAKE_CURRENT_LIST_DIR}/../../../components/botstack")
idf_component_register(
    SRCS "main.cpp" "${body}/net/link.cpp" "${body}/net/talk.cpp" "${body}/net/pairing.cpp" "${body}/face/words.cpp"
    INCLUDE_DIRS "../fake" "${body}"
    REQUIRES esp_websocket_client esp_event esp_timer json esp_app_format heap
)
