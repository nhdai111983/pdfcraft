//! A timestamp server (RFC 3161 over HTTP, §3.4). It is sent the hash of the signature and
//! nothing of the document.

use std::time::Duration;

use pdfcraft_sign::{SignError, TimestampAuthority};

/// The whole exchange: the window waits for it.
const TIMEOUT: Duration = Duration::from_secs(15);
const CONNECT: Duration = Duration::from_secs(8);
/// A token with its certificates takes 4 to 8 KiB.
const MAX_ANSWER: u64 = 1024 * 1024;

/// The server at an address.
#[derive(Debug)]
pub struct Server {
    url: String,
    agent: ureq::Agent,
}

impl Server {
    /// The server at `url` (http or https: the token is signed, so plain http is usual).
    pub fn new(url: &str) -> Result<Server, String> {
        let url = url.trim();
        let rest = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://"));
        if !rest.is_some_and(|r| !r.is_empty() && !r.starts_with('/')) || url.contains(char::is_whitespace) {
            return Err("the timestamp server's address must start with http:// or https://".into());
        }
        Ok(Server { url: url.to_owned(), agent: agent(3) })
    }
}

/// An HTTP client that gives up in good time.
pub(crate) fn agent(redirects: u32) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .timeout_connect(Some(CONNECT))
        .max_redirects(redirects)
        .http_status_as_error(false)
        .tls_config(tls)
        .build()
        .into()
}

fn failed(what: impl Into<String>) -> SignError {
    SignError::Crypto(what.into())
}

impl TimestampAuthority for Server {
    fn timestamp(&self, request: &[u8]) -> Result<Vec<u8>, SignError> {
        let mut answer = self
            .agent
            .post(&self.url)
            .header("content-type", "application/timestamp-query")
            .header("accept", "application/timestamp-reply")
            .send(request)
            .map_err(|e| failed(format!("the timestamp server didn't answer: {e}")))?;
        let status = answer.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(failed(format!("the timestamp server refused with code {status}")));
        }
        let body = answer
            .body_mut()
            .with_config()
            .limit(MAX_ANSWER)
            .read_to_vec()
            .map_err(|e| failed(format!("the timestamp server's answer broke off: {e}")))?;
        // A sign-in or error page instead of a token (DER: a SEQUENCE).
        if body.first() != Some(&0x30) {
            return Err(failed("this address isn't a timestamp server"));
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    use super::*;

    /// A server on this computer that answers one request, and gives back what it was sent.
    fn server(status: &str, body: &'static [u8]) -> (String, JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/tsa", listener.local_addr().unwrap());
        let head = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
        let seen = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let (mut got, mut buf) = (Vec::new(), [0u8; 4096]);
            while !got.ends_with(b"QUERY") {
                let n = s.read(&mut buf).unwrap();
                assert!(n > 0, "the request ended early");
                got.extend_from_slice(&buf[..n]);
            }
            s.write_all(head.as_bytes()).unwrap();
            s.write_all(body).unwrap();
            got
        });
        (url, seen)
    }

    #[test]
    fn the_query_is_posted_as_a_timestamp_query() {
        let (url, seen) = server("200 OK", b"\x30\x03abc");
        assert_eq!(Server::new(&url).unwrap().timestamp(b"QUERY").unwrap(), b"\x30\x03abc");
        let seen = String::from_utf8(seen.join().unwrap()).unwrap().to_ascii_lowercase();
        assert!(seen.starts_with("post /tsa ") && seen.contains("content-type: application/timestamp-query"), "{seen}");
    }

    #[test]
    fn a_refusal_a_web_page_and_no_server_are_told_apart() {
        let (url, _seen) = server("403 Forbidden", b"no");
        let said = Server::new(&url).unwrap().timestamp(b"QUERY").unwrap_err().to_string();
        assert!(said.contains("403"), "{said}");
        let (url, _seen) = server("200 OK", b"<html>");
        let said = Server::new(&url).unwrap().timestamp(b"QUERY").unwrap_err().to_string();
        assert!(said.contains("isn't a timestamp server"), "{said}");
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let said = Server::new(&format!("http://{free}")).unwrap().timestamp(b"QUERY").unwrap_err().to_string();
        assert!(said.contains("didn't answer"), "{said}");
    }

    #[test]
    fn an_address_that_isnt_one_is_refused_before_signing() {
        for wrong in ["", "tsa.example.com", "ftp://a", "http://", "https:///x", "http://a b"] {
            assert!(Server::new(wrong).is_err(), "{wrong}");
        }
        assert!(Server::new(" http://tsa.example.com ").is_ok());
    }
}
