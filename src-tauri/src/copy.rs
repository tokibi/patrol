//! The text that the shell holds for each language. The core holds no text, so the shell decides these three, which do not go through the UI:
//! - the names of the channels and queries created on the first launch
//! - the titles of macOS notifications
//! - the right-click menu of the status item

use patrol_core::locale::{InitialNames, Locale};
use patrol_core::notifier::NotificationTitle;

/// The names of the channels and queries created on the first launch. The core decides the language and passes it in (the argument of `Core::new`)
pub fn initial_names(locale: Locale) -> InitialNames {
    let [default_channel, muted_channel, review_requests, my_pull_requests, assigned_issues] =
        match locale {
            Locale::En => [
                "Default",
                "Muted",
                "Review requests",
                "My pull requests",
                "Assigned issues",
            ],
            Locale::Ja => [
                "デフォルト",
                "通知なし",
                "レビュー依頼",
                "自分のPR",
                "アサインissue",
            ],
        };
    InitialNames {
        default_channel: default_channel.to_owned(),
        muted_channel: muted_channel.to_owned(),
        review_requests: review_requests.to_owned(),
        my_pull_requests: my_pull_requests.to_owned(),
        assigned_issues: assigned_issues.to_owned(),
    }
}

pub fn notification_title(locale: Locale, title: &NotificationTitle) -> String {
    match (locale, title) {
        (Locale::En, NotificationTitle::NewMatch { channel }) => format!("Added to {channel}"),
        (Locale::Ja, NotificationTitle::NewMatch { channel }) => format!("{channel}に追加"),
        (Locale::En, NotificationTitle::CiFailed) => "Checks failed".to_owned(),
        (Locale::Ja, NotificationTitle::CiFailed) => "チェック失敗".to_owned(),
        (Locale::En, NotificationTitle::CiRecovered) => "Checks recovered".to_owned(),
        (Locale::Ja, NotificationTitle::CiRecovered) => "チェック回復".to_owned(),
        (Locale::En, NotificationTitle::ReviewApproved) => "Approved".to_owned(),
        (Locale::Ja, NotificationTitle::ReviewApproved) => "承認".to_owned(),
        (Locale::En, NotificationTitle::ChangesRequested) => "Changes requested".to_owned(),
        (Locale::Ja, NotificationTitle::ChangesRequested) => "修正リクエスト".to_owned(),
        (Locale::En, NotificationTitle::NewComment) => "New comment".to_owned(),
        (Locale::Ja, NotificationTitle::NewComment) => "新しいコメント".to_owned(),
    }
}

/// The text of the right-click menu
pub struct MenuText {
    pub refresh: &'static str,
    pub quit: &'static str,
}

impl MenuText {
    pub fn of(locale: Locale) -> Self {
        match locale {
            Locale::En => Self {
                refresh: "Sync Now",
                quit: "Quit Patrol",
            },
            Locale::Ja => Self {
                refresh: "今すぐ同期",
                quit: "Patrolを終了",
            },
        }
    }
}

/// Which app is running: Patrol Dev (`make build`) or Patrol (`make install`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    Dev,
    Release,
}

impl Build {
    /// `tauri.conf.json` gives the dev app an identifier ending in `.dev`, and `tauri.release.conf.json` replaces it
    pub fn of_identifier(identifier: &str) -> Self {
        if identifier.ends_with(".dev") {
            Self::Dev
        } else {
            Self::Release
        }
    }
}

/// The line right above quit in the right-click menu. It is in English in every language, and only the dev build is marked
pub fn version_line(build: Build, version: &str) -> String {
    match build {
        Build::Dev => format!("Version {version} (Dev)"),
        Build::Release => format!("Version {version}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCALES: [Locale; 2] = [Locale::En, Locale::Ja];

    fn titles(locale: Locale) -> Vec<String> {
        [
            NotificationTitle::NewMatch {
                channel: "Work".to_owned(),
            },
            NotificationTitle::CiFailed,
            NotificationTitle::CiRecovered,
            NotificationTitle::ReviewApproved,
            NotificationTitle::ChangesRequested,
            NotificationTitle::NewComment,
        ]
        .iter()
        .map(|title| notification_title(locale, title))
        .collect()
    }

    fn assert_distinct_and_non_empty(texts: &[String]) {
        assert!(texts.iter().all(|text| !text.is_empty()), "{texts:?}");
        let mut sorted = texts.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), texts.len(), "{texts:?}");
    }

    #[test]
    fn notification_titles_are_non_empty_and_distinct_in_each_locale() {
        for locale in LOCALES {
            assert_distinct_and_non_empty(&titles(locale));
        }
        assert_ne!(titles(Locale::En), titles(Locale::Ja));
    }

    #[test]
    fn the_new_match_title_names_the_channel() {
        for locale in LOCALES {
            let title = notification_title(
                locale,
                &NotificationTitle::NewMatch {
                    channel: "Work".to_owned(),
                },
            );
            assert!(title.contains("Work"), "{title}");
        }
    }

    #[test]
    fn initial_names_are_non_empty_and_distinct_in_each_locale() {
        for locale in LOCALES {
            let names = initial_names(locale);
            assert_distinct_and_non_empty(&[
                names.default_channel,
                names.muted_channel,
                names.review_requests,
                names.my_pull_requests,
                names.assigned_issues,
            ]);
        }
        assert_ne!(
            initial_names(Locale::En).default_channel,
            initial_names(Locale::Ja).default_channel
        );
    }

    #[test]
    fn the_menu_text_is_non_empty_and_distinct_in_each_locale() {
        for locale in LOCALES {
            let text = MenuText::of(locale);
            assert_distinct_and_non_empty(&[text.refresh.to_owned(), text.quit.to_owned()]);
        }
        assert_ne!(MenuText::of(Locale::En).quit, MenuText::of(Locale::Ja).quit);
    }

    #[test]
    fn the_version_line_marks_only_the_dev_build() {
        assert_eq!(version_line(Build::Dev, "0.1.0"), "Version 0.1.0 (Dev)");
        assert_eq!(version_line(Build::Release, "0.1.0"), "Version 0.1.0");
    }

    fn identifier(config: &str) -> String {
        let config: serde_json::Value = serde_json::from_str(config).unwrap();
        config["identifier"].as_str().unwrap().to_owned()
    }

    #[test]
    fn the_dev_config_is_the_dev_build_and_the_release_config_is_the_release_build() {
        let dev = identifier(include_str!("../tauri.conf.json"));
        let release = identifier(include_str!("../tauri.release.conf.json"));
        assert_eq!(Build::of_identifier(&dev), Build::Dev);
        assert_eq!(Build::of_identifier(&release), Build::Release);
    }
}
