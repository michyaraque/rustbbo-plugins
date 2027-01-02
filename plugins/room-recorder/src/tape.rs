use std::collections::VecDeque;
use std::rc::Rc;

use plugins::packets::Incoming;

use crate::scene::{Message, Scene};
use crate::things::{Status, Unit};
use crate::wire::Reader;

const REEL: u32 = 15_000;
const SETTLES_IN: u32 = 1_500;
const MOST_BYTES: usize = 8 << 20;
const MOST_MOMENTS: usize = 2_000;
const AT_A_TIME: usize = 128 << 10;
const LITTLE: usize = AT_A_TIME / 4;
const STEP: &str = "mv ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Said,
    CameIn,
    Left,
}

#[derive(Debug, Clone)]
pub struct Moment {
    pub at: u32,
    pub kind: Kind,
    pub who: Box<str>,
    pub figure: Rc<str>,
    pub words: Box<str>,
}

impl Moment {
    fn of(at: u32, kind: Kind, unit: &Unit, words: Box<str>) -> Self {
        Self { at, kind, who: unit.name.clone(), figure: Rc::clone(&unit.figure), words }
    }
}

#[derive(Debug)]
pub struct Beat {
    pub at: u32,
    pub name: Incoming,
    pub body: Box<[u8]>,
}

#[derive(Debug)]
pub struct Reel {
    at: u32,
    start: Scene,
    beats: Vec<Beat>,
    bytes: usize,
}

impl Reel {
    fn new(at: u32, start: Scene, before: Option<&Scene>) -> Self {
        let bytes = start.weight_after(before);
        Self { at, start, beats: Vec::new(), bytes }
    }
}

#[derive(Debug, Default)]
pub struct Tape {
    reels: VecDeque<Rc<Reel>>,
    open: Option<Reel>,
    settles_at: Option<u32>,
    bytes: usize,
    pub moments: VecDeque<Moment>,
}

impl Tape {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    pub const fn is_on(&self) -> bool {
        self.open.is_some()
    }

    pub fn from(&self) -> Option<u32> {
        self.reels.front().map(|reel| reel.at).or_else(|| self.open.as_ref().map(|reel| reel.at))
    }

    pub fn length(&self, now: u32) -> u32 {
        self.from().map_or(0, |from| now.saturating_sub(from))
    }

    fn is_settled(&mut self, now: u32, live: &Scene) -> bool {
        if live.is_empty() || live.units.is_empty() {
            return false;
        }
        now >= *self.settles_at.get_or_insert(now + SETTLES_IN)
    }

    pub fn start(&mut self, now: u32, live: &Scene) {
        if self.open.is_none() && self.is_settled(now, live) {
            self.begin(now, live);
        }
    }

    pub fn begin(&mut self, at: u32, scene: &Scene) {
        self.open = Some(Reel::new(at, scene.clone(), None));
    }

    pub fn follow(&mut self, live: &mut Scene, now: u32, name: Incoming, body: &[u8], longest: u32) -> Option<()> {
        self.hear(now, name, body, live, longest);
        let people = live.units.len();
        live.apply(name, body)?;
        if name == Incoming::Users && live.units.len() == people + 1
            && let Some(unit) = live.units.values().last().filter(|unit| unit.is_user() && self.is_on())
        {
            self.moments.push_back(Moment::of(now, Kind::CameIn, unit, "".into()));
        }
        Some(())
    }

    fn hear(&mut self, now: u32, name: Incoming, body: &[u8], live: &Scene, longest: u32) {
        self.start(now, live);
        if self.open.as_ref().is_some_and(|reel| now.saturating_sub(reel.at) >= REEL) {
            self.roll(now, live);
        }
        let Some(open) = &mut self.open else { return };
        open.bytes += body.len() + size_of::<Beat>();
        open.beats.push(Beat { at: now, name, body: body.into() });
        self.note(now, name, body, live);
        self.trim(now, longest);
    }

    fn roll(&mut self, now: u32, live: &Scene) {
        let next = Reel::new(now, live.clone(), self.open.as_ref().map(|reel| &reel.start));
        if let Some(full) = self.open.replace(next) {
            self.bytes += full.bytes;
            self.reels.push_back(Rc::new(full));
        }
    }

    fn trim(&mut self, now: u32, longest: u32) {
        while let Some(second) = self.reels.get(1).map(|reel| reel.at)
            && (now.saturating_sub(second) >= longest || self.bytes > MOST_BYTES)
            && let Some(old) = self.reels.pop_front()
        {
            self.bytes -= old.bytes;
        }
        let from = self.from().unwrap_or_default();
        while self.moments.len() > MOST_MOMENTS || self.moments.front().is_some_and(|moment| moment.at < from) {
            self.moments.pop_front();
        }
    }

    fn note(&mut self, at: u32, name: Incoming, body: &[u8], live: &Scene) {
        let r = &mut Reader::new(body);
        let moment = match name {
            Incoming::Chat | Incoming::Shout | Incoming::Whisper => {
                let (index, words) = (r.int(), r.text());
                let unit = index.and_then(|index| live.units.get(&index));
                unit.zip(words).map(|(unit, words)| Moment::of(at, Kind::Said, unit, words))
            }
            Incoming::UserRemove => {
                let unit = r.number_in_text().and_then(|index| live.units.get(&index)).filter(|unit| unit.is_user());
                unit.map(|unit| Moment::of(at, Kind::Left, unit, "".into()))
            }
            _ => None,
        };
        self.moments.extend(moment);
    }

    pub fn recorded(&mut self, now: u32, live: &Scene) -> Option<Player> {
        self.roll(now, live);
        let reels: Vec<Rc<Reel>> = self.reels.iter().cloned().collect();
        let (from, coming) = reels.first().map(|reel| (reel.at, Some(reel.start.clone())))?;
        let moments = self.moments.iter().filter(|moment| moment.at <= now).cloned().collect();
        let shown = Scene::default();
        Some(Player { from, to: now, start: from, at: f64::from(from), reels, reel: 0, beat: 0, shown, coming, moments })
    }
}

#[derive(Debug, Clone)]
pub struct Player {
    pub from: u32,
    pub to: u32,
    pub start: u32,
    pub at: f64,
    pub moments: Rc<[Moment]>,
    reels: Vec<Rc<Reel>>,
    reel: usize,
    beat: usize,
    pub shown: Scene,
    coming: Option<Scene>,
}

impl Player {
    pub fn is_over(&self) -> bool {
        self.at >= f64::from(self.to)
    }

    pub fn starting(mut self, start: u32) -> Self {
        self.aim(f64::from(start));
        self.start = self.at as u32;
        self
    }

    pub fn over(self, shown: Scene) -> Self {
        Self { shown, ..self }
    }

    pub fn room(&self) -> i32 {
        self.reels.first().map_or(0, |reel| reel.start.room)
    }

    pub fn weight(&self) -> usize {
        self.reels[self.reel..].iter().map(|reel| reel.bytes).sum()
    }

    pub fn aim(&mut self, at: f64) {
        self.at = at.clamp(f64::from(self.from), f64::from(self.to));
        self.reel = self.reels.iter().rposition(|reel| f64::from(reel.at) <= self.at).unwrap_or_default();
        self.beat = 0;
        self.coming = Some(self.reels[self.reel].start.clone());
    }

    pub const fn is_on_the_way(&self) -> bool {
        self.coming.is_some()
    }

    pub fn come_closer(&mut self) -> Option<Vec<Message>> {
        let mut coming = self.coming.take()?;
        let mut bytes = 0;
        while bytes < AT_A_TIME
            && let Some(beat) = next(&self.reels, &mut self.reel, &mut self.beat, self.at)
        {
            coming.apply(beat.name, &beat.body);
            bytes += beat.body.len() + size_of::<Beat>();
        }
        if bytes > LITTLE {
            self.coming = Some(coming);
            return None;
        }
        let before = std::mem::replace(&mut self.shown, coming);
        Some(before.turned_into(&self.shown))
    }

    pub fn next_beat(&mut self) -> Option<&Beat> {
        next(&self.reels, &mut self.reel, &mut self.beat, f64::INFINITY)
    }

    pub fn go_on(&mut self, time: f64, most: usize) -> Vec<Message> {
        self.at = (self.at + time).min(f64::from(self.to));
        let mut due = Vec::new();
        while let Some(beat) = next(&self.reels, &mut self.reel, &mut self.beat, self.at) {
            due.push((beat.name, beat.body.to_vec()));
        }
        let before = (due.len() > most).then(|| self.shown.clone());
        for (name, body) in &due {
            self.shown.apply(*name, body);
        }
        let changes = before.map(|before| before.turned_into(&self.shown));
        changes.filter(|changes| changes.len() < due.len()).unwrap_or(due)
    }

    pub fn stand_still(&self) -> Vec<Message> {
        let mut body = Vec::new();
        let mut count = 0i32;
        for (&index, unit) in &self.shown.units {
            if let Some(status) = arrived(&unit.status) {
                count += 1;
                body.extend(status.written(index));
            }
        }
        if count == 0 {
            return Vec::new();
        }
        vec![(Incoming::UserUpdate, [count.to_be_bytes().as_slice(), &body].concat())]
    }
}

fn next<'r>(reels: &'r [Rc<Reel>], reel: &mut usize, beat: &mut usize, limit: f64) -> Option<&'r Beat> {
    loop {
        let here = reels.get(*reel)?;
        if let Some(found) = here.beats.get(*beat) {
            if f64::from(found.at) > limit {
                return None;
            }
            *beat += 1;
            return Some(found);
        }
        if reels.get(*reel + 1).is_none_or(|next| f64::from(next.at) > limit) {
            return None;
        }
        (*reel, *beat) = (*reel + 1, 0);
    }
}

fn arrived(status: &Status) -> Option<Status> {
    let step = status.words.split('/').find_map(|word| word.strip_prefix(STEP))?;
    let mut place = step.split(',');
    let (x, y, z) = (place.next()?.trim().parse().ok()?, place.next()?.trim().parse().ok()?, place.next()?.trim());
    let mut there = status.clone();
    there.carry(x, y, z.into());
    Some(there)
}
