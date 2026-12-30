#!/usr/bin/env bash
# Does the board get back to a good firmware? Plays an OTA over USB, with the
# board plugged in: the good build in slot 0, another in slot 1, marked as the
# updater marks it. Leaves the good build on the board. Keys and config stay.
#   tests/revenire.sh            a crashing update (about 5 minutes)
#   tests/revenire.sh confirma   a good update passes probation (about 15 minutes)
set -euo pipefail
cd "$(dirname "$0")/.."

ELF=target/xtensa-esp32-none-elf/release/doamna-scufileasa-proiect-esp32
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
vechi=$(git rev-list --count HEAD)
nou=$((vechi + 1))
esp() { espflash "$1" --chip esp32 --non-interactive "${@:2}"; }

construieste() { # version, image file, cargo arguments
    FIRMWARE_VERSION=$1 cargo build --release --locked "${@:3}"
    espflash save-image --chip esp32 "$ELF" "$2"
}

pune_bun() {
    esp flash --bootloader bootloader/bootloader.bin --partition-table partitions.csv \
        --erase-data-parts ota "$tmp/bun.elf"
}

# $1: the ESP-IDF state of the slot 1 image, 0 = just installed, 2 = confirmed.
instaleaza() {
    pune_bun
    esp write-bin 0x1f0000 "$tmp/nou.bin"
    python3 - "$1" "$tmp/otadata" <<'PY'
import struct, sys, zlib
seq = struct.pack("<I", 2)  # sequence 2 selects slot 1
entry = seq + b"\xff" * 20 + struct.pack("<II", int(sys.argv[1]), zlib.crc32(seq, 0xffffffff))
open(sys.argv[2], "wb").write(entry)
PY
    # No reset: the monitor does it, so the first boot is not missed.
    esp write-bin --after no-reset 0xd000 "$tmp/otadata"
}

# $1: seconds, $2: the line to stop at. Prints the versions that booted.
porniri() {
    local linie versiuni=""
    exec 3< <(exec timeout --foreground "$1" espflash monitor --chip esp32 --non-interactive </dev/null 2>&1)
    while read -r linie <&3; do
        linie=${linie%$'\r'}
        linie=${linie%$'\e'*}
        if [[ $linie == *"Embassy initialized! Firmware "* ]]; then
            versiuni+="${linie##* } "
        fi
        # Only after the first boot of the good one does $2 count.
        [[ $linie == *"$2"* && -n $versiuni ]] && break
    done
    kill $! 2>/dev/null || true
    echo "${versiuni% }"
}

verifica() { # what, expected, got
    if [ "$2" = "$3" ]; then
        echo "  ok: $1 (porniri: $3)"
    else
        echo "RECOVERY FAILED: $1: expected '$2', got '$3'" >&2
        exit 1
    fi
}

construieste "$vechi" "$tmp/bun.bin"
cp "$ELF" "$tmp/bun.elf"

if [ "${1:-}" = confirma ]; then
    construieste "$nou" "$tmp/nou.bin"
    instaleaza 0
    verifica "update bun trece proba" "$nou" "$(porniri 900 "Firmware nou confirmat")"
else
    construieste "$nou" "$tmp/nou.bin" --features sabotaj
    instaleaza 0
    verifica "update stricat: inapoi dupa o cadere" "$nou $vechi" \
        "$(porniri 150 "Firmware $vechi")"
    instaleaza 2
    # The fourth start sees three crashes and switches.
    verifica "cadere dupa confirmare: inapoi dupa trei" "$nou $nou $nou $nou $vechi" \
        "$(porniri 240 "Firmware $vechi")"
fi

pune_bun
echo "RECOVERY OK"
