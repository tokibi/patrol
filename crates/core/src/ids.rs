//! Model IDs identified by UUID, and an abstraction for generating IDs.
//!
//! As with Swift's UUID, the stored form is uppercase and hyphenated (`uuidString`).
//! Reading ignores case, but as with `UUID(uuidString:)`, anything other than the hyphenated form is not accepted.

use std::fmt;

use serde::{de, Deserialize, Deserializer, Serialize, Serializer};
use uuid::Uuid;

/// Accepts only the same strings as `UUID(uuidString:)` (hexadecimal in the 8-4-4-4-12 hyphenated form, case-insensitive).
/// `Uuid::parse_str` also accepts no hyphens and braces, so it is not used as it is
pub fn parse_uuid_string(text: &str) -> Option<Uuid> {
    let bytes = text.as_bytes();
    if bytes.len() != 36 {
        return None;
    }
    let well_formed = bytes.iter().enumerate().all(|(index, byte)| match index {
        8 | 13 | 18 | 23 => *byte == b'-',
        _ => byte.is_ascii_hexdigit(),
    });
    if !well_formed {
        return None;
    }
    Uuid::parse_str(text).ok()
}

/// Uppercase and hyphenated (Swift's `UUID.uuidString`)
pub fn uuid_string(uuid: Uuid) -> String {
    uuid.hyphenated()
        .encode_upper(&mut Uuid::encode_buffer())
        .to_owned()
}

/// The source of new IDs. The core does not use random numbers directly, and receives this as an argument.
/// At runtime, pass an implementation that returns random UUIDs. In tests, pass [`SequentialIdGenerator`] or the like
pub trait IdGenerator {
    fn new_uuid(&mut self) -> Uuid;
}

/// Returns UUIDs in the order 1, 2, 3, ... For cases that want deterministic IDs, such as tests
#[derive(Debug, Default)]
pub struct SequentialIdGenerator {
    next: u128,
}

impl SequentialIdGenerator {
    pub fn new() -> Self {
        Self::default()
    }
}

impl IdGenerator for SequentialIdGenerator {
    fn new_uuid(&mut self) -> Uuid {
        self.next += 1;
        // A fixed prefix keeps them from colliding with fixed IDs and IDs written by hand in tests
        Uuid::from_u128(0x1D1D_1D1D_0000_4000_8000_0000_0000_0000 + self.next)
    }
}

/// Defines a newtype of UUID. Each kind gets its own type so that kinds of IDs are not mixed up
macro_rules! uuid_id {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(Uuid);

        impl $name {
            pub const fn new(uuid: Uuid) -> Self {
                Self(uuid)
            }

            /// For defining fixed IDs
            pub const fn from_u128(value: u128) -> Self {
                Self(Uuid::from_u128(value))
            }

            pub const fn as_uuid(&self) -> Uuid {
                self.0
            }

            /// Accepts the same as `UUID(uuidString:)` (case-insensitive)
            pub fn parse(text: &str) -> Option<Self> {
                parse_uuid_string(text).map(Self)
            }
        }

        impl From<Uuid> for $name {
            fn from(uuid: Uuid) -> Self {
                Self(uuid)
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&uuid_string(self.0))
            }
        }

        impl fmt::Debug for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(formatter, "{}({})", stringify!($name), self)
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(&uuid_string(self.0))
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let text = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
                Self::parse(&text).ok_or_else(|| de::Error::custom("UUID形式の文字列ではありません"))
            }
        }
    };
}

uuid_id!(
    /// The ID of `QueryConfig`. The ID of `QuerySnapshot` has the same value (diff detection matches by id)
    QueryId
);
uuid_id!(
    /// The ID of `ChannelConfig`
    ChannelId
);
uuid_id!(
    /// The ID of `GitHubHost`
    HostId
);
uuid_id!(
    /// The ID of `TimelineEvent`
    TimelineEventId
);

#[cfg(test)]
mod tests {
    use super::*;

    const UPPER: &str = "5C7A11E1-0000-4000-8000-00000000ABCD";

    #[test]
    fn parses_both_cases_and_writes_uppercase() {
        let lower = ChannelId::parse(&UPPER.to_lowercase()).unwrap();
        let upper = ChannelId::parse(UPPER).unwrap();
        assert_eq!(lower, upper);
        assert_eq!(upper.to_string(), UPPER);
        assert_eq!(
            serde_json::to_string(&lower).unwrap(),
            format!("\"{UPPER}\"")
        );
        let decoded: ChannelId =
            serde_json::from_str(&format!("\"{}\"", UPPER.to_lowercase())).unwrap();
        assert_eq!(decoded, upper);
    }

    #[test]
    fn rejects_everything_but_the_hyphenated_form() {
        // As with Swift's UUID(uuidString:), no hyphens, braces, URN, or surrounding whitespace are accepted
        for text in [
            "",
            "5C7A11E100004000800000000000ABCD",
            "{5C7A11E1-0000-4000-8000-00000000ABCD}",
            "urn:uuid:5C7A11E1-0000-4000-8000-00000000ABCD",
            " 5C7A11E1-0000-4000-8000-00000000ABCD",
            "5C7A11E1-0000-4000-8000-00000000ABCDE",
            "5C7A11E1-0000-4000-8000-00000000ABCG",
            "5C7A11E10-000-4000-8000-00000000ABCD",
        ] {
            assert!(parse_uuid_string(text).is_none(), "{text}");
            assert!(
                serde_json::from_str::<HostId>(&format!("\"{text}\"")).is_err(),
                "{text}"
            );
        }
    }

    #[test]
    fn id_kinds_do_not_mix_but_share_the_representation() {
        let query = QueryId::from_u128(1);
        let channel = ChannelId::from_u128(1);
        assert_eq!(query.as_uuid(), channel.as_uuid());
        assert_eq!(
            format!("{query:?}"),
            "QueryId(00000000-0000-0000-0000-000000000001)"
        );
    }

    #[test]
    fn sequential_generator_returns_distinct_ids() {
        let mut generator = SequentialIdGenerator::new();
        let first = generator.new_uuid();
        let second = generator.new_uuid();
        assert_ne!(first, second);
        assert_eq!(first, SequentialIdGenerator::new().new_uuid());
        assert_eq!(uuid_string(first), "1D1D1D1D-0000-4000-8000-000000000001");
        assert_eq!(uuid_string(second), "1D1D1D1D-0000-4000-8000-000000000002");
    }
}
