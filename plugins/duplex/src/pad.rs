//! What moves the furni that go on the walls: the pointer or some arrows, which also push them to where the room has no floor, and how
//! high they are. The arrows that push a whole preset go from tile to tile.

use plugins::prelude::*;

use crate::hangings::scale;

const SIDE: i32 = 100;
const MIDDLE: i32 = SIDE / 2;
/// Each arrow is a button, this far from the middle, this large, and with this shape in it.
const AWAY: i32 = 34;
const BUTTON: i32 = 32;
const POINT: i32 = 8;
const HALF: i32 = 10;
const BLUE: Color = Color::of(0x41_8d_b0);
const EDGE: Color = Color::of(0x1c_4a_60);
const OFF: Color = Color::of(0xb9_c4_c9);
const OFF_EDGE: Color = Color::of(0x93_a0_a6);
/// A step of an arrow, in pixels of the usual size: a tile to the side, and half of one up or down.
const STEP: (i32, i32) = (32, 16);
const ARROWS: [(i32, i32); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
const KEYS: [Key; 4] = [Key::Left, Key::Right, Key::Up, Key::Down];
/// An arrow that is held for so long steps again, and then each time that this passes.
const HELD: Duration = Duration::from_millis(400);
const AGAIN: Duration = Duration::from_millis(200);
const NEXT_TILE: Duration = Duration::from_millis(120);
const MOST_STEPS: i32 = 100;
/// In hundredths of the height of a tile.
const HEIGHT_STEP: i32 = 10;
const HIGHEST: i32 = 4_000;

/// What the player chose in the small window. It stays for the next preset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Controls {
    /// Whether the arrows move them, and not the pointer.
    pub uses_arrows: bool,
    /// As they are written.
    pub steps: String,
    pub altitude: String,
}

impl Default for Controls {
    fn default() -> Self {
        Self { uses_arrows: false, steps: "1".into(), altitude: "0".into() }
    }
}

impl Controls {
    /// How many steps each click is.
    pub fn steps(&self) -> i32 {
        self.steps.trim().parse().map_or(1, |steps: i32| steps.clamp(1, MOST_STEPS))
    }

    /// How much higher they go, in hundredths of the height of a tile. While it is not a number yet it is nothing.
    pub fn up(&self) -> i32 {
        let written = self.altitude.trim().replace(',', ".").parse::<f64>().ok().filter(|up| up.is_finite());
        ((written.unwrap_or_default() * 100.0).round() as i32).clamp(-HIGHEST, HIGHEST)
    }

    /// So many clicks higher.
    pub fn rise(&mut self, clicks: i32) {
        let up = (self.up() + clicks * self.steps() * HEIGHT_STEP).clamp(-HIGHEST, HIGHEST);
        self.altitude = (f64::from(up) / 100.0).to_string();
    }
}

/// So many steps of an arrow, in pixels.
fn step(arrow: usize, steps: i32) -> (i32, i32) {
    let (x, y) = ARROWS[arrow % ARROWS.len()];
    (x * STEP.0 * steps, y * STEP.1 * steps)
}

/// The same with the arrows of the keyboard.
pub fn step_of(key: Key, steps: i32) -> Option<(i32, i32)> {
    KEYS.iter().position(|arrow| *arrow == key).map(|arrow| step(arrow, steps))
}

fn plus(one: (i32, i32), other: (i32, i32)) -> (i32, i32) {
    (one.0 + other.0, one.1 + other.1)
}

/// The arrows while the button is down.
#[derive(Default)]
pub struct Pad {
    /// The arrow that is held, and when it steps again.
    held: Option<(usize, Duration)>,
    /// How far they were pushed when the button went down.
    before: (i32, i32),
}

impl Pad {
    /// How far they are pushed after this, when it changes. An arrow steps at once, and what begins in another place drags them.
    pub fn touch(&mut self, touch: &CanvasTouch, push: (i32, i32), now: Duration, steps: i32) -> Option<(i32, i32)> {
        match touch.gesture {
            Gesture::Pressed => {
                self.before = push;
                let arrow = touch.id? as usize;
                self.held = Some((arrow, now + HELD));
                Some(plus(push, step(arrow, steps)))
            }
            Gesture::Dragged | Gesture::Released if self.held.is_some_and(|(arrow, _)| touch.over == Some(arrow as u32)) => {
                self.held = self.held.filter(|_| touch.gesture == Gesture::Dragged);
                None
            }
            Gesture::Dragged => {
                self.held = None;
                let pixels = |moved: i32| (f64::from(moved) / scale()).round() as i32;
                Some(plus(self.before, (pixels(touch.at.x - touch.from.x), pixels(touch.at.y - touch.from.y))))
            }
            Gesture::Released | Gesture::Clicked => {
                self.held = None;
                None
            }
            _ => None,
        }
    }

    /// The arrow that is still held steps again.
    pub fn go_on(&mut self, push: (i32, i32), now: Duration, steps: i32) -> Option<(i32, i32)> {
        let (arrow, next) = self.held.as_mut().filter(|(_, next)| now >= *next)?;
        *next = now + AGAIN;
        Some(plus(push, step(*arrow, steps)))
    }
}

pub fn draw(draw: &mut Sketch) {
    // Dragging can begin anywhere.
    draw.rect((0, 0), (SIDE as u32, SIDE as u32)).opacity(0);
    for (number, (x, y)) in (0..).zip(ARROWS) {
        let middle = (MIDDLE + x * AWAY, MIDDLE + y * AWAY);
        let corner = (middle.0 - BUTTON / 2, middle.1 - BUTTON / 2);
        draw.rect(corner, (BUTTON as u32, BUTTON as u32)).color(BLUE).border(EDGE).round(5).id(number);
        let at = |out: i32, side: i32| (middle.0 + x * out + y * side, middle.1 + y * out + x * side);
        draw.polygon([at(POINT, 0), at(-POINT / 2, HALF), at(-POINT / 2, -HALF)]).color(Color::WHITE).id(number);
    }
    draw.circle((MIDDLE, MIDDLE), 10).color(Color::WHITE).border(EDGE);
}

/// Where the arrow of each step of `ARROWS` points in the room: each one a quarter to the right of the one of the keyboard.
const POINTS: [(i32, i32); 4] = [(-1, -1), (1, 1), (1, -1), (-1, 1)];
/// How far from the middle those arrows are.
const CORNER: i32 = 24;
/// The shape of one of them, along the way that it points and to its side.
const SLANTED: [(i32, i32); 7] = [(9, 0), (0, 8), (0, 3), (-8, 3), (-8, -3), (0, -3), (0, -8)];

/// A step to the next tile. In a mirror the room is seen from the other side.
fn tile_step(arrow: usize) -> (i32, i32) {
    let (x, y) = ARROWS[arrow % ARROWS.len()];
    if Camera.is_mirrored() { (-x, -y) } else { (x, y) }
}

/// The same with the arrows of the keyboard.
pub fn tile_step_of(key: Key) -> Option<(i32, i32)> {
    KEYS.iter().position(|arrow| *arrow == key).map(tile_step)
}

/// The arrows that push a preset, while one of them is held.
#[derive(Default)]
pub struct TilePad {
    held: Option<(usize, Duration)>,
}

impl TilePad {
    pub fn touch(&mut self, touch: &CanvasTouch, now: Duration) -> Option<(i32, i32)> {
        match touch.gesture {
            Gesture::Pressed => {
                let arrow = touch.id? as usize;
                self.held = Some((arrow, now + HELD));
                Some(tile_step(arrow))
            }
            Gesture::Dragged if self.held.is_some_and(|(arrow, _)| touch.over == Some(arrow as u32)) => None,
            Gesture::Dragged | Gesture::Released | Gesture::Clicked => {
                self.held = None;
                None
            }
            _ => None,
        }
    }

    /// The arrow that is still held steps again.
    pub fn go_on(&mut self, now: Duration) -> Option<(i32, i32)> {
        let (arrow, next) = self.held.as_mut().filter(|(_, next)| now >= *next)?;
        *next = now + NEXT_TILE;
        Some(tile_step(*arrow))
    }
}

pub fn draw_tiles(draw: &mut Sketch, is_on: bool) {
    let (color, edge) = if is_on { (BLUE, EDGE) } else { (OFF, OFF_EDGE) };
    for (number, (x, y)) in (0..).zip(POINTS) {
        let middle = (MIDDLE + x * CORNER, MIDDLE + y * CORNER);
        let corner = (middle.0 - BUTTON / 2, middle.1 - BUTTON / 2);
        draw.rect(corner, (BUTTON as u32, BUTTON as u32)).color(color).border(edge).round(5).id(number);
        // On a diagonal each step is longer.
        let at = |(along, side): (i32, i32)| (middle.0 + (x * along - y * side) * 5 / 7, middle.1 + (y * along + x * side) * 5 / 7);
        draw.polygon(SLANTED.map(at)).color(Color::WHITE).id(number);
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;
    use crate::Presets;

    #[test]
    fn the_arrows_of_the_tiles_step_while_they_are_held() {
        let mut client = Client::with(Presets::default());
        client.when(|| Camera.is_mirrored(), false);
        let touch = |gesture, id: Option<u32>, over: Option<u32>| {
            CanvasTouch { over, ..CanvasTouch::passing(gesture, Point::from((5, 5)), id, Held::default()) }
        };
        let (mut pad, ms) = (TilePad::default(), Duration::from_millis);
        assert_eq!(pad.touch(&touch(Gesture::Pressed, Some(2), Some(2)), ms(0)), Some((0, -1)));
        assert_eq!((pad.go_on(ms(300)), pad.go_on(ms(400)), pad.go_on(ms(450)), pad.go_on(ms(550))), (None, Some((0, -1)), None, Some((0, -1))));
        assert_eq!(pad.touch(&touch(Gesture::Dragged, Some(2), None), ms(560)), None, "the pointer left it");
        assert_eq!(pad.go_on(ms(5_000)), None);
        assert_eq!([Key::Up, Key::Right, Key::Down, Key::Left].map(tile_step_of), [(0, -1), (1, 0), (0, 1), (-1, 0)].map(Some));
        assert_eq!(tile_step_of(Key::Enter), None);
        client.when(|| Camera.is_mirrored(), true);
        assert_eq!(tile_step_of(Key::Up), Some((0, 1)), "it still goes to the same side of the screen");
    }

    #[test]
    fn what_is_written_is_a_number_or_nothing() {
        let with = |steps: &str, altitude: &str| Controls { steps: steps.into(), altitude: altitude.into(), ..Controls::default() };
        let read = |controls: Controls| (controls.steps(), controls.up());
        assert_eq!(read(Controls::default()), (1, 0));
        assert_eq!(read(with(" 5", "1.25")), (5, 125));
        assert_eq!(read(with("0", "-0,5")), (1, -50));
        assert_eq!(read(with("many", "-")), (1, 0));
        assert_eq!(read(with("9999", "inf")), (100, 0));
        let mut controls = with("3", "0.5");
        controls.rise(1);
        assert_eq!(controls.altitude, "0.8");
        controls.rise(-3);
        assert_eq!(controls.altitude, "-0.1");
    }

    #[test]
    fn an_arrow_steps_at_once_and_again_while_it_is_held() {
        let touch = |gesture, id: Option<u32>, over: Option<u32>| {
            let at = Point::from((5, 5));
            CanvasTouch { over, ..CanvasTouch::passing(gesture, at, id, Held::default()) }
        };
        let (mut pad, ms) = (Pad::default(), Duration::from_millis);
        assert_eq!(pad.touch(&touch(Gesture::Pressed, Some(1), Some(1)), (10, 0), ms(0), 2), Some((74, 0)));
        assert_eq!(pad.go_on((74, 0), ms(300), 2), None);
        assert_eq!(pad.touch(&touch(Gesture::Dragged, Some(1), Some(1)), (74, 0), ms(350), 2), None, "the hand shakes");
        assert_eq!(pad.go_on((74, 0), ms(400), 2), Some((138, 0)));
        assert_eq!(pad.go_on((138, 0), ms(500), 2), None, "not too fast");
        assert_eq!(pad.touch(&touch(Gesture::Clicked, Some(1), Some(1)), (138, 0), ms(500), 2), None);
        assert_eq!(pad.go_on((138, 0), ms(5_000), 2), None);
        assert_eq!(pad.touch(&touch(Gesture::Pressed, None, None), (138, 0), ms(6_000), 2), None, "the middle only drags");
        assert_eq!(pad.go_on((138, 0), ms(9_000), 2), None);
        assert_eq!((step_of(Key::Up, 3), step_of(Key::Enter, 3)), (Some((0, -48)), None));
    }
}
