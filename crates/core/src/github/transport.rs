//! An abstraction of HTTP communication. The core does not communicate (this is where the Swift version used URLSession directly), so
//! `GitHubClient` depends only on this trait. The shell implements the real communication (with reqwest, for example).
//! In tests, a test double returns the responses that the Swift version stubbed with URLProtocol.

use std::fmt;

use async_trait::async_trait;
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: HttpMethod,
    pub url: Url,
    /// In the order they were set. The case of a name stays as the caller spelled it
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

impl HttpRequest {
    /// The value of a header (the name is case-insensitive)
    pub fn header(&self, name: &str) -> Option<&str> {
        find_header(&self.headers, name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// The value of a header (the name is case-insensitive. The same as `HTTPURLResponse.value(forHTTPHeaderField:)`)
    pub fn header(&self, name: &str) -> Option<&str> {
        find_header(&self.headers, name)
    }
}

fn find_header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

/// A failure of the communication itself (cannot connect, timeout, and so on). Corresponds to `URLError` in the Swift version.
/// If a response came back, it is not this, even if the HTTP status is not a success
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError(pub String);

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Sends a request once, and returns the status, headers and body as they are.
/// Following redirects, timeouts and so on are decided by the implementation. It does not judge the status here
#[async_trait]
pub trait HttpTransport: Send + Sync {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError>;
}

#[cfg(test)]
pub(crate) mod test_double {
    use std::sync::Mutex;

    use super::{async_trait, HttpRequest, HttpResponse, HttpTransport, TransportError};

    type Handler = Box<dyn Fn(&HttpRequest) -> Result<HttpResponse, TransportError> + Send + Sync>;

    /// The Swift version's StubURLProtocol. Returns the response the handler returned for each request, and records the requests it received
    pub struct StubTransport {
        handler: Handler,
        requests: Mutex<Vec<HttpRequest>>,
    }

    impl StubTransport {
        pub fn new(
            handler: impl Fn(&HttpRequest) -> Result<HttpResponse, TransportError>
                + Send
                + Sync
                + 'static,
        ) -> Self {
            Self {
                handler: Box::new(handler),
                requests: Mutex::new(Vec::new()),
            }
        }

        /// Always returns the same status and body
        pub fn responding(status: u16, body: &str) -> Self {
            let body = body.as_bytes().to_vec();
            Self::new(move |_| Ok(response(status, &[], body.clone())))
        }

        pub fn requests(&self) -> Vec<HttpRequest> {
            self.requests.lock().unwrap().clone()
        }
    }

    pub fn response(status: u16, headers: &[(&str, &str)], body: Vec<u8>) -> HttpResponse {
        HttpResponse {
            status,
            headers: headers
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
            body,
        }
    }

    #[async_trait]
    impl HttpTransport for StubTransport {
        async fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
            let result = (self.handler)(&request);
            self.requests.lock().unwrap().push(request);
            result
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_double::response;
    use super::*;

    #[test]
    fn response_header_lookup_ignores_case() {
        let response = response(200, &[("X-RateLimit-Reset", "1")], Vec::new());

        assert_eq!(response.header("x-ratelimit-reset"), Some("1"));
        assert_eq!(response.header("X-RATELIMIT-RESET"), Some("1"));
        assert_eq!(response.header("X-RateLimit-Remaining"), None);
    }

    #[test]
    fn request_header_lookup_ignores_case() {
        let request = HttpRequest {
            method: HttpMethod::Get,
            url: Url::parse("https://api.github.com/").unwrap(),
            headers: vec![("Authorization".to_owned(), "Bearer t".to_owned())],
            body: None,
        };

        assert_eq!(request.header("authorization"), Some("Bearer t"));
        assert_eq!(request.header("Content-Type"), None);
    }

    #[test]
    fn transport_error_displays_its_message() {
        assert_eq!(TransportError("offline".to_owned()).to_string(), "offline");
    }
}
