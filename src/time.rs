use std::fmt;

use jiff::{civil::Date, tz::TimeZone};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound(String);

#[derive(Default)]
pub struct TimeRange {
    pub since: Option<Bound>,
    pub until: Option<Bound>,
}

impl TimeRange {
    pub fn contains(&self, timestamp: &str) -> bool {
        self.since
            .as_ref()
            .is_none_or(|bound| timestamp >= bound.as_str())
            && self
                .until
                .as_ref()
                .is_none_or(|bound| timestamp < bound.as_str())
    }

    pub fn sql(&self) -> String {
        let since = self.since.as_ref().map_or_else(String::new, |bound| {
            format!(" AND timestamp >= '{}'", bound.as_str())
        });
        let until = self.until.as_ref().map_or_else(String::new, |bound| {
            format!(" AND timestamp < '{}'", bound.as_str())
        });
        since + &until
    }
}

impl Bound {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Bound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

pub fn since(value: &str, zone: &TimeZone) -> Result<Bound, String> {
    parse(value, zone, false).map_err(|_| invalid("since", value))
}

pub fn until(value: &str, zone: &TimeZone) -> Result<Bound, String> {
    parse(value, zone, true).map_err(|_| invalid("until", value))
}

fn invalid(option: &str, value: &str) -> String {
    format!("invalid --{option} value '{value}'; use YYYY-MM-DD or an RFC 3339 timestamp")
}

fn parse(value: &str, zone: &TimeZone, next_day: bool) -> Result<Bound, ()> {
    let timestamp = if shape(value, b"####-##-##") {
        let date = value.parse::<Date>().map_err(|_| ())?;
        let date = if next_day {
            date.tomorrow().map_err(|_| ())?
        } else {
            date
        };
        date.to_zoned(zone.clone()).map_err(|_| ())?.timestamp()
    } else {
        value.parse::<jiff::Timestamp>().map_err(|_| ())?
    };
    let text = format!("{timestamp:.3}");
    if !shape(&text, b"####-##-##T##:##:##.###Z") {
        return Err(());
    }
    Ok(Bound(text))
}

fn shape(value: &str, pattern: &[u8]) -> bool {
    value.len() == pattern.len()
        && value.bytes().zip(pattern).all(|(byte, &expected)| {
            if expected == b'#' {
                byte.is_ascii_digit()
            } else {
                byte == expected
            }
        })
}
