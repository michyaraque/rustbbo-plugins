use plugins::prelude::*;

use crate::board::BUY;
use crate::mouse::{Feel, Hand};
use crate::shelf::{SIDE, Shelf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Extra {
    Looks,
    Effects,
    Collectibles,
}

pub const EXTRAS: [Extra; 3] = [Extra::Looks, Extra::Effects, Extra::Collectibles];
pub const LOOKS: usize = 7;
pub const BOX: (u32, u32) = (35, 60);
// The client draws 1,500 things in a window, and leaves out the last ones: here the button to save.
pub const MOST_LINES: usize = 80;
const GAP: i32 = 6;
const EFFECTS: Grid = Grid { columns: 6, across: 54, down: SIDE, tall: SIDE, corner: (0, 0) };
const LINE: u32 = 40;
const BAR: u32 = 120;
const GREEN: u32 = 0x20BF20;
const FIRST: u32 = 1;

struct Grid {
    columns: usize,
    across: i32,
    down: i32,
    tall: i32,
    corner: (i32, i32),
}

impl Grid {
    fn corner(&self, at: usize) -> (i32, i32) {
        (self.corner.0 + (at % self.columns) as i32 * self.across, self.corner.1 + (at / self.columns) as i32 * self.down)
    }

    fn shelf(&self, things: usize, seen: i32) -> Shelf<'static> {
        let rows = things.div_ceil(self.columns) as i32;
        let height = if rows > 0 { self.corner.1 + (rows - 1) * self.down + self.tall } else { 0 };
        Shelf::plain((0..rows).map(|row| row * self.down).collect(), height, seen)
    }
}

impl Extra {
    pub fn title(self) -> (&'static str, &'static str) {
        match self {
            Self::Looks => ("avatareditor.hotlooks.title", "avatareditor.hotlooks.choose"),
            Self::Effects => ("inventory.effects", ""),
            Self::Collectibles => ("avatareditor.nfts.title", "avatareditor.nfts.choose"),
        }
    }

    pub fn nothing(self) -> &'static str {
        match self {
            Self::Looks => "There are no looks now",
            Self::Effects => "You have no effects",
            Self::Collectibles => "You have no NFT looks",
        }
    }
}

pub fn index(id: u32) -> usize {
    id.saturating_sub(FIRST) as usize
}

#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Icon {
    pub number: u32,
    pub amount: u32,
    pub left: Option<u32>,
}

#[saved]
#[derive(Copy, Eq)]
pub struct Span {
    pub seconds: u32,
    pub is_permanent: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Life {
    Unknown,
    Closed,
    Permanent,
    Open(u32, Option<u32>),
}

impl Life {
    pub fn of(own: &OwnEffect, span: Option<&Span>) -> Self {
        match (own.seconds_left, span) {
            (_, Some(Span { is_permanent: true, .. })) => Self::Permanent,
            (Some(left), span) => Self::Open(left, span.map(|span| span.seconds).filter(|seconds| *seconds > 0)),
            (None, Some(_)) => Self::Closed,
            (None, None) => Self::Unknown,
        }
    }

    fn part_of(self, length: u32) -> Option<u32> {
        match self {
            Self::Permanent => Some(length),
            Self::Open(left, Some(whole)) => Some((u64::from(length) * u64::from(left.min(whole)) / u64::from(whole)) as u32),
            _ => None,
        }
    }

    pub fn line(self) -> Option<u32> {
        self.part_of(LINE)
    }
}

pub fn draw_life(draw: &mut Sketch, (x, y): (i32, i32), name: &str, life: Life) {
    draw.text(name, (x + 64, y + 8)).bold().centred();
    let words = match life {
        Life::Permanent => Hotel.text("avatareditor.effects.active.permanent").unwrap_or_default(),
        Life::Open(left, _) => time(left),
        Life::Closed => Hotel.translate("Save to turn it on"),
        Life::Unknown => Hotel.translate("Enter the hotel again|to see its time"),
    };
    if matches!(life, Life::Permanent | Life::Open(..)) {
        draw.rect((x + 4, y + 22), (BAR, 18)).color(Color::BLACK);
        draw.rect((x + 4, y + 22), (life.part_of(BAR).unwrap_or(BAR), 18)).color(Color::of(GREEN));
        draw.text(words, (x + 64, y + 31)).bold().centred().color(Color::WHITE);
    } else {
        for (at, line) in (0..).zip(words.split('|')) {
            draw.text(line, (x + 64, y + 24 + at * 14)).centred().color(Color::of(0x666666));
        }
    }
}

pub fn draw_title(draw: &mut Sketch, extra: Extra, nothing: Option<&str>, hand: Hand) {
    let (title, words) = extra.title();
    let left = if extra == Extra::Effects { 60 } else { 20 };
    if extra == Extra::Effects {
        draw.client_image("avatar_editor_tabs_effects_fx", (22, 8));
        let (upper, lower) = match hand.on(BUY) {
            Feel::Still => (0x00A200, 0x009100),
            Feel::Under => (0x00B800, 0x00A200),
            Feel::Down => (0x008200, 0x007400),
        };
        draw.rect((232, 6), (115, 28)).color(Color::of(lower)).border(Color::BLACK).round(4).id(BUY);
        draw.rect((235, 9), (109, 10)).color(Color::of(upper)).id(BUY);
        draw.text(Hotel.translate("Get more"), (289, 19)).bold().centred().color(Color::WHITE).id(BUY);
    }
    draw.text(Hotel.text(title).unwrap_or_default(), (left, 8)).bold().size(19);
    draw.text(Hotel.text(words).unwrap_or_default(), (20, if nothing.is_some() { 32 } else { 38 }));
    if let Some(nothing) = nothing {
        draw.text(Hotel.translate(nothing), (20, 49)).color(Color::of(0x666666));
    }
}

fn ground(feel: Feel) -> Color {
    Color::of(match feel {
        Feel::Still => 0xADADAD,
        Feel::Under => 0xE1E1E1,
        Feel::Down => 0x8A8A8A,
    })
}

pub fn fit(looks: usize, height: i32) -> bool {
    looks.div_ceil(LOOKS) as i32 * (BOX.1 as i32 + GAP) - GAP <= height
}

pub fn whole_lines(height: i32) -> i32 {
    let line = BOX.1 as i32 + GAP;
    (height + GAP) / line * line - GAP
}

pub fn style_of(is_worn: bool) -> Style {
    let paint = |upper, lower, edge| move |style: Style| style.fade([Color::of(upper), Color::of(lower)]).border(Color::of(edge), 1).round(3);
    let pressed = paint(0xE1E1E1, 0xA3A3A3, 0x8A8A8A);
    if is_worn {
        return pressed(Style::new());
    }
    paint(0xF3F3F3, 0xD9D9D9, 0xB0B0B0)(Style::new()).hovered(paint(0xFFFFFF, 0xEEEEEE, 0xFFFFFF)).pressed(pressed)
}

pub fn shelf_of_effects(effects: usize, seen: i32) -> Shelf<'static> {
    EFFECTS.shelf(effects + 1, seen)
}

pub fn draw_effects(draw: &mut Sketch, shelf: &Shelf, scroll: i32, effects: &[Icon], chosen: Option<u32>, hand: Hand) {
    for at in 0..=effects.len() {
        let (x, y) = EFFECTS.corner(at);
        let (y, id) = (y - scroll, at as u32);
        if !shelf.sees(y, y + EFFECTS.tall) {
            continue;
        }
        let effect = at.checked_sub(1).and_then(|at| effects.get(at));
        if chosen == effect.map(|icon| icon.number) {
            draw.client_image("avatar_editor_parts_hilite", (x + 2, y));
        } else if hand.on(id) != Feel::Still {
            draw.rect((x + 3, y + 1), (SIDE as u32 - 2, SIDE as u32 - 2)).color(ground(hand.on(id))).round(4);
        }
        match effect {
            None => _ = draw.client_image("avatar_editor_generic_remove_selection", (x + 13, y + 12)),
            Some(Icon { number, amount, left }) => {
                draw.client_image(format!("fx_icon_{number}_png"), (x + 7, y + 5));
                if let Some(left) = left {
                    draw.rect((x + 6, y + 43), (LINE + 2, 5)).color(Color::of(0xDDDDDD));
                    draw.rect((x + 7, y + 44), (LINE, 3)).color(Color::BLACK);
                    draw.rect((x + 7, y + 44), (*left, 3)).color(Color::of(GREEN));
                }
                if *amount > 1 {
                    let wide = if *amount > 99 { 24 } else { 18 };
                    draw.rect((x + 48 - wide, y + 2), (wide as u32, 14)).color(Color::of(0x666666)).border(Color::of(0xDDDDDD));
                    draw.text(amount, (x + 48 - wide / 2, y + 9)).size(9).centred().color(Color::WHITE);
                }
            }
        }
        draw.rect((x, y), (SIDE as u32, SIDE as u32)).opacity(0).id(id);
    }
    shelf.draw_bar(draw, scroll);
}

pub fn time(seconds: u32) -> String {
    match (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60) {
        (0, 0, minutes) => format!("{minutes} min"),
        (0, hours, minutes) => format!("{hours} h {minutes} min"),
        (days, hours, _) => format!("{days} d {hours} h"),
    }
}
