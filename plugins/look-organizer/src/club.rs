use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use plugins::prelude::*;

#[derive(Debug, Default)]
struct Needs {
    clothes: BTreeMap<u32, (u32, bool)>,
    colors: BTreeSet<u32>,
}

#[derive(Debug, Default)]
pub struct ClubNeeds(RefCell<BTreeMap<(String, bool), Needs>>);

impl ClubNeeds {
    pub fn has(&self, worn: &Garment, gender: Gender) -> bool {
        let mut known = self.0.borrow_mut();
        let needs = known.entry((worn.part.code().to_owned(), gender == Gender::Female)).or_default();
        if needs.clothes.is_empty() {
            needs.clothes = Looks.garments(worn.part, gender).iter().map(|choice| (choice.number, (choice.colors, choice.needs_club))).collect();
            needs.colors = Looks.colors(worn.part).iter().filter(|color| color.needs_club).map(|color| color.number).collect();
        }
        let Some((areas, needs_club)) = needs.clothes.get(&worn.number) else { return false };
        *needs_club || worn.colors.iter().take(*areas as usize).any(|color| needs.colors.contains(color))
    }
}

pub fn is_member() -> bool {
    Me.about().is_none_or(|me| me.club != Club::None)
}
