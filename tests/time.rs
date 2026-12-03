use jiff::tz::TimeZone;
use rutter::error::UsageError;
use rutter::time;

#[test]
fn until_date_is_the_start_of_the_next_day_east_of_utc() {
    let zone = TimeZone::get("Asia/Tokyo").unwrap();
    assert_eq!(
        time::until("2026-12-31", &zone).unwrap().as_str(),
        "2026-12-31T15:00:00.000Z"
    );
}

#[test]
fn timestamps_use_their_offset_for_both_options_and_keep_whole_seconds() {
    let zone = TimeZone::get("Asia/Tokyo").unwrap();
    for parse in [time::since, time::until] {
        assert_eq!(
            parse("2026-11-10T14:00:04-06:00", &zone).unwrap().as_str(),
            "2026-11-10T20:00:04.000Z"
        );
        assert_eq!(
            parse("2026-11-10T14:00:04Z", &zone).unwrap().as_str(),
            "2026-11-10T14:00:04.000Z"
        );
    }
}

#[test]
fn timestamp_precision_is_cut_off_not_rounded_for_both_options() {
    for parse in [time::since, time::until] {
        assert_eq!(
            parse("2026-11-10T14:00:04.9999Z", &TimeZone::UTC)
                .unwrap()
                .as_str(),
            "2026-11-10T14:00:04.999Z"
        );
    }
}

#[test]
fn invalid_values_name_each_option_and_the_value() {
    for (option, parse) in [
        ("--since", time::since as fn(&str, &TimeZone) -> _),
        ("--until", time::until),
    ] {
        for value in [
            "",
            "7d",
            "2026-02-30",
            "2026-1-01",
            " 2026-01-01",
            "2026-01-01 ",
            "2026-01-01T09:00:00",
            "2026-01-01T25:00:00Z",
            "é",
            "-000001-01-01",
            "-000001-01-01T09:00:00Z",
        ] {
            assert_eq!(
                parse(value, &TimeZone::UTC),
                Err(UsageError::InvalidTime {
                    option,
                    value: value.into()
                })
            );
        }
    }
}

#[test]
fn local_days_use_each_midnights_offset_across_daylight_saving() {
    let zone = TimeZone::get("America/Chicago").unwrap();
    assert_eq!(
        time::since("2026-03-08", &zone).unwrap().as_str(),
        "2026-03-08T06:00:00.000Z"
    );
    assert_eq!(
        time::until("2026-03-08", &zone).unwrap().as_str(),
        "2026-03-09T05:00:00.000Z"
    );
    let east = TimeZone::get("Asia/Tokyo").unwrap();
    assert_eq!(
        time::since("2026-11-10", &east).unwrap().as_str(),
        "2026-11-09T15:00:00.000Z"
    );
}

#[test]
fn default_time_range_has_no_bounds() {
    let range = time::TimeRange::default();
    assert_eq!(range.since, None);
    assert_eq!(range.until, None);
}

#[test]
fn since_date_is_the_start_of_the_day_west_of_utc() {
    let zone = TimeZone::get("America/Chicago").unwrap();
    let bound = time::since("2026-11-10", &zone).unwrap();
    assert_eq!(bound.as_str(), "2026-11-10T06:00:00.000Z");
    assert_eq!(bound.to_string(), bound.as_str());
}

#[test]
fn time_range_contains_uses_inclusive_since_and_exclusive_until_as_text() {
    let start = "2026-11-10T14:00:04.000Z";
    let end = "2026-11-10T14:00:05.000Z";
    let range = time::TimeRange {
        since: Some(time::since(start, &TimeZone::UTC).unwrap()),
        until: Some(time::until(end, &TimeZone::UTC).unwrap()),
    };
    assert!(!range.contains("2026-11-10T14:00:03.999Z"));
    assert!(range.contains(start));
    assert!(range.contains("2026-11-10T14:00:04.999Z"));
    assert!(!range.contains(end));
    assert!(range.contains("2026-11-10T14:00:04.999+01:00"));
}

#[test]
fn time_range_contains_applies_each_bound_independently() {
    let bound = "2026-01-01T00:00:00.000Z";
    let earlier = "2025-12-31T23:59:59.999Z";
    let later = "2026-01-01T00:00:00.001Z";
    let mut range = time::TimeRange::default();
    assert!(range.contains(earlier));
    assert!(range.contains(later));

    range.since = Some(time::since(bound, &TimeZone::UTC).unwrap());
    assert!(!range.contains(earlier));
    assert!(range.contains(later));

    range.since = None;
    range.until = Some(time::until(bound, &TimeZone::UTC).unwrap());
    assert!(range.contains(earlier));
    assert!(!range.contains(later));
}
