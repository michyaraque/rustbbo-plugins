//! What hangs on the walls. The hotel tells where when you enter a room and then only what changes, and there is no way to ask for it.

use std::collections::HashMap;

use plugins::packets::Fields;
use plugins::prelude::*;
use serde::{Deserialize, Serialize};

use crate::look::RoomLook;
use crate::script::Arrival;

/// The pixels of a tile along a wall.
const TILE: i32 = 32;
/// Everything up and down is counted in halves of a pixel, because a wall goes down one for each two that it goes along.
const HALVES: f64 = 64.0;
const WALL_HEIGHT: f64 = 3.6;
const HIGHEST_FLOOR: i32 = 20;
/// The walls of the room are as high as its floor needs.
const NOT_FIXED: i32 = -1;
const POSTER: &str = "poster";
const DIMMER: &str = "roomdimmer";
/// The client hangs them in another way, and asks for their text.
const NOTES: [&str; 4] = ["post.it", "post_it", "post.it.vd", "post_it_vd"];

pub fn is_note(class: &str) -> bool {
    NOTES.contains(&class)
}

/// Whether what the hotel says of one is which one it is, and not the state it is in.
fn is_poster(class: &str) -> bool {
    class.strip_prefix(POSTER).is_some_and(|number| number.parse::<i32>().is_ok())
}

/// Whether what the hotel says of one is what it shows, like the picture of a photo. The numbers are states, and a dimmer says its light.
fn tells_which(text: &str) -> bool {
    text.trim_start().starts_with('{')
}

/// Whether it is used to put it in another state. A dimmer has its own window.
pub fn has_states(class: &str) -> bool {
    !is_poster(class) && class != DIMMER
}

/// The hotel says how far one is under the top of its wall, and over the floor from the height of that tile.
#[derive(Debug, Clone, Copy)]
pub struct Ground<'a> {
    pub look: &'a RoomLook,
    pub wall_top: f64,
}

/// How far down the hotel is asked to put one.
const LOWEST: i32 = 200;

impl Ground<'_> {
    fn has(self, (x, y): (i32, i32)) -> bool {
        (0..self.look.width).contains(&x) && (0..self.look.length).contains(&y)
    }

    fn halves_under_the_top(self, tile: (i32, i32)) -> i32 {
        let height = match self.look.height(tile.0, tile.1) {
            Some(floor) => f64::from(floor),
            None if self.has(tile) => self.wall_top,
            None => 0.0,
        };
        ((self.wall_top - height) * HALVES).round() as i32
    }

    /// How far it is from the places that the client asks for: in the room, and not over or far under its tile. In a room whose floor
    /// begins at the edge the client asks for some that are over it, but never for tiles far before the first one.
    fn strangeness(self, told: Hook) -> i32 {
        let (x, y) = told.tile_behind();
        let outside = match x.min(y) {
            ..-1 => 5,
            -1 => 2,
            _ => i32::from(!self.has((x, y))),
        };
        let down = told.down();
        outside + if (0..=LOWEST).contains(&down) { 0 } else { 1 + i32::from(down.abs() > LOWEST) }
    }
}

/// Where the player wants what hangs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Aim {
    pub tile: (i32, i32),
    /// Whether it goes to the other wall.
    pub is_turned: bool,
    /// How far it is pushed from the tile to the right and down, in pixels.
    pub push: (i32, i32),
    /// How much higher it goes, in hundredths of the height of a tile.
    pub up: i32,
}

/// How far something is seen to the right and down, in tiles.
pub fn seen((x, y, z): (f64, f64, f64)) -> (f64, f64) {
    (x - y, (x + y) / 2.0 - z)
}

/// A place on the walls. The two walls of a corner are the left one and the right one, and both go from left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hook {
    pub is_right: bool,
    /// How far to the right, in pixels.
    pub along: i32,
    /// Which wall of those that look to the same side: the row or the column of tiles behind it.
    pub depth: i32,
    /// How far under the top of the wall, in halves of a pixel.
    pub drop: i32,
}

impl Hook {
    /// From `:w=3,2 l=6,58 l`, as the hotel writes it.
    pub fn read(text: &str) -> Option<Self> {
        let mut parts = text.split_whitespace();
        let pair = |part: Option<&str>, sign: &str| {
            let (one, two) = part?.strip_prefix(sign)?.split_once(',')?;
            Some((one.parse::<i32>().ok()?, two.parse::<i32>().ok()?))
        };
        let (x, y) = pair(parts.next(), ":w=")?;
        let (across, down) = pair(parts.next(), "l=")?;
        let is_right = match parts.next()? {
            "r" => true,
            "l" => false,
            _ => return None,
        };
        let is_near = [x, y, across, down].iter().all(|number| number.unsigned_abs() < 10_000);
        is_near.then(|| {
            if is_right {
                Self { is_right, along: x * TILE + across, depth: y, drop: 2 * down - across }
            } else {
                Self { is_right, along: across - y * TILE, depth: x, drop: 2 * down - (TILE - across) }
            }
        })
    }

    pub fn written(self) -> String {
        let ((x, y), side) = (self.tile_behind(), if self.is_right { 'r' } else { 'l' });
        format!(":w={x},{y} l={},{} {side}", self.along.rem_euclid(TILE), self.down())
    }

    fn down(self) -> i32 {
        let across = self.along.rem_euclid(TILE);
        (self.drop + if self.is_right { across } else { TILE - across }).div_euclid(2)
    }

    /// From how the hotel says it to how far it is under the top of the walls.
    pub fn under_the_top(self, ground: Ground) -> Self {
        Self { drop: self.drop + ground.halves_under_the_top(self.tile_behind()), ..self }
    }

    pub fn for_hotel(self, ground: Ground) -> Self {
        Self { drop: self.drop - ground.halves_under_the_top(self.tile_behind()), ..self }
    }

    /// So many hundredths of the height of a tile higher.
    pub fn higher(self, up: i32) -> Self {
        Self { drop: self.drop - (f64::from(up) * HALVES / 100.0).round() as i32, ..self }
    }

    /// Where it is seen there, on a wall that is so deep in the room.
    fn at((right, down): (f64, f64), is_right: bool, depth: i32, wall_top: f64) -> Self {
        let behind = f64::from(depth) + 0.5;
        let (x, y) = if is_right { (behind + right, behind) } else { (behind, behind - right) };
        let along = if is_right { x + 0.5 } else { 0.5 - y };
        let drop = (wall_top - (x + y) / 2.0 + down) * HALVES;
        Self { is_right, along: (along * f64::from(TILE)).round() as i32, depth, drop: drop.round() as i32 }
    }

    /// Whether the hotel would write both the same.
    pub fn is_at(self, other: Self) -> bool {
        self.written() == other.written()
    }

    fn tile_behind(self) -> (i32, i32) {
        let tile = self.along.div_euclid(TILE);
        if self.is_right { (tile, self.depth) } else { (self.depth, -tile) }
    }

    /// The tile of the floor in front of it.
    pub fn tile(self) -> (i32, i32) {
        let (x, y) = self.tile_behind();
        if self.is_right { (x, y + 1) } else { (x + 1, y) }
    }

    /// Where it is in the room, in tiles from the middle of the first one.
    pub fn point(self, wall_top: f64) -> (f64, f64, f64) {
        let along = f64::from(self.along) / f64::from(TILE) - 0.5;
        let (behind, height) = (f64::from(self.depth) + 0.5, wall_top - f64::from(self.drop) / HALVES);
        if self.is_right { (along, behind, height) } else { (behind, -along, height) }
    }

    /// Whether there is a wall there, from where there is floor.
    pub fn has_wall(self, is_floor: impl Fn(i32, i32) -> bool) -> bool {
        let ((x, y), (behind_x, behind_y)) = (self.tile(), self.tile_behind());
        is_floor(x, y) && !is_floor(behind_x, behind_y)
    }
}

/// Something of a preset that hangs on a wall. Its place is from where the preset begins, and its height from its lowest floor.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Hung {
    pub class_name: String,
    pub is_right: bool,
    pub along: i32,
    pub depth: i32,
    pub height: i32,
    pub state: i32,
    /// What tells it from the others of its class, like the picture of a photo.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
}

/// The number that the wired of a preset have for this one of its walls. The hotel tells them by negative numbers too, as a furni of the
/// floor can have the same number.
pub fn number_on_wall(index: usize) -> i32 {
    -1 - index as i32
}

impl Hung {
    /// Whether what hangs now is this one, and not another of its class.
    pub fn is_shown_by(&self, one: &Arrival) -> bool {
        one.class == self.class_name && (self.text.is_empty() || one.text == self.text)
    }
}

/// Where a preset begins in a room, for its walls.
#[derive(Debug, Clone, Copy)]
pub struct Corner {
    pub tile: (i32, i32),
    /// Its lowest floor.
    pub base: i32,
    pub wall_top: f64,
}

impl Corner {
    fn over_base(self) -> f64 {
        (self.wall_top - f64::from(self.base)) * HALVES
    }

    /// How far its beginning is along a wall, and which wall is there.
    fn begins(self, is_right: bool) -> (i32, i32) {
        let (x, y) = self.tile;
        if is_right { (x * TILE, y) } else { (-y * TILE, x) }
    }

    pub fn hung(self, class: &str, hook: Hook, state: i32, text: &str) -> Hung {
        let Hook { is_right, along, depth, drop } = hook;
        let (begins_along, begins_depth) = self.begins(is_right);
        let is_told_apart = tells_which(text);
        Hung {
            class_name: class.to_owned(),
            is_right,
            along: along - begins_along,
            depth: depth - begins_depth,
            height: (self.over_base() - f64::from(drop)).round() as i32,
            state: if is_poster(class) || is_told_apart { 0 } else { state },
            text: if is_told_apart { text.to_owned() } else { String::new() },
        }
    }

    pub fn hook(self, hung: &Hung) -> Hook {
        let (along, depth) = self.begins(hung.is_right);
        let drop = (self.over_base() - f64::from(hung.height)).round() as i32;
        Hook { is_right: hung.is_right, along: along + hung.along, depth: depth + hung.depth, drop }
    }
}

/// The same thing on the walls of a preset that is turned to the right so many times, when it is on one of the two walls that a room
/// has. The size is the one of the preset before it is turned.
pub fn turned(hung: &Hung, quarters: i32, (width, length): (i32, i32)) -> Option<Hung> {
    match (quarters.rem_euclid(4), hung.is_right) {
        (0, _) => Some(hung.clone()),
        (1, false) => Some(Hung { is_right: true, along: hung.along + (length - 1) * TILE, ..hung.clone() }),
        (3, true) => Some(Hung { is_right: false, along: hung.along - (width - 1) * TILE, ..hung.clone() }),
        _ => None,
    }
}

/// Where those of one side go when nobody chooses it, if there is a wall for most of them. The preset is turned so many times to the
/// right, and the size is the one it had before.
pub fn usual_hooks(
    group: &[&Hung],
    corner: Corner,
    quarters: i32,
    size: (i32, i32),
    floor: impl Fn(i32, i32) -> Option<i32>,
) -> Option<Vec<Hook>> {
    let hooks: Vec<Hook> = group.iter().map(|hung| turned(hung, quarters, size).map(|hung| corner.hook(&hung))).collect::<Option<_>>()?;
    let has_wall = |hook: &&Hook| hook.has_wall(|x, y| floor(x, y).is_some());
    (hooks.iter().filter(has_wall).count() * 2 > hooks.len()).then_some(hooks)
}

/// The same on the other wall, because those that hang only look to two sides. What is in a corner stays in a corner.
fn swapped(group: &[Hung]) -> Vec<Hung> {
    let along = |is_right| group.iter().filter(move |hung| hung.is_right == is_right).map(|hung| hung.along);
    let (last, first) = (along(true).max().unwrap_or_default(), along(false).min().unwrap_or_default());
    let swap =
        |hung: &Hung| Hung { is_right: !hung.is_right, along: hung.along - if hung.is_right { last } else { first }, ..hung.clone() };
    group.iter().map(swap).collect()
}

/// Where they go to be seen around a tile of the floor or as far from it as they are pushed, and as far one from another as in the
/// preset. There need not be a wall, nor a floor.
pub fn around(group: &[Hung], aim: Aim, ground: Ground) -> Option<Vec<Hook>> {
    let Aim { tile, is_turned, push, up } = aim;
    let floor = f64::from(ground.look.height(tile.0, tile.1)?);
    let group = if is_turned { swapped(group) } else { group.to_vec() };
    let from = Corner { tile: (0, 0), base: 0, wall_top: 0.0 };
    let all: Vec<(f64, f64)> = group.iter().map(|hung| seen(from.hook(hung).point(0.0))).collect();
    let first = all.first()?;
    let ends = |of: fn(&(f64, f64)) -> f64| all.iter().map(of).fold((f64::MAX, f64::MIN), |(low, high), one| (low.min(one), high.max(one)));
    let middle = |(low, high): (f64, f64)| (low + high) / 2.0;
    let tiles = |pixels: i32| f64::from(pixels) / f64::from(TILE);
    let to = seen((tile.0.into(), tile.1.into(), floor));
    let to = (to.0 + tiles(push.0), to.1 + tiles(push.1) - f64::from(up) / 100.0);
    // The client shows ghosts only in the middle of the tiles, so the first one goes to a middle.
    let sides = ends(|at| at.0);
    let right = (first.0 - middle(sides) + to.0).round() - first.0;
    let down = to.1 - middle(ends(|at| at.1));
    let mut hooks = vec![None; group.len()];
    for is_right in [false, true] {
        let nearest = group.iter().filter(|hung| hung.is_right == is_right).map(|hung| hung.depth).max();
        let Some(nearest) = nearest else { continue };
        let on_wall = |depth: i32| {
            let some = group.iter().zip(&all).enumerate().filter(move |(_, (hung, _))| hung.is_right == is_right);
            some.map(move |(index, (hung, at))| {
                (index, Hook::at((at.0 + right, at.1 + down), is_right, depth + hung.depth - nearest, ground.wall_top))
            })
        };
        // The row or the column of the floor there, and the first one that is in the room for all of them.
        let there = (to.1 + floor + if is_right { -to.0 } else { to.0 } / 2.0).round() as i32;
        let inside = if is_right { -(sides.0 + right) } else { sides.1 + right }.ceil() as i32;
        // All of these look the same: the nearest one where the hotel is asked for nothing strange, better behind than in front.
        let cost = |depth: &i32| {
            let strange: i32 = on_wall(*depth).map(|(_, hook)| ground.strangeness(hook.for_hotel(ground))).sum();
            (strange, *depth > there, (*depth - there).abs())
        };
        let depth = (0..=there.max(inside).max(0) + 1).min_by_key(cost)?;
        on_wall(depth).for_each(|(index, hook)| hooks[index] = Some(hook));
    }
    hooks.into_iter().collect()
}

/// Where the others of a wall go when one of them was hung somewhere by hand.
#[derive(Debug, Clone, Copy)]
pub struct Shift {
    is_right: bool,
    along: i32,
    depth: i32,
    /// What the height of one and how far it is under the top add up to.
    top: i32,
}

impl Shift {
    pub fn between(hung: &Hung, hook: Hook) -> Self {
        Self { is_right: hook.is_right, along: hook.along - hung.along, depth: hook.depth - hung.depth, top: hook.drop + hung.height }
    }

    pub fn hook(self, hung: &Hung) -> Hook {
        let Self { is_right, along, depth, top } = self;
        Hook { is_right, along: hung.along + along, depth: hung.depth + depth, drop: top - hung.height }
    }
}

/// What is known of one that hangs in the room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hanging {
    pub hook: Hook,
    pub text: String,
}

/// What hangs on the walls of the room.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Walls {
    all: HashMap<i32, Hanging>,
    /// Whether the plugin was there when the hotel told it.
    pub are_known: bool,
    /// The height that the owner of the room gave its walls.
    fixed: Option<i32>,
}

fn number(text: &str) -> Option<i32> {
    text.trim().parse().ok()
}

fn read_one(fields: &mut Fields) -> Option<(i32, Option<Hanging>)> {
    let (id, _type, location, text) = fields.take::<(String, i32, String, String)>()?;
    let (_expires, _usage, _owner) = fields.take::<(i32, i32, i32)>()?;
    Some((number(&id)?, Hook::read(&location).map(|hook| Hanging { hook, text })))
}

impl Walls {
    /// Another room begins.
    pub fn enter(&mut self) {
        *self = Self { are_known: true, ..Self::default() };
    }

    pub fn hear_height(&mut self, mut fields: Fields) {
        if let Some((_is_small, height)) = fields.take::<(bool, i32)>() {
            self.rise(height);
        }
    }

    /// The owner gave the walls this height.
    pub fn rise(&mut self, height: i32) {
        self.fixed = Some(height).filter(|height| *height != NOT_FIXED);
    }

    fn put(&mut self, (id, hanging): (i32, Option<Hanging>)) {
        match hanging {
            Some(hanging) => _ = self.all.insert(id, hanging),
            None => _ = self.all.remove(&id),
        }
    }

    pub fn hear_all(&mut self, mut fields: Fields) {
        let Some(owners) = fields.take::<Vec<(i32, String)>>() else { return };
        drop(owners);
        for _ in 0..fields.take::<i32>().unwrap_or_default() {
            let Some(one) = read_one(&mut fields) else { return };
            self.put(one);
        }
    }

    /// It says which one it was.
    pub fn hear_one(&mut self, mut fields: Fields) -> Option<i32> {
        let one = read_one(&mut fields)?;
        let id = one.0;
        self.put(one);
        Some(id)
    }

    pub fn hear_text(&mut self, mut fields: Fields) {
        let Some((id, text)) = fields.take::<(String, String)>() else { return };
        if let Some(hanging) = number(&id).and_then(|id| self.all.get_mut(&id)) {
            hanging.text = text;
        }
    }

    pub fn forget(&mut self, id: i32) {
        self.all.remove(&id);
    }

    pub fn of(&self, id: i32) -> Option<&Hanging> {
        self.all.get(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (i32, &Hanging)> {
        self.all.iter().map(|(id, hanging)| (*id, hanging))
    }

    /// How high the walls end in a room with this highest floor.
    pub fn top(&self, highest_floor: i32) -> f64 {
        match self.fixed {
            Some(height) => f64::from(height.min(HIGHEST_FLOOR)) + f64::from(height) + WALL_HEIGHT,
            None => f64::from(highest_floor.clamp(0, HIGHEST_FLOOR)) + WALL_HEIGHT,
        }
    }
}

/// How many times it can be used is up to the hotel: it goes to its next state.
const NEXT_STATE: i32 = 0;

pub fn use_it(id: i32) {
    Outgoing::UseWallItem.send((id, NEXT_STATE));
}

pub fn move_to(id: i32, hook: Hook) {
    Outgoing::MoveWallItem.send((id, hook.written()));
}

pub fn hang_yours(item: i32, hook: Hook) {
    Outgoing::PlaceObject.send(format!("{item} {}", hook.written()));
}

/// A furni of the Builders Club that is hung: its page, its offer, what else it says and its place.
pub type Lending = (i32, i32, String, String);
const ANY_PAGE: i32 = -1;

pub fn hang_lent(offer: i32, hook: Hook) {
    Outgoing::BuildersClubPlaceWallItem.send((ANY_PAGE, offer, String::new(), hook.written(), false));
}

/// Although it hides the room from others.
pub fn hang_anyway((page, offer, extra, location): Lending) {
    Outgoing::BuildersClubPlaceWallItem.send((page, offer, extra, location, true));
}

#[cfg(test)]
pub mod tests {
    use std::collections::HashSet;

    use super::*;

    fn text(text: &str) -> Vec<u8> {
        [(text.len() as u16).to_be_bytes().as_slice(), text.as_bytes()].concat()
    }

    fn numbers(numbers: &[i32]) -> Vec<u8> {
        numbers.iter().flat_map(|number| number.to_be_bytes()).collect()
    }

    /// As the hotel tells one.
    pub fn told((id, location, state): (i32, &str, &str)) -> Vec<u8> {
        [text(&id.to_string()), numbers(&[4_001]), text(location), text(state), numbers(&[-1, 1, 7])].concat()
    }

    pub fn all_told(hanging: &[(i32, &str, &str)]) -> Vec<u8> {
        let head = [numbers(&[1, 7]), text("Ana"), numbers(&[hanging.len() as i32])].concat();
        hanging.iter().fold(head, |all, one| [all, told(*one)].concat())
    }

    /// A flat room with a wall behind the tiles 1, 1.
    fn room(width: i32, length: i32) -> RoomLook {
        let floor = (0..length).flat_map(|y| (0..width).map(move |x| (x > 0 && y > 0).then_some(0))).collect();
        RoomLook { width, length, floor, ..RoomLook::default() }
    }

    const PLACES: [&str; 6] =
        [":w=3,2 l=6,58 l", ":w=7,0 l=14,52 r", ":w=0,5 l=31,-7 l", ":w=2,9 l=0,33 r", ":w=0,0 l=0,1 l", ":w=4,4 l=31,90 r"];

    #[test]
    fn a_place_is_written_as_it_was_read() {
        for place in PLACES {
            assert_eq!(Hook::read(place).unwrap().written(), place);
        }
        for broken in ["", ":w=1 l=2,3 l", ":w=1,2 l=2,3 x", "leftwall 1,2,3", ":w=1,2 l=2,3", ":w=2000000000,2 l=2,3 l"] {
            assert_eq!(Hook::read(broken), None, "{broken}");
        }
        assert_eq!((Hook::read(PLACES[0]).unwrap().tile(), Hook::read(PLACES[1]).unwrap().tile()), ((4, 2), (7, 1)));
    }

    #[test]
    fn it_keeps_its_place_from_where_the_preset_begins() {
        let from = Corner { tile: (3, 2), base: 1, wall_top: 5.6 };
        for place in PLACES {
            let hook = Hook::read(place).unwrap();
            let hung = from.hung("lamp", hook, 1, "1");
            assert_eq!(from.hook(&hung).written(), place);
            let to = Corner { tile: (4, 7), base: 0, wall_top: 4.6 };
            let there = to.hook(&hung);
            assert_eq!((there.tile().0 - hook.tile().0, there.tile().1 - hook.tile().1, there.drop), (1, 5, hook.drop), "{place}");
            assert_eq!(Shift::between(&hung, there).hook(&hung), there);
        }
        let taller = Corner { tile: (3, 2), base: 1, wall_top: 6.6 };
        let hung = from.hung("lamp", Hook::read(PLACES[0]).unwrap(), 1, "1");
        assert_eq!(taller.hook(&hung).written(), ":w=3,2 l=6,90 l", "it is as high over the floor");
    }

    #[test]
    fn the_others_go_with_the_first_one() {
        let from = Corner { tile: (0, 0), base: 0, wall_top: 3.6 };
        let hung = |place: &str| from.hung("lamp", Hook::read(place).unwrap(), 0, "0");
        let (one, two) = (hung(":w=3,0 l=10,40 r"), hung(":w=4,0 l=4,50 r"));
        let shift = Shift::between(&one, Hook::read(":w=6,2 l=30,30 r").unwrap());
        assert_eq!(shift.hook(&one).written(), ":w=6,2 l=30,30 r");
        assert_eq!(shift.hook(&two).written(), ":w=7,2 l=24,40 r");
        // On the other wall it goes on to the right, which is where the rows of tiles begin.
        let shift = Shift::between(&one, Hook::read(":w=0,8 l=10,40 l").unwrap());
        assert_eq!(shift.hook(&two).written(), ":w=0,7 l=4,56 l");
    }

    #[test]
    fn they_go_where_the_player_points() {
        let look = room(12, 12);
        let ground = Ground { look: &look, wall_top: 3.6 };
        let from = Corner { tile: (0, 0), base: 0, wall_top: 3.6 };
        let hung = |place: &str| from.hung("flag", Hook::read(place).unwrap(), 0, "0");
        let group = [hung(":w=3,0 l=10,40 r"), hung(":w=4,0 l=4,50 r"), hung(":w=2,0 l=20,60 r")];
        let seen = |hook: Hook| seen(hook.point(3.6));
        for (tile, is_turned) in [((7, 6), false), ((1, 10), false), ((10, 1), true), ((5, 1), true)] {
            let there = around(&group, Aim { tile, is_turned, ..Aim::default() }, ground).unwrap();
            let all: Vec<_> = there.iter().map(|hook| seen(*hook)).collect();
            let middle = |of: fn(&(f64, f64)) -> f64| {
                let (low, high) = all.iter().map(of).fold((f64::MAX, f64::MIN), |(low, high), one| (low.min(one), high.max(one)));
                (low + high) / 2.0
            };
            let (right, down) = (middle(|at| at.0) - f64::from(tile.0 - tile.1), middle(|at| at.1) - f64::from(tile.0 + tile.1) / 2.0);
            assert!(right.abs() <= 0.52 && down.abs() < 0.02, "{tile:?}: {right} {down}");
            assert!((all[0].0 - all[0].0.round()).abs() < 0.001, "the ghost of the first one is exact");
            for hook in there {
                assert_eq!(hook.is_right, !is_turned);
                let told = hook.for_hotel(ground);
                assert_eq!(told.under_the_top(ground), hook);
                assert_eq!(ground.strangeness(told), 0, "{}", told.written());
            }
        }
        let (one, two) = (seen(from.hook(&group[0])), seen(from.hook(&group[1])));
        let there = around(&group, Aim { tile: (7, 6), ..Aim::default() }, ground).unwrap();
        let (first, second) = (seen(there[0]), seen(there[1]));
        assert!((second.0 - first.0 - two.0 + one.0).abs() < 0.04 && (second.1 - first.1 - two.1 + one.1).abs() < 0.04);
        let aim = |x, y| Aim { tile: (x, y), ..Aim::default() };
        assert_eq!((around(&group, aim(0, 6), ground), around(&[], aim(7, 6), ground)), (None, None));
    }

    #[test]
    fn the_arrows_begin_where_they_are_best_seen() {
        let floor = |has: fn(i32, i32) -> bool| (0..81).map(|at| has(at % 9, at / 9).then_some(0)).collect();
        let room = RoomLook { width: 9, length: 9, floor: floor(|_, _| true), ..RoomLook::default() };
        assert_eq!(room.clearest(&HashSet::new(), 8), (4, 4));
        let (x, y) = room.clearest(&HashSet::from([(4, 4)]), 8);
        assert!(!((2..=5).contains(&x) && (2..=5).contains(&y)), "{x}, {y} is behind the furni");
        let half = RoomLook { floor: floor(|x, _| x > 5), ..room };
        assert!(half.clearest(&HashSet::new(), 8).0 > 5, "always on the floor");
    }

    #[test]
    fn they_can_be_pushed_out_of_the_room() {
        let look = room(12, 12);
        let ground = Ground { look: &look, wall_top: 3.6 };
        let from = Corner { tile: (0, 0), base: 0, wall_top: 3.6 };
        let group = [from.hung("flag", Hook::read(":w=3,0 l=0,40 r").unwrap(), 0, "0")];
        for is_turned in [false, true] {
            for (push, up) in [((-640, 0), 0), ((640, 0), 0), ((0, -480), 0), ((0, 480), 0), ((-320, 300), 0), ((0, 32), 250)] {
                let hook = around(&group, Aim { tile: (6, 6), is_turned, push, up }, ground).unwrap()[0];
                let (right, down) = seen(hook.point(3.6));
                let wanted = (f64::from(push.0) / 32.0, 6.0 + f64::from(push.1) / 32.0 - f64::from(up) / 100.0);
                assert!((right - wanted.0).abs() < 0.04 && (down - wanted.1).abs() < 0.04, "{push:?}: {right} {down}");
                let (x, y) = hook.tile_behind();
                assert!(x >= 0 && y >= 0, "{push:?}: {}", hook.for_hotel(ground).written());
            }
        }
    }

    #[test]
    fn a_corner_that_is_turned_is_still_a_corner() {
        let from = Corner { tile: (1, 1), base: 0, wall_top: 3.6 };
        let hung = |place: &str| from.hung("flag", Hook::read(place).unwrap(), 0, "0");
        let group = [hung(":w=0,3 l=16,40 l"), hung(":w=2,0 l=16,40 r")];
        let there = swapped(&group);
        assert_eq!([there[0].is_right, there[1].is_right], [true, false]);
        assert_eq!((there[0].along, there[1].along), (0, 0));
        assert_eq!(swapped(&there[..1])[0].is_right, group[0].is_right);
    }

    #[test]
    fn only_the_walls_that_a_room_has_can_be_turned() {
        let from = Corner { tile: (0, 0), base: 0, wall_top: 3.6 };
        let size = (6, 4);
        let left = from.hung("lamp", Hook::read(":w=-1,1 l=8,40 l").unwrap(), 0, "0");
        let right = from.hung("lamp", Hook::read(":w=5,-1 l=8,40 r").unwrap(), 0, "0");
        let place = |hung: Option<Hung>| hung.map(|hung| from.hook(&hung).tile());
        assert_eq!((place(turned(&left, 1, size)), place(turned(&right, 1, size))), (Some((2, 0)), None));
        assert_eq!((place(turned(&right, 3, size)), place(turned(&left, 3, size))), (Some((0, 0)), None));
        assert_eq!((turned(&left, 2, size), turned(&left, 4, size)), (None, Some(left.clone())));
        let there = turned(&left, 1, size).unwrap();
        assert_eq!(turned(&there, 3, (4, 6)), Some(left), "and back");
    }

    #[test]
    fn a_photo_is_told_from_the_others() {
        let from = Corner { tile: (0, 0), base: 0, wall_top: 3.6 };
        let hook = Hook::read(PLACES[0]).unwrap();
        let told = |class, state, text| {
            let hung = from.hung(class, hook, state, text);
            (hung.state, hung.text)
        };
        assert_eq!(told("lamp", 1, "1"), (1, String::new()));
        assert_eq!(told("poster500", 500, "500"), (0, String::new()));
        assert_eq!(told("photo", 0, "{\"w\":\"a\"}"), (0, "{\"w\":\"a\"}".to_owned()));
        assert_eq!(told("roomdimmer", 1, "2,1,1,#000000,255"), (1, String::new()), "any dimmer is the same");
    }

    #[test]
    fn the_walls_are_those_of_this_room() {
        let mut walls = Walls::default();
        walls.hear_one(Fields::new(told((1, PLACES[0], "0"))));
        assert!(!walls.are_known && walls.of(1).is_some());
        walls.enter();
        assert!(walls.are_known && walls.of(1).is_none());
        walls.hear_all(Fields::new(all_told(&[(1, PLACES[0], "0"), (2, "somewhere", "0"), (3, PLACES[1], "a")])));
        assert_eq!((walls.iter().count(), walls.of(3).unwrap().text.as_str()), (2, "a"));
        walls.hear_text(Fields::new([text("3"), text("b")].concat()));
        walls.hear_one(Fields::new(told((1, PLACES[2], "0"))));
        assert_eq!((walls.of(3).unwrap().text.as_str(), walls.of(1).unwrap().hook), ("b", Hook::read(PLACES[2]).unwrap()));
        walls.forget(1);
        assert!(walls.of(1).is_none());
        assert_eq!(walls.top(2), 5.6);
        walls.hear_height(Fields::new([vec![0], numbers(&[3])].concat()));
        assert_eq!(walls.top(2), 9.6);
    }
}
