use std::collections::HashSet;

use super::helpers::Model;
use crate::look::{Kinds, Place, RoomFurni, RoomLook, turned};

/// The stacking tiles, with the most useful one first.
pub const CLASSES: [&str; 6] =
    ["tile_stackmagic2", "tile_stackmagic4x4", "tile_stackmagic6x6", "tile_stackmagic8x8", "tile_stackmagic", "tile_stackmagic1"];
const WIRED: [&str; 3] = ["wf_cnd_", "wf_trg_", "wf_act_"];

/// Whether a class is a Habbo stacking tile (`tile_stackmagic*`).
pub fn is_stack_tile(class: &str) -> bool {
    class.starts_with("tile_stackmagic")
}

/// Whether a stacking tile placed at `at` with size `tile` overlaps `(x, y)` with size `footprint`.
pub fn overlaps(at: Place, tile: (i32, i32), (x, y): (i32, i32), (width, length): (i32, i32)) -> bool {
    let tile = turned(tile, at.direction);
    at.x < x + width && x < at.x + tile.0 && at.y < y + length && y < at.y + tile.1
}

/// A stacking tile of the room, with where it was and what was last asked of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StackTile {
    pub id: i32,
    pub class: &'static str,
    pub size: (i32, i32),
    pub home: Place,
    pub at: Option<Place>,
    pub height: Option<i32>,
    /// Whether it was placed for the building, and is picked up at the end.
    pub is_brought: bool,
}

impl StackTile {
    pub fn brought(id: i32, Model { class, size }: Model, home: Place) -> Self {
        Self { id, class, size, home, at: None, height: None, is_brought: true }
    }
}

/// A stacking tile that nothing is built with: one of the preset itself, or another one that the player has in the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OtherTile {
    pub id: i32,
    pub size: (i32, i32),
    pub at: Option<Place>,
    /// What was last asked of it, in hundredths of a tile.
    pub height: Option<i32>,
    /// The height that it has in the end, for one that does not move any more.
    pub keeps: Option<i32>,
    /// Whether it was given another height than that one.
    pub is_off: bool,
    /// Whether it is where a wired has to remember it.
    pub is_posed: bool,
}

impl OtherTile {
    pub fn new(id: i32, size: (i32, i32)) -> Self {
        Self { id, size, at: None, height: None, keeps: None, is_off: false, is_posed: false }
    }
}

/// Those that the player has in the room besides the ones that are used.
pub fn others(look: &RoomLook, kinds: &Kinds, tiles: &[StackTile]) -> Vec<OtherTile> {
    let is_other = |(id, furni): &(&i32, &RoomFurni)| is_stack_tile(&furni.class) && !tiles.iter().any(|tile| tile.id == **id);
    let height = |furni: &RoomFurni| (furni.z * 100.0).round() as i32;
    let other = |(id, furni): (&i32, &RoomFurni)| OtherTile { keeps: Some(height(furni)), ..OtherTile::new(*id, kinds.size(&furni.class)) };
    look.furni.iter().filter(is_other).map(other).collect()
}

/// The size of a class of stacking tile, when it is the one that is wanted.
pub fn size_of(kinds: &Kinds, class: &str, wanted: Option<(i32, i32)>) -> Option<(i32, i32)> {
    let (width, length) = kinds.of(class)?.size;
    wanted.is_none_or(|wanted| wanted == (width.min(length), width.max(length))).then_some((width, length))
}

pub fn area_of((width, length): (i32, i32)) -> i32 {
    width * length
}

/// Those that are already in the room, one of each class.
pub fn tiles(look: &RoomLook, kinds: &Kinds, wanted: Option<(i32, i32)>, excluded: &HashSet<i32>) -> Vec<StackTile> {
    let first = |class: &'static str| {
        let size = size_of(kinds, class, wanted)?;
        let (&id, furni) =
            look.furni.iter().filter(|(id, furni)| !excluded.contains(id) && &*furni.class == class).min_by_key(|(id, _)| **id)?;
        Some(StackTile { id, class, size, home: furni.place, at: None, height: None, is_brought: false })
    };
    CLASSES.into_iter().filter_map(first).collect()
}

/// Whether a stacking tile of this size is at a place. A square one is the same in every direction.
pub fn is_at(size: (i32, i32), at: Place, place: Place) -> bool {
    (at.x, at.y) == (place.x, place.y) && (size.0 == size.1 || at.direction == place.direction)
}

/// The directions that are not the same for a stacking tile of this size.
fn directions(size: (i32, i32)) -> &'static [i32] {
    if size.0 == size.1 { &[0] } else { &[0, 2] }
}

fn covers(at: Place, tile: (i32, i32), (x, y): (i32, i32), (width, length): (i32, i32)) -> bool {
    let tile = turned(tile, at.direction);
    at.x <= x && at.y <= y && x + width <= at.x + tile.0 && y + length <= at.y + tile.1
}

/// The places where a stacking tile is on level floor and goes under this much of a tile of the room, with how far each one is from it.
fn places(look: &RoomLook, tile: (i32, i32), (x, y): (i32, i32), wanted: (i32, i32)) -> impl Iterator<Item = (i32, Place)> {
    directions(tile).iter().flat_map(move |&direction| {
        let size = turned(tile, direction);
        let shifts = (0..=size.0 - wanted.0).flat_map(move |dx| (0..=size.1 - wanted.1).map(move |dy| (dx, dy)));
        shifts
            .filter(move |(dx, dy)| look.is_level((x - dx, y - dy), size))
            .map(move |(dx, dy)| (dx * dx + dy * dy, Place { x: x - dx, y: y - dy, direction }))
    })
}

/// Whether a stacking tile can go under this much of a tile of the room.
pub fn fits(look: &RoomLook, tile: (i32, i32), target: (i32, i32), wanted: (i32, i32)) -> bool {
    places(look, tile, target, wanted).next().is_some()
}

fn is_quiet(look: &RoomLook, place: Place, tile: (i32, i32)) -> bool {
    !look.people.iter().any(|person| overlaps(place, tile, *person, (1, 1)))
}

/// The stacking tile to use for a furni, and where it has to be: the largest one that is already there, or else the largest one that
/// fits. The hotel does not put one where somebody is, so those places are the last ones. The one that has just refused to move is left
/// out when there are others.
pub fn under(look: &RoomLook, tiles: &[StackTile], target: (i32, i32), size: (i32, i32), balky: Option<usize>) -> Option<(usize, Place)> {
    let mut largest: Vec<usize> = (0..tiles.len()).filter(|index| tiles.len() == 1 || balky != Some(*index)).collect();
    largest.sort_by_key(|&index| std::cmp::Reverse(area_of(tiles[index].size)));
    [(size, true), ((1, 1), true), (size, false), ((1, 1), false)].into_iter().find_map(|(wanted, has_to_be_quiet)| {
        let stays = |&index: &usize| Some((index, tiles[index].at.filter(|at| covers(*at, tiles[index].size, target, wanted))?));
        let goes = |&index: &usize| {
            let tile = tiles[index].size;
            let places = places(look, tile, target, wanted).filter(|(_, place)| !has_to_be_quiet || is_quiet(look, *place, tile));
            places.min_by_key(|(distance, _)| *distance).map(|(_, place)| (index, place))
        };
        largest.iter().find_map(stays).or_else(|| largest.iter().find_map(goes))
    })
}

/// Where a stacking tile is out of the way of a furni: at home, or else on level floor where there is nobody, out of the preset or
/// else as far as it can be.
pub fn aside(look: &RoomLook, tile: (i32, i32), home: Option<Place>, (target, size): Area, (root, preset): Area) -> Option<Place> {
    let is_away = |place: &Place| !overlaps(*place, tile, target, size) && is_quiet(look, *place, tile);
    if let Some(home) = home.filter(is_away) {
        return Some(home);
    }
    let corners = (0..look.width).flat_map(|x| (0..look.length).map(move |y| (x, y)));
    let all = corners.flat_map(|(x, y)| directions(tile).iter().map(move |&direction| Place { x, y, direction }));
    let mut furthest = None;
    for place in all.filter(is_away).filter(|place| look.is_level((place.x, place.y), turned(tile, place.direction))) {
        if !overlaps(place, tile, root, preset) {
            return Some(place);
        }
        let distance = (place.x - target.0).pow(2) + (place.y - target.1).pow(2);
        if furthest.is_none_or(|(most, _)| distance > most) {
            furthest = Some((distance, place));
        }
    }
    furthest.map(|(_, place)| place)
}

/// Where the furni wait until they go to their places.
pub struct Yard {
    pub pile: (i32, i32),
    /// The triggers go apart from the rest: together they would already work.
    pub triggers: (i32, i32),
    /// Where a furni is used until it has its state.
    pub aside: (i32, i32),
}

pub fn pile_at(look: &RoomLook, tile: (i32, i32), (x, y): (i32, i32)) -> Option<(i32, i32)> {
    let shifts = (0..tile.0).flat_map(|dx| (0..tile.1).map(move |dy| (dx, dy)));
    let level = shifts.filter(|(dx, dy)| look.is_level((x - dx, y - dy), tile));
    level.min_by_key(|(dx, dy)| dx * dx + dy * dy).map(|(dx, dy)| (x - dx, y - dy))
}

/// A corner and a size.
pub type Area = ((i32, i32), (i32, i32));

pub fn yard(look: &RoomLook, kinds: &Kinds, tile: (i32, i32), (root, size): Area, chosen: Option<(i32, i32)>) -> Option<Yard> {
    let covered = look.covered(kinds);
    let wired: HashSet<_> = look
        .furni
        .values()
        .filter(|furni| WIRED.iter().any(|prefix| furni.class.starts_with(prefix)))
        .map(|furni| (furni.place.x, furni.place.y))
        .collect();
    let corners = || (0..look.width).flat_map(|x| (0..look.length).map(move |y| (x, y)));
    let is_inside = |(x, y): (i32, i32)| (root.0..root.0 + size.0).contains(&x) && (root.1..root.1 + size.1).contains(&y);
    let each = |(x, y): (i32, i32), (width, length): (i32, i32)| (x..x + width).flat_map(move |x| (y..y + length).map(move |y| (x, y)));
    let is_free = |at, size| look.is_level(at, size) && each(at, size).all(|tile| !covered.contains(&tile));
    // The pile and the tile of the triggers, beside it on the same stacking tile.
    let both = if tile.0 > 1 { (2, 1) } else { (1, tile.1.min(2)) };
    let is_quiet = |at| look.is_level(at, tile) && each(at, both).all(|at| !wired.contains(&at));
    let outside = |at, size| each(at, size).all(|tile| !is_inside(tile));
    let pile = chosen
        .or_else(|| corners().find(|&at| is_free(at, tile) && outside(at, tile)))
        .or_else(|| corners().find(|&at| is_free(at, tile)))
        .or_else(|| corners().find(|&at| is_quiet(at)))?;
    let triggers = (pile.0 + both.0 - 1, pile.1 + both.1 - 1);
    let is_apart = |at: &(i32, i32)| each(*at, (2, 2)).all(|at| each(pile, tile).all(|pile| pile != at));
    let aside = corners().filter(is_apart).find(|&at| is_free(at, (2, 2)) && outside(at, (2, 2))).unwrap_or(pile);
    Some(Yard { pile, triggers, aside })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_triggers_wait_beside_the_pile_and_not_on_it() {
        let look = RoomLook { width: 8, length: 8, floor: vec![Some(0); 64].into(), ..RoomLook::default() };
        let triggers = |tile| {
            let yard = yard(&look, &Kinds::default(), tile, ((4, 4), (2, 2)), None).unwrap();
            (yard.triggers.0 - yard.pile.0, yard.triggers.1 - yard.pile.1)
        };
        assert_eq!([(1, 1), (2, 1), (1, 2), (2, 2), (4, 4)].map(triggers), [(0, 0), (1, 0), (0, 1), (1, 0), (1, 0)]);
    }
}
