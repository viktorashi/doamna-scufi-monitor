# Pressure Plate pentru doamna Scufi

Firmware pt ESP32.
Alerte trimise pe `ntfy.sh`

Date tehnice: `./docs-links.txt`

## Conectare Wi-fi pentru notificări

copieaza `.env.example` in `.env` si da-i fill in cu ce trebe
Le bagă `builds.rs` in binar la build-time, deci artefactele de aici sunt sensitive

It expects a 2.4 GHz WPA2 personal network.

`host-side` tests, without an ESP32 or Wi-Fi credentials:

```sh
cargo host-test
```

Am nu merge `cargo test` normal fiindca asta ar incearca sa dea build la teste cu targetul hostului de dev,in loc de targetu de `ESP`, deci n-ar rula pe PCu de dev

`partitions.csv` requires a board with at least 4 MiB of flash. Changing the
partition layout on an existing board can invalidate stored data; back it up
before flashing a different layout.

`bootloader/bootloader.bin` has app rollback enabled; rebuild it with
`bootloader/build.sh` (needs Docker).

## Chei (o singura data, cu ESP-ul pe USB)

```sh
mise run cheie-semnare # privata: GitHub secret, publica: ESP
mise run cheie-esp     # publica ESP-ului: GitHub variable
mise run config        # .env -> criptat si semnat -> ESP + GitHub secrets
```

Cheile raman in `secrete/` (gitignored). Task-urile se pot rula de cate ori vrei.
`espflash erase-flash` sterge ambele chei de pe ESP: ruleaza-le din nou.

### Boardul in sine

```bash
espflash board-info
[2026-12-29T00:44:16Z INFO ] Serial port: '/dev/ttyUSB0'
[2026-12-29T00:44:16Z INFO ] Connecting...
[2026-12-29T00:44:22Z INFO ] Using flash stub
Chip type:         esp32 (revision v3.1)
Crystal frequency: 40 MHz
Flash size:        4MB
Features:          WiFi, BT, Dual Core, 240MHz, VRef calibration in efuse, Coding Scheme None
MAC address:       xx:xx:xx:xx:xx:xx
Security features: None
```
