use plugins::prelude::*;

pub const WIDTH: i32 = 17;
pub const BUTTON: i32 = 16;
const WHITE: u32 = 0xFFFFFF;
const FACE: u32 = 0xD9D9D9;
const NOTCH: u32 = 0xA0A0A0;
const TRACK: u32 = 0xBEBBB4;
const TRACK_EDGE: u32 = 0x85837E;

#[derive(Debug, Clone, Copy)]
pub struct Ids {
    pub thumb: u32,
    pub up: u32,
    pub down: u32,
}

fn block(draw: &mut Sketch, (x, y): (i32, i32), (width, height): (i32, i32), color: u32, id: u32) {
    if width > 0 && height > 0 {
        draw.rect((x, y), (width as u32, height as u32)).color(Color::of(color)).id(id);
    }
}

fn piece(draw: &mut Sketch, (x, y): (i32, i32), height: i32, id: u32) {
    block(draw, (x + 1, y), (WIDTH - 2, height), WHITE, id);
    block(draw, (x + 3, y + 2), (WIDTH - 6, height - 4), FACE, id);
}

pub fn draw(draw: &mut Sketch, x: i32, height: i32, (top, size): (i32, i32), ids: Ids) {
    draw.rect((x, 0), (WIDTH as u32, height as u32)).color(Color::BLACK).round(3).id(ids.thumb);
    let track = height - 2 * BUTTON;
    block(draw, (x + 1, BUTTON), (WIDTH - 2, track), TRACK_EDGE, ids.thumb);
    block(draw, (x + 2, BUTTON), (WIDTH - 4, track), TRACK, ids.thumb);
    piece(draw, (x, 1), BUTTON - 2, ids.up);
    piece(draw, (x, height - BUTTON + 1), BUTTON - 2, ids.down);
    for line in 0..5 {
        let half = line + 1;
        block(draw, (x + 9 - half, 5 + line), (2 * half - 1, 1), 0, ids.up);
        block(draw, (x + 9 - half, height - 6 - line), (2 * half - 1, 1), 0, ids.down);
    }
    for (y, id) in [(1, ids.up), (height - 2, ids.down)] {
        block(draw, (x + 1, y), (1, 1), 0, id);
        block(draw, (x + WIDTH - 2, y), (1, 1), 0, id);
    }
    let thumb = BUTTON + top;
    block(draw, (x, thumb), (WIDTH, size), 0, ids.thumb);
    piece(draw, (x, thumb + 1), size - 2, ids.thumb);
    for notch in 0..(size - 9) / 4 {
        block(draw, (x + 5, thumb + 5 + notch * 4), (7, 2), NOTCH, ids.thumb);
    }
}
