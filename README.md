# Doamna Scufileasa – ESP32

## Wi-Fi and notifications

Put the Wi-Fi credentials in the ignored `.env` file as shell assignments:

```sh
SSID="your-network"
PASSWORD="your-password"
NTFY_TOPIC_URL="http://ntfy.sh/your-topic"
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

Select the notifier in `src/bin/main.rs` by uncommenting one of these lines:

```rust
let notifier = NtfyNotifier::start(peripherals.WIFI, spawner, ntfy_config!()).await;
// let notifier = DebugNotifier;
```

`ntfy_config!()` requires all three variables at compile time and validates the
topic URL. If `DebugNotifier` is selected instead, no Wi-Fi or ntfy variables
are needed and Wi-Fi is not started. The network dependencies remain in the
Cargo build, but the debug notifier does not initialize them at runtime.

With ntfy selected, Wi-Fi failures, a missing IP configuration, a full notification
queue, an HTTP failure, or a request timeout cause a panic. The configured
`esp-backtrace` handler reports the panic over UART and halts; it is not configured
to restart the device. Wi-Fi association times out after 30 seconds; obtaining
an IP address times out after 45 seconds. The HTTP request timeout is 20 seconds.
Notifications are queued in RAM and aren't durable across a panic or reset.

ntfy.sh creates topics on first publish: a successful POST does not prove that
anyone is subscribed or that a phone received the notification.

HTTP has no TLS: the topic and messages are visible and modifiable in transit.
The public topic URL is not access control. Avoid sensitive information.

`partitions.csv` requires a board with at least 2 MiB of flash. Changing the
partition layout on an existing board can invalidate stored data; back it up
before flashing a different layout.
