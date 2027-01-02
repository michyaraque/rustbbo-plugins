use plugins::prelude::*;

use crate::bar;

const CHIP: (i32, i32) = (15, 23);
const IN_A_LINE: i32 = 20;
const IN_A_LINE_OF_TWO: i32 = 11;
const BAR: i32 = 333;
const TRACK: i32 = HEIGHT - 2 * bar::BUTTON;
const HEIGHT: i32 = LINES * CHIP.1 - 2;
const LINES: i32 = 4;
const AREA: u32 = 10_000;
pub const SCROLL: u32 = 1_000_000;
pub const UP: u32 = SCROLL + 1;
pub const DOWN: u32 = SCROLL + 2;
const GAP: i32 = 3;

pub struct Palette<'a> {
    pub colors: &'a [GarmentColor],
    pub chosen: &'a [u32],
    pub line: i32,
}

impl Palette<'_> {
    fn columns(&self) -> i32 {
        match self.chosen.len().max(1) as i32 {
            1 => IN_A_LINE,
            areas => (IN_A_LINE_OF_TWO * 2 / areas).max(1),
        }
    }

    pub fn last_line(&self) -> i32 {
        ((self.colors.len() as i32 + self.columns() - 1) / self.columns() - LINES).max(0)
    }

    pub fn line_at(&self, y: i32) -> i32 {
        let size = self.thumb();
        let (free, y) = ((TRACK - size).max(1), y - bar::BUTTON);
        (((y - size / 2) * self.last_line() + free / 2) / free).clamp(0, self.last_line())
    }

    fn thumb(&self) -> i32 {
        (TRACK * LINES / (self.last_line() + LINES)).max(16)
    }

    fn draw_bar(&self, draw: &mut Sketch) {
        if self.chosen.is_empty() || self.last_line() == 0 {
            return;
        }
        let size = self.thumb();
        let top = (TRACK - size) * self.line / self.last_line();
        bar::draw(draw, BAR, HEIGHT, (top, size), bar::Ids { thumb: SCROLL, up: UP, down: DOWN });
    }

    pub fn draw(&self, draw: &mut Sketch) {
        let colors: Vec<_> = self.colors.iter().map(|color| (color.number, color.color.number(), color.needs_club)).collect();
        draw.layer((colors, self.chosen, self.line), |draw| self.draw_all(draw));
    }

    fn draw_all(&self, draw: &mut Sketch) {
        self.draw_bar(draw);
        let columns = self.columns();
        for (area, chosen) in (0..).zip(self.chosen) {
            let left = area * (columns * CHIP.0 + GAP);
            for (at, color) in (0..).zip(self.colors) {
                let line = at / columns - self.line;
                if !(0..LINES).contains(&line) {
                    continue;
                }
                let (x, y, id) = (left + at % columns * CHIP.0, line * CHIP.1, area as u32 * AREA + at as u32);
                draw.rect((x, y), (CHIP.0 as u32, CHIP.1 as u32)).opacity(0).id(id);
                draw.client_image("avatar_editor_editor_clr_13x21_2", (x + 1, y)).color(color.color);
                let edge = if color.number == *chosen { "avatar_editor_editor_clr_13x21_3" } else { "avatar_editor_editor_clr_13x21_1" };
                draw.client_image(edge, (x + 1, y));
                if color.needs_club {
                    draw.client_image("icons_hc_icon_small", (x + 3, y + 10));
                }
            }
        }
    }

    pub fn painted(&self, id: u32) -> Option<Vec<u32>> {
        let color = self.colors.get((id % AREA) as usize)?;
        let mut colors = self.chosen.to_vec();
        *colors.get_mut((id / AREA) as usize)? = color.number;
        Some(colors)
    }
}

pub fn step(id: u32) -> Option<i32> {
    match id {
        UP => Some(-1),
        DOWN => Some(1),
        _ => None,
    }
}
