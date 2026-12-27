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

`ntfy_sdk` provides `Notification` and the typed priorities `Min`, `Low`,
`Default`, `High`, and `Max`; the notifier uses `Min` for in-bed and `Max` for
standing.

With ntfy selected, the app retries Wi-Fi for up to 30 seconds and allows 45
seconds for DHCP. At startup, it checks the topic's `/auth` endpoint without
publishing; failure after three attempts causes a panic. The configured
`esp-backtrace` handler reports panics over UART and halts; it is not configured
to restart the device.

Failed POSTs are retried indefinitely with backoff (5 to 60 seconds); a numeric
`Retry-After` header can extend the wait, up to 30 days. If the
eight-item RAM queue fills, the sender flushes all older notifications before
accepting the next one. **The sensor task waits during this flush**, so it can
miss pressure-plate events and its current state update is delayed. Queued
messages are not durable across a panic or reset; retrying after an ambiguous
failure can produce duplicates.

ntfy.sh creates topics on first use. The `/auth` check verifies read access, not
write access or that a subscriber exists; it can reject a write-only topic. A
successful POST does not prove that a phone received the notification.

HTTP has no TLS: the topic and messages are visible and modifiable in transit.
The public topic URL is not access control. Avoid sensitive information.

Run the host-side outbox and response-parsing tests from the project directory:

```sh
project="$PWD"
(cd /tmp/opencode && cargo +stable test --manifest-path "$project/tests/host/Cargo.toml" --target-dir /tmp/opencode/scufileasa-host-target)
```

`partitions.csv` requires a board with at least 2 MiB of flash. Changing the
partition layout on an existing board can invalidate stored data; back it up
before flashing a different layout.
