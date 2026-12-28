//! Am pus pe HTTP normal (over the Embassy network stack) deocamdata intentionat ca sa nu mai umple stackul de TLS

use embassy_net::{
    Stack,
    dns::DnsSocket,
    tcp::client::{TcpClient, TcpClientState},
};
use embassy_time::{Duration, with_timeout};
use reqwless::{
    client::HttpClient,
    headers::ContentType,
    request::{Method, RequestBuilder},
};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const RETRY_AFTER_HEADER: &str = "Retry-After";

#[derive(Debug)]
pub enum Error {
    Timeout,
    Request(reqwless::Error),
    Status {
        code: u16,
        retry_after_seconds: Option<u64>,
    },
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Timeout => write!(f, "request timed out"),
            Self::Request(error) => write!(f, "request failed: {error:?}"),
            Self::Status { code, .. } => write!(f, "HTTP {code}"),
        }
    }
}

pub struct Client<'d> {
    stack: Stack<'d>,
    tcp_state: TcpClientState<1, 1024, 1024>,
}

impl<'d> Client<'d> {
    pub fn new(stack: Stack<'d>) -> Self {
        Self {
            stack,
            tcp_state: TcpClientState::new(),
        }
    }

    /// Fetch a response body into the supplied buffer, requiring HTTP 2xx.
    pub async fn get<'b>(&self, url: &str, buffer: &'b mut [u8]) -> Result<&'b [u8], Error> {
        with_timeout(REQUEST_TIMEOUT, self.get_inner(url, buffer))
            .await
            .map_err(|_| Error::Timeout)?
    }

    async fn get_inner<'b>(&self, url: &str, buffer: &'b mut [u8]) -> Result<&'b [u8], Error> {
        let tcp = TcpClient::new(self.stack, &self.tcp_state);
        let dns = DnsSocket::new(self.stack);
        let mut client = HttpClient::new(&tcp, &dns);
        let mut request = client
            .request(Method::GET, url)
            .await
            .map_err(Error::Request)?;
        let response = request.send(buffer).await.map_err(Error::Request)?;
        if !response.status.is_successful() {
            return Err(Error::Status {
                code: response.status.0,
                retry_after_seconds: None,
            });
        }
        response
            .body()
            .read_to_end()
            .await
            .map(|body| &*body)
            .map_err(Error::Request)
    }

    /// POST bytes with caller-provided headers and require a 2xx response.
    pub async fn post(
        &self,
        url: &str,
        body: &[u8],
        headers: &[(&str, &str)],
    ) -> Result<(), Error> {
        with_timeout(REQUEST_TIMEOUT, self.post_inner(url, body, headers))
            .await
            .map_err(|_| Error::Timeout)?
    }

    async fn post_inner(
        &self,
        url: &str,
        body: &[u8],
        headers: &[(&str, &str)],
    ) -> Result<(), Error> {
        let tcp = TcpClient::new(self.stack, &self.tcp_state);
        let dns = DnsSocket::new(self.stack);
        let mut client = HttpClient::new(&tcp, &dns);
        let mut response_buffer = [0; 1024];
        let mut request = client
            .request(Method::POST, url)
            .await
            .map_err(Error::Request)?
            .body(body)
            .content_type(ContentType::TextPlain)
            .headers(headers);
        let response = request
            .send(&mut response_buffer)
            .await
            .map_err(Error::Request)?;
        if response.status.is_successful() {
            Ok(())
        } else {
            let retry_after_seconds = response
                .headers()
                .find(|(name, _)| name.eq_ignore_ascii_case(RETRY_AFTER_HEADER))
                .and_then(|(_, value)| crate::retry_after::parse(value));
            Err(Error::Status {
                code: response.status.0,
                retry_after_seconds,
            })
        }
    }
}
