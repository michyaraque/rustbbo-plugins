//! What a box shows while its preset is being read.

use std::time::Duration;

use plugins::prelude::*;

use crate::letters::width;

const LOADING: &str = "Loading...";
/// The window is drawn about three times each second, and the dots go on with it. To draw it more often only for them would take
/// the time that the reading needs.
const TURN: Duration = Duration::from_millis(300);
/// Where the dots are, one after another, from the middle.
const DOTS: [(i32, i32); 8] = [(0, -14), (10, -10), (14, 0), (10, 10), (0, 14), (-10, 10), (-14, 0), (-10, -10)];
const LARGE: i32 = 5;
/// How much of each dot is seen, from the first one to the last of its tail.
const TAIL: [u8; 8] = [100, 75, 55, 40, 28, 20, 15, 12];
const DOT: Color = Color::of(0x39_7a_91);
const QUIET: Color = Color::of(0x5a_5a_5a);

/// The dots that go round, in the middle of a box that begins in this corner.
pub fn draw_waiting(draw: &mut Sketch, corner: (i32, i32), size: (i32, i32)) {
    draw_waiting_in(draw, corner, size, QUIET);
}

/// The same, with its words in this colour, for a dark box.
pub fn draw_waiting_in(draw: &mut Sketch, corner: (i32, i32), size: (i32, i32), words: Color) {
    let step = (Clock.open_for().as_millis() / TURN.as_millis()) as usize % DOTS.len();
    draw.layer((step, corner, size, words.number()), |draw| {
        let (x, y) = (corner.0 + size.0 / 2, corner.1 + size.1 / 2 - 10);
        for (index, (right, down)) in DOTS.into_iter().enumerate() {
            let behind = (step + DOTS.len() - index) % DOTS.len();
            let (x, y) = (x + right - LARGE / 2, y + down - LARGE / 2);
            for (at, size) in [((x + 1, y), (LARGE - 2, LARGE)), ((x, y + 1), (1, LARGE - 2)), ((x + LARGE - 1, y + 1), (1, LARGE - 2))] {
                draw.rect(at, (size.0 as u32, size.1 as u32)).color(DOT).opacity(TAIL[behind]);
            }
        }
        let text = Hotel.translate(LOADING);
        draw.text(&text, (x - width(&text, 11, false) / 2, y + 26)).size(11).color(words);
    });
}
