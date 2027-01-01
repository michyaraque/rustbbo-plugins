//! The stacking tiles that a preset needs and the room does not have. They are placed before the building and picked up after it.
//! Those of the player and those of the preset itself are never picked up.

use std::cmp::Reverse;
use std::collections::HashSet;

use super::Plan;
use super::builder::is_stackable;
use super::stacking::{self, Area, StackTile, area_of};
use crate::look::{Place, RoomLook, turned};
use crate::script::{Hand, Heard, Order, TOO_FAST, Weight};
use crate::stock::Source;

/// How long the hotel has to place them all.
const ARRIVE_MS: f64 = 3_000.0;
/// The same when it has said no to as many as are left.
const DENIED_MS: f64 = 800.0;
const AFTER_ONE_MS: f64 = 230.0;
const CALM_MS: f64 = 1_000.0;
const FURNI_AT_ONCE: usize = 100;
/// With fewer places than these, placing a larger stacking tile takes longer than what it saves.
const WORTH_ONE: usize = 15;

/// A kind of stacking tile, with its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    pub class: &'static str,
    pub size: (i32, i32),
}

/// One that the hotel was asked for and that has not come.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub model: Model,
    pub place: Place,
}

/// What puts the room back as it was: the stacking tiles of the player go home and the others are picked up, also those that come late.
pub fn farewell(tiles: &[StackTile], late: &[Asked]) -> Vec<Order> {
    let leaves = |tile: &StackTile| match tile.is_brought {
        true => Order::PickUp(tile.id),
        false => Order::Move { id: tile.id, place: tile.home },
    };
    let late = late.iter().map(|asked| Order::PickUpLater { class: asked.model.class, at: (asked.place.x, asked.place.y) });
    tiles.iter().map(leaves).chain(late).collect()
}

fn is_lent(plan: &Plan, class: &str) -> bool {
    plan.source.uses_club() && plan.kinds.of(class).is_some_and(|kind| kind.is_lent)
}

/// One of the inventory that the preset does not need for itself.
async fn yours(hand: &Hand, plan: &Plan, class: &str) -> Option<i32> {
    if !plan.source.needs_inventory() {
        return None;
    }
    let needed = plan.preset.furni.iter().filter(|furni| furni.class_name == class).count();
    if plan.asks_inventory {
        return if needed == 0 { hand.first_owned(class).await } else { None };
    }
    plan.shelf.get(class).filter(|items| items.len() > needed)?.back().copied()
}

/// The stacking tiles that are in the room or can be placed there, with the most useful one first.
pub async fn at_hand(hand: &Hand, plan: &Plan, tiles: &[StackTile]) -> Vec<Model> {
    let mut found = Vec::new();
    for class in stacking::CLASSES {
        let Some(size) = stacking::size_of(&plan.kinds, class, plan.tile) else { continue };
        let is_there = tiles.iter().any(|tile| tile.class == class) || is_lent(plan, class);
        if is_there || yours(hand, plan, class).await.is_some() {
            found.push(Model { class, size });
        }
    }
    // With only one tile the triggers would wait with the rest.
    found.sort_by_key(|model| model.size == (1, 1));
    found
}

/// Those that the furni of the preset need, besides the ones that are there anyway: for each furni the largest that goes under all of
/// it. One larger than the preset is of no use, and one for only a few furni neither, when the others go under them too.
pub async fn needed(hand: &Hand, look: &RoomLook, plan: &Plan, at_hand: &[Model], there: &[Model]) -> Vec<Model> {
    let (width, length) = plan.preset.size();
    let is_enough = |(w, l): (i32, i32)| w.min(l) >= width.max(length);
    let enough = at_hand.iter().map(|model| model.size).filter(|size| is_enough(*size)).map(area_of).min().unwrap_or(i32::MAX);
    let is_useful = |model: &&Model| area_of(model.size) <= enough || there.contains(*model);
    let mut largest: Vec<Model> = at_hand.iter().filter(is_useful).copied().collect();
    largest.sort_by_key(|model| Reverse(area_of(model.size)));

    // For each furni those that go under it, with the largest first, by their place in the list.
    let (mut seen, mut under) = (HashSet::new(), Vec::new());
    for (index, furni) in plan.preset.furni.iter().enumerate() {
        if index % FURNI_AT_ONCE == FURNI_AT_ONCE - 1 {
            hand.rest().await;
        }
        if !is_stackable(&furni.class_name) || stacking::is_stack_tile(&furni.class_name) {
            continue;
        }
        let target = (plan.root.0 + furni.location.x, plan.root.1 + furni.location.y);
        let size = turned(plan.kinds.size(&furni.class_name), furni.rotation);
        if !seen.insert((target, size)) {
            continue;
        }
        let go_under = |wanted| (0..largest.len()).filter(|index| stacking::fits(look, largest[*index].size, target, wanted)).collect::<Vec<_>>();
        let whole = go_under(size);
        under.push(if whole.is_empty() { go_under((1, 1)) } else { whole });
    }

    let mut taken: Vec<usize> = (0..largest.len()).collect();
    let first_of = |under: &Vec<usize>, taken: &[usize]| under.iter().copied().find(|index| taken.contains(index));
    for (index, model) in largest.iter().enumerate() {
        let furni: Vec<_> = under.iter().filter(|under| first_of(under, &taken) == Some(index)).collect();
        let others: Vec<usize> = taken.iter().copied().filter(|other| *other != index).collect();
        let is_spare = furni.len() < WORTH_ONE && furni.iter().all(|under| first_of(under, &others).is_some());
        if is_spare && !there.contains(model) {
            taken = others;
        }
    }
    taken.into_iter().map(|index| largest[index]).filter(|model| !there.contains(model)).collect()
}

/// Where one waits until it is used: on free floor, better out of the preset, or else where there is nobody.
fn waiting_place(look: &RoomLook, covered: &HashSet<(i32, i32)>, size: (i32, i32), (root, preset): Area) -> Option<Place> {
    let corners = || (0..look.width).flat_map(|x| (0..look.length).map(move |y| (x, y)));
    let at = |(x, y): (i32, i32)| Place { x, y, direction: 0 };
    let is_free = |(x, y): (i32, i32)| (x..x + size.0).all(|x| (y..y + size.1).all(|y| !covered.contains(&(x, y))));
    let is_outside = |corner| !stacking::overlaps(at(corner), size, root, preset);
    let is_quiet = |corner| !look.people.iter().any(|person| stacking::overlaps(at(corner), size, *person, (1, 1)));
    let level = || corners().filter(|corner| look.is_level(*corner, size));
    let outside = corners().filter(|corner| is_outside(*corner)).find(|corner| look.is_level(*corner, size) && is_free(*corner));
    outside.or_else(|| level().find(|corner| is_free(*corner))).or_else(|| level().find(|corner| is_quiet(*corner))).map(at)
}

/// Where each of these is placed: the one of the pile where the pile is, and the others apart.
pub async fn places_for(hand: &Hand, look: &RoomLook, plan: &Plan, needed: &[Model], (main, pile): (Model, (i32, i32))) -> Vec<Asked> {
    let square = |(x, y): (i32, i32), (width, length): (i32, i32)| (x..x + width).flat_map(move |x| (y..y + length).map(move |y| (x, y)));
    let mut covered = look.covered(&plan.kinds);
    covered.extend(square(pile, main.size));
    let mut wanted = Vec::new();
    for &model in needed {
        hand.rest().await;
        let place = match model == main {
            true => Some(Place { x: pile.0, y: pile.1, direction: 0 }),
            false => waiting_place(look, &covered, model.size, (plan.root, plan.preset.size())),
        };
        let Some(place) = place else { continue };
        covered.extend(square((place.x, place.y), model.size));
        wanted.push(Asked { model, place });
    }
    wanted
}

/// The stacking tiles that come from the club or from the inventory.
#[derive(Default)]
pub struct Bringing {
    pub brought: Vec<StackTile>,
    asked: Vec<Asked>,
    /// Those that did not come in time.
    pub late: Vec<Asked>,
    denied: usize,
    is_too_fast: bool,
}

/// Where one is taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origin {
    Club,
    Inventory,
}

impl Bringing {
    fn meet(&mut self, hand: &Hand) {
        for added in hand.heard(|heard| std::mem::take(&mut heard.added)) {
            let is_it = |asked: &Asked| asked.model.class == added.class && (asked.place.x, asked.place.y) == added.at;
            let list = if self.asked.iter().any(is_it) { &mut self.asked } else { &mut self.late };
            let Some(index) = list.iter().position(is_it) else { continue };
            let Asked { model, place } = list.remove(index);
            self.brought.push(StackTile::brought(added.id, model, place));
        }
        for why in hand.heard(|heard| std::mem::take(&mut heard.refusals)) {
            hand.note(Weight::Line, format!("The hotel refuses it: {why}"));
            self.denied += 1;
            self.is_too_fast |= why.contains(TOO_FAST);
        }
        self.denied += hand.heard(|heard| std::mem::take(&mut heard.failures));
        hand.leave_with(farewell(&self.brought, &[self.asked.as_slice(), &self.late].concat()));
    }

    async fn ask(&mut self, hand: &Hand, plan: &mut Plan, wanted: &[Asked], origin: Origin) {
        self.denied = 0;
        for one in wanted {
            let class = one.model.class;
            if self.brought.iter().any(|tile| tile.class == class) {
                continue;
            }
            let order = match origin {
                Origin::Club => {
                    let Some(kind) = plan.kinds.of(class).filter(|_| is_lent(plan, class)) else { continue };
                    Order::PlaceLent { class: kind.class.clone(), place: one.place, colour: None }
                }
                Origin::Inventory => {
                    let Some(item) = yours(hand, plan, class).await else { continue };
                    if let Some(items) = plan.shelf.get_mut(class) {
                        items.retain(|own| *own != item);
                    }
                    Order::PlaceOwned { item, place: one.place }
                }
            };
            self.asked.push(one.clone());
            hand.send(order);
            self.meet(hand);
            hand.sleep(AFTER_ONE_MS).await;
            self.meet(hand);
        }
        let begins = hand.now();
        while !self.asked.is_empty() {
            let patience = if self.denied >= self.asked.len() { DENIED_MS } else { ARRIVE_MS };
            let left = begins + patience - hand.now();
            if left <= 0.0 {
                break;
            }
            let is_answer = |heard: &mut Heard| !heard.added.is_empty() || !heard.refusals.is_empty() || heard.failures > 0;
            hand.hear(left, |heard| is_answer(heard).then_some(())).await;
            self.meet(hand);
        }
        self.late.append(&mut self.asked);
    }

    /// Whether nothing was asked for yet.
    pub fn is_new(&self) -> bool {
        self.brought.is_empty() && self.late.is_empty()
    }

    /// Asks for these and waits for them, from where the player wants the furni to come first.
    pub async fn bring(&mut self, hand: &Hand, plan: &mut Plan, wanted: &[Asked]) {
        let origins = match plan.source {
            Source::ClubFirst | Source::OnlyClub => [Origin::Club, Origin::Inventory],
            Source::InventoryFirst | Source::OnlyInventory => [Origin::Inventory, Origin::Club],
        };
        for origin in origins {
            self.ask(hand, plan, wanted, origin).await;
            if std::mem::take(&mut self.is_too_fast) {
                hand.sleep(CALM_MS).await;
                self.ask(hand, plan, wanted, origin).await;
            }
        }
        // What the hotel said of them is not about the furni of the preset.
        hand.heard(|heard| (heard.is_full, heard.is_too_fast) = (false, false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stacking_tiles_wait_out_of_the_way() {
        let look = RoomLook { width: 12, length: 12, floor: vec![Some(0); 144].into(), people: vec![(0, 0)], ..RoomLook::default() };
        let waits = |covered: &[(i32, i32)], size, area| {
            let mut covered: HashSet<_> = covered.iter().copied().collect();
            covered.extend(&look.people);
            waiting_place(&look, &covered, size, area).map(|place| (place.x, place.y))
        };
        assert_eq!(waits(&[], (4, 4), ((0, 0), (12, 8))), Some((0, 8)), "out of the preset");
        assert_eq!(waits(&[], (4, 4), ((0, 0), (12, 12))), Some((0, 1)), "where nothing is");
        let all: Vec<_> = (0..144).map(|index| (index / 12, index % 12)).collect();
        assert_eq!(waits(&all, (4, 4), ((0, 0), (12, 12))), Some((0, 1)), "where nobody is");
        assert_eq!(waits(&[], (13, 13), ((0, 0), (12, 12))), None);
    }
}
