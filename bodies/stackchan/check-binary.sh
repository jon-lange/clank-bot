#!/usr/bin/env bash
set -euo pipefail
names=$(xtensa-esp32s3-elf-nm -C --defined-only "$1")
grep -q 'net::Talk::touch' <<<"$names" || { echo "$1 is not Clank's body, or has no names to check." >&2 && exit 1; }
empty_lists=' A __esp_cam_(sensor|motor)_detect_fn_array_(start|end)$'
camera='esp_video_init|esp_video_open|esp_cam_|gc0308|cam_ctlr|cam_hal|bsp_camera|esp_jpeg|jpeg_enc'
motors='uart_driver_install|uart_param_config|uart_set_pin|head::Head|ledc_channel_config'
update='esp_https_ota|esp_http_client|esp_ota_write|httpd_'
public='esp_crt_bundle'
if grep -vE "$empty_lists" <<<"$names" | grep -iE "$camera|$motors|$update|$public"; then
  echo "This firmware contains code that must not be in it: camera, motor or update code, or public certificates." >&2
  exit 1
fi
echo "No camera, motor or update code, and no public certificates."
