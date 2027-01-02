use std::collections::BTreeMap;

use plugins::prelude::*;

pub type LastInks = BTreeMap<String, Vec<u32>>;

pub fn remember(last: &mut LastInks, look: &Look) {
    for garment in look.garments() {
        choose(last, garment.part, &garment.colors);
    }
}

pub fn choose(last: &mut LastInks, part: LookPart, colors: &[u32]) {
    let kept = last.entry(part.code().to_owned()).or_default();
    kept.resize(kept.len().max(colors.len()), 0);
    kept[..colors.len()].copy_from_slice(colors);
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Inks {
    pub last: Vec<u32>,
    pub usual: u32,
}

impl Inks {
    pub fn get(&self, area: usize) -> u32 {
        self.last.get(area).copied().unwrap_or(self.usual)
    }
}
