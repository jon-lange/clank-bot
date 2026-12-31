idf_component_register(
    SRCS "main.cpp" "m5_codec.cpp" "head/touch.cpp"
    INCLUDE_DIRS "."
    REQUIRES botstack esp_driver_i2s esp_driver_gpio esp_driver_i2c nvs_flash app_update esp_partition esp_timer
)
