use alloc::{boxed::Box, vec};

use embassy_net::{
    Stack,
    dns::DnsSocket,
    tcp::client::{TcpClient, TcpClientState},
};
use embassy_time::{Duration, with_timeout};
use embedded_io_async::Read;
use esp_bootloader_esp_idf::partitions;
use esp_hal::rng::Rng;
use heapless::String;
use reqwless::{
    client::{HttpClient, TlsConfig, TlsVerify},
    request::{Method, RequestBuilder},
};

use crate::sentry::data_iso;

const TIMEOUT: Duration = Duration::from_secs(60);
// github.com/latest -> github.com/<tag> -> the asset host.
const REDIRECTARI_MAX: usize = 4;
// A TLS record can be 16 KiB.
const TLS_CITIRE: usize = 16 * 1024 + 256;
const TLS_SCRIERE: usize = 4096;
// GitHub sends several KiB of response headers, and signed asset URLs near 1 KiB.
const ANTET: usize = 12 * 1024;
type Adresa = String<1536>;

pub enum Eroare {
    Timeout,
    Retea(reqwless::Error),
    Status(u16),
    Redirectare,
    Flash,
    /// The caller refused the data.
    Refuzat,
}

impl From<partitions::Error> for Eroare {
    fn from(_: partitions::Error) -> Self {
        Self::Flash
    }
}

impl core::fmt::Display for Eroare {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Timeout => write!(f, "timeout"),
            Self::Retea(error) => write!(f, "{error:?}"),
            Self::Status(code) => write!(f, "HTTP {code}"),
            Self::Redirectare => write!(f, "bad or too many redirects"),
            Self::Flash => write!(f, "flash access failed"),
            Self::Refuzat => write!(f, "data refused"),
        }
    }
}

struct Buffere {
    tls_citire: Box<[u8]>,
    tls_scriere: Box<[u8]>,
    antet: Box<[u8]>,
    bucata: [u8; 1024],
    adresa: Adresa,
    tcp: Box<TcpClientState<1, 1024, 4096>>,
}

fn data_raspuns<'a>(
    mut antete: impl Iterator<Item = (&'a str, &'a [u8])>,
) -> Option<heapless::String<20>> {
    let (_, data) = antete.find(|(nume, _)| nume.eq_ignore_ascii_case("Date"))?;
    data_iso(core::str::from_utf8(data).ok()?)
}

/// HTTPS without certificate checks: everything downloaded is verified against
/// our own signature, so TLS only has to get the bytes here. Someone in the
/// middle can block updates, not forge them.
pub struct Descarcator {
    stack: Stack<'static>,
    buffere: Buffere,
    /// From the last reply, see `sentry::data_iso`.
    pub data: Option<heapless::String<20>>,
}

impl Descarcator {
    /// The buffers live on the heap, freed once the updater is done. As statics
    /// they shrank the main stack enough for sending a notification to overflow
    /// it into the Wi-Fi driver's globals.
    pub fn new(stack: Stack<'static>) -> Self {
        let buffere = Buffere {
            tls_citire: vec![0; TLS_CITIRE].into_boxed_slice(),
            tls_scriere: vec![0; TLS_SCRIERE].into_boxed_slice(),
            antet: vec![0; ANTET].into_boxed_slice(),
            bucata: [0; 1024],
            adresa: String::new(),
            tcp: Box::new(TcpClientState::new()),
        };
        Self {
            stack,
            buffere,
            data: None,
        }
    }

    pub async fn asteapta_reteaua(&self) {
        self.stack.wait_config_up().await;
    }

    pub async fn posteaza(&mut self, url: &str, auth: &str, corp: &[u8]) -> Result<(), Eroare> {
        let Buffere {
            tls_citire,
            tls_scriere,
            antet,
            tcp,
            ..
        } = &mut self.buffere;
        let tcp = TcpClient::new(self.stack, tcp);
        let dns = DnsSocket::new(self.stack);
        let rng = Rng::new();
        let seed = (u64::from(rng.random()) << 32) | u64::from(rng.random());
        let tls = TlsConfig::new(seed, tls_citire, tls_scriere, TlsVerify::None);
        let mut client = HttpClient::new_with_tls(&tcp, &dns, tls);
        let headers = [("X-Sentry-Auth", auth), ("User-Agent", "doamna-scufi")];

        with_timeout(TIMEOUT, async {
            let mut request = client
                .request(Method::POST, url)
                .await
                .map_err(Eroare::Retea)?
                .headers(&headers)
                .body(corp);
            let response = request.send(antet).await.map_err(Eroare::Retea)?;
            self.data = data_raspuns(response.headers()).or(self.data.take());
            if response.status.is_successful() {
                Ok(())
            } else {
                Err(Eroare::Status(response.status.0))
            }
        })
        .await
        .map_err(|_| Eroare::Timeout)?
    }

    /// GET `url`, following redirects, and hand the body over in chunks.
    pub async fn descarca(
        &mut self,
        url: &str,
        mut primeste: impl AsyncFnMut(&[u8]) -> Result<(), Eroare>,
    ) -> Result<(), Eroare> {
        let Buffere {
            tls_citire,
            tls_scriere,
            antet,
            bucata,
            adresa,
            tcp,
        } = &mut self.buffere;
        adresa.clear();
        adresa.push_str(url).map_err(|_| Eroare::Redirectare)?;

        for _ in 0..REDIRECTARI_MAX {
            let tcp = TcpClient::new(self.stack, tcp);
            let dns = DnsSocket::new(self.stack);
            let rng = Rng::new();
            let seed = (u64::from(rng.random()) << 32) | u64::from(rng.random());
            let tls = TlsConfig::new(seed, tls_citire, tls_scriere, TlsVerify::None);
            let mut client = HttpClient::new_with_tls(&tcp, &dns, tls);

            let mut urmatoarea = Adresa::new();
            {
                let mut request = with_timeout(TIMEOUT, client.request(Method::GET, adresa))
                    .await
                    .map_err(|_| Eroare::Timeout)?
                    .map_err(Eroare::Retea)?
                    .headers(&[("User-Agent", "doamna-scufi")]);
                let response = with_timeout(TIMEOUT, request.send(antet))
                    .await
                    .map_err(|_| Eroare::Timeout)?
                    .map_err(Eroare::Retea)?;
                self.data = data_raspuns(response.headers()).or(self.data.take());

                if response.status.is_redirection() {
                    let locatie = response
                        .headers()
                        .find(|(name, _)| name.eq_ignore_ascii_case("Location"))
                        .and_then(|(_, value)| core::str::from_utf8(value).ok())
                        .ok_or(Eroare::Redirectare)?;
                    urmatoarea
                        .push_str(locatie)
                        .map_err(|_| Eroare::Redirectare)?;
                } else if !response.status.is_successful() {
                    return Err(Eroare::Status(response.status.0));
                } else {
                    let mut body = response.body().reader();
                    loop {
                        let n = with_timeout(TIMEOUT, body.read(bucata))
                            .await
                            .map_err(|_| Eroare::Timeout)?
                            .map_err(Eroare::Retea)?;
                        if n == 0 {
                            return Ok(());
                        }
                        primeste(&bucata[..n]).await?;
                    }
                }
            }
            *adresa = urmatoarea;
        }
        Err(Eroare::Redirectare)
    }
}
