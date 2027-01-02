use std::collections::HashMap;

use super::builder::{Builder, STACK_DELAY_MIN_MS, is_roller, is_stackable};
use super::stacking;
use crate::format::PresetFurni;
use crate::look::{Place, RoomFurni};
use crate::progress::Stage;
use crate::script::{Order, Weight};
use crate::special::is_area_hide;
use crate::wired::WiredKind;

/// How many lines of the log are written before the client goes on.
const LINES_AT_ONCE: usize = 40;
const POLL_MS: f64 = 40.0;
const SETTLING_MS: f64 = 800.0;
const TURN_MS: f64 = 1_000.0;
const PLACE_CONFIRM_MS: f64 = 450.0;
const STATE_CONFIRM_MS: f64 = 600.0;
const STATE_FAST_MS: f64 = 120.0;
const STATE_MISS_LIMIT: usize = 15;
const MOST_TURNS: usize = 20;
/// How far from its height a furni still counts as placed. The hotel rounds to a hundredth.
pub const HEIGHT_SLACK: f64 = 0.015;
const MAX_VERIFY_PASSES: u32 = 4;

pub(super) fn wanted_state(state: Option<&str>) -> Option<i32> {
    state?.trim().parse().ok()
}

/// Where a furni is turned by hand when the wired cannot set its state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turning {
    /// Away from the pile, for one that is moved to its place afterwards.
    Aside,
    /// Where it is, for one that has to stay there, such as one posed for a wired snapshot.
    InPlace,
}

/// Whether a furni changed its state when it was asked to, or nothing changed it at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Turned {
    Yes,
    Never,
}

/// How a furni is or should be, as the log says it: its tile, its height, its direction and its state.
fn told(place: Place, height: f64, state: Option<&str>) -> (String, String, i32, String) {
    let Place { x, y, direction } = place;
    (format!("{x}, {y}"), format!("{height:.2}"), direction, state.unwrap_or("-").to_owned())
}

impl Builder {
    /// Sets a furni's state using wired variable `-110` when allowed, confirms live application,
    /// and falls back to `UseFurniture` cycling if `-110` did not change the state.
    pub async fn set_state_verified(&mut self, id: i32, state: Option<&str>, var_state_misses: &mut usize) {
        self.change_state(id, state, var_state_misses, Turning::Aside).await;
    }

    /// Sets the state of a furni that must stay where it is, and says whether it has it now.
    pub async fn set_state_in_place(&mut self, id: i32, state: Option<&str>) -> bool {
        let mut misses = 0;
        self.change_state(id, state, &mut misses, Turning::InPlace).await;
        self.has_state(id, state)
    }

    /// Whether a furni has this state, as the hotel says it. With no state wanted, or one the hotel does not tell, it has it.
    pub fn has_state(&self, id: i32, state: Option<&str>) -> bool {
        let now = self.seen(id).and_then(|furni| furni.state);
        wanted_state(state).is_none_or(|wanted| now.is_none_or(|now| now == wanted))
    }

    async fn change_state(&mut self, id: i32, state: Option<&str>, var_state_misses: &mut usize, turning: Turning) {
        let Some(state) = wanted_state(state) else { return };
        let known = self.seen(id).and_then(|furni| furni.state).or_else(|| self.states.get(&id).copied());
        if known == Some(state) {
            self.states.insert(id, state);
            return;
        }
        if self.stuck.contains(&id) {
            return;
        }
        if self.try_state(id, state, var_state_misses, turning).await == Turned::Never && !self.turnable.contains(&id) {
            self.stuck.insert(id);
        }
    }

    async fn try_state(&mut self, id: i32, state: i32, var_state_misses: &mut usize, turning: Turning) -> Turned {
        let known = self.seen(id).and_then(|furni| furni.state).or_else(|| self.states.get(&id).copied());
        if self.plan.may_wire {
            self.throttle_wired_var().await;
            self.hand.send(Order::SetState { id, state });
            let wait = if *var_state_misses >= STATE_MISS_LIMIT { STATE_FAST_MS } else { STATE_CONFIRM_MS };
            let end = self.hand.now() + wait;
            let mut confirmed = false;
            loop {
                self.refresh_one(id).await;
                if self.seen(id).and_then(|furni| furni.state) == Some(state) {
                    confirmed = true;
                    break;
                }
                if self.hand.now() >= end {
                    break;
                }
                self.hand.sleep(POLL_MS).await;
            }
            if confirmed {
                *var_state_misses = 0;
                self.states.insert(id, state);
                self.turnable.insert(id);
                return Turned::Yes;
            }
            *var_state_misses += 1;
            if self.seen(id).and_then(|furni| furni.state).is_some() {
                return self.turn_by_hand(id, state, turning).await;
            }
        } else if known.is_some() {
            return self.turn_by_hand(id, state, turning).await;
        }
        Turned::Yes
    }

    pub async fn set_state(&mut self, id: i32, state: Option<&str>) {
        let mut misses = 0;
        self.set_state_verified(id, state, &mut misses).await;
    }

    /// Cycles a furni with `UseFurniture` until it reaches `state`, away from the main pile unless it has to stay.
    async fn turn_by_hand(&mut self, id: i32, state: i32, turning: Turning) -> Turned {
        let original = self.seen(id).map(|furni| furni.place);
        let (x, y) = self.yard.aside;
        let moved_aside = turning == Turning::Aside && original.is_some_and(|p| (p.x, p.y) != (x, y));
        if moved_aside {
            self.put(id, Place { x, y, direction: 0 }).await;
        }
        let mut turned = Turned::Yes;
        for turn in 0..MOST_TURNS {
            self.refresh_one(id).await;
            let before = self.seen(id).and_then(|furni| furni.state);
            if before.is_none() || before == Some(state) {
                if before == Some(state) {
                    self.states.insert(id, state);
                }
                break;
            }
            self.hand.send(Order::Use(id));
            self.hand.sleep(self.plan.pace.moving.into()).await;
            let end = self.hand.now() + TURN_MS;
            while self.hand.now() < end && self.seen(id).and_then(|furni| furni.state) == before {
                self.hand.sleep(POLL_MS).await;
                self.refresh_one(id).await;
            }
            if self.seen(id).and_then(|furni| furni.state) == before {
                if turn == 0 {
                    turned = Turned::Never;
                }
                break;
            }
            self.turnable.insert(id);
        }
        turned
    }

    fn wanted(&self, furni: &PresetFurni) -> (String, String, i32, String) {
        let height = f64::from(self.altitude(furni.location.z)) / 100.0;
        told(self.target(furni), height, furni.state.as_deref())
    }

    pub(super) async fn settle(&mut self, id: i32, furni: &PresetFurni) {
        let title = self.title(&furni.class_name, id);
        let (tile, height, direction, state) = self.wanted(furni);
        self.note(Weight::Line, format!("Moving to {tile} at height {height}, direction {direction}, state {state}: {title}"));
        if !is_area_hide(&furni.class_name) {
            self.set_state(id, furni.state.as_deref()).await;
        }
        let _ = self.place_furni(id, furni).await;
    }

    /// Moves one stackable furni using a stacking tile and confirms live placement (`x, y, dir, z`),
    /// adapting `stack_tile_delay_ms` and retrying once on miss.
    async fn place_furni(&mut self, id: i32, furni: &PresetFurni) -> bool {
        let target = self.target(furni);
        let altitude = self.altitude(furni.location.z);
        for attempt in 0..2 {
            if !self.put_stacked(id, target, Some(altitude)).await {
                if !self.has_used_tile() {
                    return false;
                }
                // That stacking tile does not go there, so the next try is with another one.
                self.doubt_tiles(id).await;
                continue;
            }
            let end = self.hand.now() + PLACE_CONFIRM_MS;
            loop {
                self.refresh_one(id).await;
                if self.seen(id).is_some_and(|seen| self.is_placed(furni, seen)) {
                    if attempt == 0 {
                        let min_delay = f64::from(self.plan.pace.moving).max(STACK_DELAY_MIN_MS);
                        self.stack_tile_delay_ms = (self.stack_tile_delay_ms * 0.9).max(min_delay);
                    }
                    self.hand.arrived(furni.id);
                    self.settled.insert(id);
                    return true;
                }
                if self.hand.now() >= end {
                    break;
                }
                self.hand.sleep(POLL_MS).await;
            }
            self.doubt_tiles(id).await;
        }
        false
    }

    fn warn_of(&self, id: i32, furni: &PresetFurni) {
        let (its_tile, its_height, its_direction, its_state) = self.wanted(furni);
        let title = self.title(&furni.class_name, id);
        let Some(seen) = self.seen(id) else {
            self.note(
                Weight::Trouble,
                format!(
                    "Not in its place: unseen. It should be {its_tile} at height {its_height}, direction {its_direction}, state {its_state}: {title}"
                ),
            );
            return;
        };
        let state = seen.state.map(|state| state.to_string());
        let (tile, height, direction, state) = told(seen.place, seen.z, state.as_deref());
        self.note(
            Weight::Trouble,
            format!(
                "Not in its place: {tile} at height {height}, direction {direction}, state {state}. It should be {its_tile} at height {its_height}, direction {its_direction}, state {its_state}: {title}"
            ),
        );
    }

    fn is_placed(&self, furni: &PresetFurni, seen: &RoomFurni) -> bool {
        seen.place == self.target(furni) && !self.is_uneven(furni, seen)
    }

    fn is_uneven(&self, furni: &PresetFurni, seen: &RoomFurni) -> bool {
        let height = f64::from(self.altitude(furni.location.z)) / 100.0;
        (seen.z - height).abs() > HEIGHT_SLACK
    }

    fn is_misplaced(&self, id: i32, furni: &PresetFurni) -> bool {
        match self.seen(id) {
            None => true,
            Some(seen) => {
                if seen.place != self.target(furni) {
                    return true;
                }
                (is_stackable(&furni.class_name) || self.plan.may_wire) && self.is_uneven(furni, seen)
            }
        }
    }

    /// Says which of these are where they should.
    fn tell_arrived(&mut self, all: &[(i32, &PresetFurni)]) {
        let right: Vec<_> = all.iter().filter(|(id, furni)| !self.is_misplaced(*id, furni)).collect();
        right.iter().for_each(|(_, furni)| self.hand.arrived(furni.id));
        self.settled.extend(right.iter().map(|(id, _)| *id));
    }

    /// Whether the wired of the preset have already taken a furni from its place, where it was. It is not put there again, as they would
    /// take it away again.
    fn is_carried(&self, id: i32) -> bool {
        self.is_live && self.settled.contains(&id) && self.carried.contains(&id)
    }

    async fn warn_of_all(&self, wrong: &[(i32, &PresetFurni)]) {
        for some in wrong.chunks(LINES_AT_ONCE) {
            some.iter().for_each(|(id, furni)| self.warn_of(*id, furni));
            if some.len() == LINES_AT_ONCE {
                self.hand.rest().await;
            }
        }
    }

    /// Dedicated state pass before moving furni to final stacks.
    async fn set_all_states(&mut self, all: &[(i32, &PresetFurni)]) {
        let stateful: Vec<(i32, &PresetFurni)> = all
            .iter()
            .copied()
            .filter(|(_, furni)| !is_area_hide(&furni.class_name) && wanted_state(furni.state.as_deref()).is_some())
            .collect();
        if stateful.is_empty() {
            return;
        }
        let mut misses = 0;
        let total = stateful.len();
        for (index, &(id, furni)) in stateful.iter().enumerate() {
            if index % 32 == 31 {
                self.hand.rest().await;
            }
            self.hand.go(Stage::States, index + 1, total);
            let wanted = wanted_state(furni.state.as_deref());
            if self.seen(id).and_then(|s| s.state) == wanted {
                if let Some(state) = wanted {
                    self.states.insert(id, state);
                }
                continue;
            }
            self.hand.say(format!("Setting states: {} of {total}", index + 1));
            self.set_state_verified(id, furni.state.as_deref(), &mut misses).await;
        }
    }

    /// Verifies placement and height of `items`.
    /// When `use_stack_tile_first` is true, pass 1 retries with the stacking tile;
    /// subsequent passes (or all passes when `use_stack_tile_first` is false) snap exact position/altitude via `-120..-123`.
    async fn verify_floor_placement(&mut self, items: &[(i32, &PresetFurni)], use_stack_tile_first: bool, max_passes: u32) {
        if items.is_empty() || max_passes == 0 {
            return;
        }
        let passes = max_passes.min(MAX_VERIFY_PASSES);
        for pass in 1..=passes {
            self.hand.sleep(SETTLING_MS).await;
            self.refresh().await;
            self.tell_arrived(items);
            let is_wrong = |&(id, furni): &(i32, &PresetFurni)| self.is_misplaced(id, furni) && !self.is_carried(id);
            let wrong: Vec<_> = items.iter().copied().filter(is_wrong).collect();
            let count = wrong.len();
            self.note(Weight::Title, format!("Check {pass}: {count} furni are not as they should"));
            self.warn_of_all(&wrong).await;
            if wrong.is_empty() {
                break;
            }
            let use_wired = self.plan.may_wire && (!use_stack_tile_first || pass > 1);
            if use_wired {
                for (index, &(id, furni)) in wrong.iter().enumerate() {
                    self.hand.say(format!("Checking the places: {} of {count}", index + 1));
                    let target = self.target(furni);
                    let altitude = self.altitude(furni.location.z);
                    let move_xy = self.seen(id).is_none_or(|seen| seen.place != target);
                    self.set_coords_by_wired(id, target, altitude, move_xy).await;
                }
            } else {
                self.forget_tiles();
                self.is_checking = true;
                for (index, &(id, furni)) in wrong.iter().enumerate() {
                    self.hand.say(format!("Checking the places: {} of {count}", index + 1));
                    if is_stackable(&furni.class_name) {
                        let _ = self.place_furni(id, furni).await;
                    } else {
                        let target = self.target(furni);
                        self.put(id, target).await;
                    }
                }
                // What comes after is seen in its place anyway, so it does not wait for the stacking tiles.
                self.is_checking = false;
            }
        }
    }

    /// Moves all placed floor furni to their final places in the order of G-Presets:
    /// states first -> unstackables/rollers -> non-triggers (drop-tile targets last) -> verify -> triggers -> verify.
    pub async fn move_all(&mut self) {
        let preset = self.plan.preset.clone();
        self.refresh().await;

        let all_placed: Vec<(i32, &PresetFurni)> = preset
            .furni
            .iter()
            .filter_map(|furni| Some((*self.real.get(&furni.id)?, furni)))
            .collect();

        // 1. Dedicated state pass before stacking furni on top of each other.
        self.set_all_states(&all_placed).await;

        // 2. Partition floor items: fixed (unstackables/rollers), preset stack tiles, triggers, and regular stackables.
        let mut fixed = Vec::new();
        let mut triggers = Vec::new();
        let mut regular = Vec::new();
        let mut drop_targets = Vec::new();
        let mut max_z_by_tile: HashMap<(i32, i32), f64> = HashMap::new();
        for &(id, furni) in &all_placed {
            let target = self.target(furni);
            let entry = max_z_by_tile.entry((target.x, target.y)).or_insert(f64::NEG_INFINITY);
            if furni.location.z > *entry {
                *entry = furni.location.z;
            }
            if !is_stackable(&furni.class_name) {
                fixed.push((id, furni));
            } else if stacking::is_stack_tile(&furni.class_name) {
                // Preset's own stacking tiles are positioned AFTER helper stacking tiles return home.
            } else if WiredKind::of(&furni.class_name) == Some(WiredKind::Trigger) {
                triggers.push((id, furni));
            } else if (target.x, target.y) == self.yard.pile || (target.x, target.y) == self.yard.triggers {
                // Move items targeting the drop pile last, once the pile has drained.
                drop_targets.push((id, furni));
            } else {
                regular.push((id, furni));
            }
        }
        regular.extend(drop_targets);

        // 3. Position and lift unstackables/rollers.
        let mut parked_rollers: Vec<(i32, i32)> = Vec::new();
        for &(id, furni) in &fixed {
            let target = self.target(furni);
            if self.seen(id).is_some_and(|seen| seen.place != target) {
                self.put(id, target).await;
            }
            self.hand.arrived(furni.id);
            if self.plan.may_wire {
                let target_alt = self.altitude(furni.location.z);
                let floor_alt = self.look.height(target.x, target.y).unwrap_or(self.base) * 100;
                if is_roller(&furni.class_name) {
                    let top_z = max_z_by_tile.get(&(target.x, target.y)).copied().unwrap_or(furni.location.z);
                    if top_z > furni.location.z + HEIGHT_SLACK {
                        let park_alt = self.altitude(top_z + 1.0);
                        self.send_wired_var(id, "-123", park_alt, false).await;
                        parked_rollers.push((id, target_alt));
                        continue;
                    }
                }
                if target_alt != floor_alt {
                    self.send_wired_var(id, "-123", target_alt, false).await;
                }
            }
        }

        // 4. Move non-trigger stackables with confirmation & retry.
        let total_to_move = regular.len() + triggers.len();
        self.note(Weight::Title, format!("Moving {total_to_move} furni to their places"));
        self.forget_tiles();
        for (index, &(id, furni)) in regular.iter().enumerate() {
            let title = self.title(&furni.class_name, id);
            let (tile, height, direction, state) = self.wanted(furni);
            self.note(Weight::Line, format!("Moving to {tile} at height {height}, direction {direction}, state {state}: {title}"));
            self.hand.say(format!("Moving the furni to their places: {} of {total_to_move}", index + 1));
            self.hand.go(Stage::Moving, index + 1, total_to_move);
            let _ = self.place_furni(id, furni).await;
        }

        // 5. Land parked rollers back to their exact saved altitude.
        for (id, target_alt) in parked_rollers {
            self.send_wired_var(id, "-123", target_alt, false).await;
        }

        // 6. Verify non-triggers before moving triggers.
        if self.plan.checks > 0 && (!regular.is_empty() || !fixed.is_empty()) {
            let mut non_triggers = regular.clone();
            non_triggers.extend(fixed.iter().copied());
            let passes = if self.plan.may_wire { self.plan.checks.max(2) } else { self.plan.checks };
            self.verify_floor_placement(&non_triggers, true, passes).await;
        }

        // 7. Move triggers now that all non-triggers are verified.
        self.is_live = true;
        for (offset, &(id, furni)) in triggers.iter().enumerate() {
            let number = regular.len() + offset + 1;
            let title = self.title(&furni.class_name, id);
            let (tile, height, direction, state) = self.wanted(furni);
            self.note(Weight::Line, format!("Moving to {tile} at height {height}, direction {direction}, state {state}: {title}"));
            self.hand.say(format!("Moving the furni to their places: {number} of {total_to_move}"));
            self.hand.go(Stage::Moving, number, total_to_move);
            let _ = self.place_furni(id, furni).await;
        }

        // 8. Verify triggers while helper stack tiles are still active.
        if self.plan.checks > 0 && !triggers.is_empty() {
            let passes = if self.plan.may_wire { self.plan.checks.max(2) } else { self.plan.checks };
            self.verify_floor_placement(&triggers, true, passes).await;
        }
    }

    async fn place_own_tile(&mut self, id: i32, furni: &PresetFurni) {
        self.put(id, self.target(furni)).await;
        self.leave_at(id, self.altitude(furni.location.z)).await;
    }

    /// Returns helper stacking tiles home, places preset's own stacking tiles (`tile_stackmagic*`),
    /// and runs a final `-120..-123` height/position check across all floor furni.
    pub async fn finish_helper_tiles_and_place_preset_tiles(&mut self) {
        self.return_tiles().await;

        let preset = self.plan.preset.clone();
        let preset_tiles: Vec<(i32, &PresetFurni)> = preset
            .furni
            .iter()
            .filter(|furni| stacking::is_stack_tile(&furni.class_name))
            .filter_map(|furni| Some((*self.real.get(&furni.id)?, furni)))
            .collect();
        if !preset_tiles.is_empty() {
            self.note(Weight::Title, format!("Placing {} preset stacking tiles", preset_tiles.len()));
            self.counts.own_tiles = preset_tiles.iter().map(|(_, furni)| self.target(furni)).map(|place| (place.x, place.y)).collect();
            for (index, &(id, furni)) in preset_tiles.iter().enumerate() {
                self.hand.say(format!("Placing preset stacking tiles: {} of {}", index + 1, preset_tiles.len()));
                self.place_own_tile(id, furni).await;
                self.hand.arrived(furni.id);
            }
            // With the wired they are seen with all the others.
            for _ in 0..if self.plan.may_wire { 0 } else { self.plan.checks } {
                self.hand.sleep(SETTLING_MS).await;
                self.refresh().await;
                let wrong: Vec<_> = preset_tiles.iter().copied().filter(|(id, furni)| self.is_misplaced(*id, furni)).collect();
                if wrong.is_empty() {
                    break;
                }
                for (id, furni) in wrong {
                    self.place_own_tile(id, furni).await;
                }
            }
        }

        if self.plan.checks > 0 && self.plan.may_wire {
            let all: Vec<(i32, &PresetFurni)> = preset
                .furni
                .iter()
                .filter_map(|furni| Some((*self.real.get(&furni.id)?, furni)))
                .collect();
            self.hand.sleep(SETTLING_MS).await;
            self.refresh().await;
            self.tell_arrived(&all);
            let is_wrong = |&(id, furni): &(i32, &PresetFurni)| self.is_misplaced(id, furni) && !self.is_carried(id);
            let wrong: Vec<_> = all.iter().copied().filter(is_wrong).collect();
            if !wrong.is_empty() {
                self.verify_floor_placement(&wrong, false, self.plan.checks.max(2)).await;
            }
        }
    }

    /// Audits final furni positions and heights across all placed floor furni.
    pub async fn audit_final(&mut self) {
        self.hand.sleep(SETTLING_MS).await;
        self.refresh().await;
        let preset = self.plan.preset.clone();
        let all: Vec<(i32, &PresetFurni)> = preset
            .furni
            .iter()
            .filter_map(|furni| Some((*self.real.get(&furni.id)?, furni)))
            .collect();
        let (carried, all): (Vec<_>, Vec<_>) = all.into_iter().partition(|(id, furni)| self.is_carried(*id) && self.is_misplaced(*id, furni));
        let is_elsewhere = |(id, furni): &&(i32, &PresetFurni)| {
            self.seen(*id).is_none_or(|seen| seen.place != self.target(furni))
        };
        let elsewhere: Vec<_> = all.iter().filter(is_elsewhere).copied().collect();
        self.warn_of_all(&elsewhere).await;
        let is_uneven = |(id, furni): &&(i32, &PresetFurni)| {
            (is_stackable(&furni.class_name) || self.plan.may_wire)
                && self.seen(*id).is_some_and(|seen| seen.place == self.target(furni) && self.is_uneven(furni, seen))
        };
        let uneven: Vec<_> = all.iter().filter(is_uneven).copied().collect();
        self.warn_of_all(&uneven).await;
        (self.counts.misplaced, self.counts.uneven, self.counts.carried) = (elsewhere.len(), uneven.len(), carried.len());
    }
}
