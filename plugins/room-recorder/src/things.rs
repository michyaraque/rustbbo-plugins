use std::collections::BTreeMap;
use std::rc::Rc;

use plugins::packets::Incoming;

use crate::wire::{Reader, Writer};

const UNIQUE: i32 = 256;
const MAP: i32 = 1;
const TEXTS: i32 = 2;
const VOTE: i32 = 3;
const NUMBERS: i32 = 5;
const HIGH_SCORE: i32 = 6;
const CRACKABLE: i32 = 7;
const USER: i32 = 1;
const PET: i32 = 2;
const RENTABLE_BOT: i32 = 4;
const WALKING: &str = "mv ";

pub fn stuff<'a>(r: &mut Reader<'a>) -> Option<&'a [u8]> {
    let start = r.at();
    let word = r.int()?;
    let kind = word & 0xFF;
    match kind {
        0 => r.pass_text()?,
        MAP => {
            for _ in 0..r.count()? {
                r.pass_text()?;
                r.pass_text()?;
            }
        }
        TEXTS => {
            for _ in 0..r.count()? {
                r.pass_text()?;
            }
        }
        VOTE => {
            r.pass_text()?;
            r.int()?;
        }
        NUMBERS => {
            for _ in 0..r.count()? {
                r.int()?;
            }
        }
        HIGH_SCORE => {
            r.pass_text()?;
            r.ints::<2>()?;
            for _ in 0..r.count()? {
                r.int()?;
                for _ in 0..r.count()? {
                    r.pass_text()?;
                }
            }
        }
        CRACKABLE => {
            r.pass_text()?;
            r.ints::<2>()?;
        }
        _ => {}
    }
    if word & UNIQUE != 0 && kind != HIGH_SCORE {
        r.ints::<2>()?;
    }
    Some(r.since(start))
}

pub fn plain(state: i32) -> Box<[u8]> {
    let mut w = Writer::default();
    w.int(0).text(&state.to_string());
    w.done().into()
}

#[derive(Debug, Clone)]
pub struct Floor {
    message: Rc<[u8]>,
    start: u32,
    end: u32,
    pub owner: i32,
    pub paint: Option<[i16; 3]>,
}

impl PartialEq for Floor {
    fn eq(&self, other: &Self) -> bool {
        let is_same = self.start == other.start && Rc::ptr_eq(&self.message, &other.message);
        self.paint == other.paint && (is_same || self.written() == other.written())
    }
}

impl Floor {
    pub fn read(r: &mut Reader, message: &Rc<[u8]>) -> Option<(i32, Self)> {
        let start = r.at();
        let [id, kind, ..]: [i32; 5] = r.ints()?;
        r.pass_text()?;
        r.pass_text()?;
        r.int()?;
        stuff(r)?;
        let [_, _, owner] = r.ints()?;
        if kind < 0 {
            r.pass_text()?;
        }
        Some((id, Self { message: Rc::clone(message), start: start as u32, end: r.at() as u32, owner, paint: None }))
    }

    pub fn written(&self) -> &[u8] {
        &self.message[self.start as usize..self.end as usize]
    }

    pub fn carry(&mut self, x: i32, y: i32, z: &str, direction: Option<i32>) -> Option<()> {
        let all = self.written();
        let r = &mut Reader::new(all);
        let [id, kind, _, _, before] = r.ints()?;
        r.pass_text()?;
        let mut w = Writer::of(all.len() + z.len());
        w.ints(&[id, kind, x, y, direction.unwrap_or(before)]).text(z).raw(&all[r.at()..]);
        self.become_this(w);
        Some(())
    }

    pub fn wear(&mut self, data: &[u8]) -> Option<()> {
        let all = self.written();
        let r = &mut Reader::new(all);
        r.ints::<5>()?;
        r.pass_text()?;
        r.pass_text()?;
        r.int()?;
        let start = r.at();
        stuff(r)?;
        let mut w = Writer::of(all.len() + data.len());
        w.raw(&all[..start]).raw(data).raw(&all[r.at()..]);
        self.become_this(w);
        Some(())
    }

    fn become_this(&mut self, w: Writer) {
        self.message = w.done().into();
        (self.start, self.end) = (0, self.message.len() as u32);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wall {
    pub kind: i32,
    pub location: Box<str>,
    pub data: Box<str>,
    pub tail: [i32; 3],
}

impl Wall {
    pub fn read(r: &mut Reader) -> Option<(i32, Self)> {
        let id = r.number_in_text()?;
        Some((id, Self { kind: r.int()?, location: r.text()?, data: r.text()?, tail: r.ints()? }))
    }

    pub const fn owner(&self) -> i32 {
        self.tail[2]
    }

    pub fn written(&self, id: i32) -> Vec<u8> {
        let mut w = Writer::default();
        w.text(&id.to_string()).int(self.kind).text(&self.location).text(&self.data).ints(&self.tail);
        w.done()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub x: i32,
    pub y: i32,
    pub z: Box<str>,
    pub head: i32,
    pub body: i32,
    pub jump: i32,
    pub words: Box<str>,
    pub last: i32,
}

impl Status {
    pub fn read(r: &mut Reader) -> Option<(i32, Self)> {
        let [index, x, y] = r.ints()?;
        let z = r.text()?;
        let [head, body, jump] = r.ints()?;
        Some((index, Self { x, y, z, head, body, jump, words: r.text()?, last: r.int()? }))
    }

    pub fn written(&self, index: i32) -> Vec<u8> {
        let mut w = Writer::default();
        w.ints(&[index, self.x, self.y]).text(&self.z).ints(&[self.head, self.body, self.jump]).text(&self.words).int(self.last);
        w.done()
    }

    pub fn carry(&mut self, x: i32, y: i32, z: Box<str>) {
        (self.x, self.y, self.z) = (x, y, z);
        if self.words.contains(WALKING) {
            self.words = self.words.split('/').filter(|word| !word.starts_with(WALKING)).collect::<Vec<_>>().join("/").into();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    pub info: Box<[u8]>,
    pub name: Box<str>,
    pub figure: Rc<str>,
    pub kind: i32,
    pub status: Status,
    pub marks: BTreeMap<Incoming, Box<[u8]>>,
}

impl Unit {
    pub fn read(r: &mut Reader) -> Option<(i32, Self)> {
        let start = r.at();
        r.int()?;
        let name = r.text()?;
        r.pass_text()?;
        let figure = r.text()?.into();
        let [index, x, y] = r.ints()?;
        let z = r.text()?;
        let [direction, kind] = r.ints()?;
        match kind {
            USER => {
                r.pass_text()?;
                r.ints::<2>()?;
                r.pass_text()?;
                r.pass_text()?;
                r.int()?;
                r.flag()?;
                r.pass_text()?;
                r.pass_text()?;
                for _ in 0..r.count()? {
                    r.ints::<3>()?;
                }
                r.ints::<2>()?;
            }
            PET => {
                r.ints::<2>()?;
                r.pass_text()?;
                r.int()?;
                r.skip(6)?;
                r.int()?;
                r.pass_text()?;
            }
            RENTABLE_BOT => {
                r.pass_text()?;
                r.int()?;
                r.pass_text()?;
                for _ in 0..r.count()? {
                    r.short()?;
                }
            }
            _ => {}
        }
        let status = Status { x, y, z, head: direction, body: direction, jump: 0, words: "".into(), last: 0 };
        Some((index, Self { info: r.since(start).into(), name, figure, kind, status, marks: BTreeMap::new() }))
    }

    pub const fn is_user(&self) -> bool {
        self.kind == USER
    }

    pub fn can_become(&self, other: &Self) -> bool {
        self.info == other.info && self.marks.keys().all(|name| at_rest(*name, 0).is_some() || other.marks.contains_key(name))
    }
}

pub fn at_rest(name: Incoming, index: i32) -> Option<Vec<u8>> {
    let mut w = Writer::default();
    w.int(index);
    match name {
        Incoming::Dance | Incoming::CarryObject | Incoming::UserTyping => w.int(0),
        Incoming::AvatarEffect => w.int(0).int(0),
        Incoming::Sleep => w.flag(false),
        _ => return None,
    };
    Some(w.done())
}
