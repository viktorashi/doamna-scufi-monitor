//! Sentry envelopes, written by hand: there is no SDK for this target. Kept free
//! of hardware so the host tests cover it.

use core::fmt::{self, Write};

/// Where the linker puts the firmware image; Sentry counts addresses from here.
const IMAGINE: u32 = 0x3f40_0020;

/// `https://KEY@HOST/PROJECT`
pub struct Dsn<'a> {
    pub cheie: &'a str,
    host: &'a str,
    proiect: &'a str,
}

impl<'a> Dsn<'a> {
    pub fn parse(dsn: &'a str) -> Option<Self> {
        let (cheie, rest) = dsn.strip_prefix("https://")?.split_once('@')?;
        let (host, proiect) = rest.split_once('/')?;
        let ok = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_graphic() && c != b'/');
        (ok(cheie) && ok(host) && ok(proiect)).then_some(Self {
            cheie,
            host,
            proiect,
        })
    }

    pub fn adresa(&self, out: &mut impl Write) -> fmt::Result {
        write!(out, "https://{}/api/{}/envelope/", self.host, self.proiect)
    }
}

pub struct Context<'a> {
    pub placa: &'a str,
    pub versiune: u32,
    pub uptime_s: u64,
    pub heap_liber: usize,
    /// The time, as last heard from a server: the board has no clock.
    pub pornit: Option<&'a str>,
}

/// `Wed, 30 Dec 2026 23:08:37 GMT`, as in an HTTP `Date` header, to RFC 3339.
pub fn data_iso(data: &str) -> Option<heapless::String<20>> {
    let mut parti = data.split_ascii_whitespace().skip(1);
    let (zi, luna, an, ora) = (parti.next()?, parti.next()?, parti.next()?, parti.next()?);
    let luna = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|&nume| nume == luna)?
        + 1;
    let mut iso = heapless::String::new();
    write!(iso, "{an}-{luna:02}-{zi}T{ora}Z").ok()?;
    Some(iso)
}

/// What release adoption and the crash free rate are counted from. Sent along
/// with something else, never on its own. Nothing without a known time.
fn sesiune(
    out: &mut impl Write,
    id: &str,
    context: &Context,
    versiune: u32,
    crash: bool,
) -> fmt::Result {
    let Some(pornit) = context.pornit else {
        return Ok(());
    };
    let (stare, erori) = if crash { ("crashed", 1) } else { ("exited", 0) };
    write!(
        out,
        "{{\"type\":\"session\"}}\n\
         {{\"sid\":\"{id}\",\"did\":\"{}\",\"init\":true,\"started\":\"{pornit}\",\
         \"status\":\"{stare}\",\"errors\":{erori},\
         \"attrs\":{{\"release\":\"fw@{versiune}\",\"environment\":\"field\"}}}}\n",
        context.placa
    )
}

/// JSON string contents, without the quotes.
struct Json<'a, W: Write>(&'a mut W);

impl<W: Write> Write for Json<'_, W> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        text.chars().try_for_each(|c| match c {
            '"' | '\\' => write!(self.0, "\\{c}"),
            c if c < ' ' => write!(self.0, "\\u{:04x}", c as u32),
            c => self.0.write_char(c),
        })
    }
}

fn text(out: &mut impl Write, valoare: &str) -> fmt::Result {
    out.write_char('"')?;
    Json(out).write_str(valoare)?;
    out.write_char('"')
}

/// The debug id `sentry-cli` gives an ELF without a build id: its first 4 KiB of
/// code folded into 16 bytes.
pub struct IdDepanare([u8; 16]);

impl IdDepanare {
    pub fn din_cod(cod: impl Iterator<Item = u8>) -> Self {
        let mut id = [0; 16];
        for (i, byte) in cod.take(4096).enumerate() {
            id[i % 16] ^= byte;
        }
        Self(id)
    }
}

impl fmt::Display for IdDepanare {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The first three UUID fields are little endian.
        for (i, j) in [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15]
            .into_iter()
            .enumerate()
        {
            if matches!(i, 4 | 6 | 8 | 10) {
                f.write_char('-')?;
            }
            write!(f, "{:02x}", self.0[j])?;
        }
        Ok(())
    }
}

fn antet(out: &mut impl Write, id: &str, context: &Context, versiune: u32) -> fmt::Result {
    write!(
        out,
        "{{\"event_id\":\"{id}\"}}\n{{\"type\":\"event\"}}\n\
         {{\"event_id\":\"{id}\",\"platform\":\"native\",\"environment\":\"field\",\
         \"release\":\"fw@{versiune}\",\"tags\":{{\"placa\":\"{}\"}},\
         \"extra\":{{\"uptime_s\":{},\"heap_liber\":{}}}",
        context.placa, context.uptime_s, context.heap_liber
    )
}

fn urme(out: &mut impl Write, linii: &str) -> fmt::Result {
    out.write_str(",\"breadcrumbs\":{\"values\":[")?;
    for (i, linie) in linii.lines().enumerate() {
        out.write_str(if i == 0 {
            "{\"message\":"
        } else {
            ",{\"message\":"
        })?;
        text(out, linie)?;
        out.write_char('}')?;
    }
    out.write_str("]}}\n")
}

pub fn eroare(out: &mut impl Write, id: &str, context: &Context, mesaj: &str) -> fmt::Result {
    antet(out, id, context, context.versiune)?;
    out.write_str(",\"level\":\"error\",\"message\":{\"formatted\":")?;
    text(out, mesaj)?;
    out.write_str("}}\n")
}

/// `raport` is what the panic handler left: `fw N img ID backtrace: 0x..` and the
/// panic message, or one line about a watchdawg reset.
pub fn crash(
    out: &mut impl Write,
    id: &str,
    context: &Context,
    raport: &str,
    inainte: &str,
) -> fmt::Result {
    let (prima, rest) = raport.split_once('\n').unwrap_or((raport, ""));
    let (versiune, prima) = prima
        .strip_prefix("fw ")
        .and_then(|r| r.split_once(' '))
        .and_then(|(v, r)| Some((v.parse().ok()?, r)))
        .unwrap_or((context.versiune, prima));
    let (imagine, prima) = prima
        .strip_prefix("img ")
        .and_then(|r| r.split_once(' '))
        .unwrap_or(("", prima));
    let (adrese, motiv) = match prima.strip_prefix("backtrace:") {
        Some(adrese) => (adrese, rest),
        None => ("", prima),
    };

    antet(out, id, context, versiune)?;
    out.write_str(",\"level\":\"fatal\",\"fingerprint\":[\"crash\",")?;
    text(out, motiv)?;
    out.write_char(']')?;
    if !imagine.is_empty() {
        out.write_str(",\"debug_meta\":{\"images\":[{\"type\":\"elf\",\"debug_id\":")?;
        text(out, imagine)?;
        write!(
            out,
            ",\"image_addr\":\"{IMAGINE:#x}\",\"image_size\":{}}}]}}",
            0x4020_0000 - IMAGINE
        )?;
    }
    out.write_str(",\"exception\":{\"values\":[{\"type\":\"Crash\",\"value\":")?;
    text(out, motiv)?;
    if !adrese.trim().is_empty() {
        // Sentry wants the oldest frame first.
        out.write_str(",\"stacktrace\":{\"frames\":[")?;
        for (i, adresa) in adrese.split_whitespace().rev().enumerate() {
            let virgula = if i == 0 { "" } else { "," };
            write!(out, "{virgula}{{\"instruction_addr\":")?;
            text(out, adresa)?;
            out.write_char('}')?;
        }
        out.write_str("]}")?;
    }
    out.write_str("}]}")?;
    urme(out, inainte)?;
    sesiune(out, id, context, versiune, true)
}

/// A cron check-in. It also creates or updates the monitor, so Sentry alerts when
/// the board stays silent for longer than the interval.
pub fn puls(out: &mut impl Write, id: &str, context: &Context, ore: u64) -> fmt::Result {
    let placa = context.placa;
    write!(
        out,
        "{{}}\n{{\"type\":\"check_in\"}}\n\
         {{\"check_in_id\":\"{id}\",\"monitor_slug\":\"placa-{placa}\",\"status\":\"ok\",\
         \"environment\":\"field\",\"monitor_config\":{{\"schedule\":\
         {{\"type\":\"interval\",\"value\":{ore},\"unit\":\"hour\"}},\"checkin_margin\":30}}}}\n"
    )?;
    sesiune(out, id, context, context.versiune, false)
}
