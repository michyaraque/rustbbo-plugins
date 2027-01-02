use plugins::prelude::*;

use crate::mouse::{Feel, Hand};
use crate::order::{Age, Filter, First};
use crate::parts::PAGES;
use crate::shelf::SIDE;
use crate::{Group, Hotel, Lack};

const BLUE: u32 = 0x377998;
const GREY: u32 = 0x777777;
const EDGE: i32 = 494;
pub const HEIGHT: i32 = 375;
const PART_WIDTH: i32 = 52;
const GENDER: i32 = 94;
const GENDERS: [(Gender, &str, &str); 2] =
    [(Gender::Male, "gender_male", "avatareditor.generic.boy"), (Gender::Female, "gender_female", "avatareditor.generic.girl")];
const CHIPS: [(Filter, &str, i32); 7] = [
    (Filter::All, "All", 41),
    (Filter::Favourites, "Starred", 71),
    (Filter::Only(Group::Normal), "Normal", 75),
    (Filter::Only(Group::Club), "HC", 38),
    (Filter::Only(Group::Redeemed), "Claimed", 78),
    (Filter::Only(Group::Rare), "Rares", 53),
    (Filter::Only(Group::Nft), "NFT", 45),
];
pub const FIRSTS: [(First, &str); 3] = [(First::Bought, "Bought"), (First::Club, "HC"), (First::Normal, "Normal")];
pub const AGES: [(Age, &str); 2] = [(Age::Newest, "Newest"), (Age::Oldest, "Oldest")];
const CHIP_GAP: i32 = 5;
const MENUS: [i32; 2] = [290, 390];
const MENU: i32 = 92;
const LINE: i32 = 20;
pub const COLUMNS: usize = 2;
pub const PLACES_IN_COLUMN: usize = 7;
pub const PLACES: usize = COLUMNS * PLACES_IN_COLUMN;

const ARROW: i32 = 9;
const HANGER: u32 = 1;
const TURN: u32 = 2;
const SAVE: u32 = 3;
const GRIP: u32 = 4;
pub const RESET: u32 = 5;
pub const BUY: u32 = 6;
const SHELF_END: i32 = 269;
const GRIP_HEIGHT: i32 = 11;
const MOST_ROWS: i32 = 4;
pub const LETTERS: usize = 17;
const NOTE_LETTERS: usize = 46;
const TIP_LETTERS: usize = 36;
const TIP: i32 = 250;
const MENU_ID: u32 = 10;
const SEARCH: u32 = 12;
pub const MISSING: u32 = 13;
const CHIP: u32 = 20;
const PART: u32 = 40;
const SEX: u32 = 60;
const KEEP: u32 = 100;
pub const WEAR: u32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    First,
    Age,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Click {
    Wardrobe,
    Turn,
    Save,
    Reset,
    Buy,
    Menu(Menu),
    Filter(Filter),
    Search,
    Missing,
    Part(LookPart),
    Gender(Gender),
    Keep(u32),
    Wear(u32),
}

pub fn click(id: u32) -> Option<Click> {
    Some(match id {
        HANGER => Click::Wardrobe,
        TURN => Click::Turn,
        SAVE => Click::Save,
        GRIP => return None,
        RESET => Click::Reset,
        BUY => Click::Buy,
        MENU_ID => Click::Menu(Menu::First),
        11 => Click::Menu(Menu::Age),
        SEARCH => Click::Search,
        MISSING => Click::Missing,
        CHIP..PART => Click::Filter(CHIPS.get((id - CHIP) as usize)?.0),
        PART..SEX => Click::Part(*LookPart::ALL.get((id - PART) as usize)?),
        SEX..KEEP => Click::Gender(GENDERS.get((id - SEX) as usize)?.0),
        KEEP..WEAR => Click::Keep(id - KEEP),
        _ => Click::Wear(id - WEAR),
    })
}

#[derive(Hash)]
pub struct Paper {
    pub page: usize,
    pub part: LookPart,
    pub gender: Gender,
    pub filter: Option<Filter>,
    pub search: Option<bool>,
    pub shows_missing: bool,
    pub first: First,
    pub age: Age,
    pub lack: Option<Lack>,
    pub note: Option<&'static str>,
    pub hand: Hand,
    pub taller: i32,
    pub can_stretch: bool,
}

fn name_of<T: PartialEq>(all: &[(T, &'static str)], value: &T) -> String {
    all.iter().find(|(one, _)| one == value).map_or_else(String::new, |(_, name)| Hotel.translate(name))
}

fn button(draw: &mut Sketch, (x, y): (i32, i32), (width, height): (i32, i32), id: u32, feel: Feel) {
    let (upper, lower, lowest) = match feel {
        Feel::Still => (0xFFFFFF, 0xD6D6D6, 4),
        Feel::Under => (0xE1E1E1, 0xA3A3A3, height / 2 - 1),
        Feel::Down => (0xBDBDBD, 0x8A8A8A, height / 2 - 1),
    };
    draw.rect((x, y), (width as u32, height as u32)).color(Color::of(lower)).border(Color::BLACK).round(4).id(id);
    draw.rect((x + 1, y + 1), (width as u32 - 2, (height - 1 - lowest) as u32)).color(Color::of(upper)).round(3).id(id);
}

fn ground(feel: Feel) -> Color {
    Color::of(match feel {
        Feel::Still => 0xFFFFFF,
        Feel::Under => 0xE1E1E1,
        Feel::Down => 0xBDBDBD,
    })
}

pub fn draw_turn(draw: &mut Sketch, (x, y): (i32, i32), hand: Hand) {
    match hand.on(TURN) {
        Feel::Still => _ = draw.client_image("avatar_editor_rotate_avatar_button", (x, y)),
        Feel::Under => _ = draw.client_image("avatar_editor_rotate_avatar_button", (x, y)).opacity(70),
        Feel::Down => _ = draw.client_image("avatar_editor_rotate_avatar_button", (x + 1, y + 2)).opacity(70),
    }
    draw.rect((x, y), (46, 30)).opacity(0).id(TURN);
}

pub fn draw_save(draw: &mut Sketch, (x, y): (i32, i32), lack: Option<Lack>, hand: Hand) {
    if let Some(lack) = lack {
        draw.rect((x, y), (129, 27)).color(Color::of(0xD8D6CF)).border(Color::of(0xA5A39C)).round(4);
        draw.text(Hotel.translate(lack.reads()), (x + 64, y + 12)).bold().centred().color(Color::of(0x9A9890));
    } else {
        button(draw, (x, y), (129, 27), SAVE, hand.on(SAVE));
        draw.text(Hotel.translate("Save changes"), (x + 64, y + 12)).bold().centred().id(SAVE);
    }
}

pub fn draw_grip(draw: &mut Sketch, y: i32) {
    for line in 0..2 {
        draw.line((160, y + 3 + line * 3), (185, y + 3 + line * 3)).color(Color::of(0x9A9890));
    }
    draw.rect((0, y), (350, GRIP_HEIGHT as u32)).opacity(0).id(GRIP);
}

impl Paper {
    pub fn draw(&self, draw: &mut Sketch) {
        draw.layer(self, |draw| self.draw_all(draw));
    }

    fn draw_all(&self, draw: &mut Sketch) {
        if self.page == 0 {
            self.draw_genders(draw);
        } else {
            self.draw_parts(draw);
        }
        self.draw_order(draw);
        draw_turn(draw, (398, 258), self.hand);
        if self.can_stretch {
            draw_grip(draw, SHELF_END + self.taller);
        }
        draw_save(draw, (358, 344 + self.taller), self.lack, self.hand);
        if let Some(note) = self.note {
            for (at, line) in (0..).zip(in_lines(&Hotel.translate(note), NOTE_LETTERS)) {
                draw.text(line, (163, 130 + at * 18)).bold().centred().color(Color::of(0x9A4A00));
            }
        }
        draw.line((EDGE, 0), (EDGE, HEIGHT + self.taller)).color(Color::BLACK);
    }

    fn draw_genders(&self, draw: &mut Sketch) {
        for (at, (gender, picture, words)) in (0..).zip(GENDERS) {
            let (x, id) = (8 + at * GENDER, SEX + at as u32);
            draw_choice(draw, picture, x, gender == self.gender, id, self.hand.on(id));
            draw.text(Hotel.text(words).unwrap_or_default(), (x + 47, 14)).bold().id(id);
        }
    }

    fn draw_parts(&self, draw: &mut Sketch) {
        for (at, (part, picture)) in (0..).zip(PAGES[self.page]) {
            let id = LookPart::ALL.iter().position(|one| one == part).unwrap_or_default() as u32;
            draw_choice(draw, picture, 8 + at * PART_WIDTH, *part == self.part, PART + id, self.hand.on(PART + id));
        }
    }

    fn draw_order(&self, draw: &mut Sketch) {
        for (at, (title, value)) in [("First", name_of(&FIRSTS, &self.first)), ("Order", name_of(&AGES, &self.age))].into_iter().enumerate() {
            let (x, id) = (MENUS[at], MENU_ID + at as u32);
            draw.text(Hotel.translate(title), (x, 0)).size(10).color(Color::of(0x666666));
            draw.rect((x, 14), (MENU as u32, LINE as u32)).color(ground(self.hand.on(id))).border(Color::BLACK).round(4).id(id);
            draw.text(value, (x + 7, 16)).bold().id(id);
            draw.polygon([(x + 78, 21), (x + 85, 21), (x + 82, 27), (x + 81, 27)]).id(id);
        }
        draw_search(draw, self.search.is_some(), self.hand.on(SEARCH));
        draw_missing(draw, self.shows_missing, self.hand.on(MISSING));
        if self.search == Some(false) {
            draw.text(Hotel.translate("Nothing of this tab has that name"), (10, 80)).color(Color::of(0x666666));
        }
        if let Some(chosen) = self.filter.filter(|_| self.search.is_none()) {
            draw_chips(draw, chosen, self.hand);
        }
        if self.filter.is_some() || self.search.is_some() {
            draw.line((0, 68), (352, 68)).color(Color::of(0xC9C5B9));
        }
    }
}

fn draw_search(draw: &mut Sketch, is_open: bool, feel: Feel) {
    let (x, y) = (459, 43);
    if is_open {
        draw.rect((0, y), (264, 20)).color(Color::WHITE).border(Color::BLACK).round(4);
        draw_glass(draw, (6, y + 4));
    }
    button(draw, (x, y - 1), (26, 21), SEARCH, feel);
    if is_open {
        for step in 0..8 {
            draw.rect((x + 9 + step, y + 5 + step), (2, 1)).color(Color::of(0x222222)).id(SEARCH);
            draw.rect((x + 16 - step, y + 5 + step), (2, 1)).color(Color::of(0x222222)).id(SEARCH);
        }
    } else {
        draw_glass(draw, (x + 7, y + 3));
    }
    draw.rect((x, y - 1), (26, 21)).opacity(0).id(SEARCH);
}

fn draw_missing(draw: &mut Sketch, is_on: bool, feel: Feel) {
    let (x, y) = (434, 43);
    let ground = match feel {
        Feel::Still => 0xFFFFFF,
        Feel::Under => 0xE1E1E1,
        Feel::Down => 0xBDBDBD,
    };
    draw.rect((x, y), (19, 19)).color(Color::of(ground)).border(Color::BLACK).round(4);
    if is_on {
        for step in 0..3 {
            draw.rect((x + 4 + step, y + 8 + step), (2, 3)).color(Color::of(BLUE));
        }
        for step in 0..7 {
            draw.rect((x + 7 + step, y + 11 - step), (2, 3)).color(Color::of(BLUE));
        }
    }
    draw.rect((x, y), (19, 19)).opacity(0).id(MISSING);
}

fn draw_glass(draw: &mut Sketch, (x, y): (i32, i32)) {
    draw.circle((x + 5, y + 5), 4).color(Color::WHITE).border(Color::of(0x222222));
    for step in 0..4 {
        draw.rect((x + 8 + step, y + 8 + step), (2, 2)).color(Color::of(0x222222));
    }
}

fn draw_chips(draw: &mut Sketch, chosen: Filter, hand: Hand) {
    let mut x = 0;
    for (id, (filter, name, width)) in (CHIP..).zip(CHIPS) {
        let is_on = filter == chosen;
        let (ground, edge, ink) = match hand.on(id) {
            _ if is_on => (BLUE, 0, 0xFFFFFF),
            Feel::Still => (0xF8F6F0, GREY, 0x222222),
            Feel::Under => (0xDCD9CE, 0x555555, 0x222222),
            Feel::Down => (0xBDB9AC, 0, 0x222222),
        };
        draw.rect((x, 43), (width as u32, 19)).color(Color::of(ground)).border(Color::of(edge)).round(9).id(id);
        let mark = match filter {
            Filter::All => None,
            Filter::Favourites => Some(Color::of(0xE0A800)),
            Filter::Only(group) => Some(group.color()),
        };
        if let Some(mark) = mark {
            draw.circle((x + 9, 52), 4).color(mark).border(Color::of(0x555555)).id(id);
        }
        let left = if mark.is_some() { 15 } else { 8 };
        let words = draw.text(Hotel.translate(name), (x + left, 45)).color(Color::of(ink)).id(id);
        if is_on {
            words.bold();
        }
        x += width + CHIP_GAP;
    }
}

fn draw_choice(draw: &mut Sketch, picture: &str, x: i32, is_chosen: bool, id: u32, feel: Feel) {
    let state = if is_chosen || feel != Feel::Still { "" } else { "_off" };
    draw.client_image(format!("avatar_editor_tabs_{picture}{state}"), (x, if feel == Feel::Down { 6 } else { 4 }));
    draw.rect((x, 1), (47, 36)).opacity(0).id(id);
}

pub fn draw_band(draw: &mut Sketch, hand: Hand, has_wardrobe: bool) {
    button(draw, (121, 0), (55, 30), HANGER, hand.on(HANGER));
    draw.client_image("avatar_editor_tabs_ae_tabs_wardrobe", (134, 4)).id(HANGER);
    if !has_wardrobe {
        return;
    }
    draw.text(Hotel.translate("Wardrobe"), (214, 46)).size(13).bold().color(Color::of(0x83827E));
    draw.image(image!("hc.png"), (293, 46));
}

pub fn rows_of(touch: &CanvasTouch, top: i32) -> Option<i32> {
    let is_held = touch.gesture == Gesture::Dragged && touch.id == Some(GRIP);
    is_held.then(|| rows_at(top + touch.at.y))
}

pub fn rows_at(y: i32) -> i32 {
    (y - SHELF_END - GRIP_HEIGHT / 2 + SIDE / 2).div_euclid(SIDE).clamp(0, MOST_ROWS)
}

pub fn in_lines(name: &str, letters: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in name.split_whitespace() {
        let line = lines.last_mut().expect("there is always one");
        if line.is_empty() {
            line.push_str(word);
        } else if line.chars().count() + 1 + word.chars().count() <= letters {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(word.to_owned());
        }
    }
    let is_cut = lines.len() > 2;
    lines.truncate(2);
    let last = lines.len() - 1;
    for (at, line) in lines.iter_mut().enumerate() {
        if line.chars().count() > letters || is_cut && at == last {
            *line = line.chars().take(letters - 1).chain(['…']).collect();
        }
    }
    lines
}

pub fn draw_label(draw: &mut Sketch, (left, above): (i32, i32), name: &str, kind: &str) {
    draw.rect((left, above), (129, 48)).color(Color::of(0xF8F6F0)).border(Color::of(0xAAA69A)).round(5);
    let lines = in_lines(name, LETTERS);
    let top = above + if lines.len() > 1 { 2 } else { 9 };
    for (at, line) in (0..).zip(&lines) {
        draw.text(line, (left + 6, top + at * 14)).bold();
    }
    draw.text(kind, (left + 6, top + lines.len() as i32 * 14));
    draw.rect((left, above), (129, 48)).opacity(0).id(1);
}

fn width_of(line: &str) -> i32 {
    line.chars()
        .map(|letter| match letter {
            'i' | 'j' | 'l' | 'I' | '.' | ',' | '\'' | ':' | ' ' | '(' | ')' => 3,
            'f' | 'r' | 't' | '-' => 4,
            'm' | 'w' | 'M' | 'W' => 10,
            letter if letter.is_uppercase() => 8,
            _ => 7,
        })
        .sum()
}

pub fn draw_tip(draw: &mut Sketch, words: &str, is_over: bool) {
    let lines = in_lines(words, TIP_LETTERS);
    let height = 7 + lines.len() as i32 * 15;
    let width = (lines.iter().map(|line| width_of(line)).max().unwrap_or_default() + 14).min(TIP);
    let top = if is_over { 38 - height } else { 0 };
    draw.rect((TIP - width, top), (width as u32, height as u32)).color(Color::of(0x333331)).round(5);
    for (at, line) in (0..).zip(&lines) {
        draw.text(line, (TIP - width / 2, top + 11 + at * 15)).centred().color(Color::WHITE);
    }
}

pub fn draw_reset(draw: &mut Sketch, (left, top): (i32, i32), hand: Hand) {
    button(draw, (left, top), (28, 26), RESET, hand.on(RESET));
    draw.image(image!("back.png"), (left + 4, top + 3)).id(RESET);
}

pub fn draw_arrows(draw: &mut Sketch, place: u32, can_keep: bool, has_look: bool, hand: Hand) {
    let arrows = [("icons_forward_small", 0, KEEP + place, can_keep), ("icons_back_small", 23, WEAR + place, has_look)];
    for (picture, top, id, _) in arrows.into_iter().filter(|(.., is_there)| *is_there) {
        if hand.on(id) != Feel::Still {
            draw.rect((ARROW, top + 1), (14, 21)).color(ground(hand.on(id))).border(Color::of(0x8A8A8A)).round(4);
        }
        draw.client_image(picture, (ARROW + 5, top + 4));
        draw.rect((ARROW, top), (15, 23)).opacity(0).id(id);
    }
}

pub fn draw_menu(draw: &mut Sketch, menu: Menu, hand: Hand) {
    let (x, names): (i32, Vec<&str>) = match menu {
        Menu::First => (0, FIRSTS.iter().map(|(_, name)| *name).collect()),
        Menu::Age => (MENUS[1] - MENUS[0], AGES.iter().map(|(_, name)| *name).collect()),
    };
    draw.rect((x, 0), (MENU as u32, names.len() as u32 * LINE as u32 + 2)).color(Color::WHITE).border(Color::BLACK).round(4);
    for (at, name) in (0..).zip(names) {
        if hand.on(at as u32) != Feel::Still {
            draw.rect((x + 1, at * LINE + 1), (MENU as u32 - 2, LINE as u32)).color(ground(hand.on(at as u32))).round(3);
        }
        draw.text(Hotel.translate(name), (x + 7, at * LINE + 3)).id(at as u32);
        draw.rect((x, at * LINE), (MENU as u32, LINE as u32)).opacity(0).id(at as u32);
    }
}
