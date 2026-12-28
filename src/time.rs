//! Local date and time formatting used by reports and settings.

/// The date of the day this many days before the given time. Days have different lengths when the clocks
/// change, so this can't be calculated in milliseconds.
pub fn date_days_before(unix_ms: u64, days: u64) -> String {
    let noon = unsafe {
        let mut time: libc::tm = std::mem::zeroed();
        libc::localtime_r(&((unix_ms / 1000) as _), &mut time);
        time.tm_mday -= days as i32;
        (time.tm_hour, time.tm_min, time.tm_isdst) = (12, 0, -1);
        libc::mktime(&mut time)
    };
    format_time((noon as u64).saturating_mul(1000))[..10].to_string()
}

/// Format a time in the local time zone, to the minute.
pub fn format_time(unix_ms: u64) -> String {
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

/// The date of today in the local time zone.
pub fn today_date() -> String {
    let now = std::time::UNIX_EPOCH
        .elapsed()
        .map_or(0, |d| d.as_millis() as u64);
    format_time(now)[..10].to_string()
}
