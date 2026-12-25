use super::*;

#[test]
fn reads_only_real_dates_in_one_form() {
    assert_eq!(Date::parse("2028-02-29").unwrap().to_string(), "2028-02-29");
    for text in [
        "",
        "2027-02-29",
        "2100-02-29",
        "2027-13-01",
        "2027-00-10",
        "2027-1-1",
        "27-01-01x",
        "2027-01-0ş",
        "+027-01-01",
    ] {
        assert_eq!(Date::parse(text), None, "{text}");
    }
}

#[test]
fn counts_days_like_the_calendar() {
    for (days, expected) in [
        (0, "1970-01-01"),
        (58, "1970-02-28"),
        (11_016, "2000-02-29"),
        (20_819, "2027-01-01"),
        (47_540, "2100-02-28"),
        (47_541, "2100-03-01"),
    ] {
        assert_eq!(Date::after_days(days).to_string(), expected);
    }
}

#[test]
fn later_dates_are_greater() {
    let dates =
        ["2026-12-31", "2027-01-01", "2027-01-02", "2027-02-01"].map(|text| Date::parse(text).unwrap());
    assert!(dates.is_sorted());
    assert!(Date::today() > Date::parse("2025-01-01").unwrap());
}
