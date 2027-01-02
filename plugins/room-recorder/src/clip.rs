use plugins::api::HotelName;
use plugins::packets::Incoming;
use plugins::saved;

use crate::pack::{pack, unpack};
use crate::scene::{Message, Scene};
use crate::tape::{Player, Tape};
use crate::wire::{Reader, Writer};

const MARK: &[u8; 8] = b"ROOMREC1";
const BLOCK: usize = 64 << 10;
const LARGEST_BLOCK: usize = 8 << 20;
const END: u8 = u8::MAX;

#[saved]
pub struct Clip {
    pub id: u32,
    pub name: String,
    pub room: String,
    pub hotel: Option<HotelName>,
    pub when: String,
    pub length: u32,
    pub bytes: u32,
}

impl Clip {
    pub fn file(&self) -> String {
        format!("{}.clip", self.id)
    }
}

pub struct Saver {
    player: Player,
    opening: std::vec::IntoIter<Message>,
    names: Vec<Incoming>,
    file: Vec<u8>,
    told: u32,
}

impl Saver {
    pub fn new(player: Player) -> Self {
        let start = player.start;
        let player = player.starting(start).over(Scene::default());
        Self { told: start, player, opening: Vec::new().into_iter(), names: Vec::new(), file: MARK.to_vec() }
    }

    pub fn weight(&self) -> usize {
        self.player.weight()
    }

    pub fn part(&self) -> f32 {
        let (start, to) = (self.player.start, self.player.to);
        (self.told - start) as f32 / (to - start).max(1) as f32
    }

    pub fn go_on(&mut self) -> Option<Vec<u8>> {
        if self.player.is_on_the_way() {
            self.opening = self.player.come_closer().unwrap_or_default().into_iter();
            return None;
        }
        let mut block = Writer::default();
        let start = self.player.start;
        let is_over = loop {
            if block.0.len() >= BLOCK {
                break false;
            }
            if let Some((name, body)) = self.opening.next() {
                self.put(&mut block, name, 0, &body);
                continue;
            }
            let Some(beat) = self.player.next_beat() else {
                block.byte(END).int((self.player.to - start) as i32);
                break true;
            };
            let (name, at, body) = (beat.name, beat.at, beat.body.clone());
            self.told = at;
            self.put(&mut block, name, at.saturating_sub(start) + 1, &body);
        };
        let packed = pack(&block.0);
        let mut w = Writer::default();
        w.int(block.0.len() as i32).int(packed.len() as i32).raw(&packed);
        self.file.extend_from_slice(&w.done());
        is_over.then(|| std::mem::take(&mut self.file))
    }

    fn put(&mut self, block: &mut Writer, name: Incoming, at: u32, body: &[u8]) {
        let number = self.names.iter().position(|known| *known == name);
        block.byte(number.unwrap_or(self.names.len()) as u8);
        if number.is_none() {
            self.names.push(name);
            block.text(name.name());
        }
        block.int(at as i32).int(body.len() as i32).raw(body);
    }
}

pub enum Step {
    More,
    Done(Box<Player>),
    Broken,
}

pub struct Loader {
    file: Vec<u8>,
    at: usize,
    names: Vec<Option<Incoming>>,
    here: Scene,
    scene: Scene,
    tape: Tape,
}

impl Loader {
    pub fn new(file: Vec<u8>, here: &Scene) -> Option<Self> {
        let here = here.clone();
        file.starts_with(MARK).then(|| Self { file, at: MARK.len(), names: Vec::new(), here, scene: Scene::default(), tape: Tape::default() })
    }

    pub fn part(&self) -> f32 {
        self.at as f32 / self.file.len().max(1) as f32
    }

    pub fn go_on(&mut self) -> Step {
        self.read_block().unwrap_or(Step::Broken)
    }

    fn read_block(&mut self) -> Option<Step> {
        let r = &mut Reader::new(self.file.get(self.at..)?);
        let (length, packed) = (usize::try_from(r.int()?).ok()?, usize::try_from(r.int()?).ok()?);
        let block = unpack(r.skip(packed)?, Some(length).filter(|length| *length <= LARGEST_BLOCK)?)?;
        self.at += r.at();
        let r = &mut Reader::new(&block);
        while !r.is_over() {
            let number = r.byte()?;
            if number == END {
                return self.ending(r.int()? as u32);
            }
            if usize::from(number) == self.names.len() {
                let name = r.text()?;
                self.names.push(Incoming::ALL.iter().copied().find(|known| known.name() == &*name));
            }
            let name = *self.names.get(usize::from(number))?;
            let (at, length) = (r.int()? as u32, usize::try_from(r.int()?).ok()?);
            let body = r.skip(length)?;
            if let Some(name) = name {
                self.hear(name, at, body);
            }
        }
        Some(Step::More)
    }

    fn hear(&mut self, name: Incoming, at: u32, body: &[u8]) {
        if at == 0 {
            self.scene.apply(name, body);
            return;
        }
        self.open();
        self.tape.follow(&mut self.scene, at - 1, name, body, u32::MAX);
    }

    fn open(&mut self) {
        if !self.tape.is_on() {
            self.scene.move_to(&self.here);
            self.tape.begin(0, &self.scene);
        }
    }

    fn ending(&mut self, length: u32) -> Option<Step> {
        self.open();
        self.tape.recorded(length, &self.scene).filter(|_| !self.scene.is_empty()).map(|player| Step::Done(Box::new(player)))
    }
}
