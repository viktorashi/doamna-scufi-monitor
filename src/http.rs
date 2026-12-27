//! Small, plain-HTTP client over the Embassy network stack (no TLS).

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

#[derive(Debug)]
pub enum Error {
    Timeout,
    Request(reqwless::Error),
    Status(u16),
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

    /// POST bytes with caller-provided headers and require a 2xx response.
    pub async fn post(
        &self,
        url: &str,
        body: &[u8],
        headers: &[(&str, &str)],
    ) -> Result<(), Error> {
        with_timeout(Duration::from_secs(20), self.post_inner(url, body, headers))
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
            Err(Error::Status(response.status.0))
        }
    }
}
