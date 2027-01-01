//! What already stands in the room, to know which furni of a preset would go into it.

use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use plugins::prelude::*;

use crate::build::STACKING_TILES;
use crate::look::{REACH, RoomLook, squares, turned};

/// The client takes long to tell many at once, so they are asked for a few at a time.
const SQUARES_AT_ONCE: usize = 10;
const FURNI_AT_ONCE: usize = 100;
const CLASSES_AT_ONCE: usize = 20;
/// Two that share less than this, in tiles, only touch.
const TOUCHING: f64 = 0.15;
/// One that is lower than this lies on the floor.
const FLAT: f64 = 0.05;

/// The furni of the room that the building takes, so they do not stay where they are.
#[derive(Debug, Default)]
pub struct Taken {
    pub ids: HashSet<i32>,
    /// How many of each class, the oldest ones first.
    pub classes: HashMap<String, usize>,
}

struct Standing {
    id: i32,
    class: Rc<str>,
    at: (i32, i32),
    size: (i32, i32),
    bottom: f64,
}

/// From which height to which one, in tiles.
type Span = (f64, f64);

pub struct Crowd {
    width: i32,
    length: i32,
    /// The parts of the room that were not looked at yet.
    squares: VecDeque<(i32, i32)>,
    standing: Vec<Standing>,
    classes: HashSet<Rc<str>>,
    /// The classes whose height is not known yet, once all of them were seen.
    unknown: Vec<Rc<str>>,
    heights: HashMap<Rc<str>, f64>,
    taken: Taken,
    /// What there is over each tile, once all is known.
    spans: Option<Vec<Vec<Span>>>,
}

impl Crowd {
    /// It has to know how high the classes of the preset are too.
    pub fn new(floor: &RoomLook, classes: impl Iterator<Item = Rc<str>>, taken: Taken) -> Self {
        Self {
            width: floor.width,
            length: floor.length,
            squares: squares(floor.width, floor.length).collect(),
            standing: Vec::new(),
            classes: classes.collect(),
            unknown: Vec::new(),
            heights: HashMap::new(),
            taken,
            spans: None,
        }
    }

    pub fn is_known(&self) -> bool {
        self.spans.is_some()
    }

    /// Looks at a bit more of the room. It says whether that was the last one.
    pub fn step(&mut self) -> bool {
        if self.is_known() {
            return false;
        }
        if !self.squares.is_empty() {
            self.look();
            if self.squares.is_empty() {
                self.unknown = self.classes.iter().cloned().collect();
            }
            return false;
        }
        for class in self.unknown.drain(..CLASSES_AT_ONCE.min(self.unknown.len())) {
            let height = Furniture.shape(&class).map_or(0.0, |shape| f64::from(shape.height));
            self.heights.insert(class, height);
        }
        if self.unknown.is_empty() {
            self.spans = Some(self.spans());
        }
        self.is_known()
    }

    fn look(&mut self) {
        let before = self.standing.len();
        for _ in 0..SQUARES_AT_ONCE.min(self.squares.len()) {
            if self.standing.len() >= before + FURNI_AT_ONCE {
                break;
            }
            let Some(middle) = self.squares.pop_front() else { break };
            for furni in Furniture.near(Tile::from(middle), REACH) {
                let Some(tile) = furni.tile.filter(|_| !furni.id.on_wall && !STACKING_TILES.contains(&furni.class.code.as_str())) else {
                    continue;
                };
                let code = furni.class.code.as_str();
                let class = self.classes.get(code).cloned().unwrap_or_else(|| Rc::from(code));
                self.classes.insert(class.clone());
                let size = (i32::from(furni.class.width.max(1)), i32::from(furni.class.length.max(1)));
                self.standing.push(Standing {
                    id: furni.id.number,
                    class,
                    at: (tile.x, tile.y),
                    size: turned(size, furni.direction as i32),
                    bottom: f64::from(furni.height),
                });
            }
        }
    }

    fn spans(&mut self) -> Vec<Vec<Span>> {
        let mut spans = vec![Vec::new(); (self.width.max(0) * self.length.max(0)) as usize];
        self.standing.sort_by_key(|one| one.id);
        for one in std::mem::take(&mut self.standing) {
            if self.taken.ids.contains(&one.id) {
                continue;
            }
            if let Some(left) = self.taken.classes.get_mut(&*one.class).filter(|left| **left > 0) {
                *left -= 1;
                continue;
            }
            let span = (one.bottom, one.bottom + self.height(&one.class));
            for index in self.under(one.at, one.size) {
                spans[index].push(span);
            }
        }
        spans
    }

    fn height(&self, class: &str) -> f64 {
        self.heights.get(class).copied().unwrap_or_default()
    }

    /// The places of the tiles of something of this size, without those out of the room.
    fn under(&self, (x, y): (i32, i32), (width, length): (i32, i32)) -> impl Iterator<Item = usize> + use<> {
        let (columns, rows) = (self.width, self.length);
        let tiles = (y.max(0)..(y + length).min(rows)).flat_map(move |y| (x.max(0)..(x + width).min(columns)).map(move |x| (x, y)));
        tiles.map(move |(x, y)| (y * columns + x) as usize)
    }

    /// Whether something of the room is where one of this class would be. Nothing is, until all is known.
    pub fn hits(&self, class: &str, at: (i32, i32), size: (i32, i32), bottom: f64) -> bool {
        let Some(spans) = &self.spans else { return false };
        let own = (bottom, bottom + self.height(class));
        self.under(at, size).any(|index| spans[index].iter().any(|other| are_together(own, *other)))
    }
}

fn are_together(one: Span, other: Span) -> bool {
    let is_flat = |(bottom, top): Span| top - bottom < FLAT;
    if is_flat(one) && is_flat(other) {
        return (one.0 - other.0).abs() < FLAT;
    }
    one.1.min(other.1) - one.0.max(other.0) > TOUCHING
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;
    use crate::Presets;

    /// A room of 12 x 12 with these furni on 3, 4, each one with its number, its class and its height.
    fn crowd(furni: &[(i32, &str, f32)], taken: Taken) -> Crowd {
        let mut client = Client::with(Presets::default());
        for (class, height) in [("chair", 1.0), ("rug", 0.0), ("table", 0.8)] {
            client.when(|| Furniture.shape(class), Some(FurniShape { height, directions: Vec::new() }));
        }
        let all: Vec<Furni> = furni
            .iter()
            .map(|(number, class, height)| {
                let class = FurniClass { code: (*class).into(), width: 2, length: 1, ..FurniClass::default() };
                Furni { id: (*number).into(), class, tile: Some(Tile { x: 3, y: 4 }), height: *height, ..Furni::default() }
            })
            .collect();
        let floor = RoomLook { width: 12, length: 12, floor: vec![Some(0); 144].into(), ..RoomLook::default() };
        for middle in squares(12, 12) {
            let is_here = (middle.0 - 3).abs().max((middle.1 - 4).abs()) <= REACH;
            client.when(|| Furniture.near(Tile::from(middle), REACH), if is_here { all.clone() } else { Vec::new() });
        }
        let mut crowd = Crowd::new(&floor, ["chair", "rug", "table"].into_iter().map(Rc::from), taken);
        let steps = (0..20).take_while(|_| !crowd.step()).count();
        assert!(steps < 5 && crowd.is_known(), "{steps}");
        crowd
    }

    #[test]
    fn two_are_together_when_they_share_some_height_and_a_tile() {
        let crowd = crowd(&[(7, "table", 0.0)], Taken::default());
        let hits = |class, at, bottom| crowd.hits(class, at, (1, 1), bottom);
        assert!(hits("chair", (3, 4), 0.0) && hits("chair", (4, 4), 0.5));
        assert!(!hits("chair", (4, 4), 0.8), "it stands on it");
        assert!(!hits("chair", (4, 4), 0.7), "it only touches it");
        assert!(!hits("chair", (5, 4), 0.0) && !hits("chair", (3, 5), 0.0), "beside it");
        assert!(!hits("rug", (3, 4), 0.0), "a rug goes under it");
        assert!(!hits("chair", (-3, 40), 0.0), "out of the room there is nothing");
        assert!(crowd.hits("chair", (2, 3), (2, 2), 0.0), "with any of its tiles");
    }

    #[test]
    fn two_rugs_are_together_only_at_the_same_height() {
        let crowd = crowd(&[(7, "rug", 0.0)], Taken::default());
        assert!(crowd.hits("rug", (3, 4), (1, 1), 0.0) && !crowd.hits("rug", (3, 4), (1, 1), 0.5));
        assert!(!crowd.hits("chair", (3, 4), (1, 1), 0.0), "a chair stands on a rug");
    }

    #[test]
    fn what_the_building_takes_or_uses_does_not_count() {
        let two = [(9, "chair", 0.0), (7, "chair", 2.0), (8, "tile_stackmagic2", 0.0)];
        let hits = |crowd: &Crowd| (crowd.hits("chair", (3, 4), (1, 1), 0.0), crowd.hits("chair", (3, 4), (1, 1), 2.0));
        assert_eq!(hits(&crowd(&two, Taken::default())), (true, true));
        let taken = Taken { classes: [("chair".to_owned(), 1)].into(), ..Taken::default() };
        assert_eq!(hits(&crowd(&two, taken)), (true, false), "the oldest one goes first");
        let taken = Taken { ids: [9].into(), ..Taken::default() };
        assert_eq!(hits(&crowd(&two, taken)), (false, true));
    }
}
