//! The model behind the form mode of query editing.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The model behind the form mode of query editing.
/// The stored format is always the search expression, and the form is a UI tool that generates and parses it.
/// When a search expression cannot be represented by the form, `QueryForm::parsing` returns `None`, so the UI opens it in advanced mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryForm {
    pub kind: Kind,
    /// None means no target is specified (for example, a query for the PRs of a whole repository)
    pub involvement: Option<Involvement>,
    pub include_labels: Vec<String>,
    pub exclude_labels: Vec<String>,
    /// Empty means not specified. "owner/name" (becomes repo:) or "org:name" (used as is)
    pub repo: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum Kind {
    PullRequest,
    Issue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, rename_all = "camelCase")]
pub enum Involvement {
    ReviewRequested,
    Authored,
    Assigned,
    Mentioned,
}

impl Involvement {
    /// Declaration order (Swift's CaseIterable)
    pub const ALL: [Self; 4] = [
        Self::ReviewRequested,
        Self::Authored,
        Self::Assigned,
        Self::Mentioned,
    ];

    fn qualifier(self) -> &'static str {
        match self {
            Self::ReviewRequested => "review-requested:@me",
            Self::Authored => "author:@me",
            Self::Assigned => "assignee:@me",
            Self::Mentioned => "mentions:@me",
        }
    }
}

impl Default for QueryForm {
    fn default() -> Self {
        Self {
            kind: Kind::PullRequest,
            involvement: Some(Involvement::ReviewRequested),
            include_labels: Vec::new(),
            exclude_labels: Vec::new(),
            repo: String::new(),
        }
    }
}

impl QueryForm {
    pub fn build_query(&self) -> String {
        let mut parts: Vec<String> = vec![
            "is:open".to_owned(),
            match self.kind {
                Kind::PullRequest => "is:pr".to_owned(),
                Kind::Issue => "is:issue".to_owned(),
            },
        ];
        if let Some(involvement) = self.involvement {
            parts.push(involvement.qualifier().to_owned());
        }
        parts.extend(
            self.include_labels
                .iter()
                .map(|label| format!("label:{label}")),
        );
        parts.extend(
            self.exclude_labels
                .iter()
                .map(|label| format!("-label:{label}")),
        );
        if !self.repo.is_empty() {
            parts.push(if self.repo.starts_with("org:") {
                self.repo.clone()
            } else {
                format!("repo:{}", self.repo)
            });
        }
        parts.join(" ")
    }

    /// Parses a search expression into the form. A search expression the form cannot represent gives `None`
    pub fn parsing(query: &str) -> Option<Self> {
        if query.contains('"') {
            return None;
        }

        let mut is_open = false;
        let mut kind: Option<Kind> = None;
        let mut involvement: Option<Involvement> = None;
        let mut include_labels: Vec<String> = Vec::new();
        let mut exclude_labels: Vec<String> = Vec::new();
        let mut repo = String::new();

        for token in query.split(' ').filter(|token| !token.is_empty()) {
            if token == "is:open" {
                is_open = true;
            } else if token == "is:pr" {
                if kind.is_some() {
                    return None;
                }
                kind = Some(Kind::PullRequest);
            } else if token == "is:issue" {
                if kind.is_some() {
                    return None;
                }
                kind = Some(Kind::Issue);
            } else if let Some(matched) = Involvement::ALL
                .into_iter()
                .find(|involvement| involvement.qualifier() == token)
            {
                if involvement.is_some() {
                    return None;
                }
                involvement = Some(matched);
            } else if let Some(label) = token.strip_prefix("label:") {
                include_labels.push(label.to_owned());
            } else if let Some(label) = token.strip_prefix("-label:") {
                exclude_labels.push(label.to_owned());
            } else if let Some(name) = token.strip_prefix("repo:") {
                if !repo.is_empty() {
                    return None;
                }
                repo = name.to_owned();
            } else if token.starts_with("org:") {
                if !repo.is_empty() {
                    return None;
                }
                repo = token.to_owned();
            } else {
                return None;
            }
        }

        if !is_open {
            return None;
        }
        Some(Self {
            kind: kind?,
            involvement,
            include_labels,
            exclude_labels,
            repo,
        })
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn build_query_for_team_rule() {
        let form = QueryForm {
            kind: Kind::PullRequest,
            involvement: Some(Involvement::ReviewRequested),
            include_labels: vec!["need_review".to_owned()],
            ..QueryForm::default()
        };

        assert_eq!(
            form.build_query(),
            "is:open is:pr review-requested:@me label:need_review"
        );
    }

    #[test]
    fn build_query_with_exclude_labels_and_repo() {
        let form = QueryForm {
            kind: Kind::Issue,
            involvement: Some(Involvement::Assigned),
            exclude_labels: vec!["wontfix".to_owned()],
            repo: "sakurainc/eureco".to_owned(),
            ..QueryForm::default()
        };

        assert_eq!(
            form.build_query(),
            "is:open is:issue assignee:@me -label:wontfix repo:sakurainc/eureco"
        );
    }

    #[test]
    fn build_query_keeps_org_qualifier_as_is() {
        let form = QueryForm {
            involvement: Some(Involvement::Authored),
            repo: "org:sakurainc".to_owned(),
            ..QueryForm::default()
        };

        assert_eq!(form.build_query(), "is:open is:pr author:@me org:sakurainc");
    }

    #[test]
    fn build_query_without_involvement() {
        let form = QueryForm {
            involvement: None,
            include_labels: vec!["need_review".to_owned()],
            ..QueryForm::default()
        };

        assert_eq!(form.build_query(), "is:open is:pr label:need_review");
    }

    #[test]
    fn parsing_round_trips_built_queries() {
        let forms = [
            QueryForm::default(),
            QueryForm {
                kind: Kind::Issue,
                involvement: Some(Involvement::Mentioned),
                include_labels: vec!["bug".to_owned(), "p1".to_owned()],
                exclude_labels: vec!["wontfix".to_owned()],
                repo: "o/r".to_owned(),
            },
            QueryForm {
                involvement: None,
                include_labels: vec!["need_review".to_owned()],
                ..QueryForm::default()
            },
        ];
        for form in forms {
            assert_eq!(QueryForm::parsing(&form.build_query()), Some(form));
        }
    }

    #[test]
    fn parses_preset_queries() {
        assert!(QueryForm::parsing("is:open is:pr review-requested:@me").is_some());
        assert!(QueryForm::parsing("is:open is:pr author:@me").is_some());
        assert!(QueryForm::parsing("is:open is:issue assignee:@me").is_some());
    }

    #[test]
    fn unrepresentable_queries_return_nil() {
        // An unknown qualifier
        assert_eq!(
            QueryForm::parsing("is:open is:pr review-requested:@me team:foo"),
            None
        );
        // A quoted label
        assert_eq!(
            QueryForm::parsing(r#"is:open is:pr author:@me label:"foo bar""#),
            None
        );
        // Two targets
        assert_eq!(
            QueryForm::parsing("is:open is:pr author:@me assignee:@me"),
            None
        );
        // No is:open
        assert_eq!(QueryForm::parsing("is:pr author:@me"), None);
    }

    fn label() -> impl Strategy<Value = String> {
        // A label of at least one character with no whitespace or quotes
        "[a-z0-9_.:/-]{1,8}"
    }

    fn repo() -> impl Strategy<Value = String> {
        prop_oneof![
            Just(String::new()),
            "[a-z0-9_.-]{1,6}/[a-z0-9_.-]{1,6}",
            "org:[a-z0-9_.-]{1,6}",
        ]
    }

    fn form() -> impl Strategy<Value = QueryForm> {
        (
            prop_oneof![Just(Kind::PullRequest), Just(Kind::Issue)],
            proptest::option::of(proptest::sample::select(Involvement::ALL.to_vec())),
            proptest::collection::vec(label(), 0..4),
            proptest::collection::vec(label(), 0..4),
            repo(),
        )
            .prop_map(
                |(kind, involvement, include_labels, exclude_labels, repo)| QueryForm {
                    kind,
                    involvement,
                    include_labels,
                    exclude_labels,
                    repo,
                },
            )
    }

    proptest! {
        /// form -> search expression -> form returns the original (the stored format is only the search expression, but the form is not lost)
        #[test]
        fn form_survives_a_trip_through_the_search_string(form in form()) {
            prop_assert_eq!(QueryForm::parsing(&form.build_query()), Some(form));
        }
    }
}
