//! dates compatibility tests.
//!
//! Ported from Taskwarrior's `date.iso.test.py`, `dateformat.test.py`,
//! `datetime-negative.test.py`, `dom2.test.py` and `math.test.py`.

#[allow(unused_imports)]
use super::*;

// ==================================================================
// date.iso.test.py :: TestDateISOAndEpoch
// ==================================================================

// upstream: date.iso.test.py::TestDateISOAndEpoch::test_iso
#[test]
fn tw_test_iso() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("one", Some("20150703T000000Z"), None, None, None);
    assert_eq!(
        ctx.get(&uuid).core.due,
        Some("2015-07-03T00:00:00+00:00".to_string())
    );
}

// upstream: date.iso.test.py::TestDateISOAndEpoch::test_epoch
#[test]
fn tw_test_epoch() {
    let mut ctx = TestContext::new();
    let uuid = ctx.add("one", Some("1234567890"), None, None, None);
    assert_eq!(
        ctx.get(&uuid).core.due,
        Some("2009-02-13T23:31:30+00:00".to_string())
    );
}

// ==================================================================
// dateformat.test.py
// ==================================================================

// n/a: dateformat.test.py::TestBug986::test_dateformat_precedence
//   Which of dateformat / dateformat.info `info` renders with.

// upstream: dateformat.test.py::TestDateformat::test_alternate_dateformats
//
// The `xxx` report rendering with rc.dateformat:YMDTHNS is presentation; the
// three parsed values are checked instead.
#[test]
#[ignore = "FAIL: rc.dateformat-based custom dateformat strings ('y/M/D', 'm/d/y_h:n:s', 'YMDHNS') are not implemented by the crate, so none of the three due values parse"]
fn tw_test_alternate_dateformats() {
    for (fmt, input) in [
        ("y/M/D", "15/07/04"),
        ("m/d/y_h:n:s", "7/4/15_0:0:0"),
        ("YMDHNS", "20150704000000"),
    ] {
        let mut ctx = TestContext::new();
        ctx.state.config.set("dateformat", fmt);
        let uuid = ctx.add("foo", Some(input), None, None, None);
        assert_eq!(
            ctx.get(&uuid).core.due,
            Some("2015-07-04T00:00:00+00:00".to_string()),
            "due:{input} under rc.dateformat:{fmt} should parse to 2015-07-04"
        );
    }
}

fn add_due(ctx: &mut TestContext, description: &str, due: &str) -> Result<String> {
    ctx.state.add_task(CreateTaskParams {
        description: description.to_string(),
        due: Some(due.to_string()),
        ..empty_params()
    })
}

// upstream: dateformat.test.py::TestBug886::test_invalid_day
#[test]
#[ignore = "FAIL: weekday-name dates are not implemented; `due:sun` is rejected"]
fn tw_test_bug886_invalid_day() {
    let mut ctx = TestContext::new();
    // `add one due:sun`: "Created task 1."
    add_due(&mut ctx, "one", "sun").expect("add one due:sun");
    // `add two due:donkey` fails with "'donkey' is not a valid date"
    let err = add_due(&mut ctx, "two", "donkey")
        .expect_err("add two due:donkey must fail")
        .to_string();
    assert!(err.contains("'donkey' is not a valid date"), "got: {err}");
}

// upstream: dateformat.test.py::TestBug1620::test_dateformat_overrides_iso
//
// The `long` report rendering is presentation; the parsed due is checked.
#[test]
#[ignore = "FAIL: rc.dateformat = YMD-HN is not implemented by the crate, so due:20150601-1415 is rejected instead of parsed as 2015-06-01T14:15:00"]
fn tw_test_dateformat_overrides_iso() {
    let mut ctx = TestContext::new();
    ctx.state.config.set("dateformat", "YMD-HN");
    let uuid = ctx
        .state
        .add_task(CreateTaskParams {
            description: "tatusmeeting vorbereiten".to_string(),
            project: Some("vorhaben".to_string()),
            due: Some("20150601-1415".to_string()),
            ..empty_params()
        })
        .expect("add due:20150601-1415 should be accepted");
    let due = ctx.get(&uuid).core.due.expect("due");
    let local = parse_iso8601(&due)
        .expect("date")
        .with_timezone(&taskchampion::chrono::Local)
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string();
    assert_eq!(local, "2015-06-01T14:15:00");
}

// upstream: dateformat.test.py::TestCapitalizedDays::test_dateformat_capitalized
#[test]
#[ignore = "FAIL: weekday and month name dates (due:mon, due:Jan, ...) are not implemented"]
fn tw_test_dateformat_capitalized() {
    let mut ctx = TestContext::new();
    for name in [
        "mon", "monday", "jan", "january", "Tue", "Tuesday", "Thu", "Thursday", "Jan", "January",
        "Jun", "June", "May",
    ] {
        add_due(&mut ctx, "sometask", name).unwrap_or_else(|e| panic!("due:{name}: {e}"));
    }
    for name in ["Yo", "TU"] {
        add_due(&mut ctx, "sometask", name).expect_err(&format!("due:{name} must fail"));
    }
}

// === TW datetime-negative.test.py ===

/// Shared helper: upstream `assertInvalidDatetimeFormat` — each value must be
/// rejected as a date by the parser, and `add` via due/scheduled/wait/until must fail.
fn tw_assert_invalid_datetime_format(value: &str) {
    assert!(
        parse_iso8601(value).is_err(),
        "{value:?} should not parse as a date"
    );
    for field in ["due", "scheduled", "wait", "until"] {
        let mut ctx = TestContext::new();
        let mut params = empty_params();
        params.description = format!("test-{field}");
        match field {
            "due" => params.due = Some(value.to_string()),
            "scheduled" => params.scheduled = Some(value.to_string()),
            "wait" => params.wait = Some(value.to_string()),
            "until" => params.until = Some(value.to_string()),
            _ => unreachable!(),
        }
        assert!(
            ctx.state.add_task(params).is_err(),
            "add {field}:{value} should be rejected"
        );
    }
}

macro_rules! datetime_negative {
    ($name:ident, [$($value:literal),*]) => {
        #[test]
        fn $name() {
            $(tw_assert_invalid_datetime_format($value);)*
        }
    };
}

// not ported: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_negative_in_YYYY_MM_DD
//   Upstream @unittest.skip (#2996).
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_randomstring
datetime_negative!(tw_test_datetime_negative_random, ["random"]);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_missing_day_in_YYYY_MM_DD
datetime_negative!(
    tw_test_datetime_negative_missing_day_in_yyyy_mm_dd,
    ["2014-07-"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_month_zero_in_YYYY_MM_DD
datetime_negative!(
    tw_test_datetime_negative_month_zero_in_yyyy_mm_dd,
    ["2014-0-12"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_invalid_characters_in_YYYY_MM_DD
datetime_negative!(
    tw_test_datetime_negative_invalid_characters_in_yyyy_mm_dd,
    ["abcd-ab-ab"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_day_as_zeros_in_YYYY_DDD
datetime_negative!(
    tw_test_datetime_negative_day_as_zeros_in_yyyy_ddd,
    ["2014-000"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_overlap_day_in_nonoverlap_year_in_YYYY_DDD
datetime_negative!(
    tw_test_datetime_negative_overlap_day_in_nonoverlap_year_in_yyyy_ddd,
    ["2014-366"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_medium_overlap_day_in_YYYY_DDD
datetime_negative!(
    tw_test_datetime_negative_medium_overlap_day_in_yyyy_ddd,
    ["2014-999"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_huge_overlap_day_in_YYYY_DDD
datetime_negative!(
    tw_test_datetime_negative_huge_overlap_day_in_yyyy_ddd,
    ["2014-999999999"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_week_with_the_number_zero_in_YYYY_Www
datetime_negative!(
    tw_test_datetime_negative_week_with_the_number_zero_in_yyyy_ww,
    ["2014-W00"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_overflow_in_week_in_YYYY_Www
datetime_negative!(
    tw_test_datetime_negative_overflow_in_week_in_yyyy_ww,
    ["2014-W54"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_day_zero_in_YYYY_WwwD
datetime_negative!(
    tw_test_datetime_negative_day_zero_in_yyyy_wwd,
    ["2014-W240"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_day_eight_in_YYYY_WwwD
datetime_negative!(
    tw_test_datetime_negative_day_eight_in_yyyy_wwd,
    ["2014-W248"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_day_two_hundred_in_YYYY_WwwD
datetime_negative!(
    tw_test_datetime_negative_day_two_hundred_in_yyyy_wwd,
    ["2014-W24200"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_overflow_month_in_YYYY_MM
datetime_negative!(
    tw_test_datetime_negative_overflow_month_in_yyyy_mm,
    ["2014-13"]
);
// upstream: datetime-negative.test.py::TestIncorrectDate::test_set_incorrect_datetime_huge_overflow_month_in_YYYY_MM
datetime_negative!(
    tw_test_datetime_negative_huge_overflow_month_in_yyyy_mm,
    ["2014-99"]
);

// not ported: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_hours_*
//   Upstream @unittest.skip (#2996).
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_hour_overflow_in_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_hour_overflow_in_hh_mm
datetime_negative!(
    tw_test_datetime_negative_hour_overflow_in_hh_mm,
    ["25:00", "99:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_minute_overflow_in_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_minute_overflow_in_hh_mm
datetime_negative!(
    tw_test_datetime_negative_minute_overflow_in_hh_mm,
    ["12:60", "12:99"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_minutes_in_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_minutes_in_hh_mm,
    ["12:ab"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_hours_in_hh_mm
datetime_negative!(tw_test_datetime_negative_invalid_hours_in_hh_mm, ["ab:12"]);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_time_in_hh_mm
datetime_negative!(tw_test_datetime_negative_invalid_time_in_hh_mm, ["ab:cd"]);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_minutes_in_hh_mm
datetime_negative!(
    tw_test_datetime_negative_negative_minutes_in_hh_mm,
    ["12:-12"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_hour_overflow_in_hh_mmZ
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_hour_overflow_in_hh_mmZ
datetime_negative!(
    tw_test_datetime_negative_hour_overflow_in_hh_mmz,
    ["25:00Z", "99:00Z"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_minute_overflow_in_hh_mmZ
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_minute_overflow_in_hh_mmZ
datetime_negative!(
    tw_test_datetime_negative_minute_overflow_in_hh_mmz,
    ["12:60Z", "12:99Z"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_minutes_in_hh_mmZ
datetime_negative!(
    tw_test_datetime_negative_invalid_minutes_in_hh_mmz,
    ["12:abZ"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_hours_in_hh_mmZ
datetime_negative!(
    tw_test_datetime_negative_invalid_hours_in_hh_mmz,
    ["ab:12Z"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_time_in_hh_mmZ
datetime_negative!(tw_test_datetime_negative_invalid_time_in_hh_mmz, ["ab:cdZ"]);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_minutes_in_hh_mmZ
datetime_negative!(
    tw_test_datetime_negative_negative_minutes_in_hh_mmz,
    ["12:-12Z"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_hour_overflow_in_hh_mm_plus_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_hour_overflow_in_hh_mm_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_hour_overflow_in_hh_mm_plus_hh_mm,
    ["25:00+01:00", "99:00+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_minute_overflow_in_hh_mm_plus_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_minute_overflow_in_hh_mm_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_minute_overflow_in_hh_mm_plus_hh_mm,
    ["12:60+01:00", "12:99+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_minutes_in_hh_mm_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_minutes_in_hh_mm_plus_hh_mm,
    ["12:ab+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_hours_in_hh_mm_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_hours_in_hh_mm_plus_hh_mm,
    ["ab:12+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_time_in_hh_mm_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_time_in_hh_mm_plus_hh_mm,
    ["ab:cd+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_minutes_in_hh_mm_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_negative_minutes_in_hh_mm_plus_hh_mm,
    ["12:-12+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_hour_overflow_in_hh_mm_minus_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_hour_overflow_in_hh_mm_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_hour_overflow_in_hh_mm_minus_hh_mm,
    ["25:00-01:00", "99:00-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_minute_overflow_in_hh_mm_minus_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_minute_overflow_in_hh_mm_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_minute_overflow_in_hh_mm_minus_hh_mm,
    ["12:60-01:00", "12:99-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_minutes_in_hh_mm_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_minutes_in_hh_mm_minus_hh_mm,
    ["12:ab-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_hours_in_hh_mm_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_hours_in_hh_mm_minus_hh_mm,
    ["ab:12-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_time_in_hh_mm_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_time_in_hh_mm_minus_hh_mm,
    ["ab:cd-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_minutes_in_hh_mm_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_negative_minutes_in_hh_mm_minus_hh_mm,
    ["12:-12-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_hour_overflow_in_hh_mm_ss
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_hour_overflow_in_hh_mm_ss
datetime_negative!(
    tw_test_datetime_negative_hour_overflow_in_hh_mm_ss,
    ["25:00:00", "99:00:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_minute_overflow_in_hh_mm_ss
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_minute_overflow_in_hh_mm_ss
datetime_negative!(
    tw_test_datetime_negative_minute_overflow_in_hh_mm_ss,
    ["12:60:00", "12:99:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_second_overflow_in_hh_mm_ss
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_second_overflow_in_hh_mm_ss
datetime_negative!(
    tw_test_datetime_negative_second_overflow_in_hh_mm_ss,
    ["12:12:60", "12:12:99"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_minutes_in_hh_mm_ss
datetime_negative!(
    tw_test_datetime_negative_invalid_minutes_in_hh_mm_ss,
    ["12:ab:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_hours_in_hh_mm_ss
datetime_negative!(
    tw_test_datetime_negative_invalid_hours_in_hh_mm_ss,
    ["ab:12:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_seconds_in_hh_mm_ss
datetime_negative!(
    tw_test_datetime_negative_invalid_seconds_in_hh_mm_ss,
    ["12:12:ab"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_time_in_hh_mm_ss
datetime_negative!(
    tw_test_datetime_negative_invalid_time_in_hh_mm_ss,
    ["ab:cd:ef"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_minutes_in_hh_mm_ss
datetime_negative!(
    tw_test_datetime_negative_negative_minutes_in_hh_mm_ss,
    ["12:-12:12"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_seconds_in_hh_mm_ss
datetime_negative!(
    tw_test_datetime_negative_negative_seconds_in_hh_mm_ss,
    ["12:12:-12"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_hour_overflow_in_hh_mm_ssZ
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_hour_overflow_in_hh_mm_ssZ
datetime_negative!(
    tw_test_datetime_negative_hour_overflow_in_hh_mm_ssz,
    ["25:00:00Z", "99:00:00Z"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_minute_overflow_in_hh_mm_ssZ
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_minute_overflow_in_hh_mm_ssZ
datetime_negative!(
    tw_test_datetime_negative_minute_overflow_in_hh_mm_ssz,
    ["12:60:00Z", "12:99:00Z"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_second_overflow_in_hh_mm_ssZ
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_second_overflow_in_hh_mm_ssZ
datetime_negative!(
    tw_test_datetime_negative_second_overflow_in_hh_mm_ssz,
    ["12:12:60Z", "12:12:99Z"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_minutes_in_hh_mm_ssZ
datetime_negative!(
    tw_test_datetime_negative_invalid_minutes_in_hh_mm_ssz,
    ["12:ab:00Z"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_hours_in_hh_mm_ssZ
datetime_negative!(
    tw_test_datetime_negative_invalid_hours_in_hh_mm_ssz,
    ["ab:12:00Z"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_seconds_in_hh_mm_ssZ
datetime_negative!(
    tw_test_datetime_negative_invalid_seconds_in_hh_mm_ssz,
    ["12:12:abZ"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_time_in_hh_mm_ssZ
datetime_negative!(
    tw_test_datetime_negative_invalid_time_in_hh_mm_ssz,
    ["ab:cd:efZ"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_minutes_in_hh_mm_ssZ
datetime_negative!(
    tw_test_datetime_negative_negative_minutes_in_hh_mm_ssz,
    ["12:-12:12Z"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_seconds_in_hh_mm_ssZ
datetime_negative!(
    tw_test_datetime_negative_negative_seconds_in_hh_mm_ssz,
    ["12:12:-12Z"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_hour_overflow_in_hh_mm_ss_plus_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_hour_overflow_in_hh_mm_ss_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_hour_overflow_in_hh_mm_ss_plus_hh_mm,
    ["25:00:00+01:00", "95:00:00+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_minute_overflow_in_hh_mm_ss_plus_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_minute_overflow_in_hh_mm_ss_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_minute_overflow_in_hh_mm_ss_plus_hh_mm,
    ["12:60:00+01:00", "12:99:00+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_second_overflow_in_hh_mm_ss_plus_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_second_overflow_in_hh_mm_ss_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_second_overflow_in_hh_mm_ss_plus_hh_mm,
    ["12:12:60+01:00", "12:12:99+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_minutes_in_hh_mm_ss_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_minutes_in_hh_mm_ss_plus_hh_mm,
    ["12:ab:00+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_hours_in_hh_mm_ss_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_hours_in_hh_mm_ss_plus_hh_mm,
    ["ab:12:00+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_seconds_in_hh_mm_ss_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_seconds_in_hh_mm_ss_plus_hh_mm,
    ["12:12:ab+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_time_in_hh_mm_ss_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_time_in_hh_mm_ss_plus_hh_mm,
    ["ab:cd:ef+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_minutes_in_hh_mm_ss_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_negative_minutes_in_hh_mm_ss_plus_hh_mm,
    ["12:-12:12+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_seconds_in_hh_mm_ss_plus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_negative_seconds_in_hh_mm_ss_plus_hh_mm,
    ["12:12:-12+01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_hour_overflow_in_hh_mm_ss_minus_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_hour_overflow_in_hh_mm_ss_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_hour_overflow_in_hh_mm_ss_minus_hh_mm,
    ["25:00:00-01:00", "95:00:00-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_minute_overflow_in_hh_mm_ss_minus_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_minute_overflow_in_hh_mm_ss_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_minute_overflow_in_hh_mm_ss_minus_hh_mm,
    ["12:60:00-01:00", "12:99:00-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_second_overflow_in_hh_mm_ss_minus_hh_mm
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_huge_second_overflow_in_hh_mm_ss_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_second_overflow_in_hh_mm_ss_minus_hh_mm,
    ["12:12:60-01:00", "12:12:99-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_minutes_in_hh_mm_ss_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_minutes_in_hh_mm_ss_minus_hh_mm,
    ["12:ab:00-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_hours_in_hh_mm_ss_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_hours_in_hh_mm_ss_minus_hh_mm,
    ["ab:12:00-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_seconds_in_hh_mm_ss_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_seconds_in_hh_mm_ss_minus_hh_mm,
    ["12:12:ab-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_invalid_time_in_hh_mm_ss_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_invalid_time_in_hh_mm_ss_minus_hh_mm,
    ["ab:cd:ef-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_minutes_in_hh_mm_ss_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_negative_minutes_in_hh_mm_ss_minus_hh_mm,
    ["12:-12:12-01:00"]
);
// upstream: datetime-negative.test.py::TestIncorrectTime::test_set_incorrect_datetime_negative_seconds_in_hh_mm_ss_minus_hh_mm
datetime_negative!(
    tw_test_datetime_negative_negative_seconds_in_hh_mm_ss_minus_hh_mm,
    ["12:12:-12-01:00"]
);

// ==================================================================
// dom2.test.py
//
// `_get <ref>` is the CLI's DOM accessor; the library equivalent of reading
// `N.<attribute>` is the `get_task` snapshot (or `export`).
// ==================================================================

// n/a: dom2.test.py::TestDOM::{test_dom_no_ref, test_dom_bad_ref,
//      test_dom_id_uuid_roundtrip, test_dom_fail, test_dom_tags_tag1,
//      test_dom_due_*, test_dom_annotation_entry_second,
//      test_dom_uda_date_year, test_dom_system_*, test_dom_tw_*,
//      test_dom_context_*, test_dom_rc_*}
//   They test the `_get` accessor itself (sub-fields, error text, rc, tw,
//   context and system references), not stored task data.
// n/a: dom2.test.py::TestDOMSync::*, dom2.test.py::TestBug1300::*
//   `tw.syncneeded` and the `_get` exit status.

fn dom_local(y: i32, m: u32, d: u32, h: u32) -> String {
    taskchampion::chrono::NaiveDate::from_ymd_opt(y, m, d)
        .expect("date")
        .and_hms_opt(h, 0, 0)
        .expect("time")
        .and_local_timezone(taskchampion::chrono::Local)
        .single()
        .expect("unambiguous")
        .to_rfc3339()
}

fn uda(key: &str, value: &str) -> UdaPair {
    UdaPair {
        key: key.into(),
        value: value.into(),
    }
}

fn set_ticket_udas(ctx: &mut TestContext) {
    for (key, ty) in [
        ("ticketdate", "date"),
        ("ticketest", "duration"),
        ("ticketnote", "string"),
        ("ticketnum", "numeric"),
    ] {
        ctx.state.config.set(&format!("uda.{key}.type"), ty);
    }
}

/// TestDOM::setUpClass. `due:20110901` under `dateformat=YMD` is local
/// midnight. `add two due:1.due` and `wait:due` are DOM references; their
/// errors are kept so only the methods that read them fail on them (task
/// three is then added without `wait`).
struct Dom {
    ctx: TestContext,
    one: String,
    two: std::result::Result<String, String>,
    three: String,
    three_wait_err: Option<String>,
    four: String,
}

fn dom_fixture() -> Dom {
    let mut ctx = TestContext::new();
    ctx.state.config.set("dateformat", "YMD");
    set_ticket_udas(&mut ctx);
    let due = dom_local(2011, 9, 1, 0);

    // `add one due:20110901`
    let one = ctx.add("one", Some(&due), None, None, None);
    // `add two due:1.due`
    let two = ctx
        .state
        .add_task(CreateTaskParams {
            description: "two".into(),
            due: Some("1.due".into()),
            ..empty_params()
        })
        .map_err(|e| e.to_string());
    // `add three due:20110901 wait:due +tag1 +tag2`
    let three_params = |wait: Option<String>| CreateTaskParams {
        description: "three".into(),
        due: Some(due.clone()),
        wait,
        tags: vec!["tag1".into(), "tag2".into()],
        ..empty_params()
    };
    let (three, three_wait_err) = match ctx.state.add_task(three_params(Some("due".into()))) {
        Ok(uuid) => (uuid, None),
        Err(e) => (
            ctx.state.add_task(three_params(None)).expect("add three"),
            Some(e.to_string()),
        ),
    };
    // `3 annotate note`
    ctx.update(
        &three,
        UpdateTaskParams {
            add_annotation: Some("note".into()),
            ..empty_update()
        },
    )
    .expect("3 annotate note");
    // `add ticket task ticketdate:2015-09-04 ticketest:hour
    // ticketnote:comment ticketnum:47`
    let four = ctx
        .state
        .add_task(CreateTaskParams {
            description: "ticket task".into(),
            udas: vec![
                uda("ticketdate", "2015-09-04"),
                uda("ticketest", "hour"),
                uda("ticketnote", "comment"),
                uda("ticketnum", "47"),
            ],
            ..empty_params()
        })
        .expect("add ticket task");
    Dom {
        ctx,
        one,
        two,
        three,
        three_wait_err,
        four,
    }
}

fn uda_value(ctx: &mut TestContext, uuid: &str, key: &str) -> Option<String> {
    ctx.get(uuid)
        .core
        .udas
        .into_iter()
        .find(|u| u.key == key)
        .map(|u| u.value)
}

/// `_get` prints dates in local time.
fn local_iso(value: &str) -> String {
    parse_iso8601(value)
        .expect("date")
        .with_timezone(&taskchampion::chrono::Local)
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string()
}

// upstream: dom2.test.py::TestDOM::test_dom_task_ref
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; `due:1.due` is rejected as an invalid date"]
fn tw_test_dom_task_ref() {
    let mut dom = dom_fixture();
    let two = dom.two.expect("add two due:1.due");
    let due = dom.ctx.get(&two).core.due.expect("2.due");
    assert!(local_iso(&due).contains("2011-09-01T00:00:00"), "{due}");
}

// upstream: dom2.test.py::TestDOM::test_dom_cli_ref
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; `wait:due` is rejected as an invalid date"]
fn tw_test_dom_cli_ref() {
    let mut dom = dom_fixture();
    assert_eq!(dom.three_wait_err, None, "add three ... wait:due");
    let wait = dom.ctx.get(&dom.three).core.wait.expect("3.wait");
    assert!(local_iso(&wait).contains("2011-09-01T00:00:00"), "{wait}");
}

// upstream: dom2.test.py::TestDOM::test_dom_tags
#[test]
fn tw_test_dom_tags() {
    let mut dom = dom_fixture();
    let tags = dom.ctx.get(&dom.three).core.tags;
    assert_eq!(user_tags(&tags), vec!["tag1", "tag2"]);
}

// upstream: dom2.test.py::TestDOM::test_dom_tags_OVERDUE
#[test]
#[ignore = "FAIL: the snapshot's tags carry only taskchampion's synthetic tags (PENDING, UNBLOCKED); OVERDUE is evaluated only by the query matcher"]
fn tw_test_dom_tags_overdue() {
    let mut dom = dom_fixture();
    let tags = dom.ctx.get(&dom.three).core.tags;
    assert!(tags.iter().any(|t| t == "OVERDUE"), "{tags:?}");
}

// upstream: dom2.test.py::TestDOM::test_dom_annotation_count_1
#[test]
fn tw_test_dom_annotation_count_1() {
    let mut dom = dom_fixture();
    assert_eq!(dom.ctx.get(&dom.one).core.annotations.len(), 0);
}

// upstream: dom2.test.py::TestDOM::test_dom_annotation_count_3
#[test]
fn tw_test_dom_annotation_count_3() {
    let mut dom = dom_fixture();
    assert_eq!(dom.ctx.get(&dom.three).core.annotations.len(), 1);
}

// upstream: dom2.test.py::TestDOM::test_dom_annotation_entry
#[test]
fn tw_test_dom_annotation_entry() {
    let mut dom = dom_fixture();
    let entry = dom.ctx.get(&dom.three).core.annotations[0].entry.clone();
    parse_iso8601(&entry).expect("annotation entry is a date");
}

// upstream: dom2.test.py::TestDOM::test_dom_annotation_description
#[test]
fn tw_test_dom_annotation_description() {
    let mut dom = dom_fixture();
    let annotations = dom.ctx.get(&dom.three).core.annotations;
    assert_eq!(annotations[0].description, "note");
}

// upstream: dom2.test.py::TestDOM::test_dom_attribute_missing
#[test]
fn tw_test_dom_attribute_missing() {
    let mut dom = dom_fixture();
    assert_eq!(dom.ctx.get(&dom.one).core.end, None);
}

// upstream: dom2.test.py::TestDOM::test_dom_uda_numeric
#[test]
fn tw_test_dom_uda_numeric() {
    let mut dom = dom_fixture();
    let value = uda_value(&mut dom.ctx, &dom.four, "ticketnum").expect("ticketnum");
    assert!(value.contains("47"), "{value}");
}

// upstream: dom2.test.py::TestDOM::test_dom_uda_string
#[test]
fn tw_test_dom_uda_string() {
    let mut dom = dom_fixture();
    let value = uda_value(&mut dom.ctx, &dom.four, "ticketnote").expect("ticketnote");
    assert!(value.contains("comment"), "{value}");
}

// upstream: dom2.test.py::TestDOM::test_dom_uda_duration
#[test]
#[ignore = "FAIL: duration UDA values are stored verbatim (`hour`), not normalised to `PT1H`"]
fn tw_test_dom_uda_duration() {
    let mut dom = dom_fixture();
    let value = uda_value(&mut dom.ctx, &dom.four, "ticketest").expect("ticketest");
    assert!(value.contains("PT1H"), "{value}");
}

// upstream: dom2.test.py::TestDOM::test_dom_uda_date
#[test]
#[ignore = "FAIL: date UDA values are stored verbatim; `2015-09-04` reads as UTC midnight, not local midnight as Taskwarrior parses it"]
fn tw_test_dom_uda_date() {
    let mut dom = dom_fixture();
    let value = uda_value(&mut dom.ctx, &dom.four, "ticketdate").expect("ticketdate");
    let shown = parse_iso8601(&value)
        .map(|_| local_iso(&value))
        .unwrap_or(value);
    assert!(shown.contains("2015-09-04T00:00:00"), "{shown}");
}

// ==================================================================
// dom2.test.py :: TestDOMDirectReferencesOnAddition / ...Filtering
// ==================================================================

fn add_ticket_flag_uda(ctx: &mut TestContext) {
    set_ticket_udas(ctx);
    ctx.state.config.set("uda.ticketflag.type", "string");
    ctx.state.config.set("uda.ticketflag.values", "A,B,C");
}

/// setUpClass: the fully populated task 1.
fn add_base_task(ctx: &mut TestContext, description: &str) -> String {
    ctx.state
        .add_task(CreateTaskParams {
            description: description.into(),
            due: Some("2015-09-01T08:00:00Z".into()),
            project: Some("baseproject".into()),
            tags: vec!["tag1".into(), "tag2".into()],
            udas: vec![
                uda("ticketdate", "2015-09-03T08:00:00Z"),
                uda("ticketest", "hour"),
                uda("ticketnum", "42"),
                uda("ticketflag", "B"),
                uda("ticketnote", "This is awesome"),
            ],
            ..empty_params()
        })
        .expect("add base task")
}

/// TestDOMDirectReferencesOnAddition::setUpClass.
fn on_addition_fixture() -> TestContext {
    let mut ctx = TestContext::new();
    add_ticket_flag_uda(&mut ctx);
    let base = add_base_task(&mut ctx, "basetask");
    for note in ["First annotation", "Second annotation"] {
        ctx.update(
            &base,
            UpdateTaskParams {
                add_annotation: Some(note.into()),
                ..empty_update()
            },
        )
        .expect("1 annotate");
    }
    ctx
}

/// `add <params>`, then `self.t.latest` (the exported task).
fn add_latest(ctx: &mut TestContext, params: CreateTaskParams) -> serde_json::Value {
    let uuid = ctx
        .state
        .add_task(params)
        .expect("add with a DOM reference");
    let exported: serde_json::Value =
        serde_json::from_str(&ctx.export(false).expect("export")).expect("json");
    exported
        .as_array()
        .expect("array")
        .iter()
        .find(|t| t["uuid"] == uuid.as_str())
        .expect("latest")
        .clone()
}

fn with_desc(description: &str) -> CreateTaskParams {
    CreateTaskParams {
        description: description.into(),
        ..empty_params()
    }
}

// upstream: dom2.test.py::TestDOMDirectReferencesOnAddition::test_dom_reference_due
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; `due:1.due` is rejected as an invalid date"]
fn tw_test_dom_reference_due() {
    let mut ctx = on_addition_fixture();
    let mut p = with_desc("test_due");
    p.due = Some("1.due".into());
    let latest = add_latest(&mut ctx, p);
    assert_eq!(latest["description"], "test_due");
    assert_eq!(latest["due"], "20150901T080000Z");
}

// upstream: dom2.test.py::TestDOMDirectReferencesOnAddition::test_dom_reference_project
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; `project:1.project` is stored as the project `1.project`"]
fn tw_test_dom_reference_project() {
    let mut ctx = on_addition_fixture();
    let mut p = with_desc("test_project");
    p.project = Some("1.project".into());
    let latest = add_latest(&mut ctx, p);
    assert_eq!(latest["description"], "test_project");
    assert_eq!(latest["project"], "baseproject");
}

// upstream: dom2.test.py::TestDOMDirectReferencesOnAddition::test_dom_reference_tags_all
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; `tags:1.tags` is rejected as an invalid tag"]
fn tw_test_dom_reference_tags_all() {
    let mut ctx = on_addition_fixture();
    let mut p = with_desc("test_tags_all");
    p.tags = vec!["1.tags".into()];
    let latest = add_latest(&mut ctx, p);
    assert_eq!(latest["description"], "test_tags_all");
    assert_eq!(latest["tags"], serde_json::json!(["tag1", "tag2"]));
}

// upstream: dom2.test.py::TestDOMDirectReferencesOnAddition::test_dom_reference_tags_single
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; `tags:1.tags.tag1` is rejected as an invalid tag"]
fn tw_test_dom_reference_tags_single() {
    let mut ctx = on_addition_fixture();
    let mut p = with_desc("test_tags_single");
    p.tags = vec!["1.tags.tag1".into()];
    let latest = add_latest(&mut ctx, p);
    assert_eq!(latest["description"], "test_tags_single");
    assert_eq!(latest["tags"], serde_json::json!(["tag1"]));
}

// upstream: dom2.test.py::TestDOMDirectReferencesOnAddition::test_dom_reference_annotation
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; `description:1.annotations.2.description` is stored verbatim"]
fn tw_test_dom_reference_annotation() {
    let mut ctx = on_addition_fixture();
    let latest = add_latest(&mut ctx, with_desc("1.annotations.2.description"));
    assert_eq!(latest["description"], "Second annotation");
}

/// `add <description> <key>:1.<key>` for a UDA; the exported value.
fn uda_reference(description: &str, key: &str) -> serde_json::Value {
    let mut ctx = on_addition_fixture();
    let mut p = with_desc(description);
    p.udas = vec![uda(key, &format!("1.{key}"))];
    let latest = add_latest(&mut ctx, p);
    assert_eq!(latest["description"], description);
    latest[key].clone()
}

// upstream: dom2.test.py::TestDOMDirectReferencesOnAddition::test_dom_reference_numeric_uda
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; the UDA value `1.ticketnum` is stored verbatim"]
fn tw_test_dom_reference_numeric_uda() {
    assert_eq!(uda_reference("test_numeric_uda", "ticketnum"), 42);
}

// upstream: dom2.test.py::TestDOMDirectReferencesOnAddition::test_dom_reference_date_uda
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; the date UDA value `1.ticketdate` is not a date and is not exported"]
fn tw_test_dom_reference_date_uda() {
    assert_eq!(
        uda_reference("test_date_uda", "ticketdate"),
        "20150903T080000Z"
    );
}

// upstream: dom2.test.py::TestDOMDirectReferencesOnAddition::test_dom_reference_string_uda
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; the UDA value `1.ticketnote` is stored verbatim"]
fn tw_test_dom_reference_string_uda() {
    assert_eq!(
        uda_reference("test_string_uda", "ticketnote"),
        "This is awesome"
    );
}

// upstream: dom2.test.py::TestDOMDirectReferencesOnAddition::test_dom_reference_string_value_uda
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; the UDA value `1.ticketflag` is stored verbatim"]
fn tw_test_dom_reference_string_value_uda() {
    assert_eq!(uda_reference("test_string_value_uda", "ticketflag"), "B");
}

// upstream: dom2.test.py::TestDOMDirectReferencesOnAddition::test_dom_reference_duration_uda
#[test]
#[ignore = "FAIL: DOM references are not resolved on add; the UDA value `1.ticketest` is stored verbatim"]
fn tw_test_dom_reference_duration_uda() {
    assert_eq!(uda_reference("test_duration_uda", "ticketest"), "PT1H");
}

/// TestDOMDirectReferencesFiltering: `export_one(<filter>)` is the single
/// task matching the filter.
fn filter_reference(filter: &str) -> Vec<String> {
    use crate::query::{Pagination, Query, SortSpec, TaskFilter};
    let mut ctx = TestContext::new();
    add_ticket_flag_uda(&mut ctx);
    add_base_task(&mut ctx, "matching task");
    ctx.add("non matching task", None, None, None, None);
    ctx.state
        .query_tasks(Query {
            filter: TaskFilter {
                status: None,
                project: None,
                tags: vec![],
                search_term: Some(filter.into()),
            },
            sort: SortSpec::default(),
            pagination: Pagination {
                offset: 0,
                limit: 100,
            },
        })
        .expect("export")
        .tasks
        .into_iter()
        .map(|t| t.core.description)
        .collect()
}

macro_rules! dom_filter_reference {
    ($name:ident, $filter:literal, $reason:literal) => {
        #[test]
        #[ignore = $reason]
        fn $name() {
            assert_eq!(filter_reference($filter), ["matching task"]);
        }
    };
}

// upstream: dom2.test.py::TestDOMDirectReferencesFiltering::test_dom_filter_reference_due
dom_filter_reference!(
    tw_test_dom_filter_reference_due,
    "due:1.due",
    "FAIL: DOM references in filters are not resolved"
);
// upstream: dom2.test.py::TestDOMDirectReferencesFiltering::test_dom_filter_reference_project
dom_filter_reference!(
    tw_test_dom_filter_reference_project,
    "project:1.project",
    "FAIL: DOM references in filters are not resolved"
);
// upstream: dom2.test.py::TestDOMDirectReferencesFiltering::test_dom_filter_reference_tags_all
dom_filter_reference!(
    tw_test_dom_filter_reference_tags_all,
    "tags:1.tags",
    "FAIL: DOM references in filters are not resolved"
);
// upstream: dom2.test.py::TestDOMDirectReferencesFiltering::test_dom_filter_reference_numeric_uda
dom_filter_reference!(
    tw_test_dom_filter_reference_numeric_uda,
    "ticketnum:1.ticketnum",
    "FAIL: DOM references in filters are not resolved"
);
// upstream: dom2.test.py::TestDOMDirectReferencesFiltering::test_dom_filter_reference_date_uda
dom_filter_reference!(
    tw_test_dom_filter_reference_date_uda,
    "ticketdate:1.ticketdate",
    "FAIL: DOM references in filters are not resolved"
);
// upstream: dom2.test.py::TestDOMDirectReferencesFiltering::test_dom_filter_reference_string_uda
dom_filter_reference!(
    tw_test_dom_filter_reference_string_uda,
    "ticketnote:1.ticketnote",
    "FAIL: DOM references in filters are not resolved"
);
// upstream: dom2.test.py::TestDOMDirectReferencesFiltering::test_dom_filter_reference_string_value_uda
dom_filter_reference!(
    tw_test_dom_filter_reference_string_value_uda,
    "ticketflag:1.ticketflag",
    "FAIL: DOM references in filters are not resolved"
);
// upstream: dom2.test.py::TestDOMDirectReferencesFiltering::test_dom_filter_reference_duration_uda
dom_filter_reference!(
    tw_test_dom_filter_reference_duration_uda,
    "ticketest:1.ticketest",
    "FAIL: DOM references in filters are not resolved"
);

// ==================================================================
// math.test.py
//
// The TestMath methods differ only in shell quoting; each passes add_task
// the due text the CLI receives after quoting.
// ==================================================================

/// `_get N.due` for `add <name> due:<expr>`, as local `YYYY-MM-DDTHH:MM:SS`.
fn math_due(expr: &str) -> String {
    let mut ctx = TestContext::new();
    ctx.state.config.set("dateformat", "YYYY-MM-DD");
    let uuid = add_due(&mut ctx, "task", expr).unwrap_or_else(|e| panic!("due:{expr}: {e}"));
    let due = ctx.get(&uuid).core.due.expect("due");
    parse_iso8601(&due)
        .expect("date")
        .with_timezone(&taskchampion::chrono::Local)
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string()
}

fn math_when() -> String {
    format!(
        "{}-12-21T23:59:59",
        taskchampion::chrono::Local::now().year()
    )
}

macro_rules! math_case {
    ($name:ident, $expr:expr) => {
        #[test]
        #[ignore = "FAIL: date arithmetic in values (`eoy - 10days`) is not evaluated; the due text is rejected as an invalid date"]
        fn $name() {
            assert_eq!(math_due(&$expr), math_when());
        }
    };
}

// upstream: math.test.py::TestMath::test_compact_unquoted
math_case!(tw_test_math_compact_unquoted, "eoy-10days");
// upstream: math.test.py::TestMath::test_compact_value_quoted
math_case!(tw_test_math_compact_value_quoted, "eoy-10days");
// upstream: math.test.py::TestMath::test_compact_arg_quoted
math_case!(tw_test_math_compact_arg_quoted, "eoy-10days");
// upstream: math.test.py::TestMath::test_sparse_value_quoted
math_case!(tw_test_math_sparse_value_quoted, "eoy - 10days");
// upstream: math.test.py::TestMath::test_sparse_arg_quoted
math_case!(tw_test_math_sparse_arg_quoted, "eoy - 10days");
// upstream: math.test.py::TestMath::test_sparse_arg_quoted_literal
math_case!(
    tw_test_math_sparse_arg_quoted_literal,
    format!(
        "{}-12-31T23:59:59 - 10days",
        taskchampion::chrono::Local::now().year()
    )
);

/// TestBug851::setUpClass: `add past due:-2days`, `add future due:2days`;
/// then `<filter> ls`.
fn bug851_ls(filter: &str) -> Vec<String> {
    use crate::query::{Pagination, Query, SortSpec, TaskFilter};
    let mut ctx = TestContext::new();
    ctx.add("past", Some(&ctx.due_rfc(-2)), None, None, None);
    ctx.add("future", Some(&ctx.due_rfc(2)), None, None, None);
    ctx.state
        .query_tasks(Query {
            filter: TaskFilter {
                status: Some(TaskStatus::Pending),
                project: None,
                tags: vec![],
                search_term: Some(filter.into()),
            },
            sort: SortSpec::default(),
            pagination: Pagination {
                offset: 0,
                limit: 100,
            },
        })
        .expect("ls")
        .tasks
        .into_iter()
        .map(|t| t.core.description)
        .collect()
}

// upstream: math.test.py::TestBug851::test_attribute_before_with_math
#[test]
#[ignore = "FAIL: date arithmetic in filter values (`now+1day`) is not evaluated, so the filter matches nothing"]
fn tw_test_math_attribute_before_with_math() {
    assert_eq!(bug851_ls("due.before:now+1day"), ["past"]);
}

// upstream: math.test.py::TestBug851::test_attribute_after_with_math
#[test]
#[ignore = "FAIL: date arithmetic in filter values (`now+1day`) is not evaluated, so the filter matches nothing"]
fn tw_test_math_attribute_after_with_math() {
    assert_eq!(bug851_ls("due.after:now+1day"), ["future"]);
}
