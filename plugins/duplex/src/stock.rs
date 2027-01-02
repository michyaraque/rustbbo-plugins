//! Which furni a preset needs and where they come from.

use std::collections::{BTreeMap, HashMap, VecDeque};

use plugins::prelude::*;

use crate::look::Kinds;
use crate::pack::Model;
use crate::post_config::{FurniOverride, PostConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Choice)]
pub enum Source {
    #[default]
    #[label("Inventory, then Builders Club")]
    InventoryFirst,
    #[label("Builders Club, then inventory")]
    ClubFirst,
    #[label("Only the inventory")]
    OnlyInventory,
    #[label("Only Builders Club")]
    OnlyClub,
}

impl Source {
    pub fn uses_club(self) -> bool {
        self != Self::OnlyInventory
    }

    pub fn needs_inventory(self) -> bool {
        self != Self::OnlyClub
    }
}

/// Where one furni comes from: one of yours, by its number, or the Builders Club.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Supply {
    Owned(i32),
    Lent,
}

/// With more furni than these, the whole inventory is too much work for one go: each furni is asked for when it is needed.
const LARGE_INVENTORY: u32 = 1_500;

/// One of the floor that stays yours.
pub fn is_yours(furni: &OwnedFurni) -> bool {
    !furni.class.on_wall && furni.expires_in.is_none()
}

/// One of the walls that stays yours.
pub fn can_be_hung(furni: &OwnedFurni) -> bool {
    furni.class.on_wall && furni.expires_in.is_none()
}

/// Your furni of each class.
pub type Shelf = HashMap<String, VecDeque<i32>>;

/// Nothing when they are too many.
pub fn shelf() -> Option<Shelf> {
    if Inventory.kinds().iter().map(|kind| kind.count).sum::<u32>() > LARGE_INVENTORY {
        return None;
    }
    let mut shelf = Shelf::new();
    for furni in Inventory.furni().into_iter().filter(is_yours) {
        shelf.entry(furni.class.code).or_default().push_back(furni.id);
    }
    Some(shelf)
}

pub fn supply(source: Source, is_lent: bool, owned: Option<&mut VecDeque<i32>>) -> Option<Supply> {
    let from_club = is_lent.then_some(Supply::Lent);
    let from_yours = || owned.and_then(VecDeque::pop_front).map(Supply::Owned);
    match source {
        Source::InventoryFirst => from_yours().or(from_club),
        Source::ClubFirst => from_club.or_else(from_yours),
        Source::OnlyInventory => from_yours(),
        Source::OnlyClub => from_club,
    }
}

/// What of a preset is built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Choice)]
pub enum Part {
    #[default]
    #[label("Floor and walls")]
    Everything,
    #[label("Floor, walls by hand")]
    WallsByHand,
    #[label("Only the floor")]
    OnlyFloor,
    #[label("Only walls, by hand")]
    OnlyWalls,
}

impl Part {
    pub fn has_floor(self) -> bool {
        self != Self::OnlyWalls
    }

    pub fn has_walls(self) -> bool {
        self != Self::OnlyFloor
    }

    pub fn asks_for_walls(self) -> bool {
        matches!(self, Self::WallsByHand | Self::OnlyWalls)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Need {
    pub class: String,
    pub name: String,
    pub wanted: usize,
    pub missing: usize,
}

/// How many you have of each class of the floor, and of the walls.
pub type Owned = HashMap<(String, bool), u32>;

/// What a preset needs of each kind, with what is missing first.
/// When `room_counts` is provided (from `use_room_furni`), matching floor furni already in the room count as available.
/// Items skipped or bound to an existing room furni via `post_config` do not add to missing counts.
pub fn needs(
    model: &Model,
    kinds: &Kinds,
    owned: &Owned,
    room_counts: &HashMap<String, usize>,
    post_config: &PostConfig,
    source: Source,
    part: Part,
) -> Vec<Need> {
    let need = |class: &str, wanted: usize, can_be_lent: bool, is_on_wall: bool| {
        let kind = if is_on_wall { kinds.on_wall(class) } else { kinds.of(class) };
        let owned = owned.get(&(class.to_owned(), is_on_wall)).map_or(0, |count| *count as usize);
        let in_room = if is_on_wall { 0 } else { room_counts.get(class).copied().unwrap_or(0) };
        let is_lent = can_be_lent && source.uses_club() && kind.is_some_and(|kind| kind.is_lent);
        let has = if is_lent {
            wanted
        } else if source.needs_inventory() && kind.is_some() {
            (owned + in_room).min(wanted)
        } else {
            in_room.min(wanted)
        };
        let name = kind.map_or(class, |kind| &kind.name).to_owned();
        Need { class: class.to_owned(), name, wanted, missing: wanted - has }
    };
    let mut needs = Vec::new();
    if part.has_floor() {
        if post_config.is_empty() {
            needs.extend(model.classes.iter().map(|(class, wanted)| need(class, *wanted, true, false)));
        } else {
            let mut effective: BTreeMap<String, usize> = BTreeMap::new();
            for piece in &model.furni {
                let Some((base_class, _)) = model.classes.get(piece.class) else { continue };
                match post_config.get(piece.id) {
                    Some(FurniOverride::Skip | FurniOverride::ReuseExisting(_)) => {}
                    Some(FurniOverride::SubstituteClass(other)) => *effective.entry(other.clone()).or_default() += 1,
                    None => *effective.entry(base_class.to_string()).or_default() += 1,
                }
            }
            needs.extend(effective.into_iter().map(|(class, wanted)| need(&class, wanted, true, false)));
        }
    }
    if part.has_walls() {
        let mut counts: BTreeMap<(&str, bool), usize> = BTreeMap::new();
        for hung in &model.walls {
            *counts.entry((&hung.class_name, hung.text.is_empty())).or_default() += 1;
        }
        needs.extend(counts.into_iter().map(|((class, can_be_lent), wanted)| need(class, wanted, can_be_lent, true)));
    }
    needs.sort_by_cached_key(|need| (need.missing == 0, need.name.to_lowercase()));
    needs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{Preset, PresetFurni};
    use crate::look::Kind;

    #[test]
    fn each_furni_comes_from_where_the_player_wants() {
        let yours = || VecDeque::from([7]);
        let of = |source, is_lent, mut owned: VecDeque<i32>| supply(source, is_lent, Some(&mut owned));
        assert_eq!(of(Source::InventoryFirst, true, yours()), Some(Supply::Owned(7)));
        assert_eq!(of(Source::InventoryFirst, true, VecDeque::new()), Some(Supply::Lent));
        assert_eq!(of(Source::ClubFirst, true, yours()), Some(Supply::Lent));
        assert_eq!(of(Source::ClubFirst, false, yours()), Some(Supply::Owned(7)));
        assert_eq!(of(Source::OnlyInventory, true, VecDeque::new()), None);
        assert_eq!(of(Source::OnlyClub, false, yours()), None);
    }

    #[test]
    fn what_is_missing_goes_first() {
        let kind =
            |class: &str, is_lent| Kind { class: class.into(), name: class.to_uppercase().into(), size: (1, 1), is_lent, colour: None };
        let kinds = Kinds::new([kind("lamp", true), kind("chair", false)]);
        let furni = ["lamp", "chair", "chair", "gone"].map(|class| PresetFurni { class_name: class.into(), ..PresetFurni::default() });
        let preset = Preset { furni: furni.to_vec(), ..Preset::default() };
        let owned = HashMap::from([(("chair".to_owned(), false), 1), (("gone".to_owned(), false), 9), (("lamp".to_owned(), true), 1)]);
        let told = |source| {
            let needs = needs(&Model::of(&preset), &kinds, &owned, &HashMap::new(), &PostConfig::default(), source, Part::Everything);
            needs.into_iter().map(|need| (need.name, need.wanted, need.missing)).collect::<Vec<_>>()
        };
        let need = |name: &str, wanted, missing| (name.to_owned(), wanted, missing);
        assert_eq!(told(Source::InventoryFirst), [need("CHAIR", 2, 1), need("gone", 1, 1), need("LAMP", 1, 0)]);
        assert_eq!(told(Source::OnlyClub), [need("CHAIR", 2, 2), need("gone", 1, 1), need("LAMP", 1, 0)]);
    }
}
