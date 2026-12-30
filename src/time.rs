//! Local date and time formatting used by reports and settings.

/// The date of the day this many days before the given time. Days have different lengths when the
/// clocks change, so this cannot be calculated in milliseconds.
pub fn date_days_before(unix_ms: u64, days: u64) -> String {
    // Subtracting days in the broken-down time lets `mktime` normalize month and year boundaries.
    // The time is set to local noon first, so that a day on which the clocks change still has a
    // time that exists exactly once.
    let noon = unsafe {
        let mut time: libc::tm = std::mem::zeroed();
        libc::localtime_r(&((unix_ms / 1000) as _), &mut time);
        time.tm_mday -= days as i32;
        (time.tm_hour, time.tm_min, time.tm_isdst) = (12, 0, -1);
        libc::mktime(&mut time)
    };
    format_time((noon as u64).saturating_mul(1000))[..10].to_string()
}

/// Format a time in the local time zone, to the minute. The result begins with the date as
/// `YYYY-MM-DD`, so callers that need only the date take the first ten characters.
pub fn format_time(unix_ms: u64) -> String {
    // `localtime_r` writes the whole structure before it returns. If it fails, the zeroed structure
    // reports an implausible date rather than a plausible one, which keeps the failure visible.
    let time = unsafe {
        let mut time: libc::tm = std::mem::zeroed();
        libc::localtime_r(&((unix_ms / 1000) as _), &mut time);
        time
    };
    format!(
        "{}-{:02}-{:02} {:02}:{:02}",
        time.tm_year + 1900,
        time.tm_mon + 1,
        time.tm_mday,
        time.tm_hour,
        time.tm_min
    )
}

/// A time for people, in the format of the system settings where it is available.
pub fn show_time(unix_ms: u64) -> String {
    skein_shared::date::local(unix_ms, skein_shared::date::Part::DateAndTime)
        .unwrap_or_else(|| format_time(unix_ms))
}

/// The date of today in the local time zone.
pub fn today_date() -> String {
    let now = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(0, |d| d.as_millis() as u64);
    format_time(now)[..10].to_string()
}
