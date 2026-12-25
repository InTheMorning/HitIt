//! Pure formatting helpers shared by view-models.
//!
//! These were previously defined inside `search.rs`. They are pure
//! string formatters with no GPUI dependency, so they belong in the
//! domain-adjacent layer where view-models can use them without
//! pulling in the entire screen module. `search.rs` now re-exports
//! these names for backward compatibility with the rest of the UI.

#![warn(clippy::pedantic)]

use chrono::{Datelike, FixedOffset, Timelike};
use icu_datetime::fieldsets::zone::LocalizedOffsetShort;
use icu_datetime::fieldsets::{MD, T, YMD};
use icu_datetime::input::{Date, Time, UtcOffset, ZonedDateTime};
use icu_datetime::{DateTimeFormatter, NoCalendarFormatter};
use icu_locale_core::Locale;

use crate::localization;
use crate::view_models::name_order::system_locale;

/// The text of a total time: `"41 min"` under one hour and `"1 h 12 min"`
/// from one hour (musicindex ADR 0085 R-DATE-1 item 3).
fn total_time_text(total_secs: i64) -> String {
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    if hours > 0 {
        localization::message(
            "shell-runtime-hours-minutes",
            &[
                ("hours", hours.to_string().into()),
                ("minutes", minutes.to_string().into()),
            ],
        )
    } else {
        localization::message(
            "shell-runtime-minutes",
            &[("minutes", minutes.to_string().into())],
        )
    }
}

/// Formats a total time in seconds as `"41 min"`, or as `"1 h 12 min"`
/// from one hour (R-DATE-1 item 3).
#[must_use]
pub fn fmt_runtime(total_secs: i32) -> String {
    total_time_text(i64::from(total_secs))
}

/// Formats a total time in seconds as `"41 min"`, or as `"1 h 12 min"`
/// from one hour (R-DATE-1 item 3). The result is `None` when the total is
/// zero or less. The screen then shows no duration row.
#[must_use]
pub fn fmt_total_time(total_secs: i64) -> Option<String> {
    (total_secs > 0).then(|| total_time_text(total_secs))
}

/// Formats the duration of a track as `"m:ss"`, or as `"h:mm:ss"` from one
/// hour (R-DATE-1 item 2). A negative duration gives `"0:00"`.
#[must_use]
pub fn fmt_duration(secs: i64) -> String {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a duration in seconds is exact in f64 up to 2^53"
    )]
    let seconds = secs as f64;
    musicindex_api::player::play_time::text(seconds)
}

/// The UTC offset of the local time zone at `ts`, in seconds. A time out of
/// range gives zero. Unit tests use UTC, so that their dates do not depend on
/// the machine. A test gives a different offset with
/// [`with_test_offset_secs`].
#[cfg(not(test))]
pub(crate) fn local_offset_secs(ts: i64) -> i32 {
    use chrono::{Offset, TimeZone};

    chrono::Local
        .timestamp_opt(ts, 0)
        .single()
        .map_or(0, |time| time.offset().fix().local_minus_utc())
}

#[cfg(test)]
thread_local! {
    /// The local UTC offset of the unit test on this thread, in seconds.
    static TEST_OFFSET_SECS: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
}

/// The UTC offset of the unit test on this thread, in seconds.
#[cfg(test)]
pub(crate) fn local_offset_secs(_ts: i64) -> i32 {
    TEST_OFFSET_SECS.get()
}

/// Runs `check` with the local UTC offset `offset_secs`, then sets UTC again.
#[cfg(test)]
pub(crate) fn with_test_offset_secs<T>(offset_secs: i32, check: impl FnOnce() -> T) -> T {
    TEST_OFFSET_SECS.set(offset_secs);
    let result = check();
    TEST_OFFSET_SECS.set(0);
    result
}

/// The calendar day of `ts` in the local time zone, the day that [`fmt_date`]
/// and [`fmt_month_day`] show. Returns `None` if the timestamp is out of range.
#[must_use]
pub(crate) fn local_day(ts: i64) -> Option<chrono::NaiveDate> {
    local_time(ts, local_offset_secs(ts)).map(|time| time.date_naive())
}

/// The time `ts` in the time zone with the given offset.
fn local_time(ts: i64, offset_secs: i32) -> Option<chrono::DateTime<FixedOffset>> {
    Some(
        chrono::DateTime::from_timestamp(ts, 0)?
            .with_timezone(&FixedOffset::east_opt(offset_secs)?),
    )
}

/// The calendar day of a local time as an ICU date. The macro keeps the
/// calendar type of the date out of the signatures, because the app does
/// not depend on the calendar crate.
macro_rules! civil_date {
    ($local:expr) => {
        match (u8::try_from($local.month()), u8::try_from($local.day())) {
            (Ok(month), Ok(day)) => Date::try_new_iso($local.year(), month, day).ok(),
            _ => None,
        }
    };
}

thread_local! {
    /// The formatter of the medium date of the system language. Each thread
    /// builds its own, because the formatter is not `Sync`.
    static SYSTEM_DATE: Option<DateTimeFormatter<YMD>> =
        DateTimeFormatter::try_new((&system_locale()).into(), YMD::medium()).ok();

    /// The formatter of the day and the short month of the system language.
    static SYSTEM_MONTH_DAY: Option<DateTimeFormatter<MD>> =
        DateTimeFormatter::try_new((&system_locale()).into(), MD::medium()).ok();
}

/// Formats a Unix epoch timestamp as the medium date of the system
/// language, for example `"Nov 15, 2026"` in `en-US`. The day is the day in
/// the local time zone (R-DATE-1 item 1). Returns `None` if the timestamp
/// is out of range.
#[must_use]
pub fn fmt_date(ts: i64) -> Option<String> {
    let local = local_time(ts, local_offset_secs(ts))?;
    let date = civil_date!(local)?;
    SYSTEM_DATE.with(|formatter| Some(formatter.as_ref()?.format(&date).to_string()))
}

/// Formats a Unix epoch timestamp as the medium date of `locale`, for the
/// day in the time zone with the offset `offset_secs`. Tests give the
/// locale and the offset.
#[must_use]
pub fn fmt_date_in(ts: i64, locale: &Locale, offset_secs: i32) -> Option<String> {
    let local = local_time(ts, offset_secs)?;
    let date = civil_date!(local)?;
    let formatter = DateTimeFormatter::try_new(locale.into(), YMD::medium()).ok()?;
    Some(formatter.format(&date).to_string())
}

/// Formats local hours and minutes in the system language (ADR 0123).
#[must_use]
pub fn fmt_time_hm(ts: i64) -> Option<String> {
    fmt_time_hm_in(ts, &system_locale(), local_offset_secs(ts))
}

/// Formats hours and minutes with a fixed locale and UTC offset (ADR 0123).
#[must_use]
pub fn fmt_time_hm_in(ts: i64, locale: &Locale, offset_secs: i32) -> Option<String> {
    let local = local_time(ts, offset_secs)?;
    let time = Time::try_new(
        u8::try_from(local.hour()).ok()?,
        u8::try_from(local.minute()).ok()?,
        0,
        0,
    )
    .ok()?;
    let formatter = NoCalendarFormatter::try_new(locale.into(), T::hm()).ok()?;
    Some(formatter.format(&time).to_string())
}

/// Parses an ISO date or a local short or medium date (ADR 0123).
#[must_use]
pub fn parse_date(text: &str) -> Option<chrono::NaiveDate> {
    parse_date_in(text, &system_locale())
}

/// Gets the date sequence and month names from ICU output (ADR 0123).
#[must_use]
pub fn parse_date_in(text: &str, locale: &Locale) -> Option<chrono::NaiveDate> {
    let text = text.trim();
    if let Ok(date) = chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        return Some(date);
    }
    let input = date_parts(text);
    for length in [YMD::short(), YMD::medium()] {
        let formatter = DateTimeFormatter::try_new(locale.into(), length).ok()?;
        for month in 1..=12 {
            let sample = Date::try_new_iso(2097, month, 23).ok()?;
            let template = formatter.format(&sample).to_string();
            let parts = date_parts(&template);
            if let Some(date) = date_from_parts(&input, &parts, u32::from(month)) {
                return Some(date);
            }
        }
    }
    None
}

fn date_parts(text: &str) -> Vec<String> {
    // Keep letter and number runs in different parts, with calendar suffixes.
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut numeric = false;
    for ch in text.chars() {
        if !part.is_empty() && (!ch.is_alphanumeric() || ch.is_numeric() != numeric) {
            parts.push(std::mem::take(&mut part));
        }
        if ch.is_alphanumeric() {
            numeric = ch.is_numeric();
            part.extend(ch.to_lowercase());
        }
    }
    if !part.is_empty() {
        parts.push(part);
    }
    parts
}

fn date_from_parts(input: &[String], template: &[String], month: u32) -> Option<chrono::NaiveDate> {
    if input.len() != template.len() {
        return None;
    }
    let mut year = None;
    let mut day = None;
    for (value, sample) in input.iter().zip(template) {
        match sample.as_str() {
            "2097" | "97" => {
                let number = value.parse::<i32>().ok()?;
                year = Some(if value.len() <= 2 {
                    2000 + number
                } else {
                    number
                });
            }
            "23" => day = Some(value.parse::<u32>().ok()?),
            _ if sample.parse::<u32>().ok() == Some(month) => {
                if value.parse::<u32>().ok()? != month {
                    return None;
                }
            }
            _ if value == sample => {}
            _ => return None,
        }
    }
    chrono::NaiveDate::from_ymd_opt(year?, month, day?)
}

/// Parses a 24-hour time or a time with AM or PM (ADR 0123).
#[must_use]
pub fn parse_time_hm(text: &str) -> Option<chrono::NaiveTime> {
    parse_time_hm_in(text, &system_locale())
}

/// Parses hours and minutes in the local time form (ADR 0123).
#[must_use]
pub fn parse_time_hm_in(text: &str, locale: &Locale) -> Option<chrono::NaiveTime> {
    if let Some(time) = parse_clock(text) {
        return Some(time);
    }
    let parts = date_parts(text);
    let normalized = |text: &str| {
        text.chars()
            .filter(|ch| !ch.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let minute = parts
        .iter()
        .filter_map(|part| part.parse::<u8>().ok())
        .next_back()?;
    let formatter = NoCalendarFormatter::try_new(locale.into(), T::hm()).ok()?;
    for hour in 0..24 {
        let time = Time::try_new(hour, minute, 0, 0).ok()?;
        if normalized(&formatter.format(&time).to_string()) == normalized(text) {
            return chrono::NaiveTime::from_hms_opt(u32::from(hour), u32::from(minute), 0);
        }
    }
    None
}

fn parse_clock(text: &str) -> Option<chrono::NaiveTime> {
    let text = text.trim().to_ascii_lowercase();
    let (clock, period) = if let Some(clock) = text.strip_suffix("am") {
        (clock.trim(), Some(false))
    } else if let Some(clock) = text.strip_suffix("pm") {
        (clock.trim(), Some(true))
    } else {
        (text.as_str(), None)
    };
    let (hour, minute) = if let Some((hour, minute)) = clock.split_once(':') {
        if minute.len() != 2 || !minute.bytes().all(|ch| ch.is_ascii_digit()) {
            return None;
        }
        (hour, minute.parse::<u32>().ok()?)
    } else {
        period?;
        (clock, 0)
    };
    if hour.is_empty() || hour.len() > 2 || !hour.bytes().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let mut hour = hour.parse::<u32>().ok()?;
    if let Some(pm) = period {
        if !(1..=12).contains(&hour) {
            return None;
        }
        hour = hour % 12 + if pm { 12 } else { 0 };
    }
    chrono::NaiveTime::from_hms_opt(hour, minute, 0)
}

/// Formats a Unix epoch timestamp as the day and the short month of the
/// system language, with no year, for example `"Oct 8"` in `en-US`. The day
/// is the day in the local time zone, as in [`fmt_date`]. Returns `None`
/// when the timestamp is out of range (ADR 0086 Decision 3).
#[must_use]
pub fn fmt_month_day(ts: i64) -> Option<String> {
    let local = local_time(ts, local_offset_secs(ts))?;
    let date = civil_date!(local)?;
    SYSTEM_MONTH_DAY.with(|formatter| Some(formatter.as_ref()?.format(&date).to_string()))
}

/// Formats a Unix epoch timestamp as the day and the short month of
/// `locale`, for the day in the time zone with the offset `offset_secs`.
#[must_use]
pub fn fmt_month_day_in(ts: i64, locale: &Locale, offset_secs: i32) -> Option<String> {
    let local = local_time(ts, offset_secs)?;
    let date = civil_date!(local)?;
    let formatter = DateTimeFormatter::try_new(locale.into(), MD::medium()).ok()?;
    Some(formatter.format(&date).to_string())
}

/// Formats a Unix epoch timestamp as the medium date of `locale`, the time
/// in hours and minutes and the name of the time zone with the offset
/// `offset_secs`, for example `"Nov 15, 2026, 10:30 PM GMT+1"` in `en-US`.
#[must_use]
pub fn fmt_date_time_zone_in(ts: i64, locale: &Locale, offset_secs: i32) -> Option<String> {
    let local = local_time(ts, offset_secs)?;
    let date = civil_date!(local)?;
    let time = Time::try_new(
        u8::try_from(local.hour()).ok()?,
        u8::try_from(local.minute()).ok()?,
        u8::try_from(local.second()).ok()?,
        0,
    )
    .ok()?;
    let zone = UtcOffset::try_from_seconds(offset_secs).ok()?;
    let formatter = DateTimeFormatter::try_new(
        locale.into(),
        YMD::medium().with_time_hm().with_zone(LocalizedOffsetShort),
    )
    .ok()?;
    Some(
        formatter
            .format(&ZonedDateTime { date, time, zone })
            .to_string(),
    )
}

/// Formats a Unix epoch timestamp as the time of day of `locale`, with
/// hours, minutes and seconds, in the time zone with the offset
/// `offset_secs`. For example `"7:12:48 AM"` in `en-US` and `"07:12:48"` in
/// `de-DE`. Returns `None` when the timestamp is out of range.
///
/// musicindex ADR 0085 R-DATE-1 has no rule for a time of day yet. The
/// orchestrator choice of ADR 0101 task 008 applies the idea of item 1.
#[must_use]
pub fn fmt_time_in(ts: i64, locale: &Locale, offset_secs: i32) -> Option<String> {
    let local = local_time(ts, offset_secs)?;
    let time = Time::try_new(
        u8::try_from(local.hour()).ok()?,
        u8::try_from(local.minute()).ok()?,
        u8::try_from(local.second()).ok()?,
        0,
    )
    .ok()?;
    let formatter = NoCalendarFormatter::try_new(locale.into(), T::hms()).ok()?;
    Some(formatter.format(&time).to_string())
}

/// Formats a Unix epoch timestamp as the medium date, the time and the time
/// zone name of the system language and the local time zone.
#[must_use]
pub fn fmt_date_time_zone(ts: i64) -> Option<String> {
    fmt_date_time_zone_in(ts, &system_locale(), local_offset_secs(ts))
}

/// Push `(key, value)` into `rows` only when `value` is `Some` and not
/// empty. Lifted from the deleted `ui_common::optional_row`.
pub fn optional_row(rows: &mut Vec<(String, String)>, key: &str, value: Option<String>) {
    if let Some(value) = value {
        if !value.is_empty() {
            rows.push((key.into(), value));
        }
    }
}

/// English plural suffix: empty for `1`, otherwise `"s"`. Lifted from
/// the deleted `ui_common::plural`.
#[must_use]
pub fn plural(count: usize) -> &'static str {
    if count == 1 {
        ""
    } else {
        "s"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr_0123_dates_parse_in_the_local_order_and_medium_form() {
        let expected = chrono::NaiveDate::from_ymd_opt(2026, 12, 15).unwrap();
        for (language, short) in [
            ("en-US", "12/15/2026"),
            ("de-DE", "15.12.2026"),
            ("fr-FR", "15/12/2026"),
        ] {
            let locale = locale(language);
            assert_eq!(parse_date_in(short, &locale), Some(expected));
            assert_eq!(parse_date_in("2026-12-15", &locale), Some(expected));
            let instant = expected
                .and_hms_opt(23, 0, 0)
                .unwrap()
                .and_utc()
                .timestamp();
            let medium = fmt_date_in(instant, &locale, -3600).unwrap();
            assert_eq!(parse_date_in(&medium, &locale), Some(expected), "{medium}");
            for bad in ["no date", "2026-02-30", "32/12/2026"] {
                assert_eq!(parse_date_in(bad, &locale), None);
            }
        }
    }

    #[test]
    fn adr_0123_times_parse_without_seconds_and_follow_the_locale() {
        let english = locale("en-US");
        for text in ["20:00", "8:00 PM", "8 pm", "8PM"] {
            assert_eq!(
                parse_time_hm_in(text, &english),
                chrono::NaiveTime::from_hms_opt(20, 0, 0)
            );
        }
        assert_eq!(
            parse_time_hm_in("8:30pm", &english),
            chrono::NaiveTime::from_hms_opt(20, 30, 0)
        );
        assert_eq!(
            parse_time_hm_in("12 AM", &english),
            chrono::NaiveTime::from_hms_opt(0, 0, 0)
        );
        for bad in [
            "no time", "24:00", "8:60", "13 PM", "8:3", "8", "-1:00", "8:00:00",
        ] {
            assert_eq!(parse_time_hm_in(bad, &english), None, "{bad}");
        }
        for language in ["en-US", "de-DE", "fr-CA", "ja-JP"] {
            let locale = locale(language);
            let text = fmt_time_hm_in(NIGHT, &locale, 3600).unwrap();
            assert_eq!(
                parse_time_hm_in(&text, &locale),
                chrono::NaiveTime::from_hms_opt(23, 30, 0),
                "{language}: {text}"
            );
        }
    }

    #[test]
    fn fmt_runtime_under_one_hour() {
        assert_eq!(fmt_runtime(0), "0 min");
        assert_eq!(fmt_runtime(59), "0 min");
        assert_eq!(fmt_runtime(60), "1 min");
        assert_eq!(fmt_runtime(3599), "59 min");
    }

    #[test]
    fn fmt_runtime_one_hour_or_more() {
        assert_eq!(fmt_runtime(3600), "1 h 0 min");
        assert_eq!(fmt_runtime(3660), "1 h 1 min");
        assert_eq!(fmt_runtime(7325), "2 h 2 min");
    }

    /// 2026-11-15T22:30:00 UTC
    const NIGHT: i64 = 1_794_781_800;

    fn locale(text: &str) -> Locale {
        text.parse().expect("a locale")
    }

    /// R-DATE-1 item 1: the date is in the language of the reader.
    #[test]
    fn r_date_1_date_follows_the_locale() {
        assert_eq!(
            fmt_date_in(NIGHT, &locale("en-US"), 0).as_deref(),
            Some("Nov 15, 2026")
        );
        assert_eq!(
            fmt_date_in(NIGHT, &locale("fr-FR"), 0).as_deref(),
            Some("15 nov. 2026")
        );
        assert_eq!(fmt_date_in(i64::MAX, &locale("en-US"), 0), None);
    }

    /// R-DATE-1 item 1: the day is the day in the local time zone.
    #[test]
    fn r_date_1_day_is_the_local_day_near_midnight() {
        let english = locale("en-US");
        let hour = 3600;
        assert_eq!(
            fmt_date_in(NIGHT, &english, 0).as_deref(),
            Some("Nov 15, 2026")
        );
        assert_eq!(
            fmt_date_in(NIGHT, &english, 2 * hour).as_deref(),
            Some("Nov 16, 2026")
        );
        assert_eq!(
            fmt_date_in(NIGHT, &english, -23 * hour).as_deref(),
            Some("Nov 14, 2026")
        );
    }

    #[test]
    fn adr_0086_window_groups_fmt_month_day_gives_month_and_day() {
        assert_eq!(
            fmt_month_day_in(NIGHT, &locale("en-US"), 0).as_deref(),
            Some("Nov 15")
        );
        assert_eq!(
            fmt_month_day_in(NIGHT, &locale("fr-FR"), 0).as_deref(),
            Some("15 nov.")
        );
        assert_eq!(fmt_month_day_in(i64::MAX, &locale("en-US"), 0), None);
    }

    /// R-DATE-1 item 1: the live schedule has the date, the time and the
    /// time zone name.
    #[test]
    fn r_date_1_date_time_zone_has_the_zone_name() {
        let text = fmt_date_time_zone_in(NIGHT, &locale("en-US"), 3600).expect("a text");
        assert!(text.starts_with("Nov 15, 2026"), "{text}");
        assert!(text.contains("11:30"), "{text}");
        assert!(text.ends_with("GMT+1"), "{text}");
    }

    /// R-DATE-1 item 2.
    #[test]
    fn r_date_1_duration_is_minutes_or_hours() {
        assert_eq!(fmt_duration(187), "3:07");
        assert_eq!(fmt_duration(3723), "1:02:03");
        assert_eq!(fmt_duration(0), "0:00");
        assert_eq!(fmt_duration(-5), "0:00");
        assert_eq!(fmt_duration(3599), "59:59");
    }

    /// R-DATE-1 item 3.
    #[test]
    fn r_date_1_total_time_is_minutes_or_hours() {
        assert_eq!(fmt_total_time(2460).as_deref(), Some("41 min"));
        assert_eq!(fmt_total_time(4320).as_deref(), Some("1 h 12 min"));
        assert_eq!(fmt_total_time(3600).as_deref(), Some("1 h 0 min"));
        assert_eq!(fmt_total_time(0), None);
        assert_eq!(fmt_total_time(-1), None);
    }

    #[test]
    fn plural_returns_empty_for_one() {
        assert_eq!(plural(0), "s");
        assert_eq!(plural(1), "");
        assert_eq!(plural(2), "s");
        assert_eq!(plural(99), "s");
    }

    #[test]
    fn optional_row_skips_none_and_empty() {
        let mut rows: Vec<(String, String)> = Vec::new();
        optional_row(&mut rows, "A", None);
        optional_row(&mut rows, "B", Some(String::new()));
        optional_row(&mut rows, "C", Some("ok".into()));
        assert_eq!(rows, vec![("C".to_string(), "ok".to_string())]);
    }
}
