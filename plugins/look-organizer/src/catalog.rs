use std::collections::{BTreeMap, VecDeque};

use plugins::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Nft,
    Rare,
    Limited,
    Redeemed,
    Club,
    Normal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Favourite,
    Nft,
    Rare,
    Redeemed,
    Club,
    Normal,
    Missing,
}

impl Kind {
    pub fn group(self) -> Group {
        match self {
            Kind::Nft => Group::Nft,
            Kind::Rare | Kind::Limited => Group::Rare,
            Kind::Redeemed => Group::Redeemed,
            Kind::Club => Group::Club,
            Kind::Normal => Group::Normal,
        }
    }

    pub fn reads(self) -> &'static str {
        match self {
            Kind::Nft => "NFT",
            Kind::Rare => "Rare",
            Kind::Limited => "LTD",
            Kind::Redeemed => "Claimed one",
            Kind::Club => "HC",
            Kind::Normal => "Ordinary",
        }
    }
}

impl Group {
    pub fn title(self) -> &'static str {
        match self {
            Group::Favourite => "Starred",
            Group::Nft => "NFT",
            Group::Rare => "Rares and LTD",
            Group::Redeemed => "Claimed",
            Group::Club => "HC",
            Group::Normal => "Normal",
            Group::Missing => "You do not have them",
        }
    }

    pub fn color(self) -> Color {
        Color::of(match self {
            Group::Favourite => 0xE0A800,
            Group::Missing => 0xFFFFFF,
            Group::Nft => 0xF47A12,
            Group::Rare => 0xD93A2F,
            Group::Redeemed => 0xF0B429,
            Group::Club => 0xD8B400,
            Group::Normal => 0x9A9A92,
        })
    }
}

const EXCEPTIONS: &str = include_str!("../data/exceptions.txt");
const TOGETHER: usize = 150;

#[derive(Debug)]
struct Sold {
    kind: Kind,
    name: Option<String>,
}

#[derive(Debug, Default)]
pub struct Catalog {
    sold: BTreeMap<u32, Sold>,
    coming: BTreeMap<u32, Sold>,
    waiting: VecDeque<(String, String)>,
}

impl Catalog {
    pub fn ask(&mut self) {
        self.coming.clear();
        self.waiting = Furniture.classes(FurniKind::Clothing).into_iter().map(|class| (class.code, class.name)).collect();
    }

    // A plugin has little time for each thing: all the furni at once stop it.
    pub fn go_on(&mut self) -> bool {
        let (codes, names): (Vec<String>, Vec<String>) = self.waiting.drain(..TOGETHER.min(self.waiting.len())).unzip();
        for ((code, name), details) in codes.iter().zip(names).zip(Furniture.details(&codes)) {
            let Some(details) = details else { continue };
            let kind = exception(code).unwrap_or_else(|| kind_of(code, &details.line));
            let name = (!name.starts_with(code)).then_some(name);
            for garment in details.garments {
                self.coming.entry(garment).or_insert_with(|| Sold { kind, name: name.clone() });
            }
        }
        if self.waiting.is_empty() && !self.coming.is_empty() {
            self.sold = std::mem::take(&mut self.coming);
        }
        !self.waiting.is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.sold.is_empty()
    }

    pub fn kind(&self, choice: &GarmentChoice) -> Kind {
        match (choice.is_sold, choice.needs_club) {
            (true, _) => self.sold.get(&choice.number).map_or(Kind::Redeemed, |sold| sold.kind),
            (false, true) => Kind::Club,
            (false, false) => Kind::Normal,
        }
    }

    pub fn name(&self, number: u32) -> Option<&str> {
        self.sold.get(&number)?.name.as_deref()
    }
}

fn kind_of(code: &str, line: &str) -> Kind {
    let has = |mark: &str| code.split('_').any(|word| word.strip_prefix(mark).is_some_and(|year| year.len() == 2 && year.bytes().all(|byte| byte.is_ascii_digit())));
    match () {
        () if code.contains("nft") || line.starts_with("nft") => Kind::Nft,
        () if has("ltd") => Kind::Limited,
        () if has("r") => Kind::Rare,
        () => Kind::Redeemed,
    }
}

fn exception(code: &str) -> Option<Kind> {
    let (letter, _) = EXCEPTIONS.lines().filter_map(|line| line.split_once(' ')).find(|(_, known)| *known == code)?;
    Some(if letter == "r" { Kind::Rare } else { Kind::Redeemed })
}
