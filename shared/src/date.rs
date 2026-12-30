//! Dates and times for people, in the format chosen in the system settings.
//!
//! On macOS the C library knows only the locale, not the user's settings: it formats 4 PM as 16:00
//! even if the system uses a 12-hour clock. CoreFoundation applies the settings. It is loaded when
//! the first date is formatted, so that a process that displays none, such as a worker, never loads
//! it. Elsewhere, and if anything fails, the result is `None` and the caller uses its own format.
//!
//! The same applies if standard output is not a terminal, because scripts that read the output
//! depend on a fixed format.
//!
//! Journals, settings and JSON documents do not use this module. Their dates are ISO 8601.

use std::io::IsTerminal;
use std::sync::OnceLock;

/// What to show of a point in time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Time,
    WeekdayAndTime,
    Date,
    DateAndTime,
}

fn on_terminal() -> bool {
    static TERMINAL: OnceLock<bool> = OnceLock::new();
    *TERMINAL.get_or_init(|| std::io::stdout().is_terminal())
}

/// A point in time in the local time zone.
pub fn local(unix_ms: u64, part: Part) -> Option<String> {
    if !on_terminal() {
        return None;
    }
    system::format(unix_ms as f64 / 1000.0, part, false)
}

/// A calendar day given as `YYYY-MM-DD`. Any other text is returned unchanged.
pub fn show_day(text: &str) -> String {
    // A day has no time zone. Noon in Greenwich is formatted in Greenwich, so it stays the same day.
    day(text)
        .filter(|_| on_terminal())
        .and_then(|days| system::format((days * 86_400 + 43_200) as f64, Part::Date, true))
        .unwrap_or_else(|| text.to_string())
}

/// The number of days since 1970-01-01. `None` if the text is not a valid date.
pub fn day(date: &str) -> Option<i64> {
    let shape = date.len() == 10
        && date
            .bytes()
            .enumerate()
            .all(|(i, b)| (b == b'-') == (i == 4 || i == 7));
    let mut parts = date.split('-').map(|p| {
        p.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| p.parse::<i64>().ok())?
    });
    let (Some(Some(y)), Some(Some(m)), Some(Some(d))) = (parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        2 => 28 + i64::from(leap),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !shape || !(1..=12).contains(&m) || !(1..=days).contains(&d) {
        return None;
    }
    // Count years from March, so that a leap day is the last day of the year.
    let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    Some(y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + d - 1 - 719_468)
}

/// Spaces and direction marks that terminals do not display reliably are replaced or removed.
#[cfg(any(target_os = "macos", test))]
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{061c}'))
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .collect()
}

#[cfg(not(target_os = "macos"))]
mod system {
    pub fn format(_: f64, _: super::Part, _: bool) -> Option<String> {
        None
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::Part;
    use std::cell::RefCell;
    use std::ffi::{c_char, c_int, c_long, c_void, CStr};
    use std::mem::transmute_copy;
    use std::sync::OnceLock;
    use std::time::{Duration, Instant};

    /// A CoreFoundation object. The functions that create or copy one return an owned reference.
    type Ref = *const c_void;

    extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    const LIBRARY: &CStr = c"/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation";
    const RTLD_LAZY: c_int = 1;
    const UTF8: u32 = 0x0800_0100;
    const NO_STYLE: c_long = 0;
    const SHORT_STYLE: c_long = 1;
    /// Seconds from 1970-01-01 to 2001-01-01, where CoreFoundation starts counting.
    const EPOCH: f64 = 978_307_200.0;
    /// How long formatters are reused. The user may travel to another time zone.
    const LIFETIME: Duration = Duration::from_secs(60);

    /// The functions that are used, with the signatures from `CFDateFormatter.h`, `CFLocale.h`,
    /// `CFTimeZone.h`, `CFString.h` and `CFBase.h`.
    struct Library {
        release: unsafe extern "C" fn(Ref),
        string: unsafe extern "C" fn(Ref, *const c_char, u32) -> Ref,
        c_string: unsafe extern "C" fn(Ref, *mut c_char, c_long, u32) -> u8,
        current_locale: unsafe extern "C" fn() -> Ref,
        locale: unsafe extern "C" fn(Ref, Ref) -> Ref,
        reset_time_zone: unsafe extern "C" fn(),
        time_zone: unsafe extern "C" fn(Ref, f64) -> Ref,
        formatter: unsafe extern "C" fn(Ref, Ref, c_long, c_long) -> Ref,
        pattern: unsafe extern "C" fn(Ref, Ref, usize, Ref) -> Ref,
        set_pattern: unsafe extern "C" fn(Ref, Ref),
        set_property: unsafe extern "C" fn(Ref, Ref, Ref),
        text: unsafe extern "C" fn(Ref, Ref, f64) -> Ref,
        time_zone_key: Ref,
    }
    // SAFETY: the fields are functions and an immutable constant of a library that is never
    // unloaded.
    unsafe impl Send for Library {}
    unsafe impl Sync for Library {}

    fn library() -> Option<&'static Library> {
        static LOADED: OnceLock<Option<Library>> = OnceLock::new();
        LOADED.get_or_init(load).as_ref()
    }

    fn load() -> Option<Library> {
        // SAFETY: the names and signatures are those of the public headers. A missing symbol ends
        // the function before anything is called.
        unsafe {
            let handle = dlopen(LIBRARY.as_ptr(), RTLD_LAZY);
            if handle.is_null() {
                return None;
            }
            macro_rules! symbol {
                ($name:literal) => {{
                    let found = dlsym(handle, $name.as_ptr());
                    if found.is_null() {
                        return None;
                    }
                    transmute_copy(&found)
                }};
            }
            let time_zone_key: *const Ref = symbol!(c"kCFDateFormatterTimeZone");
            Some(Library {
                release: symbol!(c"CFRelease"),
                string: symbol!(c"CFStringCreateWithCString"),
                c_string: symbol!(c"CFStringGetCString"),
                current_locale: symbol!(c"CFLocaleCopyCurrent"),
                locale: symbol!(c"CFLocaleCreate"),
                reset_time_zone: symbol!(c"CFTimeZoneResetSystem"),
                time_zone: symbol!(c"CFTimeZoneCreateWithTimeIntervalFromGMT"),
                formatter: symbol!(c"CFDateFormatterCreate"),
                pattern: symbol!(c"CFDateFormatterCreateDateFormatFromTemplate"),
                set_pattern: symbol!(c"CFDateFormatterSetFormat"),
                set_property: symbol!(c"CFDateFormatterSetProperty"),
                text: symbol!(c"CFDateFormatterCreateStringWithAbsoluteTime"),
                time_zone_key: *time_zone_key,
            })
        }
    }

    /// An owned reference, released when it is dropped.
    struct Owned(Ref, &'static Library);

    impl Owned {
        fn new(object: Ref, library: &'static Library) -> Option<Self> {
            (!object.is_null()).then_some(Self(object, library))
        }

        fn string(text: &CStr, library: &'static Library) -> Option<Self> {
            // SAFETY: `text` ends with a null byte, and the string is copied.
            let object = unsafe { (library.string)(std::ptr::null(), text.as_ptr(), UTF8) };
            Self::new(object, library)
        }
    }

    impl Drop for Owned {
        fn drop(&mut self) {
            // SAFETY: the reference is owned and released only here.
            unsafe { (self.1.release)(self.0) }
        }
    }

    /// Create a formatter. `locale`: an identifier such as `en_GB` instead of the user's settings,
    /// for tests.
    fn formatter(part: Part, greenwich: bool, locale: Option<&CStr>) -> Option<Owned> {
        let library = library()?;
        let none = std::ptr::null();
        let (date, time) = match part {
            Part::Time | Part::WeekdayAndTime => (NO_STYLE, SHORT_STYLE),
            Part::Date => (SHORT_STYLE, NO_STYLE),
            Part::DateAndTime => (SHORT_STYLE, SHORT_STYLE),
        };
        // SAFETY: every object passed is valid until the end of this function, and CoreFoundation
        // retains what the formatter needs.
        unsafe {
            let locale = match locale {
                Some(name) => {
                    let name = Owned::string(name, library)?;
                    Owned::new((library.locale)(none, name.0), library)?
                }
                None => Owned::new((library.current_locale)(), library)?,
            };
            let made = Owned::new((library.formatter)(none, locale.0, date, time), library)?;
            if part == Part::WeekdayAndTime {
                // `j` is the hour in the form that the user prefers.
                let template = Owned::string(c"EEEjmm", library)?;
                let pattern = (library.pattern)(none, template.0, 0, locale.0);
                let pattern = Owned::new(pattern, library)?;
                (library.set_pattern)(made.0, pattern.0);
            }
            if greenwich {
                let zone = Owned::new((library.time_zone)(none, 0.0), library)?;
                (library.set_property)(made.0, library.time_zone_key, zone.0);
            }
            Some(made)
        }
    }

    fn text(formatter: &Owned, unix_seconds: f64) -> Option<String> {
        let library = formatter.1;
        let mut buffer = [0u8; 256];
        // SAFETY: the buffer is longer than any short date, its length is passed, and the result
        // ends with a null byte if the call succeeds.
        unsafe {
            let made = (library.text)(std::ptr::null(), formatter.0, unix_seconds - EPOCH);
            let made = Owned::new(made, library)?;
            let length = buffer.len() as c_long;
            if (library.c_string)(made.0, buffer.as_mut_ptr().cast(), length, UTF8) == 0 {
                return None;
            }
        }
        let text = CStr::from_bytes_until_nul(&buffer).ok()?.to_str().ok()?;
        Some(super::plain(text)).filter(|text| !text.is_empty())
    }

    /// The formatters created so far, and when the first of them was created.
    type Cache = (Instant, Vec<((Part, bool), Option<Owned>)>);

    pub fn format(unix_seconds: f64, part: Part, greenwich: bool) -> Option<String> {
        thread_local! {
            static CACHE: RefCell<Option<Cache>> = const { RefCell::new(None) };
        }
        CACHE.with_borrow_mut(|cache| {
            if cache.as_ref().is_some_and(|c| c.0.elapsed() > LIFETIME) {
                *cache = None;
                if let Some(library) = library() {
                    // SAFETY: this only discards the cached system time zone.
                    unsafe { (library.reset_time_zone)() }
                }
            }
            let (_, made) = cache.get_or_insert_with(|| (Instant::now(), Vec::new()));
            let key = (part, greenwich);
            let index = made.iter().position(|(k, _)| *k == key).unwrap_or_else(|| {
                made.push((key, formatter(part, greenwich, None)));
                made.len() - 1
            });
            text(made[index].1.as_ref()?, unix_seconds)
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn formats_follow_the_locale() {
            // 2026-12-30 16:00 in Greenwich, a Wednesday.
            let at = 1_798_646_400.0;
            let of = |locale: &CStr, part| {
                text(&formatter(part, true, Some(locale)).unwrap(), at).unwrap()
            };
            assert_eq!(of(c"en_US", Part::Time), "4:00 PM");
            assert_eq!(of(c"en_US", Part::Date), "12/30/26");
            assert_eq!(of(c"en_US", Part::WeekdayAndTime), "Wed 4:00 PM");
            assert_eq!(of(c"en_GB", Part::Time), "16:00");
            assert_eq!(of(c"en_GB", Part::Date), "30/12/2026");
            assert_eq!(of(c"de_DE", Part::DateAndTime), "30.12.26, 16:00");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_shown_without_a_time_zone_and_other_text_is_unchanged() {
        assert_eq!(show_day("undated"), "undated");
        assert_eq!(show_day("2026-02-30"), "2026-02-30");
        let shown = show_day("2026-12-30");
        assert!(shown.contains("30") || !shown.is_ascii(), "{shown}");
    }

    #[test]
    fn special_spaces_and_direction_marks_are_replaced() {
        assert_eq!(plain("4:00\u{202f}PM"), "4:00 PM");
        assert_eq!(plain("\u{200f}30/12"), "30/12");
    }
}
