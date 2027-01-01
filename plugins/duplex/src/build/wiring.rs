use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::moving::wanted_state;
use super::builder::{Builder, MAX_STACK_TILE_CM, STACK_DELAY_MIN_MS, is_stackable};
use crate::accents::repaired;
use crate::dialogs;
use crate::format::{Binding, WiredBox};
use crate::labels::Label;
use crate::look::Place;
use crate::memory;
use crate::progress::Stage;
use crate::room_copy::remap_wired_group;
use crate::script::{Heard, Order, Saved, Weight};
use crate::wired::{Extra, Named, ValidationError, WiredKind, WiredSettings};

const PATIENCE_MS: f64 = 5_000.0;
const SAVE_PATIENCE_MS: f64 = 3_500.0;
const OPEN_PATIENCE_MS: f64 = 2_500.0;
/// How long the answer about a wired can still take when the hotel says that it failed at something.
const AFTER_FAILURE_MS: f64 = 400.0;
const POSE_POLL_MS: f64 = 40.0;
const POSE_CONFIRM_MS: f64 = 450.0;
const POSE_WIRED_CONFIRM_MS: f64 = 600.0;
const POSE_HEIGHT_SLACK: f64 = 0.015;
/// How many times every bound furni is checked and put right again before a wired is saved.
const POSE_PASSES: usize = 3;
/// How many times a wired that remembers its furni wrong is saved again.
const RECALLS: usize = 2;
/// In hundredths of a tile.
const RECALL_SLACK: i32 = 2;
const SLOWER_MS: f64 = 50.0;
const SLOWEST_MS: f64 = 600.0;
/// The trigger of a context menu is refused while its items have no settings, so they go before the triggers.
const MENU_ITEM: &str = "wf_xtra_context_menu_item";
const ATTEMPTS: usize = 3;
const MOST_SILENT: usize = 3;
const SNAPSHOT: &str = "wf_act_match_to_sshot";
/// The other effects that take their furni to another tile, side or height.
const CARRIERS: [&str; 12] = [
    "wf_act_chase",
    "wf_act_flee",
    "wf_act_furni_to_furni",
    "wf_act_furni_to_user",
    "wf_act_move_furni_as_group",
    "wf_act_move_furni_to",
    "wf_act_move_furni_towards",
    "wf_act_move_rotate",
    "wf_act_move_to_dir",
    "wf_act_place_furni",
    "wf_act_rel_mov",
    "wf_act_set_altitude",
];
/// The sources of the furni that the player picks in a wired: the first ones, the second ones and those of a snapshot.
const PICKED: [i32; 3] = [100, 101, 110];
/// How many identifiers are tried for a scene.
const MOST_NAMES: usize = 50;
/// Why it is refused when all that the hotel says is that something went wrong.
const FAILS: &str = "the hotel fails at it";
const NO_VARIABLE: &str = "0";
const MISSING_VARIABLE: &str = "n";
/// The variables of the hotel itself begin so, and are the same in every room.
const FIXED_SIGNS: [char; 2] = ['-', '~'];
/// The order in which G-Presets saves them, after variables and context menu items: each category runs ONCE.
const ORDER: [WiredKind; 5] =
    [WiredKind::Condition, WiredKind::Action, WiredKind::Trigger, WiredKind::Addon, WiredKind::Selector];

/// Where a bound furni has to be when its wired is saved.
#[derive(Debug, Clone, Copy)]
struct Pose {
    place: Place,
    altitude: i32,
    checks_altitude: bool,
    is_stacked: bool,
}

/// What is set up apart from the wired.
enum Aside {
    Dialog(Vec<u8>),
    Label(Label),
}

/// A wired of the preset, with its furni of the room.
type Step<'a> = (WiredKind, i32, &'a WiredBox);

/// When each kind of wired was last saved, and with nothing the rest.
type Last = HashMap<Option<WiredKind>, f64>;

/// The scenes of the preset that have another identifier in this room.
type Scenes = HashMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Answer {
    Saved,
    Taken,
    Refused,
    Validation(ValidationError),
    Silence,
}

/// The variables of this room for those of the preset.
#[derive(Default)]
struct Variables {
    real: HashMap<String, String>,
    are_known: bool,
}

fn is_fixed(id: &str) -> bool {
    id == NO_VARIABLE || id == MISSING_VARIABLE || id.starts_with(FIXED_SIGNS)
}

impl Variables {
    fn learn(&mut self, known: &BTreeMap<String, String>, found: &[Named]) {
        // Of several with the same name, the last one that a player made.
        let (own, others): (Vec<&Named>, Vec<&Named>) = found.iter().partition(|variable| variable.is_custom);
        let ids: HashMap<_, &str> = others.into_iter().chain(own).map(|variable| (repaired(&variable.name), variable.id.as_str())).collect();
        for (name, id) in known {
            if let Some(real) = ids.get(name.as_str()) {
                self.real.insert(id.clone(), (*real).to_owned());
            }
        }
    }

    fn lacks(&self, id: &str) -> bool {
        !id.is_empty() && !is_fixed(id) && !self.real.contains_key(id)
    }

    /// Maps a saved variable ID to the target room's live ID:
    /// empty or unresolved local variable IDs become `"n"`, fixed/external IDs pass through unchanged.
    fn real(&self, id: &str, local_ids: &HashSet<&str>) -> String {
        if id.is_empty() {
            return MISSING_VARIABLE.to_owned();
        }
        if is_fixed(id) {
            return id.to_owned();
        }
        if let Some(live) = self.real.get(id) {
            return live.clone();
        }
        if local_ids.contains(id) {
            return MISSING_VARIABLE.to_owned();
        }
        id.to_owned()
    }
}

/// A variable box that references an external variable (from another room) keeps its original ID.
/// As in the files of G-Presets: external reference when `variable_ids` contains its own `variable_id`,
/// or (for legacy presets without `variable_id`) when a variable box carries a single ID not in `variables_map`.
fn is_external_reference(kind: WiredKind, wired: &WiredBox, local_ids: &HashSet<&str>) -> bool {
    if kind != WiredKind::Variable {
        return false;
    }
    if let Some(own) = wired.variable_id.as_deref().filter(|id| !id.is_empty()) {
        return wired.variable_ids.iter().any(|id| id == own);
    }
    wired.variable_ids.len() == 1 && !local_ids.contains(wired.variable_ids[0].as_str())
}

fn references_local_var(wired: &WiredBox, local_ids: &HashSet<&str>) -> bool {
    let own = wired.variable_id.as_deref();
    wired
        .variable_ids
        .iter()
        .any(|id| Some(id.as_str()) != own && local_ids.contains(id.as_str()))
}

fn extra(kind: WiredKind, wired: &WiredBox) -> Extra {
    match kind {
        WiredKind::Action => Extra::Delay(wired.delay.unwrap_or_default()),
        WiredKind::Condition => Extra::Quantifier(wired.quantifier.unwrap_or_default()),
        WiredKind::Selector => Extra::Selector { filter: wired.filter.unwrap_or_default(), inverse: wired.inverse.unwrap_or_default() },
        WiredKind::Trigger | WiredKind::Addon | WiredKind::Variable => Extra::None,
    }
}

impl Builder {
    fn settings(
        &self,
        kind: WiredKind,
        wired: &WiredBox,
        id: i32,
        class: &str,
        variables: &Variables,
        local_ids: &HashSet<&str>,
    ) -> WiredSettings {
        let furni = |ids: &[i32]| ids.iter().filter_map(|id| self.chosen(*id)).collect();
        let variable_ids = if is_external_reference(kind, wired, local_ids) {
            wired.variable_ids.clone()
        } else {
            wired.variable_ids.iter().map(|id| variables.real(id, local_ids)).collect()
        };
        let mut options = wired.options.clone();
        let mut config = wired.config.clone();
        if let Some(src) = self.plan.preset.source_group_id {
            let dst = self.plan.target_group_id.unwrap_or(0);
            if remap_wired_group(class, &mut options, &mut config, src, dst) {
                self.note(Weight::Detail, format!("Adapted group ID in {class}: {src} -> {dst}"));
            }
        }
        WiredSettings {
            id,
            options,
            config,
            items: furni(&wired.items),
            second_items: furni(&wired.second_items),
            furni_sources: wired.furni_sources.clone(),
            user_sources: wired.user_sources.clone(),
            variable_ids,
            extra: extra(kind, wired),
            input_sources: None,
        }
    }

    async fn learn_variables(&self, variables: &mut Variables) {
        let known = &self.plan.preset.wired.variables_map;
        if let Some(found) = self.hand.ask_variables(PATIENCE_MS).await {
            variables.learn(known, &found);
            variables.are_known = true;
            let (found, all) = (variables.real.len(), known.len());
            self.note(Weight::Line, format!("The room has {found} of the {all} variables of the preset"));
        } else {
            self.note(Weight::Trouble, "The hotel does not send the variables of the room");
        }
    }

    /// Moves one bound furni into position for a wired snapshot (`wf_cnd_not_match_snap`, `wf_cnd_match_snapshot`,
    /// `wf_act_match_to_sshot`), confirming live arrival and falling back to `-120..-123` so Habbo never snapshots
    /// an unmoved drop-pile coordinate (e.g. two bound furni stacked on the same tile over a non-stackable top).
    async fn pose_one(&mut self, id: i32, pose: Place, target_alt: i32, check_alt: bool, is_stacked: bool) -> bool {
        let target_z = f64::from(target_alt) / 100.0;
        let is_there = |seen: &crate::look::RoomFurni| {
            seen.place == pose && (!check_alt || (seen.z - target_z).abs() <= POSE_HEIGHT_SLACK)
        };
        if self.seen(id).is_some_and(is_there) {
            return true;
        }
        if is_stacked {
            for attempt in 0..2 {
                // A stacking tile that is already there only needs its height again, as the others had to have theirs.
                let is_raised = self.is_other_tile(id) && self.seen(id).is_some_and(|seen| seen.place == pose);
                if is_raised {
                    self.raise(id, target_alt.clamp(0, MAX_STACK_TILE_CM)).await;
                }
                if is_raised || self.put_stacked(id, pose, Some(target_alt)).await {
                    let end = self.hand.now() + POSE_CONFIRM_MS;
                    loop {
                        self.refresh_one(id).await;
                        if self.seen(id).is_some_and(is_there) {
                            if attempt == 0 {
                                let min_delay = f64::from(self.plan.pace.moving).max(STACK_DELAY_MIN_MS);
                                self.stack_tile_delay_ms = (self.stack_tile_delay_ms * 0.9).max(min_delay);
                            }
                            return true;
                        }
                        if self.hand.now() >= end {
                            break;
                        }
                        self.hand.sleep(POSE_POLL_MS).await;
                    }
                }
                self.doubt_tiles(id).await;
            }
        } else {
            self.put(id, pose).await;
            let end = self.hand.now() + POSE_CONFIRM_MS;
            loop {
                self.refresh_one(id).await;
                if self.seen(id).is_some_and(is_there) {
                    return true;
                }
                if self.hand.now() >= end {
                    break;
                }
                self.hand.sleep(POSE_POLL_MS).await;
            }
        }
        if !self.plan.may_wire {
            return false;
        }
        let move_xy = self.seen(id).is_none_or(|seen| seen.place != pose);
        self.set_coords_by_wired(id, pose, target_alt, move_xy).await;
        let end = self.hand.now() + POSE_WIRED_CONFIRM_MS;
        loop {
            self.refresh_one(id).await;
            if self.seen(id).is_some_and(is_there) {
                return true;
            }
            if self.hand.now() >= end {
                break;
            }
            self.hand.sleep(POSE_POLL_MS).await;
        }
        false
    }

    fn is_posed(&self, id: i32, pose: &Pose) -> bool {
        let z = f64::from(pose.altitude) / 100.0;
        self.seen(id).is_some_and(|seen| {
            seen.place == pose.place && (!pose.checks_altitude || (seen.z - z).abs() <= POSE_HEIGHT_SLACK)
        })
    }

    /// Puts the furni as a wired has to remember them, verifies that every bound furni is in its place and in its
    /// state right before `SaveWired`, and returns their previous places and altitudes to restore afterwards.
    async fn pose(&mut self, bindings: &[Binding]) -> Vec<(i32, Place, i32, bool)> {
        let mut back = Vec::new();
        let mut posed: Vec<(i32, Option<Pose>, Option<String>)> = Vec::new();
        for binding in bindings {
            let Some(&id) = self.real.get(&binding.furni_id) else { continue };
            self.refresh_one(id).await;
            let is_moved = binding.location.is_some() || binding.rotation.is_some() || binding.altitude.is_some();
            let Some(furni) = self.seen(id).filter(|_| is_moved).cloned() else {
                self.set_state_in_place(id, binding.state.as_deref()).await;
                posed.push((id, None, binding.state.clone()));
                continue;
            };
            let home = furni.place;
            let home_alt = (furni.z * 100.0).round() as i32;
            let is_stacked = is_stackable(&furni.class) || binding.altitude.is_some();
            // It is posed right after, so it may still be turned away from the pile.
            self.set_state(id, binding.state.as_deref()).await;
            let (root_x, root_y) = self.plan.root;
            // When `binding.location` is None, keep the furni's real absolute tile (`home`),
            // never add `root` onto an already-absolute coordinate.
            let (x, y) = binding.location.map_or((home.x, home.y), |spot| (spot.x + root_x, spot.y + root_y));
            let pose = Place { x, y, direction: binding.rotation.unwrap_or(home.direction) };
            // Always supply an explicit stacking height (floor height when `binding.altitude` is None)
            // so stacking tiles activate cleanly even when multiple bound furni share a non-stackable tile.
            let check_alt = binding.altitude.is_some();
            let target_alt = binding
                .altitude
                .map(|height| height + self.base * 100)
                .unwrap_or_else(|| self.look.height(x, y).unwrap_or(self.base) * 100);
            let pose = Pose { place: pose, altitude: target_alt, checks_altitude: check_alt, is_stacked };
            self.hold_tile(id);
            let _ = self.pose_one(id, pose.place, pose.altitude, pose.checks_altitude, pose.is_stacked).await;
            back.push((id, home, home_alt, is_stacked));
            posed.push((id, Some(pose), binding.state.clone()));
        }
        // Last check of every bound furni right before the save: what the hotel remembers is what it sees then. A furni
        // posed here is never moved away to change its state, or the wired would remember that other place. The stacking tiles are
        // the last ones, because they get another height when a furni goes on them.
        posed.sort_by_key(|(id, ..)| self.is_other_tile(*id));
        for (id, pose, state) in posed {
            let mut is_ready = false;
            let mut is_stuck = false;
            for _ in 0..POSE_PASSES {
                self.refresh_one(id).await;
                if let Some(pose) = &pose
                    && !self.is_posed(id, pose)
                {
                    let _ = self.pose_one(id, pose.place, pose.altitude, pose.checks_altitude, pose.is_stacked).await;
                }
                if !is_stuck && !self.has_state(id, state.as_deref()) {
                    let before = self.seen(id).and_then(|furni| furni.state);
                    self.set_state_in_place(id, state.as_deref()).await;
                    // Neither the wired nor a use changed it, as a dice far from the player: trying again only loses time.
                    is_stuck = self.seen(id).and_then(|furni| furni.state) == before;
                }
                self.refresh_one(id).await;
                let is_posed = pose.as_ref().is_none_or(|pose| self.is_posed(id, pose));
                is_ready = is_posed && self.has_state(id, state.as_deref());
                if is_ready || (is_posed && is_stuck) {
                    break;
                }
            }
            if !is_ready {
                self.note_unposed(id, pose.as_ref(), state.as_deref());
            }
        }
        back
    }

    fn note_unposed(&mut self, id: i32, pose: Option<&Pose>, state: Option<&str>) {
        let Some(seen) = self.seen(id).cloned() else { return };
        let title = self.title(&seen.class, id);
        self.note(Weight::Trouble, format!("Not as its wired has to remember it: {title}"));
        let wanted = pose.map_or(seen.place, |pose| pose.place);
        let height = pose.filter(|pose| pose.checks_altitude).map_or(seen.z, |pose| f64::from(pose.altitude) / 100.0);
        let shown = |state: Option<String>| state.unwrap_or_else(|| "-".into());
        self.note(
            Weight::Detail,
            format!(
                "Seen at {}, {} height {:.2} state {}, wanted at {}, {} height {:.2} state {}",
                seen.place.x,
                seen.place.y,
                seen.z,
                shown(seen.state.map(|state| state.to_string())),
                wanted.x,
                wanted.y,
                height,
                shown(state.map(str::to_owned)),
            ),
        );
    }

    async fn save(&mut self, kind: Option<WiredKind>, order: Order, last: &mut Last) -> Answer {
        self.save_until(kind, order, last, |heard| heard.saved.take()).await
    }

    /// The hotel hears each kind of wired at its own pace, and the rest at another.
    async fn save_until(
        &mut self,
        kind: Option<WiredKind>,
        order: Order,
        last: &mut Last,
        answer: impl Fn(&mut Heard) -> Option<Saved>,
    ) -> Answer {
        for attempt in 1..=ATTEMPTS {
            let pause = f64::from(self.plan.pace.wired) + self.slower_ms;
            let waited = last.get(&kind).map(|saved| self.hand.now() - saved);
            if let Some(waited) = waited.filter(|waited| *waited < pause) {
                self.hand.sleep(pause - waited).await;
            }
            self.hand.heard(|heard| {
                heard.failures = 0;
                answer(heard)
            });
            self.hand.send(order.clone());
            last.insert(kind, self.hand.now());
            match self.hear_answer(&answer).await {
                Some(Saved::Well) => return Answer::Saved,
                Some(Saved::Taken) => return Answer::Taken,
                Some(Saved::Refused(why)) => {
                    let is_fault = why == FAILS;
                    let known = || "The hotel refuses its settings: the hotel fails at it".to_owned();
                    self.note(Weight::Trouble, if is_fault { known() } else { format!("The hotel refuses its settings: {why}") });
                    return Answer::Refused;
                }
                Some(Saved::Validation(err)) => return Answer::Validation(err),
                None => {
                    self.note(Weight::Trouble, format!("No answer, attempt {attempt} of {ATTEMPTS}"));
                    self.slower_ms = (self.slower_ms + SLOWER_MS).min(SLOWEST_MS);
                }
            }
        }
        Answer::Silence
    }

    /// When the hotel fails at it, there is no answer to wait for.
    async fn hear_answer(&self, answer: &impl Fn(&mut Heard) -> Option<Saved>) -> Option<Saved> {
        let either = |heard: &mut Heard| answer(heard).map(Some).or_else(|| (heard.failures > 0).then_some(None));
        match self.hand.hear(SAVE_PATIENCE_MS, either).await? {
            Some(saved) => Some(saved),
            // It can be about something else that was asked for before.
            None => {
                let saved = self.hand.hear(AFTER_FAILURE_MS, answer).await;
                Some(saved.unwrap_or_else(|| Saved::Refused(FAILS.into())))
            }
        }
    }

    /// Opens a wired that has just been saved, to see later what the hotel remembers of its furni.
    fn ask_what_it_remembers(&self, id: i32) {
        self.hand.heard(|heard| heard.wired.remove(&id));
        self.hand.send(Order::OpenWired(id));
    }

    /// The furni that the hotel does not remember as the preset says. The state of some, as a dice far from the player, cannot be
    /// chosen, and what the hotel does not tell is taken as right.
    async fn misremembered(&self, id: i32, bindings: &[Binding], patience_ms: &mut f64) -> Vec<i32> {
        let Some((_, shown)) = self.hand.hear(*patience_ms, |heard| heard.wired.remove(&id)).await else {
            // The others were asked for at the same time, so they are not waited for too.
            *patience_ms = 0.0;
            return Vec::new();
        };
        let kept: HashMap<i32, Binding> = memory::read(id, &shown.config).into_iter().map(|kept| (kept.furni_id, kept)).collect();
        let (root_x, root_y) = self.plan.root;
        let is_right = |real: i32, wanted: &Binding, kept: &Binding| {
            let is_there = wanted.location.zip(kept.location).is_none_or(|(spot, kept)| (spot.x + root_x, spot.y + root_y) == (kept.x, kept.y));
            let is_turned = wanted.rotation.zip(kept.rotation).is_none_or(|(rotation, kept)| rotation == kept);
            let height = wanted.altitude.map(|height| height + self.base * 100);
            let is_level = height.zip(kept.altitude).is_none_or(|(height, kept)| (height - kept).abs() <= RECALL_SLACK);
            let states = wanted_state(wanted.state.as_deref()).zip(wanted_state(kept.state.as_deref()));
            is_there && is_turned && is_level && (self.stuck.contains(&real) || states.is_none_or(|(state, kept)| state == kept))
        };
        let wrong = |wanted: &Binding| {
            let real = *self.real.get(&wanted.furni_id)?;
            kept.get(&real).filter(|kept| !is_right(real, wanted, kept)).map(|_| real)
        };
        bindings.iter().filter_map(wrong).collect()
    }

    fn bindings_of(&self, wired: &WiredBox) -> Vec<Binding> {
        self.plan.preset.bindings.iter().filter(|binding| binding.wired_id == wired.wired_id).cloned().collect()
    }

    /// Puts back the furni that were posed for a wired.
    async fn put_back(&mut self, back: Vec<(i32, Place, i32, bool)>) {
        self.release_tiles();
        for (id, place, home_alt, is_stacked) in back {
            // It has to be seen in its place again.
            self.settled.remove(&id);
            if is_stacked {
                let _ = self.put_stacked(id, place, Some(home_alt)).await;
            } else {
                self.put(id, place).await;
            }
        }
    }

    /// Looks at what the hotel remembers for these wired and saves again those that it has wrong. It gives back those that stay so.
    async fn check_memories(&mut self, asked: &[Step<'_>], variables: &Variables, local_ids: &HashSet<&str>, last: &mut Last) -> Vec<i32> {
        let scenes = self.renamed_scenes.clone();
        let (mut still_wrong, mut patience_ms) = (Vec::new(), OPEN_PATIENCE_MS);
        for &(kind, id, wired) in asked {
            let bindings = self.bindings_of(wired);
            let mut wrong = self.misremembered(id, &bindings, &mut patience_ms).await;
            let class = self.seen(id).map_or("wired", |furni| &furni.class).to_owned();
            for _ in 0..RECALLS {
                if wrong.is_empty() {
                    break;
                }
                let title = self.title(&class, id);
                self.note(Weight::Line, format!("The hotel remembers {} furni wrong, so it is saved again: {title}", wrong.len()));
                let back = self.pose(&bindings).await;
                let mut settings = self.settings(kind, wired, id, &class, variables, local_ids);
                settings.config = dialogs::follow_scenes(&class, &settings.config, &scenes);
                let mut answer = self.save(Some(kind), Order::SaveWired(kind, settings.clone()), last).await;
                if let Answer::Validation(ref why) = answer
                    && why.is_source_count()
                {
                    (answer, _) = self.retry_clamped_sources(kind, settings, last).await;
                }
                if answer == Answer::Saved {
                    self.ask_what_it_remembers(id);
                    // It was asked for just now, however long the others took.
                    let mut patience_ms = OPEN_PATIENCE_MS;
                    wrong = self.misremembered(id, &bindings, &mut patience_ms).await;
                }
                self.put_back(back).await;
            }
            if !wrong.is_empty() {
                let (title, furni) = (self.title(&class, id), wrong.iter().map(|id| self.title(self.seen(*id).map_or("", |furni| &furni.class), *id)));
                let furni = furni.collect::<Vec<_>>().join(", ");
                self.note(Weight::Trouble, format!("{title} still remembers these furni wrong: {furni}"));
                still_wrong.push(id);
            }
        }
        still_wrong
    }

    /// Attempts to recover from `invalid_furni_source_count` / `invalid_user_source_count`
    /// by opening the wired box, reading its allowed `InputSources`, clamping sources, and retrying once.
    /// Returns the retry answer along with the clamped `(furni_sources, user_sources)` so deferred retries keep them.
    async fn retry_clamped_sources(
        &mut self,
        kind: WiredKind,
        mut settings: WiredSettings,
        last: &mut Last,
    ) -> (Answer, Option<(Vec<i32>, Vec<i32>)>) {
        self.hand.heard(|heard| heard.wired.remove(&settings.id));
        self.hand.send(Order::OpenWired(settings.id));
        let opened = self.hand.hear(OPEN_PATIENCE_MS, |heard| heard.wired.remove(&settings.id)).await;
        let Some((_, live)) = opened else { return (Answer::Refused, None) };
        let Some(allowed) = live.input_sources else { return (Answer::Refused, None) };
        let (furni_sources, user_sources) = allowed.clamp(&settings.furni_sources, &settings.user_sources);
        if furni_sources == settings.furni_sources && user_sources == settings.user_sources {
            return (Answer::Refused, None);
        }
        self.note(Weight::Detail, "Retrying with adjusted source counts");
        settings.furni_sources = furni_sources.clone();
        settings.user_sources = user_sources.clone();
        let answer = self.save(Some(kind), Order::SaveWired(kind, settings), last).await;
        (answer, Some((furni_sources, user_sources)))
    }

    /// Whether the hotel still answers about the wired. It also says nothing about settings that it does not understand.
    async fn is_awake(&self, id: i32) -> bool {
        self.ask_what_it_remembers(id);
        self.hand.hear(OPEN_PATIENCE_MS, |heard| heard.wired.remove(&id)).await.is_some()
    }

    /// Two scenes of a room cannot have the same identifier, so a copy of the preset gets another one.
    async fn save_dialog(&mut self, id: i32, settings: &[u8], last: &mut Last, scenes: &mut Scenes) -> Answer {
        let answer = self.save(None, Order::SaveDialog { id, settings: settings.to_vec() }, last).await;
        let Some(name) = dialogs::scene(settings).filter(|_| answer == Answer::Taken) else { return answer };
        let preset = self.plan.preset.clone();
        let own: HashSet<String> = preset.dialogs.iter().filter_map(|dialog| dialogs::scene(&dialog.settings)).collect();
        for other in dialogs::others(&name).filter(|other| !own.contains(other)).take(MOST_NAMES) {
            let Some(settings) = dialogs::renamed(settings, &other) else { break };
            let answer = self.save(None, Order::SaveDialog { id, settings }, last).await;
            if answer == Answer::Taken {
                continue;
            }
            if answer == Answer::Saved {
                self.note(Weight::Line, format!("The room already has a scene window {name}: this one is {other}"));
                scenes.insert(name.clone(), other);
            }
            return answer;
        }
        self.note(Weight::Trouble, format!("The room has too many scene windows {name}"));
        Answer::Refused
    }

    /// The hotel says nothing about a label but what it is like now, to everybody in the room.
    async fn save_label(&mut self, id: i32, label: &Label, last: &mut Last) -> Answer {
        let now = RefCell::new(None);
        let answer = |heard: &mut Heard| {
            *now.borrow_mut() = Some(heard.labels.remove(&id)?);
            Some(Saved::Well)
        };
        let text = Order::SaveLabelText { id, text: label.text.clone() };
        let written = self.save_until(None, text, last, answer).await;
        if written != Answer::Saved || now.borrow().as_ref().is_some_and(|now| label.looks_like(now)) {
            return written;
        }
        self.save_until(None, Order::SaveLabelLook { id, label: label.clone() }, last, answer).await
    }

    /// The furni of the room that the effects of the preset take somewhere else, once its triggers are in their places.
    fn carried_by_wired(&self) -> HashSet<i32> {
        let preset = &self.plan.preset;
        let classes: HashMap<i32, &str> = preset.furni.iter().map(|furni| (furni.id, furni.class_name.as_str())).collect();
        let carries = |wired: &&WiredBox| match classes.get(&wired.wired_id) {
            // It has to put back their direction, their tile or their height, and not only their state.
            Some(&SNAPSHOT) => wired.options.iter().skip(1).take(3).any(|option| *option != 0),
            Some(class) => CARRIERS.contains(class),
            None => false,
        };
        let effects: Vec<_> = preset.wired.of(WiredKind::Action).iter().filter(carries).collect();
        // A selector, a signal or the trigger can give any of them.
        if effects.iter().any(|wired| wired.furni_sources.iter().any(|source| !PICKED.contains(source))) {
            return self.real.values().copied().collect();
        }
        let named = effects.iter().flat_map(|wired| wired.items.iter().chain(&wired.second_items));
        named.filter_map(|id| self.real.get(id).copied()).collect()
    }

    /// The windows go before the wired, which can wait for what is answered in them. It gives back how many are not saved.
    async fn set_up_asides(&mut self, asides: &[(i32, Aside)], all: usize, scenes: &mut Scenes) -> usize {
        let (mut last, mut unsaved, mut silent) = (HashMap::new(), 0, 0);
        for (number, (id, aside)) in (1..).zip(asides) {
            self.hand.say(format!("Setting up the wired: {number} of {all}"));
            self.hand.go(Stage::Wired, number, all);
            let title = self.title(self.seen(*id).map_or("wired", |furni| &furni.class), *id);
            self.note(Weight::Line, format!("Wired {number} of {all}, 0 furni chosen: {title}"));
            let answer = match aside {
                Aside::Dialog(settings) => self.save_dialog(*id, settings, &mut last, scenes).await,
                Aside::Label(label) => self.save_label(*id, label, &mut last).await,
            };
            if answer == Answer::Saved {
                self.note(Weight::Detail, "saved");
            } else {
                unsaved += 1;
            }
            silent = if answer == Answer::Silence { silent + 1 } else { 0 };
            if silent == MOST_SILENT {
                return unsaved + asides.len() - number;
            }
        }
        unsaved
    }

    pub async fn set_up_wired(&mut self) {
        let preset = self.plan.preset.clone();
        if preset.count_wired() == 0 || !self.plan.sets_wired {
            return self.note(Weight::Title, "The wired are not set up: there are none, or the settings say so");
        }
        if !self.plan.may_wire {
            self.counts.skips_wired = true;
            return self.note(Weight::Trouble, "The wired are not set up: you may not change the wired of this room.");
        }
        let local_var_ids: HashSet<&str> = preset.wired.variables_map.values().map(String::as_str).collect();
        let boxes = |kind: WiredKind| {
            let all = preset.wired.of(kind).iter();
            all.filter(|wired| !wired.server_default)
                .filter_map(|wired| Some((kind, *self.real.get(&wired.wired_id)?, wired)))
                .collect::<Vec<_>>()
        };
        // The order in which G-Presets saves them:
        // 1. Variables not referencing another local variable
        // 2. Variables referencing another local variable
        // 3. Context menu items (`wf_xtra_context_menu_item`)
        // 4. Conditions -> Effects -> Triggers -> Remaining Addons (ONCE) -> Selectors
        let (vars_dependent, vars_plain): (Vec<_>, Vec<_>) = boxes(WiredKind::Variable)
            .into_iter()
            .partition(|(_, _, wired)| references_local_var(wired, &local_var_ids));
        let plain_var_count = vars_plain.len();
        let total_var_count = plain_var_count + vars_dependent.len();

        let menus: HashSet<i32> = preset.furni.iter().filter(|furni| furni.class_name == MENU_ITEM).map(|furni| furni.id).collect();
        let is_menu = |(_, _, wired): &(WiredKind, i32, &WiredBox)| menus.contains(&wired.wired_id);
        let (items, addons): (Vec<_>, Vec<_>) = boxes(WiredKind::Addon).into_iter().partition(is_menu);
        let of = |kind| if kind == WiredKind::Addon { addons.clone() } else { boxes(kind) };
        let steps: Vec<(WiredKind, i32, &WiredBox)> = vars_plain
            .into_iter()
            .chain(vars_dependent)
            .chain(items)
            .chain(ORDER.into_iter().flat_map(of))
            .collect();
        let dialogs = preset.dialogs.iter().map(|dialog| (dialog.furni_id, Aside::Dialog(dialog.settings.clone())));
        let labels = preset.labels.iter().map(|label| (label.furni_id, Aside::Label(label.label.clone())));
        let asides: Vec<_> = dialogs.chain(labels).filter_map(|(id, aside)| Some((*self.real.get(&id)?, aside))).collect();
        self.counts.wired = asides.len() + steps.len();
        self.slower_ms = 0.0;
        self.note(Weight::Title, format!("Setting up {} wired", self.counts.wired));
        let (all, mut variables, mut scenes) = (asides.len() + steps.len(), Variables::default(), Scenes::new());
        let unsaved_asides = self.set_up_asides(&asides, all, &mut scenes).await;
        let (mut last, mut unsaved, mut silent) = (HashMap::new(), BTreeSet::new(), 0);
        let mut refreshed_for_missing: HashSet<String> = HashSet::new();
        let mut with_memory: Vec<Step> = Vec::new();
        // Those that the hotel says nothing about.
        let mut unheard: Vec<(WiredKind, i32, WiredBox)> = Vec::new();

        for (index, &(kind, id, wired)) in steps.iter().enumerate() {
            let number = asides.len() + index + 1;
            self.hand.say(format!("Setting up the wired: {number} of {all}"));
            self.hand.go(Stage::Wired, number, all);
            let bindings = self.bindings_of(wired);
            let class = self.seen(id).map_or("wired", |furni| &furni.class).to_owned();
            let title = self.title(&class, id);
            let linked_items = wired.items.iter().filter(|id| self.chosen(**id).is_some()).count();
            let linked_second = wired.second_items.iter().filter(|id| self.chosen(**id).is_some()).count();
            let expected_total = wired.items.len() + wired.second_items.len();
            let linked_total = linked_items + linked_second;
            self.note(Weight::Line, format!("Wired {number} of {all}, {linked_items} furni chosen: {title}"));
            if linked_total < expected_total {
                self.note(
                    Weight::Trouble,
                    format!("Only {linked_total} of {expected_total} linked furni are in the room: {title}"),
                );
            }
            if !bindings.is_empty() {
                self.note(Weight::Detail, format!("{} furni are placed for it first", bindings.len()));
            }
            let back = self.pose(&bindings).await;
            let is_ref = is_external_reference(kind, wired, &local_var_ids);
            if !is_ref {
                let unknown_ids: Vec<&String> = wired
                    .variable_ids
                    .iter()
                    .filter(|vid| variables.lacks(vid) && (!variables.are_known || !refreshed_for_missing.contains(vid.as_str())))
                    .collect();
                if !unknown_ids.is_empty() {
                    if variables.are_known {
                        for vid in &unknown_ids {
                            refreshed_for_missing.insert((*vid).clone());
                        }
                    }
                    self.learn_variables(&mut variables).await;
                }
            }
            let mut settings = self.settings(kind, wired, id, &class, &variables, &local_var_ids);
            settings.config = dialogs::follow_scenes(&class, &settings.config, &scenes);
            let mut wired_for_defer = wired.clone();
            let mut answer = self.save(Some(kind), Order::SaveWired(kind, settings.clone()), &mut last).await;
            if let Answer::Validation(ref err) = answer
                && err.is_source_count()
            {
                let (retried, clamped) = self.retry_clamped_sources(kind, settings, &mut last).await;
                if let Some((furni_sources, user_sources)) = clamped {
                    wired_for_defer.furni_sources = furni_sources;
                    wired_for_defer.user_sources = user_sources;
                }
                answer = retried;
            }
            let lacking = wired.variable_ids.iter().filter(|id| !is_ref && variables.lacks(id));
            let missing: Vec<&str> = lacking.map(|id| preset.variable_name(id)).collect();
            if !missing.is_empty() {
                self.counts.lacks.extend(missing.iter().map(|&name| name.to_owned()));
                let names = missing.join(", ");
                self.note(Weight::Trouble, format!("It uses variables that are not in the room: {names}"));
            }
            // Its variable can still come with one of those that are tried again.
            let mut again = self.deferred_wired.iter().chain(&unheard);
            let waits_for_variable = !missing.is_empty() && again.any(|(kind, ..)| *kind == WiredKind::Variable);
            // On the pile some lack what is around them in the preset, so each one that is refused is tried again in its place.
            match &answer {
                Answer::Validation(why) if why.is_chest_error() => {
                    self.note(Weight::Detail, format!("Deferred until after chest setup: {}", why.detail));
                    self.deferred_chest_wired.push((kind, id, wired_for_defer));
                }
                Answer::Validation(why) => {
                    self.note(Weight::Detail, format!("Deferred until after moving: {}", why.detail));
                    self.deferred_wired.push((kind, id, wired_for_defer));
                }
                Answer::Refused => self.deferred_wired.push((kind, id, wired_for_defer)),
                Answer::Silence => unheard.push((kind, id, wired_for_defer)),
                _ if waits_for_variable => self.deferred_wired.push((kind, id, wired_for_defer)),
                _ => {}
            }
            if answer == Answer::Saved {
                self.note(Weight::Detail, "saved");
                if !bindings.is_empty() {
                    self.ask_what_it_remembers(id);
                    with_memory.push((kind, id, wired));
                }
            }
            if answer == Answer::Saved && missing.is_empty() && linked_total == expected_total {
                unsaved.remove(&id);
            } else {
                unsaved.insert(id);
            }
            silent = if answer == Answer::Silence { silent + 1 } else { 0 };
            self.put_back(back).await;
            if silent == MOST_SILENT && self.is_awake(id).await {
                silent = 0;
            }
            if silent == MOST_SILENT {
                self.note(Weight::Trouble, "The hotel does not answer about the wired: the rest of them are left out");
                unsaved.extend(steps.iter().skip(index).map(|(_, id, _)| *id));
                break;
            }
            let finished_plain_vars = plain_var_count > 0 && index + 1 == plain_var_count;
            let finished_all_vars = total_var_count > 0 && index + 1 == total_var_count;
            if finished_plain_vars || finished_all_vars {
                self.learn_variables(&mut variables).await;
            }
        }
        if silent < MOST_SILENT {
            // They go last, as they take long, but the others need their variables.
            self.deferred_wired.append(&mut unheard);
            self.deferred_wired.sort_by_key(|(kind, ..)| *kind != WiredKind::Variable);
        }
        self.renamed_scenes = scenes;
        unsaved.extend(self.check_memories(&with_memory, &variables, &local_var_ids, &mut last).await);
        self.carried = self.carried_by_wired();
        self.resolved_variables = variables.real;
        self.counts.unsaved = unsaved_asides + unsaved.len();
    }

    /// Tries again the wired that the hotel refused on the drop pile, once each one is on its final stack.
    pub async fn run_deferred_pile_wired(&mut self) {
        let deferred = std::mem::take(&mut self.deferred_wired);
        if !deferred.is_empty() && self.plan.may_wire {
            self.note(Weight::Title, format!("Retrying {} deferred wired", deferred.len()));
            self.retry_deferred_list(deferred, true).await;
        }
    }

    /// Tries again the wired that need chests, once chests have been configured by `apply_specials`.
    pub async fn run_deferred_chest_wired(&mut self) {
        let deferred = std::mem::take(&mut self.deferred_chest_wired);
        if !deferred.is_empty() && self.plan.may_wire {
            self.note(Weight::Title, format!("Retrying {} chest-dependent wired", deferred.len()));
            self.promise_to_return_tiles();
            self.retry_deferred_list(deferred, false).await;
            self.return_tiles().await;
        }
    }

    /// While the chests are not set up yet, those that need them wait for them.
    async fn retry_deferred_list(&mut self, deferred: Vec<(WiredKind, i32, WiredBox)>, waits_for_chests: bool) {
        self.forget_tiles();
        let preset = self.plan.preset.clone();
        let local_var_ids: HashSet<&str> = preset.wired.variables_map.values().map(String::as_str).collect();
        let by_live: HashMap<i32, &crate::format::PresetFurni> = preset
            .furni
            .iter()
            .filter_map(|furni| Some((*self.real.get(&furni.id)?, furni)))
            .collect();
        let mut variables = Variables { real: self.resolved_variables.clone(), are_known: true };
        let scenes = self.renamed_scenes.clone();
        let (mut last, mut silent) = (HashMap::new(), 0);
        for (index, (kind, id, wired)) in deferred.iter().enumerate() {
            self.hand.say(format!("Retrying wired: {} of {}", index + 1, deferred.len()));
            let bindings = self.bindings_of(wired);
            _ = self.pose(&bindings).await;
            let class = self.seen(*id).map_or("wired", |furni| &furni.class).to_owned();
            let mut settings = self.settings(*kind, wired, *id, &class, &variables, &local_var_ids);
            settings.config = dialogs::follow_scenes(&class, &settings.config, &scenes);
            let mut answer = self.save(Some(*kind), Order::SaveWired(*kind, settings.clone()), &mut last).await;
            if let Answer::Validation(ref err) = answer
                && err.is_source_count()
            {
                let (retried, _) = self.retry_clamped_sources(*kind, settings, &mut last).await;
                answer = retried;
            }
            if let Answer::Validation(ref err) = answer {
                self.note(Weight::Trouble, format!("The hotel refuses its settings: {}", err.detail));
                if waits_for_chests && err.is_chest_error() {
                    self.deferred_chest_wired.push((*kind, *id, wired.clone()));
                }
            }
            let is_ref = is_external_reference(*kind, wired, &local_var_ids);
            let has_missing = wired.variable_ids.iter().any(|vid| !is_ref && variables.lacks(vid));
            let linked_ok = wired.items.iter().chain(&wired.second_items).all(|id| self.chosen(*id).is_some());
            if answer == Answer::Saved {
                self.note(Weight::Detail, "saved");
                let memory = if bindings.is_empty() { &[][..] } else { &[(*kind, *id, wired)][..] };
                if !memory.is_empty() {
                    self.ask_what_it_remembers(*id);
                }
                let is_wrong = !self.check_memories(memory, &variables, &local_var_ids, &mut last).await.is_empty();
                if !has_missing && linked_ok && !is_wrong {
                    self.counts.unsaved = self.counts.unsaved.saturating_sub(1);
                }
                if *kind == WiredKind::Variable {
                    self.learn_variables(&mut variables).await;
                    self.resolved_variables.clone_from(&variables.real);
                    let known: HashSet<&str> = variables.real.keys().map(|id| preset.variable_name(id)).collect();
                    self.counts.lacks.retain(|name| !known.contains(name.as_str()));
                }
            }
            // Everything is already in its place, so each furni that was posed goes back to its own, in its own state.
            self.release_tiles();
            for binding in &bindings {
                let Some(&posed) = self.real.get(&binding.furni_id) else { continue };
                if let Some(furni) = by_live.get(&posed) {
                    self.settled.remove(&posed);
                    self.settle(posed, furni).await;
                }
            }
            silent = if answer == Answer::Silence { silent + 1 } else { 0 };
            if silent == MOST_SILENT {
                break;
            }
        }
    }
}
