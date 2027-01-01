use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use super::helpers::{self, Asked, Bringing, Model};
use super::moving::{HEIGHT_SLACK, wanted_state};
use super::stacking::{self, OtherTile, StackTile, Yard};
use super::{Pace, Plan, Report};
use crate::dialogs::is_contract;
use crate::format::{PresetFurni, WiredBox};
use crate::look::{Kind, Place, RoomFurni, RoomLook, turned};
use crate::progress::Stage;
use crate::script::{Hand, Order, Weight, Wish};
use crate::wired::WiredKind;

/// The hotel does not let these be on a stacking tile, so they go straight to their place, before the others.
const FIXED: [&str; 48] = [
    "bb_patch1",
    "bw_nt_water_2",
    "bw_water_1",
    "bw_water_2",
    "easter11_grasspatch",
    "easter_c20_rapids",
    "es_skating_ice",
    "es_tile",
    "fball_gate",
    "hblooza14_track",
    "hblooza14_track_crl",
    "hblooza14_track_crr",
    "hc_rllr",
    "hole",
    "hole1x1",
    "hole1x1test",
    "hole2",
    "hole3",
    "hole4",
    "hween10_pond",
    "hween12_track",
    "hween12_track_crl",
    "hween_c15_sdwater",
    "jungle_c16_watertile",
    "jungle_c16_watertrap",
    "pet_breeding_bear",
    "pet_breeding_cat",
    "pet_breeding_dog",
    "pet_breeding_pig",
    "pet_breeding_terrier",
    "queue_tile1*0",
    "queue_tile1*1",
    "queue_tile1*2",
    "queue_tile1*3",
    "queue_tile1*4",
    "queue_tile1*5",
    "queue_tile1*6",
    "queue_tile1*7",
    "queue_tile1*8",
    "queue_tile1*9",
    "room_info15_roller",
    "sf_roller",
    "snowb_slope",
    "sunsetcafe_c20_shallow",
    "thai_c21_crystalwater",
    "val11_floor",
    "val13_water",
    "val15_water",
];

pub fn is_roller(class: &str) -> bool {
    matches!(class, "hc_rllr" | "sf_roller" | "room_info15_roller")
        || class.ends_with("_roller")
        || class.ends_with("_rllr")
}

pub fn is_stackable(class: &str) -> bool {
    !FIXED.contains(&class) && !is_roller(class)
}

/// How many times the stacking tile is asked to go to a place before giving up.
const TILE_TRIES: usize = 3;
const TILE_MOVES_MS: f64 = 500.0;
/// After how many stacking tiles that never come no other one is asked for.
const MOST_SILENT: usize = 3;
/// How long the hotel has to take away a stacking tile.
const PICKED_UP_MS: f64 = 1_500.0;
const LOOK_AGAIN_MS: f64 = 40.0;
/// Maximum height Habbo accepts on `SetCustomStackingHeight` (40.00 tiles = 4000 cm).
pub const MAX_STACK_TILE_CM: i32 = 4_000;
/// Minimum spacing between `WiredSetObjectVariableValue` packets, the one of G-Presets.
pub const WIRED_VAR_GAP_MS: f64 = 350.0;
/// Adaptive delay bounds after `SetCustomStackingHeight`.
pub const STACK_DELAY_MIN_MS: f64 = 80.0;
pub const STACK_DELAY_INIT_MS: f64 = 150.0;
pub const STACK_DELAY_MAX_MS: f64 = 500.0;

/// How many furni are gone through several times before a rest.
const PIECES_AT_ONCE: usize = 800;

/// About how long each one takes, to tell how much is left. The rest is measured while it builds.
const PLACING_MS: f64 = 200.0;
const WIRED_MS: f64 = 600.0;
const STATE_MS: f64 = 450.0;
const MOVING_MS: f64 = 380.0;
const SPECIAL_MS: f64 = 800.0;
const LAST_CHECKS_MS: f64 = 1_500.0;

/// About how long each part of the building takes.
fn expect(hand: &Hand, plan: &Plan) {
    let Plan { preset, pace, .. } = plan;
    let count = |is_one: &dyn Fn(&PresetFurni) -> bool| preset.furni.iter().filter(|furni| is_one(furni)).count() as f64;
    let wired = if plan.sets_wired && plan.may_wire { preset.count_wired() + preset.dialogs.len() + preset.labels.len() } else { 0 };
    let variables: usize = preset.furni.iter().map(|furni| furni.variables.len()).sum();
    hand.expect(Stage::Placing, preset.furni.len() as f64 * pace.placing.map_or(PLACING_MS, f64::from));
    hand.expect(Stage::Wired, wired as f64 * WIRED_MS.max(pace.wired.into()));
    hand.expect(Stage::States, count(&|furni| wanted_state(furni.state.as_deref()).is_some_and(|state| state != 0)) * STATE_MS);
    hand.expect(Stage::Moving, count(&|furni| is_stackable(&furni.class_name)) * MOVING_MS);
    let rest = variables as f64 * WIRED_VAR_GAP_MS + preset.specials.len() as f64 * SPECIAL_MS;
    hand.expect(Stage::Rest, rest + LAST_CHECKS_MS);
}

pub struct Builder {
    pub hand: Hand,
    pub plan: Plan,
    pub look: RoomLook,
    pub tiles: Vec<StackTile>,
    /// The stacking tiles that were asked for and did not come in time.
    pub late: Vec<Asked>,
    /// The one that was last used, and where it had to go.
    used: Option<(usize, Place)>,
    /// The one that did not go where it had to.
    balky: Option<usize>,
    pub yard: Yard,
    /// The lowest floor under the preset.
    pub base: i32,
    /// The furni of the room for each one of the preset.
    pub real: HashMap<i32, i32>,
    /// What hangs on the walls, as the wired of the preset and those of the room say it.
    pub on_wall: HashMap<i32, i32>,
    /// Free room furni available to reuse when `use_room_furni` is enabled, keyed by class name.
    pub room_pool: HashMap<String, VecDeque<i32>>,
    /// Wired boxes deferred on `destination_conflict` / `too_many_choices` (retried after moving).
    pub deferred_wired: Vec<(WiredKind, i32, WiredBox)>,
    /// Wired boxes deferred on `require_chests` / `require_coin_chests` (retried after chest configuration).
    pub deferred_chest_wired: Vec<(WiredKind, i32, WiredBox)>,
    /// Resolved room variable IDs (`preset_var_id -> live_var_id`) saved during the main wired pass.
    pub resolved_variables: HashMap<String, String>,
    /// Scene identifiers renamed during dialog setup.
    pub renamed_scenes: HashMap<String, String>,
    /// The states already confirmed or asked for.
    pub states: HashMap<i32, i32>,
    /// The furni of the preset placed from the inventory or the club, which are not in the room before.
    pub fresh: HashSet<i32>,
    /// The furni whose state neither the wired nor a use changes, as dice far from the player.
    pub stuck: HashSet<i32>,
    /// The furni whose state was seen to change, which are never taken as stuck.
    pub turnable: HashSet<i32>,
    /// Adaptive delay after `SetCustomStackingHeight` (shrinks on hits, doubles on misses).
    pub stack_tile_delay_ms: f64,
    /// Timestamp of the last `WiredSetObjectVariableValue` packet sent.
    pub last_wired_var_ms: f64,
    /// Tiles for which we already warned that no stacking tile could cover them.
    pub warned_uncovered: HashSet<(i32, i32)>,
    pub counts: Report,
    pub refused: usize,
    /// To how many of those asked for the hotel said no since they were last counted.
    pub denied: usize,
    /// The stacking tiles of the preset, which stay on the pile until its furni are in their places, or go out of their way, and those
    /// of the player that stay where they are.
    pub others: Vec<OtherTile>,
    /// The stacking tile that was last given a height, and when.
    last_raise: Option<(i32, f64)>,
    /// Where the preset goes.
    area: stacking::Area,
    /// The furni that were seen in their places.
    pub settled: HashSet<i32>,
    /// Whether the triggers go to their places, so the wired of the preset already work.
    pub is_live: bool,
    /// The furni that the wired of the preset take somewhere else.
    pub carried: HashSet<i32>,
    /// How much longer than usual it waits, because the hotel asked for it.
    pub slower_ms: f64,
    /// The furni of the inventory that were asked for, with their class.
    pub sent: Vec<(String, i32)>,
    /// The classes that the hotel does not give, with the block to place and its colour.
    pub swaps: HashMap<String, (Rc<str>, [u8; 3])>,
    /// The colour that each painted furni of the preset has to have.
    pub colours: HashMap<i32, [u8; 3]>,
    /// Some furni did not go to their places, so it verifies stacking tile arrival aggressively.
    pub is_checking: bool,
}

/// The first of these that has somewhere to be, with where the furni wait on it.
fn yard_of(look: &RoomLook, plan: &Plan, models: &[Model]) -> Result<(Model, Yard), String> {
    let area = (plan.root, plan.preset.size());
    let yard = |model: &Model| {
        let pile = match plan.drop {
            Some(drop) => Some(stacking::pile_at(look, model.size, drop)?),
            None => None,
        };
        Some((*model, stacking::yard(look, &plan.kinds, model.size, area, pile)?))
    };
    models.iter().find_map(yard).ok_or_else(|| {
        match plan.drop {
            Some(_) => "The stacking tile does not fit where the furni drop in this room: the floor is not level there. Choose another tile.",
            None => "There is no level floor in the room for the stacking tile.",
        }
        .into()
    })
}

/// Places the stacking tiles that the preset needs and the room does not have. The first one of all is then the one of the pile.
async fn bring_tiles(hand: &Hand, plan: &mut Plan, look: &RoomLook, tiles: &mut Vec<StackTile>) -> Result<(Yard, Vec<Asked>), String> {
    let mut models = helpers::at_hand(hand, plan, tiles).await;
    if models.is_empty() {
        return Err(match plan.tile {
            Some((width, length)) => {
                format!("There is no stacking tile of {width} x {length}, in the room or to place. Put one, or choose another size in the settings.")
            }
            None => "There is no stacking tile, in the room or to place. Put one in the room, 2 x 2 or larger is best.".into(),
        });
    }
    let mut bringing = Bringing::default();
    loop {
        let (main, yard) = yard_of(look, plan, &models)?;
        let is_there = |model: &Model| tiles.iter().chain(&bringing.brought).any(|tile| tile.class == model.class);
        let there: Vec<Model> = models.iter().filter(|model| is_there(model) || **model == main).copied().collect();
        let mut needed: Vec<Model> = Some(main).into_iter().filter(|main| !is_there(main)).collect();
        // The others are only asked for once.
        if bringing.is_new() {
            needed.extend(helpers::needed(hand, look, plan, &models, &there).await);
        }
        if !needed.is_empty() {
            hand.say("Placing the stacking tiles");
            let wanted = helpers::places_for(hand, look, plan, &needed, (main, yard.pile)).await;
            bringing.bring(hand, plan, &wanted).await;
        }
        if tiles.iter().chain(&bringing.brought).any(|tile| tile.class == main.class) {
            // One of the inventory can come at the height that it had.
            let seen = hand.look_at(bringing.brought.iter().map(|tile| tile.id).collect()).await;
            for tile in &bringing.brought {
                let floor = look.height(tile.home.x, tile.home.y).unwrap_or_default();
                if seen.get(&tile.id).is_none_or(|seen| (seen.z - f64::from(floor)).abs() > HEIGHT_SLACK) {
                    hand.send(Order::Raise { id: tile.id, centimeters: floor * 100 });
                    // The hotel does not hear two heights that come together.
                    hand.rest().await;
                }
            }
            tiles.append(&mut bringing.brought);
            tiles.sort_by_key(|tile| tile.class != main.class);
            return Ok((yard, bringing.late));
        }
        // The hotel does not give that one, so the pile is on another one.
        let is_silent = bringing.late.len() >= MOST_SILENT;
        models.retain(|model| {
            let is_there = tiles.iter().chain(&bringing.brought).any(|tile| tile.class == model.class);
            is_there || !(is_silent || needed.contains(model))
        });
        if models.is_empty() {
            return Err("The hotel does not place the stacking tile. Put one in the room, 2 x 2 or larger is best.".into());
        }
    }
}

impl Builder {
    pub async fn prepare(hand: Hand, mut plan: Plan) -> Result<Self, String> {
        let look = hand.look().await;
        let pieces = (look.furni.len() + plan.preset.furni.len()) / PIECES_AT_ONCE;
        hand.rest_after(pieces).await;
        let reserved: HashSet<i32> = plan.post_config.reserved_live_ids().into_iter().collect();
        let mut tiles = stacking::tiles(&look, &plan.kinds, plan.tile, &reserved);
        let (size, (x, y)) = (plan.preset.size(), plan.root);
        let base = look.lowest(plan.root, size).ok_or("There is no floor there.")?;
        hand.stand_on(base);
        expect(&hand, &plan);
        let is_outside = |furni: &&PresetFurni| look.height(x + furni.location.x, y + furni.location.y).is_none();
        let outside = plan.preset.furni.iter().filter(is_outside).count();
        if outside > 0 && !plan.skips_missing {
            return Err(format!("The preset does not fit there: {outside} furni would be outside the floor."));
        }
        hand.rest_after(pieces).await;
        let (yard, late) = bring_tiles(&hand, &mut plan, &look, &mut tiles).await?;
        hand.rest_after(pieces).await;

        // Build reusable room furni pool when `use_room_furni` is enabled, excluding stacking tiles and Post-Config reservations.
        let mut room_pool: HashMap<String, VecDeque<i32>> = HashMap::new();
        if plan.use_room_furni {
            let mut excluded: HashSet<i32> = tiles.iter().map(|t| t.id).collect();
            excluded.extend(plan.post_config.reserved_live_ids());
            let mut ids: Vec<(i32, &RoomFurni)> = look.furni.iter().map(|(&id, f)| (id, f)).collect();
            ids.sort_by_key(|(id, _)| *id);
            for (id, furni) in ids {
                if !excluded.contains(&id) {
                    room_pool.entry(furni.class.to_string()).or_default().push_back(id);
                }
            }
        }

        let note = |text: String| hand.note(Weight::Line, text);
        note(format!("The room is {} x {} and has {} furni", look.width, look.length, look.furni.len()));
        note(format!("The preset takes {} x {} tiles from {x}, {y}. Its lowest floor is {base}", size.0, size.1));
        if outside > 0 {
            hand.note(Weight::Trouble, format!("{outside} furni would be outside the floor"));
        }
        for StackTile { id, size: (width, length), home, is_brought, .. } in &tiles {
            let (x, y) = (home.x, home.y);
            note(match is_brought {
                true => format!("Stacking tile of {width} x {length} ({id}) placed at {x}, {y} for the building"),
                false => format!("Stacking tile of {width} x {length} ({id}) at {x}, {y}"),
            });
        }
        let (x, y) = yard.pile;
        note(match plan.drop {
            Some(_) => format!("The furni drop at {x}, {y}, the tile that you chose"),
            None => format!("The furni drop at {x}, {y}, the first free floor"),
        });
        let Pace { placing, moving, wired } = plan.pace;
        let checks = plan.checks;
        note(match placing {
            Some(placing) => format!("Pauses: placing {placing} ms, moving {moving} ms, wired {wired} ms. Checks: {checks}"),
            None => format!("Pauses: placing automatic, moving {moving} ms, wired {wired} ms. Checks: {checks}"),
        });
        let counts = Report { wanted: plan.preset.furni.len(), ..Report::default() };
        let stack_tile_delay_ms = f64::from(plan.pace.moving).max(STACK_DELAY_INIT_MS);
        let others = stacking::others(&look, &plan.kinds, &tiles);
        let area = (plan.root, size);
        let builder = Self {
            hand,
            plan,
            look,
            tiles,
            late,
            used: None,
            balky: None,
            yard,
            base,
            real: HashMap::new(),
            room_pool,
            deferred_wired: Vec::new(),
            deferred_chest_wired: Vec::new(),
            resolved_variables: HashMap::new(),
            renamed_scenes: HashMap::new(),
            states: HashMap::new(),
            fresh: HashSet::new(),
            stuck: HashSet::new(),
            turnable: HashSet::new(),
            stack_tile_delay_ms,
            last_wired_var_ms: -WIRED_VAR_GAP_MS,
            warned_uncovered: HashSet::new(),
            counts,
            refused: 0,
            denied: 0,
            others,
            last_raise: None,
            area,
            on_wall: HashMap::new(),
            is_live: false,
            settled: HashSet::new(),
            carried: HashSet::new(),
            slower_ms: 0.0,
            sent: Vec::new(),
            swaps: HashMap::new(),
            colours: HashMap::new(),
            is_checking: false,
        };
        builder.promise_to_return_tiles();
        Ok(builder)
    }

    pub fn farewell(&self) -> Vec<Order> {
        let mut orders = helpers::farewell(&self.tiles, &self.late);
        let back = |tile: &OtherTile| Some(Order::Raise { id: tile.id, centimeters: tile.keeps.filter(|_| tile.is_off)? });
        orders.extend(self.others.iter().filter_map(back));
        orders
    }

    /// The stacking tiles go home, or are picked up, although it is stopped.
    pub fn promise_to_return_tiles(&self) {
        self.hand.leave_with(self.farewell());
    }

    /// Takes note of a stacking tile that comes when nobody waits for it any more, to pick it up with the others.
    pub fn meet_late(&mut self, class: &str, at: (i32, i32), id: i32) {
        let is_it = |asked: &Asked| asked.model.class == class && (asked.place.x, asked.place.y) == at;
        if let Some(index) = self.late.iter().position(is_it) {
            let Asked { model, place } = self.late.remove(index);
            self.tiles.push(StackTile::brought(id, model, place));
            self.promise_to_return_tiles();
        }
    }

    pub fn report(&self) -> Report {
        let is_placed = |furni: &&PresetFurni| is_contract(&furni.class_name) && self.real.contains_key(&furni.id);
        let contracts = self.plan.preset.furni.iter().filter(is_placed).count();
        Report { placed: self.real.len(), contracts, ..self.counts.clone() }
    }

    pub fn note(&self, weight: Weight, text: impl Into<String>) {
        self.hand.note(weight, text);
    }

    pub fn kind(&self, class: &str) -> Option<&Kind> {
        self.plan.kinds.of(class)
    }

    pub fn name(&self, class: &str) -> String {
        self.kind(class).map_or(class, |kind| &kind.name).to_owned()
    }

    /// The name of a furni of the room with its number, to tell it from the others.
    pub fn title(&self, class: &str, id: i32) -> String {
        format!("{} ({id})", self.name(class))
    }

    pub fn target(&self, furni: &PresetFurni) -> Place {
        let (x, y) = self.plan.root;
        Place { x: x + furni.location.x, y: y + furni.location.y, direction: furni.rotation }
    }

    /// In hundredths of a tile.
    pub fn altitude(&self, z: f64) -> i32 {
        (z * 100.0).round() as i32 + self.base * 100
    }

    /// Looks again at the furni of the preset and at the stacking tiles.
    pub async fn refresh(&mut self) {
        let look = self.hand.look().await;
        (self.look.furni, self.look.people) = (look.furni, look.people);
    }

    pub async fn refresh_one(&mut self, id: i32) {
        self.look.furni.extend(self.hand.look_at(vec![id]).await);
    }

    pub fn seen(&self, id: i32) -> Option<&RoomFurni> {
        self.look.furni.get(&id)
    }

    /// Spaces `WiredSetObjectVariableValue` packets by at least 350 ms so Habbo never drops them.
    pub async fn throttle_wired_var(&mut self) {
        let elapsed = self.hand.now() - self.last_wired_var_ms;
        if elapsed < WIRED_VAR_GAP_MS {
            self.hand.sleep(WIRED_VAR_GAP_MS - elapsed).await;
        }
        self.last_wired_var_ms = self.hand.now();
    }

    /// Sends one throttled `WiredSetObjectVariableValue` packet for a floor furni.
    pub async fn send_wired_var(&mut self, furni_id: i32, variable_id: &str, value: i32, create: bool) {
        self.throttle_wired_var().await;
        self.hand.send(Order::SetFurniVariable { furni_id, variable_id: variable_id.to_owned(), value, create });
    }

    /// Places or snaps a furni to exact `(x, y, direction, centimeters)` via built-in wired variables `-120..-123`.
    pub async fn set_coords_by_wired(&mut self, id: i32, place: Place, centimeters: i32, move_xy: bool) {
        if move_xy {
            self.send_wired_var(id, "-120", place.x, false).await;
            self.send_wired_var(id, "-121", place.y, false).await;
            self.send_wired_var(id, "-122", place.direction, false).await;
        }
        self.send_wired_var(id, "-123", centimeters, false).await;
    }

    pub async fn put(&mut self, id: i32, place: Place) {
        if let Some(tile) = self.others.iter_mut().find(|tile| tile.id == id) {
            (tile.at, tile.height, tile.is_off) = (Some(place), None, true);
        }
        self.hand.send(Order::Move { id, place });
        self.hand.sleep(self.plan.pace.moving.into()).await;
    }

    /// Gives a height to a stacking tile. Of two heights that come together the hotel only hears the first, and the waits of the building
    /// can end together, so one for another tile really waits.
    pub async fn raise(&mut self, id: i32, centimeters: i32) {
        if self.last_raise.is_some_and(|(last, ms)| last != id && self.hand.now() < ms + STACK_DELAY_MIN_MS) {
            self.hand.rest().await;
        }
        self.last_raise = Some((id, self.hand.now()));
        self.hand.send(Order::Raise { id, centimeters });
        if let Some(tile) = self.tiles.iter_mut().find(|tile| tile.id == id) {
            tile.height = Some(centimeters);
        }
        if let Some(tile) = self.others.iter_mut().find(|tile| tile.id == id) {
            tile.height = Some(centimeters);
            if !std::mem::replace(&mut tile.is_off, true) && tile.keeps.is_some() {
                self.promise_to_return_tiles();
            }
        }
        self.hand.sleep(self.stack_tile_delay_ms).await;
    }

    pub fn is_other_tile(&self, id: i32) -> bool {
        self.others.iter().any(|tile| tile.id == id)
    }

    /// Keeps a stacking tile of the preset where a wired has to remember it.
    pub fn hold_tile(&mut self, id: i32) {
        self.others.iter_mut().filter(|tile| tile.id == id).for_each(|tile| tile.is_posed = true);
    }

    pub fn release_tiles(&mut self) {
        self.others.iter_mut().for_each(|tile| tile.is_posed = false);
    }

    /// What a stacking tile was last given, unless it has moved since.
    fn height_of(&self, id: i32) -> Option<i32> {
        let used = self.tiles.iter().find(|tile| tile.id == id).map(|tile| tile.height);
        used.or_else(|| self.others.iter().find(|tile| tile.id == id).map(|tile| tile.height)).flatten()
    }

    /// Gives a stacking tile that stays in the room the height that it has in the end.
    pub async fn leave_at(&mut self, id: i32, altitude: i32) {
        self.raise(id, altitude.clamp(0, MAX_STACK_TILE_CM)).await;
        if altitude > MAX_STACK_TILE_CM && self.plan.may_wire {
            self.send_wired_var(id, "-123", altitude, false).await;
        }
        if let Some(tile) = self.others.iter_mut().find(|tile| tile.id == id) {
            (tile.keeps, tile.is_off) = (Some(altitude), false);
        }
    }

    /// Takes note of the stacking tiles that have come since the furni were placed.
    fn meet_all_late(&mut self) {
        for added in self.hand.heard(|heard| std::mem::take(&mut heard.added)) {
            self.meet_late(&added.class, added.at, added.id);
        }
    }

    /// Looks where the stacking tiles are whose place is not known, at first and after a miss.
    async fn find_tiles(&mut self) {
        if !self.late.is_empty() {
            self.meet_all_late();
        }
        let lost = self.tiles.iter().filter(|tile| tile.at.is_none()).map(|tile| tile.id);
        let lost: Vec<i32> = lost.chain(self.others.iter().filter(|tile| tile.at.is_none()).map(|tile| tile.id)).collect();
        if lost.is_empty() {
            return;
        }
        let seen = self.hand.look_at(lost).await;
        let now = |at: Option<Place>, id| at.or_else(|| seen.get(&id).map(|tile: &RoomFurni| tile.place));
        self.tiles.iter_mut().for_each(|tile| tile.at = now(tile.at, tile.id));
        self.others.iter_mut().for_each(|tile| tile.at = now(tile.at, tile.id));
    }

    pub async fn put_tile(&mut self, index: usize, place: Place) -> bool {
        self.find_tiles().await;
        let StackTile { id, size, at, .. } = self.tiles[index];
        if at.is_some_and(|at| stacking::is_at(size, at, place)) {
            return true;
        }
        let verify_arrival = self.is_checking;
        self.put(id, place).await;
        if verify_arrival && !self.follow_tile(id, size, place).await {
            let Place { x, y, .. } = place;
            self.note(Weight::Trouble, format!("The stacking tile does not go to {x}, {y}"));
            (self.tiles[index].at, self.tiles[index].height) = (None, None);
            return false;
        }
        (self.tiles[index].at, self.tiles[index].height) = (Some(place), None);
        true
    }

    /// Whether the stacking tile is where it was asked to go. It is asked again when it is not.
    async fn follow_tile(&mut self, id: i32, size: (i32, i32), place: Place) -> bool {
        for tried in 1..=TILE_TRIES {
            let end = self.hand.now() + TILE_MOVES_MS;
            loop {
                self.refresh_one(id).await;
                if self.seen(id).is_some_and(|tile| stacking::is_at(size, tile.place, place)) {
                    return true;
                }
                if self.hand.now() >= end {
                    break;
                }
                self.hand.sleep(LOOK_AGAIN_MS).await;
            }
            if tried < TILE_TRIES {
                self.put(id, place).await;
            }
        }
        false
    }

    /// Takes the other stacking tiles from where a furni goes, as with two of them under it the hotel can take the height of either one.
    /// It gives back those that stay there, which need the same height.
    async fn clear_way(&mut self, used: usize, id: i32, target: (i32, i32), size: (i32, i32)) -> Vec<i32> {
        let mut stay = Vec::new();
        let is_under = |at: Option<Place>, tile| at.is_some_and(|at| stacking::overlaps(at, tile, target, size));
        for index in (0..self.tiles.len()).filter(|index| *index != used) {
            let StackTile { id: other, size: tile, home, at, .. } = self.tiles[index];
            if !is_under(at, tile) {
                continue;
            }
            let is_gone = match stacking::aside(&self.look, tile, Some(home), (target, size), self.area) {
                Some(place) => self.put_tile(index, place).await,
                None => false,
            };
            if !is_gone {
                stay.push(other);
            }
        }
        for index in 0..self.others.len() {
            let OtherTile { id: other, size: tile, at, keeps, is_posed, .. } = self.others[index];
            if other == id || !is_under(at, tile) {
                continue;
            }
            let goes = if keeps.is_some() || is_posed { None } else { stacking::aside(&self.look, tile, None, (target, size), self.area) };
            match goes {
                Some(place) => self.put(other, place).await,
                None => stay.push(other),
            }
        }
        stay
    }

    /// Moves a furni with one stacking tile under it, at the requested height, and no other one there.
    /// Falls back to `-120..-123` wired variables if no stacking tile can cover the target tile, and
    /// snaps altitudes > 40.00 via `-123`.
    pub async fn put_stacked(&mut self, id: i32, place: Place, altitude: Option<i32>) -> bool {
        let size = self.seen(id).map_or((1, 1), |furni| turned(self.plan.kinds.size(&furni.class), place.direction));
        self.find_tiles().await;
        self.used = None;
        let balky = self.balky.take();
        if let Some((index, at)) = stacking::under(&self.look, &self.tiles, (place.x, place.y), size, balky) {
            self.used = Some((index, at));
            if !self.put_tile(index, at).await && self.is_checking {
                return false;
            }
            let stay = self.clear_way(index, id, (place.x, place.y), size).await;
            if let Some(tile_cm) = altitude.map(|centimeters| centimeters.clamp(0, MAX_STACK_TILE_CM)) {
                for under in std::iter::once(self.tiles[index].id).chain(stay) {
                    if self.height_of(under) != Some(tile_cm) {
                        self.raise(under, tile_cm).await;
                    }
                }
            }
            self.put(id, place).await;
            if let Some(centimeters) = altitude.filter(|&cm| cm > MAX_STACK_TILE_CM)
                && self.plan.may_wire
            {
                self.send_wired_var(id, "-123", centimeters, false).await;
            }
            return true;
        }
        let Some(centimeters) = altitude else {
            self.put(id, place).await;
            return true;
        };
        if self.warned_uncovered.insert((place.x, place.y)) {
            self.note(Weight::Trouble, format!("No stacking tile can cover {}, {}", place.x, place.y));
        }
        if self.plan.may_wire {
            self.set_coords_by_wired(id, place, centimeters, true).await;
            true
        } else {
            false
        }
    }

    /// Whether the last furni was put with a stacking tile, or would have been.
    pub fn has_used_tile(&self) -> bool {
        self.used.is_some()
    }

    /// Forgets cached stacking tile positions and heights so the next move verifies them fresh.
    pub fn forget_tiles(&mut self) {
        for tile in &mut self.tiles {
            (tile.at, tile.height) = (None, None);
        }
        self.others.iter_mut().for_each(|tile| (tile.at, tile.height) = (None, None));
    }

    /// The furni of the room that a wired of the preset chooses, on the floor or on the walls.
    pub fn chosen(&self, number: i32) -> Option<i32> {
        self.real.get(&number).or_else(|| self.on_wall.get(&number)).copied()
    }

    /// A furni is not where it was put with a stacking tile. When that tile did not go there either, the next try is with another one.
    /// The log says how, to know why when many do.
    pub async fn doubt_tiles(&mut self, missed: i32) {
        if let Some((index, at)) = self.used.take() {
            let size = self.tiles[index].size;
            if let Some(RoomFurni { place: Place { x, y, .. }, z, .. }) = self.seen(missed) {
                let ((width, length), Place { x: over, y: down, .. }) = (size, at);
                self.note(
                    Weight::Detail,
                    format!("Missed: it is at {x}, {y} at height {z:.2}, with the stacking tile of {width} x {length} at {over}, {down}"),
                );
            }
            let id = self.tiles[index].id;
            self.refresh_one(id).await;
            let is_there = self.seen(id).is_some_and(|tile| stacking::is_at(size, tile.place, at));
            self.balky = (!is_there).then_some(index);
        }
        self.forget_tiles();
        // Somebody may have gone where a stacking tile has to go.
        self.look.people = self.hand.look_with(Wish::People).await.people;
        self.stack_tile_delay_ms = (self.stack_tile_delay_ms * 2.0).min(STACK_DELAY_MAX_MS);
    }

    /// The stacking tiles of the player go home, and those that were placed for the building are picked up. Those of the preset are not
    /// among them. Those that only stayed there have their own height again.
    pub async fn return_tiles(&mut self) {
        for (id, home) in self.tiles.iter().filter(|tile| !tile.is_brought).map(|tile| (tile.id, tile.home)).collect::<Vec<_>>() {
            self.put(id, home).await;
        }
        for (id, height) in self.others.iter().filter(|tile| tile.is_off).filter_map(|tile| Some((tile.id, tile.keeps?))).collect::<Vec<_>>() {
            self.leave_at(id, height).await;
        }
        self.forget_tiles();
        self.pick_up_brought().await;
    }

    async fn pick_up_brought(&mut self) {
        self.meet_all_late();
        (self.used, self.balky) = (None, None);
        let (brought, yours): (Vec<_>, Vec<_>) = std::mem::take(&mut self.tiles).into_iter().partition(|tile| tile.is_brought);
        self.pick_up(brought.iter().map(|tile| tile.id).collect()).await;
        self.tiles = yours;
        self.hand.leave_with(helpers::farewell(&[], &self.late));
    }

    /// Picks up those that have come since the others were.
    pub async fn pick_up_late(&mut self) {
        if !self.late.is_empty() {
            self.pick_up_brought().await;
        }
    }

    /// Picks these up, and asks again for those that stay.
    async fn pick_up(&mut self, mut left: Vec<i32>) {
        if left.is_empty() {
            return;
        }
        let count = left.len();
        self.note(Weight::Title, format!("Picking up the {count} stacking tiles that were placed for the building"));
        self.hand.say("Picking up the stacking tiles");
        for _ in 0..TILE_TRIES {
            for &id in &left {
                self.hand.send(Order::PickUp(id));
                self.hand.sleep(self.plan.pace.moving.into()).await;
            }
            let end = self.hand.now() + PICKED_UP_MS;
            loop {
                let seen = self.hand.look_at(left.clone()).await;
                left.retain(|id| seen.contains_key(id));
                if left.is_empty() || self.hand.now() >= end {
                    break;
                }
                self.hand.sleep(LOOK_AGAIN_MS).await;
            }
            if left.is_empty() {
                break;
            }
        }
        for tile in self.hand.look_at(left).await.into_values() {
            let Place { x, y, .. } = tile.place;
            self.note(Weight::Trouble, format!("The hotel does not take away the stacking tile at {x}, {y}"));
            self.counts.left_tiles.push((x, y));
        }
    }
}
