//! A long list drawn in a canvas. The lists of a view go back to the top when something else of it changes, and these stay.

use std::hash::Hash;
use std::ops::Range;
use std::time::Duration;

use plugins::prelude::*;

use crate::Presets;
use crate::letters::{width, wrap};

const BAR: i32 = 9;
const SHORTEST_LIFT: i32 = 16;
/// How many rows a step of the wheel goes, and at most half of what is seen, every step the same.
const ROWS_A_STEP: i32 = 3;
/// Where the pointer goes is not told again until then. A mouse moves more than a hundred times each second, and to draw the
/// window each time is more than the client lets a plugin do. The wheel and the bar are always told.
const REST: Duration = Duration::from_millis(300);
/// The same after it comes to another row, whose whole text is shown.
const LONG_REST: Duration = Duration::from_millis(450);
/// For so long after the wheel or the bar moved it, the list is still being gone through.
const TURNING: Duration = Duration::from_millis(700);
/// The bar is not `draggable`: the client tells each frame where the pointer is, and the list draws it there itself, so that it
/// never leaves its track and the rows follow it at once.
const LIFTED: u32 = 1;
/// The rows are `draggable` and invisible, so that a drag over them is told only once, when it ends.
const ROWS: u32 = 2;
const TRACKED: u32 = 3;
/// Where each row of a round corner begins, and how much of the pixel before is covered.
const ROUND: [(i32, u8); 2] = [(2, 40), (1, 40)];
const TIP_SIZE: u32 = 11;
const TIP_LINE: i32 = 14;
const TIP_AWAY: i32 = 18;
const TIP_WIDEST: i32 = 260;
const TRACK: Color = Color::of(0xfa_fa_fa);
const TRACK_EDGE: Color = Color::of(0xd5_d5_d5);
const LIFT: Color = Color::of(0x3f_3f_3f);

/// How a list is: its size, how high each row is and how many there are.
#[derive(Debug, Clone, Copy)]
pub struct Shape {
    pub width: i32,
    pub height: i32,
    pub row: i32,
    pub count: usize,
}

impl Shape {
    fn whole(self) -> i32 {
        self.row * self.count as i32
    }

    fn lowest(self) -> i32 {
        (self.whole() - self.height).max(0)
    }

    fn lift(self) -> i32 {
        (self.height * self.height / self.whole().max(1)).clamp(SHORTEST_LIFT, self.height)
    }

    fn step(self) -> i32 {
        (self.row * ROWS_A_STEP).min(self.height / 2).max(1)
    }

    /// How far the list goes when the bar goes so many pixels.
    fn by_bar(self, pixels: i32) -> i32 {
        let free = (self.height - self.lift()).max(1);
        (i64::from(pixels) * i64::from(self.lowest()) / i64::from(free)) as i32
    }
}

#[derive(Debug, Default)]
pub struct List {
    scroll: i32,
    /// Where it was when the button went down on the bar, while it is held.
    grabbed: Option<i32>,
    /// Where the pointer was when it came to the row under it.
    pointer: Option<Point>,
    /// When the wheel turned.
    turned: Option<Duration>,
    timer: Timer,
    is_resting: bool,
    /// The pointer went away, or the client says so because the list rests.
    is_left: bool,
}

impl List {
    pub fn go_to_top(&mut self) {
        self.scroll = 0;
    }

    pub fn go_to_end(&mut self, shape: Shape) {
        self.scroll = shape.lowest();
    }

    pub fn is_at_end(&self, shape: Shape) -> bool {
        self.scroll + shape.row >= shape.lowest()
    }

    /// All that `draw_over` depends on, for the key of a layer.
    pub fn sight(&self, shape: Shape) -> impl Hash + use<> {
        (self.scroll, self.pointer.map(|at| (at.x, at.y)), shape.count)
    }

    fn row_at(&self, shape: Shape, at: Point) -> Option<usize> {
        let is_inside = (0..shape.width - BAR).contains(&at.x) && (0..shape.height).contains(&at.y);
        let row = usize::try_from((at.y + self.scroll) / shape.row).ok()?;
        (is_inside && row < shape.count).then_some(row)
    }

    /// The row that was clicked. `now` is how long the client has been open.
    pub fn follow(&mut self, touch: &CanvasTouch, shape: Shape, now: Duration) -> Option<usize> {
        match touch.gesture {
            // The client had already sent these when it heard that the list rests.
            Gesture::Hovered if self.is_resting => return None,
            Gesture::Hovered => {
                let row = self.row_at(shape, touch.at);
                if row.is_none() || self.pointer.and_then(|at| self.row_at(shape, at)) != row {
                    self.pointer = row.map(|_| touch.at);
                }
                return None;
            }
            Gesture::Left => return None,
            Gesture::Wheel(steps) => self.scroll -= steps * shape.step(),
            Gesture::Pressed if touch.id == Some(LIFTED) => self.grabbed = Some(self.scroll.clamp(0, shape.lowest())),
            Gesture::Pressed if touch.id == Some(TRACKED) => {
                let jumped = shape.by_bar(touch.at.y - shape.lift() / 2).clamp(0, shape.lowest());
                (self.scroll, self.grabbed) = (jumped, Some(jumped));
            }
            Gesture::Dragged | Gesture::Released | Gesture::Clicked if self.grabbed.is_some() => {
                let grabbed = self.grabbed.unwrap_or_default();
                self.scroll = grabbed + shape.by_bar(touch.at.y - touch.from.y);
                if touch.gesture != Gesture::Dragged {
                    self.grabbed = None;
                }
            }
            Gesture::Clicked if touch.at.x < shape.width - BAR => return self.row_at(shape, touch.at),
            _ => return None,
        }
        self.turned = Some(now);
        self.pointer = None;
        self.scroll = self.scroll.clamp(0, shape.lowest());
        None
    }

    /// Whether it wants to know where the pointer goes.
    pub fn listens(&self) -> bool {
        !self.is_resting
    }

    /// Whether the player is moving it.
    pub fn is_turning(&self, now: Duration) -> bool {
        self.turned.is_some_and(|turned| now < turned + TURNING)
    }

    /// Rests after what the pointer did. `own` finds this list.
    pub fn rest(&mut self, touch: &CanvasTouch, own: fn(&mut Presets) -> &mut Self) {
        let rest = match touch.gesture {
            Gesture::Hovered => LONG_REST,
            Gesture::Wheel(_) => REST,
            Gesture::Left => {
                self.is_left = true;
                if self.timer.is_stopped() {
                    self.wait(REST, own);
                }
                return;
            }
            _ => return,
        };
        (self.is_resting, self.is_left) = (true, false);
        self.wait(rest, own);
    }

    fn wait(&mut self, rest: Duration, own: fn(&mut Presets) -> &mut Self) {
        self.timer.after(rest, move |plugin: &mut Presets| {
            let list = own(plugin);
            if std::mem::take(&mut list.is_resting) {
                // When the pointer is still there, it says so before the next time.
                if list.is_left {
                    list.wait(REST, own);
                }
            } else if std::mem::take(&mut list.is_left) {
                list.pointer = None;
            }
        });
    }

    /// The rows that are seen, each one with its top.
    pub fn rows(&self, shape: Shape) -> impl Iterator<Item = (usize, i32)> + use<> {
        let scroll = self.scroll.clamp(0, shape.lowest());
        let first = (scroll / shape.row) as usize;
        let last = ((scroll + shape.height) / shape.row) as usize + 1;
        let seen: Range<usize> = first..last.min(shape.count);
        seen.map(move |row| (row, row as i32 * shape.row - scroll))
    }

    /// The bar, and the whole text of the row under the pointer.
    pub fn draw_over(&self, draw: &mut Sketch, shape: Shape, tip: impl FnOnce(usize) -> Option<String>) {
        draw.rect((0, 0), ((shape.width - BAR) as u32, shape.height as u32)).opacity(0).id(ROWS).draggable();
        if shape.lowest() > 0 {
            let x = shape.width - BAR;
            draw.rect((x, 0), (BAR as u32, shape.height as u32)).opacity(0).id(TRACKED);
            soft_box(draw, (x, 0), (BAR, shape.height), (TRACK, Some(TRACK_EDGE)));
            let top = self.scroll.clamp(0, shape.lowest()) * (shape.height - shape.lift()) / shape.lowest();
            for (inset, y, height) in [(1, top + 1, 1), (0, top + 2, shape.lift() - 4), (1, top + shape.lift() - 2, 1)] {
                let size = ((BAR - 2 - 2 * inset) as u32, height as u32);
                draw.rect((x + 1 + inset, y), size).color(LIFT).id(LIFTED);
            }
        }
        let Some(at) = self.pointer else { return };
        if let Some(text) = self.row_at(shape, at).and_then(tip) {
            draw_tip(draw, &text, at, (shape.width, shape.height));
        }
    }
}

/// A box with round corners. The client paints its own ones row by row, and for a tall one that is too much work in each frame.
pub fn soft_box(draw: &mut Sketch, (x, y): (i32, i32), (width, height): (i32, i32), (color, edge): (Color, Option<Color>)) {
    let mut fill = |inset: i32, color: Color, corner: &[(i32, u8)]| {
        let (x, y, width, height) = (x + inset, y + inset, width - 2 * inset, height - 2 * inset);
        let round = corner.len() as i32;
        draw.rect((x, y + round), (width.max(0) as u32, (height - 2 * round).max(0) as u32)).color(color);
        for (row, (away, soft)) in (0..).zip(corner) {
            for y in [y + row, y + height - 1 - row] {
                draw.rect((x + away, y), ((width - 2 * away).max(0) as u32, 1)).color(color);
                for x in [x + away - 1, x + width - away] {
                    draw.rect((x, y), (1, 1)).color(color).opacity(*soft);
                }
            }
        }
    };
    fill(0, edge.unwrap_or(color), &ROUND);
    if edge.is_some() {
        fill(1, color, &ROUND[1..]);
    }
}

fn draw_tip(draw: &mut Sketch, text: &str, at: Point, (wide, high): (i32, i32)) {
    let lines = wrap(text, TIP_WIDEST.min(wide - 12), TIP_SIZE);
    let longest = lines.iter().map(|line| width(line, TIP_SIZE, false)).max().unwrap_or_default();
    let size = (longest + 14, lines.len() as i32 * TIP_LINE + 6);
    let below = at.y + TIP_AWAY;
    let y = if below + size.1 > high { (at.y - size.1 - 4).max(0) } else { below };
    let x = (at.x + 6).min(wide - size.0).max(0);
    soft_box(draw, (x, y), size, (Color::WHITE, Some(Color::BLACK)));
    for (index, line) in (0..).zip(&lines) {
        draw.text(line, (x + 5, y + 3 + index * TIP_LINE)).size(TIP_SIZE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPE: Shape = Shape { width: 100, height: 60, row: 20, count: 10 };

    fn touch(gesture: Gesture, x: i32, y: i32) -> CanvasTouch {
        let at = Point { x, y };
        CanvasTouch { gesture, at, from: at, id: None, over: None, path: vec![at], held: Held::default(), is_dragging: false, since: at }
    }

    fn at(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn the_wheel_and_the_bar_move_it_and_a_click_finds_its_row() {
        let mut list = List::default();
        assert_eq!(list.follow(&touch(Gesture::Clicked, 5, 25), SHAPE, at(1)), Some(1));
        list.follow(&touch(Gesture::Wheel(-1), 5, 25), SHAPE, at(1));
        assert_eq!((list.scroll, list.rows(SHAPE).next()), (30, Some((1, -10))));
        list.follow(&touch(Gesture::Wheel(-1), 5, 25), SHAPE, at(1));
        assert_eq!(list.scroll, 60, "every step of the wheel goes as far");
        list.follow(&touch(Gesture::Wheel(-90), 5, 25), SHAPE, at(9));
        assert!(list.is_at_end(SHAPE) && list.rows(SHAPE).last() == Some((9, 40)));
        let bar = |gesture, y| CanvasTouch { id: Some(LIFTED), from: Point { x: 95, y: 50 }, ..touch(gesture, 95, y) };
        list.follow(&bar(Gesture::Pressed, 50), SHAPE, at(20));
        list.follow(&bar(Gesture::Dragged, 29), SHAPE, at(20));
        assert_eq!(list.scroll, 70, "the rows follow the bar while it is dragged");
        list.follow(&bar(Gesture::Dragged, -80), SHAPE, at(20));
        assert_eq!(list.scroll, 0, "the bar stays in its track");
        assert_eq!(list.follow(&bar(Gesture::Released, -80), SHAPE, at(20)), None);
        list.follow(&touch(Gesture::Dragged, 95, 30), SHAPE, at(20));
        assert_eq!(list.scroll, 0, "once it is let go, it is not dragged any more");
        let track = |gesture| CanvasTouch { id: Some(TRACKED), ..touch(gesture, 95, 55) };
        list.follow(&track(Gesture::Pressed), SHAPE, at(20));
        assert_eq!(list.follow(&track(Gesture::Clicked), SHAPE, at(20)), None, "the bar is not a row");
        assert!(list.is_at_end(SHAPE));
    }

    #[test]
    fn a_short_list_does_not_move() {
        let (mut list, short) = (List::default(), Shape { count: 2, ..SHAPE });
        list.follow(&touch(Gesture::Wheel(-3), 5, 5), short, at(1));
        assert_eq!((list.scroll, list.rows(short).count()), (0, 2));
        assert_eq!(list.follow(&touch(Gesture::Clicked, 5, 45), short, at(1)), None);
    }
}
