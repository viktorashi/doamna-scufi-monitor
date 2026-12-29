#!/bin/sh
# The bootloader bundled with espflash has app rollback disabled, hence our own.
set -eu
cd "$(dirname "$0")"
docker run --rm -u "$(id -u):$(id -g)" -e HOME=/tmp -v "$PWD:/out" espressif/idf:v5.5.1 sh -c '
  cp -r "$IDF_PATH/examples/get-started/hello_world" /tmp/app && cd /tmp/app &&
  cp /out/sdkconfig.defaults . && idf.py set-target esp32 bootloader &&
  cp build/bootloader/bootloader.bin /out/'
