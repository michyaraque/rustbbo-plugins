//! Building a preset in the room. Optionally applies floorplan, room settings and group first,
//! drops furni on a free place (or reuses existing room furni / Post-Config bindings), sets up wired
//! (with group remapping and source_count recovery), moves each furni via stacking tiles,
//! configures special furni and furni variables, and completes any deferred wired.

mod builder;
mod hanging;
mod helpers;
mod moving;
mod placing;
mod stacking;
#[cfg(test)]
pub mod tests;
pub mod room;
mod wiring;

use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use self::builder::Builder;
use self::hanging::Hanger;
pub use self::stacking::CLASSES as STACKING_TILES;
use crate::format::Preset;
use crate::look::Kinds;
use crate::memory;
use crate::post_config::PostConfig;
use crate::progress::Stage;
use crate::room_copy::RoomLiveState;
use crate::script::{Hand, Weight, Wish};
use crate::stock::{Part, Shelf, Source};
use crate::turning::{self, Facings, Turn};
use crate::walls::{Corner, Walls};

/// How long to wait after each thing, in thousandths of a second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    /// Nothing when it depends on where the furni come from.
    pub placing: Option<u32>,
    pub moving: u32,
    pub wired: u32,
}

#[derive(Clone)]
pub struct Plan {
    pub preset: Rc<Preset>,
    pub kinds: Rc<Kinds>,
    pub shelf: Shelf,
    /// Whether the shelf begins empty, and each furni is looked for in the inventory when it is needed.
    pub asks_inventory: bool,
    pub source: Source,
    /// The tile where the preset begins.
    pub root: (i32, i32),
    /// Where the player wants the furni to be dropped.
    pub drop: Option<(i32, i32)>,
    pub skips_missing: bool,
    pub may_wire: bool,
    pub sets_wired: bool,
    pub use_room_furni: bool,
    pub apply_room_settings: bool,
    pub apply_floorplan: bool,
    pub room_id: i32,
    pub is_owner: bool,
    pub target_group_id: Option<i32>,
    pub live: RoomLiveState,
    pub post_config: PostConfig,
    /// The size of the stacking tile to use, or any.
    pub tile: Option<(i32, i32)>,
    pub pace: Pace,
    pub checks: u32,
    pub part: Part,
    pub turn: Turn,
    pub walls: Walls,
    /// The offers of the Builders Club that are known, by the class of their furni.
    pub offers: HashMap<String, i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub wanted: usize,
    pub placed: usize,
    pub reused_in_room: usize,
    pub wired: usize,
    pub unsaved: usize,
    pub misplaced: usize,
    /// Those that are on their tile, higher or lower than they should.
    pub uneven: usize,
    /// The blocks that the hotel does not give any more and were placed as the ones that can be painted.
    pub swapped: usize,
    /// The variables that the preset uses and the room does not have.
    pub lacks: BTreeSet<String>,
    pub skips_wired: bool,
    pub is_full: bool,
    pub is_refused: bool,
    /// The names of what was asked for and the hotel never placed.
    pub never_came: Vec<String>,
    /// Those that the wired of the preset already take somewhere else.
    pub carried: usize,
    /// Where the stacking tiles of the preset are, which have to stay in the room.
    pub own_tiles: Vec<(i32, i32)>,
    /// Where those that were placed for the building still are, because the hotel does not take them away.
    pub left_tiles: Vec<(i32, i32)>,
    /// Those that were placed. Only the player can set them up.
    pub contracts: usize,
    pub to_hang: usize,
    pub hung: usize,
    /// Those that cannot look to the side where the preset is turned.
    pub stiff: usize,
    pub lost_areas: usize,
    pub applied_floorplan: bool,
    pub applied_settings: bool,
    pub applied_group: bool,
    pub specials_applied: usize,
    pub furni_vars_applied: usize,
}

/// Of how many stacking tiles of the preset the place is told.
const MOST_PLACES: usize = 6;

fn places(tiles: &[(i32, i32)]) -> String {
    tiles.iter().take(MOST_PLACES).map(|(x, y)| format!("{x}, {y}")).collect::<Vec<_>>().join(" / ")
}

impl Report {
    pub fn told(&self) -> Vec<String> {
        let mut told = Vec::new();
        if self.applied_floorplan {
            told.push("Floorplan applied.".into());
        }
        if self.applied_settings {
            told.push("Room settings applied.".into());
        }
        if self.applied_group {
            told.push("Group settings updated.".into());
        }
        if self.wanted > 0 || self.to_hang == 0 {
            told.push(format!("Preset built: {} of {} furni.", self.placed, self.wanted));
        }
        if self.reused_in_room > 0 {
            told.push(format!("Furni reused from the room: {}.", self.reused_in_room));
        }
        if self.to_hang > 0 {
            told.push(format!("Furni hung on the walls: {} of {}.", self.hung, self.to_hang));
        }
        if self.wired > 0 {
            told.push(format!("Wired set up: {} of {}.", self.wired - self.unsaved, self.wired));
        }
        if self.specials_applied > 0 {
            told.push(format!("Special furni configured: {}.", self.specials_applied));
        }
        if self.furni_vars_applied > 0 {
            told.push(format!("Furni variable values set: {}.", self.furni_vars_applied));
        }
        if !self.never_came.is_empty() {
            told.push(format!("The hotel does not place these furni: {}.", self.never_came.join(", ")));
        }
        if self.carried > 0 {
            told.push(format!("Furni that the wired of the preset already move: {}.", self.carried));
        }
        if self.misplaced > 0 {
            told.push(format!("Furni that could not be moved to their place: {}.", self.misplaced));
        }
        if self.uneven > 0 {
            told.push(format!("Furni that are not at their height: {}.", self.uneven));
        }
        if self.stiff > 0 {
            told.push(format!("Furni that cannot be turned to that side: {}.", self.stiff));
        }
        if self.lost_areas > 0 {
            told.push(format!(
                "Wired with an area that is not turned: {}. Save the preset again in its room to turn them.",
                self.lost_areas
            ));
        }
        if self.swapped > 0 {
            told.push(format!("Blocks that the hotel does not give, replaced by the recolourable ones: {}.", self.swapped));
        }
        if !self.own_tiles.is_empty() {
            let places = places(&self.own_tiles);
            told.push(format!("The preset has its own stacking tiles: {}. Leave them in the room, its wired need them: {places}.", self.own_tiles.len()));
        }
        if !self.left_tiles.is_empty() {
            let places = places(&self.left_tiles);
            told.push(format!("Stacking tiles of the building that could not be picked up: {}. Take them away by hand: {places}.", self.left_tiles.len()));
        }
        if self.is_full {
            told.push("The room is full: it does not take more furni.".into());
        } else if self.is_refused {
            told.push("The hotel refused many furni in a row, so the rest was not placed.".into());
        }
        if self.skips_wired {
            told.push("The wired are not set up: you may not change the wired of this room.".into());
        }
        if self.contracts > 0 {
            told.push(format!("Contracts to set up by hand: {}.", self.contracts));
        }
        if !self.lacks.is_empty() {
            let names = self.lacks.iter().map(String::as_str).collect::<Vec<_>>().join(", ");
            told.push(format!("These variables are not in the room, so the wired that use them do not work: {names}. Put them in the room and build the preset again."));
        }
        told
    }
}

/// The client knows where a furni can look once it has its pictures.
const PICTURES_MS: f64 = 4_000.0;
const LOOK_AGAIN_MS: f64 = 200.0;
const CLASSES_AT_ONCE: usize = 25;
/// About how long each one takes to hang.
const HANGING_MS: f64 = 900.0;

async fn facings(hand: &Hand, preset: &Preset) -> Facings {
    let classes: BTreeSet<&str> = preset.furni.iter().map(|furni| furni.class_name.as_str()).collect();
    let mut unknown: Vec<String> = classes.into_iter().map(str::to_owned).collect();
    let (mut found, end) = (Facings::new(), hand.now() + PICTURES_MS);
    loop {
        for some in unknown.chunks(CLASSES_AT_ONCE) {
            let seen = hand.look_with(Wish::Facings(some.to_vec())).await.facings;
            found.extend(seen.into_iter().filter(|(_, directions)| !directions.is_empty()));
            hand.rest().await;
        }
        unknown.retain(|class| !found.contains_key(class));
        if unknown.is_empty() || hand.now() >= end {
            return found;
        }
        hand.sleep(LOOK_AGAIN_MS).await;
    }
}

pub async fn build(hand: Hand, mut plan: Plan) -> Result<Report, String> {
    // Apply floorplan first only when explicitly enabled on a full-room unrotated preset at (0, 0).
    let applied_floorplan = room::apply_floorplan(&hand, &plan).await;

    let facings = if plan.turn == Turn::None { Facings::new() } else { facings(&hand, &plan.preset).await };
    let floor = room::fresh_floor(&hand, &plan, applied_floorplan).await;
    let mut preset = (*plan.preset).clone();
    memory::fill(&mut preset);
    let mut turned = turning::preset(preset, &plan.kinds, &facings, plan.turn);
    turning::move_areas(&mut turned.preset, plan.root, (floor.width, floor.length));
    if !plan.part.has_walls() {
        turned.preset.walls.clear();
    }
    let (size, to_hang) = (turned.size, turned.preset.walls.len());
    let base = floor.lowest(plan.root, turned.preset.size()).unwrap_or_default();
    if let Some(layout) = turned.preset.room_layout.as_ref().filter(|layout| applied_floorplan && layout.wall_height >= 0) {
        plan.walls.rise(layout.wall_height);
    }
    let corner = Corner { tile: plan.root, base, wall_top: plan.walls.top(floor.highest_floor()) };
    let has_floor = plan.part.has_floor() && !turned.preset.furni.is_empty();
    plan.preset = Rc::new(turned.preset);
    room::ensure_target_group(&hand, &mut plan).await;
    hand.expect(Stage::Walls, to_hang as f64 * HANGING_MS);
    if !has_floor {
        let (applied_settings, applied_group) = room::apply_room_settings_and_group(&hand, &plan).await;
        let hung = Hanger::new(&hand, &plan, &floor, corner, size).hang_all().await.hung;
        return Ok(Report {
            to_hang,
            hung,
            applied_floorplan,
            applied_settings,
            applied_group,
            ..Report::default()
        });
    }
    // Validate stacking tile and floor fit before modifying room settings or group.
    let mut builder = Builder::prepare(hand.clone(), plan.clone()).await?;
    let (applied_settings, applied_group) = room::apply_room_settings_and_group(&hand, &plan).await;
    builder.counts.applied_floorplan = applied_floorplan;
    builder.counts.applied_settings = applied_settings;
    builder.counts.applied_group = applied_group;
    if to_hang > 0 {
        builder.counts.to_hang = to_hang;
        let done = Hanger::new(&hand, &plan, &floor, corner, size).leaving_too(builder.farewell()).hang_all().await;
        (builder.counts.hung, builder.on_wall) = (done.hung, done.numbers);
        builder.promise_to_return_tiles();
    }
    (builder.counts.stiff, builder.counts.lost_areas) = (turned.stiff, turned.lost_areas);
    if turned.stiff > 0 {
        hand.note(Weight::Trouble, format!("{} furni cannot be turned to that side", turned.stiff));
    }
    builder.place_all().await?;
    builder.match_states().await;
    builder.paint_all().await;
    builder.set_backgrounds().await;
    // The order of G-Presets:
    // 1. Wired setup (deferring pile conflicts and chest-dependent boxes cleanly)
    // 2. Move floor furni (states -> unstackables -> non-triggers -> verify -> triggers -> verify)
    // 3. Retry pile-conflict wired (now separated on final stacks, while helper tiles can still pose bindings)
    // 4. Return helper tiles, place preset stacking tiles, final -120..-123 verification
    // 5. Restore custom furni variables (with holder verification)
    // 6. Configure specials (Area Hide, Chests, Links) AFTER moving so Area Hide never interferes
    // 7. Retry chest-dependent wired now that chests are configured
    // 8. Final audit
    builder.set_up_wired().await;
    builder.move_all().await;
    builder.run_deferred_pile_wired().await;
    builder.finish_helper_tiles_and_place_preset_tiles().await;
    builder.apply_furni_variables().await;
    builder.apply_specials().await;
    builder.run_deferred_chest_wired().await;
    builder.audit_final().await;
    builder.pick_up_late().await;
    Ok(builder.report())
}
