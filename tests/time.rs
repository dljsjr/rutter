use jiff::tz::TimeZone;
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
fn invalid_values_name_each_option_and_the_accepted_forms() {
    for (option, parse) in [
        ("since", time::since as fn(&str, &TimeZone) -> _),
        ("until", time::until),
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
                parse(value, &TimeZone::UTC).unwrap_err(),
                format!(
                    "invalid --{option} value '{value}'; use YYYY-MM-DD or an RFC 3339 timestamp"
                )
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
