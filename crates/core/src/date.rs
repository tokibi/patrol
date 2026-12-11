//! A serde adapter for persisted date and time.
//!
//! The Swift JSONEncoder writes a `Date` as a Double of seconds since 2001-01-01T00:00:00Z (Apple's reference date).
//! The Rust version writes readable ISO 8601 (RFC 3339, UTC), and reads both ISO 8601 and that reference-date Double.
//! So values the Swift version stored can be read as they are. Use it as `#[serde(with = "crate::date")]`.

use std::fmt;

use chrono::{DateTime, SecondsFormat, Utc};
use serde::de::{self, Visitor};
use serde::{Deserializer, Serializer};

/// The upper limit on the absolute number of seconds from the reference date that reading accepts. It is far larger than the range chrono can represent (about ±2.6e11 seconds)
const MAX_ABS_SECONDS: f64 = 1e15;

/// The Unix time of the reference date (2001-01-01T00:00:00Z)
const REFERENCE_DATE_UNIX_SECONDS: i64 = 978_307_200;

pub fn serialize<S: Serializer>(date: &DateTime<Utc>, serializer: S) -> Result<S::Ok, S::Error> {
    // For the sub-second part, writes only the non-zero digits, in groups of 3. It round-trips to the nanosecond
    serializer.serialize_str(&date.to_rfc3339_opts(SecondsFormat::AutoSi, true))
}

pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<DateTime<Utc>, D::Error> {
    deserializer.deserialize_any(DateVisitor)
}

/// Turns seconds since the reference date (Swift `timeIntervalSinceReferenceDate`) into a date and time
pub fn from_reference_seconds(seconds: f64) -> Option<DateTime<Utc>> {
    if !seconds.is_finite() {
        return None;
    }
    let whole = seconds.floor();
    let mut nanos = ((seconds - whole) * 1e9).round();
    let mut whole = whole;
    if nanos >= 1e9 {
        whole += 1.0;
        nanos = 0.0;
    }
    // Rejects huge values that do not fit in i64 here (so a saturating `as` conversion does not produce a different date and time)
    if !(-MAX_ABS_SECONDS..=MAX_ABS_SECONDS).contains(&whole) {
        return None;
    }
    DateTime::from_timestamp(REFERENCE_DATE_UNIX_SECONDS + whole as i64, nanos as u32)
}

/// Turns Unix time (seconds) into a date and time. For example, the `X-RateLimit-Reset` HTTP header
pub fn from_unix_seconds(seconds: f64) -> Option<DateTime<Utc>> {
    from_reference_seconds(seconds - REFERENCE_DATE_UNIX_SECONDS as f64)
}

/// For `Option<DateTime<Utc>>`. Use `#[serde(with = "crate::date::option")]` together with
/// `skip_serializing_if = "Option::is_none"` to omit the write, and `default` to allow a missing value on read
pub mod option {
    use chrono::{DateTime, Utc};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    /// A wrapper for values that go through `with = "crate::date"`
    #[derive(Serialize, Deserialize)]
    struct Wrapped(#[serde(with = "super")] DateTime<Utc>);

    pub fn serialize<S: Serializer>(
        date: &Option<DateTime<Utc>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        date.map(Wrapped).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<DateTime<Utc>>, D::Error> {
        Ok(Option::<Wrapped>::deserialize(deserializer)?.map(|Wrapped(date)| date))
    }
}

struct DateVisitor;

impl Visitor<'_> for DateVisitor {
    type Value = DateTime<Utc>;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ISO 8601の文字列、または参照日(2001-01-01)からの秒数")
    }

    fn visit_str<E: de::Error>(self, text: &str) -> Result<Self::Value, E> {
        DateTime::parse_from_rfc3339(text)
            .map(|date| date.with_timezone(&Utc))
            .map_err(|error| E::custom(format!("日時を読み取れません: {error}")))
    }

    fn visit_f64<E: de::Error>(self, seconds: f64) -> Result<Self::Value, E> {
        from_reference_seconds(seconds).ok_or_else(|| E::custom("日時の範囲外です"))
    }

    fn visit_i64<E: de::Error>(self, seconds: i64) -> Result<Self::Value, E> {
        self.visit_f64(seconds as f64)
    }

    fn visit_u64<E: de::Error>(self, seconds: u64) -> Result<Self::Value, E> {
        self.visit_f64(seconds as f64)
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;
    use proptest::prelude::*;
    use serde::{Deserialize, Serialize};

    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Holder {
        #[serde(with = "super")]
        at: DateTime<Utc>,
    }

    fn holder(json: &str) -> Result<Holder, serde_json::Error> {
        serde_json::from_str(json)
    }

    #[test]
    fn writes_iso_8601() {
        let at = Utc.timestamp_opt(1_700_000_000, 0).unwrap();
        assert_eq!(
            serde_json::to_string(&Holder { at }).unwrap(),
            r#"{"at":"2023-11-14T22:13:20Z"}"#
        );
        let at = Utc.timestamp_opt(1_700_000_000, 250_000_000).unwrap();
        assert_eq!(
            serde_json::to_string(&Holder { at }).unwrap(),
            r#"{"at":"2023-11-14T22:13:20.250Z"}"#
        );
    }

    #[test]
    fn reads_iso_8601_with_offsets() {
        let expected = Utc.timestamp_opt(1_700_000_000, 0).unwrap();
        for text in [
            "2023-11-14T22:13:20Z",
            "2023-11-14T22:13:20+00:00",
            "2023-11-15T07:13:20+09:00",
        ] {
            assert_eq!(
                holder(&format!(r#"{{"at":"{text}"}}"#)).unwrap().at,
                expected,
                "{text}"
            );
        }
    }

    #[test]
    fn reads_swift_reference_date_numbers() {
        // 721692800 = 2023-11-14T22:13:20Z (Unix time 1_700_000_000 - 978_307_200)
        let expected = Utc.timestamp_opt(1_700_000_000, 0).unwrap();
        assert_eq!(holder(r#"{"at":721692800}"#).unwrap().at, expected);
        assert_eq!(holder(r#"{"at":721692800.0}"#).unwrap().at, expected);
        assert_eq!(
            holder(r#"{"at":721692800.5}"#).unwrap().at,
            Utc.timestamp_opt(1_700_000_000, 500_000_000).unwrap()
        );
        assert_eq!(
            holder(r#"{"at":0}"#).unwrap().at,
            Utc.timestamp_opt(978_307_200, 0).unwrap()
        );
        assert_eq!(
            holder(r#"{"at":-1.25}"#).unwrap().at,
            Utc.timestamp_opt(978_307_198, 750_000_000).unwrap()
        );
    }

    #[test]
    fn reads_negative_integers_and_carries_rounded_nanoseconds() {
        // One second before the reference date (an integer Double)
        assert_eq!(
            holder(r#"{"at":-1}"#).unwrap().at,
            Utc.timestamp_opt(978_307_199, 0).unwrap()
        );
        // The fractional part rounds up to a full second
        assert_eq!(
            from_reference_seconds(0.999_999_999_9),
            Some(Utc.timestamp_opt(978_307_201, 0).unwrap())
        );
        assert_eq!(
            from_reference_seconds(-0.000_000_000_1),
            Some(Utc.timestamp_opt(978_307_200, 0).unwrap())
        );
        // Out of range, and not a number
        assert_eq!(from_reference_seconds(f64::NAN), None);
        assert_eq!(from_reference_seconds(f64::INFINITY), None);
        assert_eq!(from_reference_seconds(1e15), None);
        assert_eq!(from_reference_seconds(-1e15), None);
        assert_eq!(from_reference_seconds(1e16), None);
    }

    #[test]
    fn errors_say_what_is_accepted() {
        let message = holder(r#"{"at":true}"#).unwrap_err().to_string();
        assert!(message.contains("ISO 8601"), "{message}");
        let message = holder(r#"{"at":"yesterday"}"#).unwrap_err().to_string();
        assert!(message.contains("日時を読み取れません"), "{message}");
        let message = holder(r#"{"at":1e300}"#).unwrap_err().to_string();
        assert!(message.contains("範囲外"), "{message}");
    }

    #[test]
    fn rejects_garbage() {
        for json in [
            r#"{"at":"yesterday"}"#,
            r#"{"at":null}"#,
            r#"{"at":true}"#,
            r#"{"at":1e300}"#,
            r#"{"at":"2023-11-14"}"#,
        ] {
            assert!(holder(json).is_err(), "{json}");
        }
    }

    proptest! {
        #[test]
        fn date_round_trips_through_iso_8601(seconds in -62_000_000_000_i64..250_000_000_000, nanos in 0_u32..1_000_000_000) {
            let at = DateTime::from_timestamp(seconds, nanos).unwrap();
            let json = serde_json::to_string(&Holder { at }).unwrap();
            prop_assert_eq!(holder(&json).unwrap().at, at);
        }

        #[test]
        fn reference_seconds_agree_with_unix_time(seconds in -1_000_000_000_i64..4_000_000_000, millis in 0_u32..1000) {
            // The result of reading a Double written by Swift matches the result of reading ISO 8601 for the same instant
            let double = seconds as f64 + f64::from(millis) / 1000.0;
            let from_double = from_reference_seconds(double).unwrap();
            let unix = DateTime::from_timestamp(REFERENCE_DATE_UNIX_SECONDS + seconds, millis * 1_000_000).unwrap();
            let delta = (from_double - unix).num_microseconds().unwrap().abs();
            prop_assert!(delta <= 1, "{delta}");
        }
    }
}
