#!/usr/bin/env bash
# Cargo runner for `cargo test-esp`: flashes the test firmware ($1), waits for its
# verdict on serial, then puts the application back. Keys and config stay.
set -euo pipefail

flash() {
    espflash flash --chip esp32 --non-interactive --bootloader bootloader/bootloader.bin \
        --partition-table partitions.csv --erase-data-parts ota "$1"
}

flash "$1"
# In a terminal, `timeout` alone would move the monitor to a background process
# group, where it gets stopped as soon as it touches the terminal.
exec 3< <(exec timeout --foreground 180 espflash monitor --chip esp32 --non-interactive </dev/null 2>&1)
monitor=$!
rezultat="no verdict within 3 minutes, is a watchdawg not firing?"
while read -r linie <&3; do
    linie=${linie%$'\e'*}
    case $linie in
    *"TEST OK"*) echo "  ok: ${linie#*TEST OK: }" ;;
    *"TEST FAIL"*)
        rezultat=${linie#*TEST FAIL: }
        break
        ;;
    *"TEST PASS"*)
        rezultat=
        break
        ;;
    esac
done
kill "$monitor" 2>/dev/null || true

if [ -n "$rezultat" ]; then
    echo "BOARD FAILED: $rezultat" >&2
    exit 1
fi
cargo build --release --locked
flash target/xtensa-esp32-none-elf/release/doamna-scufileasa-proiect-esp32
echo "BOARD OK, application flashed back"
