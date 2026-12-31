# Pressure Plate pentru doamna Scufi

Firmware pt ESP32.
Alerte trimise pe `ntfy.sh`

Date tehnice: `./docs-links.txt`

## Setup

Ai nevoie doar de [mise](https://mise.jdx.dev) (plus `git`, `openssl` si un compilator C de sistem).
Aceleasi versiuni local si in CI:

```sh
mise trust && mise install
mise run setup-esp
```

Comenzile `cargo` de mai jos merg intr-un shell cu mise activat (sau cu `mise x --` in fata).

## Conectare Wi-fi pentru notificări

Copiaza `.env.example` in `.env`, completeaza si ruleaza `mise run config`.
Nimic din `.env` nu ajunge in firmware: placa citeste un config criptat (pentru cheia
ei) si semnat din partitia `cfg`.

It expects a 2.4 GHz WPA2 personal network.

`host-side` tests, without an ESP32 or Wi-Fi credentials:

```sh
cargo test-host
```

Tot ce verifica CI-ul (aceleasi hook-uri ca la commit si push):

```sh
mise run check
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
                       # doar una din ele: mise run usb-config / mise run gh-config
```

Cheile raman in `secrete/` (gitignored). Task-urile se pot rula de cate ori vrei.
`espflash erase-flash` sterge ambele chei de pe ESP: ruleaza-le din nou.

## Schimbari de la distanta

Placa se uita **doar la pornire** in ultimul release de pe GitHub. Deci: publici,
apoi cineva o scoate din priza si o baga la loc.

### Cod nou (OTA)

```sh
git switch -c ce-fac
# commit-uri
gh pr create --fill
```

PR-ul se merge-uieste singur (squash) cand trece CI, iar branch-ul e sters dupa ce
reuseste si release-ul. Un draft asteapta. PR-urile care schimba `.github/workflows`
le merge-uiesti tu (`gh pr merge --squash --auto`): token-ul din Actions n-are voie.

`main` e protejat
La merge, workflow-ul `release` publica firmware-ul, cu config-ul din release-ul anterior. Versiunea e numarul de commituri de pe `main`.

- se instaleaza doar o versiune mai mare, semnata cu cheia din `secrete/`
- un release din aceleasi surse ca ce ruleaza deja e sarit (`mise run sursa`, publicat
  ca `sursa.bin`): ce ai pus pe USB nu se mai descarca o data dupa push si merge
- versiunea unui build local e a commit-ului de pe `main` din care pleci
- **proba**: firmware-ul nou e confirmat abia dupa 10 minute de mers si dupa ce a
  ajuns la un release semnat. Pana atunci orice restart (panic, watchdawg, priza
  scoasa) readuce firmware-ul vechi; la fel daca in 30 de minute nu a reusit
- dupa confirmare, 3 caderi la rand (fara 10 minute de mers intre ele) readuc tot
  imaginea cealalta
- o versiune care a esuat de 3 ori e sarita
- vine "Am instalat firmware nou" cand trece proba
- ca sa revii de la o versiune proasta: `git revert`, PR, merge

Un release se reconstruieste bit cu bit din tag: `mise run reproduce v<N>`.

### Doar config (parola / retea / topic / DSN)

Nu e nevoie de commit:

1. Schimbi secretul in GitHub: `SSID`, `PASSWORD`, `NTFY_TOPIC_URL` sau `SENTRY_DSN`.
2. `gh workflow run config` (sau Actions -> `config` -> Run workflow). Inlocuieste
   doar `config.bin` din release-ul curent.
3. Repornesti placa. Vine "Am primit config nou" (pe topicul vechi).
4. **Abia acum** schimbi parola in router. Placa tine si reteaua veche, si pe cea noua.

Daca parola s-a schimbat inainte ca placa sa ia config-ul, nu mai are cum sa-l
descarce: trebuie USB. `mise run config` suprascrie secretele din GitHub cu ce e in
`.env`, asa ca tine `.env` la zi inainte sa-l rulezi.

Release-urile sunt publice: config-ul e criptat, firmware-ul nu contine secrete.
TLS nu verifica certificatul, doar semnaturile conteaza: cineva din mijloc poate
bloca un update, nu il poate falsifica. Din acelasi motiv poate vedea ce trimite
placa la Sentry.
Like who cares

## Telemetrie (Sentry)

Activa doar daca exista `SENTRY_DSN` in config.

- **crash-uri**, inclusiv resetari de watchdawg, cu versiunea care a picat si ultimele linii de log dinainte
- **erori**: fiecare `log::error!` (repetitiile o singura data, max 5 incercari intre doua pulsuri)
- **puls**: un check-in la 4 ore (`PULS_ORE` in `src/telemetrie.rs`). Sentry anunta cand lipseste.
- **sesiuni**: trimise odata cu pulsul si crash-urile, fara cereri in plus. Din ele ies
  *adoption* si *crash free rate* in Releases. Adoption e pe ultimele 24h, deci arata
  versiunea noua dupa ce placa a repornit.

Backtrace-urile apar cu functie, fisier si linie: CI-ul urca `firmware.elf` in Sentry
(secretul `SENTRY_AUTH_TOKEN`, un Organization Token; variabilele `SENTRY_ORG` si
`SENTRY_PROJECT`). Pentru un build facut local:

```sh
sentry debug-file upload --org viktorashi --project doamna-scufi-monitor \
  target/xtensa-esp32-none-elf/release/doamna-scufileasa-proiect-esp32
```

Placa identifica build-ul dupa primii 4 KiB de cod, la fel ca `sentry-cli`; doua
versiuni identice acolo s-ar decoda cu simbolurile ultimei urcate.

### Watchdawgs si crash-uri

| watchdawg | prinde | dupa |
| --- | --- | --- |
| task (TIMG0) | executorul blocat (bucla, apel blocant) | 10 s |
| intreruperi (TIMG1) | intreruperi mascate sau blocate | 2 s |
| RTC | orice altceva, inclusiv la pornire | 30 s |

La urmatoarea pornire apare un raport cu versiunea care a picat. Adresele din backtrace
se decodeaza cu `firmware.elf` din release-ul **acelei** versiuni:

```sh
gh release download v<N> -p firmware.elf
xtensa-esp32-elf-addr2line -pfiaC -e firmware.elf 0x4011...
```

Limitation: Un task care doar asteapta la nesfarsit (deadlock) nu e detectat: executorul merge.

### Placa noua / test pe placa

Bagi placa pe USB si:

```sh
cargo test-esp #headless
```

Daca sunt mai multe placi conectate, alege cu `ESPFLASH_PORT=/dev/ttyUSB1`.

Nu verifica butonul si presul apasate de un om.

Ca sa verifici ca un update prost chiar se intoarce (nu publica nimic):

```sh
tests/revenire.sh            # un update care crapa, ~5 minute
tests/revenire.sh confirma   # un update bun trece proba, ~15 minute
```

### Boardul de l-am luat eu in sine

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
