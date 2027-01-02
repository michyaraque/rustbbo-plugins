//! How far a building is, and about how long the rest takes.

use plugins::prelude::*;

const STAGES: usize = 6;
/// The bar only ends when all is done.
const ALMOST: f64 = 0.99;
/// Until so much is done, the usual time counts more than the one it takes here.
const USUAL_MS: f64 = 20_000.0;
/// The bar is under the text from here on.
const UNDER_THE_TEXT: f64 = 0.53;
const MINUTE: u64 = 60;
const SHORT: u64 = 90;
const VERY_SHORT: u64 = 10;
const FULL: Color = Color::of(0x2a_7d_46);
const STOPPED: Color = Color::of(0xb3_26_1e);
const EMPTY: Color = Color::of(0xd5_d5_cf);
const EDGE: Color = Color::of(0x8c_8c_86);

/// The parts of a building that take long, in the order in which they come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Walls,
    Placing,
    Wired,
    States,
    Moving,
    /// The variables, the special furni and the last checks.
    Rest,
}

/// How long each part takes in all, in thousandths of a second, and how much of it is done.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Progress {
    whole: [f64; STAGES],
    done: [f64; STAGES],
}

impl Progress {
    pub fn expect(&mut self, stage: Stage, ms: f64) {
        self.whole[stage as usize] = ms;
    }

    /// So many of all of them are done, and what comes before is finished.
    pub fn go(&mut self, stage: Stage, done: usize, all: usize) {
        self.done[..stage as usize].fill(1.0);
        let part = &mut self.done[stage as usize];
        *part = part.max(done as f64 / all.max(1) as f64).min(1.0);
    }

    pub fn has_begun(&self, stage: Stage) -> bool {
        self.done[stage as usize..].iter().any(|part| *part > 0.0)
    }

    fn whole_ms(&self) -> f64 {
        self.whole.iter().sum()
    }

    fn done_ms(&self) -> f64 {
        self.whole.iter().zip(self.done).map(|(whole, done)| whole * done).sum()
    }
}

/// What the small window shows of it.
#[derive(Default)]
pub struct Gauge {
    progress: Progress,
    since: Option<Duration>,
    /// It never goes back, although there is more to do than it seemed.
    part: f64,
    is_trouble: bool,
}

impl Gauge {
    pub fn follow(&mut self, progress: Progress, now: Duration) {
        let whole = progress.whole_ms();
        if whole > 0.0 {
            self.since.get_or_insert(now);
            self.part = self.part.max(progress.done_ms() / whole).min(ALMOST);
        }
        self.progress = progress;
    }

    pub fn end(&mut self, is_trouble: bool) {
        self.is_trouble = is_trouble;
        if !is_trouble {
            self.part = 1.0;
        }
    }

    pub fn percent(&self) -> u32 {
        (self.part * 100.0) as u32
    }

    /// At the pace of this time and of this hotel.
    pub fn left(&self, now: Duration) -> Option<String> {
        let spent = now.saturating_sub(self.since?).as_secs_f64() * 1_000.0;
        let done = self.progress.done_ms();
        let pace = (spent + USUAL_MS) / (done + USUAL_MS);
        let seconds = ((self.progress.whole_ms() - done) * pace / 1_000.0) as u64;
        Some(match seconds {
            0..VERY_SHORT => "Almost done".into(),
            VERY_SHORT..SHORT => format!("About {} s left", seconds.next_multiple_of(VERY_SHORT)),
            _ => format!("About {} min left", seconds.div_ceil(MINUTE)),
        })
    }

    pub fn draw(&self, draw: &mut Sketch, (width, height): (u32, u32)) {
        draw.rect((0, 0), (width, height)).color(EMPTY).border(EDGE).round(4);
        let full = (f64::from(width - 2) * self.part) as u32;
        if full > 0 {
            draw.rect((1, 1), (full, height - 2)).color(if self.is_trouble { STOPPED } else { FULL }).round(3);
        }
        let color = if self.part > UNDER_THE_TEXT { Color::WHITE } else { Color::BLACK };
        draw.text(format!("{} %", self.percent()), (width as i32 / 2, height as i32 / 2)).size(11).bold().centred().color(color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn it_never_goes_back_and_only_the_end_is_whole() {
        let (mut progress, mut gauge) = (Progress::default(), Gauge::default());
        gauge.follow(progress, at(0));
        assert_eq!((gauge.percent(), gauge.left(at(5))), (0, None), "nothing is known yet");
        progress.expect(Stage::Placing, 50_000.0);
        progress.expect(Stage::Moving, 50_000.0);
        progress.go(Stage::Placing, 5, 10);
        gauge.follow(progress, at(0));
        assert_eq!(gauge.percent(), 25);
        progress.go(Stage::Placing, 2, 10);
        gauge.follow(progress, at(1));
        assert_eq!(gauge.percent(), 25);
        progress.go(Stage::Moving, 1, 2);
        gauge.follow(progress, at(2));
        assert_eq!(gauge.percent(), 75, "what comes before is finished");
        progress.expect(Stage::Moving, 500_000.0);
        gauge.follow(progress, at(3));
        assert_eq!(gauge.percent(), 75, "there is more than it seemed");
        progress.go(Stage::Rest, 1, 1);
        gauge.follow(progress, at(4));
        assert_eq!(gauge.percent(), 99);
        gauge.end(false);
        assert_eq!(gauge.percent(), 100);
    }

    #[test]
    fn a_slow_hotel_makes_the_rest_longer() {
        let mut progress = Progress::default();
        progress.expect(Stage::Placing, 600_000.0);
        let mut gauge = Gauge::default();
        gauge.follow(progress, at(100));
        assert_eq!(gauge.left(at(100)).as_deref(), Some("About 10 min left"));
        progress.go(Stage::Placing, 1, 2);
        gauge.follow(progress, at(1_020));
        assert_eq!(gauge.left(at(1_020)).as_deref(), Some("About 15 min left"), "it takes three times as long");
        progress.go(Stage::Placing, 58, 60);
        gauge.follow(progress, at(690));
        assert_eq!(gauge.left(at(690)).as_deref(), Some("About 20 s left"));
        progress.go(Stage::Placing, 1, 1);
        gauge.follow(progress, at(700));
        assert_eq!(gauge.left(at(700)).as_deref(), Some("Almost done"));
    }
}
