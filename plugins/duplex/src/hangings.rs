//! What a preset has on the walls, seen before it hangs.

use plugins::prelude::*;

use crate::walls::{Hook, Hung, seen};

/// The marks over the room are 500 at most, with the tiles that are painted.
const MOST: usize = 90;
const SOLID: u8 = 75;
/// For those that cannot be seen exactly where they go.
const FAINT: u8 = 35;
/// How large the client draws a furni in a window, at most.
const PICTURE: (f64, f64) = (130.0, 110.0);
/// The side of the picture, and how far over its tile the client draws one.
const DOT: i32 = 11;
const GAP: i32 = 4;
/// It is never of the room, so nothing that stands on it moves the dots.
const OUTSIDE: Tile = Tile { x: -1, y: -1 };
/// The pixels of a tile along a wall, in the usual size.
const TILE: f64 = 32.0;
/// So few pixels from the middle of a tile cannot be told.
const NEAR: f64 = 4.0;
/// Two that are nearer than this, in tiles to the side and down, cover each other.
const COVERED: (f64, f64) = (2.0, 2.0);
const MOST_PICTURES: usize = 200;

/// How much larger than usual the room is seen. In a mirror both ways go backwards.
pub fn scale() -> f64 {
    let scale = match Camera.zoom() {
        Zoom::Half => 0.5,
        Zoom::Double => 2.0,
        Zoom::Four => 4.0,
        Zoom::Eight => 8.0,
        Zoom::Sixteen => 16.0,
        _ => 1.0,
    };
    if Camera.is_mirrored() { -scale } else { scale }
}

/// How far a place is from the tile outside, in pixels to the right and down.
fn from_outside((x, y, z): (f64, f64, f64), scale: f64) -> (i32, i32) {
    let (right, down) = (x - f64::from(OUTSIDE.x), y - f64::from(OUTSIDE.y));
    let pixels = |tiles: f64| (tiles * TILE * scale).round() as i32;
    (pixels(right - down), pixels((right + down) / 2.0 - z))
}

#[derive(Default)]
pub struct Hangings {
    all: Vec<(Hung, Hook)>,
    ghosts: Vec<GhostId>,
    wall_top: f64,
}

impl Hangings {
    /// Shows these, and no longer the ones of before.
    pub fn show(&mut self, mut all: Vec<(Hung, Hook)>, wall_top: f64) {
        all.truncate(MOST);
        if all == self.all {
            return;
        }
        let ghosts: Vec<Ghost> = with_ghosts(&all, wall_top).into_iter().map(|(hung, hook)| ghost(hung, *hook, wall_top)).collect();
        self.ghosts.drain(ghosts.len().min(self.ghosts.len())..).for_each(GhostId::remove);
        self.ghosts.iter().zip(&ghosts).for_each(|(id, ghost)| id.change(ghost));
        self.ghosts.extend(ghosts.iter().skip(self.ghosts.len()).map(Ghost::show));
        (self.all, self.wall_top) = (all, wall_top);
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn clear(&mut self) {
        self.ghosts.drain(..).for_each(GhostId::remove);
        self.all.clear();
    }

    /// The ghosts are in the middle of a tile, so a dot says where the others really go.
    pub fn draw(&self, over: &mut Overlay) {
        let mut others = self.all.iter().map(|(_, hook)| hook.point(self.wall_top)).filter(|at| !is_in_a_middle(*at)).peekable();
        if others.peek().is_none() {
            return;
        }
        let scale = scale();
        for at in others {
            let (right, down) = from_outside(at, scale);
            over.tile(OUTSIDE).image(image!("dot.png")).moved(right, down + DOT / 2 + GAP);
        }
    }
}

/// How large the picture of them all is, at least as large as the space that there is for it.
pub fn picture_size(all: &[(Hung, Hook)], (width, height): (i32, i32)) -> (i32, i32) {
    let places: Vec<(f64, f64)> = all.iter().map(|(_, hook)| seen(hook.point(0.0))).collect();
    let ((left, top), (right, bottom)) = bounds(&places).unwrap_or_default();
    let side = |tiles: f64, furni: f64| (tiles * TILE + furni).ceil() as i32;
    (side(right - left, PICTURE.0).max(width), side(bottom - top, PICTURE.1).max(height))
}

/// Exactly how they hang together, as large as in the room.
pub fn picture(draw: &mut Sketch, all: &[(Hung, Hook)], (width, height): (i32, i32)) {
    let places: Vec<(f64, f64)> = all.iter().map(|(_, hook)| seen(hook.point(0.0))).collect();
    let Some(((left, top), (right, bottom))) = bounds(&places) else { return };
    // The client lets the drawing move as far as there is something in it.
    draw.rect((0, 0), (width as u32, height as u32)).opacity(0);
    let pixel = |side: i32, at: f64, (first, last): (f64, f64)| (f64::from(side) / 2.0 + (at - (first + last) / 2.0) * TILE).round() as i32;
    for ((hung, hook), (x, y)) in all.iter().zip(places).take(MOST_PICTURES) {
        let look = FurniLook { direction: Some(side_of(*hook)), state: Some(hung.state), ..FurniLook::default() };
        draw.furni(&hung.class_name, look, (pixel(width, x, (left, right)), pixel(height, y, (top, bottom))));
    }
}

fn side_of(hook: Hook) -> Direction {
    if hook.is_right { Direction::South } else { Direction::East }
}

/// Which ones have a ghost: those that are seen where they go, and the others when they do not cover one.
fn with_ghosts(all: &[(Hung, Hook)], wall_top: f64) -> Vec<&(Hung, Hook)> {
    let place = |one: &(Hung, Hook)| {
        let (right, down) = seen(one.1.point(wall_top));
        (right.round(), down)
    };
    let (mut shown, others): (Vec<_>, Vec<_>) = all.iter().partition(|(_, hook)| is_in_a_middle(hook.point(wall_top)));
    for one in others {
        let (right, down) = place(one);
        let covers = |other: &&(Hung, Hook)| {
            let at = place(other);
            (at.0 - right).abs() < COVERED.0 && (at.1 - down).abs() < COVERED.1
        };
        if !shown.iter().any(covers) {
            shown.push(one);
        }
    }
    shown
}

/// The client hangs the ghosts of the wall at the same height on the wall behind their tile. With a colour that it does not know, and
/// that looks the same, it takes them for others and puts them at any height of any tile.
fn anywhere(class: &str) -> String {
    match class.split_once('*') {
        Some((class, colour)) => format!("{class}*0{colour}"),
        None => format!("{class}*0"),
    }
}

/// The first and the last corner of what is around them all.
fn bounds(places: &[(f64, f64)]) -> Option<((f64, f64), (f64, f64))> {
    let first = *places.first()?;
    Some(places.iter().fold((first, first), |(low, high), at| ((low.0.min(at.0), low.1.min(at.1)), (high.0.max(at.0), high.1.max(at.1)))))
}

fn is_in_a_middle(at: (f64, f64, f64)) -> bool {
    let (right, _) = seen(at);
    (right - right.round()).abs() * TILE < NEAR
}

fn ghost(hung: &Hung, hook: Hook, wall_top: f64) -> Ghost {
    let at = hook.point(wall_top);
    let solid = if is_in_a_middle(at) { SOLID } else { FAINT };
    solid_ghost(hung, hook, wall_top).opacity(solid)
}

/// Builds a solid wall-item ghost positioned at its exact room coordinates.
pub fn solid_ghost(hung: &Hung, hook: Hook, wall_top: f64) -> Ghost {
    let at = hook.point(wall_top);
    let (right, down) = seen(at);
    let (x, y) = hook.tile();
    let right = right.round() as i32;
    let tile = if hook.is_right { (y + right, y) } else { (x, x - right) };
    let height = f64::from(tile.0 + tile.1) / 2.0 - down;
    Ghost::new(anywhere(&hung.class_name), tile).direction(side_of(hook)).state(hung.state).height(height as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dots_are_where_the_client_hangs_them() {
        // The middle of the wall behind the tile 3, 0, as high as the wall.
        let hook = Hook::read(":w=3,-1 l=16,8 r").unwrap();
        assert_eq!(hook.point(3.6), (3.0, -0.5, 3.6));
        assert_eq!(from_outside((3.0, -0.5, 3.6), 1.0), (112, -43));
        assert_eq!(from_outside((3.0, -0.5, 3.6), 2.0), (224, -86));
        assert_eq!(from_outside((-1.0, -1.0, 0.0), -1.0), (0, 0));
        let hook = Hook::read(":w=-1,2 l=16,40 l").unwrap();
        assert_eq!(hook.point(3.6), (-0.5, 2.0, 2.6));
    }

    #[test]
    fn a_ghost_is_where_it_goes() {
        let hung = |class: &str| Hung { class_name: class.into(), ..Hung::default() };
        let hook = Hook::read(":w=3,0 l=16,72 r").unwrap();
        let shown = ghost(&hung("flag"), hook, 3.6);
        assert_eq!((&*shown.code, shown.tile, shown.direction), ("flag*0", Tile { x: 4, y: 1 }, Direction::South));
        // It is in front of the wall, so it is a bit higher to be seen in the same place: 1.6 and three halves of a tile.
        assert!((f64::from(shown.height.unwrap()) - 2.35).abs() < 0.01, "{:?}", shown.height);
        assert_eq!(ghost(&hung("lamp*2"), hook, 3.6).code, "lamp*02");
        let left = ghost(&hung("flag"), Hook::read(":w=0,3 l=16,72 l").unwrap(), 3.6);
        assert_eq!((left.tile, left.direction), (Tile { x: 1, y: 4 }, Direction::East));
        assert!(!is_in_a_middle(Hook::read(":w=3,0 l=26,72 r").unwrap().point(3.6)));
    }

    #[test]
    fn those_that_would_cover_another_only_have_a_dot() {
        let hung = |place: &str| (Hung { class_name: "flag".into(), ..Hung::default() }, Hook::read(place).unwrap());
        let shown = |places: &[&str]| {
            let all: Vec<_> = places.iter().map(|place| hung(place)).collect();
            with_ghosts(&all, 3.6).iter().map(|(_, hook)| all.iter().position(|(_, one)| one == hook).unwrap()).collect::<Vec<_>>()
        };
        assert_eq!(shown(&[":w=3,0 l=0,72 r", ":w=3,0 l=11,62 r", ":w=3,0 l=26,50 r", ":w=7,0 l=11,72 r"]), [0, 3]);
        assert_eq!(shown(&[":w=3,0 l=0,72 r", ":w=4,0 l=0,72 r"]), [0, 1], "each one is where it goes");
    }

    #[test]
    fn the_picture_has_space_for_them_all() {
        let hung = |place: &str| (Hung::default(), Hook::read(place).unwrap());
        assert_eq!(picture_size(&[hung(":w=3,0 l=16,72 r")], (350, 180)), (350, 180));
        assert_eq!(picture_size(&[hung(":w=0,0 l=16,72 r"), hung(":w=20,0 l=16,72 r")], (350, 180)), (770, 430));
    }
}
