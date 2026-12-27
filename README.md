# Doamna Scufileasa – ESP32

## Wi-Fi and notifications

Put the Wi-Fi credentials in the ignored `.env` file as shell assignments:

```sh
SSID="your-network"
PASSWORD="your-password"
```

The current station configuration expects a 2.4 GHz WPA2 personal network.
Load the file into the build environment before running Cargo:

```sh
source ~/export-esp.sh
set -a
source .env
set +a
cargo run
```

`SSID` and `PASSWORD` are embedded in the resulting firmware. Do not commit the
`.env` file or share firmware images unless exposing those credentials is OK.

`partitions.csv` requires a board with at least 2 MiB of flash. Changing the
partition layout on an existing board can invalidate stored data; back it up
before flashing a different layout.
