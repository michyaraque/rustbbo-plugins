//! The pictures of the furni as the room puts them together, taken once from the files of the hotel.
//!
//! The client draws a furni in a canvas as one picture, halves it when it is large and does not say how large it is. The room
//! puts each piece of it in order on its own, so that a glass on a counter is in front of its top and behind what is closer. The
//! pieces are kept here: for each kind, colour, direction and state, which ones there are, where they go from the point where the
//! furni stands (the middle of its first tile, at its height) and how far they are. Kinds that are not here are drawn by the client.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;

use plugins::prelude::{Color, Sketch};

use crate::pages::PAGES;

const TABLE: &[u8] = include_bytes!("sprites.bin");
const MAGIC: &[u8] = b"GPB5";
const WHITE: [u8; 3] = [255; 3];

/// Where a piece is in the pages.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cut {
    page: u16,
    from: (i32, i32),
    size: (i32, i32),
}

/// How large the pictures are. The small ones are for the whole room at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scale {
    Usual,
    Quarter,
    Eighth,
}

impl Scale {
    /// How many times smaller than in the room.
    pub fn by(self) -> i32 {
        match self {
            Self::Usual => 1,
            Self::Quarter => 4,
            Self::Eighth => 8,
        }
    }
}

/// A piece of a picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// As it is in the room, and how it is smaller.
    cut: Cut,
    quarter: Cut,
    eighth: Cut,
    /// Its corner, in the pixels of the room, from the point where the furni stands.
    at: (i32, i32),
    /// How much farther it is than the point where the furni stands.
    pub depth: f64,
    color: [u8; 3],
    opacity: u8,
    /// Whether it adds light, so that no paint changes it.
    shines: bool,
}

impl Piece {
    /// Draws it for a furni that stands there.
    pub fn draw(&self, draw: &mut Sketch, (x, y): (i32, i32), paint: Option<Color>, scale: Scale) {
        let cut = match scale {
            Scale::Usual => self.cut,
            Scale::Quarter => self.quarter,
            Scale::Eighth => self.eighth,
        };
        let Some(page) = PAGES.get(usize::from(cut.page)) else { return };
        // The squares of a small one begin where the furni stands.
        let corner = (x + self.at.0.div_euclid(scale.by()), y + self.at.1.div_euclid(scale.by()));
        let mut drawn = draw.image(page.clone(), corner).part(cut.from, (cut.size.0 as u32, cut.size.1 as u32));
        let own = (self.color != WHITE).then(|| Color::rgb(self.color[0], self.color[1], self.color[2]));
        if let Some(color) = paint.filter(|_| !self.shines).or(own) {
            drawn = drawn.color(color);
        }
        if self.opacity < 100 {
            drawn.opacity(self.opacity);
        }
    }
}

/// How a furni looks from one side in one state.
#[derive(Debug)]
pub struct Look {
    pub pieces: Vec<Piece>,
    /// Left, top, right and bottom of all of them.
    pub bounds: [i32; 4],
    /// The colour it shows most, for the blocks of the overview.
    pub colour: Color,
}

struct Kind {
    looks: Vec<Rc<Look>>,
    /// Which look each colour, direction and state has, in order. A state that is not here looks like the first one.
    keys: Vec<((u8, u8, u16), u16)>,
}

impl Kind {
    fn look(&self, colour: u8, turn: u8, state: u16) -> Option<Rc<Look>> {
        let find = |colour, state| self.keys.binary_search_by_key(&(colour, turn, state), |&(key, _)| key).ok();
        let found = find(colour, state).or_else(|| find(colour, 0)).or_else(|| find(0, state)).or_else(|| find(0, 0));
        self.looks.get(usize::from(found.map_or(0, |found| self.keys[found].1))).cloned()
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.bytes.split_at_checked(count)?;
        self.bytes = rest;
        Some(taken)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    fn byte(&mut self) -> Option<u8> {
        self.array().map(|[byte]| byte)
    }

    fn short(&mut self) -> Option<u16> {
        self.array().map(u16::from_le_bytes)
    }

    fn side(&mut self) -> Option<i32> {
        self.array().map(|bytes| i16::from_le_bytes(bytes).into())
    }

    fn many<T>(&mut self, count: usize, one: impl Fn(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        (0..count).map(|_| one(self)).collect()
    }
}

/// Where the table has each kind. They are only read when a preset has them.
fn places_in(table: &[u8]) -> Option<HashMap<&str, &[u8]>> {
    let mut reader = Reader { bytes: table.strip_prefix(MAGIC)? };
    let count = usize::from(reader.short()?);
    let places = reader.many(count, |reader| {
        let length = reader.byte()?;
        let name = std::str::from_utf8(reader.take(length.into())?).ok()?;
        let length = u32::from_le_bytes(reader.array()?);
        Some((name, reader.take(length as usize)?))
    })?;
    reader.bytes.is_empty().then(|| places.into_iter().collect())
}

fn kind_in(body: &[u8]) -> Option<Kind> {
    let mut reader = Reader { bytes: body };
    let count = usize::from(reader.short()?);
    let cuts = reader.many(count, |reader| {
        let page = reader.short()?;
        let [x, y, width, height] = [reader.short()?, reader.short()?, reader.short()?, reader.short()?].map(i32::from);
        Some(Cut { page, from: (x, y), size: (width, height) })
    })?;
    let cut = |reader: &mut Reader| cuts.get(usize::from(reader.short()?)).copied();
    let count = usize::from(reader.short()?);
    let looks = reader.many(count, |reader| {
        let [red, green, blue] = reader.array()?;
        let count = usize::from(reader.byte()?);
        let pieces = reader.many(count, |reader| {
            let whole = cut(reader)?;
            let at = (reader.side()?, reader.side()?);
            let depth = f32::from_le_bytes(reader.array()?).into();
            let color = reader.array()?;
            let [alpha, shines] = reader.array()?;
            let opacity = ((u32::from(alpha) * 100 + 127) / 255) as u8;
            Some(Piece { cut: whole, quarter: cut(reader)?, eighth: cut(reader)?, at, depth, color, opacity, shines: shines != 0 })
        })?;
        let bounds = pieces.iter().map(|piece| [piece.at.0, piece.at.1, piece.at.0 + piece.cut.size.0, piece.at.1 + piece.cut.size.1]);
        let bounds = bounds.reduce(|all, own| [all[0].min(own[0]), all[1].min(own[1]), all[2].max(own[2]), all[3].max(own[3])])?;
        Some(Rc::new(Look { pieces, bounds, colour: Color::rgb(red, green, blue) }))
    })?;
    let count = usize::from(reader.short()?);
    let keys = reader.many(count, |reader| Some(((reader.byte()?, reader.byte()?, reader.short()?), reader.short()?)))?;
    reader.bytes.is_empty().then_some(Kind { looks, keys })
}

/// How a furni of this kind looks, turned this many eighths and in this state, when it is known.
pub fn look_of(class: &str, rotation: i32, state: i32) -> Option<Rc<Look>> {
    static PLACES: OnceLock<HashMap<&str, &[u8]>> = OnceLock::new();
    thread_local! {
        static KINDS: RefCell<HashMap<&'static str, Option<Rc<Kind>>>> = RefCell::default();
    }
    let (base, colour) = class.split_once('*').unwrap_or((class, "0"));
    let (&name, body) = PLACES.get_or_init(|| places_in(TABLE).unwrap_or_default()).get_key_value(base)?;
    let kind = KINDS.with_borrow_mut(|kinds| kinds.entry(name).or_insert_with(|| kind_in(body).map(Rc::new)).clone())?;
    kind.look(colour.parse().unwrap_or(0), rotation.rem_euclid(8) as u8, u16::try_from(state).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_read_whole_and_its_pieces_are_in_their_pages() {
        let sides: Vec<(i32, i32)> = PAGES
            .iter()
            .map(|page| {
                let png = std::fs::read(format!("{}/images/{}", env!("CARGO_MANIFEST_DIR"), page.file())).expect("its page is there");
                let side = |at: usize| i32::from_be_bytes(png[at..at + 4].try_into().unwrap());
                (side(16), side(20))
            })
            .collect();
        assert!(sides.iter().map(|side| side.0 * side.1).sum::<i32>() < 32 << 20, "the client shows no more pixels than these");
        let places = places_in(TABLE).expect("the table is read whole");
        assert!(places.len() > 1_000, "{} kinds", places.len());
        for (name, body) in places {
            let kind = kind_in(body).unwrap_or_else(|| panic!("{name} is not read"));
            assert!(!kind.looks.is_empty() && kind.keys.is_sorted(), "{name}");
            assert!(kind.keys.iter().all(|(_, look)| usize::from(*look) < kind.looks.len()), "{name}");
            for piece in kind.looks.iter().flat_map(|look| &look.pieces) {
                for cut in [piece.cut, piece.quarter, piece.eighth] {
                    let (width, height) = sides[usize::from(cut.page)];
                    assert!(cut.from.0 + cut.size.0 <= width && cut.from.1 + cut.size.1 <= height, "{name}");
                }
                let (small, large) = (piece.eighth.size, piece.cut.size);
                assert!((large.0 / 8..=large.0 / 8 + 2).contains(&small.0) && (large.1 / 8..=large.1 / 8 + 2).contains(&small.1), "{name}");
            }
        }
    }

    #[test]
    fn each_direction_state_and_colour_has_its_own_look() {
        let bounds = |class, rotation, state| look_of(class, rotation, state).unwrap().bounds;
        let [left, top, right, bottom] = bounds("hygge_c25_divider", 0, 0);
        assert!(bottom - top > 110 && right - left < 130, "the client would halve it");
        assert_ne!(bounds("hygge_c25_divider", 0, 0), bounds("hygge_c25_divider", 6, 0));
        assert_ne!(look_of("edicehc", 0, 0).unwrap().pieces, look_of("edicehc", 0, 5).unwrap().pieces);
        assert_eq!(look_of("edicehc", 0, 900).unwrap().pieces, look_of("edicehc", 0, 0).unwrap().pieces, "an unknown state looks like the first one");
        assert_eq!(bounds("classic3_bench*1", 2, 0), bounds("classic3_bench", 2, 0), "colours share their pictures");
        assert!(look_of("not_a_furni", 0, 0).is_none());
    }

    #[test]
    fn a_look_has_the_colour_that_it_shows_most() {
        let parts = |state| look_of("disco_c26_floor", 0, state).unwrap().colour.number().to_be_bytes();
        let ([_, red, green, blue], [_, off, ..]) = (parts(2), parts(0));
        assert!(blue > green && red > green && red < 128, "lit, the floor of the disco is dark purple: {red} {green} {blue}");
        assert!(off > 160, "unlit, it is light");
    }

    #[test]
    fn a_broken_table_is_not_read() {
        assert!(places_in(b"GPB5\x01\x00\x03ab").is_none());
        assert!(places_in(b"nope").is_none());
        assert!(kind_in(&[1, 0, 0]).is_none());
    }
}
