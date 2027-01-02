use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use super::builder::{Builder, is_stackable};
use super::moving::wanted_state;
use super::stacking::{OtherTile, is_stack_tile};
use crate::format::PresetFurni;
use crate::look::{Dress, Place, recolorable, turned};
use crate::post_config::FurniOverride;
use crate::progress::Stage;
use crate::script::{Heard, Order, TOO_FAST, Weight};
use crate::stock::{Source, Supply, supply};
use crate::wired::WiredKind;

/// How long one that was just asked for can take to leave the inventory.
const LEAVES_MS: f64 = 2_000.0;
const LOOK_AGAIN_MS: f64 = 60.0;
const LAST_ONES_MS: f64 = 4_000.0;
/// The same when the hotel has said no to as many as are left.
const DENIED_MS: f64 = 800.0;
const FULL_MS: f64 = 1_500.0;
const MOST_REFUSED: usize = 20;
const AFTER_LENT_MS: f64 = 230.0;
const AFTER_OWNED_MS: f64 = 150.0;
const CALM_MS: f64 = 1_000.0;
const SLOWER_MS: f64 = 50.0;
const SLOWEST_MS: f64 = 500.0;
/// How many times what the hotel did not place is asked for again.
const ROUNDS: usize = 3;
/// With this many asked for and none in the room, the hotel does not give that block.
const SURELY_REFUSED: usize = 3;
const PAINTED_AT_ONCE: usize = 50;
/// Of one kind, at most so many are compared, as each one is compared with all the others.
const MATCHED_AT_ONCE: usize = 400;
const KINDS_AT_ONCE: usize = 20;
const PAINTING_MS: f64 = 700.0;
/// How many kinds of furni that never came are told.
const MOST_TOLD: usize = 20;

/// The furni of the preset that were asked for, by their tile and their class, until the hotel puts them there.
type Expected = HashMap<(i32, i32, String), VecDeque<i32>>;

fn count(expected: &Expected) -> usize {
    expected.values().map(VecDeque::len).sum()
}

impl Builder {
    fn meet(&mut self, expected: &mut Expected) {
        let added = self.hand.heard(|heard| std::mem::take(&mut heard.added));
        for added in added {
            let key = (added.at.0, added.at.1, added.class);
            if let Some(number) = expected.get_mut(&key).and_then(VecDeque::pop_front) {
                self.real.insert(number, added.id);
                self.fresh.insert(number);
                if !is_stackable(&key.2) {
                    self.hand.arrived(number);
                }
                self.refused = 0;
                self.note(Weight::Detail, format!("in the room: {}", self.title(&key.2, added.id)));
            } else {
                self.meet_late(&key.2, (key.0, key.1), added.id);
            }
        }
        for why in self.hand.heard(|heard| std::mem::take(&mut heard.refusals)) {
            self.note(Weight::Trouble, format!("The hotel refuses it: {why}"));
            self.refused += 1;
            self.denied += usize::from(!why.contains(TOO_FAST));
        }
        for _ in 0..self.hand.heard(|heard| std::mem::take(&mut heard.failures)) {
            self.note(Weight::Trouble, "The hotel fails at one of those that were asked for, and does not place it");
            self.denied += 1;
        }
        self.counts.is_full = self.hand.heard(|heard| heard.is_full);
    }

    async fn calm_down(&mut self) {
        if self.hand.heard(|heard| std::mem::take(&mut heard.is_too_fast)) {
            self.slower_ms = (self.slower_ms + SLOWER_MS).min(SLOWEST_MS);
            self.hand.sleep(CALM_MS).await;
        }
    }

    async fn meet_the_last(&mut self, expected: &mut Expected) {
        let begins = self.hand.now();
        while count(expected) > 0 {
            let patience = if self.is_denied(expected) {
                DENIED_MS
            } else if self.takes_no_more() {
                FULL_MS
            } else {
                LAST_ONES_MS
            };
            let left = begins + patience - self.hand.now();
            if left <= 0.0 {
                break;
            }
            let is_answer = |heard: &mut Heard| !heard.added.is_empty() || !heard.refusals.is_empty() || heard.failures > 0;
            self.hand.hear(left, |heard| is_answer(heard).then_some(())).await;
            self.meet(expected);
        }
    }

    /// Whether the hotel has said no to as many as have not come.
    fn is_denied(&self, expected: &Expected) -> bool {
        self.denied >= count(expected)
    }

    /// What never left the inventory can be placed again.
    fn take_back(&mut self) {
        let gone: HashSet<i32> = self.hand.heard(|heard| std::mem::take(&mut heard.gone)).into_iter().collect();
        for (class, item) in std::mem::take(&mut self.sent) {
            if !gone.contains(&item) {
                self.plan.shelf.entry(class).or_default().push_back(item);
            }
        }
    }

    fn drop_place(&self, furni: &PresetFurni) -> Place {
        if !is_stackable(&furni.class_name) {
            return self.target(furni);
        }
        let is_trigger = WiredKind::of(&furni.class_name) == Some(WiredKind::Trigger);
        let (x, y) = if is_trigger { self.yard.triggers } else { self.yard.pile };
        let (size, target) = (self.plan.kinds.size(&furni.class_name), self.target(furni));
        // A large one can be out of the floor there. A stacking tile has to be on level floor too.
        let is_on_floor = |place: Place| {
            let (width, length) = turned(size, place.direction);
            let mut floor = (place.x..place.x + width).flat_map(|x| (place.y..place.y + length).map(move |y| (x, y)));
            floor.all(|(x, y)| self.look.height(x, y).is_some()) && (!is_stack_tile(&furni.class_name) || self.look.is_level((place.x, place.y), (width, length)))
        };
        let pile = Place { x, y, direction: 0 };
        if !is_on_floor(pile) && is_on_floor(target) { target } else { pile }
    }

    /// The class to place for a furni, which can be another one that the player chose for it.
    fn class_for<'a>(&'a self, furni: &'a PresetFurni) -> &'a str {
        match self.plan.post_config.get(furni.id) {
            Some(FurniOverride::SubstituteClass(other)) => other,
            _ => &furni.class_name,
        }
    }

    /// The blocks that the hotel does not give are placed from now on as the ones that can be painted.
    fn swap_refused(&mut self, lost: &HashSet<i32>, is_asked_twice: bool) {
        let preset = self.plan.preset.clone();
        let mut classes: BTreeMap<String, (usize, bool)> = BTreeMap::new();
        for furni in &preset.furni {
            let (count, has_come) = classes.entry(self.class_for(furni).to_owned()).or_default();
            *count += usize::from(lost.contains(&furni.id));
            *has_come |= self.real.contains_key(&furni.id);
        }
        for (class, (count, has_come)) in classes {
            let is_refused = count > 0 && (is_asked_twice || (count >= SURELY_REFUSED && !has_come));
            if !is_refused || !self.plan.source.uses_club() || self.swaps.contains_key(&class) {
                continue;
            }
            let other = recolorable(&class).and_then(|class| self.kind(&class)).filter(|kind| kind.is_lent);
            let colour = self.kind(&class).filter(|kind| kind.is_lent).and_then(|kind| kind.colour);
            let Some(swap) = other.map(|kind| kind.class.clone()).zip(colour) else { continue };
            self.note(Weight::Trouble, format!("The hotel does not give it, so the recolourable one is used: {}", self.name(&class)));
            self.swaps.insert(class, swap);
        }
    }

    async fn place_again(&mut self, expected: &mut Expected) -> Result<(), String> {
        let preset = self.plan.preset.clone();
        for round in 0..ROUNDS {
            let lost: HashSet<i32> = expected.values().flatten().copied().collect();
            if lost.is_empty() {
                break;
            }
            let swaps = self.swaps.len();
            self.swap_refused(&lost, round > 0);
            // It said no to all of them twice, and there is nothing else to place for them.
            if round > 0 && self.is_denied(expected) && self.swaps.len() == swaps {
                break;
            }
            expected.clear();
            self.denied = 0;
            self.take_back();
            let count = lost.len();
            self.note(Weight::Title, format!("Trying again {count} furni that the hotel did not place"));
            // Perhaps the others were asked for too fast.
            if preset.furni.iter().any(|furni| lost.contains(&furni.id) && !self.swaps.contains_key(self.class_for(furni))) {
                self.slower_ms = SLOWEST_MS;
            }
            for furni in preset.furni.iter().filter(|furni| lost.contains(&furni.id)) {
                if self.counts.is_full {
                    break;
                }
                self.drop_one(furni, self.drop_place(furni), expected).await?;
            }
            self.meet_the_last(expected).await;
            if self.takes_no_more() {
                break;
            }
        }
        Ok(())
    }

    fn takes_no_more(&self) -> bool {
        self.counts.is_full || self.counts.is_refused
    }

    /// Puts on the shelf the next furni of this class of a large inventory.
    async fn fetch(&mut self, class: &str) {
        let is_lent = self.kind(class).is_some_and(|kind| kind.is_lent);
        let is_wanted = match self.plan.source {
            Source::InventoryFirst | Source::OnlyInventory => true,
            Source::ClubFirst => !is_lent,
            Source::OnlyClub => false,
        };
        if !self.plan.asks_inventory || !is_wanted || self.plan.shelf.get(class).is_some_and(|items| !items.is_empty()) {
            return;
        }
        let end = self.hand.now() + LEAVES_MS;
        while let Some(item) = self.hand.first_owned(class).await {
            // Until the hotel takes away the one before, that one is still the first.
            if self.hand.now() >= end || !self.sent.iter().any(|(_, sent)| *sent == item) {
                self.plan.shelf.entry(class.to_owned()).or_default().push_back(item);
                break;
            }
            self.hand.sleep(LOOK_AGAIN_MS).await;
        }
    }

    async fn drop_one(&mut self, furni: &PresetFurni, place: Place, expected: &mut Expected) -> Result<(), String> {
        // Check per-furni Post-Config override first.
        let effective_class: String = match self.plan.post_config.get(furni.id).cloned() {
            Some(FurniOverride::Skip) => {
                self.note(Weight::Detail, format!("Skipped by Post-Config: {}", furni.name));
                return Ok(());
            }
            Some(FurniOverride::ReuseExisting(live_id)) => {
                if self.look.furni.contains_key(&live_id) {
                    self.real.insert(furni.id, live_id);
                    self.counts.reused_in_room += 1;
                    if let Some(colour) = self.plan.preset.colour_of(furni.id) {
                        self.colours.insert(furni.id, colour);
                    }
                    self.note(Weight::Line, format!("Reusing room furni ({live_id}) for {}", furni.name));
                    return Ok(());
                }
                self.note(Weight::Trouble, format!("Bound room furni ({live_id}) not found for {}", furni.name));
                furni.class_name.clone()
            }
            Some(FurniOverride::SubstituteClass(other)) => other,
            None => furni.class_name.clone(),
        };
        let class = effective_class.as_str();
        // Reuse a free matching furni already in the room when `use_room_furni` is enabled.
        if let Some(live_id) = self.room_pool.get_mut(class).and_then(VecDeque::pop_front) {
            self.real.insert(furni.id, live_id);
            self.counts.reused_in_room += 1;
            if let Some(colour) = self.plan.preset.colour_of(furni.id) {
                self.colours.insert(furni.id, colour);
            }
            self.note(Weight::Line, format!("Reusing from the room ({live_id}): {}", self.name(class)));
            return Ok(());
        }
        let (kind, name) = (self.kind(class).cloned(), self.name(class));
        self.fetch(class).await;
        let source = self.plan.source;
        let supplied = kind.and_then(|kind| {
            let found = supply(source, kind.is_lent, self.plan.shelf.get_mut(class))?;
            Some((kind.class, found))
        });
        let Some((kind, found)) = supplied else {
            self.note(Weight::Trouble, format!("Missing, there is none left: {name}"));
            let is_allowed = self.plan.skips_missing;
            return if is_allowed { Ok(()) } else { Err(format!("Stopped: there is no \"{name}\" left to place.")) };
        };
        let Place { x, y, .. } = place;
        let mut asked = class.to_owned();
        match found {
            Supply::Owned(item) => {
                self.note(Weight::Line, format!("Dropping from the inventory at {x}, {y}: {name}"));
                self.hand.send(Order::PlaceOwned { item, place });
                self.sent.push((class.to_owned(), item));
            }
            Supply::Lent => {
                self.note(Weight::Line, format!("Dropping from Builders Club at {x}, {y}: {name}"));
                let (kind, colour) = match self.swaps.get(class) {
                    Some((other, colour)) => (other.clone(), Some(*colour)),
                    None => (kind, self.plan.preset.colour_of(furni.id)),
                };
                self.colours.extend(colour.map(|colour| (furni.id, colour)));
                asked = kind.to_string();
                self.hand.send(Order::PlaceLent { class: kind, place, colour });
            }
        }
        expected.entry((x, y, asked)).or_default().push_back(furni.id);
        let usual = if matches!(found, Supply::Lent) { AFTER_LENT_MS } else { AFTER_OWNED_MS };
        self.hand.sleep(self.plan.pace.placing.map_or(usual, f64::from) + self.slower_ms).await;
        self.meet(expected);
        self.calm_down().await;
        Ok(())
    }

    /// Of the furni of one kind just placed on the pile, gives each furni of the preset the one that already has the states it
    /// needs, so that fewer states have to change: the state of some, as a dice far from the player, cannot be chosen at all.
    /// Painted ones are left, as their colour comes with them.
    pub async fn match_states(&mut self) {
        let preset = self.plan.preset.clone();
        let mut wanted: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
        for furni in &preset.furni {
            let is_painted = preset.colour_of(furni.id).is_some() || self.colours.contains_key(&furni.id);
            let is_free = self.fresh.contains(&furni.id) && is_stackable(&furni.class_name) && !is_painted;
            if is_free {
                wanted.insert(furni.id, wanted_state(furni.state.as_deref()).into_iter().collect());
            }
        }
        for binding in &preset.bindings {
            if let (Some(states), Some(state)) = (wanted.get_mut(&binding.furni_id), wanted_state(binding.state.as_deref())) {
                states.push(state);
            }
        }
        let mut kinds: BTreeMap<String, Vec<(i32, i32, i32)>> = BTreeMap::new();
        for (id, states) in &wanted {
            let Some(seen) = self.real.get(id).and_then(|real| Some((*real, self.seen(*real)?))) else { continue };
            if let (false, Some(state)) = (states.is_empty(), seen.1.state) {
                kinds.entry(seen.1.class.to_string()).or_default().push((*id, seen.0, state));
            }
        }
        let score = |id: i32, state: i32| wanted[&id].iter().filter(|wanted| **wanted == state).count();
        let mut chosen = 0;
        for (index, group) in kinds.values().filter(|group| (2..=MATCHED_AT_ONCE).contains(&group.len())).enumerate() {
            if index % KINDS_AT_ONCE == KINDS_AT_ONCE - 1 {
                self.hand.rest().await;
            }
            let given = best_states(group, score);
            let before: usize = group.iter().map(|(id, _, state)| score(*id, *state)).sum();
            let after: usize = group.iter().zip(&given).map(|((id, ..), other)| score(*id, group[*other].2)).sum();
            if after > before {
                for ((id, real, _), other) in group.iter().zip(&given) {
                    if group[*other].1 != *real {
                        self.real.insert(*id, group[*other].1);
                        chosen += 1;
                    }
                }
            }
        }
        if chosen > 0 {
            self.note(Weight::Detail, format!("{chosen} furni are chosen for the state they already have"));
        }
    }

    pub async fn place_all(&mut self) -> Result<(), String> {
        let preset = self.plan.preset.clone();
        let mut expected = Expected::default();
        let (loose, fixed): (Vec<_>, Vec<_>) = preset.furni.iter().partition(|furni| is_stackable(&furni.class_name));
        let count = preset.furni.len();
        self.note(Weight::Title, format!("Placing {count} furni. {} of them go straight to their place", fixed.len()));
        for (index, furni) in fixed.iter().enumerate() {
            if self.takes_no_more() {
                break;
            }
            if index % 64 == 63 {
                self.hand.rest().await;
            }
            self.hand.say(format!("Placing the furni: {} of {count}", index + 1));
            self.hand.go(Stage::Placing, index + 1, count);
            self.drop_one(furni, self.drop_place(furni), &mut expected).await?;
        }
        let (x, y) = self.yard.pile;
        let _ = self.put_tile(0, Place { x, y, direction: 0 }).await;
        self.refused = 0;
        for (index, furni) in loose.iter().enumerate() {
            if self.takes_no_more() {
                break;
            }
            if index % 64 == 63 {
                self.hand.rest().await;
            }
            let done = fixed.len() + index + 1;
            self.hand.say(format!("Placing the furni: {done} of {count}"));
            self.hand.go(Stage::Placing, done, count);
            self.drop_one(furni, self.drop_place(furni), &mut expected).await?;
            self.counts.is_refused = self.refused >= MOST_REFUSED;
        }
        self.meet_the_last(&mut expected).await;
        if !self.takes_no_more() {
            self.place_again(&mut expected).await?;
        }
        let is_swapped = |furni: &&PresetFurni| self.swaps.contains_key(self.class_for(furni)) && self.colours.contains_key(&furni.id);
        self.counts.swapped = preset.furni.iter().filter(is_swapped).filter(|furni| self.real.contains_key(&furni.id)).count();
        self.finish_placing(&expected)?;
        self.refresh().await;
        let own = |furni: &PresetFurni| {
            let (id, size) = (*self.real.get(&furni.id)?, self.plan.kinds.size(&furni.class_name));
            Some(OtherTile::new(id, size))
        };
        let own: Vec<_> = preset.furni.iter().filter(|furni| is_stack_tile(&furni.class_name)).filter_map(own).collect();
        // One of the room can be one of the preset now.
        self.others.retain(|other| !own.iter().any(|own| own.id == other.id));
        self.others.extend(own);
        Ok(())
    }

    /// The names of what was asked for and never came, with how many when there are several.
    fn names_of(&self, expected: &Expected) -> Vec<String> {
        let lost: HashSet<i32> = expected.values().flatten().copied().collect();
        let mut classes: BTreeMap<&str, usize> = BTreeMap::new();
        for furni in self.plan.preset.furni.iter().filter(|furni| lost.contains(&furni.id)) {
            *classes.entry(&furni.class_name).or_default() += 1;
        }
        let named = |(class, count): (&str, usize)| match count {
            1 => self.name(class),
            _ => format!("{} x{count}", self.name(class)),
        };
        classes.into_iter().take(MOST_TOLD).map(named).collect()
    }

    fn finish_placing(&mut self, expected: &Expected) -> Result<(), String> {
        let (placed, count, lost) = (self.real.len(), self.plan.preset.furni.len(), count(expected));
        self.counts.never_came = self.names_of(expected);
        self.note(Weight::Line, format!("{placed} of {count} furni are in the room"));
        if self.takes_no_more() {
            let (told, stopped) = if self.counts.is_full {
                (
                    "The room is full, no more furni are placed",
                    format!("Stopped: the room is full. {placed} of {count} furni were placed and stay in the room."),
                )
            } else {
                (
                    "The hotel keeps refusing the furni, no more are placed",
                    format!("Stopped: the hotel keeps refusing the furni. {placed} of {count} furni were placed and stay in the room."),
                )
            };
            self.note(Weight::Trouble, told);
            if !self.plan.skips_missing {
                return Err(stopped);
            }
        }
        if lost > 0 {
            let names = self.counts.never_came.join(", ");
            self.note(Weight::Trouble, format!("{lost} furni were asked for and never came: {names}"));
            if !self.plan.skips_missing {
                return Err(format!("Stopped: the hotel did not place {lost} furni. Those already placed stay in the room."));
            }
        }
        if placed < count && self.plan.sets_wired {
            let affected: usize = WiredKind::ALL
                .into_iter()
                .flat_map(|kind| self.plan.preset.wired.of(kind))
                .filter(|wired| {
                    self.real.contains_key(&wired.wired_id)
                        && wired.items.iter().chain(&wired.second_items).any(|id| self.chosen(*id).is_none())
                })
                .count();
            if affected > 0 {
                self.note(
                    Weight::Trouble,
                    format!("{affected} wired reference missing furni and will be incomplete"),
                );
            }
        }
        Ok(())
    }

    /// The furni of the room that do not have their colour.
    async fn unpainted(&self, painted: &[(i32, [u8; 3])]) -> Vec<(i32, [u8; 3])> {
        let mut unpainted = Vec::new();
        for some in painted.chunks(PAINTED_AT_ONCE) {
            let dress = self.hand.look_at_dress(some.iter().map(|(id, _)| *id).collect()).await;
            unpainted.extend(some.iter().filter(|(id, colour)| dress.get(id) != Some(&Dress::Colour(*colour))));
        }
        unpainted
    }

    /// The client leaves out the colour of a block when it does not have its pictures yet, so it is painted later.
    pub async fn paint_all(&mut self) {
        let mut painted: Vec<_> = self.colours.iter().filter_map(|(furni, colour)| Some((*self.real.get(furni)?, *colour))).collect();
        painted.sort_unstable();
        let unpainted = self.unpainted(&painted).await;
        if unpainted.is_empty() {
            return;
        }
        self.note(Weight::Line, format!("Painting {} blocks", unpainted.len()));
        self.hand.say("Painting the blocks");
        for (id, colour) in &unpainted {
            self.hand.send(Order::Paint { id: *id, colour: *colour });
            self.hand.sleep(self.plan.pace.moving.into()).await;
        }
        self.hand.sleep(PAINTING_MS).await;
        let left = self.unpainted(&unpainted).await.len();
        if left > 0 {
            self.note(Weight::Trouble, format!("{left} blocks have another colour"));
        }
    }

    pub async fn set_backgrounds(&self) {
        for ads in &self.plan.preset.ads_backgrounds {
            let Some(&id) = self.real.get(&ads.furni_id) else { continue };
            self.hand.say("Setting the backgrounds");
            self.note(Weight::Line, format!("Setting the background {id}"));
            let values = [("imageUrl", &ads.image_url), ("offsetX", &ads.offset_x), ("offsetY", &ads.offset_y), ("offsetZ", &ads.offset_z)];
            let values = values.map(|(key, value)| (key.to_owned(), value.clone())).to_vec();
            self.hand.send(Order::SetBackground { id, values });
            self.hand.sleep(self.plan.pace.moving.into()).await;
        }
    }
}

/// For each furni of the preset in `group`, the index of the one of the room it takes: first those that have most of the
/// states it needs, each keeping its own one when it is as good, then the others in order.
fn best_states(group: &[(i32, i32, i32)], score: impl Fn(i32, i32) -> usize) -> Vec<usize> {
    let count = group.len();
    let mut pairs = Vec::new();
    for (one, (id, ..)) in group.iter().enumerate() {
        for (other, (.., state)) in group.iter().enumerate() {
            let points = score(*id, *state);
            if points > 0 {
                pairs.push((points, one == other, one, other));
            }
        }
    }
    pairs.sort_by_key(|&(points, is_own, ..)| std::cmp::Reverse((points, is_own)));
    let (mut given, mut taken) = (vec![None; count], vec![false; count]);
    for (_, _, one, other) in pairs {
        if given[one].is_none() && !taken[other] {
            (given[one], taken[other]) = (Some(other), true);
        }
    }
    for one in 0..count {
        if given[one].is_none() && !taken[one] {
            (given[one], taken[one]) = (Some(one), true);
        }
    }
    let mut left = (0..count).filter(|other| !taken[*other]).collect::<Vec<_>>().into_iter();
    given.into_iter().map(|other| other.or_else(|| left.next()).unwrap_or_default()).collect()
}
