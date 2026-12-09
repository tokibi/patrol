//! HTTP通信の抽象。コアは通信しない(Swift版でURLSessionを直接使っていた箇所)ため、
//! `GitHubClient` はこのtraitだけに依存する。実際の通信はシェルが実装する(reqwestなど)。
//! テストでは、Swift版がURLProtocolでスタブしていたレスポンスをテストダブルで返す。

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
    /// 設定した順。名前の大文字小文字は呼び出し側が決めた綴りのまま
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

impl HttpRequest {
    /// ヘッダーの値(名前の大文字小文字は区別しない)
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
    /// ヘッダーの値(名前の大文字小文字は区別しない。`HTTPURLResponse.value(forHTTPHeaderField:)` と同じ)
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

/// 通信自体の失敗(接続できない、タイムアウトなど)。Swift版の `URLError` に相当する。
/// HTTPのステータスが成功でなくても、レスポンスが返っていればこれではない
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError(pub String);

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// リクエストを1回送り、ステータス・ヘッダー・本文をそのまま返す。
/// リダイレクトの追従やタイムアウトなどは実装側が決める。ステータスの判定はここではしない
#[async_trait]
pub trait HttpTransport: Send + Sync {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError>;
}

#[cfg(test)]
pub(crate) mod test_double {
    use std::sync::Mutex;

    use super::{async_trait, HttpRequest, HttpResponse, HttpTransport, TransportError};

    type Handler = Box<dyn Fn(&HttpRequest) -> Result<HttpResponse, TransportError> + Send + Sync>;

    /// Swift版のStubURLProtocol。リクエストごとにハンドラが返したレスポンスを返し、受け取ったリクエストを記録する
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

        /// 常に同じステータスと本文を返す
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
