//! What the building needs to know of the room and of the kinds of furni.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use plugins::prelude::*;

use crate::script::{Hand, Wish};
use crate::stock::{can_be_hung, is_yours};
use crate::turning::Facings;

const LEARNED_AT_ONCE: usize = 4;
const CLUB_BLOCK: &str = "bc_";
const WHITE: [u8; 3] = [255; 3];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kind {
    pub class: Rc<str>,
    pub name: Rc<str>,
    pub size: (i32, i32),
    /// Whether the Builders Club lends it in this room.
    pub is_lent: bool,
    /// The one colour it comes in.
    pub colour: Option<[u8; 3]>,
}

fn parts(color: Color) -> [u8; 3] {
    let [_, red, green, blue] = color.number().to_be_bytes();
    [red, green, blue]
}

/// The block that can be painted, for one of the Builders Club that comes in only one colour.
pub fn recolorable(class: &str) -> Option<String> {
    let (block, _) = class.split_once('*').filter(|(block, _)| block.starts_with(CLUB_BLOCK))?;
    Some(format!("{block}_recolorable"))
}

impl Kind {
    pub fn of(class: &FurniClass) -> Self {
        // The parts of it that are never painted are white.
        let mut colours = class.colors.iter().copied().map(parts);
        let painted = colours.clone().find(|colour| *colour != WHITE);
        Self {
            class: class.code.as_str().into(),
            name: if class.name.is_empty() { class.code.as_str() } else { class.name.as_str() }.into(),
            size: (i32::from(class.width.max(1)), i32::from(class.length.max(1))),
            is_lent: Inventory.is_lent(&class.code),
            colour: painted.or_else(|| colours.next()),
        }
    }
}

/// The kinds of furni that are already known, by their class.
#[derive(Debug, Default, Clone)]
pub struct Kinds {
    floor: HashMap<Rc<str>, Option<Kind>>,
    walls: HashMap<Rc<str>, Option<Kind>>,
}

fn kind_of(class: &str, is_on_wall: bool) -> Option<Kind> {
    let found = Furniture.class_named(class).filter(|found| found.code == class && found.on_wall == is_on_wall);
    found.as_ref().map(Kind::of)
}

impl Kinds {
    #[cfg(test)]
    pub fn new(kinds: impl IntoIterator<Item = Kind>) -> Self {
        Self { floor: kinds.into_iter().map(|kind| (kind.class.clone(), Some(kind))).collect(), walls: HashMap::new() }
    }

    #[cfg(test)]
    pub fn with_walls(mut self, kinds: impl IntoIterator<Item = Kind>) -> Self {
        self.walls.extend(kinds.into_iter().map(|kind| (kind.class.clone(), Some(kind))));
        self
    }

    /// Asks the client only the first time for each one.
    pub fn learn<'a>(&mut self, classes: impl IntoIterator<Item = &'a str>) {
        for class in classes {
            if !self.floor.contains_key(class) {
                self.floor.insert(class.into(), kind_of(class, false));
            }
        }
    }

    /// Those that hang on the walls, a few at a time too.
    pub async fn learn_walls(&mut self, hand: &Hand, classes: impl IntoIterator<Item = &str>) {
        let unknown: BTreeSet<&str> = classes.into_iter().filter(|class| !self.walls.contains_key(*class)).collect();
        for (index, class) in unknown.into_iter().enumerate() {
            if index % LEARNED_AT_ONCE == LEARNED_AT_ONCE - 1 {
                hand.rest().await;
            }
            self.walls.insert(class.into(), kind_of(class, true));
        }
    }

    pub fn on_wall(&self, class: &str) -> Option<&Kind> {
        self.walls.get(class)?.as_ref()
    }

    /// The same for many, a few at a time: the client takes long to find each one.
    pub async fn learn_all(&mut self, hand: &Hand, classes: impl IntoIterator<Item = &str>) {
        let unknown: BTreeSet<&str> = classes.into_iter().filter(|class| !self.floor.contains_key(*class)).collect();
        for (index, class) in unknown.into_iter().enumerate() {
            if index % LEARNED_AT_ONCE == LEARNED_AT_ONCE - 1 {
                hand.rest().await;
            }
            self.learn([class]);
        }
    }

    /// Those that the client said with the furni of the room.
    pub fn add(&mut self, kinds: HashMap<Rc<str>, Kind>) {
        self.floor.extend(kinds.into_iter().map(|(class, kind)| (class, Some(kind))));
    }

    pub fn of(&self, class: &str) -> Option<&Kind> {
        self.floor.get(class)?.as_ref()
    }

    pub fn size(&self, class: &str) -> (i32, i32) {
        self.of(class).map_or((1, 1), |kind| kind.size)
    }
}

/// The room is seen in squares, from their middle to this far, because thousands of furni are too much work for one go.
pub const REACH: i32 = 2;

/// The middles of the squares of a room of this size.
pub fn squares(width: i32, length: i32) -> impl Iterator<Item = (i32, i32)> {
    let middles = |side: i32| (REACH..side + REACH).step_by(2 * REACH as usize + 1);
    middles(width).flat_map(move |x| middles(length).map(move |y| (x, y)))
}

pub fn turned(size: (i32, i32), direction: i32) -> (i32, i32) {
    if direction.rem_euclid(4) == 2 { (size.1, size.0) } else { size }
}

/// Where a furni is, with its direction from 0 to 7 as the hotel says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub direction: i32,
}

impl Place {
    pub fn looks_to(self) -> Direction {
        direction_of(self.direction)
    }
}

pub fn direction_of(number: i32) -> Direction {
    Direction::ALL.get(number.rem_euclid(8) as usize).copied().unwrap_or_default()
}

/// The picture of a background, or the colour of a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dress {
    Background([String; 4]),
    Colour([u8; 3]),
}

/// The values of a background, in the order they are kept.
pub const BACKGROUND_KEYS: [&str; 4] = ["imageUrl", "offsetX", "offsetY", "offsetZ"];

fn dress_of(id: i32) -> Option<Dress> {
    if let Some(color) = Furniture.color(id.into()) {
        return Some(Dress::Colour(parts(color)));
    }
    let values = Wired.furni_values(id.into());
    let value = |key: &str| values.iter().find(|value| value.name == key).map(|value| value.value.clone());
    value(BACKGROUND_KEYS[0])?;
    Some(Dress::Background(BACKGROUND_KEYS.map(|key| value(key).unwrap_or_default())))
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomFurni {
    pub class: Rc<str>,
    pub place: Place,
    pub z: f64,
    /// Nothing when it has only one.
    pub state: Option<i32>,
}

#[derive(Debug, Clone, Default)]
pub struct RoomLook {
    pub width: i32,
    pub length: i32,
    /// The height of the floor of each tile, where there is floor.
    pub floor: Rc<[Option<i32>]>,
    pub furni: HashMap<i32, RoomFurni>,
    pub people: Vec<(i32, i32)>,
    pub dress: HashMap<i32, Dress>,
    pub furni_values: HashMap<i32, Vec<FurniValue>>,
    pub owned: Option<i32>,
    pub on_wall: HashMap<i32, (String, i32)>,
    pub facings: Facings,
    /// The kinds of the furni of the floor.
    pub kinds: HashMap<Rc<str>, Kind>,
}

impl RoomLook {
    pub fn height(&self, x: i32, y: i32) -> Option<i32> {
        if !(0..self.width).contains(&x) || !(0..self.length).contains(&y) {
            return None;
        }
        self.floor.get((y * self.width + x) as usize).copied().flatten()
    }

    pub fn is_level(&self, (x, y): (i32, i32), (width, length): (i32, i32)) -> bool {
        let Some(height) = self.height(x, y) else { return false };
        (0..width).all(|dx| (0..length).all(|dy| self.height(x + dx, y + dy) == Some(height)))
    }

    pub fn lowest(&self, (x, y): (i32, i32), (width, length): (i32, i32)) -> Option<i32> {
        let tiles = (x..x + width).flat_map(|x| (y..y + length).map(move |y| (x, y)));
        tiles.filter_map(|(x, y)| self.height(x, y)).min()
    }

    /// The tile of the floor in the middle of all of them.
    pub fn middle(&self) -> (i32, i32) {
        let tiles: Vec<usize> = (0..self.floor.len()).filter(|index| self.floor[*index].is_some()).collect();
        let index = tiles.get(tiles.len() / 2).copied().unwrap_or_default() as i32;
        (index % self.width.max(1), index / self.width.max(1))
    }

    /// The one that is best seen with these furni: with the fewest of them there and in front, and near the middle.
    pub fn clearest(&self, furni: &HashSet<(i32, i32)>, reach: i32) -> (i32, i32) {
        let middle = self.middle();
        let hiding =
            |(x, y): (i32, i32)| (x - 1..x + 3).flat_map(|x| (y - 1..y + 3).map(move |y| (x, y))).filter(|at| furni.contains(at)).count();
        let around = |middle: i32| middle - reach..=middle + reach;
        let tiles = around(middle.0).flat_map(|x| around(middle.1).map(move |y| (x, y)));
        let floor = tiles.filter(|(x, y)| self.height(*x, *y).is_some());
        let away = |(x, y): (i32, i32)| (x - middle.0).pow(2) + (y - middle.1).pow(2);
        floor.min_by_key(|tile| (hiding(*tile), away(*tile))).unwrap_or(middle)
    }

    pub fn highest_floor(&self) -> i32 {
        self.floor.iter().copied().flatten().max().unwrap_or_default()
    }

    /// The tiles where there is a furni or somebody.
    pub fn covered(&self, kinds: &Kinds) -> HashSet<(i32, i32)> {
        let mut covered: HashSet<_> = self.people.iter().copied().collect();
        for furni in self.furni.values() {
            let Place { x, y, direction } = furni.place;
            let (width, length) = turned(kinds.size(&furni.class), direction);
            covered.extend((x..x + width).flat_map(|x| (y..y + length).map(move |y| (x, y))));
        }
        covered
    }
}

/// Looks at the room of the client.
#[derive(Default)]
pub struct Eyes {
    room: Option<(i32, RoomLook)>,
    names: HashMap<String, Rc<str>>,
    /// Whether a kind of furni has several states.
    changes: HashMap<Rc<str>, bool>,
    /// The client says the kind with each furni: to look for it by its name takes long.
    kinds: HashMap<Rc<str>, Kind>,
}

/// Where there is somebody.
fn people() -> Vec<(i32, i32)> {
    Users.all().iter().filter_map(InRoom::spot).map(|spot| (spot.tile.x, spot.tile.y)).collect()
}

impl Eyes {
    /// Clears the cached floor layout so the next lookup reads fresh tiles from the client.
    pub fn forget_floor(&mut self) {
        self.room = None;
    }

    #[cfg(test)]
    pub fn cached_floor(&self) -> Option<&RoomLook> {
        self.room.as_ref().map(|(_, look)| look)
    }

    fn furni(&mut self, furni: &Furni) -> Option<(i32, RoomFurni)> {
        let tile = furni.tile.filter(|_| !furni.id.on_wall)?;
        let code = &furni.class.code;
        let class = match self.names.get(code) {
            Some(class) => class.clone(),
            None => {
                let class: Rc<str> = code.as_str().into();
                self.names.insert(code.clone(), class.clone());
                class
            }
        };
        let has_states = furni.state != 0 || *self.changes.entry(class.clone()).or_insert_with(|| Furniture.states(&class).len() > 1);
        let state = Some(furni.state).filter(|state| has_states && *state >= 0);
        let place = Place { x: tile.x, y: tile.y, direction: furni.direction as i32 };
        Some((furni.id.number, RoomFurni { class, place, z: f64::from(furni.height), state }))
    }

    /// Only its floor, which stays the same while you are in the room.
    pub fn floor(&mut self) -> RoomLook {
        let Some(info) = Room.info() else { return RoomLook::default() };
        if let Some((_, look)) = self.room.as_ref().filter(|(id, _)| *id == info.id) {
            return look.clone();
        }
        let mut floor = vec![None; (info.width.max(0) * info.length.max(0)) as usize];
        for tile in Room.tiles() {
            let is_inside = (0..info.width).contains(&tile.x) && (0..info.length).contains(&tile.y);
            if is_inside && let Some(height) = Room.floor_height(tile) {
                floor[(tile.y * info.width + tile.x) as usize] = Some(height.round() as i32);
            }
        }
        // What the Builders Club lends is not the same in each room.
        self.kinds.clear();
        let look = RoomLook { width: info.width, length: info.length, floor: floor.into(), ..RoomLook::default() };
        self.room = Some((info.id, look.clone()));
        look
    }

    pub fn look(&mut self, wish: &Wish) -> RoomLook {
        match wish {
            Wish::Floor => {
                self.changes.retain(|_, has_states| *has_states);
                // Always re-read live floor tiles for async build/capture jobs so a floorplan change never sees stale tiles.
                self.forget_floor();
                RoomLook { people: people(), ..self.floor() }
            }
            Wish::People => RoomLook { people: people(), ..RoomLook::default() },
            Wish::Around(tile, reach) => {
                let near = Furniture.near(Tile::from(*tile), *reach);
                let found: Vec<(&Furni, (i32, RoomFurni))> = near.iter().filter_map(|furni| Some((furni, self.furni(furni)?))).collect();
                let mut kinds = HashMap::new();
                for (furni, (_, seen)) in &found {
                    if !kinds.contains_key(&seen.class) {
                        let kind = self.kinds.entry(seen.class.clone()).or_insert_with(|| Kind::of(&furni.class));
                        kinds.insert(seen.class.clone(), kind.clone());
                    }
                }
                RoomLook { furni: found.into_iter().map(|(_, one)| one).collect(), kinds, ..RoomLook::default() }
            }
            Wish::Owned(class) => {
                let found = Inventory.find(class).filter(|furni| furni.class.code == *class && is_yours(furni));
                RoomLook { owned: found.map(|furni| furni.id), ..RoomLook::default() }
            }
            Wish::ToHang(class) => {
                let found = Inventory.find(class).filter(|furni| furni.class.code == *class && can_be_hung(furni));
                RoomLook { owned: found.map(|furni| furni.id), ..RoomLook::default() }
            }
            Wish::OnWall(ids) => {
                let found = ids.iter().filter_map(|id| Furniture.with_id(FurniId { number: *id, on_wall: true }));
                RoomLook { on_wall: found.map(|furni| (furni.id.number, (furni.class.code, furni.state))).collect(), ..RoomLook::default() }
            }
            Wish::Facings(classes) => {
                let facings = classes.iter().filter_map(|class| {
                    let directions = Furniture.shape(class)?.directions;
                    Some((class.clone(), directions.into_iter().map(|direction| direction as i32).collect()))
                });
                RoomLook { facings: facings.collect(), ..RoomLook::default() }
            }
            Wish::Furni(ids) => {
                let found = ids.iter().filter_map(|id| Furniture.with_id((*id).into()));
                RoomLook { furni: found.filter_map(|furni| self.furni(&furni)).collect(), ..RoomLook::default() }
            }
            Wish::Dress(ids) => {
                let dress = ids.iter().filter_map(|id| Some((*id, dress_of(*id)?)));
                RoomLook { dress: dress.collect(), ..RoomLook::default() }
            }
            Wish::FurniValues(ids) => {
                let furni_values = ids
                    .iter()
                    .map(|id| (*id, Wired.furni_values((*id).into())))
                    .filter(|(_, values)| !values.is_empty())
                    .collect();
                RoomLook { furni_values, ..RoomLook::default() }
            }
        }
    }
}
