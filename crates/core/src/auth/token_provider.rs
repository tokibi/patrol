use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;

use super::command_runner::{CommandError, CommandRunner};
use crate::github::client::TokenSource;
use crate::github::{GitHubClientError, TokenError};
use crate::polling::TokenRefresher;

/// Holds the token from `gh auth token --hostname <host>` only in memory (per hostname).
pub struct TokenProvider {
    runner: Arc<dyn CommandRunner>,
    cached: Mutex<HashMap<String, String>>,
}

impl TokenProvider {
    pub fn new(runner: Arc<dyn CommandRunner>) -> Self {
        Self {
            runner,
            cached: Mutex::new(HashMap::new()),
        }
    }

    /// If `force_refresh` is false and there is a cache, returns it.
    /// The lock is not held across an `await` (as with the Swift actor, two concurrent calls can both run the command)
    pub async fn token(&self, hostname: &str, force_refresh: bool) -> Result<String, TokenError> {
        if !force_refresh {
            if let Some(cached) = self.lock_cache().get(hostname) {
                return Ok(cached.clone());
            }
        }

        let output = self
            .runner
            .run("gh", &["auth", "token", "--hostname", hostname])
            .await
            .map_err(|error| match error {
                CommandError::ExecutableNotFound => TokenError::GhNotInstalled,
                CommandError::Failed { stderr, .. } => TokenError::NotLoggedIn(stderr),
            })?;

        let token = output.trim();
        if token.is_empty() {
            return Err(TokenError::NotLoggedIn(
                "gh auth token returned no output".to_owned(),
            ));
        }
        self.lock_cache()
            .insert(hostname.to_owned(), token.to_owned());
        Ok(token.to_owned())
    }

    fn lock_cache(&self) -> std::sync::MutexGuard<'_, HashMap<String, String>> {
        // The cache update is a single insert, so a panic partway leaves no broken state
        self.cached.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A `TokenSource` that takes the token of one host from a `TokenProvider`.
/// Corresponds to `token: { try await tokenProvider.token(hostname: host.hostname) }` in the Swift version
pub struct HostTokenSource {
    provider: Arc<TokenProvider>,
    hostname: String,
}

impl HostTokenSource {
    pub fn new(provider: Arc<TokenProvider>, hostname: impl Into<String>) -> Self {
        Self {
            provider,
            hostname: hostname.into(),
        }
    }
}

#[async_trait]
impl TokenSource for HostTokenSource {
    async fn token(&self) -> Result<String, TokenError> {
        self.provider.token(&self.hostname, false).await
    }
}

/// Fetches the token of a host that returned 401 again from `gh auth token`.
/// Corresponds to `refreshToken: { try await tokenProvider.token(hostname:, forceRefresh: true) }` in the Swift version
#[async_trait]
impl TokenRefresher for TokenProvider {
    async fn refresh_token(&self, hostname: &str) -> Result<(), GitHubClientError> {
        self.token(hostname, true)
            .await
            .map(|_| ())
            .map_err(GitHubClientError::Token)
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;

    use super::*;
    use crate::auth::command_runner::test_double::{Call, FakeRunner};
    use crate::hosts::GitHubHost;

    fn provider(results: Vec<Result<String, CommandError>>) -> (Arc<FakeRunner>, TokenProvider) {
        let runner = Arc::new(FakeRunner::new(results));
        (runner.clone(), TokenProvider::new(runner))
    }

    fn ok(output: &str) -> Result<String, CommandError> {
        Ok(output.to_owned())
    }

    fn token(provider: &TokenProvider) -> Result<String, TokenError> {
        block_on(provider.token(GitHubHost::DOT_COM_HOSTNAME, false))
    }

    fn token_for(provider: &TokenProvider, hostname: &str) -> Result<String, TokenError> {
        block_on(provider.token(hostname, false))
    }

    #[test]
    fn returns_trimmed_token_and_caches_it() {
        let (runner, provider) = provider(vec![ok("  gho_abc123\n")]);

        let first = token(&provider);
        let second = token(&provider);

        assert_eq!(first.as_deref(), Ok("gho_abc123"));
        assert_eq!(second.as_deref(), Ok("gho_abc123"));
        assert_eq!(
            runner.calls(),
            vec![Call {
                executable: "gh".to_owned(),
                arguments: ["auth", "token", "--hostname", "github.com"]
                    .map(str::to_owned)
                    .to_vec(),
            }],
            "引数なしはgithub.comとして取得する"
        );
    }

    #[test]
    fn caches_tokens_per_hostname() {
        let (runner, provider) = provider(vec![ok("tok_com\n"), ok("tok_ghes\n")]);

        let dot_com = token(&provider);
        let ghes = token_for(&provider, "ghes.example.com");
        let dot_com_again = token(&provider);
        let ghes_again = token_for(&provider, "ghes.example.com");

        assert_eq!(dot_com.as_deref(), Ok("tok_com"));
        assert_eq!(ghes.as_deref(), Ok("tok_ghes"));
        assert_eq!(
            dot_com_again.as_deref(),
            Ok("tok_com"),
            "別ホストの取得でキャッシュが壊れない"
        );
        assert_eq!(ghes_again.as_deref(), Ok("tok_ghes"));
        let arguments: Vec<_> = runner.calls().into_iter().map(|c| c.arguments).collect();
        assert_eq!(
            arguments,
            vec![
                ["auth", "token", "--hostname", "github.com"].map(str::to_owned),
                ["auth", "token", "--hostname", "ghes.example.com"].map(str::to_owned),
            ]
        );
    }

    #[test]
    fn force_refresh_reruns_command() {
        let (runner, provider) = provider(vec![ok("tok1\n"), ok("tok2\n")]);

        let _ = token(&provider);
        let refreshed = block_on(provider.token(GitHubHost::DOT_COM_HOSTNAME, true));

        assert_eq!(refreshed.as_deref(), Ok("tok2"));
        assert_eq!(runner.calls().len(), 2);
        assert_eq!(
            token(&provider).as_deref(),
            Ok("tok2"),
            "更新したトークンがキャッシュされる"
        );
        assert_eq!(runner.calls().len(), 2);
    }

    #[test]
    fn force_refresh_only_invalidates_that_host() {
        let (runner, provider) =
            provider(vec![ok("tok_com\n"), ok("tok_ghes1\n"), ok("tok_ghes2\n")]);

        let _ = token(&provider);
        let _ = token_for(&provider, "ghes.example.com");
        let refreshed = block_on(provider.token("ghes.example.com", true));
        let dot_com = token(&provider);

        assert_eq!(refreshed.as_deref(), Ok("tok_ghes2"));
        assert_eq!(
            dot_com.as_deref(),
            Ok("tok_com"),
            "他ホストのforceRefreshはgithub.comのキャッシュに影響しない"
        );
        assert_eq!(runner.calls().len(), 3);
    }

    #[test]
    fn not_logged_in_host_does_not_affect_other_hosts() {
        let failure = CommandError::Failed {
            exit_code: 1,
            stderr: "not logged in to ghes.example.com".to_owned(),
        };
        let (_, provider) = provider(vec![ok("tok_com\n"), Err(failure)]);

        let dot_com = token(&provider);
        let ghes = token_for(&provider, "ghes.example.com");

        assert_eq!(
            ghes,
            Err(TokenError::NotLoggedIn(
                "not logged in to ghes.example.com".to_owned()
            ))
        );
        assert_eq!(dot_com.as_deref(), Ok("tok_com"));
        assert_eq!(
            token(&provider).as_deref(),
            Ok("tok_com"),
            "失敗した別ホストがgithub.comのキャッシュを壊さない"
        );
    }

    #[test]
    fn executable_not_found_maps_to_gh_not_installed() {
        let (_, provider) = provider(vec![Err(CommandError::ExecutableNotFound)]);

        assert_eq!(token(&provider), Err(TokenError::GhNotInstalled));
    }

    #[test]
    fn non_zero_exit_maps_to_not_logged_in_with_stderr() {
        let failure = CommandError::Failed {
            exit_code: 1,
            stderr: "not logged in to any hosts".to_owned(),
        };
        let (_, provider) = provider(vec![Err(failure)]);

        assert_eq!(
            token(&provider),
            Err(TokenError::NotLoggedIn(
                "not logged in to any hosts".to_owned()
            ))
        );
    }

    #[test]
    fn empty_output_maps_to_not_logged_in() {
        let (runner, provider) = provider(vec![ok("\n"), ok("tok\n")]);

        assert!(matches!(token(&provider), Err(TokenError::NotLoggedIn(_))));
        assert_eq!(
            token(&provider).as_deref(),
            Ok("tok"),
            "空の出力はキャッシュされず、次の呼び出しで取得し直す"
        );
        assert_eq!(runner.calls().len(), 2);
    }

    #[test]
    fn host_token_source_reads_the_token_of_its_host() {
        let (runner, provider) = provider(vec![ok("tok_ghes\n")]);
        let source = HostTokenSource::new(Arc::new(provider), "ghes.example.com");

        assert_eq!(block_on(source.token()).as_deref(), Ok("tok_ghes"));
        assert_eq!(block_on(source.token()).as_deref(), Ok("tok_ghes"));
        assert_eq!(
            runner.calls()[0].arguments,
            ["auth", "token", "--hostname", "ghes.example.com"].map(str::to_owned)
        );
        assert_eq!(runner.calls().len(), 1, "キャッシュを使う");
    }

    #[test]
    fn refresh_token_bypasses_the_cache_and_stores_the_new_token() {
        let (runner, provider) = provider(vec![ok("old\n"), ok("new\n")]);
        assert_eq!(token(&provider).as_deref(), Ok("old"));

        let refreshed = block_on(provider.refresh_token(GitHubHost::DOT_COM_HOSTNAME));

        assert_eq!(refreshed, Ok(()));
        assert_eq!(runner.calls().len(), 2, "キャッシュがあっても取り直す");
        assert_eq!(token(&provider).as_deref(), Ok("new"));
        assert_eq!(
            runner.calls().len(),
            2,
            "取り直したトークンがキャッシュされる"
        );
    }

    #[test]
    fn refresh_token_failure_is_a_token_error() {
        let (_, provider) = provider(vec![Err(CommandError::ExecutableNotFound)]);

        assert_eq!(
            block_on(provider.refresh_token(GitHubHost::DOT_COM_HOSTNAME)),
            Err(GitHubClientError::Token(TokenError::GhNotInstalled))
        );
    }
}
