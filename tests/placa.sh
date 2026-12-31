#!/usr/bin/env bash
# Cargo runner for `cargo test-esp`: flashes the test firmware ($1), waits for its
# verdict on serial, then puts the application back. Keys and config stay.
set -euo pipefail

flash() {
    espflash flash --chip esp32 --non-interactive --bootloader bootloader/bootloader.bin \
        --partition-table partitions.csv --erase-data-parts ota "$1"
}

tmp=$(mktemp -d)
# The monitor leaves the terminal in raw mode when killed.
terminal=$(stty -g 2>/dev/null </dev/tty) || terminal=
repara_terminalul() {
    [ -z "$terminal" ] || stty "$terminal" </dev/tty
}
trap 'repara_terminalul; rm -rf "$tmp"' EXIT

# `cargo test` also built the application, from the same sources as the test. Set
# it aside now, so edits or builds made while the test runs do not reach the board.
cp target/xtensa-esp32-none-elf/release/doamna-scufileasa-proiect-esp32 "$tmp/aplicatia"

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
wait "$monitor" 2>/dev/null || true
repara_terminalul

if [ -n "$rezultat" ]; then
    echo "BOARD FAILED: $rezultat" >&2
    exit 1
fi
flash "$tmp/aplicatia"
echo "BOARD OK, application flashed back"
