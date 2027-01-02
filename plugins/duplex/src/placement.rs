//! A preset seen where it would be built: it goes with the pointer until a click leaves it there, and then it is pushed and turned
//! until it is built. Its colours tell which furni would not be right there.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use plugins::prelude::*;

use crate::area::Area;
use crate::crowd::Crowd;
use crate::format::Location;
use crate::hangings::Hangings;
use crate::look::{Kinds, RoomLook, direction_of, turned};
use crate::pack::{Model, Piece};
use crate::pad::TilePad;
use crate::post_config::{FurniOverride, PostConfig};
use crate::room_preview::{by_sight, visible};
use crate::stock::Need;
use crate::walls::{Corner, Hung, usual_hooks};

/// The client shows 5,000 of a plugin, with those of the walls.
pub const MOST_GHOSTS: usize = 4_900;
/// So many go with the pointer: the highest ones, that hide the others. All are seen once it stays somewhere.
const FOLLOWING: usize = 1_000;
/// How many are shown or moved each time.
const GHOSTS_AT_ONCE: usize = 300;
const SOLID: u8 = 65;
/// Those that would not be right are seen better.
const TOLD: u8 = 85;
/// The marks over the room are 500 at most, with those of the walls.
const MOST_PAINTED: usize = 400;
const MOST_TOLD: usize = 250;
/// Dark furni hardly take a colour, so the first ones also have a line around them. The client takes long to draw each line.
const MOST_OUTLINED: usize = 100;
pub const FITS: Color = Color::of(0x4c_9a_ff);
const QUIET: Color = Color::of(0x3c_3c_3c);
/// The columns and the lines of what explains the colours.
const COLUMN: i32 = 200;
const ROW: i32 = 18;

/// How one of the preset would be there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fate {
    /// There is no floor under it.
    Outside,
    /// The player does not have it.
    Missing,
    /// It would go into something of the room.
    Crowded,
    Right,
}

impl Fate {
    pub fn color(self) -> Color {
        match self {
            Self::Outside => Color::of(0xff_45_3a),
            Self::Missing => Color::of(0xb7_5c_ff),
            Self::Crowded => Color::of(0xff_9a_1f),
            Self::Right => FITS,
        }
    }
}

/// How many of the preset would not be right.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Counts {
    outside: usize,
    missing: usize,
    crowded: usize,
}

/// One of the furni of the preset, as it is seen.
pub struct Shape {
    pub id: i32,
    class: Rc<str>,
    at: Location,
    direction: Direction,
    state: i32,
    size: (i32, i32),
    colour: Option<Color>,
    pub is_missing: bool,
}

impl Shape {
    fn tile(&self, (x, y): (i32, i32)) -> (i32, i32) {
        (x + self.at.x, y + self.at.y)
    }

    /// How it is seen when the preset begins there. With a colour, instead of its own one.
    pub fn ghost(&self, corner: (i32, i32), base: i32, told: Option<Fate>, opacity: u8) -> Ghost {
        let ghost = Ghost::new(&self.class, self.tile(corner)).direction(self.direction).state(self.state);
        let ghost = ghost.height(base as f32 + self.at.z as f32).opacity(opacity);
        match told.map(Fate::color).or(self.colour) {
            Some(color) => ghost.tint(color),
            None => ghost,
        }
    }
}

#[derive(Default)]
pub struct Outline {
    pub size: (i32, i32),
    /// What hides the others goes first.
    pub shapes: Vec<Shape>,
    /// The tile where each furni begins, also of those that are not seen.
    begins: Vec<(i32, i32)>,
    missing: usize,
    walls: Vec<Hung>,
    /// How many times it is turned to the right, and the size it had before.
    turned: (i32, (i32, i32)),
}

impl Outline {
    pub fn of(model: &Model, kinds: &Kinds, needs: &[Need], post_config: &PostConfig) -> Self {
        let missing = missing(model, needs, post_config);
        // Each kind is looked for only once, as thousands of furni are of a few ones.
        let known: Vec<_> = model.classes.iter().map(|(class, _)| Some((class.clone(), kinds.of(class)?.size))).collect();
        let shape = |piece: &Piece| {
            let (class, size) = match post_config.get(piece.id) {
                Some(FurniOverride::Skip) => return None,
                Some(FurniOverride::SubstituteClass(other)) => (Rc::from(other.as_str()), kinds.of(other)?.size),
                _ => known.get(piece.class)?.clone()?,
            };
            let size = turned(size, piece.rotation);
            let colour = model.colours.get(&piece.id).map(|&[red, green, blue]| Color::rgb(red, green, blue));
            let (direction, is_missing) = (direction_of(piece.rotation), missing.contains(&piece.id));
            Some(Shape { id: piece.id, class, at: piece.at, direction, state: piece.state, size, colour, is_missing })
        };
        let mut seen = visible(model);
        seen.sort_by_cached_key(|piece| by_sight(model, piece));
        let built = model.furni.iter().filter(|piece| post_config.get(piece.id) != Some(&FurniOverride::Skip));
        let begins = built.map(|piece| (piece.at.x, piece.at.y)).collect();
        let shapes = seen.into_iter().filter_map(shape).collect();
        Self { size: model.size(), shapes, begins, missing: missing.len(), ..Self::default() }
    }

    /// With what goes on the walls, as it is before it is turned.
    pub fn with_walls(mut self, walls: &[Hung], quarters: i32, size: (i32, i32)) -> Self {
        (self.walls, self.turned) = (walls.to_vec(), (quarters, size));
        self
    }

    pub fn classes(&self) -> impl Iterator<Item = Rc<str>> {
        self.shapes.iter().map(|shape| shape.class.clone())
    }

    /// Those of a wall that is not there are hung by hand later.
    pub fn hang(&self, hangings: &mut Hangings, tile: (i32, i32), floor: &RoomLook, wall_top: f64) {
        let (quarters, size) = self.turned;
        let corner = Corner { tile, base: floor.lowest(tile, self.size).unwrap_or_default(), wall_top };
        let mut all = Vec::new();
        for is_right in [false, true] {
            let group: Vec<&Hung> = self.walls.iter().filter(|hung| hung.is_right == is_right).collect();
            let hooks = usual_hooks(&group, corner, quarters, size, |x, y| floor.height(x, y));
            all.extend(group.into_iter().cloned().zip(hooks.into_iter().flatten()));
        }
        hangings.show(all, wall_top);
    }
}

/// The furni that there are not enough of: the last ones of each class, as they are placed in order.
fn missing(model: &Model, needs: &[Need], post_config: &PostConfig) -> HashSet<i32> {
    let mut short: HashMap<&str, usize> =
        needs.iter().filter(|need| need.missing > 0).map(|need| (need.class.as_str(), need.missing)).collect();
    let mut missing = HashSet::new();
    if short.is_empty() {
        return missing;
    }
    for piece in model.furni.iter().rev() {
        let class = match post_config.get(piece.id) {
            Some(FurniOverride::Skip | FurniOverride::ReuseExisting(_)) => continue,
            Some(FurniOverride::SubstituteClass(other)) => other.as_str(),
            None => model.classes.get(piece.class).map_or("", |(class, _)| class),
        };
        if let Some(left) = short.get_mut(class).filter(|left| **left > 0) {
            *left -= 1;
            missing.insert(piece.id);
        }
    }
    missing
}

pub struct Placement {
    pub outline: Outline,
    crowd: Crowd,
    /// The tile where the preset begins, once the pointer was over the floor.
    pub corner: Option<(i32, i32)>,
    /// Whether it stays there, and the pointer does not take it.
    pub is_left: bool,
    /// The lowest floor under it, where there is some.
    base: Option<i32>,
    fates: Vec<Fate>,
    counts: Counts,
    /// The tiles of those that would not be right, in order.
    told: Vec<((i32, i32), Fate)>,
    /// Those from this one on have no line around them.
    outlined: usize,
    ghosts: Vec<GhostId>,
    /// Which ghost is moved next, and how many are not as they should.
    turn: usize,
    behind: usize,
    hangings: Hangings,
    wall_top: f64,
    pub pad: TilePad,
}

impl Placement {
    pub fn new(outline: Outline, crowd: Crowd, wall_top: f64) -> Self {
        Self {
            outline,
            crowd,
            corner: None,
            is_left: false,
            base: None,
            fates: Vec::new(),
            counts: Counts::default(),
            told: Vec::new(),
            outlined: 0,
            ghosts: Vec::new(),
            turn: 0,
            behind: 0,
            hangings: Hangings::default(),
            wall_top,
            pad: TilePad::default(),
        }
    }

    /// Where it is built when it stays there: its first tile and its lowest floor.
    pub fn place(&self) -> Option<((i32, i32), i32)> {
        self.corner.zip(self.base).filter(|_| self.is_left)
    }

    /// Whether it can be built there. What is outside can only be left out like what is missing.
    pub fn is_ready(&self, skips_missing: bool) -> bool {
        self.place().is_some() && (skips_missing || self.counts.outside == 0)
    }

    /// What its colours mean, in two columns.
    pub fn explain(&self, draw: &mut Sketch, (left, top): (i32, i32)) {
        for (index, (color, line)) in (0..).zip(self.legend()) {
            let (x, y) = (left + index % 2 * COLUMN, top + index / 2 * ROW);
            if let Some(color) = color {
                draw.rect((x, y + 2), (10, 10)).color(color).round(2);
            }
            draw.text(Hotel.translate(line), (x + if color.is_some() { 16 } else { 0 }, y)).size(11).color(QUIET);
        }
    }

    fn legend(&self) -> Vec<(Option<Color>, String)> {
        if self.corner.is_none() {
            return Vec::new();
        }
        let Counts { outside, missing, crowded } = self.counts;
        let some = [
            (outside, Fate::Outside, format!("Outside the floor: {outside}")),
            (crowded, Fate::Crowded, format!("On other furni: {crowded}")),
            (missing, Fate::Missing, format!("Missing: {missing}")),
        ];
        let mut lines: Vec<_> = some.into_iter().filter(|(count, ..)| *count > 0).map(|(_, fate, line)| (Some(fate.color()), line)).collect();
        if !self.crowd.is_known() {
            lines.push((None, "Looking at the room...".into()));
        } else if lines.is_empty() {
            lines.push((Some(FITS), "Everything fits here.".into()));
        }
        let (seen, all) = (self.ghosts.len(), self.outline.shapes.len());
        if seen < all {
            lines.push((None, format!("Showing {seen} of {all} furni.")));
        }
        lines
    }

    /// How many are seen while it is like this.
    fn wanted(&self) -> usize {
        self.outline.shapes.len().min(if self.is_left { MOST_GHOSTS } else { FOLLOWING })
    }

    /// Takes it to where the pointer is, looks at the room and shows a few more.
    pub fn follow(&mut self, tile: Option<Tile>, now: Duration, floor: &RoomLook) {
        if self.is_left {
            if let Some(step) = self.pad.go_on(now) {
                self.push(step, floor);
            }
        } else if let Some(tile) = tile.map(|tile| (tile.x, tile.y)).filter(|tile| Some(*tile) != self.corner) {
            self.go_to(tile, floor);
        }
        if self.crowd.step() {
            let before = std::mem::take(&mut self.fates);
            self.judge(floor);
            if self.fates != before {
                self.behind = self.wanted();
            }
        }
        self.show();
    }

    fn go_to(&mut self, corner: (i32, i32), floor: &RoomLook) {
        self.corner = Some(corner);
        self.judge(floor);
        self.behind = self.wanted();
        self.outline.hang(&mut self.hangings, corner, floor, self.wall_top);
    }

    /// The player clicked there: it stays.
    pub fn leave(&mut self, tile: (i32, i32), floor: &RoomLook) {
        self.is_left = true;
        self.go_to(tile, floor);
        self.show();
    }

    /// It goes with the pointer again.
    pub fn take(&mut self) {
        (self.is_left, self.pad) = (false, TilePad::default());
        self.leave_out_the_rest();
        self.behind = self.wanted();
    }

    /// Those that are more than it shows now.
    fn leave_out_the_rest(&mut self) {
        let wanted = self.wanted();
        if self.ghosts.len() > wanted {
            // From the last one, as the client moves all those that come after each one.
            self.ghosts.drain(wanted..).rev().for_each(GhostId::remove);
            self.turn = 0;
        }
    }

    /// The arrows push it a tile, also out of the floor, but not so far that nothing of it is in the room.
    pub fn push(&mut self, step: (i32, i32), floor: &RoomLook) {
        let Some((x, y)) = self.corner.filter(|_| self.is_left) else { return };
        let (width, length) = self.outline.size;
        let within = |at: i32, own: i32, side: i32| at.clamp(1 - own.max(1), (side - 1).max(0));
        let next = (within(x + step.0, width, floor.width), within(y + step.1, length, floor.length));
        if next != (x, y) {
            self.go_to(next, floor);
        }
    }

    /// Shows it turned. When it was left somewhere, its middle stays there.
    pub fn change(&mut self, outline: Outline, floor: &RoomLook) {
        let before = std::mem::replace(&mut self.outline, outline).size;
        let shift = if self.is_left { ((before.0 - self.outline.size.0) / 2, (before.1 - self.outline.size.1) / 2) } else { (0, 0) };
        self.leave_out_the_rest();
        if let Some((x, y)) = self.corner {
            self.go_to((x + shift.0, y + shift.1), floor);
        }
    }

    /// How each one would be there.
    fn judge(&mut self, floor: &RoomLook) {
        let Some(corner) = self.corner else { return };
        self.base = floor.lowest(corner, self.outline.size);
        let base = f64::from(self.base.unwrap_or_default());
        let fate = |shape: &Shape| {
            let (x, y) = shape.tile(corner);
            if floor.height(x, y).is_none() {
                Fate::Outside
            } else if shape.is_missing {
                Fate::Missing
            } else if self.crowd.hits(&shape.class, (x, y), shape.size, base + shape.at.z) {
                Fate::Crowded
            } else {
                Fate::Right
            }
        };
        self.fates = self.outline.shapes.iter().map(fate).collect();
        let is_outside = |(x, y): &&(i32, i32)| floor.height(corner.0 + x, corner.1 + y).is_none();
        self.counts = Counts {
            outside: self.outline.begins.iter().filter(is_outside).count(),
            missing: self.outline.missing,
            crowded: self.fates.iter().filter(|fate| **fate == Fate::Crowded).count(),
        };
        let mut others = self.fates.iter().enumerate().filter(|(_, fate)| **fate != Fate::Right);
        self.outlined = others.nth(MOST_OUTLINED).map_or(self.fates.len(), |(index, _)| index);
        // The worst of each tile of the room.
        let mut worst = vec![Fate::Right; (floor.width * floor.length) as usize];
        for (shape, fate) in self.outline.shapes.iter().zip(&self.fates).filter(|(_, fate)| **fate != Fate::Right) {
            let (x, y) = shape.tile(corner);
            for (x, y) in (Area { x, y, width: shape.size.0, length: shape.size.1 }).tiles().filter(|(x, y)| floor.height(*x, *y).is_some()) {
                let known = &mut worst[(y * floor.width + x) as usize];
                *known = (*known).min(*fate);
            }
        }
        let tiles = (0..floor.width).flat_map(|x| (0..floor.length).map(move |y| (x, y)));
        let told = tiles.map(|(x, y)| ((x, y), worst[(y * floor.width + x) as usize]));
        self.told = told.filter(|(_, fate)| *fate != Fate::Right).collect();
    }

    fn show(&mut self) {
        let Some(corner) = self.corner else { return };
        let (base, wanted) = (self.base.unwrap_or_default(), self.wanted());
        let some = self.behind.min(GHOSTS_AT_ONCE);
        for _ in 0..some {
            let told = Some(self.fates[self.turn]).filter(|fate| *fate != Fate::Right);
            let ghost = self.outline.shapes[self.turn].ghost(corner, base, told, if told.is_some() { TOLD } else { SOLID });
            let ghost = match told.filter(|_| self.turn < self.outlined) {
                Some(fate) => ghost.outline(fate.color()),
                None => ghost,
            };
            match self.ghosts.get(self.turn) {
                Some(id) => id.change(&ghost),
                None => self.ghosts.push(ghost.show()),
            }
            self.turn = (self.turn + 1) % wanted;
        }
        self.behind -= some;
    }

    pub fn draw(&self, over: &mut Overlay, floor: &RoomLook) {
        self.hangings.draw(over);
        let Some((x, y)) = self.corner else { return };
        let area = Area { x, y, width: self.outline.size.0, length: self.outline.size.1 };
        let told = self.told.iter().take(MOST_TOLD);
        told.clone().for_each(|(tile, fate)| _ = over.tile(*tile).paint(fate.color()).opacity(60));
        let left = MOST_PAINTED - told.len();
        let is_told = |tile: &(i32, i32)| self.told.binary_search_by_key(tile, |(at, _)| *at).is_ok();
        let tiles = area.outlined(MOST_PAINTED as i32).filter(|(x, y)| floor.height(*x, *y).is_some());
        for tile in tiles.filter(|tile| !is_told(tile)).take(left) {
            over.tile(tile).paint(FITS).opacity(45);
        }
    }

    /// Its ghosts and what hangs on the walls stay in the room, for who goes on with them.
    pub fn into_parts(self) -> (Outline, Vec<GhostId>, Hangings) {
        (self.outline, self.ghosts, self.hangings)
    }

    pub fn clear(&mut self) {
        self.hangings.clear();
        if !self.ghosts.is_empty() {
            Scenery.remove_ghosts();
        }
    }
}
