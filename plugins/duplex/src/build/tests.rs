use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::task::Poll;

use super::*;
use plugins::prelude::{Duration, FurniId};

use crate::area::Area;
use crate::capture::{Capture, Captured, capture};
use crate::dialogs;
use crate::format::tests::{read_now, write_now};
use crate::labels::{self, Label, Labels};
use crate::look::{Dress, Kind, Place, RoomFurni, RoomLook, turned};
use crate::pack::{pack_now, unpack};
use crate::post_config::{FurniOverride, PostConfig};
use crate::progress::Gauge;
use crate::room_copy::RoomSettingsInfo;
use crate::script::{Added, Arrival, Carry, Clicked, Job, Note, Order, Saved, Weight, Wish};
use crate::special::{AreaHideSpec, ChestSpec, LinkConfigReply, LinkOpReply, WiredLinkNetwork};
use crate::stock::Supply;
use crate::walls::{Aim, Hook};
use crate::wired::{Extra, InputSources, Named, ValidationError, WiredKind, WiredSettings};
use plugins::packets::Fields;

const STEP_MS: f64 = 50.0;
const TILE: &str = "tile_stackmagic2";
const AREA_SELECTOR: &str = "wf_slc_furni_area";
const CHAIR: &str = "chair";
const ROLLER: &str = "hc_rllr";
const TRIGGER: &str = "wf_trg_enter_room";
const SNAPSHOT: &str = "wf_act_match_to_sshot";
const VARIABLE: &str = "wf_var_room";
const BACKGROUND: &str = "ads_background";
const CONDITION: &str = "wf_cnd_has_var";
const PAINTED: &str = "recolorable_block";
const LAMP: &str = "wall_lamp";
const MIRROR: &str = "wall_mirror";
const PHOTO: &str = "photo";
const VIOLET_POLE: &str = "bc_stick*10";
const ANY_POLE: &str = "bc_stick_recolorable";
const VIOLET: [u8; 3] = [131, 90, 177];
const MENU: &str = "wf_xtra_context_menu_item";
const CLICK: &str = "wf_trg_click_context_menu";
const WAITS: &str = "wf_trg_ui_input";
const SCENE: &str = "wf_ui_cutscene_options";
const WARNING: &str = "wf_ui_warning";
const CONTRACT: &str = "wf_contract_payment";
const LABEL: &str = "wf_label";
const OLD_CONDITION: &str = "wf_proto_cnd_trggrer_on_frn";
const GROUP_COND: &str = "wf_cnd_actor_in_group";
const AREA_HIDE: &str = "conf_area_hide";
const CHEST: &str = "wf_storage_furni1";
const LINK: &str = "wf_link_sender";
const DICE: &str = "edicehc";
const SIT: &str = "room_invisible_sit_tile";
const PLACER: &str = "wf_act_place_furni";
const BOARD: &str = "wf_xtra_var_leaderboard";

fn kinds() -> Rc<Kinds> {
    let kind = |class: &str, size, is_lent| Kind {
        class: class.into(),
        name: class.into(),
        size,
        is_lent,
        colour: (class == VIOLET_POLE).then_some(VIOLET),
    };
    let lent = [CHAIR, ROLLER, TRIGGER, SNAPSHOT, VARIABLE, CONDITION, PAINTED, MENU, CLICK, VIOLET_POLE, ANY_POLE];
    let lent = lent.into_iter().chain([WAITS, SCENE, WARNING, CONTRACT, OLD_CONDITION, LABEL, GROUP_COND, AREA_HIDE, CHEST, LINK, DICE, SIT, PLACER, BOARD]);
    let lent = lent.map(|class| kind(class, (1, 1), true));
    Rc::new(
        Kinds::new(lent.chain([kind(TILE, (2, 2), false), kind(BACKGROUND, (1, 1), false), kind(AREA_SELECTOR, (1, 1), true)]))
            .with_walls([kind(LAMP, (1, 1), true), kind(MIRROR, (1, 1), true), kind(PHOTO, (1, 1), false)]),
    )
}

/// Two heights that come closer than this are together.
const TOGETHER_MS: f64 = 25.0;

/// A hotel that does what it is asked for a little later, as the real one.
pub struct Hotel {
    kinds: Rc<Kinds>,
    stateful: HashSet<String>,
    pub look: RoomLook,
    boxes: Vec<(WiredKind, WiredSettings)>,
    /// The windows, with what they have.
    dialogs: HashMap<i32, Vec<u8>>,
    /// The classes that show nothing when they are opened.
    shows_no: Vec<&'static str>,
    labels: HashMap<i32, Label>,
    refuses_dialogs: bool,
    stock: Vec<(i32, &'static str)>,
    lent: Vec<(String, Option<[u8; 3]>)>,
    next_id: i32,
    /// The height that each stacking tile was given.
    heights: HashMap<i32, f64>,
    /// When each one was given it last, and when the hotel heard the last height of all.
    raised: HashMap<i32, f64>,
    last_raise: f64,
    /// How many heights it did not hear, as they came together with another one.
    unheard: usize,
    /// The furni that went where there were several stacking tiles.
    doubled: Vec<(i32, Place)>,
    names: Vec<(String, String)>,
    saves: Vec<(f64, WiredKind)>,
    poses: Vec<(i32, RoomFurni)>,
    refuses_offers: bool,
    /// What the club says it lends and never does.
    gives_no: &'static str,
    /// Whether what it lends comes without its colour.
    forgets_colours: bool,
    /// How many times the stacking tile stays where it was, after this many moves.
    stuck_tile: (usize, usize),
    is_silent: bool,
    /// How many moves on the walls it forgets.
    deaf_moves: usize,
    /// How many times the look of a label was asked for.
    looks: usize,
    loses_moves_of: Option<i32>,
    dropped: HashSet<(i32, i32)>,
    room_for: usize,
    /// What the plugin heard of the walls, unless it does not save them.
    walls: Option<Walls>,
    /// What hangs in the room: its class, its place, its text and its state.
    on_wall: BTreeMap<i32, (String, Hook, String, i32)>,
    /// Yours for the walls, with their text.
    frames: Vec<(i32, &'static str, &'static str)>,
    /// Where the player clicks each time, and with nothing gives up.
    clicks: VecDeque<Option<&'static str>>,
    /// The tiles of the floor that the player clicks before that.
    floor_clicks: VecDeque<Aim>,
    carried: Vec<(String, bool)>,
    taken_down: Vec<i32>,
    facings: Facings,
    refusal: &'static str,
    too_fast_ms: f64,
    last_placed: f64,
    notes: Vec<Note>,
    /// What was asked for the room, and the faults of the hotel.
    floor_updates: Vec<String>,
    room_settings_saved: Vec<RoomSettingsInfo>,
    guild_updates: Vec<String>,
    area_hides: Vec<(i32, AreaHideSpec, (i32, i32))>,
    chest_prefs: Vec<(i32, ChestSpec)>,
    chest_opts: Vec<(i32, ChestSpec)>,
    link_saves: Vec<(i32, String, bool)>,
    furni_vars_set: Vec<(i32, String, i32, bool)>,
    clamp_sources_to: Option<usize>,
    fail_action_once_with_conflict: bool,
    fail_wired_key_once: Option<&'static str>,
    live_room_settings: Option<RoomSettingsInfo>,
    used_furni: Vec<i32>,
    /// When set, `SetState` (-110) is ignored for these classes so `UseFurniture` fallback is exercised.
    ignores_var_state: HashSet<String>,
    /// When true, `SetFurniVariable` handles `-120..-123` to snap live furni position/height.
    handles_wired_coords: bool,
    /// When true, moving without a covering stacking tile stacks naturally (+1.0) and blocks on `non_stackable_top` classes.
    realistic_stacking: bool,
    non_stackable_top: HashSet<String>,
    /// When true, `UpdateFloor` actually replaces `self.look.floor` with the parsed layout.
    applies_floor_to_look: bool,
    /// Optional dropped first furni-var write to test holder verification retries.
    drop_first_furni_var: bool,
    /// What each wired remembers of its furni, as they were when it was last saved well.
    snapshots: HashMap<i32, Vec<(i32, RoomFurni)>>,
    /// These do nothing with `UseFurniture`, as dice when the player is not beside them.
    still_on_use: HashSet<String>,
    /// So long after it is asked, `SetState` (-110) changes the state, as on a busy hotel.
    var_state_delay_ms: f64,
    /// The states that `SetState` changes later, when they are due.
    later_states: Vec<(f64, i32, i32)>,
    /// With more than 0, every move of a furni with this number is lost, as on a hotel that drops packets.
    loses_every_move: usize,
    moves: usize,
    /// So many moves of furni are lost at first.
    loses_first_moves: usize,
    /// The same for every move and every height, of the stacking tiles too.
    loses_every_order: usize,
    orders: usize,
    /// Each time that it was asked for so many things, it is late by so much.
    lag: (usize, f64),
    /// The states that the furni with states have when they are placed, in turn, and then 0.
    first_states: VecDeque<i32>,
    /// The furni whose state was asked for with the wired.
    asked_states: Vec<i32>,
    /// What the player sees of the work, and each time that it goes on, in seconds.
    gauge: Gauge,
    percents: Vec<(f64, u32)>,
    /// The furni of the preset that were told to be in their places.
    arrived: Vec<i32>,
    base: Option<i32>,
    /// The hotel fails when it is asked for one of this class, and says nothing else.
    fails_at: &'static str,
    /// How many times a wired remembers its first furni one tile aside.
    misrecords: usize,
    /// Whether the hotel shows no wired that is opened.
    hides_wired: bool,
    /// It says nothing when one of this class is saved.
    deaf_to: &'static str,
    /// What it answers when the settings of a link are saved.
    link_result: i32,
    /// Once the first trigger is in its place, the wired of the preset take the furni of this class there.
    takes: Option<(&'static str, Place)>,
    /// The stacking tiles that the preset has come at 1.20, as those of the inventory.
    own_tiles_raise: bool,
    /// The stacking tiles that were picked up.
    picked_up: Vec<i32>,
    /// So long after they are asked for, the stacking tiles of the club come.
    tile_delay_ms: f64,
    coming: Vec<(f64, String, Place)>,
    /// The classes of the club that it refuses.
    refuses_class: Vec<&'static str>,
    /// Where somebody is and the plugin does not know it yet.
    hidden_people: Vec<(i32, i32)>,
    /// The stacking tiles that moved, and how many times one could not.
    tile_moves: Vec<(i32, Place)>,
    barred: usize,
    /// How many times it does not hear that one is picked up.
    deaf_pick_ups: usize,
    /// How many times it was asked for something that is not on the walls.
    asked: usize,
    /// What the work left to do when it ended.
    farewell: Vec<Order>,
    /// How often the work goes on.
    step_ms: f64,
}

fn place(x: i32, y: i32, direction: i32) -> Place {
    Place { x, y, direction }
}

fn settings(id: i32, kind: WiredKind) -> WiredSettings {
    let extra = match kind {
        WiredKind::Action => Extra::Delay(0),
        WiredKind::Condition => Extra::Quantifier(0),
        WiredKind::Selector => Extra::Selector { filter: false, inverse: false },
        _ => Extra::None,
    };
    WiredSettings { id, extra, ..WiredSettings::default() }
}

/// The text of a wired that remembers its furni, as the hotel shows it when it is opened.
fn told_by_the_hotel(kept: &[(i32, RoomFurni)]) -> String {
    let one = |(id, furni): &(i32, RoomFurni)| {
        let state = furni.state.map_or("N".to_owned(), |state| state.to_string());
        let Place { x, y, direction } = furni.place;
        format!("{id},{state},{direction},{x},{y},{}", (furni.z * 100.0).round())
    };
    kept.iter().map(one).collect::<Vec<_>>().join(";")
}

impl Hotel {
    fn new(width: i32, length: i32, floor: i32) -> Self {
        Self::with(kinds(), [CHAIR.to_owned()].into(), (width, length), floor)
    }

    pub fn with(kinds: Rc<Kinds>, stateful: HashSet<String>, (width, length): (i32, i32), floor: i32) -> Self {
        let floors = vec![Some(floor); (width * length) as usize];
        let mut look = RoomLook { width, length, floor: floors.into(), ..RoomLook::default() };
        let tile = RoomFurni { class: TILE.into(), place: place(width - 2, length - 2, 0), z: f64::from(floor), state: None };
        look.furni.insert(1, tile);
        Self {
            kinds,
            stateful,
            look,
            boxes: Vec::new(),
            dialogs: HashMap::new(),
            labels: HashMap::new(),
            shows_no: Vec::new(),
            refuses_dialogs: false,
            stock: Vec::new(),
            lent: Vec::new(),
            next_id: 500,
            heights: HashMap::from([(1, 0.0)]),
            raised: HashMap::new(),
            last_raise: f64::NEG_INFINITY,
            unheard: 0,
            doubled: Vec::new(),
            names: Vec::new(),
            saves: Vec::new(),
            poses: Vec::new(),
            refuses_offers: false,
            gives_no: "",
            forgets_colours: false,
            stuck_tile: (0, 0),
            is_silent: false,
            deaf_moves: 0,
            looks: 0,
            loses_moves_of: None,
            dropped: HashSet::new(),
            room_for: usize::MAX,
            walls: Some(Walls::default()),
            on_wall: BTreeMap::new(),
            frames: Vec::new(),
            clicks: VecDeque::new(),
            floor_clicks: VecDeque::new(),
            carried: Vec::new(),
            taken_down: Vec::new(),
            facings: Facings::new(),
            refusal: "room.error.max_furniture",
            too_fast_ms: 0.0,
            last_placed: -1_000.0,
            notes: Vec::new(),
            floor_updates: Vec::new(),
            room_settings_saved: Vec::new(),
            guild_updates: Vec::new(),
            area_hides: Vec::new(),
            chest_prefs: Vec::new(),
            chest_opts: Vec::new(),
            link_saves: Vec::new(),
            furni_vars_set: Vec::new(),
            clamp_sources_to: None,
            fail_action_once_with_conflict: false,
            fail_wired_key_once: None,
            live_room_settings: None,
            used_furni: Vec::new(),
            ignores_var_state: HashSet::new(),
            handles_wired_coords: true,
            realistic_stacking: false,
            non_stackable_top: HashSet::new(),
            applies_floor_to_look: false,
            drop_first_furni_var: false,
            snapshots: HashMap::new(),
            still_on_use: HashSet::new(),
            var_state_delay_ms: 0.0,
            later_states: Vec::new(),
            loses_every_move: 0,
            moves: 0,
            loses_first_moves: 0,
            step_ms: STEP_MS,
            loses_every_order: 0,
            orders: 0,
            lag: (usize::MAX, 0.0),
            first_states: VecDeque::new(),
            asked_states: Vec::new(),
            gauge: Gauge::default(),
            percents: Vec::new(),
            arrived: Vec::new(),
            base: None,
            fails_at: "",
            misrecords: 0,
            hides_wired: false,
            deaf_to: "",
            link_result: 0,
            takes: None,
            own_tiles_raise: false,
            picked_up: Vec::new(),
            tile_delay_ms: 0.0,
            coming: Vec::new(),
            refuses_class: Vec::new(),
            hidden_people: Vec::new(),
            tile_moves: Vec::new(),
            barred: 0,
            deaf_pick_ups: 0,
            asked: 0,
            farewell: Vec::new(),
        }
    }

    fn seen(&self, wish: &Wish) -> RoomLook {
        let furni = |is_seen: &dyn Fn(i32, &RoomFurni) -> bool| {
            let all = self.look.furni.iter().filter(|(id, furni)| is_seen(**id, furni));
            RoomLook { furni: all.map(|(id, furni)| (*id, furni.clone())).collect(), ..RoomLook::default() }
        };
        match wish {
            Wish::Floor => RoomLook { furni: HashMap::new(), dress: HashMap::new(), ..self.look.clone() },
            Wish::People => RoomLook { people: self.look.people.clone(), ..RoomLook::default() },
            Wish::Around((x, y), reach) => furni(&|_, furni| (furni.place.x - x).abs().max((furni.place.y - y).abs()) <= *reach),
            Wish::Furni(ids) => furni(&|id, _| ids.contains(&id)),
            Wish::Dress(ids) => {
                let dress = self.look.dress.iter().filter(|(id, _)| ids.contains(id));
                RoomLook { dress: dress.map(|(id, dress)| (*id, dress.clone())).collect(), ..RoomLook::default() }
            }
            Wish::FurniValues(_) => RoomLook::default(),
            Wish::ToHang(class) => {
                RoomLook { owned: self.frames.iter().find(|(_, own, _)| own == class).map(|(item, ..)| *item), ..RoomLook::default() }
            }
            Wish::OnWall(ids) => {
                let seen = self.on_wall.iter().filter(|(id, _)| ids.contains(id));
                RoomLook { on_wall: seen.map(|(id, (class, _, _, state))| (*id, (class.clone(), *state))).collect(), ..RoomLook::default() }
            }
            Wish::Facings(_) => RoomLook { facings: self.facings.clone(), ..RoomLook::default() },
            Wish::Owned(class) => {
                let owned = self.stock.iter().find(|(_, own)| own == class).map(|(item, _)| *item);
                RoomLook { owned, ..RoomLook::default() }
            }
        }
    }

    fn add(&mut self, id: i32, class: &str, at: Place, z: f64, state: Option<i32>) {
        self.look.furni.insert(id, RoomFurni { class: class.into(), place: at, z, state });
        if let Some(kind) = WiredKind::of(class) {
            self.boxes.push((kind, settings(id, kind)));
        }
    }

    fn has_scene(&self, id: i32, settings: &[u8]) -> bool {
        let scene = dialogs::scene(settings);
        scene.is_some() && self.dialogs.iter().any(|(other, settings)| *other != id && dialogs::scene(settings) == scene)
    }

    fn wired(&mut self, id: i32) -> &mut (WiredKind, WiredSettings) {
        self.boxes.iter_mut().find(|(_, wired)| wired.id == id).unwrap()
    }

    /// The stacking tiles under all of a furni.
    fn all_under(&self, id: i32, at: Place) -> HashSet<i32> {
        let (width, length) = self.look.furni.get(&id).map_or((1, 1), |furni| turned(self.kinds.size(&furni.class), at.direction));
        let all = (at.x..at.x + width).flat_map(|x| (at.y..at.y + length).map(move |y| Place { x, y, ..at }));
        all.flat_map(|at| self.tiles_under(id, at).collect::<Vec<_>>()).collect()
    }

    /// Where a furni goes on the stacking tiles. With several under the same tile of the floor the hotel takes the one whose height is
    /// the oldest, and for a large furni the highest of its tiles: that explains every height of a real building of 1,086 furni.
    fn top(&self, id: i32, at: Place) -> f64 {
        let (width, length) = self.look.furni.get(&id).map_or((1, 1), |furni| turned(self.kinds.size(&furni.class), at.direction));
        let when = |tile: &i32| self.raised.get(tile).copied().unwrap_or(f64::NEG_INFINITY);
        let height = |x: i32, y: i32| {
            let under = self.tiles_under(id, Place { x, y, ..at }).min_by(|one, other| when(one).total_cmp(&when(other)).then(one.cmp(other)));
            under.map_or_else(|| self.look.height(x, y).map(f64::from), |tile| self.heights.get(&tile).copied())
        };
        let all = (at.x..at.x + width).flat_map(|x| (at.y..at.y + length).map(move |y| (x, y)));
        all.filter_map(|(x, y)| height(x, y)).reduce(f64::max).unwrap_or_default()
    }

    fn is_tile(&self, id: i32) -> bool {
        self.look.furni.get(&id).is_some_and(|furni| stacking::is_stack_tile(&furni.class))
    }

    /// The other stacking tiles that are under this tile of the room.
    fn tiles_under(&self, id: i32, at: Place) -> impl Iterator<Item = i32> {
        let is_under = move |tile: &RoomFurni| stacking::overlaps(tile.place, self.kinds.size(&tile.class), (at.x, at.y), (1, 1));
        self.look.furni.iter().filter(move |(other, tile)| **other != id && self.is_tile(**other) && is_under(tile)).map(|(other, _)| *other)
    }

    /// Whether a stacking tile would be where somebody is, or out of the floor.
    fn is_barred(&self, class: &str, at: Place) -> bool {
        let size = self.kinds.size(class);
        let is_on = |person: &(i32, i32)| stacking::overlaps(at, size, *person, (1, 1));
        stacking::is_stack_tile(class) && (self.look.people.iter().chain(&self.hidden_people).any(is_on) || !self.look.is_level((at.x, at.y), turned(size, at.direction)))
    }

    fn put<T>(&mut self, job: &Job<T>, class: &str, at: Place) {
        if self.room_for == 0 {
            return job.heard(|heard| heard.refuse(format!("furni_placement_error {}", self.refusal)));
        }
        if self.is_barred(class, at) {
            return job.heard(|heard| heard.refuse("furni_placement_error cant_set_item".into()));
        }
        self.room_for -= 1;
        self.dropped.insert((at.x, at.y));
        self.next_id += 1;
        let (id, mut z) = (self.next_id, self.top(self.next_id, at));
        if self.own_tiles_raise && stacking::is_stack_tile(class) {
            z = 1.2;
        }
        if stacking::is_stack_tile(class) {
            self.heights.insert(id, z);
        }
        let state = self.stateful.contains(class).then(|| self.first_states.pop_front().unwrap_or_default());
        self.add(id, class, at, z, state);
        job.heard(|heard| heard.added.push_back(Added { id, class: class.into(), at: (at.x, at.y) }));
    }

    /// Hangs one of yours, or one of the club.
    fn hang<T>(&mut self, job: &Job<T>, from: Supply, class: &str, hook: Hook) {
        let (class, text) = match from {
            Supply::Owned(item) => {
                let index = self.frames.iter().position(|(own, ..)| *own == item).unwrap();
                let (_, class, text) = self.frames.remove(index);
                (class, text)
            }
            Supply::Lent => (class, "0"),
        };
        self.next_id += 1;
        let id = self.next_id;
        self.on_wall.insert(id, (class.to_owned(), hook, text.to_owned(), 0));
        let arrival = Arrival { id, class: class.to_owned(), hook, text: text.to_owned(), state: 0, is_yours: true };
        job.heard(|heard| heard.hung.push_back(arrival));
    }

    fn click<T>(&mut self, job: &Job<T>, Carry { what, goes, group, .. }: Carry) {
        self.carried.push((what.class.to_string(), goes.is_some()));
        assert_eq!(group.is_empty(), goes.is_some());
        if !group.is_empty()
            && let Some(aim) = self.floor_clicks.pop_front()
        {
            return job.heard(|heard| heard.clicked = Some(Clicked::Around(aim)));
        }
        let Some(place) = self.clicks.pop_front().expect("the player is not asked again") else {
            return job.heard(|heard| heard.clicked = Some(Clicked::GivenUp));
        };
        let hook = goes.unwrap_or(Hook::read(place).unwrap());
        job.heard(|heard| {
            if what.from == Supply::Lent {
                heard.offers.insert(what.class.to_string(), 88);
            }
            heard.clicked = Some(Clicked::Hung(hook));
        });
        self.hang(job, what.from, &what.class, hook);
    }

    fn answer<T>(&mut self, now: f64, job: &Job<T>, order: Order) {
        if matches!(order, Order::PlaceOwned { .. } | Order::PlaceLent { .. }) {
            let passed = now - std::mem::replace(&mut self.last_placed, now);
            if passed < self.too_fast_ms {
                let why = "furni_placement_error message=${room.error.placements_too_fast}";
                return job.heard(|heard| heard.refuse(why.into()));
            }
        }
        if self.loses_every_order > 0 && matches!(order, Order::Move { .. } | Order::Raise { .. }) {
            self.orders += 1;
            if self.orders.is_multiple_of(self.loses_every_order) {
                return;
            }
        }
        match order {
            Order::PlaceOwned { item, place } => {
                let index = self.stock.iter().position(|(owned, _)| *owned == item).unwrap();
                let (_, class) = self.stock.remove(index);
                job.heard(|heard| heard.gone.push(item));
                self.put(job, class, place);
            }
            Order::PlaceLent { .. } if self.refuses_offers => {}
            Order::PlaceLent { class, .. } if self.refuses_class.contains(&&*class) => {
                job.heard(|heard| heard.refuse(format!("furni_placement_error {}", self.refusal)));
            }
            Order::PlaceLent { class, place, .. } if self.tile_delay_ms > 0.0 && stacking::is_stack_tile(&class) => {
                self.coming.push((now + self.tile_delay_ms, class.to_string(), place));
            }
            Order::PlaceLent { class, .. } if &*class == self.gives_no => {}
            Order::PlaceLent { class, .. } if &*class == self.fails_at => job.heard(|heard| heard.failures += 1),
            Order::PlaceLent { class, place, colour } => {
                assert!(self.kinds.of(&class).unwrap().is_lent);
                self.lent.push((class.to_string(), colour));
                self.put(job, &class, place);
                if let Some(colour) = colour.filter(|_| !self.forgets_colours) {
                    self.look.dress.insert(self.next_id, Dress::Colour(colour));
                }
            }
            Order::Paint { id, colour } => _ = self.look.dress.insert(id, Dress::Colour(colour)),
            Order::Move { id, place } if self.look.furni.get(&id).is_some_and(|furni| self.is_barred(&furni.class, place)) => self.barred += 1,
            Order::Move { id: 1, .. } if self.stuck_tile.0 == 0 && self.stuck_tile.1 > 0 => self.stuck_tile.1 -= 1,
            Order::Move { id, place } => {
                if self.is_tile(id) {
                    self.tile_moves.push((id, place));
                    // One that moves is on the floor again.
                    self.heights.insert(id, self.look.height(place.x, place.y).map_or(0.0, f64::from));
                }
                self.stuck_tile.0 = self.stuck_tile.0.saturating_sub(usize::from(id == 1));
                if !self.is_tile(id) && self.loses_every_move > 0 {
                    self.moves += 1;
                    if self.moves.is_multiple_of(self.loses_every_move) {
                        return;
                    }
                }
                if !self.is_tile(id) && self.loses_first_moves > 0 {
                    self.loses_first_moves -= 1;
                    return;
                }
                let is_floor = self.look.height(place.x, place.y).is_some();
                if is_floor && self.loses_moves_of.take_if(|lost| *lost == id).is_none() {
                    let on_tile = self.tiles_under(id, place).next().is_some();
                    if !self.is_tile(id) && self.all_under(id, place).len() > 1 {
                        self.doubled.push((id, place));
                    }
                    if self.realistic_stacking && !self.is_tile(id) && !on_tile {
                        // Without a covering stacking tile, Habbo refuses moves onto non-stackable tops
                        // and otherwise stacks naturally (+1.0 per existing item on that tile).
                        let on_dest: Vec<&RoomFurni> = self
                            .look
                            .furni
                            .iter()
                            .filter(|&(&other_id, f)| other_id != id && (f.place.x, f.place.y) == (place.x, place.y))
                            .map(|(_, f)| f)
                            .collect();
                        if on_dest.iter().any(|f| self.non_stackable_top.contains(&*f.class)) {
                            return;
                        }
                        let floor_z = f64::from(self.look.height(place.x, place.y).unwrap());
                        let z = on_dest.iter().map(|f| f.z + 1.0).fold(floor_z, f64::max);
                        let furni = self.look.furni.get_mut(&id).unwrap();
                        (furni.place, furni.z) = (place, z);
                    } else {
                        let z = self.top(id, place);
                        let furni = self.look.furni.get_mut(&id).unwrap();
                        (furni.place, furni.z) = (place, z);
                    }
                }
            }
            // The real hotel hears only the first of two heights that come together.
            Order::Raise { .. } if now - self.last_raise < TOGETHER_MS => self.unheard += 1,
            Order::Raise { id, centimeters } => {
                self.last_raise = now;
                self.raised.insert(id, now);
                if let Some(furni) = self.look.furni.get_mut(&id) {
                    furni.z = f64::from(centimeters.min(4_000)) / 100.0;
                    self.heights.insert(id, furni.z);
                }
            }
            Order::PickUp(_) if self.deaf_pick_ups > 0 => self.deaf_pick_ups -= 1,
            // It was asked twice, as the first answer was late.
            Order::PickUp(id) if self.picked_up.contains(&id) => {}
            Order::PickUp(id) => {
                assert!(self.is_tile(id), "only stacking tiles are picked up");
                self.look.furni.remove(&id);
                self.picked_up.push(id);
            }
            Order::PickUpLater { .. } => panic!("the plugin sees to it"),
            Order::SetBackground { id, values } => {
                assert_eq!(values.iter().map(|(key, _)| key.as_str()).collect::<Vec<_>>(), ["imageUrl", "offsetX", "offsetY", "offsetZ"]);
                let values = values.into_iter().map(|(_, value)| value).collect::<Vec<_>>();
                self.look.dress.insert(id, Dress::Background(values.try_into().unwrap()));
            }
            Order::SetState { id, state } => {
                self.asked_states.push(id);
                let furni = self.look.furni.get_mut(&id).unwrap();
                if self.ignores_var_state.contains(&*furni.class) {
                    return;
                }
                if self.var_state_delay_ms > 0.0 {
                    self.later_states.push((now + self.var_state_delay_ms, id, state));
                } else {
                    furni.state = Some(state);
                }
            }
            Order::Use(id) => {
                self.used_furni.push(id);
                let furni = self.look.furni.get_mut(&id).unwrap();
                if !self.still_on_use.contains(&*furni.class) {
                    furni.state = furni.state.map(|state| (state + 1) % 3);
                }
            }
            Order::HangOwned { item, hook } => self.hang(job, Supply::Owned(item), "", hook),
            Order::HangLent { offer, hook } => self.hang(job, Supply::Lent, if offer == 77 { LAMP } else { MIRROR }, hook),
            Order::MoveOnWall { .. } if self.deaf_moves > 0 => self.deaf_moves -= 1,
            Order::MoveOnWall { id, hook } => {
                self.on_wall.get_mut(&id).unwrap().1 = hook;
                job.heard(|heard| heard.moved.insert(id, hook));
            }
            Order::UseOnWall(id) => {
                let state = &mut self.on_wall.get_mut(&id).unwrap().3;
                *state = (*state + 1) % 3;
            }
            Order::TakeDown(id) => {
                assert!(self.on_wall.remove(&id).is_some());
                self.taken_down.push(id);
            }
            Order::Carry(carry) => self.click(job, carry),
            Order::LeaveCarried => panic!("the player is still there"),
            Order::OpenWired(id) | Order::OpenDialog(id) if self.shows_no.contains(&&*self.look.furni[&id].class) => {}
            Order::OpenDialog(id) => {
                let settings = self.dialogs[&id].clone();
                job.heard(|heard| heard.dialogs.insert(id, settings));
            }
            Order::SaveDialog { .. } if self.is_silent => {}
            Order::SaveDialog { .. } if self.refuses_dialogs => {
                job.heard(|heard| heard.saved = Some(Saved::Refused("There is already one".into())));
            }
            Order::SaveDialog { id, settings } if self.has_scene(id, &settings) => {
                job.heard(|heard| heard.saved = Some(Saved::Taken));
            }
            Order::SaveDialog { id, settings } => {
                assert!(self.saves.is_empty(), "the windows go before the wired");
                self.dialogs.insert(id, settings);
                job.heard(|heard| heard.saved = Some(Saved::Well));
            }
            Order::SaveLabelText { .. } | Order::SaveLabelLook { .. } if self.is_silent => {}
            Order::SaveLabelText { id, text } => {
                let label = Label { text, ..self.labels.get(&id).cloned().unwrap_or_default() };
                self.labels.insert(id, label.clone());
                job.heard(|heard| heard.labels.insert(id, label));
            }
            Order::SaveLabelLook { id, label } => {
                self.looks += 1;
                let label = Label { text: self.labels[&id].text.clone(), ..label };
                self.labels.insert(id, label.clone());
                job.heard(|heard| heard.labels.insert(id, label));
            }
            Order::OpenWired(_) if self.hides_wired || self.is_silent => {}
            Order::OpenWired(id) => {
                let (kind, mut wired) = self.wired(id).clone();
                if memory::remembers(&self.look.furni[&id].class) && let Some(kept) = self.snapshots.get(&id) {
                    wired.config = told_by_the_hotel(kept);
                }
                if let Some(max_sources) = self.clamp_sources_to {
                    wired.input_sources = Some(InputSources {
                        allowed_furni: vec![vec![0, 100, 200]; max_sources],
                        allowed_users: Vec::new(),
                        default_furni: vec![0; max_sources],
                        default_users: Vec::new(),
                    });
                }
                job.heard(|heard| heard.wired.insert(id, (kind, wired)));
            }
            Order::AskVariables => {
                let named = |(name, id): &(String, String)| Named {
                    id: id.clone(),
                    name: name.clone(),
                    is_custom: true,
                    target: 0,
                    has_value: true,
                };
                let variables = self.names.iter().map(named).collect();
                job.heard(|heard| (heard.variables, heard.has_all_variables) = (variables, true));
            }
            Order::SaveWired(kind, wired) => self.save(now, job, kind, wired),
            Order::UpdateFloor { layout, .. } => {
                self.floor_updates.push(layout.floorplan.clone());
                if self.applies_floor_to_look
                    && let Some(norm) = layout.normalized_map()
                {
                    let rows: Vec<&str> = norm.split('\r').filter(|r| !r.is_empty()).collect();
                    let width = rows.first().map_or(0, |r| r.len()) as i32;
                    let length = rows.len() as i32;
                    let mut floor = vec![None; (width * length) as usize];
                    for (y, row) in rows.iter().enumerate() {
                        for (x, ch) in row.bytes().enumerate() {
                            if ch != b'x'
                                && let Some(d) = (ch as char).to_digit(36)
                            {
                                floor[y * width as usize + x] = Some(d as i32);
                            }
                        }
                    }
                    self.look.width = width;
                    self.look.length = length;
                    self.look.floor = floor.into();
                }
                job.heard(|heard| heard.floor_map = Some(layout.floorplan));
            }
            Order::SaveRoomSettings { settings, .. } => {
                self.room_settings_saved.push(settings);
                job.heard(|heard| heard.room_settings_saved = Some(Ok(())));
            }
            Order::UpdateGuildIdentity { group_id, name, .. } => self.guild_updates.push(format!("id:{group_id}:{name}")),
            Order::UpdateGuildColors { group_id, color1, color2 } => self.guild_updates.push(format!("colors:{group_id}:{color1}:{color2}")),
            Order::UpdateGuildBadge { group_id, badge } => self.guild_updates.push(format!("badge:{group_id}:{}", badge.len())),
            Order::UpdateGuildSettings { group_id, group_type, rights } => {
                self.guild_updates.push(format!("settings:{group_id}:{group_type}:{rights}"));
            }
            Order::SetAreaHide { id, spec, root } => self.area_hides.push((id, spec, root)),
            Order::SetChestPreferences { id, spec } => {
                self.chest_prefs.push((id, spec));
                job.heard(|heard| heard.chest_saved = Some(id));
            }
            Order::SetChestOptions { id, spec } => self.chest_opts.push((id, spec)),
            Order::AskLinkConfig(id) => {
                job.heard(|heard| {
                    heard.link_configs.insert(
                        id,
                        LinkConfigReply {
                            room_id: 1,
                            furni_id: id,
                            selected_network: "0".into(),
                            receive_local: false,
                            networks: Vec::new(),
                        },
                    );
                });
            }
            Order::CreateLinkNetwork { id, name } => {
                job.heard(|heard| {
                    heard.link_op = Some(LinkOpReply {
                        room_id: 1,
                        furni_id: id,
                        operation: 0,
                        result_code: 0,
                        selected_network: Some("net-99".into()),
                        networks: vec![WiredLinkNetwork {
                            id: "net-99".into(),
                            name,
                            connection_count: 1,
                            linked_in_current_room: true,
                        }],
                    });
                });
            }
            Order::SaveLinkConfig { id, network_id, receive_local } => {
                self.link_saves.push((id, network_id.clone(), receive_local));
                job.heard(|heard| {
                    heard.link_op = Some(LinkOpReply {
                        room_id: 1,
                        furni_id: id,
                        operation: 3,
                        result_code: self.link_result,
                        selected_network: Some(network_id),
                        networks: Vec::new(),
                    });
                });
            }
            Order::SetFurniVariable { furni_id, variable_id, value, create } => {
                if !create && self.handles_wired_coords {
                    if let Some(furni) = self.look.furni.get_mut(&furni_id) {
                        match variable_id.as_str() {
                            "-120" => furni.place.x = value,
                            "-121" => furni.place.y = value,
                            "-122" => furni.place.direction = value,
                            "-123" => furni.z = f64::from(value) / 100.0,
                            _ => {}
                        }
                    }
                }
                if create && self.drop_first_furni_var {
                    self.drop_first_furni_var = false;
                } else {
                    self.furni_vars_set.push((furni_id, variable_id, value, create));
                }
            }
            Order::AskVariableHolders(variable_id) => {
                let holders: Vec<(i32, i32)> = self
                    .furni_vars_set
                    .iter()
                    .filter(|(_, vid, _, create)| *create && vid == &variable_id)
                    .map(|&(fid, _, val, _)| (fid, val))
                    .collect();
                let name = self
                    .names
                    .iter()
                    .find(|(_, id)| id == &variable_id)
                    .map(|(n, _)| n.clone())
                    .unwrap_or_default();
                job.heard(|heard| {
                    heard.variable_holders.insert(
                        variable_id.clone(),
                        crate::variables::VariableHolders { variable_id, variable_name: name, has_value: true, holders },
                    );
                });
            }
            Order::AskRoomSettings(room_id) => {
                if let Some(live) = self.live_room_settings.clone() {
                    job.heard(|heard| heard.room_settings = Some((room_id, live)));
                }
            }
            Order::ExpectRoomReload(_)
            | Order::AskGuestRoom(_)
            | Order::AskGuildEditInfo(_)
            | Order::AskGroupDetails(_) => {}
        }
    }

    fn save<T>(&mut self, now: f64, job: &Job<T>, kind: WiredKind, wired: WiredSettings) {
        self.saves.push((now, kind));
        if self.is_silent || *self.look.furni[&wired.id].class == *self.deaf_to {
            return;
        }
        if self.look.furni[&wired.id].class.as_ref() == self.fails_at {
            return job.heard(|heard| heard.failures += 1);
        }
        if self.fail_action_once_with_conflict && kind == WiredKind::Action {
            self.fail_action_once_with_conflict = false;
            return job.heard(|heard| {
                heard.saved = Some(Saved::Validation(ValidationError {
                    key: "wiredfurni.error.destination_conflict".into(),
                    detail: "Destination conflict".into(),
                }));
            });
        }
        if let Some(key) = self.fail_wired_key_once.take() {
            return job.heard(|heard| {
                heard.saved = Some(Saved::Validation(ValidationError {
                    key: key.into(),
                    detail: key.into(),
                }));
            });
        }
        if let Some(max_sources) = self.clamp_sources_to
            && wired.furni_sources.len() > max_sources
        {
            return job.heard(|heard| {
                heard.saved = Some(Saved::Validation(ValidationError {
                    key: "wiredfurni.error.invalid_furni_source_count".into(),
                    detail: "Invalid furni source count".into(),
                }));
            });
        }
        let class = self.look.furni[&wired.id].class.clone();
        let is_known = |id: &String| id == "0" || id.starts_with(['-', '~']) || self.names.iter().any(|(_, known)| known == id);
        let lacks_variable = &*class == MENU && !wired.variable_ids.iter().all(is_known);
        let item = format!("{}\t", wired.config);
        let lacks_menu = &*class == CLICK && !self.boxes.iter().any(|(_, own)| own.config.starts_with(&item));
        if lacks_variable || lacks_menu {
            return job.heard(|heard| heard.saved = Some(Saved::Refused("invalid_item".into())));
        }
        // What hangs on the walls has the number of its own there, below 0.
        let (on_floor, on_wall): (Vec<i32>, Vec<i32>) = wired.items.iter().chain(&wired.second_items).partition(|id| **id > 0);
        assert!(on_wall.iter().all(|id| self.on_wall.contains_key(&-id)), "{on_wall:?}");
        assert!(on_floor.iter().all(|id| self.look.furni.contains_key(id)), "{on_floor:?}");
        let on_floor = wired.items.iter().filter(|id| **id > 0);
        let mut kept: Vec<_> = on_floor.map(|id| (*id, self.look.furni[id].clone())).collect();
        self.poses.extend(kept.iter().cloned());
        if let Some((_, first)) = kept.first_mut().filter(|_| &*class == SNAPSHOT && self.misrecords > 0) {
            self.misrecords -= 1;
            first.place.x += 1;
        }
        self.snapshots.insert(wired.id, kept);
        if kind == WiredKind::Variable {
            self.names.push((wired.config.clone(), format!("9{}", wired.id)));
        }
        let own = self.wired(wired.id);
        assert_eq!(own.0, kind);
        own.1 = wired;
        job.heard(|heard| heard.saved = Some(Saved::Well));
    }

    /// The wired of the preset work from when its first trigger leaves the tile where it was dropped.
    fn play(&mut self) {
        let Some((class, to)) = self.takes else { return };
        let is_home = |furni: &RoomFurni| &*furni.class == TRIGGER && !self.dropped.contains(&(furni.place.x, furni.place.y));
        if self.look.furni.values().any(is_home) {
            self.look.furni.values_mut().filter(|furni| &*furni.class == class).for_each(|furni| furni.place = to);
        }
    }

    fn run<T>(&mut self, job: Job<T>) -> T {
        self.run_until(job, f64::MAX).unwrap()
    }

    /// The same, but the player stops it then, and what it leaves to do is done.
    fn run_until<T>(&mut self, mut job: Job<T>, end: f64) -> Option<T> {
        let mut waiting: VecDeque<(f64, Order)> = VecDeque::new();
        for step in 0..10_000_000 {
            let now = f64::from(step) * self.step_ms;
            if now >= end {
                self.farewell = job.take_farewell();
                for (_, class, place) in std::mem::take(&mut self.coming) {
                    self.put(&job, &class, place);
                }
                for order in waiting.into_iter().map(|(_, order)| order).chain(self.farewell.clone()) {
                    match order {
                        Order::PickUpLater { class, at } => {
                            let is_it = |furni: &RoomFurni| *furni.class == *class && (furni.place.x, furni.place.y) == at;
                            let come = self.look.furni.iter().find(|(id, furni)| **id != 1 && is_it(furni)).map(|(id, _)| *id);
                            come.into_iter().for_each(|id| self.answer(now, &job, Order::PickUp(id)));
                        }
                        // It was already picked up when it was stopped.
                        Order::TakeDown(id) if !self.on_wall.contains_key(&id) => {}
                        Order::PickUp(id) if !self.look.furni.contains_key(&id) => {}
                        order => self.answer(now, &job, order),
                    }
                }
                return None;
            }
            while let Some((_, order)) = waiting.pop_front_if(|(due, _)| *due <= now) {
                self.answer(now, &job, order);
            }
            for (_, class, place) in self.coming.extract_if(.., |(due, ..)| *due <= now).collect::<Vec<_>>() {
                self.put(&job, &class, place);
            }
            self.play();
            for (_, id, state) in self.later_states.extract_if(.., |(due, ..)| *due <= now) {
                if let Some(furni) = self.look.furni.get_mut(&id) {
                    furni.state = Some(state);
                }
            }
            let done = job.step(now, |wish| self.seen(wish));
            self.notes.extend(job.take_notes());
            self.arrived.extend(job.take_arrived());
            self.base = job.base();
            self.gauge.follow(job.progress(), Duration::from_secs_f64(now / 1_000.0));
            if self.percents.last().is_none_or(|(_, percent)| *percent != self.gauge.percent()) {
                self.percents.push((now / 1_000.0, self.gauge.percent()));
            }
            let orders = job.take_orders();
            let is_late = (self.asked + orders.len()) / self.lag.0 > self.asked / self.lag.0;
            self.asked += orders.len();
            let due = now + 90.0 + if is_late { self.lag.1 } else { 0.0 };
            waiting.extend(orders.into_iter().map(|order| (due, order)));
            if let Poll::Ready(done) = done {
                self.farewell = job.take_farewell();
                return Some(done);
            }
        }
        panic!("the work never ends");
    }

    fn capture_all(&mut self, area: Area) -> Result<Captured, String> {
        let order = Capture {
            area,
            full_room: false,
            room_id: 0,
            is_owner: true,
            live: RoomLiveState::default(),
            may_read_wired: true,
            saves_furni_vars: false,
            labels: heard(&self.labels),
            walls: self.walls.clone(),
            only: None,
        };
        self.run(Job::new(|hand| capture(hand, order)))
    }

    fn capture_only(&mut self, area: Area, only: &[FurniId]) -> Preset {
        let (labels, walls) = (heard(&self.labels), self.walls.clone());
        let order = Capture {
            area,
            full_room: false,
            room_id: 0,
            is_owner: true,
            live: RoomLiveState::default(),
            may_read_wired: true,
            saves_furni_vars: false,
            labels,
            walls,
            only: Some(only.iter().copied().collect()),
        };
        self.run(Job::new(|hand| capture(hand, order))).unwrap().preset
    }

    pub fn capture(&mut self, area: Area) -> Preset {
        self.capture_all(area).unwrap().preset
    }

    pub fn build(&mut self, preset: &Preset, root: (i32, i32), change: impl FnOnce(&mut Plan)) -> Result<Report, String> {
        let mut plan = self.plan(preset, root);
        change(&mut plan);
        self.run(Job::new(|hand| build(hand, plan)))
    }

    fn plan(&self, preset: &Preset, root: (i32, i32)) -> Plan {
        let mut shelf = Shelf::default();
        for (item, class) in &self.stock {
            shelf.entry((*class).to_owned()).or_default().push_back(*item);
        }
        Plan {
            preset: Rc::new(preset.clone()),
            kinds: self.kinds.clone(),
            shelf,
            asks_inventory: false,
            source: Source::InventoryFirst,
            root,
            drop: None,
            skips_missing: false,
            may_wire: true,
            sets_wired: true,
            use_room_furni: false,
            apply_room_settings: false,
            apply_floorplan: false,
            room_id: 1,
            is_owner: true,
            target_group_id: None,
            live: RoomLiveState::default(),
            post_config: PostConfig::default(),
            tile: None,
            pace: Pace { placing: Some(230), moving: 100, wired: 300 },
            checks: 2,
            part: Part::Everything,
            turn: Turn::None,
            walls: self.walls.clone().unwrap_or_default(),
            offers: HashMap::from([(LAMP.to_owned(), 77)]),
        }
    }

    /// The classes of the stacking tiles that are in the room, without the one of the player.
    fn other_tiles(&self) -> Vec<String> {
        let mut tiles: Vec<_> = self.look.furni.iter().filter(|(id, _)| **id != 1 && self.is_tile(**id)).map(|(_, tile)| tile.class.to_string()).collect();
        tiles.sort();
        tiles
    }

    /// The stacking tiles that were asked for, by their class.
    fn asked_tiles(&self) -> Vec<&str> {
        self.lent.iter().map(|(class, _)| class.as_str()).filter(|class| stacking::is_stack_tile(class)).collect()
    }

    fn has_noted(&self, text: &str) -> usize {
        self.notes.iter().filter(|note| note.text.starts_with(text)).count()
    }

    fn chairs(&self) -> Vec<&RoomFurni> {
        self.look.furni.values().filter(|furni| &*furni.class == CHAIR).collect()
    }
}

const AREA: Area = Area { x: 1, y: 1, width: 4, length: 3 };

fn furnished() -> Hotel {
    let mut hotel = Hotel::new(12, 12, 1);
    hotel.add(10, CHAIR, place(1, 1, 2), 1.0, Some(2));
    hotel.add(11, CHAIR, place(1, 1, 4), 2.15, Some(1));
    hotel.add(12, ROLLER, place(2, 1, 6), 1.0, None);
    hotel.add(13, TRIGGER, place(4, 3, 0), 1.0, None);
    hotel.add(14, SNAPSHOT, place(4, 3, 0), 1.65, None);
    hotel.add(15, VARIABLE, place(4, 2, 0), 1.0, None);
    hotel.add(16, BACKGROUND, place(3, 1, 0), 4.5, None);
    hotel.add(17, CONDITION, place(4, 3, 0), 2.3, None);
    hotel.add(18, PAINTED, place(2, 3, 0), 1.0, None);
    hotel.add(30, CHAIR, place(8, 8, 0), 1.0, Some(0));
    let background = ["https://example.org/a.png", "3", "-4", "5"].map(str::to_owned);
    hotel.look.dress = HashMap::from([(16, Dress::Background(background)), (18, Dress::Colour([1, 20, 255]))]);
    hotel.names.push(("points".into(), "915".into()));
    let (_, variable) = hotel.wired(15);
    (variable.config, variable.options) = ("points".into(), vec![1, 0]);
    let (_, snapshot) = hotel.wired(14);
    (snapshot.items, snapshot.options) = (vec![11, 30], vec![1, 1, 1, 1]);
    snapshot.config = "11,0,6,2,2,350;30,0,0,8,8,100".into();
    hotel.wired(17).1.variable_ids = vec!["915".into(), "-110".into()];
    hotel
}

pub fn sorted(preset: &Preset) -> Vec<(String, String, i32, Option<String>)> {
    let others = preset.furni.iter().filter(|furni| furni.class_name != TILE);
    let told = others.map(|furni| {
        let at = furni.location;
        (furni.class_name.clone(), format!("{},{},{:.2}", at.x, at.y, at.z), furni.rotation, furni.state.clone())
    });
    let mut furni: Vec<_> = told.collect();
    furni.sort();
    furni
}

#[test]
fn an_area_becomes_a_preset() {
    let preset = furnished().capture(AREA);
    assert_eq!((preset.furni.len(), preset.wired.count(), preset.size()), (9, 4, (4, 3)));
    let snapshot = &preset.wired.effects[0];
    assert_eq!((snapshot.items.len(), snapshot.config.as_str(), snapshot.delay), (1, "", Some(0)));
    assert_eq!(preset.bindings.len(), 1, "the chair outside the area is not remembered");
    assert_eq!(furnished().capture_all(AREA).unwrap().strays, 1, "it is told");
    let binding = &preset.bindings[0];
    assert_eq!((binding.location.map(|tile| (tile.x, tile.y)), binding.altitude), (Some((1, 1)), Some(250)));
    assert_eq!(preset.wired.variables_map["points"], "915");
    assert_eq!(preset.wired.variables[0].variable_id.as_deref(), Some("915"));
    assert_eq!((preset.ads_backgrounds[0].offset_y.as_str(), preset.recolorables[0].green.as_str()), ("-4", "20"));
    assert_eq!(read_now(&write_now(&preset)).unwrap(), preset);
    let packed = pack_now(&preset);
    assert_eq!(crate::script::tests::finish(|hand| async move { unpack(&hand, &packed).await }).unwrap(), preset);
}

#[test]
fn a_preset_is_built_the_same_in_another_room() {
    let preset = furnished().capture(AREA);
    let mut hotel = Hotel::new(14, 14, 3);
    let home = hotel.look.furni[&1].place;
    hotel.stock = vec![(-70, BACKGROUND), (-71, CHAIR)];
    let report = hotel.build(&preset, (5, 6), |_| {}).unwrap();
    assert_eq!(report, Report { wanted: 9, placed: 9, wired: 4, ..Report::default() });
    assert!(hotel.stock.is_empty() && hotel.lent.contains(&(PAINTED.into(), Some([1, 20, 255]))));
    assert_eq!(hotel.look.furni[&1].place, home, "the stacking tile goes back");

    let pose = &hotel.poses[0].1;
    assert_eq!((pose.place, pose.state), (place(6, 7, 6), Some(0)));
    assert!((pose.z - 5.5).abs() < 0.01, "{}", pose.z);
    let saved = |kind| hotel.boxes.iter().find(|(own, _)| *own == kind).unwrap().1.clone();
    let variable = format!("9{}", saved(WiredKind::Variable).id);
    assert_eq!(saved(WiredKind::Condition).variable_ids, [variable, "-110".into()]);
    let order = [WiredKind::Variable, WiredKind::Condition, WiredKind::Action, WiredKind::Trigger];
    assert_eq!(hotel.saves.iter().map(|(_, kind)| *kind).collect::<Vec<_>>(), order);

    let again = hotel.capture(Area { x: 5, y: 6, width: 4, length: 3 });
    assert_eq!(sorted(&again), sorted(&preset));
    assert_eq!(again.ads_backgrounds[0].image_url, preset.ads_backgrounds[0].image_url);
}

#[test]
fn the_player_sees_how_far_it_is_and_what_is_in_its_place() {
    let preset = furnished().capture(AREA);
    let mut hotel = Hotel::new(14, 14, 3);
    hotel.stock = vec![(-70, BACKGROUND), (-71, CHAIR)];
    hotel.build(&preset, (5, 6), |_| {}).unwrap();
    let told: BTreeSet<i32> = hotel.arrived.iter().copied().collect();
    assert_eq!(told, preset.furni.iter().map(|furni| furni.id).collect(), "each one is told");
    assert_eq!(hotel.base, Some(3));
    let percents: Vec<u32> = hotel.percents.iter().map(|(_, percent)| *percent).collect();
    assert!(percents.is_sorted() && percents.len() > 10 && percents.last() > Some(&80), "{:?}", hotel.percents);
}

#[test]
fn a_furni_that_did_not_move_is_moved_again() {
    let preset = furnished().capture(AREA);
    let mut hotel = Hotel::new(14, 14, 0);
    (hotel.stock, hotel.loses_moves_of) = (vec![(-70, BACKGROUND)], Some(503));
    let report = hotel.build(&preset, (5, 6), |_| {}).unwrap();
    assert_eq!((hotel.loses_moves_of, report.misplaced, report.placed), (None, 0, 9));
}

#[test]
fn without_rights_over_the_wired_the_states_are_turned_by_hand() {
    let preset = furnished().capture(AREA);
    let mut hotel = Hotel::new(14, 14, 0);
    hotel.stock = vec![(-70, BACKGROUND)];
    let report = hotel.build(&preset, (5, 6), |plan| plan.may_wire = false).unwrap();
    assert!(report.skips_wired && hotel.saves.is_empty() && report.misplaced == 0);
    let mut states: Vec<_> = hotel.chairs().iter().map(|furni| furni.state).collect();
    states.sort();
    assert_eq!(states, [Some(1), Some(2)]);
}

#[test]
fn a_hotel_that_does_not_answer_is_not_asked_about_every_wired() {
    let preset = furnished().capture(AREA);
    let mut hotel = Hotel::new(14, 14, 0);
    (hotel.is_silent, hotel.stock) = (true, vec![(-70, BACKGROUND)]);
    let report = hotel.build(&preset, (5, 6), |_| {}).unwrap();
    assert_eq!((report.placed, report.wired, report.unsaved, report.misplaced), (9, 4, 4, 0));
    assert_eq!(hotel.saves.len(), 9, "three times each of the first three");
    assert!(hotel.chairs().iter().all(|furni| furni.z < 3.0));
}

#[test]
fn what_is_missing_stops_the_preset_or_is_skipped() {
    let preset = furnished().capture(AREA);
    let error = Hotel::new(14, 14, 0).build(&preset, (5, 6), |_| {}).unwrap_err();
    assert!(error.contains(BACKGROUND), "{error}");
    let report = Hotel::new(14, 14, 0).build(&preset, (5, 6), |plan| plan.skips_missing = true).unwrap();
    assert_eq!((report.placed, report.wanted), (8, 9));
    let mut deaf = Hotel::new(14, 14, 0);
    (deaf.refuses_offers, deaf.stock) = (true, vec![(-70, BACKGROUND)]);
    assert!(deaf.build(&preset, (5, 6), |_| {}).unwrap_err().contains("did not place 8 furni"));
}

#[test]
fn a_preset_needs_a_stacking_tile_and_floor_under_it() {
    let preset = furnished().capture(AREA);
    let error = |hotel: &mut Hotel, root| hotel.build(&preset, root, |_| {}).unwrap_err();
    assert!(error(&mut Hotel::new(14, 14, 0), (12, 12)).contains("outside the floor"));
    assert!(error(&mut Hotel::new(14, 14, 0), (40, 40)).contains("no floor"));
    let mut bare = Hotel::new(14, 14, 0);
    bare.look.furni.clear();
    assert!(error(&mut bare, (1, 1)).contains("stacking tile"));
}

fn small_room() -> Hotel {
    let mut hotel = Hotel::new(12, 12, 0);
    hotel.stock.push((900, BACKGROUND));
    hotel
}

#[test]
fn the_furni_drop_where_the_player_chose_and_end_in_the_same_places() {
    let preset = furnished().capture(AREA);
    let built = |drop| {
        let mut hotel = small_room();
        let report = hotel.build(&preset, (2, 2), |plan| plan.drop = drop);
        let dropped = hotel.dropped.clone();
        (report.map(|report| (report, sorted(&hotel.capture(Area { x: 2, y: 2, ..AREA })))), dropped)
    };
    let (free, dropped) = built(None);
    assert!(dropped.contains(&(0, 0)) && !dropped.contains(&(8, 7)));
    let (chosen, chosen_dropped) = built(Some((8, 7)));
    assert_eq!(free.unwrap(), chosen.unwrap());
    assert!(chosen_dropped.contains(&(8, 7)) && !chosen_dropped.contains(&(0, 0)));
    let (nowhere, dropped) = built(Some((40, 40)));
    assert!(nowhere.unwrap_err().contains("Choose another tile") && dropped.is_empty());
}

#[test]
fn the_settings_of_the_player_are_followed() {
    let preset = furnished().capture(AREA);
    let built = |change: fn(&mut Plan)| {
        let mut hotel = small_room();
        (hotel.build(&preset, (2, 2), change), hotel)
    };
    let (usual, quick) = built(|_| {});
    let (slow, slow_hotel) = built(|plan| plan.pace = Pace { placing: Some(1_000), moving: 300, wired: 2_000 });
    assert_eq!(usual, slow);
    let end = |hotel: &Hotel| hotel.saves.last().unwrap().0;
    assert!(end(&slow_hotel) > end(&quick) + 5_000.0);
    assert_eq!(usual, built(|plan| plan.tile = Some((2, 2))).0);
    assert!(built(|plan| plan.tile = Some((4, 4))).0.unwrap_err().contains("4 x 4"));
    let (without, hotel) = built(|plan| plan.sets_wired = false);
    let without = without.unwrap();
    assert!(hotel.saves.is_empty() && !without.skips_wired && without.placed == 9 && without.wired == 0);
}

#[test]
fn a_full_room_ends_the_placing_and_the_rest_is_still_built() {
    let preset = furnished().capture(AREA);
    let built = |skips_missing| {
        let mut hotel = small_room();
        hotel.room_for = 4;
        (hotel.build(&preset, (2, 2), |plan| plan.skips_missing = skips_missing), hotel)
    };
    assert!(built(false).0.unwrap_err().contains("the room is full"));
    let (report, hotel) = built(true);
    let report = report.unwrap();
    assert!(report.is_full && report.placed == 4 && report.misplaced == 0);
    assert!(report.told().iter().any(|line| line.contains("The room is full")));
    let whole = "The hotel refuses it: furni_placement_error room.error.max_furniture";
    assert_eq!(hotel.has_noted(whole), hotel.has_noted("The hotel refuses it"));
    assert!(hotel.has_noted("The hotel refuses it") > 0);
    assert!(hotel.notes.iter().any(|note| note.weight == Weight::Title && note.text.starts_with("Moving")));
    assert!(hotel.has_noted("Dropping") < 8, "it does not go on asking");
}

#[test]
fn a_hotel_that_refuses_every_furni_is_not_asked_for_all_of_them() {
    let mut old = Hotel::new(12, 12, 0);
    for id in 100..200 {
        old.add(id, CHAIR, place(1 + id % 3, 1 + id % 2, 0), f64::from(id - 100) / 10.0, Some(0));
    }
    let preset = old.capture(AREA);
    assert_eq!(preset.furni.len(), 100);
    let mut hotel = Hotel::new(12, 12, 0);
    (hotel.room_for, hotel.refusal) = (30, "something.else");
    let report = hotel.build(&preset, (2, 2), |plan| plan.skips_missing = true).unwrap();
    assert!(report.is_refused && !report.is_full && report.placed == 30);
    assert!(report.told().iter().any(|line| line.contains("in a row")));
    assert!(hotel.has_noted("Dropping") < 60);
}

#[test]
fn furni_refused_for_going_too_fast_are_placed_again() {
    let preset = furnished().capture(AREA);
    for too_fast_ms in [240.0, 400.0] {
        let mut hotel = Hotel::new(14, 14, 0);
        hotel.stock = vec![(-70, BACKGROUND), (-71, CHAIR), (-72, CHAIR), (-73, VARIABLE)];
        hotel.too_fast_ms = too_fast_ms;
        let report = hotel.build(&preset, (5, 6), |_| {}).unwrap();
        assert_eq!((report.placed, report.unsaved, report.misplaced), (9, 0, 0), "{too_fast_ms}: {:#?}", hotel.notes);
        assert!(hotel.stock.is_empty(), "what was refused is still in the inventory and is used");
        assert!(hotel.notes.iter().any(|note| note.text.contains("too_fast")));
        assert_eq!(hotel.look.furni.len(), 10, "nothing is placed twice");
        assert_eq!(sorted(&hotel.capture(Area { x: 5, y: 6, ..AREA })), sorted(&preset));
    }
}

#[test]
fn a_wired_without_its_variable_is_told_and_not_counted() {
    let mut preset = furnished().capture(AREA);
    let variable = preset.wired.variables[0].wired_id;
    preset.furni.retain(|furni| furni.id != variable);
    let preset = read_now(&write_now(&preset)).unwrap();
    let mut hotel = small_room();
    let report = hotel.build(&preset, (5, 6), |_| {}).unwrap();
    assert_eq!((report.wired, report.unsaved), (3, 1));
    assert!(report.told().iter().any(|line| line.contains("the wired that use them do not work: points.")));
    assert!(hotel.has_noted("It uses variables that are not in the room: points") > 0, "{:#?}", hotel.notes);
}

#[test]
fn a_garbled_preset_is_built_with_its_accents() {
    let garbled = |text: &str| text.bytes().map(char::from).collect::<String>();
    let mut preset = furnished().capture(AREA);
    preset.wired.variables[0].config = garbled("posición");
    let map = std::mem::take(&mut preset.wired.variables_map);
    preset.wired.variables_map = map.into_values().map(|id| (garbled("posición"), id)).collect();
    let preset = read_now(&write_now(&preset)).unwrap();
    let mut hotel = small_room();
    let report = hotel.build(&preset, (5, 6), |_| {}).unwrap();
    assert_eq!((report.unsaved, hotel.names[0].0.as_str()), (0, "posición"));
}

#[test]
fn a_menu_is_set_up_before_the_wired_that_wait_for_its_click() {
    let mut old = Hotel::new(12, 12, 0);
    for (id, class) in [(100, VARIABLE), (101, CLICK), (102, MENU)] {
        old.add(id, class, place(1, id - 99, 0), 0.0, None);
    }
    old.names = vec![("points".into(), "915".into())];
    old.wired(100).1.config = "points".into();
    old.wired(101).1.config = "wave".into();
    let menu = &mut old.wired(102).1;
    (menu.config, menu.variable_ids) = ("wave\tWave".into(), vec!["915".into(), "0".into()]);
    let mut preset = old.capture(AREA);
    let mut hotel = Hotel::new(12, 12, 0);
    let report = hotel.build(&preset, (2, 2), |_| {}).unwrap();
    assert_eq!((report.wired, report.unsaved, report.lacks.len()), (3, 0, 0), "{:#?}", hotel.notes);

    preset.furni.retain(|furni| furni.class_name != VARIABLE);
    let preset = read_now(&write_now(&preset)).unwrap();
    let report = Hotel::new(12, 12, 0).build(&preset, (2, 2), |_| {}).unwrap();
    assert_eq!((report.wired, report.unsaved, report.lacks), (2, 2, ["points".to_owned()].into()));
}

/// Two windows, a wired, an old one and a contract.
fn with_dialogs() -> Hotel {
    let mut hotel = Hotel::new(12, 12, 0);
    for (id, class) in [(200, SCENE), (201, WARNING), (202, CLICK), (203, OLD_CONDITION), (204, CONTRACT)] {
        hotel.add(id, class, place(id - 199, 1, 0), 0.0, None);
    }
    let [scene, _, warning, ..] = dialogs::tests::all();
    hotel.dialogs = HashMap::from([(200, scene), (201, warning)]);
    hotel.wired(203).1.config = "old".into();
    hotel
}

const ROW: Area = Area { x: 1, y: 1, width: 5, length: 1 };

#[test]
fn the_windows_of_the_wired_are_built_with_their_texts() {
    let mut old = with_dialogs();
    old.boxes.retain(|(_, wired)| wired.id != 202);
    old.look.furni.remove(&202);
    let captured = old.capture_all(ROW).unwrap();
    assert_eq!((captured.unread, captured.contracts, captured.preset.count_wired()), (0, 1, 3));
    let packed = pack_now(&captured.preset);
    let kept = crate::script::tests::finish(|hand| async move { unpack(&hand, &packed).await }).unwrap();
    assert_eq!(kept, captured.preset);
    assert_eq!(read_now(&write_now(&kept)).unwrap(), kept);

    let mut hotel = Hotel::new(12, 12, 0);
    let report = hotel.build(&kept, (2, 2), |_| {}).unwrap();
    assert_eq!((report.wired, report.unsaved, report.contracts), (3, 0, 1), "{:#?}", hotel.notes);
    assert!(report.told().contains(&"Contracts to set up by hand: 1.".to_owned()));
    let built = |class: &str| {
        let (id, _) = hotel.look.furni.iter().find(|(_, furni)| &*furni.class == class).unwrap();
        hotel.dialogs[id].clone()
    };
    assert_eq!([built(SCENE), built(WARNING)], [old.dialogs[&200].clone(), old.dialogs[&201].clone()]);
    assert_eq!(hotel.boxes.iter().find(|(kind, _)| *kind == WiredKind::Condition).unwrap().1.config, "old");
}

#[test]
fn a_preset_without_windows_is_kept_as_always_and_a_broken_window_is_left_out() {
    let mut preset = furnished().capture(AREA);
    let before = pack_now(&preset);
    let chair = preset.furni.iter().find(|furni| furni.class_name == CHAIR).unwrap().id;
    preset.dialogs = vec![crate::format::Dialog { furni_id: chair, settings: dialogs::tests::all()[0].clone() }];
    assert!(pack_now(&preset).starts_with(&before), "the plugins of before read what they know");
    assert!(read_now(&write_now(&preset)).unwrap().dialogs.is_empty(), "a chair is not a window");
    let mut preset = with_dialogs().capture(ROW);
    preset.dialogs[0].settings.pop();
    assert_eq!(read_now(&write_now(&preset)).unwrap().dialogs.len(), 1);
}

#[test]
fn a_window_or_an_old_wired_that_shows_nothing_does_not_stop_the_saving() {
    let mut hotel = with_dialogs();
    hotel.shows_no = vec![WARNING, OLD_CONDITION];
    let captured = hotel.capture_all(ROW).unwrap();
    assert_eq!((captured.unread, captured.preset.furni.len(), captured.preset.count_wired()), (2, 5, 2));
    hotel.shows_no.push(CLICK);
    assert_eq!(hotel.capture_all(ROW), Err("Stopped: the hotel did not show 1 of the 4 wired.".into()));
}

#[test]
fn a_window_that_is_refused_is_told_and_not_counted() {
    let mut preset = with_dialogs().capture(ROW);
    preset.wired = Default::default();
    let mut hotel = Hotel::new(12, 12, 0);
    hotel.refuses_dialogs = true;
    let report = hotel.build(&preset, (2, 2), |_| {}).unwrap();
    assert_eq!((report.wired, report.unsaved), (2, 2));
    assert_eq!(hotel.has_noted("The hotel refuses its settings: There is already one"), 2);
}

#[test]
fn a_second_copy_of_a_scene_gets_another_identifier_and_its_trigger_follows() {
    let mut old = with_dialogs();
    old.boxes.retain(|(_, wired)| wired.id != 202);
    old.look.furni.remove(&202);
    old.add(205, WAITS, place(5, 1, 0), 0.0, None);
    old.wired(205).1.config = "cutscene.scene.1\twarning.primary".into();
    let preset = old.capture(ROW);
    let mut hotel = Hotel::new(12, 12, 0);
    for (row, name) in [(2, "scene"), (4, "scene_2"), (6, "scene_3")] {
        hotel.saves.clear();
        let report = hotel.build(&preset, (2, row), |_| {}).unwrap();
        assert_eq!(report.unsaved, 0, "{:#?}", hotel.notes);
        let built = hotel.dialogs.values().filter_map(|settings| dialogs::scene(settings)).filter(|built| built == name);
        assert_eq!(built.count(), 1);
        let wanted = format!("cutscene.{name}.1\twarning.primary");
        assert_eq!(hotel.boxes.iter().filter(|(_, wired)| wired.config == wanted).count(), 1);
    }
    assert_eq!(hotel.has_noted("The room already has a scene window scene: this one is scene_3"), 1);
}

fn heard(labels: &HashMap<i32, Label>) -> Labels {
    let mut heard = Labels::default();
    let labels: Vec<_> = labels.iter().map(|(id, label)| (*id, label.clone())).collect();
    heard.hear_all(Fields::new(labels::tests::told(&labels)));
    heard
}

/// Three labels, the last one as it comes from the shop.
fn with_labels() -> Hotel {
    let mut hotel = with_dialogs();
    for (id, x) in [(210, 1), (211, 2), (212, 3)] {
        hotel.add(id, LABEL, place(x, 2, 0), 0.0, None);
    }
    let secret = Label { text: "only text".into(), ..Label::default() };
    hotel.labels = HashMap::from([(210, labels::tests::label("¡Sí!\rniño 100%", 7)), (211, secret)]);
    hotel
}

const ROWS: Area = Area { length: 2, ..ROW };

#[test]
fn the_labels_are_built_with_their_texts_and_colours() {
    let mut old = with_labels();
    old.boxes.retain(|(_, wired)| wired.id != 202);
    old.look.furni.remove(&202);
    let captured = old.capture_all(ROWS).unwrap();
    assert_eq!((captured.untold, captured.preset.labels.len(), captured.preset.count_wired()), (0, 2, 5));
    let packed = pack_now(&captured.preset);
    let kept = crate::script::tests::finish(|hand| async move { unpack(&hand, &packed).await }).unwrap();
    assert_eq!(kept, captured.preset);
    assert_eq!(read_now(&write_now(&kept)).unwrap(), kept);

    let mut hotel = Hotel::new(12, 12, 0);
    let report = hotel.build(&kept, (2, 2), |_| {}).unwrap();
    assert_eq!((report.wired, report.unsaved, hotel.looks), (5, 0, 1), "{:#?}", hotel.notes);
    let built: HashMap<i32, &Label> = hotel.labels.iter().map(|(id, label)| (hotel.look.furni[id].place.x, label)).collect();
    assert_eq!(built, HashMap::from([(2, &old.labels[&210]), (3, &old.labels[&211])]));
}

#[test]
fn a_preset_with_labels_and_no_windows_is_kept() {
    let mut preset = with_labels().capture(ROWS);
    preset.dialogs.clear();
    let packed = pack_now(&preset);
    assert_eq!(crate::script::tests::finish(|hand| async move { unpack(&hand, &packed).await }).unwrap(), preset);
    preset.labels[0].furni_id = preset.furni.iter().find(|furni| furni.class_name != LABEL).unwrap().id;
    assert_eq!(read_now(&write_now(&preset)).unwrap().labels.len(), 1, "a wired is not a label");
}

#[test]
fn the_labels_that_were_not_heard_or_may_not_be_seen_are_told() {
    let mut hotel = with_labels();
    hotel.look.furni.retain(|_, furni| &*furni.class == LABEL);
    let mut capture_with = |may_read_wired, labels| {
        let order = Capture {
            area: ROWS,
            full_room: false,
            room_id: 0,
            is_owner: true,
            live: RoomLiveState::default(),
            may_read_wired,
            saves_furni_vars: false,
            labels,
            walls: None,
            only: None,
        };
        let captured = hotel.run(Job::new(|hand| capture(hand, order))).unwrap();
        (captured.untold, captured.skips_wired, captured.preset.labels.len())
    };
    assert_eq!(capture_with(true, Labels::default()), (3, false, 0));
    let hidden = Label { visibility: 1, ..labels::tests::label("hidden", 7) };
    let labels = HashMap::from([(210, hidden), (211, labels::tests::label("open", 7))]);
    assert_eq!(capture_with(true, heard(&labels)), (0, false, 2));
    assert_eq!(capture_with(false, heard(&labels)), (0, true, 1));
}

#[test]
fn a_hotel_that_says_nothing_about_the_labels_does_not_stop_the_building() {
    let mut preset = with_labels().capture(ROWS);
    preset.dialogs.clear();
    preset.wired = Default::default();
    let mut hotel = Hotel::new(12, 12, 0);
    hotel.is_silent = true;
    let report = hotel.build(&preset, (2, 2), |_| {}).unwrap();
    assert_eq!((report.wired, report.unsaved), (2, 2));
}

#[test]
fn a_large_inventory_is_asked_for_each_furni() {
    let preset = furnished().capture(AREA);
    let mut hotel = Hotel::new(14, 14, 3);
    hotel.stock = vec![(-70, BACKGROUND), (-71, CHAIR), (-72, CHAIR), (-73, CHAIR)];
    let empty = |plan: &mut Plan| (plan.shelf, plan.asks_inventory) = (Shelf::default(), true);
    let report = hotel.build(&preset, (5, 6), empty).unwrap();
    assert_eq!((report.placed, hotel.stock.as_slice()), (9, [(-73, CHAIR)].as_slice()));
}

fn poles(count: i32) -> Preset {
    let mut old = Hotel::new(12, 12, 0);
    for n in 0..count {
        old.add(100 + n, VIOLET_POLE, place(1 + n % 4, 1, 0), f64::from(n), None);
    }
    old.add(200, CHAIR, place(2, 2, 0), 0.0, Some(0));
    old.capture(AREA)
}

#[test]
fn a_block_that_the_club_does_not_give_is_placed_as_the_one_that_can_be_painted() {
    for (count, forgets_colours) in [(1, false), (7, false), (7, true)] {
        let mut hotel = Hotel::new(14, 14, 0);
        (hotel.gives_no, hotel.forgets_colours) = (VIOLET_POLE, forgets_colours);
        let report = hotel.build(&poles(count), (5, 6), |_| {}).unwrap();
        let count = count as usize;
        assert_eq!(report, Report { wanted: count + 1, placed: count + 1, swapped: count, ..Report::default() }, "{:#?}", hotel.notes);
        let placed: Vec<_> = hotel.look.furni.iter().filter(|(_, furni)| &*furni.class == ANY_POLE).collect();
        assert_eq!(placed.len(), count);
        assert!(placed.iter().all(|(id, _)| hotel.look.dress.get(id) == Some(&Dress::Colour(VIOLET))));
        let heights: HashSet<i32> = placed.iter().map(|(_, furni)| furni.z.round() as i32).collect();
        assert_eq!(heights, (0..count as i32).collect());
        assert!(hotel.lent.iter().all(|(class, colour)| class != ANY_POLE || *colour == Some(VIOLET)));
        assert_eq!(hotel.has_noted("Painting"), usize::from(forgets_colours));
        assert!(report.told().iter().any(|line| line.contains("replaced by the recolourable ones")));
    }
}

#[test]
fn a_block_that_the_club_gives_is_not_replaced() {
    let mut hotel = Hotel::new(14, 14, 0);
    let report = hotel.build(&poles(7), (5, 6), |_| {}).unwrap();
    assert_eq!((report.placed, report.swapped), (8, 0));
    assert!(hotel.lent.iter().all(|(class, _)| class != ANY_POLE));
    let mut hotel = Hotel::new(14, 14, 0);
    (hotel.gives_no, hotel.stock) = (VIOLET_POLE, vec![(-70, CHAIR)]);
    let change = |plan: &mut Plan| (plan.source, plan.skips_missing) = (Source::OnlyInventory, true);
    assert_eq!(hotel.build(&poles(7), (5, 6), change).unwrap().placed, 1, "the club is not asked for it");
    assert!(hotel.lent.is_empty());
}

#[test]
fn what_stays_at_another_height_is_moved_again_or_told() {
    let preset = poles(7);
    let built = |stuck, may_wire| {
        let mut hotel = Hotel::new(14, 14, 0);
        hotel.stuck_tile = stuck;
        (hotel.build(&preset, (5, 6), |plan| plan.may_wire = may_wire).unwrap(), hotel)
    };
    let (report, hotel) = built((2, 3), true);
    assert_eq!((report.misplaced, report.uneven), (0, 0), "{:#?}", hotel.notes);
    // Without wired rights, a permanently stuck stacking tile reports uneven heights and tile trouble.
    let (report, hotel) = built((2, usize::MAX), false);
    assert!(report.misplaced == 0 && report.uneven > 0);
    assert!(report.told().iter().any(|line| line.contains("not at their height")));
    assert!(hotel.has_noted("The stacking tile does not go to") > 0);
    // With wired rights, `-123` wired height recovery snaps every pole to its exact height even if the tile stays stuck.
    let (report, hotel) = built((2, usize::MAX), true);
    assert_eq!((report.misplaced, report.uneven), (0, 0), "{:#?}", hotel.notes);
}

/// Builds one from a file: `PRESET=… cargo test --release builds_a_file -- --ignored --nocapture`.
fn tile_size(class: &str) -> (i32, i32) {
    match class {
        TILE => (2, 2),
        "tile_stackmagic1" => (2, 1),
        "tile_stackmagic4x4" => (4, 4),
        "tile_stackmagic6x6" => (6, 6),
        "tile_stackmagic8x8" => (8, 8),
        _ => (1, 1),
    }
}

#[test]
#[ignore = "it needs a file with a preset"]
fn builds_a_file() {
    let text = std::fs::read(std::env::var("PRESET").unwrap()).unwrap();
    let preset = read_now(&String::from_utf8_lossy(&text)).unwrap();
    // Verify compact binary pack + unpack round-trip preserves every field.
    let packed = pack_now(&preset);
    let unpacked = crate::script::tests::finish(|hand| async move { unpack(&hand, &packed).await }).unwrap();
    assert_eq!(unpacked.furni.len(), preset.furni.len());
    assert_eq!(unpacked.room_layout, preset.room_layout);
    assert_eq!(unpacked.specials.len(), preset.specials.len());
    for labelled in &unpacked.labels {
        for bad in ["Â¥", "Ã©", "Ã¨", "Ã§", "Ã\u{00A0}", "Ã\u{0080}"] {
            assert!(!labelled.label.text.contains(bad), "mojibake {bad:?} left in label: {:?}", labelled.label.text);
        }
    }

    let classes: HashSet<String> = preset.furni.iter().map(|furni| furni.class_name.clone()).collect();
    let stateful = preset.furni.iter().filter(|furni| furni.state.is_some()).map(|furni| furni.class_name.clone()).collect();
    // The sizes of the furni, `{"class": [width, length]}`, when there is a file with them.
    let sizes: HashMap<String, (i32, i32)> =
        std::env::var("SIZES").ok().map(|path| serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()).unwrap_or_default();
    let size = |class: &String| sizes.get(class).copied().unwrap_or((1, 1));
    let kind = |class: &String| Kind { class: (**class).into(), name: (**class).into(), size: size(class), is_lent: true, colour: None };
    // The stacking tiles that the club lends when there are none in the room: `TILES=2x2,8x8`.
    let lent_tiles = std::env::var("TILES").ok();
    let tile = |(class, size): (&str, (i32, i32))| {
        let is_lent = lent_tiles.as_ref().is_some_and(|tiles| tiles.split(',').any(|tile| tile == format!("{}x{}", size.0, size.1)));
        Kind { class: class.into(), name: class.into(), size, is_lent, colour: None }
    };
    let own_tiles = classes.iter().filter(|class| stacking::is_stack_tile(class)).map(|class| Kind { is_lent: true, ..tile((class, tile_size(class))) });
    let furni = classes.iter().filter(|class| !stacking::is_stack_tile(class)).map(kind);
    let kinds = Rc::new(Kinds::new(furni.chain(STACKING_TILES.map(|class| tile((class, tile_size(class))))).chain(own_tiles)));
    let (width, length) = preset.size();
    let is_full = preset.room_layout.as_ref().is_some_and(|l| l.full_room);
    // Where the furni drop when the preset brings its floor: `DROP=2,29`.
    let drop = std::env::var("DROP").ok().and_then(|drop| drop.split_once(',').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())));
    let drop: (i32, i32) = drop.unwrap_or((2, 29));
    let mut hotel = Hotel::with(kinds, stateful, (width + 6, length + 6), 0);
    if is_full {
        // Place the helper 2x2 stacking tile inside the target room's valid floor (at the drop tile).
        hotel.look.furni.get_mut(&1).unwrap().place = place(drop.0, drop.1, 0);
    }
    if lent_tiles.is_some() {
        hotel.look.furni.clear();
    }
    hotel.applies_floor_to_look = is_full;
    hotel.realistic_stacking = true;
    hotel.ignores_var_state.insert("wf_antenna2".into());
    for blocker in ["room_invisible_block4", "bling11_seat1", "rope_divider"] {
        hotel.non_stackable_top.insert(blocker.into());
    }
    let faults = std::env::var("FAULTS").unwrap_or_default();
    if faults.contains("slow") {
        hotel.var_state_delay_ms = 1_000.0;
    }
    if faults.contains("lossy") {
        hotel.loses_every_move = 5;
    }
    let unrollable = faults.contains("dice");
    if unrollable {
        hotel.ignores_var_state.insert(DICE.into());
        hotel.still_on_use.insert(DICE.into());
    }
    let root = if is_full { (0, 0) } else { (1, 1) };
    let report = hotel
        .build(&unpacked, root, |plan| {
            plan.apply_floorplan = is_full;
            plan.apply_room_settings = unpacked.room_settings.is_some();
            if unpacked.group.is_some() {
                plan.target_group_id = Some(999);
            }
            if is_full {
                plan.drop = Some(drop);
            }
        })
        .unwrap();
    println!("{width} x {length}, {} furni, {} wired, {} notes: {report:?}", unpacked.furni.len(), unpacked.wired.count(), hotel.notes.len());
    let trouble: Vec<_> = hotel.notes.iter().filter(|note| note.weight == Weight::Trouble).collect();
    trouble.iter().take(20).for_each(|note| println!("! {}", note.text));
    println!("seen: {:?}", hotel.percents);
    println!("{} orders, {} stacking tiles picked up", hotel.asked, hotel.picked_up.len());
    let untold = unpacked.furni.iter().filter(|furni| !hotel.arrived.contains(&furni.id)).count();
    println!("{untold} furni never told to be in their places");
    println!("saved {} wired, last at {:?} ms, trouble_count={}", hotel.saves.len(), hotel.saves.last(), trouble.len());
    let wrong = wrong_snapshots(&hotel, &unpacked, root, !unrollable);
    println!("{} snapshots checked, {} wrong", hotel.snapshots.len(), wrong.len());
    assert!(wrong.is_empty(), "every wired remembers its furni as the preset says: {wrong:#?}");
    assert_eq!(report.placed, unpacked.furni.len(), "every furni placed");
    let mut own: Vec<_> = unpacked.furni.iter().map(|furni| furni.class_name.clone()).filter(|class| stacking::is_stack_tile(class)).collect();
    own.sort();
    assert_eq!(hotel.other_tiles(), own, "only the stacking tiles of the preset stay");
    assert_eq!((report.misplaced, report.uneven), (0, 0), "zero misplaced and zero uneven heights");
    assert_eq!(report.unsaved, 0, "zero unsaved wired");
    if is_full {
        assert!(report.applied_floorplan, "full-room floorplan applied");
    }
    if unpacked.group.is_some() {
        assert!(report.applied_group, "existing room group updated");
    }
    assert_eq!(report.specials_applied, unpacked.specials.len(), "every special furni configured");
    let expected_vars: usize = unpacked.furni.iter().map(|f| f.variables.len()).sum();
    if expected_vars > 0 {
        assert_eq!(report.furni_vars_applied, expected_vars, "every custom furni variable restored");
    }
}

/// The room of the furni, with something on its walls.
fn with_walls(hanging: &[(i32, &str, &str, &str)]) -> Hotel {
    let mut hotel = furnished();
    hotel.look.floor = begins_at_1(&hotel.look);
    let mut walls = Walls::default();
    walls.enter();
    for (id, class, place, text) in hanging {
        walls.hear_one(Fields::new(crate::walls::tests::told((*id, place, text))));
        hotel.on_wall.insert(*id, ((*class).into(), Hook::read(place).unwrap(), (*text).into(), text.parse().unwrap_or(0)));
    }
    hotel.walls = Some(walls);
    hotel
}

fn begins_at_1(look: &RoomLook) -> Rc<[Option<i32>]> {
    let is_wall = |index: usize| index < look.width as usize || index.is_multiple_of(look.width as usize);
    look.floor.iter().enumerate().map(|(index, tile)| tile.filter(|_| !is_wall(index))).collect()
}

/// A room whose floor begins at the tile 1, 1, with a wall behind it on both sides.
fn walled() -> Hotel {
    let mut hotel = Hotel::new(14, 14, 0);
    hotel.look.floor = begins_at_1(&hotel.look);
    hotel.stock = vec![(-70, BACKGROUND)];
    hotel
}

fn hanging(hotel: &Hotel) -> Vec<(&str, String, &str, i32)> {
    let mut all: Vec<_> = hotel.on_wall.values().map(|(class, hook, text, state)| (&**class, hook.written(), &**text, *state)).collect();
    all.sort();
    all
}

const LEFT_LAMP: (i32, &str, &str, &str) = (90, LAMP, ":w=0,2 l=6,58 l", "2");
const RIGHT_LAMP: (i32, &str, &str, &str) = (91, LAMP, ":w=2,0 l=14,52 r", "0");
const RIGHT_MIRROR: (i32, &str, &str, &str) = (92, MIRROR, ":w=3,0 l=8,46 r", "0");

#[test]
fn what_hangs_over_an_area_is_saved_with_it() {
    let far = (93, LAMP, ":w=8,0 l=14,52 r", "0");
    let note = (94, "post_it", ":w=1,0 l=14,52 r", "FFFF33 hello");
    let mut hotel = with_walls(&[LEFT_LAMP, RIGHT_LAMP, RIGHT_MIRROR, far, note]);
    let captured = hotel.capture_all(AREA).unwrap();
    let preset = captured.preset;
    assert_eq!((captured.notes, captured.skips_walls), (1, false));
    assert_eq!(preset.walls.iter().map(|hung| (&*hung.class_name, hung.state)).collect::<Vec<_>>(), [(LAMP, 2), (LAMP, 0), (MIRROR, 0)]);
    assert_eq!(read_now(&write_now(&preset)).unwrap(), preset);
    let packed = pack_now(&preset);
    assert_eq!(crate::pack::Model::of(&preset).walls, preset.walls);
    assert_eq!(crate::script::tests::finish(|hand| async move { unpack(&hand, &packed).await }).unwrap(), preset);

    hotel.walls = Some(Walls::default());
    let unheard = hotel.capture_all(AREA).unwrap();
    assert!(unheard.skips_walls && unheard.preset.walls.is_empty());
    hotel.walls = None;
    let without = hotel.capture_all(AREA).unwrap();
    assert!(!without.skips_walls && without.preset == Preset { walls: Vec::new(), ..preset });
}

#[test]
fn a_wall_alone_is_a_preset_too() {
    let mut hotel = with_walls(&[(93, LAMP, ":w=8,0 l=14,52 r", "0")]);
    let preset = hotel.capture(Area { x: 7, y: 1, width: 3, length: 2 });
    assert_eq!((preset.furni.len(), preset.walls.len()), (0, 1));
    assert_eq!(read_now(&write_now(&preset)).unwrap(), preset);
    let mut room = walled();
    room.clicks = [Some(":w=5,0 l=3,40 r")].into();
    let report = room.build(&preset, (0, 0), |_| {}).unwrap();
    assert_eq!((report.told(), room.carried.len()), (vec!["Furni hung on the walls: 1 of 1.".to_owned()], 1), "there is no wall at 0, 0");
}

#[test]
fn the_walls_go_with_the_floor() {
    let preset = with_walls(&[LEFT_LAMP, RIGHT_LAMP, RIGHT_MIRROR]).capture(AREA);
    let mut hotel = walled();
    hotel.frames = vec![(-5, MIRROR, "0")];
    let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
    assert_eq!((report.placed, report.hung, report.to_hang), (9, 3, 3));
    let lamps = [(LAMP, ":w=0,2 l=6,58 l".to_owned(), "0", 2), (LAMP, ":w=2,0 l=14,52 r".to_owned(), "0", 0)];
    assert_eq!(hanging(&hotel), [&lamps[..], &[(MIRROR, ":w=3,0 l=8,46 r".to_owned(), "0", 0)]].concat());
    assert!(hotel.carried.is_empty() && hotel.frames.is_empty() && hotel.taken_down.is_empty());
}

#[test]
fn the_player_chooses_where_each_wall_goes() {
    let preset = with_walls(&[LEFT_LAMP, RIGHT_LAMP, RIGHT_MIRROR]).capture(AREA);
    let mut hotel = walled();
    hotel.clicks = [None, Some(":w=6,0 l=20,40 r"), Some(":w=1,0 l=1,1 r")].into();
    let report = hotel.build(&preset, (1, 1), |plan| (plan.part, plan.source) = (Part::OnlyWalls, Source::OnlyClub)).unwrap();
    assert_eq!(report, Report { hung: 2, to_hang: 3, ..Report::default() });
    assert_eq!(hotel.carried, [(LAMP.into(), false), (LAMP.into(), false), (MIRROR.into(), true)], "the club gives the mirror by hand");
    let there = [(LAMP, ":w=6,0 l=20,40 r".to_owned(), "0", 0), (MIRROR, ":w=7,0 l=14,34 r".to_owned(), "0", 0)];
    assert_eq!(hanging(&hotel), there);
    assert_eq!(hotel.look.furni.len(), 1, "nothing is on the floor but the stacking tile");
}

#[test]
fn a_click_on_the_floor_hangs_all_of_them_there() {
    let preset = with_walls(&[LEFT_LAMP, RIGHT_LAMP, RIGHT_MIRROR]).capture(AREA);
    let mut hotel = walled();
    hotel.floor_clicks = [Aim { tile: (6, 7), ..Aim::default() }].into();
    hotel.clicks = [Some(":w=1,0 l=1,1 r"); 2].into();
    let report = hotel.build(&preset, (0, 0), |plan| (plan.part, plan.source) = (Part::OnlyWalls, Source::OnlyClub)).unwrap();
    assert_eq!(report, Report { hung: 3, to_hang: 3, ..Report::default() });
    assert_eq!(hotel.carried, [(LAMP.into(), false), (MIRROR.into(), true)], "the club gives the mirror by hand");
    let places: Vec<_> = hanging(&hotel).into_iter().map(|(_, place, ..)| place).collect();
    assert_eq!(places, [":w=5,8 l=0,1 l", ":w=6,5 l=8,27 r", ":w=7,5 l=2,21 r"]);

    let mut hotel = walled();
    hotel.floor_clicks = [Aim { tile: (6, 7), is_turned: true, ..Aim::default() }].into();
    hotel.clicks = [Some(":w=1,0 l=1,1 r"); 2].into();
    hotel.build(&preset, (0, 0), |plan| (plan.part, plan.source) = (Part::OnlyWalls, Source::OnlyClub)).unwrap();
    let turned: Vec<_> = hanging(&hotel).into_iter().map(|(_, place, ..)| place.chars().last()).collect();
    assert_eq!(turned, [Some('l'), Some('r'), Some('l')], "each one goes to the other side");

    let mut hotel = walled();
    (hotel.floor_clicks, hotel.clicks) = ([Aim::default()].into(), [None].into());
    let report = hotel.build(&preset, (0, 0), |plan| (plan.part, plan.source) = (Part::OnlyWalls, Source::OnlyClub));
    assert_eq!((report.unwrap().hung, hotel.on_wall.len()), (0, 0), "there is no floor there");
}

#[test]
fn of_several_that_look_the_same_only_the_right_ones_stay() {
    let photos = [(90, PHOTO, ":w=1,0 l=6,58 r", "{\"w\":\"b\"}"), (91, PHOTO, ":w=2,0 l=6,58 r", "{\"w\":\"d\"}")];
    let preset = with_walls(&photos).capture(AREA);
    let texts = ["{\"w\":\"a\"}", "{\"w\":\"d\"}", "{\"w\":\"c\"}", "{\"w\":\"b\"}", "{\"w\":\"e\"}"];
    let mut hotel = walled();
    hotel.frames = (0..).zip(texts).map(|(item, text)| (item, PHOTO, text)).collect();
    hotel.on_wall.insert(1, (PHOTO.into(), Hook::read(":w=9,0 l=1,1 r").unwrap(), texts[0].into(), 0));
    let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
    assert_eq!((report.hung, hotel.taken_down.len(), hotel.frames.len()), (2, 2, 1), "the last one is not needed");
    let place = |place: &str, text| (PHOTO, place.to_owned(), text, 0);
    let there = [place(":w=1,0 l=6,58 r", texts[3]), place(":w=2,0 l=6,58 r", texts[1]), place(":w=9,0 l=1,1 r", texts[0])];
    assert_eq!(hanging(&hotel), there, "the one that was there before is not touched");

    let mut hotel = walled();
    hotel.frames = vec![(1, PHOTO, texts[0])];
    let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
    assert_eq!((report.hung, hotel.on_wall.len(), hotel.taken_down.len()), (0, 0, 1));
}

#[test]
fn a_move_that_the_hotel_forgets_is_asked_again() {
    let photos = [(90, PHOTO, ":w=1,0 l=6,58 r", "{\"w\":\"b\"}"), (91, PHOTO, ":w=2,0 l=6,58 r", "{\"w\":\"d\"}")];
    let preset = with_walls(&photos).capture(AREA);
    let build = |deaf_moves| {
        let mut hotel = walled();
        hotel.deaf_moves = deaf_moves;
        hotel.frames = vec![(0, PHOTO, photos[1].3), (1, PHOTO, photos[0].3)];
        let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
        (report.hung, hanging(&hotel).into_iter().map(|(_, place, ..)| place).collect::<Vec<_>>())
    };
    let there = vec![photos[0].2.to_owned(), photos[1].2.to_owned()];
    assert_eq!(build(0), (2, there.clone()));
    assert_eq!(build(3), (2, there));
    assert_eq!(build(9), (1, vec![photos[0].2.to_owned(); 2]), "it does not say that it is there");
}

#[test]
fn a_turned_preset_is_built_turned() {
    let mut hotel = with_walls(&[LEFT_LAMP, RIGHT_LAMP]);
    hotel.add(19, AREA_SELECTOR, place(1, 2, 0), 1.0, None);
    hotel.wired(19).1.options = vec![2, 1, 3, 1];
    let preset = hotel.capture(AREA);
    assert_eq!(preset.origin.map(|at| (at.x, at.y)), Some((1, 1)));
    let mut hotel = walled();
    hotel.clicks = [Some(":w=0,7 l=6,40 l")].into();
    hotel.facings = Facings::from([(CHAIR.to_owned(), vec![0, 2, 4, 6]), (ROLLER.to_owned(), vec![0])]);
    let report = hotel.build(&preset, (3, 1), |plan| plan.turn = Turn::Right).unwrap();
    assert_eq!((report.placed, report.misplaced, report.stiff, report.lost_areas, report.hung), (10, 0, 0, 0, 2));
    let mut chairs: Vec<_> = hotel.chairs().iter().map(|chair| (chair.place, chair.state)).collect();
    chairs.sort_by_key(|(place, _)| place.direction);
    assert_eq!(chairs, [(place(5, 1, 4), Some(2)), (place(5, 1, 6), Some(1))]);
    let selector = hotel.boxes.iter().find(|(kind, _)| *kind == WiredKind::Selector).unwrap();
    assert_eq!(selector.1.options, [5, 2, 1, 3], "the area turns with the preset");
    let lamps: Vec<_> = hanging(&hotel).into_iter().map(|(_, place, ..)| place).collect();
    assert_eq!(lamps, [":w=0,7 l=6,40 l", ":w=4,0 l=6,48 r"], "the wall of the other side goes where the player says");
}

#[test]
fn only_the_furni_that_are_chosen_are_saved() {
    let mut hotel = with_walls(&[LEFT_LAMP, RIGHT_LAMP, RIGHT_MIRROR]);
    let all = hotel.capture(AREA);
    let (chair, at) = hotel.look.furni.iter().find(|(_, furni)| &*furni.class == CHAIR).map(|(id, furni)| (*id, furni.place)).unwrap();
    let only = [FurniId { number: chair, on_wall: false }, FurniId { number: RIGHT_LAMP.0, on_wall: true }];
    let area = Area::around(&[(at.x, at.y)]).unwrap();
    let preset = hotel.capture_only(area, &only);
    assert!(all.furni.len() > 1 && all.walls.len() == 3);
    assert_eq!(
        preset.furni.iter().map(|furni| (&*furni.class_name, furni.location.x, furni.location.y)).collect::<Vec<_>>(),
        [(CHAIR, 0, 0)]
    );
    assert_eq!(preset.walls.iter().map(|hung| &*hung.class_name).collect::<Vec<_>>(), [LAMP], "also when it is out of the area");
}

#[test]
fn use_room_furni_reuses_existing_items_and_honors_post_config() {
    let json = r#"{
        "furni": [
            {"id": 1, "name": "chair[0]", "className": "chair", "location": {"x": 0, "y": 0, "z": 0}, "rotation": 2},
            {"id": 2, "name": "chair[1]", "className": "chair", "location": {"x": 1, "y": 0, "z": 0}, "rotation": 4},
            {"id": 3, "name": "chair[2]", "className": "chair", "location": {"x": 2, "y": 0, "z": 0}, "rotation": 0},
            {"id": 4, "name": "roller[0]", "className": "hc_rllr", "location": {"x": 3, "y": 0, "z": 0}, "rotation": 0}
        ],
        "wired": {}
    }"#;
    let preset = read_now(json).unwrap();
    let mut hotel = Hotel::new(10, 10, 0);
    // Two chairs already live in the target room.
    hotel.add(10, CHAIR, place(5, 5, 0), 0.0, Some(0));
    hotel.add(11, CHAIR, place(6, 5, 0), 0.0, Some(0));
    let mut post_config = PostConfig::default();
    post_config.set(2, FurniOverride::ReuseExisting(11));
    post_config.set(4, FurniOverride::Skip);
    let report = hotel
        .build(&preset, (1, 1), |plan| {
            plan.use_room_furni = true;
            plan.post_config = post_config;
        })
        .unwrap();
    // 2 chairs reused + 1 new chair placed, roller skipped.
    assert_eq!((report.reused_in_room, report.placed, report.wanted), (2, 3, 4));
    assert_eq!(hotel.chairs().len(), 3, "only one new chair was placed from BC");
    assert_eq!(hotel.look.furni[&11].place, place(2, 1, 4), "explicit Post-Config chair moved to preset #2");
    assert_eq!(hotel.look.furni[&10].place, place(1, 1, 2), "auto-reused chair moved to preset #1");
    assert!(hotel.look.furni.values().all(|f| &*f.class != ROLLER), "skipped roller was never placed");
}

#[test]
fn wired_groups_remap_and_server_default_wired_are_skipped() {
    let json = r#"{
        "sourceGroupId": 42,
        "furni": [
            {"id": 1, "name": "grp[0]", "className": "wf_cnd_actor_in_group", "location": {"x": 0, "y": 0, "z": 0}, "rotation": 0},
            {"id": 2, "name": "var[0]", "className": "wf_var_room", "location": {"x": 1, "y": 0, "z": 0}, "rotation": 0}
        ],
        "wired": {
            "conditions": [{"wiredId": 1, "options": [], "config": "42"}],
            "variables": [{"wiredId": 2, "config": "auto", "serverDefault": true}]
        }
    }"#;
    let preset = read_now(json).unwrap();
    let mut hotel = Hotel::new(10, 10, 0);
    let report = hotel
        .build(&preset, (1, 1), |plan| {
            plan.target_group_id = Some(99);
        })
        .unwrap();
    assert_eq!((report.wired, report.unsaved), (1, 0), "serverDefault variable was skipped cleanly");
    let cond = hotel.boxes.iter().find(|(k, _)| *k == WiredKind::Condition).unwrap();
    assert_eq!(cond.1.config, "", "string-based group condition clears config to follow current room group");
    assert!(hotel.names.is_empty(), "serverDefault variable was never saved");
}

#[test]
fn validation_error_clamps_source_count_and_defers_wired_safely() {
    let json = r#"{
        "furni": [
            {"id": 1, "name": "act[0]", "className": "wf_act_match_to_sshot", "location": {"x": 0, "y": 0, "z": 0}, "rotation": 0},
            {"id": 2, "name": "chest[0]", "className": "wf_storage_furni1", "location": {"x": 1, "y": 0, "z": 0}, "rotation": 0, "special": {"type": "chest", "chest_name": "Loot", "is_wired_enabled": "true"}},
            {"id": 3, "name": "chair[0]", "className": "chair", "location": {"x": 2, "y": 0, "z": 1.5}, "rotation": 4, "state": "2"}
        ],
        "wired": {
            "effects": [{"wiredId": 1, "options": [0], "config": "", "furniSources": [100, 200], "delay": 0}]
        },
        "bindings": [{"furniId": 3, "wiredId": 1, "location": {"x": 0, "y": 1}, "rotation": 0, "altitude": 50, "state": "1"}]
    }"#;
    let preset = read_now(json).unwrap();
    let mut hotel = Hotel::new(10, 10, 0);
    hotel.clamp_sources_to = Some(1);
    hotel.fail_action_once_with_conflict = true;
    let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
    assert_eq!((report.wired, report.unsaved, report.specials_applied, report.misplaced, report.uneven), (1, 0, 1, 0, 0));
    assert_eq!(hotel.chest_prefs.len(), 1);
    let act = hotel.boxes.iter().find(|(k, _)| *k == WiredKind::Action).unwrap();
    assert_eq!(act.1.furni_sources, [100], "deferred action succeeded and clamped sources");
    let chair = hotel.chairs()[0];
    assert_eq!((chair.place, chair.z, chair.state), (place(3, 1, 4), 1.5, Some(2)), "deferred binding restored exact height and state");
    assert_eq!(hotel.look.furni[&1].place, place(8, 8, 0), "stacking tile returned home after deferred wired");
}

#[test]
fn floorplan_change_invalidates_floor_and_realistic_stacking_succeeds() {
    // What went wrong in a large room: stale old floorplan replaced by new floorplan with '0' and 'o' (height 24),
    // stacked wired on (2, 4), drop-tile collision at (0, 0), non-stackable top blocker, and Z = 79.80 (> 40.00 cap).
    let json = r#"{
        "srcAnchorFloorHeight": 0,
        "roomLayout": {
            "floorplan": "000000\r000000\r0000oo\r0000oo\r0000oo\r0000oo\r",
            "door": {"x": 0, "y": 0, "dir": 2},
            "wallHeight": 3,
            "fullRoom": true
        },
        "furni": [
            {"id": 1, "name": "drop[0]", "className": "chair", "location": {"x": 0, "y": 0, "z": 0.0}, "rotation": 0, "state": "1"},
            {"id": 2, "name": "w1", "className": "wf_var_room", "location": {"x": 2, "y": 4, "z": 1.2}, "rotation": 0},
            {"id": 3, "name": "w2", "className": "wf_var_room", "location": {"x": 2, "y": 4, "z": 2.4}, "rotation": 0},
            {"id": 4, "name": "w3", "className": "wf_var_room", "location": {"x": 2, "y": 4, "z": 0.0}, "rotation": 0},
            {"id": 5, "name": "top[0]", "className": "chair", "location": {"x": 4, "y": 2, "z": 27.3}, "rotation": 0},
            {"id": 6, "name": "top[1]", "className": "chair", "location": {"x": 4, "y": 2, "z": 24.0}, "rotation": 0},
            {"id": 7, "name": "high[0]", "className": "chair", "location": {"x": 4, "y": 3, "z": 79.8}, "rotation": 2}
        ],
        "wired": {}
    }"#;
    let preset = read_now(json).unwrap();
    // Start with a DIFFERENT smaller floorplan where (2, 4) and (4, 2..3) were holes ('x').
    let mut hotel = Hotel::new(6, 6, 0);
    let mut old_floor = vec![None; 36];
    for y in 0..2 {
        for x in 0..4 {
            old_floor[y * 6 + x] = Some(0);
        }
    }
    hotel.look.floor = old_floor.into();
    hotel.look.furni.get_mut(&1).unwrap().place = place(0, 0, 0);
    hotel.applies_floor_to_look = true;
    hotel.realistic_stacking = true;
    hotel.non_stackable_top.insert(CHAIR.into());

    let report = hotel
        .build(&preset, (0, 0), |plan| {
            plan.apply_floorplan = true;
            plan.drop = Some((0, 0));
        })
        .unwrap();
    assert!(report.applied_floorplan);
    assert_eq!(hotel.has_noted("outside the floor"), 0, "fresh floor sees all tiles");
    assert_eq!((report.placed, report.misplaced, report.uneven), (7, 0, 0), "{:#?}", hotel.notes);
    let high = hotel.look.furni.values().find(|f| f.place == place(4, 3, 2)).unwrap();
    assert!((high.z - 79.8).abs() < 0.015, "high Z snapped via -123: {}", high.z);
    let drop_item = hotel.look.furni.values().find(|f| f.place == place(0, 0, 0) && &*f.class == CHAIR).unwrap();
    assert!((drop_item.z - 0.0).abs() < 0.015 && drop_item.state == Some(1));
}

#[test]
fn uncovered_tile_uses_wired_coords_and_never_sends_bare_move() {
    let json = r#"{
        "furni": [
            {"id": 1, "name": "chair[0]", "className": "chair", "location": {"x": 5, "y": 5, "z": 3.5}, "rotation": 4}
        ],
        "wired": {}
    }"#;
    let preset = read_now(json).unwrap();
    let make_island_hotel = || {
        let mut hotel = Hotel::new(8, 8, 0);
        // Only (0..3, 0..3) and isolated 1x1 tile (5, 5) have floor; 2x2 stack tile cannot cover (5, 5).
        let mut floor = vec![None; 64];
        for y in 0..3 {
            for x in 0..3 {
                floor[y * 8 + x] = Some(0);
            }
        }
        floor[5 * 8 + 5] = Some(0);
        hotel.look.floor = floor.into();
        hotel.look.furni.get_mut(&1).unwrap().place = place(0, 0, 0);
        hotel
    };
    let mut hotel = make_island_hotel();
    let report = hotel.build(&preset, (0, 0), |plan| plan.drop = Some((0, 0))).unwrap();
    assert_eq!((report.misplaced, report.uneven), (0, 0));
    assert_eq!(hotel.has_noted("No stacking tile can cover 5, 5"), 1);
    let chair = hotel.chairs()[0];
    assert_eq!(chair.place, place(5, 5, 4));
    assert!((chair.z - 3.5).abs() < 0.015);

    // Without wired rights, builder refuses to send bare Move to wrong height.
    let mut no_wire = make_island_hotel();
    let report = no_wire.build(&preset, (0, 0), |plan| (plan.drop, plan.may_wire) = (Some((0, 0)), false)).unwrap();
    assert_eq!(no_wire.has_noted("No stacking tile can cover 5, 5"), 1);
    assert_eq!(report.misplaced, 1, "not silently dropped onto floor at wrong height");
}

#[test]
fn state_falls_back_to_use_furniture_when_wired_state_is_ignored() {
    let json = r#"{
        "furni": [
            {"id": 1, "name": "ant[0]", "className": "chair", "location": {"x": 2, "y": 2, "z": 1.0}, "rotation": 0, "state": "1"}
        ],
        "wired": {}
    }"#;
    let preset = read_now(json).unwrap();
    let mut hotel = Hotel::new(8, 8, 0);
    hotel.ignores_var_state.insert(CHAIR.into());
    let report = hotel.build(&preset, (0, 0), |_| {}).unwrap();
    assert_eq!((report.placed, report.misplaced, report.uneven), (1, 0, 0));
    assert!(!hotel.used_furni.is_empty(), "fell back to UseFurniture when -110 did not apply");
    assert_eq!(hotel.chairs()[0].state, Some(1));
}

#[test]
fn partial_and_rotated_presets_never_overwrite_floorplan() {
    let partial_json = r#"{
        "furni": [
            {"id": 1, "name": "chair[0]", "className": "chair", "location": {"x": 0, "y": 0, "z": 0}, "rotation": 0}
        ],
        "wired": {},
        "roomLayout": {"floorplan": "00\r00\r", "fullRoom": false}
    }"#;
    let partial = read_now(partial_json).unwrap();
    assert!(!crate::pack::Model::of(&partial).has_room_layout, "partial roomLayout must not set has_room_layout");
    let mut hotel = Hotel::new(8, 8, 0);
    let report = hotel.build(&partial, (0, 0), |plan| plan.apply_floorplan = true).unwrap();
    assert!(!report.applied_floorplan);
    assert!(hotel.floor_updates.is_empty(), "partial preset never sends UpdateFloorProperties");

    let mut full = partial;
    full.room_layout.as_mut().unwrap().full_room = true;
    assert!(crate::pack::Model::of(&full).has_room_layout);
    let mut rotated_hotel = Hotel::new(8, 8, 0);
    let report = rotated_hotel
        .build(&full, (0, 0), |plan| {
            plan.apply_floorplan = true;
            plan.turn = Turn::Right;
        })
        .unwrap();
    assert!(!report.applied_floorplan);
    assert!(rotated_hotel.floor_updates.is_empty(), "rotated preset never overwrites floorplan");
}

#[test]
fn pile_conflicts_and_chest_errors_defer_silently_and_addons_run_once() {
    let json = r#"{
        "furni": [
            {"id": 1, "name": "addon[0]", "className": "wf_xtra_context_menu_item", "location": {"x": 0, "y": 0, "z": 0}, "rotation": 0},
            {"id": 2, "name": "chest[0]", "className": "wf_storage_furni1", "location": {"x": 1, "y": 0, "z": 0}, "rotation": 0, "special": {"type": "chest", "chest_name": "Bank", "is_wired_enabled": "true"}},
            {"id": 3, "name": "act[0]", "className": "wf_act_match_to_sshot", "location": {"x": 2, "y": 0, "z": 0}, "rotation": 0}
        ],
        "wired": {
            "addons": [{"wiredId": 1, "config": "a"}],
            "effects": [{"wiredId": 3, "options": [0], "config": "", "delay": 0}]
        }
    }"#;
    let preset = read_now(json).unwrap();
    for key in ["wiredfurni.error.require_coin_chests", "wiredfurni.error.require_furni_chests", "wiredfurni.error.contract_invalid"] {
        let mut hotel = Hotel::new(10, 10, 0);
        hotel.fail_wired_key_once = Some(key);
        let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
        assert_eq!((report.wired, report.unsaved, report.specials_applied), (2, 0, 1), "{key}");
        assert_eq!(hotel.has_noted("The hotel refuses its settings"), 0, "deferrable error did not spam red error");
        assert_eq!(hotel.has_noted("Deferred until after chest setup"), 1);
        assert_eq!(hotel.has_noted("Retrying 1 chest-dependent wired"), 1);
        // Addon ran once (not twice!).
        let addon_saves = hotel.saves.iter().filter(|(_, k)| *k == WiredKind::Addon).count();
        assert_eq!(addon_saves, 2, "1 deferred + 1 retry, never duplicate main pass");
    }
}

/// The wired of a kind that are in the room, in the order they were placed.
fn saved(hotel: &Hotel, kind: WiredKind) -> Vec<&WiredSettings> {
    hotel.boxes.iter().filter(|(own, _)| *own == kind).map(|(_, wired)| wired).collect()
}

#[test]
fn a_leaderboard_refused_on_the_pile_is_saved_in_its_place() {
    let json = r#"{
        "furni": [{"id": 1, "name": "board[0]", "className": "wf_xtra_var_leaderboard", "location": {"x": 1, "y": 2, "z": 0}, "rotation": 0}],
        "wired": {"addons": [{"wiredId": 1, "config": "", "options": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 9, 1, 50]}]}
    }"#;
    let mut hotel = Hotel::new(10, 10, 0);
    hotel.fail_wired_key_once = Some("wiredfurni.error.variable_leaderboard.invalid_configuration");
    let report = hotel.build(&read_now(json).unwrap(), (3, 1), |_| {}).unwrap();
    assert_eq!((report.wired, report.unsaved), (1, 0), "{}", shown(&hotel));
    assert_eq!(hotel.has_noted("Retrying 1 deferred wired"), 1);
    assert_eq!(saved(&hotel, WiredKind::Addon)[0].options[10..], [4, 3, 1, 50], "it is shown over the wired");
}

#[test]
fn a_leaderboard_is_shown_at_the_same_place_of_the_preset() {
    let mut old = Hotel::new(12, 12, 0);
    old.add(100, BOARD, place(3, 2, 0), 0.0, None);
    old.add(101, CHAIR, place(1, 1, 0), 0.0, None);
    old.wired(100).1.options = [vec![0; 10], vec![4, 3, 1, 50]].concat();
    let preset = old.capture(AREA);
    let shown_at = |turn| {
        let mut hotel = Hotel::new(14, 14, 0);
        let report = hotel.build(&preset, (5, 6), |plan| plan.turn = turn).unwrap();
        assert_eq!((report.unsaved, report.lost_areas), (0, 0));
        saved(&hotel, WiredKind::Addon)[0].options[10..].to_vec()
    };
    assert_eq!(shown_at(Turn::None), [8, 8, 1, 50]);
    // The preset takes 3 by 2 tiles, and the leaderboard is one tile past its corner.
    assert_eq!(shown_at(Turn::Right), [4, 9, 1, 50]);
}

#[test]
fn a_variable_refused_on_the_pile_still_reaches_the_wired_that_use_it() {
    let preset = furnished().capture(AREA);
    let mut hotel = small_room();
    hotel.fail_wired_key_once = Some("wiredfurni.error.anything");
    let report = hotel.build(&preset, (5, 6), |_| {}).unwrap();
    assert_eq!((report.wired, report.unsaved, report.lacks.len()), (4, 0, 0), "{}", shown(&hotel));
    let variable = format!("9{}", saved(&hotel, WiredKind::Variable)[0].id);
    assert_eq!(saved(&hotel, WiredKind::Condition)[0].variable_ids, [variable, "-110".into()]);
    assert_eq!(hotel.saves.len(), 6, "only the variable and the one that uses it are saved twice");
}

#[test]
fn wired_that_the_hotel_says_nothing_about_do_not_stop_the_others() {
    let mut old = Hotel::new(12, 12, 0);
    (100..104).for_each(|id| old.add(id, CONDITION, place(1 + (id - 100), 1, 0), 0.0, None));
    old.add(110, SNAPSHOT, place(1, 2, 0), 0.0, None);
    old.add(111, TRIGGER, place(2, 2, 0), 0.0, None);
    old.wired(110).1.options = vec![0; 4];
    let preset = old.capture(AREA);
    let mut hotel = Hotel::new(12, 12, 0);
    hotel.deaf_to = CONDITION;
    let report = hotel.build(&preset, (2, 2), |_| {}).unwrap();
    assert_eq!((report.wired, report.unsaved), (6, 4), "{}", shown(&hotel));
    let of = |kind| hotel.saves.iter().filter(|(_, saved)| *saved == kind).count();
    assert_eq!((of(WiredKind::Action), of(WiredKind::Trigger)), (1, 1));
    assert_eq!(hotel.has_noted("The hotel does not answer about the wired"), 0);
}

#[test]
fn a_wired_that_puts_furni_remembers_where() {
    let mut old = Hotel::new(12, 12, 0);
    old.add(100, CHAIR, place(2, 1, 4), 0.0, Some(1));
    old.add(101, PLACER, place(1, 1, 0), 0.0, None);
    (old.wired(101).1.items, old.wired(101).1.options) = (vec![100], vec![1, 0, 0, 0, 0, 0, 0, 0]);
    let kept = RoomFurni { class: CHAIR.into(), place: place(4, 3, 2), z: 1.5, state: Some(2) };
    old.snapshots.insert(101, vec![(100, kept)]);
    let preset = old.capture(AREA);
    assert_eq!((preset.bindings.len(), preset.wired.effects[0].config.as_str()), (1, ""));
    let mut hotel = Hotel::new(12, 12, 0);
    let report = hotel.build(&preset, (5, 5), |_| {}).unwrap();
    assert_eq!((report.unsaved, report.misplaced, report.uneven), (0, 0, 0), "{}", shown(&hotel));
    assert_eq!(wrong_snapshots(&hotel, &preset, (5, 5), true), Vec::<String>::new());
    let chair = hotel.chairs()[0];
    assert_eq!((chair.place, chair.z, chair.state), (place(6, 5, 4), 0.0, Some(1)), "the chair itself is at home");
}

#[test]
fn the_wired_keep_the_walls_that_they_chose() {
    let mut old = with_walls(&[LEFT_LAMP, RIGHT_LAMP, (93, LAMP, ":w=8,0 l=14,52 r", "0")]);
    let wired = &mut old.wired(14).1;
    (wired.items, wired.config) = (vec![-91, 11, -93], "-91,0,2,0,14,52,r;11,0,6,2,2,350".into());
    old.wired(17).1.second_items = vec![-90];
    let captured = old.capture_all(AREA).unwrap();
    assert_eq!(captured.strays, 1, "the lamp that is far");
    let preset = captured.preset;
    let chair = preset.bindings[0].furni_id;
    assert_eq!((&preset.wired.effects[0].items, preset.bindings.len()), (&vec![-2, chair], 1));
    assert_eq!(preset.wired.conditions[0].second_items, [-1]);
    assert_eq!(read_now(&write_now(&preset)).unwrap(), preset);
    let packed = pack_now(&preset);
    assert_eq!(crate::script::tests::finish(|hand| async move { unpack(&hand, &packed).await }).unwrap(), preset);

    let mut hotel = walled();
    let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
    assert_eq!((report.hung, report.unsaved), (2, 0), "{}", shown(&hotel));
    let there = |place: &str| *hotel.on_wall.iter().find(|(_, (_, hook, ..))| hook.written() == place).unwrap().0;
    let (left, right) = (there(LEFT_LAMP.2), there(RIGHT_LAMP.2));
    let effect = saved(&hotel, WiredKind::Action)[0];
    assert_eq!((effect.items.len(), effect.items[0]), (2, -right));
    assert_eq!(saved(&hotel, WiredKind::Condition)[0].second_items, [-left]);

    // Nothing hangs there, so it is told that they lack it.
    let mut hotel = walled();
    hotel.clicks = [None, None].into();
    let report = hotel.build(&preset, (3, 3), |_| {}).unwrap();
    assert_eq!((report.hung, report.unsaved), (0, 2), "{}", shown(&hotel));
}

/// Each wired of the hotel with settings that it takes: its class, options, text, variables and sources.
type Told = (String, Vec<i32>, String, Vec<String>, Vec<i32>, Vec<i32>);

/// A room with one of each wired, and the furni that they choose.
fn with_every_wired(all: &[Told]) -> Hotel {
    let one = |class: &str, size| Kind { class: class.into(), name: class.into(), size, is_lent: true, colour: None };
    let kinds = all.iter().map(|(class, ..)| one(class, (1, 1))).chain([one(CHAIR, (1, 1)), one(TILE, (2, 2))]);
    let mut hotel = Hotel::with(Rc::new(Kinds::new(kinds)), [CHAIR.to_owned()].into(), (40, 40), 0);
    hotel.add(900, CHAIR, place(1, 1, 2), 0.0, Some(1));
    hotel.add(901, CHAIR, place(3, 1, 4), 0.0, Some(2));
    for (index, (class, options, config, variables, furni_sources, user_sources)) in (0..).zip(all) {
        let id = 1_000 + index;
        hotel.add(id, class, place(1 + index % 16, 2 + index / 16, 0), 0.0, None);
        let (kind, wired) = hotel.wired(id);
        let (kind, is_variable) = (*kind, *kind == WiredKind::Variable);
        (wired.options, wired.variable_ids) = (options.clone(), variables.clone());
        (wired.furni_sources, wired.user_sources) = (furni_sources.clone(), user_sources.clone());
        (wired.items, wired.second_items) = (vec![901, 900], vec![900]);
        wired.config = if is_variable { class.clone() } else { config.clone() };
        wired.extra = match kind {
            WiredKind::Action => Extra::Delay(index),
            WiredKind::Condition => Extra::Quantifier(index % 2),
            WiredKind::Selector => Extra::Selector { filter: index % 2 == 0, inverse: index % 3 == 0 },
            _ => Extra::None,
        };
        if is_area_or_board(class) {
            // Within the preset, in the numbers of the room.
            let at = if class == BOARD { 10 } else { 0 };
            wired.options[at..at + 4].copy_from_slice(&[4, 6, 3, 2]);
        }
        if is_variable {
            hotel.names.push((class.clone(), if class == VARIABLE { "915".into() } else { format!("9{id}") }));
        }
        if memory::remembers(class) {
            let kept = |x, y, state| RoomFurni { class: CHAIR.into(), place: place(x, y, 6), z: 1.5, state: Some(state) };
            hotel.snapshots.insert(id, vec![(901, kept(5, 7, 0)), (900, kept(8, 3, 2))]);
        }
    }
    hotel
}

fn is_area_or_board(class: &str) -> bool {
    crate::turning::names_tiles(class)
}

/// What each wired of a preset does, without the numbers that change from room to room.
fn done_by_each(preset: &Preset) -> BTreeMap<String, String> {
    let furni: HashMap<i32, &crate::format::PresetFurni> = preset.furni.iter().map(|furni| (furni.id, furni)).collect();
    let origin = preset.origin.unwrap();
    let all = WiredKind::ALL.into_iter().flat_map(|kind| preset.wired.of(kind));
    let told = all.map(|wired| {
        let class = furni[&wired.wired_id].class_name.clone();
        let place = |id: &i32| (furni[id].location.x, furni[id].location.y, furni[id].rotation);
        let mut options = wired.options.clone();
        if is_area_or_board(&class) {
            let at = if class == BOARD { 10 } else { 0 };
            (options[at], options[at + 1]) = (options[at] - origin.x, options[at + 1] - origin.y);
        }
        let mut kept: Vec<_> = preset.bindings.iter().filter(|binding| binding.wired_id == wired.wired_id).collect();
        kept.sort_by_key(|binding| place(&binding.furni_id));
        let kept: Vec<_> = kept.iter().map(|kept| (place(&kept.furni_id), kept.location, kept.rotation, kept.altitude, &kept.state)).collect();
        let items = [&wired.items, &wired.second_items].map(|items| items.iter().map(place).collect::<Vec<_>>());
        let variables: Vec<&str> = wired.variable_ids.iter().map(|id| preset.variable_name(id)).collect();
        let sources = (&wired.furni_sources, &wired.user_sources);
        let extra = (wired.delay, wired.quantifier, wired.filter, wired.inverse);
        (class, format!("{options:?} {:?} {items:?} {variables:?} {sources:?} {extra:?} {kept:?}", wired.config))
    });
    told.collect()
}

#[test]
fn every_wired_of_the_hotel_is_the_same_in_another_room_and_after_it_is_turned() {
    let all: Vec<Told> = serde_json::from_str(include_str!("wireds.json")).unwrap();
    assert!(all.len() > 200);
    let area = |root: (i32, i32)| Area { x: root.0, y: root.1, width: 17, length: 17 };
    let preset = with_every_wired(&all).capture(area((1, 1)));
    let wanted = done_by_each(&preset);
    assert_eq!((preset.furni.len(), wanted.len()), (all.len() + 2, all.len()));
    assert_eq!(read_now(&write_now(&preset)).unwrap(), preset);
    let packed = pack_now(&preset);
    assert_eq!(crate::script::tests::finish(|hand| async move { unpack(&hand, &packed).await }).unwrap(), preset);

    let build = |preset: &Preset, root, turn| {
        let mut hotel = with_every_wired(&all);
        hotel.look.furni.retain(|id, _| *id == 1);
        (hotel.boxes, hotel.names, hotel.snapshots) = (Vec::new(), Vec::new(), HashMap::new());
        let report = hotel.build(preset, root, |plan| plan.turn = turn).unwrap();
        assert_eq!((report.wired, report.unsaved, report.misplaced, report.lost_areas), (all.len(), 0, 0, 0), "{}", shown(&hotel));
        hotel.capture(area(root))
    };
    let is_same = |preset: &Preset| {
        let done = done_by_each(preset);
        wanted.iter().for_each(|(class, wanted)| assert_eq!(done.get(class), Some(wanted), "{class}"));
    };
    is_same(&build(&preset, (12, 9), Turn::None));
    let turned = build(&preset, (3, 4), Turn::Right);
    is_same(&build(&turned, (5, 2), Turn::Left));
}

#[test]
fn a_furni_goes_back_to_its_state_after_a_wired_that_is_tried_again() {
    let json = r#"{
        "furni": [
            {"id": 1, "name": "act[0]", "className": "wf_act_match_to_sshot", "location": {"x": 0, "y": 0, "z": 0}, "rotation": 0},
            {"id": 3, "name": "chair[0]", "className": "chair", "location": {"x": 2, "y": 0, "z": 0}, "rotation": 4, "state": "2"}
        ],
        "wired": {"effects": [{"wiredId": 1, "options": [1, 0, 0, 0], "items": [3], "config": "", "furniSources": [100], "delay": 0}]},
        "bindings": [{"furniId": 3, "wiredId": 1, "state": "1"}]
    }"#;
    let mut hotel = Hotel::new(10, 10, 0);
    hotel.fail_action_once_with_conflict = true;
    let report = hotel.build(&read_now(json).unwrap(), (1, 1), |_| {}).unwrap();
    assert_eq!((report.unsaved, hotel.poses.len(), hotel.poses[0].1.state), (0, 1, Some(1)), "{}", shown(&hotel));
    assert_eq!(hotel.chairs()[0].state, Some(2));
}

#[test]
fn a_link_that_the_hotel_refuses_is_told() {
    let json = r#"{"furni": [{"id": 1, "name": "link[0]", "className": "wf_link_sender", "location": {"x": 0, "y": 0, "z": 0}, "rotation": 0,
        "special": {"type": "link", "network_name": "Net", "receive_local": true}}], "wired": {}}"#;
    let preset = read_now(json).unwrap();
    for (link_result, applied) in [(0, 1), (2, 0)] {
        let mut hotel = Hotel::new(10, 10, 0);
        hotel.link_result = link_result;
        let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
        assert_eq!((report.specials_applied, hotel.has_noted("The hotel refuses the settings of Wired Link")), (applied, 1 - applied));
    }
}

#[test]
fn missing_linked_furni_warns_and_counts_incomplete_wired() {
    let json = r#"{
        "furni": [
            {"id": 1, "name": "missing[0]", "className": "chair", "location": {"x": 0, "y": 0, "z": 0}, "rotation": 0},
            {"id": 2, "name": "act[0]", "className": "wf_act_match_to_sshot", "location": {"x": 1, "y": 0, "z": 0}, "rotation": 0}
        ],
        "wired": {
            "effects": [{"wiredId": 2, "items": [1], "options": [0], "config": "", "delay": 0}]
        }
    }"#;
    let preset = read_now(json).unwrap();
    let mut hotel = Hotel::new(10, 10, 0);
    hotel.gives_no = CHAIR;
    let report = hotel.build(&preset, (1, 1), |plan| plan.skips_missing = true).unwrap();
    assert_eq!(report.placed, 1);
    assert_eq!(report.unsaved, 1, "wired missing its linked furni is counted incomplete");
    assert_eq!(hotel.has_noted("1 wired reference missing furni"), 1);
    assert_eq!(hotel.has_noted("Only 0 of 1 linked furni"), 1);
}

#[test]
fn rollers_are_elevated_and_preset_stack_tiles_placed_after_helper_tiles() {
    let json = r#"{
        "furni": [
            {"id": 1, "name": "roller[0]", "className": "hc_rllr", "location": {"x": 2, "y": 2, "z": 1.5}, "rotation": 2},
            {"id": 2, "name": "chair[0]", "className": "chair", "location": {"x": 2, "y": 2, "z": 2.5}, "rotation": 0},
            {"id": 3, "name": "tile[0]", "className": "tile_stackmagic2", "location": {"x": 4, "y": 4, "z": 3.0}, "rotation": 0}
        ],
        "wired": {}
    }"#;
    let preset = read_now(json).unwrap();
    let mut hotel = Hotel::new(10, 10, 0);
    // Supply a lent tile_stackmagic2 in kinds for the preset's own stack tile.
    let mut kinds_map = (*hotel.kinds).clone();
    kinds_map.add(HashMap::from([(
        Rc::from(TILE),
        Kind { class: TILE.into(), name: TILE.into(), size: (2, 2), is_lent: true, colour: None },
    )]));
    hotel.kinds = Rc::new(kinds_map);
    let report = hotel.build(&preset, (0, 0), |_| {}).unwrap();
    assert_eq!((report.placed, report.misplaced, report.uneven), (3, 0, 0), "{:#?}", hotel.notes);
    let roller = hotel.look.furni.values().find(|f| &*f.class == ROLLER).unwrap();
    assert_eq!(roller.place, place(2, 2, 2));
    assert!((roller.z - 1.5).abs() < 0.015, "roller elevated and landed at 1.5 via -123: {}", roller.z);
    let preset_tile = hotel.look.furni.iter().find(|&(&id, f)| id != 1 && &*f.class == TILE).unwrap().1;
    assert_eq!(preset_tile.place, place(4, 4, 0));
    assert!((preset_tile.z - 3.0).abs() < 0.015, "preset stack tile placed and raised to 3.0");
    assert_eq!(hotel.look.furni[&1].place, place(8, 8, 0), "helper stack tile returned home");
}

#[test]
fn furni_variables_verify_holders_and_retry_dropped_writes() {
    let json = r#"{
        "furni": [
            {"id": 1, "name": "chair[0]", "className": "chair", "location": {"x": 0, "y": 0, "z": 0}, "rotation": 0, "variables": {"score": 42}}
        ],
        "wired": {}
    }"#;
    let preset = read_now(json).unwrap();
    let mut hotel = Hotel::new(8, 8, 0);
    hotel.names = vec![("score".into(), "v1".into())];
    hotel.drop_first_furni_var = true;
    let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
    assert_eq!(report.furni_vars_applied, 1);
    assert_eq!(hotel.furni_vars_set.len(), 1, "retry pass restored the dropped furni variable write");
    assert_eq!(hotel.furni_vars_set[0].2, 42);
}

#[test]
fn floorplan_settings_group_specials_and_furni_vars_are_applied() {
    let json = r#"{
        "furni": [
            {"id": 1, "name": "chair[0]", "className": "chair", "location": {"x": 0, "y": 0, "z": 0}, "rotation": 0, "variables": {"ref": 888, "raw": 150000}},
            {"id": 2, "name": "hide[0]", "className": "conf_area_hide", "location": {"x": 1, "y": 0, "z": 0}, "rotation": 0, "special": {"type": "area_hide", "on": true, "rootX": 1, "rootY": 2, "width": 3, "length": 4, "invisible": true, "wallItems": false, "invert": false}},
            {"id": 3, "name": "chest[0]", "className": "wf_storage_furni1", "location": {"x": 2, "y": 0, "z": 0}, "rotation": 0, "special": {"type": "chest", "chest_name": "Vault", "locked": "true", "capacity": "50"}},
            {"id": 4, "name": "link[0]", "className": "wf_link_sender", "location": {"x": 3, "y": 0, "z": 0}, "rotation": 0, "special": {"type": "link", "networkId": "0", "networkName": "MainNet", "receiveLocal": true}}
        ],
        "wired": {},
        "roomLayout": {"floorplan": "0000\r0000\r", "door": {"x": 0, "y": 0, "dir": 2}, "wallHeight": 3, "fullRoom": true},
        "roomSettings": {"name": "Arena", "doorMode": 2, "maxVisitors": 25},
        "group": {"name": "Clan", "description": "Hi", "color1": 5, "color2": 7, "type": 0, "rights": 1, "badgeCode": "b01014"},
        "furniIdLinks": {"ref": {"888": 1}}
    }"#;
    let preset = read_now(json).unwrap();
    let mut hotel = Hotel::new(10, 10, 0);
    hotel.names = vec![("ref".into(), "v1".into()), ("raw".into(), "v2".into())];
    let report = hotel
        .build(&preset, (0, 0), |plan| {
            plan.apply_floorplan = true;
            plan.apply_room_settings = true;
            plan.target_group_id = Some(77);
        })
        .unwrap();
    assert!(report.applied_floorplan && report.applied_settings && report.applied_group);
    assert_eq!((report.specials_applied, report.furni_vars_applied), (3, 2));
    assert_eq!(hotel.floor_updates.len(), 1);
    assert_eq!(hotel.room_settings_saved.len(), 1);
    assert_eq!(hotel.room_settings_saved[0].door_mode, 1, "password preset defaults safely to Doorbell, never Open");
    assert_eq!(hotel.has_noted("The saved room used a password"), 1);
    assert_eq!(hotel.guild_updates.len(), 4, "identity, colors, badge, settings");
    assert_eq!(hotel.area_hides.len(), 1);
    assert_eq!(hotel.area_hides[0].2, (0, 0));
    assert!(!hotel.used_furni.is_empty(), "Area Hide toggled ON via UseFurniture");
    assert_eq!((hotel.chest_prefs.len(), hotel.chest_opts.len()), (1, 1));
    assert_eq!(hotel.link_saves.len(), 1);
    assert_eq!(hotel.link_saves[0].1, "net-99");
    let chair_live_id = hotel.chairs()[0].place;
    assert_eq!(chair_live_id, place(0, 0, 0));
    let chair_id = *hotel.look.furni.iter().find(|(_, f)| &*f.class == CHAIR).unwrap().0;
    assert!(hotel.furni_vars_set.contains(&(chair_id, "v1".into(), chair_id, true)), "furniIdLink remapped 888 -> live chair ID");
    assert_eq!(hotel.has_noted("Variable \"raw\""), 1, "unmapped value >= 100_000 warned");

    // Verify shifted root skips floorplan, shifts Area Hide root, and merges partial room settings safely.
    let mut partial_preset = preset.clone();
    partial_preset.room_settings.as_mut().unwrap().partial = true;
    let mut partial_hotel = Hotel::new(10, 10, 0);
    partial_hotel.live_room_settings = Some(RoomSettingsInfo {
        name: "Old".into(),
        door_mode: 3,
        who_can_mute: 1,
        who_can_kick: 2,
        who_can_ban: 1,
        idle_kick_enabled: true,
        idle_kick_seconds: 120,
        ..RoomSettingsInfo::default()
    });
    let report_partial = partial_hotel
        .build(&partial_preset, (2, 3), |plan| {
            plan.apply_floorplan = true;
            plan.apply_room_settings = true;
        })
        .unwrap();
    assert!(!report_partial.applied_floorplan && report_partial.applied_settings && !report_partial.applied_group);
    assert_eq!(partial_hotel.has_noted("Floorplan skipped: preset is shifted to 2, 3"), 1);
    assert_eq!(partial_hotel.area_hides[0].2, (2, 3));
    assert!(partial_hotel.guild_updates.is_empty(), "groups are never created automatically");
    let saved = &partial_hotel.room_settings_saved[0];
    assert_eq!((saved.name.as_str(), saved.door_mode, saved.who_can_kick, saved.idle_kick_enabled), ("Arena", 3, 2, true));

    // Verify real capture of wf_storage_furni1 chest and conf_area_hide via RoomLiveState.
    let mut cap_hotel = Hotel::new(10, 10, 0);
    cap_hotel.add(20, CHEST, place(1, 1, 0), 0.0, Some(0));
    cap_hotel.add(21, AREA_HIDE, place(2, 1, 0), 0.0, Some(1));
    let mut live = RoomLiveState::default();
    live.chests.insert(20, ChestSpec { chest_name: "Bank".into(), locked: "true".into(), ..ChestSpec::default() });
    live.area_hide_data.insert(
        21,
        AreaHideSpec { on: true, root_x: 1, root_y: 1, width: 3, length: 2, invisible: true, wall_items: true, invert: false },
    );
    let captured = cap_hotel
        .run(Job::new(|hand| {
            capture(
                hand,
                Capture {
                    area: Area { x: 1, y: 1, width: 4, length: 3 },
                    full_room: false,
                    room_id: 0,
                    is_owner: true,
                    live,
                    may_read_wired: true,
                    saves_furni_vars: false,
                    labels: Labels::default(),
                    walls: None,
                    only: None,
                },
            )
        }))
        .unwrap()
        .preset;
    assert_eq!(captured.specials.len(), 2, "captured both wf_storage_furni1 chest and conf_area_hide");

    // Verify Area Hide rotates with preset turn (M2).
    let mut turn_preset = Preset::default();
    turn_preset.furni.push(crate::format::PresetFurni {
        id: 1,
        name: "hide[0]".into(),
        class_name: AREA_HIDE.into(),
        location: crate::format::Location { x: 0, y: 0, z: 0.0 },
        rotation: 0,
        state: None,
        variables: BTreeMap::new(),
    });
    turn_preset.furni.push(crate::format::PresetFurni {
        id: 2,
        name: "chair[0]".into(),
        class_name: CHAIR.into(),
        location: crate::format::Location { x: 3, y: 1, z: 0.0 },
        rotation: 0,
        state: None,
        variables: BTreeMap::new(),
    });
    turn_preset.specials.push(crate::special::SpecialEntry {
        furni_id: 1,
        data: crate::special::SpecialData::AreaHide(AreaHideSpec {
            on: true,
            root_x: 0,
            root_y: 0,
            width: 3,
            length: 1,
            invisible: true,
            wall_items: false,
            invert: false,
        }),
    });
    let turned = turning::preset(turn_preset, &kinds(), &Facings::new(), Turn::Right).preset;
    let crate::special::SpecialData::AreaHide(rot) = &turned.specials[0].data else { panic!("expected area hide") };
    assert_eq!((rot.root_x, rot.root_y, rot.width, rot.length), (1, 0, 1, 3), "Area Hide rotated 90 degrees right");
}

#[test]
fn stacked_bindings_over_non_stackable_top_pose_accurately_before_save() {
    // Two boxes of a large room (`wf_cnd_not_match_snap`, altitude=None, and `wf_act_match_to_sshot`, altitude=0)
    // where two bound furni share the exact same tile over a non-stackable item and an initial move is lost.
    let json = r#"{
        "furni": [
            {"id": 1, "name": "cnd[0]", "className": "wf_cnd_not_match_snap", "location": {"x": 1, "y": 5, "z": 1.3}, "rotation": 0},
            {"id": 2, "name": "act[0]", "className": "wf_act_match_to_sshot", "location": {"x": 2, "y": 5, "z": 1.95}, "rotation": 0},
            {"id": 10, "name": "chair[0]", "className": "chair", "location": {"x": 4, "y": 5, "z": 0.0}, "rotation": 0, "state": "1"},
            {"id": 11, "name": "chair[1]", "className": "chair", "location": {"x": 4, "y": 5, "z": 0.0}, "rotation": 0, "state": "0"},
            {"id": 12, "name": "chair[2]", "className": "chair", "location": {"x": 4, "y": 3, "z": 0.0}, "rotation": 0, "state": "1"},
            {"id": 13, "name": "chair[3]", "className": "chair", "location": {"x": 4, "y": 3, "z": 0.0}, "rotation": 0, "state": "0"}
        ],
        "wired": {
            "conditions": [{"wiredId": 1, "items": [10, 11, 12, 13], "options": [0, 0, 1, 0], "config": "", "quantifier": 0, "furniSources": [100]}],
            "effects": [{"wiredId": 2, "items": [10, 11], "options": [1, 1, 1, 1, 0], "config": "", "delay": 0, "furniSources": [100]}]
        },
        "bindings": [
            {"wiredId": 1, "furniId": 10, "location": {"x": 4, "y": 5}},
            {"wiredId": 1, "furniId": 11, "location": {"x": 4, "y": 5}},
            {"wiredId": 1, "furniId": 12, "location": {"x": 4, "y": 3}},
            {"wiredId": 1, "furniId": 13, "location": {"x": 4, "y": 3}},
            {"wiredId": 2, "furniId": 10, "location": {"x": 4, "y": 5}, "rotation": 0, "altitude": 0, "state": "0"},
            {"wiredId": 2, "furniId": 11, "location": {"x": 4, "y": 5}, "rotation": 0, "altitude": 0, "state": "0"}
        ]
    }"#;
    let preset = read_now(json).unwrap();
    let mut hotel = Hotel::new(10, 10, 0);
    let mut kinds_map = (*hotel.kinds).clone();
    kinds_map.add(HashMap::from([(
        Rc::from("wf_cnd_not_match_snap"),
        Kind { class: "wf_cnd_not_match_snap".into(), name: "wf_cnd_not_match_snap".into(), size: (1, 1), is_lent: true, colour: None },
    )]));
    hotel.kinds = Rc::new(kinds_map);
    hotel.realistic_stacking = true;
    hotel.non_stackable_top.insert(CHAIR.into());
    // Simulate MoveObject getting stuck/ignored for the second stacked item so pose_one must verify and recover!
    hotel.stuck_tile = (1, usize::MAX);
    let report = hotel.build(&preset, (0, 0), |plan| plan.drop = Some((0, 0))).unwrap();
    assert_eq!((report.placed, report.wired, report.unsaved, report.misplaced, report.uneven), (6, 2, 0, 0, 0), "{:#?}", hotel.notes);
    // Every single snapshot recorded at SaveWired time must show exact target tiles (4, 5) or (4, 3), NEVER the drop tile (0, 0)!
    assert_eq!(hotel.poses.len(), 6, "4 items posed for condition + 2 items posed for effect");
    for (idx, (_, furni)) in hotel.poses.iter().enumerate() {
        assert_ne!(
            (furni.place.x, furni.place.y),
            (0, 0),
            "posed snapshot #{idx} was still on drop tile (0, 0): {furni:?}"
        );
    }
    let cnd_tiles: Vec<(i32, i32)> = hotel.poses[..4].iter().map(|(_, f)| (f.place.x, f.place.y)).collect();
    assert_eq!(cnd_tiles, vec![(4, 5), (4, 5), (4, 3), (4, 3)]);
    let act_tiles: Vec<(i32, i32, Option<i32>)> = hotel.poses[4..6].iter().map(|(_, f)| (f.place.x, f.place.y, f.state)).collect();
    assert_eq!(act_tiles, vec![(4, 5, Some(0)), (4, 5, Some(0))]);
}

/// What the wired of the preset remember that is not as their bindings say, so empty when every snapshot is exact.
fn wrong_snapshots(hotel: &Hotel, preset: &Preset, (root_x, root_y): (i32, i32), with_states: bool) -> Vec<String> {
    let base = hotel.look.lowest((root_x, root_y), preset.size()).unwrap_or_default();
    let mut wrong = Vec::new();
    let bound: BTreeSet<i32> = preset.bindings.iter().map(|binding| binding.wired_id).collect();
    for wired_id in bound {
        let Some(own) = preset.furni.iter().find(|furni| furni.id == wired_id) else { continue };
        let at = (own.location.x + root_x, own.location.y + root_y);
        let on_tile = |class: &str, x: i32, y: i32| class == own.class_name && (x, y) == at;
        // Of the same wired on the same tile, the real one is the one at the same rank of height.
        let mut alike: Vec<&crate::format::PresetFurni> =
            preset.furni.iter().filter(|furni| on_tile(&furni.class_name, furni.location.x + root_x, furni.location.y + root_y)).collect();
        alike.sort_by(|a, b| a.location.z.total_cmp(&b.location.z));
        let rank = alike.iter().position(|furni| furni.id == wired_id).unwrap();
        let mut real: Vec<(&i32, &RoomFurni)> =
            hotel.look.furni.iter().filter(|(_, furni)| on_tile(&furni.class, furni.place.x, furni.place.y)).collect();
        real.sort_by(|a, b| a.1.z.total_cmp(&b.1.z));
        let Some((real_id, _)) = real.get(rank) else {
            wrong.push(format!("wired {wired_id} is not in the room"));
            continue;
        };
        let Some(remembered) = hotel.snapshots.get(real_id) else {
            wrong.push(format!("wired {wired_id} was never saved"));
            continue;
        };
        let items = &WiredKind::ALL.iter().flat_map(|kind| preset.wired.of(*kind)).find(|wired| wired.wired_id == wired_id).unwrap().items;
        for binding in preset.bindings.iter().filter(|binding| binding.wired_id == wired_id) {
            let Some(index) = items.iter().position(|id| *id == binding.furni_id) else { continue };
            let Some((_, seen)) = remembered.get(index) else {
                wrong.push(format!("wired {wired_id} does not remember furni {}", binding.furni_id));
                continue;
            };
            let mut is_wrong = binding.location.is_some_and(|spot| (spot.x + root_x, spot.y + root_y) != (seen.place.x, seen.place.y));
            is_wrong |= binding.rotation.is_some_and(|rotation| rotation != seen.place.direction);
            is_wrong |= binding.altitude.is_some_and(|height| (seen.z - f64::from(height + base * 100) / 100.0).abs() > 0.015);
            is_wrong |= with_states && binding.state.as_deref().and_then(|state| state.parse().ok()).is_some_and(|state| seen.state != Some(state));
            if is_wrong {
                wrong.push(format!("wired {wired_id} remembers furni {} as {seen:?}, not as {binding:?}", binding.furni_id));
            }
        }
    }
    wrong
}

/// As `modetc` and `comeback`, two stacks of a large room: two snapshots remember the same seat and dice, each in other places
/// and other states, and the dice are at home in still other states.
const TWO_SNAPSHOTS: &str = r#"{
    "furni": [
        {"id": 460, "name": "modetc", "className": "wf_trg_enter_room", "location": {"x": 1, "y": 8, "z": 0.0}, "rotation": 0},
        {"id": 461, "name": "modetc[1]", "className": "wf_act_match_to_sshot", "location": {"x": 1, "y": 8, "z": 0.5}, "rotation": 0},
        {"id": 492, "name": "comeback", "className": "wf_trg_enter_room", "location": {"x": 2, "y": 8, "z": 0.0}, "rotation": 0},
        {"id": 493, "name": "comeback[1]", "className": "wf_act_match_to_sshot", "location": {"x": 2, "y": 8, "z": 0.5}, "rotation": 0},
        {"id": 75, "name": "sit", "className": "room_invisible_sit_tile", "location": {"x": 6, "y": 5, "z": 0.5}, "rotation": 0},
        {"id": 123, "name": "dice[0]", "className": "edicehc", "location": {"x": 7, "y": 5, "z": 0.1}, "rotation": 0, "state": "2"},
        {"id": 124, "name": "dice[1]", "className": "edicehc", "location": {"x": 7, "y": 6, "z": 0.1}, "rotation": 0, "state": "1"}
    ],
    "wired": {
        "triggers": [
            {"wiredId": 460, "items": [], "options": [], "config": ""},
            {"wiredId": 492, "items": [], "options": [], "config": ""}
        ],
        "effects": [
            {"wiredId": 461, "items": [75, 123, 124], "options": [1, 1, 1, 1, 0], "config": "", "delay": 0},
            {"wiredId": 493, "items": [75, 123, 124], "options": [1, 1, 1, 1, 0], "config": "", "delay": 0}
        ]
    },
    "bindings": [
        {"wiredId": 461, "furniId": 75, "location": {"x": 3, "y": 2}, "rotation": 2, "altitude": 5},
        {"wiredId": 461, "furniId": 123, "location": {"x": 3, "y": 1}, "rotation": 0, "altitude": 5, "state": "1"},
        {"wiredId": 461, "furniId": 124, "location": {"x": 2, "y": 2}, "rotation": 0, "altitude": 5, "state": "2"},
        {"wiredId": 493, "furniId": 75, "location": {"x": 6, "y": 5}, "rotation": 0, "altitude": 50},
        {"wiredId": 493, "furniId": 123, "location": {"x": 7, "y": 5}, "rotation": 0, "altitude": 10, "state": "2"},
        {"wiredId": 493, "furniId": 124, "location": {"x": 7, "y": 6}, "rotation": 0, "altitude": 10, "state": "0"}
    ]
}"#;

/// A room with seats and dice, on a floor of this height.
fn dice_room(floor: i32) -> Hotel {
    Hotel::with(kinds(), [CHAIR.to_owned(), DICE.to_owned()].into(), (14, 14), floor)
}

/// Where a seat or a dice ends, and in which state.
type Ends = Vec<(i32, i32, Option<i32>)>;

/// Builds the two snapshots there and tells what they remember wrong, and how the seat and dice end.
fn build_two_snapshots(hotel: &mut Hotel, root: (i32, i32)) -> (Report, Vec<String>, Ends) {
    let preset = read_now(TWO_SNAPSHOTS).unwrap();
    let report = hotel.build(&preset, root, |plan| plan.drop = Some((0, 0))).unwrap();
    let wrong = wrong_snapshots(hotel, &preset, root, true);
    let mut ends: Vec<_> = hotel
        .look
        .furni
        .values()
        .filter(|furni| [DICE, SIT].contains(&&*furni.class))
        .map(|furni| (furni.place.x, furni.place.y, furni.state))
        .collect();
    ends.sort();
    (report, wrong, ends)
}

fn shown(hotel: &Hotel) -> String {
    hotel.notes.iter().filter(|note| note.weight != Weight::Detail).map(|note| note.text.as_str()).collect::<Vec<_>>().join("\n")
}

#[test]
fn two_snapshots_of_the_same_dice_remember_each_their_own_places_and_states() {
    for (floor, root) in [(0, (0, 0)), (0, (2, 1)), (2, (1, 3))] {
        let mut hotel = dice_room(floor);
        let (report, wrong, ends) = build_two_snapshots(&mut hotel, root);
        assert!(wrong.is_empty(), "floor {floor}, root {root:?}: {wrong:#?}");
        assert_eq!((report.placed, report.wired, report.unsaved, report.misplaced, report.uneven), (7, 4, 0, 0, 0), "{}", shown(&hotel));
        let (x, y) = root;
        assert_eq!(ends, [(6 + x, 5 + y, None), (7 + x, 5 + y, Some(2)), (7 + x, 6 + y, Some(1))], "back home in their own states");
        assert_eq!(hotel.has_noted("Not as its wired has to remember it"), 0);
    }
}

#[test]
fn a_hotel_slow_to_change_states_still_gives_each_snapshot_its_states() {
    for delay in [400.0, 1_000.0, 1_400.0, 2_500.0, 4_000.0] {
        let mut hotel = dice_room(0);
        hotel.var_state_delay_ms = delay;
        let (report, wrong, ends) = build_two_snapshots(&mut hotel, (1, 1));
        assert!(wrong.is_empty(), "states changed {delay} ms later: {wrong:#?}");
        assert_eq!((report.unsaved, report.misplaced), (0, 0), "{}", shown(&hotel));
        assert_eq!(ends, [(7, 6, None), (8, 6, Some(2)), (8, 7, Some(1))]);
        assert_eq!(hotel.has_noted("Not as its wired has to remember it"), 0, "{}", shown(&hotel));
    }
}

#[test]
fn dice_are_turned_by_hand_in_their_place_when_the_wired_state_does_not_work() {
    let mut hotel = dice_room(0);
    hotel.ignores_var_state.insert(DICE.into());
    let (report, wrong, _) = build_two_snapshots(&mut hotel, (1, 1));
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(!hotel.used_furni.is_empty(), "turned by hand");
    assert_eq!(report.unsaved, 0, "{}", shown(&hotel));
    assert_eq!(hotel.has_noted("Not as its wired has to remember it"), 0, "{}", shown(&hotel));
}

#[test]
fn dice_that_cannot_be_rolled_from_afar_are_told_and_never_remembered_aside() {
    let mut hotel = dice_room(0);
    hotel.ignores_var_state.insert(DICE.into());
    hotel.still_on_use.insert(DICE.into());
    let preset = read_now(TWO_SNAPSHOTS).unwrap();
    let report = hotel.build(&preset, (1, 1), |plan| plan.drop = Some((0, 0))).unwrap();
    // Each place, direction and height is still remembered as it has to be: only the states can be wrong.
    let wrong = wrong_snapshots(&hotel, &preset, (1, 1), false);
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(wrong_snapshots(&hotel, &preset, (1, 1), true).len(), 3);
    for (_, remembered) in hotel.snapshots.iter().filter(|(id, _)| &*hotel.look.furni[id].class == SNAPSHOT) {
        for (_, seen) in remembered {
            let at = (seen.place.x - 1, seen.place.y - 1);
            assert!([(3, 2), (3, 1), (2, 2), (6, 5), (7, 5), (7, 6)].contains(&at), "remembered aside: {seen:?}");
        }
    }
    // The dice stay at 0 after being placed: of the four states asked, three cannot be reached.
    assert_eq!(hotel.has_noted("Not as its wired has to remember it"), 3, "{}", shown(&hotel));
    assert_eq!(report.unsaved, 0);
}

#[test]
fn moves_that_the_hotel_loses_are_asked_again_before_each_snapshot() {
    for every in [2, 3, 5, 7] {
        let mut hotel = dice_room(0);
        hotel.loses_every_move = every;
        let (report, wrong, ends) = build_two_snapshots(&mut hotel, (2, 2));
        assert!(wrong.is_empty(), "one move of {every} lost: {wrong:#?}\n{}", shown(&hotel));
        assert_eq!((report.unsaved, report.misplaced), (0, 0), "one move of {every} lost: {}", shown(&hotel));
        assert_eq!(ends, [(8, 7, None), (9, 7, Some(2)), (9, 8, Some(1))], "one move of {every} lost");
    }
}

#[test]
fn a_slow_and_lossy_hotel_still_gets_every_snapshot_right() {
    let mut hotel = dice_room(1);
    hotel.var_state_delay_ms = 900.0;
    hotel.loses_every_move = 4;
    let (report, wrong, ends) = build_two_snapshots(&mut hotel, (3, 2));
    assert!(wrong.is_empty(), "{wrong:#?}\n{}", shown(&hotel));
    assert_eq!((report.unsaved, report.misplaced), (0, 0), "{}", shown(&hotel));
    assert_eq!(ends, [(9, 7, None), (10, 7, Some(2)), (10, 8, Some(1))]);
}

/// Dice of that room: one alone, and two that `modetc` and `comeback` remember on their faces 2 and 0.
fn three_dice() -> Preset {
    let mut json: serde_json::Value = serde_json::from_str(TWO_SNAPSHOTS).unwrap();
    let furni = json["furni"].as_array_mut().unwrap();
    furni.push(serde_json::json!({"id": 122, "name": "dice[2]", "className": DICE, "location": {"x": 7, "y": 4, "z": 0.1}, "rotation": 0, "state": "5"}));
    for furni in furni.iter_mut() {
        match furni["id"].as_i64() {
            Some(123) => furni["state"] = "2".into(),
            Some(124) => furni["state"] = "0".into(),
            _ => {}
        }
    }
    for binding in json["bindings"].as_array_mut().unwrap() {
        match binding["furniId"].as_i64() {
            Some(123) => binding["state"] = "2".into(),
            Some(124) => binding["state"] = "0".into(),
            _ => {}
        }
    }
    read_now(&json.to_string()).unwrap()
}

#[test]
fn each_dice_is_the_one_that_already_shows_its_face_and_one_that_cannot_change_is_tried_once() {
    let mut hotel = dice_room(0);
    hotel.ignores_var_state.insert(DICE.into());
    hotel.still_on_use.insert(DICE.into());
    hotel.first_states = [6, 2, 5].into();
    let preset = three_dice();
    let report = hotel.build(&preset, (1, 1), |plan| plan.drop = Some((0, 0))).unwrap();
    assert!(wrong_snapshots(&hotel, &preset, (1, 1), false).is_empty(), "every place is remembered right");
    let wrong = wrong_snapshots(&hotel, &preset, (1, 1), true);
    assert!(wrong.len() == 2 && wrong.iter().all(|wrong| wrong.contains("furni 124")), "only the closed one cannot be had: {wrong:#?}");
    assert_eq!(hotel.has_noted("Not as its wired has to remember it"), 2, "{}", shown(&hotel));
    let dice = |x: i32, y: i32| hotel.look.furni.values().find(|furni| &*furni.class == DICE && (furni.place.x, furni.place.y) == (x, y)).unwrap();
    assert_eq!([dice(8, 5).state, dice(8, 6).state, dice(8, 7).state], [Some(5), Some(2), Some(6)]);
    let dice_ids: HashSet<i32> = hotel.look.furni.iter().filter(|(_, furni)| &*furni.class == DICE).map(|(id, _)| *id).collect();
    let used = hotel.used_furni.iter().filter(|id| dice_ids.contains(id)).count();
    let asked = hotel.asked_states.iter().filter(|id| dice_ids.contains(id)).count();
    assert_eq!((used, asked), (1, 1), "the one that does not change is tried once and never again");
    assert_eq!(report.unsaved, 0);
}

#[test]
fn furni_of_one_kind_are_not_exchanged_when_it_gains_nothing() {
    let mut hotel = dice_room(0);
    hotel.first_states = [0, 0, 0].into();
    let preset = three_dice();
    let report = hotel.build(&preset, (1, 1), |plan| plan.drop = Some((0, 0))).unwrap();
    assert!(wrong_snapshots(&hotel, &preset, (1, 1), true).is_empty(), "{}", shown(&hotel));
    assert_eq!(hotel.has_noted("furni are chosen for the state they already have"), 0);
    assert_eq!((report.unsaved, report.misplaced), (0, 0));
}

#[test]
fn a_wired_that_remembers_a_furni_wrong_is_saved_again() {
    for misrecords in 1..=2 {
        let mut hotel = dice_room(0);
        hotel.misrecords = misrecords;
        let (report, wrong, ends) = build_two_snapshots(&mut hotel, (1, 1));
        assert!(wrong.is_empty(), "{misrecords} remembered wrong: {wrong:#?}");
        assert_eq!((report.wired, report.unsaved, report.misplaced), (4, 0, 0), "{}", shown(&hotel));
        assert_eq!(hotel.has_noted("The hotel remembers 1 furni wrong, so it is saved again"), misrecords, "{}", shown(&hotel));
        assert_eq!(ends, [(7, 6, None), (8, 6, Some(2)), (8, 7, Some(1))]);
    }
}

#[test]
fn a_wired_that_never_remembers_right_is_told() {
    let mut hotel = dice_room(0);
    hotel.misrecords = usize::MAX;
    let (report, wrong, _) = build_two_snapshots(&mut hotel, (1, 1));
    assert_eq!((wrong.len(), report.unsaved), (2, 2), "{}", shown(&hotel));
    assert!(hotel.notes.iter().any(|note| note.text.contains("still remembers these furni wrong")));
}

#[test]
fn a_hotel_that_does_not_show_its_wired_is_waited_for_only_once() {
    let ends_at = |hides_wired| {
        let mut hotel = dice_room(0);
        hotel.hides_wired = hides_wired;
        let (report, wrong, _) = build_two_snapshots(&mut hotel, (1, 1));
        assert_eq!((report.unsaved, wrong.len()), (0, 0));
        hotel.percents.last().unwrap().0
    };
    let later = ends_at(true) - ends_at(false);
    assert!(later < 3.0, "{later} s more");
}

#[test]
fn a_furni_that_the_hotel_fails_at_is_named_and_the_rest_is_built() {
    let mut hotel = dice_room(0);
    hotel.fails_at = SIT;
    let preset = read_now(TWO_SNAPSHOTS).unwrap();
    let report = hotel.build(&preset, (1, 1), |plan| (plan.drop, plan.skips_missing) = (Some((0, 0)), true)).unwrap();
    assert_eq!((report.placed, report.never_came.clone()), (6, vec![SIT.to_owned()]), "{}", shown(&hotel));
    assert!(report.told().iter().any(|line| line == &format!("The hotel does not place these furni: {SIT}.")));
    assert_eq!(hotel.has_noted("Trying again"), 1, "{}", shown(&hotel));
}

#[test]
fn a_wired_that_the_hotel_fails_at_is_not_waited_for() {
    let mut hotel = dice_room(0);
    let preset = read_now(TWO_SNAPSHOTS).unwrap();
    hotel.fails_at = CONDITION;
    let mut json: serde_json::Value = serde_json::from_str(&write_now(&preset)).unwrap();
    json["furni"].as_array_mut().unwrap().push(
        serde_json::json!({"id": 900, "name": "cnd", "className": CONDITION, "location": {"x": 5, "y": 8, "z": 0.0}, "rotation": 0}),
    );
    json["wired"]["conditions"] = serde_json::json!([{"wiredId": 900, "items": [], "options": [], "config": "", "quantifier": 0}]);
    hotel.stock.push((77, CONDITION));
    let report = hotel.build(&read_now(&json.to_string()).unwrap(), (1, 1), |plan| plan.drop = Some((0, 0))).unwrap();
    assert_eq!((report.placed, report.unsaved), (8, 1), "{}", shown(&hotel));
    assert_eq!(hotel.has_noted("No answer"), 0, "{}", shown(&hotel));
    assert!(hotel.has_noted("The hotel refuses its settings: the hotel fails at it") > 0, "{}", shown(&hotel));
}

#[test]
fn what_the_wired_of_the_preset_take_away_is_not_brought_back_nor_called_misplaced() {
    let mut hotel = dice_room(0);
    hotel.takes = Some((SIT, place(4, 3, 2)));
    let (report, wrong, ends) = build_two_snapshots(&mut hotel, (1, 1));
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!((report.misplaced, report.uneven, report.carried), (0, 0, 1), "{}", shown(&hotel));
    assert_eq!(ends[0], (4, 3, None), "it stays where the wired took it");
}

#[test]
fn the_stacking_tiles_of_the_preset_do_not_raise_what_waits_with_them() {
    let mut json: serde_json::Value = serde_json::from_str(TWO_SNAPSHOTS).unwrap();
    json["furni"].as_array_mut().unwrap().push(
        serde_json::json!({"id": 901, "name": "tile", "className": TILE, "location": {"x": 3, "y": 1, "z": 1.2}, "rotation": 0}),
    );
    let mut hotel = dice_room(0);
    hotel.own_tiles_raise = true;
    hotel.stock.push((78, TILE));
    let preset = read_now(&json.to_string()).unwrap();
    let report = hotel.build(&preset, (1, 1), |plan| plan.drop = Some((7, 6))).unwrap();
    let wrong = wrong_snapshots(&hotel, &preset, (1, 1), true);
    assert!(wrong.is_empty(), "{wrong:#?}\n{}", shown(&hotel));
    assert_eq!((report.unsaved, report.misplaced, report.uneven, report.own_tiles.clone()), (0, 0, 0, vec![(4, 2)]), "{}", shown(&hotel));
    assert_eq!(hotel.has_noted("Check 1: 0 furni"), hotel.has_noted("Check "), "right at once: {}", shown(&hotel));
    assert!(report.told().iter().any(|line| line.contains("Leave them in the room, its wired need them: 4, 2.")));
}

/// A hotel whose club lends every stacking tile, with none in the room.
fn lends_tiles(mut hotel: Hotel) -> Hotel {
    let mut all = (*hotel.kinds).clone();
    let kind = |class: &'static str| Kind { class: class.into(), name: class.into(), size: tile_size(class), is_lent: true, colour: None };
    all.add(STACKING_TILES.map(|class| (Rc::from(class), kind(class))).into());
    hotel.kinds = Rc::new(all);
    hotel.look.furni.remove(&1);
    hotel
}

const BIG_TILE: &str = "tile_stackmagic4x4";
const SMALL_TILE: &str = "tile_stackmagic";

/// Seats in two lines of a long preset, and one on a step where only the smallest stacking tile fits.
fn on_steps() -> (Preset, Hotel) {
    let seats: Vec<_> = (0..24)
        .map(|index| serde_json::json!({"id": index + 1, "className": SIT, "location": {"x": index / 2, "y": index % 2, "z": 0.5}, "rotation": 0}))
        .chain([serde_json::json!({"id": 50, "className": SIT, "location": {"x": 11, "y": 5, "z": 1.5}, "rotation": 0})])
        .collect();
    let preset = read_now(&serde_json::json!({"furni": seats, "wired": {}}).to_string()).unwrap();
    let mut hotel = lends_tiles(Hotel::new(14, 14, 0));
    let mut floor = hotel.look.floor.to_vec();
    floor[6 * 14 + 12] = Some(1);
    hotel.look.floor = floor.into();
    (preset, hotel)
}

#[test]
fn the_stacking_tiles_that_are_missing_are_placed_and_picked_up() {
    let preset = furnished().capture(AREA);
    let usual = small_room().build(&preset, (2, 2), |_| {}).unwrap();
    let mut hotel = lends_tiles(small_room());
    let report = hotel.build(&preset, (2, 2), |_| {}).unwrap();
    assert_eq!(report, usual, "{}", shown(&hotel));
    assert_eq!(hotel.asked_tiles(), [TILE], "it is enough for so few furni");
    assert_eq!((hotel.picked_up.len(), hotel.other_tiles()), (1, Vec::new()));
    assert!(hotel.farewell.is_empty() && hotel.has_noted("The hotel refuses") == 0);
    assert_eq!(sorted(&hotel.capture(Area { x: 2, y: 2, ..AREA })), sorted(&preset));
}

#[test]
fn every_size_that_the_preset_needs_is_placed_and_no_other() {
    let (preset, mut hotel) = on_steps();
    let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
    assert_eq!((report.placed, report.misplaced, report.uneven), (25, 0, 0), "{}", shown(&hotel));
    assert_eq!(hotel.asked_tiles(), [TILE, "tile_stackmagic8x8", SMALL_TILE], "the 6 x 6 is only for two of them");
    assert_eq!((hotel.picked_up.len(), hotel.other_tiles()), (3, Vec::new()));
    assert_eq!(hotel.has_noted("No stacking tile can cover"), 0, "{}", shown(&hotel));

    let (preset, mut hotel) = on_steps();
    hotel.build(&preset, (1, 1), |plan| plan.tile = Some((4, 4))).unwrap();
    assert_eq!((hotel.asked_tiles(), hotel.other_tiles()), (vec![BIG_TILE], Vec::new()), "only the size of the settings");
}

#[test]
fn the_stacking_tiles_of_the_player_and_of_the_preset_stay() {
    let mut json: serde_json::Value = serde_json::from_str(TWO_SNAPSHOTS).unwrap();
    let own = |id: i32, class: &str, x: i32| serde_json::json!({"id": id, "className": class, "location": {"x": x, "y": 1, "z": 1.2}, "rotation": 0});
    json["furni"].as_array_mut().unwrap().extend([own(901, TILE, 3), own(902, "tile_stackmagic8x8", 0), own(903, TILE, 8)]);
    let preset = read_now(&json.to_string()).unwrap();
    for has_one in [false, true] {
        for own_tiles_raise in [false, true] {
            let mut hotel = lends_tiles(dice_room(0));
            hotel.own_tiles_raise = own_tiles_raise;
            if has_one {
                let tile = RoomFurni { class: TILE.into(), place: place(12, 12, 0), z: 0.0, state: None };
                hotel.look.furni.insert(1, tile);
            }
            let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
            let wrong = wrong_snapshots(&hotel, &preset, (1, 1), true);
            assert!(wrong.is_empty(), "{wrong:#?}\n{}", shown(&hotel));
            assert_eq!((report.placed, report.unsaved, report.misplaced, report.uneven), (10, 0, 0, 0), "{}", shown(&hotel));
            assert_eq!(hotel.other_tiles(), [TILE, TILE, "tile_stackmagic8x8"], "those of the preset");
            for (class, at) in [(TILE, (4, 2)), ("tile_stackmagic8x8", (1, 2)), (TILE, (9, 2))] {
                let is_there = |furni: &RoomFurni| *furni.class == *class && (furni.place.x, furni.place.y) == at && (furni.z - 1.2).abs() < 0.01;
                assert!(hotel.look.furni.values().any(is_there), "{class} at {at:?}: {}", shown(&hotel));
            }
            assert_eq!(hotel.look.furni.get(&1).map(|tile| tile.place), has_one.then(|| place(12, 12, 0)), "that of the player goes home");
            assert_eq!(hotel.picked_up.len(), usize::from(!has_one), "{:?}", hotel.asked_tiles());
        }
    }
}

#[test]
fn a_stop_at_any_moment_leaves_no_stacking_tile_behind() {
    let preset = furnished().capture(AREA);
    for delay in [0.0, 300.0] {
        for has_one in [false, true] {
            for tenths in (0..40).chain((40..1_200).step_by(23)) {
                let mut hotel = lends_tiles(small_room());
                hotel.tile_delay_ms = delay;
                if has_one {
                    let tile = RoomFurni { class: TILE.into(), place: place(9, 9, 0), z: 0.0, state: None };
                    hotel.look.furni.insert(1, tile);
                }
                let plan = hotel.plan(&preset, (2, 2));
                hotel.run_until(Job::new(|hand| build(hand, plan)), f64::from(tenths) * 100.0);
                assert_eq!(hotel.other_tiles(), Vec::<String>::new(), "stopped after {tenths} tenths: {}", shown(&hotel));
                assert_eq!(hotel.look.furni.get(&1).map(|tile| tile.place), has_one.then(|| place(9, 9, 0)));
            }
        }
    }
}

#[test]
fn a_stop_while_the_walls_are_hung_picks_them_up_too() {
    let photos = [(90, PHOTO, ":w=1,0 l=6,58 r", "{\"w\":\"b\"}"), (91, PHOTO, ":w=2,0 l=6,58 r", "{\"w\":\"d\"}")];
    let preset = with_walls(&photos).capture(AREA);
    let texts = ["{\"w\":\"a\"}", "{\"w\":\"d\"}", "{\"w\":\"c\"}", "{\"w\":\"b\"}", "{\"w\":\"e\"}"];
    let mut has_wrong_photos = false;
    for tenths in 0..120 {
        let mut hotel = lends_tiles(walled());
        hotel.frames = (0..).zip(texts).map(|(item, text)| (item, PHOTO, text)).collect();
        let plan = hotel.plan(&preset, (1, 1));
        hotel.run_until(Job::new(|hand| build(hand, plan)), f64::from(tenths) * 100.0);
        has_wrong_photos |= hotel.farewell.iter().any(|order| matches!(order, Order::TakeDown(_)));
        assert_eq!(hotel.other_tiles(), Vec::<String>::new(), "stopped after {tenths} tenths: {}", shown(&hotel));
    }
    assert!(has_wrong_photos, "some of them were stopped with others on the walls");
}

#[test]
fn a_size_that_the_hotel_refuses_is_done_without() {
    let preset = furnished().capture(AREA);
    let mut hotel = lends_tiles(small_room());
    hotel.refuses_class = vec![TILE];
    let report = hotel.build(&preset, (2, 2), |_| {}).unwrap();
    assert_eq!((report.placed, report.misplaced, report.is_full), (9, 0, false), "{}", shown(&hotel));
    assert_eq!((hotel.asked_tiles(), hotel.other_tiles()), (vec![BIG_TILE], Vec::new()));
    assert_eq!(hotel.has_noted("The hotel refuses it"), 1);

    let mut hotel = lends_tiles(small_room());
    hotel.refuses_class = STACKING_TILES.to_vec();
    let error = hotel.build(&preset, (2, 2), |_| {}).unwrap_err();
    assert!(error.contains("does not place the stacking tile"), "{error}");
    assert!(hotel.dropped.is_empty(), "nothing else is placed");
    let mut hotel = lends_tiles(small_room());
    hotel.tile_delay_ms = f64::MAX;
    assert!(hotel.build(&preset, (2, 2), |_| {}).unwrap_err().contains("does not place the stacking tile"));
    assert_eq!((hotel.coming.len(), hotel.farewell.len()), (3, 3), "those that can still come are not forgotten");

    for (source, refusals) in [(Source::ClubFirst, 1), (Source::InventoryFirst, 0)] {
        let mut hotel = lends_tiles(small_room());
        (hotel.refuses_class, hotel.stock) = (STACKING_TILES.to_vec(), vec![(900, BACKGROUND), (70, TILE)]);
        let report = hotel.build(&preset, (2, 2), |plan| plan.source = source).unwrap();
        assert_eq!((report.placed, report.misplaced), (9, 0), "it takes the one of the inventory: {}", shown(&hotel));
        assert!(hotel.stock.is_empty() && hotel.other_tiles().is_empty());
        assert_eq!(hotel.has_noted("The hotel refuses it"), refusals);
    }
}

#[test]
fn the_stacking_tile_that_the_preset_needs_is_not_taken_from_the_inventory() {
    let mut json: serde_json::Value = serde_json::from_str(TWO_SNAPSHOTS).unwrap();
    json["furni"].as_array_mut().unwrap().push(
        serde_json::json!({"id": 901, "className": TILE, "location": {"x": 3, "y": 1, "z": 1.2}, "rotation": 0}),
    );
    let preset = read_now(&json.to_string()).unwrap();
    let only_yours = |stock: Vec<(i32, &'static str)>, asks_inventory: bool| {
        let mut hotel = lends_tiles(dice_room(0));
        let furni = [TRIGGER, TRIGGER, SNAPSHOT, SNAPSHOT, SIT, DICE, DICE].into_iter().zip(100..).map(|(class, id)| (id, class));
        hotel.stock = furni.chain(stock).collect();
        let report = hotel.build(&preset, (1, 1), |plan| {
            (plan.source, plan.asks_inventory) = (Source::OnlyInventory, asks_inventory);
            if asks_inventory {
                plan.shelf.clear();
            }
        });
        assert!(hotel.lent.is_empty(), "nothing comes from the club");
        (report.map(|report| (report.placed, report.misplaced)), hotel.other_tiles(), hotel.picked_up.len())
    };
    for asks_inventory in [false, true] {
        let (report, tiles, picked_up) = only_yours(vec![(70, TILE), (71, SMALL_TILE)], asks_inventory);
        assert_eq!((report, tiles, picked_up), (Ok((8, 0)), vec![TILE.to_owned()], 1), "the small one is enough");
    }
    let (report, tiles, picked_up) = only_yours(vec![(70, TILE), (71, TILE)], false);
    assert_eq!((report, tiles, picked_up), (Ok((8, 0)), vec![TILE.to_owned()], 1), "one of the two");
    let (report, ..) = only_yours(vec![(70, TILE)], false);
    assert!(report.unwrap_err().contains("There is no stacking tile"));
}

#[test]
fn a_stacking_tile_that_stays_is_asked_again_and_then_told() {
    let preset = furnished().capture(AREA);
    let mut hotel = lends_tiles(small_room());
    hotel.deaf_pick_ups = 2;
    let report = hotel.build(&preset, (2, 2), |_| {}).unwrap();
    assert!(hotel.other_tiles().is_empty() && report.left_tiles.is_empty());
    let mut hotel = lends_tiles(small_room());
    hotel.deaf_pick_ups = usize::MAX;
    let report = hotel.build(&preset, (2, 2), |_| {}).unwrap();
    assert_eq!((report.left_tiles.len(), report.misplaced), (1, 0));
    assert!(report.told().iter().any(|line| line.starts_with("Stacking tiles of the building that could not be picked up: 1.")));
}

#[test]
fn a_stacking_tile_that_comes_late_is_picked_up_too() {
    let mut json: serde_json::Value = serde_json::from_str(TWO_SNAPSHOTS).unwrap();
    json["furni"].as_array_mut().unwrap().push(
        serde_json::json!({"id": 901, "className": TILE, "location": {"x": 3, "y": 1, "z": 1.2}, "rotation": 0}),
    );
    let preset = read_now(&json.to_string()).unwrap();
    for delay in (3..80).map(|halves| f64::from(halves) * 500.0) {
        let mut hotel = lends_tiles(dice_room(0));
        hotel.look.furni.insert(1, RoomFurni { class: SMALL_TILE.into(), place: place(12, 12, 0), z: 0.0, state: None });
        // Only those of the building are late.
        (hotel.tile_delay_ms, hotel.stock) = (delay, vec![(70, TILE)]);
        let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
        assert_eq!((report.placed, report.misplaced, report.unsaved), (8, 0, 0), "after {delay}: {}", shown(&hotel));
        assert_eq!(hotel.other_tiles(), [TILE], "after {delay}: {}", shown(&hotel));
        let waited = (hotel.picked_up.len(), hotel.coming.len(), hotel.farewell.len());
        assert!(waited.0 + waited.1 >= 1 && waited.1 == waited.2, "after {delay}: those that still have to come are told: {waited:?}");
    }
}

#[test]
fn a_large_stacking_tile_does_not_go_where_somebody_is() {
    let (preset, mut hotel) = on_steps();
    hotel.look.people = vec![(3, 3), (9, 0)];
    let report = hotel.build(&preset, (1, 1), |plan| plan.may_wire = false).unwrap();
    assert_eq!((report.placed, report.misplaced, report.uneven), (25, 0, 0), "{}", shown(&hotel));
    assert!(hotel.other_tiles().is_empty() && hotel.has_noted("Not in its place") == 0, "{}", shown(&hotel));
    assert!(hotel.asked_tiles().contains(&"tile_stackmagic8x8") && hotel.barred == 0, "it does not even try");
}

#[test]
fn when_a_stacking_tile_does_not_move_another_one_goes() {
    let (preset, mut hotel) = on_steps();
    // The plugin does not know of them.
    hotel.hidden_people = vec![(2, 8), (9, 8)];
    let report = hotel.build(&preset, (1, 1), |plan| (plan.may_wire, plan.checks) = (false, 0)).unwrap();
    assert_eq!((report.placed, report.misplaced, report.uneven), (25, 0, 0), "{}", shown(&hotel));
    assert!(hotel.asked_tiles().contains(&"tile_stackmagic8x8") && hotel.barred > 0, "the large one never moves");
    assert!(hotel.other_tiles().is_empty());
}

#[test]
fn a_stacking_tile_of_the_inventory_does_not_raise_what_goes_straight_to_its_place() {
    let (preset, mut hotel) = on_steps();
    let mut json: serde_json::Value = serde_json::from_str(&write_now(&preset)).unwrap();
    // The hotel does not let these be on a stacking tile, and the large one waits there.
    let rollers = (0..12).map(|x| serde_json::json!({"id": 60 + x, "className": ROLLER, "location": {"x": x, "y": 4, "z": 0}, "rotation": 0}));
    json["furni"].as_array_mut().unwrap().extend(rollers);
    hotel.own_tiles_raise = true;
    hotel.build(&read_now(&json.to_string()).unwrap(), (1, 1), |plan| plan.may_wire = false).unwrap();
    let heights: Vec<_> = hotel.look.furni.values().filter(|furni| &*furni.class == ROLLER).map(|furni| furni.z).collect();
    assert_eq!(heights, [0.0; 12]);
}

#[test]
fn the_pile_is_on_the_stacking_tile_with_room_for_the_triggers() {
    let preset = furnished().capture(AREA);
    let mut hotel = lends_tiles(small_room());
    let tile = |class: &str, x| RoomFurni { class: class.into(), place: place(x, 9, 0), z: 0.0, state: None };
    hotel.look.furni.extend([(1, tile(SMALL_TILE, 8)), (2, tile("tile_stackmagic1", 9))]);
    hotel.refuses_class = STACKING_TILES.to_vec();
    let report = hotel.build(&preset, (2, 2), |_| {}).unwrap();
    assert_eq!((report.placed, report.misplaced), (9, 0), "{}", shown(&hotel));
    let (id, pile) = hotel.tile_moves[0];
    assert_eq!(id, 2, "the one of 2 x 1");
    assert!(hotel.dropped.contains(&(pile.x, pile.y)) && hotel.dropped.contains(&(pile.x + 1, pile.y)), "{:?}", hotel.dropped);
    let homes = [1, 2].map(|id| hotel.look.furni[&id].place);
    assert_eq!(homes, [place(8, 9, 0), place(9, 9, 0)], "both go home");
}

/// A room in steps, a preset with furni of every size at every height, and every stacking tile to place.
fn on_many_steps(seed: u32) -> (Preset, Hotel, (i32, i32)) {
    let mut state = seed.wrapping_mul(2_654_435_769) | 1;
    let mut random = move |below: i32| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 4) as i32 % below
    };
    let (width, length) = (9 + random(16), 9 + random(16));
    let mut hotel = lends_tiles(Hotel::new(width, length, 0));
    let mut all = (*hotel.kinds).clone();
    let kind = |class: &str, size| Kind { class: class.into(), name: class.into(), size, is_lent: true, colour: None };
    let classes = [("bench", (1, 2)), ("bed", (2, 3)), ("rug", (2, 2)), (SIT, (1, 1))];
    all.add(classes.map(|(class, size)| (Rc::from(class), kind(class, size))).into());
    hotel.kinds = Rc::new(all);
    let (step, high) = ((3 + random(width), 3 + random(length)), random(3));
    let floor = (0..length).flat_map(|y| (0..width).map(move |x| Some(if x >= step.0 && y >= step.1 { high } else { 0 })));
    hotel.look.floor = floor.collect();
    // Out of its root, so it does not always begin at the same place.
    let root = (random(3), random(3));
    let mut furni: Vec<_> = (0..90)
        .map(|index| {
            let (class, _) = classes[random(4) as usize];
            let (x, y) = (random(width - root.0 - 3), random(length - root.1 - 3));
            let z = f64::from(high + 1) + f64::from(random(300)) / 100.0;
            (x, y, serde_json::json!({"id": index + 1, "className": class, "location": {"x": x, "y": y, "z": z}, "rotation": 2 * random(2)}))
        })
        .collect();
    furni.sort_by_key(|(x, y, _)| (*x, *y));
    let mut furni: Vec<_> = furni.into_iter().map(|(.., furni)| furni).collect();
    furni.push(serde_json::json!({"id": 200, "className": SIT, "location": {"x": 0, "y": 0, "z": 0}, "rotation": 0}));
    let spots: Vec<(i32, i32)> = (0..width - root.0).flat_map(|x| (0..length - root.1).map(move |y| (x, y))).collect();
    let level: Vec<_> = spots.into_iter().filter(|(x, y)| hotel.look.is_level((x + root.0, y + root.1), (2, 2))).collect();
    for id in 300..300 + random(3) {
        let (x, y) = level[random(level.len() as i32) as usize];
        furni.push(serde_json::json!({"id": id, "className": TILE, "location": {"x": x, "y": y, "z": 3.5}, "rotation": 0}));
    }
    // Some of them in no order, and some where the player has stacking tiles already.
    if random(2) == 0 {
        furni.sort_by_key(|furni| furni["id"].as_i64().unwrap() * 37 % 97);
    }
    if random(3) == 0 {
        for id in 2..5 {
            let (x, y) = level[random(level.len() as i32) as usize];
            let (at, z) = (place(x + root.0, y + root.1, 0), f64::from(high) + f64::from(random(4)) / 2.0);
            hotel.look.furni.insert(id, RoomFurni { class: TILE.into(), place: at, z, state: None });
            hotel.heights.insert(id, z);
        }
    }
    hotel.step_ms = [STEP_MS, 100.0][random(2) as usize];
    (read_now(&serde_json::json!({"furni": furni, "wired": {}}).to_string()).unwrap(), hotel, root)
}

/// The stacking tiles that the player has there besides the one that is used, as they are.
fn besides(hotel: &Hotel) -> Vec<Option<RoomFurni>> {
    (3..5).map(|id| hotel.look.furni.get(&id).cloned()).collect()
}

#[test]
fn with_several_stacking_tiles_every_furni_is_right_at_once() {
    let (mut sizes, mut doubled, mut rooms) = (HashSet::new(), 0, 0);
    for seed in 1..=120 {
        let (preset, mut hotel, root) = on_many_steps(seed);
        let (yours, moving) = (besides(&hotel), [60, 100][seed as usize % 2]);
        let report = hotel.build(&preset, root, |plan| (plan.may_wire, plan.pace.moving) = (false, moving)).unwrap();
        assert_eq!(besides(&hotel), yours, "room {seed}");
        let yours = (2..5).filter(|id| hotel.look.furni.contains_key(id)).count();
        rooms += usize::from(yours > 0);
        doubled += if yours == 0 { hotel.doubled.len() } else { 0 };
        sizes.insert(hotel.asked_tiles().len());
        assert_eq!(hotel.unheard, 0, "room {seed}: {}", shown(&hotel));
        assert_eq!(hotel.has_noted("Check 1: 0 furni"), hotel.has_noted("Check "), "room {seed}, right at once: {}", shown(&hotel));
        assert_eq!((report.misplaced, report.uneven), (0, 0), "room {seed}: {}", shown(&hotel));
        assert_eq!(hotel.other_tiles().len(), report.own_tiles.len() + yours, "room {seed}: {:?}", hotel.other_tiles());
    }
    assert!(rooms > 20, "some of them with stacking tiles of the player: {rooms}");
    assert!(sizes.len() >= 2, "some of them with several stacking tiles: {sizes:?}");
    // Without those of the player, only where a large one has nowhere else to go.
    assert!(doubled < 20, "{doubled} of more than 10,000 furni went on two stacking tiles");
}

#[test]
fn what_the_hotel_misses_does_not_spoil_what_comes_next() {
    for seed in 1..=40 {
        for (lost, lag) in [(40, (usize::MAX, 0.0)), (11, (usize::MAX, 0.0)), (0, (40, 700.0)), (0, (40, 2_000.0))] {
            let (preset, mut hotel, root) = on_many_steps(seed);
            (hotel.loses_every_order, hotel.lag) = (lost, lag);
            let may_wire = seed % 2 == 0;
            let report = hotel.build(&preset, root, |plan| (plan.may_wire, plan.pace.moving) = (may_wire, 60)).unwrap();
            let wrong: Vec<usize> = hotel.notes.iter().filter_map(|note| note.text.strip_prefix("Check 1: ")?.split(' ').next()?.parse().ok()).collect();
            assert!(wrong.iter().all(|wrong| *wrong <= 5), "room {seed}, {lost} {lag:?}: {wrong:?} {}", shown(&hotel));
            assert_eq!((report.misplaced, report.uneven), (0, 0), "room {seed}, {lost} {lag:?}: {}", shown(&hotel));
        }
    }
}

#[test]
fn two_heights_never_come_together() {
    // Nothing goes out of the way in so small a room, so the stacking tile of the preset stays there and both need the height.
    let seats = (0..12).map(|index| serde_json::json!({"id": index + 1, "className": SIT, "location": {"x": 1, "y": 1, "z": 1.0 + f64::from(index) * 0.25}, "rotation": 0}));
    let own = serde_json::json!({"id": 100, "className": TILE, "location": {"x": 0, "y": 0, "z": 3.5}, "rotation": 0});
    let preset = read_now(&serde_json::json!({"furni": seats.chain([own]).collect::<Vec<_>>(), "wired": {}}).to_string()).unwrap();
    for (step_ms, moving) in [(50.0, 60), (100.0, 40), (100.0, 60), (100.0, 100)] {
        let mut hotel = lends_tiles(Hotel::new(3, 3, 0));
        hotel.step_ms = step_ms;
        let report = hotel.build(&preset, (0, 0), |plan| (plan.may_wire, plan.pace.moving) = (false, moving)).unwrap();
        assert_eq!((hotel.unheard, hotel.doubled.len()), (0, 12), "{step_ms} {moving}: {}", shown(&hotel));
        assert_eq!((report.misplaced, report.uneven, hotel.has_noted("Check 1: 0 furni")), (0, 0, 1), "{step_ms} {moving}: {}", shown(&hotel));
    }
    // Those of the inventory come one after the other, each at the height that it had.
    let (preset, mut hotel) = on_steps();
    (hotel.own_tiles_raise, hotel.tile_delay_ms, hotel.step_ms) = (true, 350.0, 100.0);
    let report = hotel.build(&preset, (1, 1), |plan| (plan.may_wire, plan.pace.moving) = (false, 60)).unwrap();
    assert_eq!((hotel.unheard, report.misplaced, report.uneven), (0, 0, 0), "{}", shown(&hotel));
    assert!(hotel.picked_up.len() > 1, "{:?}", hotel.picked_up);
}

/// Seats in a line, each one at its own height.
fn line_of_seats() -> Preset {
    let seats: Vec<_> = (0..6)
        .map(|x| serde_json::json!({"id": x + 1, "className": SIT, "location": {"x": x, "y": 0, "z": 1.5 + f64::from(x) * 0.5}, "rotation": 0}))
        .collect();
    read_now(&serde_json::json!({"furni": seats, "wired": {}}).to_string()).unwrap()
}

#[test]
fn the_other_stacking_tiles_of_the_player_stay_as_they_are() {
    let with_others = || {
        let mut hotel = Hotel::new(12, 12, 0);
        // One of the same class as the one that is used, and another one that the settings leave out.
        for (id, class, at, z) in [(2, TILE, place(2, 2, 0), 0.0), (3, "tile_stackmagic8x8", place(3, 0, 0), 2.35)] {
            hotel.look.furni.insert(id, RoomFurni { class: class.into(), place: at, z, state: None });
            hotel.heights.insert(id, z);
        }
        let mut all = (*lends_tiles(Hotel::new(1, 1, 0)).kinds).clone();
        all.add(hotel.kinds.of(SIT).map(|kind| (Rc::from(SIT), kind.clone())).into_iter().collect());
        hotel.kinds = Rc::new(all);
        hotel
    };
    let mut hotel = with_others();
    let report = hotel.build(&line_of_seats(), (2, 3), |plan| (plan.may_wire, plan.tile) = (false, Some((2, 2)))).unwrap();
    assert_eq!((report.misplaced, report.uneven, hotel.unheard), (0, 0, 0), "{}", shown(&hotel));
    assert_eq!(hotel.has_noted("Check 1: 0 furni"), 1, "right at once: {}", shown(&hotel));
    let seen = [2, 3].map(|id| (hotel.look.furni[&id].place, hotel.look.furni[&id].z));
    assert_eq!(seen, [(place(2, 2, 0), 0.0), (place(3, 0, 0), 2.35)]);
    assert!(hotel.picked_up.is_empty() && hotel.tile_moves.iter().all(|(id, _)| *id == 1), "{:?}", hotel.tile_moves);
    // The same when it is stopped while they have another height.
    let mut asked_back = 0;
    for end in (0..60).map(|index| f64::from(index) * 100.0) {
        let mut hotel = with_others();
        let mut plan = hotel.plan(&line_of_seats(), (2, 3));
        (plan.may_wire, plan.tile) = (false, Some((2, 2)));
        if hotel.run_until(Job::new(|hand| build(hand, plan)), end).is_none() {
            let has = |id, centimeters| hotel.farewell.contains(&Order::Raise { id, centimeters });
            assert!(has(3, 235) || hotel.look.furni[&3].z == 2.35, "{end}: {:?}", hotel.farewell);
            asked_back += usize::from(has(3, 235) && has(2, 0));
        }
    }
    assert!(asked_back > 0);
}

#[test]
fn a_stacking_tile_that_does_not_go_away_has_the_same_height() {
    let mut hotel = lends_tiles(Hotel::new(10, 10, 0));
    for (id, class, at) in [(1, TILE, place(3, 3, 0)), (2, BIG_TILE, place(2, 2, 0))] {
        hotel.look.furni.insert(id, RoomFurni { class: class.into(), place: at, z: 0.0, state: None });
        hotel.heights.insert(id, 0.0);
    }
    hotel.stuck_tile = (0, usize::MAX);
    let report = hotel.build(&line_of_seats(), (1, 3), |plan| (plan.may_wire, plan.drop) = (false, Some((2, 2)))).unwrap();
    assert_eq!((report.misplaced, report.uneven), (0, 0), "{}", shown(&hotel));
}

#[test]
fn a_stacking_tile_that_comes_while_the_furni_go_to_their_places_goes_too() {
    for delay in [7_000.0, 8_000.0, 9_500.0, 11_000.0] {
        let seats: Vec<_> = (0..25)
            .map(|index| serde_json::json!({"id": index + 1, "className": SIT, "location": {"x": index % 5, "y": index / 5, "z": 1.0 + f64::from(index % 5) * 0.5}, "rotation": 0}))
            .collect();
        let preset = read_now(&serde_json::json!({"furni": seats, "wired": {}}).to_string()).unwrap();
        let mut hotel = lends_tiles(Hotel::new(10, 10, 0));
        hotel.look.furni.insert(1, RoomFurni { class: TILE.into(), place: place(8, 8, 0), z: 0.0, state: None });
        (hotel.own_tiles_raise, hotel.tile_delay_ms) = (true, delay);
        let report = hotel.build(&preset, (0, 0), |plan| plan.may_wire = false).unwrap();
        assert_eq!((report.misplaced, report.uneven, hotel.has_noted("Check 1: 0 furni")), (0, 0, 1), "{delay}: {}", shown(&hotel));
        assert!(hotel.has_noted("Missed:") <= 1 && hotel.other_tiles().is_empty(), "{delay}: {}", shown(&hotel));
    }
}

#[test]
fn a_wired_remembers_stacking_tiles_and_furni_on_the_same_tile() {
    let furni = [(1, SNAPSHOT, 1, 0.0), (2, TILE, 3, 1.0), (3, TILE, 3, 2.0), (4, CHAIR, 3, 2.5)];
    let furni = furni.map(|(id, class, at, z)| serde_json::json!({"id": id, "className": class, "location": {"x": at, "y": at, "z": z}, "rotation": 0}));
    let bindings = [(2, 100), (3, 200), (4, 50)].map(|(id, height)| serde_json::json!({"wiredId": 1, "furniId": id, "location": {"x": 3, "y": 3}, "rotation": 0, "altitude": height}));
    let effect = serde_json::json!({"wiredId": 1, "items": [2, 3, 4], "options": [1, 1, 1, 1, 0], "config": "", "delay": 0});
    let preset = read_now(&serde_json::json!({"furni": furni, "wired": {"effects": [effect]}, "bindings": bindings}).to_string()).unwrap();
    for lost in [0, 2] {
        let mut hotel = lends_tiles(Hotel::new(10, 10, 0));
        hotel.loses_every_move = lost;
        let report = hotel.build(&preset, (1, 1), |_| {}).unwrap();
        assert_eq!((report.unsaved, report.misplaced, report.uneven), (0, 0, 0), "{}", shown(&hotel));
        assert_eq!(wrong_snapshots(&hotel, &preset, (1, 1), false), Vec::<String>::new());
        assert_eq!(hotel.has_noted("Not as its wired has to remember it"), 0, "{}", shown(&hotel));
    }
}

#[test]
fn the_stacking_tile_goes_home_after_the_wired_that_waited_for_the_chests() {
    let furni = [(1, CHEST, 1, 0.0), (2, SNAPSHOT, 2, 0.0), (3, CHAIR, 3, 1.0), (4, TILE, 4, 1.5)];
    let furni = furni.map(|(id, class, at, z)| serde_json::json!({"id": id, "className": class, "location": {"x": at, "y": at, "z": z}, "rotation": 0}));
    let binding = serde_json::json!({"wiredId": 2, "furniId": 3, "location": {"x": 4, "y": 4}, "rotation": 0, "altitude": 200});
    let effect = serde_json::json!({"wiredId": 2, "items": [3], "options": [1, 1, 1, 1, 0], "config": "", "delay": 0});
    let preset = read_now(&serde_json::json!({"furni": furni, "wired": {"effects": [effect]}, "bindings": [binding]}).to_string()).unwrap();
    let mut hotel = lends_tiles(Hotel::new(10, 10, 0));
    hotel.look.furni.insert(1, RoomFurni { class: TILE.into(), place: place(8, 8, 0), z: 0.0, state: None });
    hotel.fail_wired_key_once = Some("wiredfurni.error.require_chests");
    let report = hotel.build(&preset, (0, 0), |_| {}).unwrap();
    assert_eq!(hotel.has_noted("Retrying 1 chest-dependent wired"), 1, "{}", shown(&hotel));
    assert_eq!((report.unsaved, report.misplaced, report.uneven), (0, 0, 0), "{}", shown(&hotel));
    assert_eq!(hotel.look.furni[&1].place, place(8, 8, 0));
    let own: Vec<_> = hotel.look.furni.iter().filter(|(id, furni)| **id != 1 && &*furni.class == TILE).map(|(_, furni)| (furni.place, furni.z)).collect();
    assert_eq!(own, [(place(4, 4, 0), 1.5)]);
}

#[test]
fn during_the_checks_another_stacking_tile_goes_when_one_cannot() {
    let mut hotel = lends_tiles(Hotel::new(12, 12, 0));
    for (id, class, at) in [(1, TILE, place(10, 10, 0)), (2, "tile_stackmagic8x8", place(4, 4, 0))] {
        hotel.look.furni.insert(id, RoomFurni { class: class.into(), place: at, z: 0.0, state: None });
        hotel.heights.insert(id, 0.0);
    }
    let preset = line_of_seats();
    let mut plan = hotel.plan(&preset, (0, 0));
    (plan.may_wire, plan.drop) = (false, Some((10, 10)));
    // The large one is not seen to be refused, and nothing is right before the checks.
    (hotel.hidden_people, hotel.loses_first_moves) = (vec![(3, 3)], 12);
    let report = hotel.run(Job::new(|hand| build(hand, plan))).unwrap();
    assert_eq!((report.misplaced, report.uneven), (0, 0), "{}", shown(&hotel));
    assert!(hotel.barred > 0 && hotel.has_noted("Check 1: 6 furni") == 1, "{}", shown(&hotel));
}
