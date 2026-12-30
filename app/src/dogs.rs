//! Frank and Wayne. Littermates, black, with brindle legs. Frank: a thin red collar, a long narrow
//! nose, a tongue that comes out at the side, and ears that never agree. Wayne: a broad teal
//! collar, a broad head, a white chest. Drawn from photographs. When nobody has been here for a
//! while they wander in, play, and fall asleep beside Gossamer, and look up when you come back.
//! They have no purpose. They are good dogs.

use crate::event::Ms;
use crate::goose::{shade, Art, Look, SLEEP};
use crate::text::{Row, S};

/// How long the scene takes. After it nothing moves, and Skein sleeps as deeply as they do.
pub const SETTLED: Ms = 19_600;
/// The terminal width that the scene needs. A narrower terminal omits the dogs.
pub const ROOM: usize = 56;
/// The animation interval of the scene.
const TICK: Ms = 90;
/// The column where Wayne stands beside the goose.
const WAYNES_PLACE: isize = 14;
/// The column where Frank stands beside the goose.
const FRANKS_PLACE: isize = 34;

const FRANK_TROT_1: Art = &[
    ".....mmm.........n",
    "...nnnmmm........n",
    "..nonnnm.m.......n",
    "nnnnnnnn........nn",
    "Bnnnnr.........nn.",
    "...p.rnttttttnnn..",
    ".....nnnnnnnnnn...",
    ".....nxn...nnxn...",
    "....xX.x....X.xX..",
    "...w...w...w...w..",
];
const FRANK_TROT_2: Art = &[
    ".....mmm..........",
    "...nnnmm..........",
    "..nonnnmmm.......n",
    "nnnnnnnn.mm.....nn",
    "Bnnnnr.........nn.",
    "...p.rnttttttnnn..",
    ".....nnnnnnnnnn...",
    ".....nxn...nxnn...",
    ".....xX.....Xx....",
    ".....ww.....ww....",
];
const FRANK_BOWS: Art = &[
    "................n.",
    "...............nn.",
    "..........nnnnnn..",
    ".........tnnnnn...",
    "....mmm.ttnnnnn...",
    "..nnnmmmtnnnnnn...",
    ".nonnnmmnnn..xn...",
    "nnnnnnnrnn...Xx...",
    ".pp.nnnnn....x....",
    "..p.xXxX.....X....",
];
const FRANK_ASLEEP_BACK: Art = &[
    "..................",
    "..................",
    "..................",
    "..................",
    "......x.X...x.X...",
    "......X.x...X.x...",
    "......n.n...n.n.nn",
    "nn.nnnrnnnnnnnn..n",
    "nnnnnrnnnnnnnnnnnn",
    ".nmmnnrnnnnnnnnnn.",
];
const WAYNE_WALK_1: Art = &[
    "...nnnn...........",
    "..nnnnmmm........n",
    ".nnnnnmmmm......nn",
    "nnonnnmmmm......n.",
    "nnnnnn.mmm.....nn.",
    ".nnnnUuU......nn..",
    "..wwwuUtttttttn...",
    "..wwwwnnnnnnnnn...",
    "...wwnnnnnnnnnn...",
    "....XY.X...XX.Y...",
];
const WAYNE_WALK_2: Art = &[
    "...nnnn..........n",
    "..nnnnmmm.......nn",
    ".nnnnnmmmm......n.",
    "nnonnnmmmm.....nn.",
    "nnnnnn.mmm....nn..",
    ".nnnnUuU......n...",
    "..wwwuUtttttttn...",
    "..wwwwnnnnnnnnn...",
    "...wwnnnnnnnnnn...",
    ".....XY.....YX....",
];
const WAYNE_ASLEEP: Art = &[
    "..................",
    "..................",
    "..................",
    "..................",
    "..................",
    "...nnnn...........",
    "..nnnnmmuUtttt....",
    ".nnnnnmmUunnnnnn..",
    "BnnnnnnmuUnnnnnnn.",
    ".xXxXwwwwnnxXxnnnn",
];
const WAYNE_SNIFFS: Art = &[
    "...............nn.",
    "................n.",
    "...............nn.",
    ".....ttttttttnnn..",
    "...mUunnnnnnnnn...",
    ".nnmmUwnnnnnnnn...",
    "nnnmmmwwnnnnnnn...",
    "nonnmmwXn...Xnn...",
    "nnnn.m.XY...YX....",
    ".nn....YX...XY....",
];
const FRANK_UP: Art = &[
    "nn........nn",
    "nnn......nnn",
    "nin......nin",
    "ninn....nnin",
    ".nnnnnnnnnn.",
    "...onnnno...",
    "...nnnnnn...",
    "....nBBn....",
    "...rrrrrr...",
    "..xXnwwnXx..",
];
const FRANK_GRINS: Art = &[
    "............",
    ".mm.nnnn.mm.",
    "mmmnnnnnnmmm",
    "mm.onnnno.mm",
    "...nnnnnn...",
    "...nnBBnn...",
    "...nwwwwn...",
    "...rrpprr...",
    "..nnnppnnn..",
    "..xX.pp.Xx..",
];

const FRANK_TILT: Art = &[
    "nn......nn..",
    "nnn....nnn..",
    "nin....nin..",
    ".ninnnnnin..",
    "..nnnnnnnn..",
    "...nnnnno...",
    "...onnnnn...",
    "....nBBn....",
    "...rrrrrr...",
    "..xXnwwnXx..",
];
const WAYNE_DOWN: Art = &[
    "..nnnnnnnn..",
    ".nnnnnnnnnn.",
    "mnnnnnnnnnnm",
    "mmnnonnonnmm",
    "mmnnnnnnnnmm",
    "m.nnnBBnnn.m",
    "...nnnnnn...",
    "..UuVUuVUu..",
    "..uUuUuUuU..",
    "..xXwwwwXx..",
];
const WAYNE_TILT: Art = &[
    "........nn..",
    ".nnnnnnnnnn.",
    "nnnnnnnnninn",
    "mnnnnnnnonn.",
    "mmnnonnnnnn.",
    "mm.nnnBBnn..",
    "m...nnnnn...",
    "..UuVUuVUu..",
    "..uUuUuUuU..",
    "..xXwwwwXx..",
];
const FRANK_SITS: Art = &[
    "..nn.nn...........",
    "..nn.nn...........",
    "..nnnnn...........",
    ".nonnnnn..........",
    "nnnnnnnn..........",
    "Bnnnn.r...........",
    "..p.nrntt.....nn..",
    "..pp.wnnnnn.....n.",
    "....nxnnnnnnn...n.",
    "....wX.wXnnnnnnnn.",
];
const FRANK_YAWNS: Art = &[
    "....mm............",
    "...nnmm...........",
    "Bnnnnnmm..........",
    ".ppnnn.m..........",
    ".pp.nn............",
    "nnnnnnr...........",
    "....rnttn.........",
    "....wwnnnnn...nn..",
    "....wn.nnnnn...n..",
    "...xX.xXnnnnnnnn..",
];
const FRANK_SPRAWLS: Art = &[
    "..................",
    "..................",
    "..................",
    "..................",
    "..................",
    "..................",
    "......nttttttn....",
    ".mmm.rnnnnnnnnnn..",
    "nnnnnrwnnnnnnnnnnn",
    "Bnonn.xXxXxw.xXxXw",
];
const WAYNE_YAWNS: Art = &[
    ".....mm...........",
    "....nnmm..........",
    "..nnnnmm..........",
    "Bnnnnnmm..........",
    ".ppnnnnuUtttt.....",
    ".pppnnnUunnnnnn...",
    ".ppnnn.uUnnnnnnn..",
    "nnnnn.wwwnnnnnnnn.",
    ".....wwwwnnnnnnnnn",
    ".xXxXxwwnnnxXxnnnn",
];
const TOGETHER: Art = &[
    "..............................",
    ".....nnnn....nnn..............",
    "....nttttnuUnnnnn.............",
    "...nttnnnwUunmmnnn............",
    "...nnnnnnwuUnmmnnnn..ttt......",
    "..nxnnnnnw.mmnnnmmnrnntttnnn..",
    ".nxXnnn..mmnnnnmiinrnnnttnnnn.",
    ".xXn...nnnnnnnnnnwwrnnnnnnnnn.",
    "XxX..Bnnnnnnnxnxnnwnnnnxnnnnnn",
    ".xX......xXxXx.wwnn.nnxXxXxnnn",
];

struct Stage {
    /// The width in columns.
    w: usize,
    /// Drawing letters in row-major order, one per pixel. `.` is empty.
    dots: Vec<u8>,
}

impl Stage {
    const H: usize = 10;

    /// Draw `art` at `left`, mirrored when `turned`. The art is bottom-aligned, so every figure
    /// stands on the same ground regardless of its height.
    fn put(&mut self, art: Art, left: isize, turned: bool) {
        for (row, line) in art.iter().enumerate() {
            let row_index = Self::H - art.len() + row;
            for (column, byte) in line.bytes().enumerate().filter(|(_, byte)| *byte != b'.') {
                let column = if turned {
                    line.len() - 1 - column
                } else {
                    column
                };
                if let Some(at) = left
                    .checked_add_unsigned(column)
                    .and_then(|x| usize::try_from(x).ok())
                    .filter(|x| *x < self.w)
                {
                    self.dots[row_index * self.w + at] = byte;
                }
            }
        }
    }

    /// Convert the stage to half-block rows, stopping each row after its last drawn cell so that
    /// the drawing costs no more width than it uses.
    fn rows(&self, yarn: u8) -> Vec<Row> {
        let dot = |x: usize, y: usize| shade(self.dots[y * self.w + x], yarn);
        (0..Self::H / 2)
            .map(|r| {
                let end = (0..self.w)
                    .rev()
                    .find(|&x| dot(x, 2 * r) != 0 || dot(x, 2 * r + 1) != 0)
                    .map_or(0, |x| x + 1);
                (0..end)
                    .map(|x| (S::Pixel(dot(x, 2 * r), dot(x, 2 * r + 1)), " ".to_string()))
                    .collect()
            })
            .collect()
    }
}

/// From one place to another in a given time. The walk stops at `to` once `takes` has passed.
fn walk(time: Ms, from: isize, to: isize, takes: Ms) -> isize {
    from + (to - from) * time.min(takes) as isize / takes.max(1) as isize
}

/// `time`: since they came. `awake`: since somebody came back, if somebody did. `day` picks one of
/// three endings: they curl up together; the same, once Frank has bothered Wayne; or Frank, having
/// bothered Wayne, sleeps on his back. `next` is a delay from `time`, unlike the other drawings,
/// and `awake` is ignored until the scene has settled.
pub fn scene(time: Ms, awake: Option<Ms>, width: usize, yarn: u8, day: u64) -> Look {
    let width = width.min(100);
    let mut stage = Stage {
        w: width,
        dots: vec![b'.'; width * Stage::H],
    };
    stage.put(SLEEP, 0, false);
    if let Some(since) = awake.filter(|_| time >= SETTLED) {
        // Frank is beside himself, both ears up, then all tongue. Wayne takes a moment, then raises
        // one ear. After that they just look at you.
        let frank = match since {
            0..=2_399 if (since / 240) % 2 == 1 => FRANK_TILT,
            2_400..=3_599 => FRANK_TILT,
            0..=2_399 => FRANK_UP,
            _ => FRANK_GRINS,
        };
        stage.put(
            if since < 700 { WAYNE_DOWN } else { WAYNE_TILT },
            WAYNES_PLACE + 2,
            false,
        );
        stage.put(frank, FRANKS_PLACE - 4, false);
        let next = match since {
            0..=2_399 => Some(240 - since % 240),
            2_400..=3_599 => Some(3_600 - since),
            _ => None,
        };
        return Look {
            rows: stage.rows(yarn),
            next,
        };
    }
    let legs = |every: Ms| (time / every).is_multiple_of(2);
    let (door, far) = (width as isize, width as isize - 19);
    let (wp, fp) = (WAYNES_PLACE, FRANKS_PLACE);
    let bothers = !day.is_multiple_of(3);
    if time >= SETTLED && day % 3 != 2 {
        stage.put(TOGETHER, wp, false);
        return Look {
            rows: stage.rows(yarn),
            next: None,
        };
    }
    // Wayne takes his time, says hello to the goose, and is easily talked into playing.
    let amble = if legs(260) {
        WAYNE_WALK_1
    } else {
        WAYNE_WALK_2
    };
    let (wayne, x, turned) = match time {
        0..=1_199 => (amble, door, false),
        1_200..=6_599 => (amble, walk(time - 1_200, door, wp - 1, 5_400), false),
        6_600..=8_199 => (WAYNE_SNIFFS, if legs(400) { wp - 2 } else { wp - 1 }, false),
        8_200..=11_699 => (amble, wp, true),
        11_700..=13_099 => (amble, walk(time - 11_700, wp, far - 20, 1_400), true),
        13_100..=14_799 => (amble, walk(time - 13_100, far - 20, wp, 1_700), false),
        16_800..=18_599 if bothers => (
            if legs(700) { WAYNE_DOWN } else { WAYNE_TILT },
            wp + 2,
            false,
        ),
        14_800..=15_999 => (WAYNE_YAWNS, wp, false),
        _ => (WAYNE_ASLEEP, wp, false),
    };
    stage.put(wayne, x, turned);
    // Frank does not take his time.
    let trot = if legs(140) {
        FRANK_TROT_1
    } else {
        FRANK_TROT_2
    };
    let (frank, x, turned) = match time {
        0..=1_799 => (trot, walk(time, door, fp - 3, 1_800), false),
        1_800..=3_199 => (FRANK_SITS, fp - 3, false),
        3_200..=4_899 => (trot, walk(time - 3_200, fp - 3, far, 1_700), true),
        4_900..=6_599 => (trot, walk(time - 4_900, far, fp + 1, 1_700), false),
        // Wayne sees to the goose. Frank is exhausted, for as long as that takes.
        6_600..=8_199 => (FRANK_SPRAWLS, fp + 1, false),
        // Play?
        8_200..=11_199 => (if legs(520) { FRANK_BOWS } else { FRANK_SITS }, fp, false),
        11_200..=12_899 => (trot, walk(time - 11_200, fp, far, 1_700), true),
        12_900..=14_599 => (trot, walk(time - 12_900, far, fp, 1_700), false),
        // Round and round, as one must before lying down.
        14_600..=16_799 => (trot, fp, (time / 300) % 2 == 1),
        // Is Wayne asleep? He should be asked.
        16_800..=18_599 if bothers => (
            if legs(420) { FRANK_BOWS } else { FRANK_SITS },
            fp - 2,
            false,
        ),
        16_800..=17_999 => (trot, fp, (time / 300) % 2 == 1),
        18_000..=18_599 => (FRANK_YAWNS, fp, false),
        18_600..=SETTLED => (FRANK_YAWNS, fp, false),
        _ => (
            if day % 6 == 2 {
                FRANK_SPRAWLS
            } else {
                FRANK_ASLEEP_BACK
            },
            fp,
            false,
        ),
    };
    stage.put(frank, x, turned);
    Look {
        rows: stage.rows(yarn),
        next: (time < SETTLED).then_some(TICK),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dogs_scene_animates_settles_wakes_and_resettles_deterministically() {
        // Frank appears immediately at t=0 across 5 half-block rows and schedules another frame.
        let start = scene(0, None, 100, 0, 0);
        assert_eq!(start.rows.len(), 5);
        assert_eq!(start.next, Some(TICK));
        assert!(start.rows.iter().any(|r| !r.is_empty()));

        // Once past SETTLED, every day ending stops scheduling timers (`next == None`) so
        // an idle terminal consumes zero CPU wakeups.
        for day in 0..6 {
            let at_settled = scene(SETTLED, None, 100, 0, day);
            let settled = scene(SETTLED + 1, None, 100, 0, day);
            let later = scene(SETTLED + 5_000, None, 100, 0, day);
            assert_eq!(
                at_settled.next, None,
                "day {day} must stop scheduling ticks"
            );
            assert_eq!(settled.next, None, "day {day} must stop scheduling ticks");
            assert_eq!(later.next, None);
            assert_eq!(
                settled.rows, later.rows,
                "day {day} frame must stay static once settled"
            );
            assert!(
                settled.rows.iter().filter(|r| !r.is_empty()).count() >= 2,
                "day {day} must draw the sleeping scene"
            );
        }

        // When the user returns after settling, Frank and Wayne look up, animate, and resettle.
        let awake = scene(SETTLED, Some(0), 100, 0, 0);
        assert!(awake.next.is_some());
        assert_eq!(awake.rows.iter().filter(|r| !r.is_empty()).count(), 5);
        assert_ne!(awake.rows, scene(SETTLED, None, 100, 0, 0).rows);

        let resettled = scene(SETTLED, Some(3_600), 100, 0, 0);
        assert_eq!(resettled.next, None);
        assert_eq!(resettled.rows, scene(SETTLED, Some(10_000), 100, 0, 0).rows);
    }
}
