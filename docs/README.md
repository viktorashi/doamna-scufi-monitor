# Pressure Plate pentru doamna Scufi

Firmware pt ESP32.
Alerte trimise pe `ntfy.sh`

## Conectare Wi-fi pentru notificări

copieaza `.env.example` in `.env` si da-i fill in cu ce trebe
Le bagă `builds.rs` in binar la build-time, deci artefactele de aici sunt sensitive

It expects a 2.4 GHz WPA2 personal network.

`host-side` tests, without an ESP32 or Wi-Fi credentials:

```sh
cargo host-test
```

Am nu merge `cargo test` normal fiindca asta ar incearca sa dea build la teste cu targetul hostului de dev,in loc de targetu de `ESP`, deci n-ar rula pe PCu de dev

`partitions.csv` requires a board with at least 2 MiB of flash. Changing the
partition layout on an existing board can invalidate stored data; back it up
before flashing a different layout.
