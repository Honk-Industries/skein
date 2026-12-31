//! Gossamer. A skein is yarn, and it is also geese in flight; her name is a fine thread and the
//! goose summer it comes from.
//!
//! Her rules: what she does always follows from something true. She moves when something arrives,
//! idles when nothing does, and sleeps when you are away, and then the process sleeps too. She may
//! bring a question, but she never stands beside one: nothing here may sway a decision.

use crate::event::Ms;
use crate::text::{yarn_pair, Row, S};

pub type Art = &'static [&'static str];

const STAND: Art = &[
    ".....bbb...",
    ".....bebkk.",
    ".....bbb...",
    "......ss...",
    ".d.bbbss...",
    "..bbddbl...",
    "...bbll....",
    "....f.f....",
];
const BLINK: Art = &[
    ".....bbb...",
    ".....bbbkk.",
    ".....bbb...",
    "......ss...",
    ".d.bbbss...",
    "..bbddbl...",
    "...bbll....",
    "....f.f....",
];
const LOOK_BACK: Art = &[
    ".....bbb...",
    "...kkbeb...",
    ".....bbb...",
    "......ss...",
    ".d.bbbss...",
    "..bbddbl...",
    "...bbll....",
    "....f.f....",
];
const STEP_1: Art = &[
    "...........",
    ".....bbb...",
    ".....bebkk.",
    "......ss...",
    ".d.bbbss...",
    "..bbddbl...",
    "...bbll....",
    "...f...f...",
];
const STEP_2: Art = &[
    ".....bbb...",
    ".....bebkk.",
    ".....bbb...",
    "......ss...",
    ".d.bbbss...",
    "..bbddbl...",
    "...bbll....",
    ".....f.....",
];
const HONK: Art = &[
    ".....bbb.k.",
    ".....bebk..",
    ".....bbb.k.",
    "......bb...",
    "......ss...",
    "d.bbbbss...",
    ".bbddbl....",
    "...f.f.....",
];
const LETTER: Art = &[
    ".....bbb...",
    ".....bebkww",
    ".....bbb.ww",
    "......ss...",
    ".d.bbbss...",
    "..bbddbl...",
    "...bbll....",
    "....f.f....",
];
pub const SLEEP: Art = &[
    "...........",
    "...........",
    "...........",
    "...bbb.....",
    "..bbbbsbb..",
    ".dbkkbbbbd.",
    "..bbddbbb..",
    "...bbbbb...",
];
const CAP: Art = &[
    ".....wss...",
    ".....sss...",
    ".....bebkk.",
    ".....bbb...",
    "......ss...",
    ".d.bbbss...",
    "..bbddbl...",
    "...bfbf....",
];
const MINI_1: Art = &["...bbk.", "....s..", "dbbbb..", "..f.f.."];
const MINI_2: Art = &[".......", "...bbk.", "dbbbs..", ".f...f."];
const MINI_3: Art = &["...bbk.", "....s..", "dbbbb..", "...f..."];
const MINI_LOOK: Art = &["..kbb..", "....s..", "dbbbb..", "..f.f.."];
const MINI_WIND: Art = &["...bbkS", "....sS.", "dbbbb..", "..f.f.."];
const MINI_SIT: Art = &[".......", "...bbk.", "dbbbs..", "bbbbb.."];
const MINI_FLAP: Art = &["d..bbk.", "dd..s..", ".dbbb..", "..f.f.."];
const MINI_HONK: Art = &["...bb.k", "....sk.", "dbbbb..", "..f.f.."];

/// The terminal color for a letter in a drawing. Black is unused because the terminal background
/// may be black. A letter without an entry returns 0, which the renderer treats as transparent.
pub fn shade(byte: u8, yarn: u8) -> u8 {
    let (bright, dark) = yarn_pair(yarn);
    match byte {
        b'b' => 246,
        b'd' => 243,
        b'l' => 251,
        b'k' | b'f' => 172,
        b'e' => 235,
        b'w' => 255,
        b's' => bright,
        b'S' => dark,
        // Two black dogs: the coat, its sheen, brown eyes, brindle light and dark, two collars.
        b'n' => 239,
        b'm' => 243,
        b'o' => 130,
        b'x' => 137,
        b'X' => 94,
        b'y' => 95,
        b'Y' => 237,
        b't' => 241,
        b'p' => 211,
        // The inside of an ear, and the light in Wayne's collar.
        b'i' => 138,
        b'V' => 153,
        b'B' => 234,
        // Collars with a pattern: red and orange for Frank, blue and turquoise for Wayne.
        b'r' => 160,
        b'R' => 202,
        b'u' => 33,
        b'U' => 44,
        _ => 0,
    }
}

/// Convert two rows of pixels into half blocks, so that each character cell holds both rows.
fn draw(art: Art, yarn: u8) -> Vec<Row> {
    let color = |b: u8| shade(b, yarn);
    art.chunks(2)
        .map(|two| {
            let (top, bottom) = (
                two[0].as_bytes(),
                two.get(1).map_or(&[][..], |l| l.as_bytes()),
            );
            (0..top.len())
                .map(|i| {
                    (
                        S::Pixel(color(top[i]), bottom.get(i).map_or(0, |b| color(*b))),
                        " ".to_string(),
                    )
                })
                .collect()
        })
        .collect()
}

/// The width of a full-size drawing, in columns.
pub const WIDE: usize = 11;

/// Move a drawing by `by` columns. A positive value pads the left edge with blanks, and a negative
/// value discards the cells that pass beyond it.
fn shifted(rows: Vec<Row>, by: isize) -> Vec<Row> {
    rows.into_iter()
        .map(|r| {
            if by >= 0 {
                [vec![(S::Plain, " ".repeat(by as usize))], r].concat()
            } else {
                r.into_iter().skip(by.unsigned_abs()).collect()
            }
        })
        .collect()
}

/// A drawing, and when the next one replaces it. `next` is an absolute time on the same scale as
/// `now`, except in `crate::dogs::scene`, which reports a delay. `None`: nothing moves until an
/// event arrives.
pub struct Look {
    pub rows: Vec<Row>,
    pub next: Option<Ms>,
}

/// Whether a key was pressed less than `wait` ago.
pub fn is_awake(now: Ms, key: Ms, wait: Ms) -> bool {
    now.saturating_sub(key) < wait
}

/// Late in December she wears her cap.
fn capped(now: Ms) -> bool {
    let (month, day) = crate::view::month_day(now);
    (month == 12 && day >= 20) || (month == 1 && day <= 2)
}

/// How long she stays awake without a key at the door.
const AWAKE: Ms = 25_000;
/// After this long without a key at the door, company comes.
pub const COMPANY: Ms = 70_000;
const WALK_IN: Ms = 960;

/// At the door, which is the start page. `opened` and `key` are the times when Skein was opened and
/// when a key was last pressed. `honk` is the time when the greeting honk ends, and `letter` marks
/// a thread that is waiting on a question.
pub fn greeting(now: Ms, opened: Ms, key: Ms, honk: Ms, letter: bool, yarn: u8) -> Look {
    let elapsed = now.saturating_sub(opened);
    if elapsed < WALK_IN {
        let step = elapsed / 120;
        let art = if step.is_multiple_of(2) {
            STEP_1
        } else {
            STEP_2
        };
        return Look {
            rows: shifted(draw(art, yarn), step as isize - 8),
            next: Some(opened + (step + 1) * 120),
        };
    }
    if now < honk {
        return Look {
            rows: draw(HONK, yarn),
            next: Some(honk),
        };
    }
    let quiet = now.saturating_sub(key.max(opened));
    if quiet >= AWAKE {
        let company = key.max(opened) + COMPANY;
        return Look {
            rows: draw(SLEEP, yarn),
            next: (now < company).then_some(company),
        };
    }
    let rest = if letter {
        LETTER
    } else if capped(now) {
        CAP
    } else {
        STAND
    };
    // Irregular, as with anything alive: when, how long, what.
    const LIFE: [(Ms, Ms, Art); 7] = [
        (1_900, 130, BLINK),
        (4_300, 900, LOOK_BACK),
        (5_330, 120, BLINK),
        (9_100, 140, BLINK),
        (12_400, 1_300, LOOK_BACK),
        (16_800, 130, BLINK),
        (22_000, 1_800, BLINK),
    ];
    let since = key.max(opened);
    for (at, long, art) in LIFE {
        if quiet < at {
            return Look {
                rows: draw(rest, yarn),
                next: Some(since + at),
            };
        }
        if quiet < at + long && !(letter && std::ptr::eq(art, LOOK_BACK)) {
            return Look {
                rows: draw(art, yarn),
                next: Some(since + at + long),
            };
        }
    }
    Look {
        rows: draw(rest, yarn),
        next: Some(since + AWAKE),
    }
}

/// On the way out, once and still.
pub fn farewell(quiet: bool, yarn: u8) -> Vec<Row> {
    let rows = draw(if quiet { SLEEP } else { LETTER }, yarn);
    // Asleep she is low; no need for the air above her.
    rows.into_iter().skip(usize::from(quiet)).collect()
}

/// On an empty desk.
pub fn asleep(yarn: u8) -> Vec<Row> {
    draw(SLEEP, yarn)
}

/// Two rows next to the description of the current activity. `last` is the last event of the
/// thread, `pulse` counts its events, and `flows` says whether text is being received.
pub fn at_work(now: Ms, last: Ms, pulse: u32, flows: bool, honk: Ms, yarn: u8) -> Look {
    if now < honk {
        return Look {
            rows: draw(MINI_HONK, yarn),
            next: Some(honk),
        };
    }
    if flows && now < last + 1_500 {
        // One step for each arrival. Her legs tell how fast it comes.
        let art = [MINI_1, MINI_2, MINI_3, MINI_2][pulse as usize % 4];
        return Look {
            rows: draw(art, yarn),
            next: Some(last + 1_500),
        };
    }
    let quiet = now.saturating_sub(last);
    let (art, beat) = match quiet {
        0..=9_999 => (
            [MINI_1, MINI_WIND, MINI_WIND, MINI_1][(quiet / 380) as usize % 4],
            380,
        ),
        10_000..=29_999 => (
            [MINI_1, MINI_LOOK, MINI_1, MINI_1][(quiet / 1_200) as usize % 4],
            1_200,
        ),
        // She sits down. Nothing to see until something comes.
        _ => {
            return Look {
                rows: draw(MINI_SIT, yarn),
                next: None,
            }
        }
    };
    Look {
        rows: draw(art, yarn),
        next: Some(last + (quiet / beat + 1) * beat),
    }
}

/// The end of something long: she spreads her wings, once.
pub fn flourish(now: Ms, until: Ms, yarn: u8) -> Look {
    let left = until.saturating_sub(now);
    let art = if (left / 180).is_multiple_of(2) {
        MINI_1
    } else {
        MINI_FLAP
    };
    Look {
        rows: draw(art, yarn),
        next: Some(now + left % 180 + 1),
    }
}

pub const SIT_AFTER: Ms = 10_000;

/// A skein of geese: one bird for each subagent that is at work, in formation. They land when they
/// are done. Wings move when something arrives.
pub fn flock(birds: usize, pulse: u32, yarn: u8, width: usize) -> Vec<Row> {
    const H: usize = 5;
    let fit = (width / 6).max(1) * H;
    let shown = birds.min(fit);
    let deep = shown.div_ceil(H);
    let width = deep * 6 + 6;
    let mut grid = vec![vec![' '; width]; H];
    for index in 0..shown {
        let (column, row_in_wing) = (index / H, index % H);
        // The tip first, then alternately above and below it.
        let wing_offset = row_in_wing.div_ceil(2);
        let row = if row_in_wing % 2 == 1 {
            H / 2 - wing_offset
        } else {
            H / 2 + wing_offset
        };
        let position = (deep - 1 - column) * 6 + (H / 2 - wing_offset) * 2;
        grid[row][position] = if (index as u32 * 7 + pulse / 2) % 5 < 2 {
            '^'
        } else {
            'v'
        };
    }
    grid.retain(|r| r.iter().any(|c| *c != ' '));
    grid.into_iter()
        .map(|r| {
            vec![(
                S::Yarn(yarn),
                r.into_iter().collect::<String>().trim_end().to_string(),
            )]
        })
        .collect()
}

/// The file that records that she was invited. An invitation is the user's choice, so it is kept
/// with the settings. She does not come uninvited, and neither do the dogs.
fn mark() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join(".config/skein/pets"))
}

/// If the file cannot be read, there is no invitation, so she stays away.
fn is_invited_at(file: &std::path::Path) -> bool {
    file.try_exists().unwrap_or(false)
}

pub fn is_invited() -> bool {
    mark().is_some_and(|file| is_invited_at(&file))
}

/// Whether the environment rules out pets altogether, whatever else asks for them.
pub fn is_disabled() -> bool {
    std::env::var("SKEIN_GOOSE").as_deref() == Ok("0")
}

/// Record whether she is invited. `here` creates the marker file with a private directory, and
/// otherwise the marker is removed.
fn keep_at(file: &std::path::Path, here: bool) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    let done = if here {
        let dir = file.parent().unwrap_or(file);
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .and_then(|()| std::fs::write(file, ""))
    } else {
        std::fs::remove_file(file).or_else(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(error)
            }
        })
    };
    done.map_err(|error| format!("{}: {error}", file.display()))
}

pub fn keep(here: bool) -> Result<(), String> {
    let file = mark().ok_or("HOME is not set")?;
    keep_at(&file, here)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn invitation_persists_is_withdrawn_and_is_ignored_when_unreadable() {
        let base = std::env::temp_dir().join(format!("skein-goose-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let settings = base.join(".config/skein");
        let file = settings.join("pets");

        assert!(!is_invited_at(&file), "hidden by default");
        keep_at(&file, true).unwrap();
        assert!(is_invited_at(&file), "stays once invited");

        // If the settings directory cannot be read, the pets stay hidden.
        std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(0o000)).unwrap();
        assert!(!is_invited_at(&file), "unreadable marker stays hidden");
        std::fs::set_permissions(&settings, std::fs::Permissions::from_mode(0o700)).unwrap();

        // Hiding removes the marker and is idempotent.
        keep_at(&file, false).unwrap();
        assert!(!is_invited_at(&file));
        keep_at(&file, false).unwrap();

        // Unwritable parent reports an error instead of panicking.
        let readonly = base.join("readonly");
        std::fs::create_dir_all(&readonly).unwrap();
        std::fs::set_permissions(&readonly, std::fs::Permissions::from_mode(0o500)).unwrap();
        assert!(keep_at(&readonly.join(".config/skein/pets"), true).is_err());
        std::fs::set_permissions(&readonly, std::fs::Permissions::from_mode(0o700)).unwrap();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn greeting_and_at_work_stop_scheduling_timers_when_idle() {
        // Greeting walks in, blinks/idles, sleeps at AWAKE, and schedules COMPANY.
        let awake = greeting(500, 0, 0, 0, false, 0);
        assert!(awake.next.is_some());
        let sleeping = greeting(AWAKE, 0, 0, 0, false, 0);
        assert_eq!(sleeping.next, Some(COMPANY));
        let company = greeting(COMPANY, 0, 0, 0, false, 0);
        assert_eq!(company.next, None);

        // At-work sits down with no timer after 30s of inactivity.
        assert!(at_work(1_000, 0, 1, true, 0, 0).next.is_some());
        assert_eq!(at_work(35_000, 0, 1, false, 0, 0).next, None);
    }
}
