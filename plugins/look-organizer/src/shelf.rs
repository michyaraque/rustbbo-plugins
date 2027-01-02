use plugins::prelude::*;

use crate::bar;
use crate::catalog::{Group, Kind};
use crate::inks::Inks;
use crate::mouse::{Feel, Hand};
use crate::order::Hat;
use crate::standing;

pub const COLUMNS: usize = 6;
pub const SIDE: i32 = 50;
const PITCH: i32 = 54;
const AIR: i32 = 4;
const WIDTH: i32 = 350;
pub const HEIGHT: i32 = 200;
pub const LIFT: i32 = 27;
pub const TITLE: i32 = 21;
const SHORTEST_THUMB: i32 = 30;
const MISSING: u8 = 50;
const NOTHING: u32 = 0;
const STAR: u32 = 1_000_000;
const STAR_SIZE: (u32, u32) = (11, 11);
const SCROLL: u32 = 2_000_000;
const UP: u32 = SCROLL + 1;
const DOWN: u32 = SCROLL + 2;

#[derive(Debug, PartialEq, Eq)]
pub enum Wish {
    Wear(u32),
    TakeOff,
    Favourite(u32),
    Scroll(i32),
}

#[derive(Debug, Hash)]
enum Thing<'a> {
    Title(Group),
    TakeOff,
    Hat(&'a Hat),
}

#[derive(Debug, Hash)]
struct Placed<'a> {
    x: i32,
    y: i32,
    wide: i32,
    tall: i32,
    end: i32,
    thing: Thing<'a>,
}

impl Thing<'_> {
    fn room(&self) -> (usize, i32) {
        let (wide, tall) = if let Thing::Hat(hat) = self { hat.size } else { (0, 0) };
        (if wide > PITCH { 2 } else { 1 }, (tall + AIR).max(SIDE))
    }
}

#[derive(Debug)]
pub struct Shelf<'a> {
    things: Vec<Placed<'a>>,
    height: i32,
    starts: Vec<i32>,
    seen: i32,
}

impl<'a> Shelf<'a> {
    pub fn new(groups: &'a [(Group, Vec<Hat>)], has_titles: bool, can_take_off: bool) -> Self {
        let mut shelf = Self { things: Vec::new(), height: 0, starts: Vec::new(), seen: HEIGHT };
        let nothing = || can_take_off.then_some(Thing::TakeOff).into_iter();
        if has_titles && !groups.is_empty() {
            for (at, (group, hats)) in groups.iter().enumerate() {
                let (title, y) = (shelf.things.len(), shelf.height);
                shelf.things.push(Placed { x: 0, y, wide: WIDTH, tall: TITLE, end: 0, thing: Thing::Title(*group) });
                shelf.starts.push(y);
                shelf.height += TITLE;
                shelf.fill(nothing().filter(|_| at == 0).chain(hats.iter().map(Thing::Hat)));
                shelf.things[title].end = shelf.things.get(title + 1).map_or(y + TITLE, |first| first.end);
            }
        } else {
            shelf.fill(nothing().chain(groups.iter().flat_map(|(_, hats)| hats).map(Thing::Hat)));
        }
        shelf
    }

    pub fn plain(starts: Vec<i32>, height: i32, seen: i32) -> Self {
        Self { things: Vec::new(), height, starts, seen }
    }

    pub fn sees(&self, y: i32, end: i32) -> bool {
        y == 0 || y > 0 && end <= self.seen
    }

    pub fn row_at(&self, scroll: i32) -> i32 {
        let at = self.starts.partition_point(|start| *start <= scroll.clamp(0, self.farthest()));
        at.checked_sub(1).map_or(0, |at| self.starts[at])
    }

    fn row_after(&self, scroll: i32, rows: i32) -> i32 {
        let at = self.starts.partition_point(|start| *start < scroll) as i32 + rows;
        self.starts.get(at.max(0) as usize).copied().unwrap_or(i32::MAX).min(self.farthest())
    }

    fn fill(&mut self, things: impl Iterator<Item = Thing<'a>>) {
        let (mut row, mut column) = (self.things.len(), 0);
        for thing in things {
            let (columns, tall) = thing.room();
            if column + columns > COLUMNS {
                self.end_row(row);
                (row, column) = (self.things.len(), 0);
            }
            let (x, wide) = (column as i32 * PITCH, columns as i32 * PITCH - (PITCH - SIDE));
            self.things.push(Placed { x, y: self.height, wide, tall, end: 0, thing });
            column += columns;
        }
        self.end_row(row);
    }

    fn end_row(&mut self, row: usize) {
        let tallest = self.things[row..].iter().map(|placed| placed.tall).max().unwrap_or_default();
        if row == self.things.len() {
            return;
        }
        self.starts.push(self.height);
        self.height += tallest;
        self.things[row..].iter_mut().for_each(|placed| (placed.tall, placed.end) = (tallest, self.height));
    }

    pub fn seen(self, seen: i32) -> Self {
        Self { seen, ..self }
    }

    fn track(&self) -> i32 {
        self.seen - 2 * bar::BUTTON
    }

    pub fn farthest(&self) -> i32 {
        let is_last = |start: &&i32| self.height - **start <= self.seen;
        self.starts.iter().find(is_last).or(self.starts.last()).copied().unwrap_or_default()
    }

    fn thumb(&self, scroll: i32) -> (i32, i32) {
        let size = (self.track() * self.seen / self.height.max(self.seen)).max(SHORTEST_THUMB);
        (scroll * (self.track() - size) / self.farthest().max(1), size)
    }

    pub fn draw(&self, draw: &mut Sketch, scroll: i32, part: LookPart, worn: Option<&Garment>, inks: &Inks, hand: Hand) {
        let worn_key = worn.map(|worn| (worn.number, worn.colors.as_slice()));
        let seen: Vec<_> = self.things.iter().filter(|placed| self.sees(placed.y - scroll, placed.end - scroll)).collect();
        draw.layer((&seen, part, worn_key, inks, self.height, self.seen, scroll), |draw| self.draw_seen(draw, &seen, scroll, part, worn, inks));
        let is_under = |hat: &Hat| hand.on(hat.number) != Feel::Still || hand.on(STAR + hat.number) != Feel::Still;
        let under = seen.iter().find_map(|placed| match placed.thing {
            Thing::Hat(hat) if !hat.is_favourite && is_under(hat) => Some((placed.x, placed.y - scroll, STAR + hat.number)),
            _ => None,
        });
        draw.layer(under, |draw| {
            if let Some((x, y, id)) = under {
                draw.image(image!("star-off.png"), (x, y)).id(id);
            }
        });
    }

    fn draw_seen(&self, draw: &mut Sketch, seen: &[&Placed], scroll: i32, part: LookPart, worn: Option<&Garment>, inks: &Inks) {
        for placed in seen {
            let (x, y, tall) = (placed.x, placed.y - scroll, placed.tall);
            match &placed.thing {
                Thing::Title(group) => draw_title(draw, *group, y),
                Thing::TakeOff => {
                    let y = y + (tall - SIDE) / 2;
                    if worn.is_none() {
                        draw.client_image("avatar_editor_parts_hilite", (x + 2, y));
                    }
                    draw.rect((x, y), (SIDE as u32, SIDE as u32)).opacity(0).id(NOTHING);
                    draw.client_image("avatar_editor_generic_remove_selection", (x + 13, y + 12));
                }
                Thing::Hat(hat) => draw_garment(draw, hat, (x, y), (placed.wide, tall), part, worn, inks),
            }
        }
        self.draw_bar(draw, scroll);
    }

    pub fn draw_bar(&self, draw: &mut Sketch, scroll: i32) {
        if self.farthest() > 0 {
            bar::draw(draw, WIDTH - bar::WIDTH, self.seen, self.thumb(scroll), bar::Ids { thumb: SCROLL, up: UP, down: DOWN });
        }
    }

    pub fn wish(&self, touch: &CanvasTouch, scroll: i32, held: &mut i32) -> Option<Wish> {
        let to = |rows: i32| Some(Wish::Scroll(self.row_after(scroll, rows)));
        match (touch.gesture, touch.id) {
            (Gesture::Wheel(steps), _) => to(-steps),
            (Gesture::Pressed | Gesture::Dragged, Some(SCROLL)) => {
                let (top, size) = self.thumb(scroll);
                if touch.gesture == Gesture::Pressed {
                    let from_top = touch.at.y - bar::BUTTON - top;
                    *held = if (0..size).contains(&from_top) { from_top } else { size / 2 };
                }
                Some(Wish::Scroll(self.row_at((touch.at.y - bar::BUTTON - *held) * self.farthest() / (self.track() - size).max(1))))
            }
            (Gesture::Clicked, Some(SCROLL)) => None,
            (Gesture::Clicked, Some(UP)) => to(-1),
            (Gesture::Clicked, Some(DOWN)) => to(1),
            (Gesture::Clicked, Some(NOTHING)) => Some(Wish::TakeOff),
            (Gesture::Clicked, Some(id)) if id >= STAR => Some(Wish::Favourite(id - STAR)),
            (Gesture::Clicked, Some(id)) => Some(Wish::Wear(id)),
            _ => None,
        }
    }
}

fn draw_title(draw: &mut Sketch, group: Group, y: i32) {
    draw.circle((6, y + 9), 4).color(group.color()).border(Color::of(0x555555));
    draw.text(Hotel.translate(group.title()), (14, y + 2)).bold();
    draw.line((0, y + TITLE - 2), (328, y + TITLE - 2)).color(Color::of(0xD3CFC3));
}

fn draw_garment(draw: &mut Sketch, hat: &Hat, (x, y): (i32, i32), (wide, tall): (i32, i32), part: LookPart, worn: Option<&Garment>, inks: &Inks) {
    let is_worn = worn.is_some_and(|worn| worn.number == hat.number);
    if is_worn {
        draw.client_image("avatar_editor_parts_hilite", (x + 2 + (wide - SIDE) / 2, y + (tall - SIDE) / 2));
    }
    draw.rect((x, y), (wide as u32, tall as u32)).opacity(0).id(hat.number);
    let (alone, middle) = (alone(hat, part, worn, inks), (x + 3 + wide / 2, y + tall / 2));
    let foot = y + tall - SIDE;
    let opacity = if hat.is_mine { 100 } else { MISSING };
    if part == LookPart::Body {
        draw.head(&alone, middle).facing(Direction::East).opacity(opacity);
    } else {
        draw.avatar(&alone, middle).facing(standing::side_of(&alone)).opacity(opacity);
    }
    match hat.kind {
        Kind::Nft => _ = draw.image(image!("nft.png"), (x, foot + 35)),
        Kind::Rare => _ = draw.image(image!("rare.png"), (x, foot + 34)),
        Kind::Limited => _ = draw.image(image!("ltd.png"), (x, foot + 34)),
        Kind::Redeemed => _ = draw.client_image("icons_wearable", (x, foot + 34)),
        Kind::Club => _ = draw.client_image("icons_hc_icon_small", (x + wide - 6, foot + 40)),
        Kind::Normal => {}
    }
    if hat.is_favourite {
        draw.image(image!("star.png"), (x, y));
    }
    draw.rect((x, y), STAR_SIZE).opacity(0).id(STAR + hat.number);
}

fn alone(hat: &Hat, part: LookPart, worn: Option<&Garment>, inks: &Inks) -> Look {
    let mut look = Look::new("", Gender::Male);
    look.put_on(painted(part, hat.number, hat.areas, worn, inks));
    look
}

pub fn painted(part: LookPart, number: u32, areas: u32, worn: Option<&Garment>, inks: &Inks) -> Garment {
    let of_worn = |area: usize| worn.and_then(|worn| worn.colors.get(area)).copied().unwrap_or_else(|| inks.get(area));
    Garment { part, number, colors: (0..areas as usize).map(of_worn).collect() }
}
