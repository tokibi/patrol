//! `HttpTransport` のreqwest実装。Swift版が `AppController` で組んでいたURLSessionと同じ設定にする。
use std::error::Error as _;
use std::time::Duration;

use async_trait::async_trait;
use patrol_core::github::transport::{
    HttpMethod, HttpRequest, HttpResponse, HttpTransport, TransportError,
};
use reqwest::redirect::Policy;

/// 表示の更新は全ホストの取得完了を待ってから行うため、VPN外のGHESなど到達不能なホストが
/// tick全体を長時間ブロックしないよう、タイムアウトをデフォルトより短くする(Swift版と同じ15秒)。
/// URLSessionの `timeoutIntervalForRequest` は「次のデータを待つ時間」のため、全体ではなく接続と読み取りに掛ける
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// 1リクエストの開始からレスポンス本文の読み終わりまでの上限。上の15秒は「次のデータを待つ時間」なので、
/// 少しずつ送り続けるサーバーに対しては効かず、1ホストの取得が終わらないと全ホストの更新が止まる。
/// GraphQLの1回の応答には十分な長さで、取得が終わらないホストだけを切り捨てる
const REQUEST_TOTAL_TIMEOUT: Duration = Duration::from_secs(60);

pub struct ReqwestTransport {
    client: reqwest::Client,
}

impl ReqwestTransport {
    /// `version` はアプリのバージョン(リリースではタグの値)。User-Agentに入れる。
    /// GitHubのAPIはUser-Agentのないリクエストを拒否する。URLSessionは自動で付けていたため、ここで付ける
    pub fn new(version: &str) -> Result<Self, TransportError> {
        Self::with_timeouts(version, REQUEST_TIMEOUT, REQUEST_TOTAL_TIMEOUT)
    }

    /// `idle` は接続と読み取りの待ち時間、`total` はリクエスト全体の上限
    fn with_timeouts(
        version: &str,
        idle: Duration,
        total: Duration,
    ) -> Result<Self, TransportError> {
        // cookieとキャッシュは、reqwestでは機能を有効にしない限り無い(URLSessionのephemeralと同じ)
        let client = reqwest::Client::builder()
            .user_agent(format!("Patrol/{version}"))
            .connect_timeout(idle)
            .read_timeout(idle)
            .timeout(total)
            // リダイレクトには追従しない。追従するとAuthorizationヘッダーごとリダイレクト先
            // (クロスオリジン含む)へ引き継がれうるため、ホストがトークンを外部へ流出させる経路になる。
            // GitHubのAPIエンドポイントは通常リダイレクトを返さないため、追従自体を拒否する
            // (3xxはそのままレスポンスとして返り、呼び出し側でエラーになる。Swift版のRedirectRefusingDelegateと同じ)
            .redirect(Policy::none())
            .build()
            .map_err(describe)?;
        Ok(Self { client })
    }
}

#[async_trait]
impl HttpTransport for ReqwestTransport {
    async fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        let method = match request.method {
            HttpMethod::Get => reqwest::Method::GET,
            HttpMethod::Post => reqwest::Method::POST,
        };
        let mut builder = self.client.request(method, request.url);
        for (name, value) in request.headers {
            builder = builder.header(name, value);
        }
        if let Some(body) = request.body {
            builder = builder.body(body);
        }
        let response = builder.send().await.map_err(describe)?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .map(|(name, value)| {
                (
                    name.as_str().to_owned(),
                    String::from_utf8_lossy(value.as_bytes()).into_owned(),
                )
            })
            .collect();
        let body = response.bytes().await.map_err(describe)?.to_vec();
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}

/// reqwestのエラーは原因が `source` に入っている("error sending request" だけでは何も分からない)ため、連ねて1つの文にする。
/// URLにはクエリなどが入りうるため、メッセージには含めない
fn describe(error: reqwest::Error) -> TransportError {
    let error = error.without_url();
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message.push_str(": ");
        message.push_str(&cause.to_string());
        source = cause.source();
    }
    TransportError(message)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use url::Url;

    use super::*;

    /// 受け取ったリクエスト(ヘッダー+本文)の文字列
    type Received = Arc<Mutex<Vec<String>>>;

    /// 127.0.0.1の一時ポートで待ち受け、リクエストごとに `respond` が返した生のHTTPレスポンスを返す。
    /// 接続は1リクエストごとに閉じる(`Connection: close`)
    async fn serve(respond: impl Fn() -> String + Send + Sync + 'static) -> (Url, Received) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
        let received: Received = Arc::default();
        let log = received.clone();
        let respond = Arc::new(respond);
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    return;
                };
                let (log, respond) = (log.clone(), respond.clone());
                tokio::spawn(async move {
                    let request = read_request(&mut socket).await;
                    log.lock().unwrap().push(request);
                    let _ = socket.write_all(respond().as_bytes()).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        (url, received)
    }

    /// ヘッダーの終わりと、`Content-Length` の分の本文まで読む
    async fn read_request(socket: &mut tokio::net::TcpStream) -> String {
        let mut data = Vec::new();
        let mut buffer = [0u8; 1024];
        loop {
            let read = socket.read(&mut buffer).await.unwrap_or(0);
            if read == 0 {
                break;
            }
            data.extend_from_slice(&buffer[..read]);
            let text = String::from_utf8_lossy(&data);
            if let Some((head, body)) = text.split_once("\r\n\r\n") {
                let length = head
                    .lines()
                    .find_map(|line| {
                        let (name, value) = line.split_once(':')?;
                        if name.eq_ignore_ascii_case("content-length") {
                            value.trim().parse::<usize>().ok()
                        } else {
                            None
                        }
                    })
                    .unwrap_or(0);
                if body.len() >= length {
                    break;
                }
            }
        }
        String::from_utf8_lossy(&data).into_owned()
    }

    fn get(url: &Url) -> HttpRequest {
        HttpRequest {
            method: HttpMethod::Get,
            url: url.clone(),
            headers: Vec::new(),
            body: None,
        }
    }

    fn ok(body: &str) -> String {
        format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    #[tokio::test]
    async fn a_redirect_is_returned_as_is_and_not_followed() {
        let (target, target_received) = serve(|| ok("moved here")).await;
        let location = target.to_string();
        let (url, received) = serve(move || {
            format!(
                "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
        })
        .await;
        let transport = ReqwestTransport::new("1.2.3").unwrap();

        let mut request = get(&url);
        request
            .headers
            .push(("Authorization".into(), "Bearer secret".into()));
        let response = transport.send(request).await.unwrap();

        assert_eq!(response.status, 302);
        assert_eq!(response.header("location"), Some(target.as_str()));
        assert_eq!(received.lock().unwrap().len(), 1);
        // リダイレクト先には、トークンどころかリクエスト自体が届かない
        assert!(target_received.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn headers_and_body_round_trip() {
        let (url, received) = serve(|| {
            "HTTP/1.1 201 Created\r\nX-RateLimit-Reset: 1700000000\r\nContent-Type: application/json\r\nContent-Length: 12\r\nConnection: close\r\n\r\n{\"ok\":true}\n"
                .to_owned()
        })
        .await;
        let transport = ReqwestTransport::new("1.2.3").unwrap();

        let response = transport
            .send(HttpRequest {
                method: HttpMethod::Post,
                url: url.join("graphql").unwrap(),
                headers: vec![
                    ("Authorization".into(), "Bearer abc".into()),
                    ("Content-Type".into(), "application/json".into()),
                ],
                body: Some(br#"{"query":"{ viewer { login } }"}"#.to_vec()),
            })
            .await
            .unwrap();

        assert_eq!(response.status, 201);
        assert_eq!(response.header("X-RateLimit-Reset"), Some("1700000000"));
        assert_eq!(response.body, b"{\"ok\":true}\n");
        let request = received.lock().unwrap()[0].to_lowercase();
        assert!(request.starts_with("post /graphql http/1.1"), "{request}");
        assert!(request.contains("authorization: bearer abc"), "{request}");
        assert!(
            request.contains("content-type: application/json"),
            "{request}"
        );
        assert!(request.contains("user-agent: patrol/1.2.3"), "{request}");
        assert!(
            request.ends_with(r#"{"query":"{ viewer { login } }"}"#),
            "{request}"
        );
    }

    #[tokio::test]
    async fn a_non_success_status_is_a_response_not_an_error() {
        let (url, _) = serve(|| {
            "HTTP/1.1 401 Unauthorized\r\nContent-Length: 3\r\nConnection: close\r\n\r\nbad"
                .to_owned()
        })
        .await;

        let response = ReqwestTransport::new("1.2.3")
            .unwrap()
            .send(get(&url))
            .await
            .unwrap();

        assert_eq!(response.status, 401);
        assert_eq!(response.body, b"bad");
    }

    #[tokio::test]
    async fn a_refused_connection_is_a_transport_error() {
        // 待ち受けを閉じたポートへ接続する
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
        drop(listener);

        let error = ReqwestTransport::new("1.2.3")
            .unwrap()
            .send(get(&url))
            .await
            .unwrap_err();

        // 原因まで連ねている
        assert!(error.0.contains(": "), "{error}");
        // URLはメッセージに含めない
        assert!(!error.0.contains("127.0.0.1"), "{error}");
    }

    #[tokio::test]
    async fn a_server_that_stops_answering_times_out() {
        // 接続を受けたまま何も返さない
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
        tokio::spawn(async move {
            let _held = listener.accept().await;
            tokio::time::sleep(Duration::from_secs(30)).await;
        });
        let transport = ReqwestTransport::with_timeouts(
            "1.2.3",
            Duration::from_millis(200),
            Duration::from_secs(30),
        )
        .unwrap();

        let error = transport.send(get(&url)).await.unwrap_err();

        assert!(error.0.to_lowercase().contains("timed out"), "{error}");
    }

    #[tokio::test]
    async fn a_server_that_drips_the_body_is_cut_off_at_the_total_timeout() {
        // 本文を1バイトずつ、待ち時間の上限より短い間隔で送り続ける(待ち時間のタイムアウトには掛からない)
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = Url::parse(&format!("http://{}/", listener.local_addr().unwrap())).unwrap();
        tokio::spawn(async move {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            read_request(&mut socket).await;
            let _ = socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n")
                .await;
            for _ in 0..1000 {
                if socket.write_all(b"x").await.is_err() {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        });
        let transport = ReqwestTransport::with_timeouts(
            "1.2.3",
            Duration::from_secs(5),
            Duration::from_millis(500),
        )
        .unwrap();
        let started = std::time::Instant::now();

        let error = transport.send(get(&url)).await.unwrap_err();

        assert!(error.0.to_lowercase().contains("timed out"), "{error}");
        // 本文を全部待てば50秒かかる
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
    }
}
