//! GitHub APIクライアント(Swift版の `GitHubClient`)。通信は `HttpTransport`、トークンは `TokenSource` に任せる。

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use serde::de::DeserializeOwned;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use url::Url;

use super::decode::{Envelope, SearchResult, ViewerData};
use super::transport::{HttpMethod, HttpRequest, HttpResponse, HttpTransport};
use super::{GitHubClientError, GitHubFetching, QueryFetchResult, TokenError};
use crate::hosts::GitHubEndpoint;
use crate::queries::QueryConfig;

/// リクエストに付けるトークンの取得元。Swift版の `token: () async throws -> String` に相当する
#[async_trait]
pub trait TokenSource: Send + Sync {
    async fn token(&self) -> Result<String, TokenError>;
}

pub struct GitHubClient {
    endpoint: GitHubEndpoint,
    transport: Arc<dyn HttpTransport>,
    token: Arc<dyn TokenSource>,
}

impl GitHubClient {
    pub fn new(
        endpoint: GitHubEndpoint,
        transport: Arc<dyn HttpTransport>,
        token: Arc<dyn TokenSource>,
    ) -> Self {
        Self {
            endpoint,
            transport,
            token,
        }
    }

    // MARK: - Shared plumbing

    /// 2xx/304は通し、それ以外は `GitHubClientError` に変換する
    /// (既読化APIは205/202を返すため2xx全般を成功とみなす)。
    pub(crate) fn check_status(response: &HttpResponse) -> Result<(), GitHubClientError> {
        match response.status {
            200..=299 | 304 => Ok(()),
            401 => Err(GitHubClientError::Unauthorized),
            403 | 429 => {
                let reset_at = response
                    .header("X-RateLimit-Reset")
                    .and_then(|value| value.parse::<f64>().ok())
                    .and_then(crate::date::from_unix_seconds);
                Err(GitHubClientError::RateLimited { reset_at })
            }
            status => Err(GitHubClientError::Http { status }),
        }
    }

    pub(crate) async fn authorized_request(
        &self,
        url: Url,
    ) -> Result<HttpRequest, GitHubClientError> {
        let token = self.token.token().await.map_err(GitHubClientError::Token)?;
        Ok(HttpRequest {
            method: HttpMethod::Get,
            url,
            headers: vec![("Authorization".to_owned(), format!("Bearer {token}"))],
            body: None,
        })
    }

    // MARK: - GraphQL

    async fn post_graphql(
        &self,
        query: &str,
        variables: Option<Variables>,
    ) -> Result<Vec<u8>, GitHubClientError> {
        let mut request = self
            .authorized_request(self.endpoint.graphql_url.clone())
            .await?;
        request.method = HttpMethod::Post;
        request
            .headers
            .push(("Content-Type".to_owned(), "application/json".to_owned()));
        request.body = Some(graphql_body(query, variables));
        let response = self
            .transport
            .send(request)
            .await
            .map_err(|error| GitHubClientError::Transport(error.0))?;
        Self::check_status(&response)?;
        Ok(response.body)
    }
}

#[async_trait]
impl GitHubFetching for GitHubClient {
    async fn viewer_login(&self) -> Result<String, GitHubClientError> {
        let data = self
            .post_graphql("query { viewer { login } }", None)
            .await?;
        let envelope: Envelope<ViewerData> = decode(&data)?;
        match envelope.data {
            Some(data) => Ok(data.viewer.login),
            None => Err(GitHubClientError::GraphQl(envelope.error_messages())),
        }
    }

    /// ユーザー定義クエリをエイリアス q0..qN + variables で1リクエストに束ねて取得する。
    /// GraphQL部分エラーは path のエイリアス名で該当クエリに対応付ける。
    async fn fetch_queries(
        &self,
        configs: &[QueryConfig],
    ) -> Result<Vec<QueryFetchResult>, GitHubClientError> {
        if configs.is_empty() {
            return Ok(Vec::new());
        }

        let variables = Variables(
            configs
                .iter()
                .enumerate()
                .map(|(index, config)| (alias(index), config.search_query.clone()))
                .collect(),
        );
        let data = self
            .post_graphql(&search_document(configs.len()), Some(variables))
            .await?;
        let envelope: Envelope<HashMap<String, Option<SearchResult>>> = decode(&data)?;
        let Some(results) = &envelope.data else {
            return Err(GitHubClientError::GraphQl(envelope.error_messages()));
        };

        Ok((0..configs.len())
            .map(|index| {
                let alias = alias(index);
                if let Some(Some(result)) = results.get(&alias) {
                    return QueryFetchResult {
                        items: Some(result.work_items()),
                        error_message: None,
                    };
                }
                let message = envelope
                    .errors
                    .iter()
                    .flatten()
                    .find(|error| error.path_head() == Some(alias.as_str()))
                    .map(|error| error.message.clone())
                    .or_else(|| envelope.error_messages().into_iter().next());
                QueryFetchResult {
                    items: None,
                    error_message: message,
                }
            })
            .collect())
    }
}

fn alias(index: usize) -> String {
    format!("q{index}")
}

/// レスポンスの読み取りの失敗(Swift版では `DecodingError`)は通信の失敗として扱う
fn decode<T: DeserializeOwned>(data: &[u8]) -> Result<T, GitHubClientError> {
    serde_json::from_slice(data).map_err(|error| {
        GitHubClientError::Transport(format!("レスポンスを読み取れません: {error}"))
    })
}

/// The search GraphQL document. It bundles a per-query alias and the variables `$q0`.. into one document.
/// The API's behaviour and rate-limit cost depend on the document, so keep it byte-for-byte identical to the Swift app's (`search_document_matches_the_swift_document`).
/// Comments come from two streams, `comments(last: 1)` and `reviews(last: 1)`. On GitHub, conversation comments (IssueComment) and reviews (PullRequestReview)
/// are separate models, and a review body or an inline reply does not appear among the conversation comments. Inline review threads are not covered:
/// fetching only a few cannot find the latest reply, so they are left out on purpose.
fn search_document(count: usize) -> String {
    let variable_definitions = (0..count)
        .map(|index| format!("${}: String!", alias(index)))
        .collect::<Vec<_>>()
        .join(", ");
    let fields = (0..count)
        .map(|index| {
            let alias = alias(index);
            format!("  {alias}: search(query: ${alias}, type: ISSUE, first: 30) {{ nodes {{ __typename ...prFields ...issueFields }} }}")
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("query({variable_definitions}) {{\n{fields}\n}}\n{FRAGMENTS}")
}

const FRAGMENTS: &str = r"fragment commentFields on Comment {
  id bodyText viewerDidAuthor createdAt
  author { login }
}
fragment prFields on PullRequest {
  id title url number updatedAt isDraft
  repository { nameWithOwner }
  labels(first: 10) { nodes { name color } }
  reviewDecision
  reviewRequests(first: 10) { nodes { requestedReviewer {
    ... on User { login avatarUrl }
    ... on Team { name }
  } } }
  latestOpinionatedReviews(first: 10) { nodes { state author { login avatarUrl } } }
  commits(last: 1) { nodes { commit { statusCheckRollup {
    state
    contexts(first: 100) {
      totalCount
      nodes {
        __typename
        ... on CheckRun {
          name status conclusion startedAt detailsUrl
          checkSuite { workflowRun { workflow { name } } }
        }
        ... on StatusContext { context state createdAt targetUrl }
      }
    }
  } } } }
  comments(last: 1) { nodes { ...commentFields url } }
  reviews(last: 1) { nodes {
    ...commentFields url state
    comments(last: 1) { nodes { bodyText url author { login } } }
  } }
}
fragment issueFields on Issue {
  id title url number updatedAt
  repository { nameWithOwner }
  labels(first: 10) { nodes { name color } }
  comments(last: 1) { nodes { ...commentFields url } }
}";

/// GraphQLの変数。キーの順序(q0, q1, ...)を保ってJSONオブジェクトにする
struct Variables(Vec<(String, String)>);

impl Serialize for Variables {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, value) in &self.0 {
            map.serialize_entry(key, value)?;
        }
        map.end()
    }
}

/// リクエスト本文。変数がない場合は `variables` キーごと省略する(Swiftの合成Encodable)
#[derive(Serialize)]
struct GraphQlBody<'a> {
    query: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    variables: Option<Variables>,
}

fn graphql_body(query: &str, variables: Option<Variables>) -> Vec<u8> {
    serde_json::to_vec(&GraphQlBody { query, variables })
        .unwrap_or_else(|_| unreachable!("文字列だけの本文は常にJSONにできる"))
}

#[cfg(test)]
mod tests;
