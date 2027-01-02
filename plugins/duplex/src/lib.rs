use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;
use std::task::Poll;

use plugins::prelude::*;

mod accents;
mod area;
mod boards;
mod build;
mod capture;
mod crowd;
mod dialogs;
mod files;
mod format;
mod hangings;
mod journal;
mod labels;
mod letters;
mod library;
mod list;
mod look;
mod memory;
mod orders;
mod pack;
mod pad;
mod pages;
mod picking;
mod placement;
mod post_config;
mod preview;
mod progress;
mod room_copy;
mod room_preview;
mod script;
mod settings;
mod site;
mod special;
mod sprites;
mod stock;
mod turning;
mod variables;
mod waiting;
mod walls;
mod window;
mod wired;

use area::Area;
use build::{Plan, Report, build};
use capture::{Capture, Captured, capture};
use crowd::{Crowd, Taken};
use format::{Preset, ReadError};
use hangings::{Hangings, picture, picture_size};
use journal::Journal;
use labels::Labels;
use library::{Library, Row, split, tidy, within};
use look::{Eyes, Kinds, recolorable};
use orders::carry_out;
use pack::{Model, pack, unpack};
use pad::{Controls, Pad};
use picking::{Goal, Picking};
use placement::{Outline, Placement};
use post_config::{FurniOverride, PostConfig};
use preview::{Painting, Preview, painting};
use progress::{Gauge, Stage};
use room_copy::{GroupInfo, RoomLiveState, RoomSettingsInfo, parse_guest_room_result};
use room_preview::RoomPreview;
use script::{Added, Arrival, Carry, Clicked, Job, Note, Order, Saved, Weight};
use settings::Options;
use site::Site;
use stock::{Need, Owned, Part, Supply, needs, shelf};
use turning::Turn;
use walls::{Aim, Ground, Hook, Hung, Lending, Walls, around};
use window::{Carrier, Follower, Lists, Picker, Placer, Side, What, title_of};
use wired::{ValidationError, WiredKind, WiredSettings, read_variables};

const TICK: Duration = Duration::from_millis(50);
/// Nothing is read or built faster than this, and each step costs time that the client counts.
const SLOW_TICK: Duration = Duration::from_millis(100);
/// To go over the text of a file is work, and to understand it comes right after.
const TEXT_AT_ONCE: usize = 100_000;
/// For each so many furni of a preset there is a rest before it is kept.
const KEPT_AT_ONCE: usize = 100;
/// When the page was asleep for longer, the hotel had no time to answer either.
const LONGEST_TICK: Duration = Duration::from_secs(1);
/// The size of the small picture of what goes on the walls.
const LOOK: (i32, i32) = (392, 176);
/// Where the small window says what the colours mean.
const LEGEND: (i32, i32) = (12, 116);
const BAR: (u32, u32) = (396, 18);
/// How far from the middle of the room they are first seen with the arrows.
const CLEAREST: i32 = 8;
const LOOK_AGAIN: Duration = Duration::from_millis(100);
/// The last wired that were opened can still arrive for a moment.
const HUSH: Duration = Duration::from_secs(2);
const UNREAD: &str = "The list of your presets cannot be read. Their files stay as they are, and new presets are kept apart.";
/// The hotel has its own words for this question.
const CLUB_QUESTION: &str = "room.confirm.hide_room";
const CLUB_WORDS: &str = "While somebody else is here, furni of the Builders Club hide the room from others. Place them?";
/// The hotel hears ten messages of a plugin each second, and thirty after a pause. The rest would be lost.
const MESSAGES_A_SECOND: f64 = 9.0;
const MOST_AT_ONCE: f64 = 24.0;
/// The window for choosing a tile was closed when it has not been drawn for so long.
const CLOSED: Duration = Duration::from_millis(900);
/// The client takes a moment to show what goes with the pointer.
const TAKING: Duration = Duration::from_secs(1);
const PLACEMENT: &str = "placement";
/// How long after a stop what was asked for can still come.
const LATE: Duration = Duration::from_secs(3);
const FLOOR: i32 = 0;
const WALL: i32 = 1;
const FRAME: Color = Color::of(0x41_8d_b0);

const BUSY: &str = "Something is still being done. Stop it first.";
const NO_ROOM: &str = "Go to a room first.";
const STOPPED: &str = "Stopped.";

/// A preset with all that the window says of it.
struct Opened {
    model: Model,
    kinds: Kinds,
    painting: Painting,
}

/// A preset ready to be kept, and how long its text is.
struct Kept {
    packed: Vec<u8>,
    length: u64,
}

/// What some work ends with.
enum Outcome {
    Built(Result<Report, String>),
    /// With the length of its text.
    Captured(String, Result<(Captured, Kept), String>),
    /// One of the files that were left for it, with its length.
    Read(String, Result<(Preset, Kept), ReadError>),
    /// A JSON preset imported directly from the clipboard.
    ImportedClipboard(String, Result<(Preset, Kept), ReadError>),
    /// A preset as the text of a G-Presets file, for the clipboard.
    ExportedClipboard(String, Option<String>),
    Opened(String, Option<Box<Opened>>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Task {
    Building,
    Capturing,
    /// Reading a file or clipboard JSON, which has nothing to do with the room.
    Reading,
}

struct Work {
    task: Task,
    job: Job<Outcome>,
    clock_ms: f64,
    /// What waits until the hotel can hear more.
    waiting: VecDeque<Order>,
}

/// A furni of the Builders Club that waits until the player says yes: its page, its offer, its colour and its place.
type OnFloor = (i32, i32, String, i32, i32, i32);

enum Waiting {
    Floor(OnFloor),
    Wall(Lending),
}

/// What the player is hanging, and when it was last seen with the pointer.
struct Carrying {
    carry: Carry,
    /// Whether the client shows it with the pointer: only over a wall, or it would cover the buttons.
    is_held: bool,
    /// How the client calls it. With another one the player hangs something else.
    held_as: Option<String>,
    since: Duration,
    /// Where they would go with a click on the floor.
    hangings: Hangings,
    /// How they hang together, for the small picture.
    pose: Vec<(Hung, Hook)>,
    /// How that picture is seen, and how large it was.
    sight: Sight,
    pictured: (i32, i32),
    /// With the last tile that the pointer was over.
    aim: Aim,
    /// Whether they are seen there. Over a wall the client shows the one that is carried.
    is_aimed: bool,
    pad: Pad,
    wall_top: f64,
}

/// Whether the player lets the Builders Club hide the room.
#[derive(Default)]
enum Club {
    #[default]
    Unasked,
    Asked(String, Vec<Waiting>),
    Allowed,
}

/// The preset that is open in the window.
struct Chosen {
    name: String,
    model: Model,
    kinds: Kinds,
    needs: Vec<Need>,
    is_counted: bool,
}

#[plugin]
struct Presets {
    settings: Options,
    /// The tile where the furni are dropped in each room.
    drops: BTreeMap<i32, (i32, i32)>,
    /// The offers of the Builders Club for the walls, by the class of their furni. Only the client can look for them.
    offers: BTreeMap<String, i32>,
    /// How the preset that is chosen is turned.
    #[skip]
    turn: Turn,
    /// Whether it is seen in another way than when it was last shown in the room.
    #[skip]
    is_changed: bool,
    open: BTreeSet<String>,
    #[skip]
    library: Library,
    #[skip]
    words: String,
    #[skip]
    new_name: String,
    #[skip]
    folder_name: String,
    /// Whether the name of a new folder is being written.
    #[skip]
    names_folder: bool,
    /// What the list shows.
    #[skip]
    rows: Vec<Row>,
    #[skip]
    lists: Lists,
    #[skip]
    preview: Preview,
    #[skip]
    side: Side,
    /// Per-furni Post-Config overrides for the currently selected preset.
    #[skip]
    post_config: PostConfig,
    /// Selected row index in the Post-Config list.
    #[skip]
    config_row: Option<usize>,
    /// Live floorplan, door, visualization settings, group ID, and Area Hide entries.
    #[skip]
    live: RoomLiveState,
    /// When applying a floorplan, tolerates the hotel reloading the same room instead of stopping the build.
    #[skip]
    expecting_reload_room: Option<i32>,
    /// The question about deleting a preset, and which one.
    #[skip]
    deletes: Option<(String, String)>,
    #[skip]
    messages: f64,
    #[skip]
    refilled: Duration,
    #[skip]
    picker_drawn: Duration,
    #[skip]
    chosen: Option<Chosen>,
    /// The name of the one that is being read to show it.
    #[skip]
    opening: Option<String>,
    #[skip]
    said: Vec<String>,
    #[skip]
    journal: Journal,
    #[skip]
    labels: Labels,
    #[skip]
    walls: Walls,
    #[skip]
    carrying: Option<Carrying>,
    #[skip]
    controls: Controls,
    #[skip]
    eyes: Eyes,
    #[skip]
    work: Option<Work>,
    /// What is still to be built, seen through in the room.
    #[skip]
    site: Option<Site>,
    /// How far the last building came.
    #[skip]
    gauge: Gauge,
    #[skip]
    timer: Timer,
    /// What is still picked up after a build that was stopped.
    #[skip]
    leaving: VecDeque<Order>,
    /// The stacking tiles that were asked for just before a stop, by their class and their tile. They are picked up if they come by then.
    #[skip]
    unwanted: Vec<(&'static str, (i32, i32), Duration)>,
    #[skip]
    leaver: Timer,
    #[skip]
    ticked: Duration,
    #[skip]
    hushed: Duration,
    #[skip]
    club: Club,
    #[skip]
    picking: Option<Picking>,
    #[skip]
    room_preview: Option<RoomPreview>,
    #[skip]
    pointer: Timer,
}

#[events]
impl Events for Presets {
    fn started(&mut self) {
        self.library = Library::open();
        self.messages = MOST_AT_ONCE;
        let titled = |file: String| title_of(&file).map(|title| (file, title));
        self.library.left = Storage.names().into_iter().filter_map(titled).collect();
        self.sort();
        let count = self.library.entries.len() + self.library.left.len();
        self.say(match count {
            _ if self.library.is_unread => UNREAD.to_owned(),
            1 => "1 preset".to_owned(),
            _ => format!("{count} presets"),
        });
    }

    fn settings_changed(&mut self) {
        self.count_again();
    }

    fn inventory_loaded(&mut self, loaded: &InventoryLoaded) {
        if loaded.part == Belongings::Furni {
            self.count_again();
        }
    }

    fn room_entered(&mut self) {
        self.eyes.forget_floor();
        self.count_again();
        if let Some(expected) = self.expecting_reload_room {
            if Room.info().is_some_and(|room| room.id == expected) {
                if let Some(work) = self.work.as_ref().filter(|work| work.is_building()) {
                    work.job.heard(|heard| heard.room_reloaded = true);
                }
            } else {
                self.expecting_reload_room = None;
                if let Some(mut work) = self.work.take_if(|work| work.is_in_room()) {
                    work.job.take_farewell();
                    self.end_work(&work, vec!["Stopped: you left the room.".into()], true);
                }
            }
        }
    }

    fn room_left(&mut self) {
        self.eyes.forget_floor();
        self.leave_picking();
        self.leave_room_preview();
        self.leaving.clear();
        self.leaver.stop();
        self.unwanted.clear();
        if self.expecting_reload_room.is_some() && self.work.as_ref().is_some_and(Work::is_building) {
            if let Some(site) = &mut self.site {
                site.forget();
            }
            return;
        }
        if let Some(mut work) = self.work.take_if(|work| work.is_in_room()) {
            // There is nothing to put back in another room.
            work.job.take_farewell();
            self.end_work(&work, vec!["Stopped: you left the room.".into()], true);
        }
    }

    fn click(&mut self, click: &mut Click) {
        if click.target == Target::Window {
            return;
        }
        if self.room_preview.is_some() {
            click.cancel();
            return;
        }
        if let Some(carrying) = self.carrying.as_ref().filter(|carrying| !carrying.carry.group.is_empty()) {
            // The player may be placing something else meanwhile.
            if carrying.is_held || Inventory.carried().is_none() {
                self.aim(click);
            }
            return;
        }
        if self.picking.is_none() {
            return;
        }
        click.cancel();
        if self.picking.as_ref().is_some_and(Picking::is_bind_furni) {
            return self.bind_clicked_furni(click);
        }
        if self.picking.as_ref().is_some_and(Picking::is_of_furni) {
            return self.choose_furni(click);
        }
        let under = match &click.target {
            Target::Tile(tile) => Some(*tile),
            target => target.furni().and_then(|furni| furni.tile),
        };
        if let Some(tile) = click.tile.or(under) {
            self.pick(tile);
        }
    }

    fn right_click(&mut self, click: &mut RightClick) {
        if self.picking.is_some() && click.target != Target::Window {
            click.cancel();
            self.leave_place();
        }
    }

    fn key_pressed(&mut self, press: &mut KeyPress) {
        if press.key == Key::Escape && self.room_preview.is_some() {
            press.cancel();
            self.stop_room_preview();
        } else if press.key == Key::Escape && self.picking.is_some() {
            press.cancel();
            self.leave_place();
        } else if press.key == Key::Escape && self.carrying.as_ref().is_some_and(|carrying| !carrying.is_held) {
            press.cancel();
            self.stop();
        } else if let Some(Picking { placement: Some(placement), floor, .. }) = &mut self.picking
            && placement.is_left
            && let Some(step) = pad::tile_step_of(press.key)
        {
            press.cancel();
            placement.push(step, floor);
        } else if self.controls.uses_arrows
            && self.may_choose_floor()
            && let Some(carrying) = &mut self.carrying
            && let Some(step) = pad::step_of(press.key, self.controls.steps())
        {
            press.cancel();
            carrying.aim.push = (carrying.aim.push.0 + step.0, carrying.aim.push.1 + step.1);
        }
    }

    /// The wheel with Ctrl makes the room larger, and turns the preset while its place is chosen.
    fn zoom(&mut self, zoom: &mut ZoomChange) {
        if zoom.by_wheel && self.may_turn() {
            zoom.cancel();
            self.turn_picked(zoom.to as i32 > zoom.from as i32);
        }
    }

    fn furni_added(&mut self, added: &FurniAdded) {
        if self.is_unwanted(added) {
            return carry_out(Order::PickUp(added.furni.id.number));
        }
        let Some(work) = self.work.as_ref().filter(|work| work.is_building()) else { return };
        let furni = &added.furni;
        if let Some(tile) = furni.tile.filter(|_| !furni.id.on_wall) {
            let added = Added { id: furni.id.number, class: furni.class.code.clone(), at: (tile.x, tile.y) };
            work.job.heard(|heard| heard.added.push_back(added));
        }
        if let Some(hanging) = self.walls.of(furni.id.number).filter(|_| furni.id.on_wall) {
            let is_yours = Me.user().is_some_and(|me| me.id == furni.owner_id);
            let (hook, text) = (hanging.hook, hanging.text.clone());
            let arrival = Arrival { id: furni.id.number, class: furni.class.code.clone(), hook, text, state: furni.state, is_yours };
            work.job.heard(|heard| heard.hung.push_back(arrival));
        }
    }

    fn furni_gone(&mut self, gone: &FurniGone) {
        if let Some(work) = self.work.as_ref().filter(|work| work.is_building()) {
            work.job.heard(|heard| heard.gone.push(gone.furni.id));
        }
    }

    #[packets(
        Incoming::WiredFurniTrigger,
        Incoming::WiredFurniCondition,
        Incoming::WiredFurniAction,
        Incoming::WiredFurniAddon,
        Incoming::WiredFurniSelector,
        Incoming::WiredFurniVariable,
        Incoming::WiredUiConfiguration,
        Incoming::WiredUiSaveConfigurationResult,
        Incoming::RoomReady,
        Incoming::FloorHeightMap,
        Incoming::AreaHide,
        Incoming::RoomEntryTile,
        Incoming::RoomVisualizationSettings,
        Incoming::Objects,
        Incoming::ObjectAdd,
        Incoming::ObjectUpdate,
        Incoming::ObjectDataUpdate,
        Incoming::ObjectRemove,
        Incoming::GetGuestRoomResult,
        Incoming::RoomSettingsData,
        Incoming::RoomSettingsSaved,
        Incoming::RoomSettingsSaveError,
        Incoming::GuildEditInfo,
        Incoming::GroupDetails,
        Incoming::GuildEditFailed,
        Incoming::Items,
        Incoming::ItemAdd,
        Incoming::ItemUpdate,
        Incoming::ItemDataUpdate,
        Incoming::ItemRemove,
        Incoming::ItemRemoveMultiple,
        Incoming::FurnitureLabelsAndRegions,
        Incoming::FurnitureLabelsAndRegionsUpdate,
        Incoming::WiredSaveSuccess,
        Incoming::WiredValidationError,
        Incoming::WiredAllVariablesDiffs,
        Incoming::WiredAllVariableHolders,
        Incoming::WiredLinkConfiguration,
        Incoming::WiredLinkOperationResult,
        Incoming::ChestPreferencesUpdateSuccess,
        Incoming::NotificationDialog,
        Incoming::ErrorReport,
        Incoming::BuildersClubPlacementWarning
    )]
    fn packet_in(&mut self, packet: &mut PacketIn) {
        if packet.name == Incoming::BuildersClubPlacementWarning {
            return self.hear_club(packet);
        }
        match packet.name {
            Incoming::RoomReady => {
                self.eyes.forget_floor();
                let model = packet.read::<String>().unwrap_or_default();
                self.live.enter(model);
                self.walls.enter();
                return self.labels.enter();
            }
            Incoming::FloorHeightMap => {
                self.eyes.forget_floor();
                self.walls.hear_height(packet.fields());
                self.live.hear_floor_map(packet.fields());
                let map = self.live.map.clone();
                if let Some(work) = self.work.as_ref().filter(|work| work.is_building()) {
                    work.job.heard(|heard| heard.floor_map = Some(map));
                }
                return;
            }
            Incoming::AreaHide => return self.live.hear_area_hide(packet.fields()),
            Incoming::Objects => return self.live.hear_objects(packet.fields()),
            Incoming::ObjectAdd => return self.live.hear_object_added(packet.fields()),
            Incoming::ObjectUpdate => return self.live.hear_object_updated(packet.fields()),
            Incoming::ObjectDataUpdate => return self.live.hear_object_data_update(packet.fields()),
            Incoming::ObjectRemove => return self.live.hear_object_removed(packet.fields()),
            Incoming::RoomEntryTile => return self.live.hear_entry_tile(packet.fields()),
            Incoming::RoomVisualizationSettings => return self.live.hear_visualization(packet.fields()),
            Incoming::GetGuestRoomResult => {
                if let Some(snap) = parse_guest_room_result(packet.fields()) {
                    if Room.info().is_some_and(|r| r.id == snap.room_id) {
                        self.live.group_id = snap.group_id;
                    }
                    if let Some(work) = self.work.as_ref().filter(|work| work.is_in_room()) {
                        work.job.heard(|heard| heard.guest_room = Some(snap));
                    }
                }
                return;
            }
            Incoming::Items => return self.walls.hear_all(packet.fields()),
            Incoming::ItemAdd | Incoming::ItemUpdate => {
                let moved = self.walls.hear_one(packet.fields()).and_then(|id| Some((id, self.walls.of(id)?.hook)));
                if let Some(work) = self.work.as_ref().filter(|work| work.is_building()) {
                    work.job.heard(|heard| heard.moved.extend(moved));
                }
                return;
            }
            Incoming::ItemDataUpdate => return self.walls.hear_text(packet.fields()),
            Incoming::ItemRemove => {
                let id = packet.read::<String>().and_then(|id| id.trim().parse().ok());
                return id.into_iter().for_each(|id| self.walls.forget(id));
            }
            Incoming::ItemRemoveMultiple => {
                return packet.read::<Vec<i32>>().into_iter().flatten().for_each(|id| self.walls.forget(id));
            }
            Incoming::FurnitureLabelsAndRegions => return self.labels.hear_all(packet.fields()),
            Incoming::FurnitureLabelsAndRegionsUpdate => {
                let changes = self.labels.hear_changes(packet.fields());
                if let Some(work) = self.work.as_ref().filter(|work| work.is_building()) {
                    work.job.heard(|heard| heard.labels.extend(changes));
                }
                return;
            }
            _ => {}
        }
        let kind = WiredKind::shown_by(packet.name);
        let Some(work) = self.work.as_ref().filter(|work| work.is_in_room()) else {
            if (kind.is_some()
                || matches!(
                    packet.name,
                    Incoming::WiredUiConfiguration | Incoming::WiredLinkConfiguration | Incoming::RoomSettingsData | Incoming::GuildEditInfo
                ))
                && Clock.open_for() < self.hushed
            {
                packet.cancel();
            }
            return;
        };
        let is_for_us = match packet.name {
            _ if let Some(kind) = kind => {
                if let Some(settings) = WiredSettings::read(kind, packet.fields()) {
                    work.job.heard(|heard| heard.wired.insert(settings.id, (kind, settings)));
                }
                true
            }
            Incoming::WiredUiConfiguration => {
                if let Some((id, settings)) = dialogs::read(packet.fields()) {
                    work.job.heard(|heard| heard.dialogs.insert(id, settings));
                }
                true
            }
            Incoming::WiredUiSaveConfigurationResult => {
                let (_furni, error) = packet.read::<(i32, i32)>().unwrap_or_default();
                let key = format!("wired.ui.error.{error}");
                work.hear_saved(match error {
                    0 => Saved::Well,
                    dialogs::TAKEN => Saved::Taken,
                    _ => Saved::Refused(Hotel.text(&key).unwrap_or(key)),
                })
            }
            Incoming::WiredSaveSuccess => work.hear_saved(Saved::Well),
            Incoming::WiredValidationError => {
                let err = ValidationError::read(packet);
                work.hear_saved(Saved::Validation(err))
            }
            Incoming::WiredAllVariablesDiffs => {
                if let Some((variables, is_last)) = read_variables(packet.fields()) {
                    work.job.heard(|heard| {
                        heard.variables.extend(variables);
                        heard.has_all_variables = is_last;
                    });
                }
                false
            }
            Incoming::WiredAllVariableHolders => {
                if let Some(holders) = variables::read_holders(packet.fields()) {
                    work.job.heard(|heard| heard.variable_holders.insert(holders.variable_id.clone(), holders));
                }
                true
            }
            Incoming::WiredLinkConfiguration => {
                if let Some(cfg) = special::read_link_config(packet.fields()) {
                    work.job.heard(|heard| heard.link_configs.insert(cfg.furni_id, cfg));
                }
                true
            }
            Incoming::WiredLinkOperationResult => {
                if let Some(op) = special::read_link_op_result(packet.fields()) {
                    work.job.heard(|heard| heard.link_op = Some(op));
                }
                true
            }
            Incoming::ChestPreferencesUpdateSuccess => {
                let id = packet.read::<i32>().unwrap_or_default();
                work.job.heard(|heard| heard.chest_saved = Some(id));
                false
            }
            Incoming::RoomSettingsData => {
                if let Some(parsed) = RoomSettingsInfo::parse_settings_data(packet.fields()) {
                    work.job.heard(|heard| heard.room_settings = Some(parsed));
                }
                true
            }
            Incoming::RoomSettingsSaved => {
                work.job.heard(|heard| heard.room_settings_saved = Some(Ok(())));
                false
            }
            Incoming::RoomSettingsSaveError => {
                let (_room_id, code, info) = packet.read::<(i32, i32, String)>().unwrap_or((0, -1, String::new()));
                work.job.heard(|heard| heard.room_settings_saved = Some(Err(format!("error {code} {info}"))));
                false
            }
            Incoming::GuildEditInfo => {
                if let Some(parsed) = GroupInfo::parse_guild_edit_info(packet.fields()) {
                    work.job.heard(|heard| heard.guild_edit = Some(parsed));
                }
                true
            }
            Incoming::GroupDetails => {
                if let Some(parsed) = GroupInfo::parse_group_details(packet.fields()) {
                    work.job.heard(|heard| heard.group_details = Some(parsed));
                }
                false
            }
            Incoming::GuildEditFailed => {
                let code = packet.read::<i32>().unwrap_or(-1);
                work.job.heard(|heard| heard.guild_edit_failed = Some(code));
                false
            }
            Incoming::NotificationDialog => work.is_building() && work.hear_dialog(packet),
            // The hotel failed at something that it was asked for. The log says it, so the client does not open a window for each one.
            Incoming::ErrorReport => work.is_building() && work.hear_failure(),
            _ => false,
        };
        if is_for_us {
            packet.cancel();
        }
    }

    /// Only the client knows where on a wall the pointer is, and which offer of the Builders Club a furni is: both are in what it says
    /// when the player hangs something.
    #[packets(Outgoing::PlaceObject, Outgoing::BuildersClubPlaceWallItem, Outgoing::BuildersClubPlaceRoomItem)]
    fn packet_out(&mut self, packet: &mut PacketOut) {
        if packet.name == Outgoing::BuildersClubPlaceRoomItem {
            return boards::complete(packet);
        }
        // While the client does not show it, the player hangs something else.
        let Some(Carrying { carry, .. }) = self.carrying.as_ref().filter(|carrying| carrying.is_held) else { return };
        // On a wall it goes where the player clicked, or higher when the small window says so.
        let up = if carry.group.is_empty() { 0 } else { self.controls.up() };
        let place = |clicked: Hook| carry.goes.unwrap_or(clicked.higher(up));
        if (packet.name == Outgoing::PlaceObject) != matches!(carry.what.from, Supply::Owned(_)) {
            return;
        }
        let (hook, offer) = if packet.name == Outgoing::PlaceObject {
            let Some(text) = packet.read::<String>() else { return };
            let Some((item, location)) = text.split_once(' ') else { return };
            if matches!(carry.what.from, Supply::Owned(ours) if item.parse() != Ok(ours)) {
                return;
            }
            let Some(hook) = Hook::read(location).map(place) else { return };
            if hook.written() != location {
                packet.write(format!("{item} {}", hook.written()));
            }
            (hook, None)
        } else {
            let Some((page, offer, extra, location, is_sure)) = packet.read::<(i32, i32, String, String, bool)>() else { return };
            let Some(hook) = Hook::read(&location).map(place) else { return };
            if hook.written() != location {
                packet.write((page, offer, extra, hook.written(), is_sure));
            }
            (hook, Some(offer))
        };
        let class = carry.what.class.to_string();
        if let Some(offer) = offer {
            self.offers.insert(class.clone(), offer);
        }
        if let Some(work) = &self.work {
            work.job.heard(|heard| {
                heard.offers.extend(offer.map(|offer| (class, offer)));
                heard.clicked = Some(Clicked::Hung(hook));
            });
        }
        // The client is still hanging it.
        if let Some(carrying) = &mut self.carrying {
            carrying.is_held = false;
        }
        self.leave_carried();
    }

    fn answered(&mut self, answer: &Answered) {
        if let Some((_, name)) = self.deletes.take_if(|(question, _)| *question == answer.question) {
            if answer.is_yes {
                self.delete(&name);
            }
            return;
        }
        let Club::Asked(question, waiting) = &mut self.club else { return };
        if *question != answer.question {
            return;
        }
        let waiting = std::mem::take(waiting);
        if answer.is_yes {
            self.club = Club::Allowed;
            self.messages -= waiting.len() as f64;
            waiting.into_iter().for_each(place_anyway);
        } else {
            self.stop();
        }
    }
}

fn place_anyway(waiting: Waiting) {
    match waiting {
        Waiting::Floor((page, offer, colour, x, y, direction)) => {
            Outgoing::BuildersClubPlaceRoomItem.send((page, offer, colour, x, y, direction, true));
        }
        Waiting::Wall(lending) => walls::hang_anyway(lending),
    }
}

impl Work {
    fn is_building(&self) -> bool {
        self.task == Task::Building
    }

    fn is_in_room(&self) -> bool {
        self.task != Task::Reading
    }

    fn hear_saved(&self, saved: Saved) -> bool {
        self.job.heard(|heard| heard.saved = Some(saved));
        true
    }

    fn hear_failure(&self) -> bool {
        self.job.heard(|heard| heard.failures += 1);
        true
    }

    fn hear_dialog(&self, packet: &PacketIn) -> bool {
        let Some((kind, parameters)) = packet.read::<(String, Vec<(String, String)>)>() else { return false };
        if !kind.contains(PLACEMENT) {
            return false;
        }
        let told = parameters.iter().map(|(key, value)| format!("{key}={value}")).collect::<Vec<_>>();
        self.job.heard(|heard| heard.refuse(format!("{kind} {}", told.join(" "))));
        true
    }
}

impl Presets {
    /// The hotel asks about each furni of the Builders Club, and the player only once.
    fn hear_club(&mut self, packet: &mut PacketIn) {
        if !self.work.as_ref().is_some_and(|work| work.is_building()) {
            return;
        }
        let waiting = match packet.read::<i32>() {
            Some(FLOOR) => packet.read::<(i32, OnFloor)>().map(|(_, waiting)| Waiting::Floor(waiting)),
            Some(WALL) => packet.read::<(i32, Lending)>().map(|(_, waiting)| Waiting::Wall(waiting)),
            _ => None,
        };
        let Some(waiting) = waiting else { return };
        packet.cancel();
        match &mut self.club {
            Club::Allowed => {
                self.messages -= 1.0;
                place_anyway(waiting);
            }
            Club::Asked(_, all) => all.push(waiting),
            Club::Unasked => {
                let question = Hotel.text(CLUB_QUESTION).unwrap_or_else(|| CLUB_WORDS.into());
                Windows.confirm(&question);
                self.club = Club::Asked(question, vec![waiting]);
            }
        }
    }

    fn count_again(&mut self) {
        if let Some(chosen) = &mut self.chosen {
            chosen.is_counted = false;
            self.is_changed = true;
        }
    }

    /// Tells it in the window.
    fn say(&mut self, line: impl Into<String>) {
        self.said = vec![line.into()];
    }

    /// Tells it also in a corner, because the window can be closed.
    fn tell(&mut self, lines: Vec<String>) {
        let told: Vec<String> = lines.iter().map(|line| Hotel.translate(line)).collect();
        Notifications.show(told.join(" "));
        self.said = lines;
    }

    fn sort(&mut self) {
        self.rows = self.library.rows(&self.open, &self.words);
    }

    fn choose(&mut self, name: &str) {
        self.leave_views();
        self.names_folder = false;
        self.lists.show_needs_from_the_top();
        self.chosen = None;
        self.post_config.clear();
        self.config_row = None;
        self.turn = Turn::None;
        self.preview.clear();
        let (name, shelved) = (name.to_owned(), self.library.shelved(name));
        self.opening = Some(name.clone());
        let said = std::mem::take(&mut self.said);
        self.begin(Task::Reading, |hand| async move {
            hand.say(format!("Reading \"{name}\""));
            let packed = match shelved {
                Some(shelved) => shelved.take(&hand).await,
                None => None,
            };
            let model = match &packed {
                Some(packed) => Model::unpack(&hand, packed).await,
                None => None,
            };
            let Some(model) = model else { return Outcome::Opened(name, None) };
            let mut kinds = Kinds::default();
            kinds.learn_all(&hand, model.classes.iter().map(|(class, _)| &**class)).await;
            kinds.learn_walls(&hand, model.walls.iter().map(|hung| hung.class_name.as_str())).await;
            let painting = painting(&hand, &model, &kinds).await;
            Outcome::Opened(name, Some(Box::new(Opened { model, kinds, painting })))
        });
        self.said = said;
        self.go_on();
    }

    fn import_from_clipboard(&mut self) {
        if self.work.is_some() || self.picking.is_some() || self.room_preview.is_some() {
            return self.say(BUSY);
        }
        let Some(text) = Clipboard.read().filter(|t| !t.trim().is_empty()) else {
            return self.say("Your clipboard is empty. Copy a G-Presets JSON first.");
        };
        let suggested = tidy(&self.new_name).unwrap_or_else(|| self.library.free_name("Imported"));
        let title = self.library.free_name(&suggested);
        let length = text.len() as u64;
        self.begin(Task::Reading, |hand| async move {
            hand.say("Reading JSON from clipboard");
            let result = match format::read(hand.clone(), text).await {
                Ok(preset) => {
                    let packed = pack(&hand, &preset).await;
                    hand.rest_after(preset.furni.len() / KEPT_AT_ONCE).await;
                    Ok((preset, Kept { packed, length }))
                }
                Err(why) => Err(why),
            };
            Outcome::ImportedClipboard(title, result)
        });
    }

    fn copy_chosen_to_clipboard(&mut self) {
        if self.work.is_some() || self.picking.is_some() || self.room_preview.is_some() {
            return self.say(BUSY);
        }
        let Some(chosen) = &self.chosen else {
            return self.say("Choose a preset first.");
        };
        let (name, shelved) = (chosen.name.clone(), self.library.shelved(&chosen.name));
        self.begin(Task::Reading, |hand| async move {
            hand.say(format!("Exporting \"{name}\" to JSON"));
            let packed = match shelved {
                Some(shelved) => shelved.take(&hand).await,
                None => None,
            };
            let preset = match &packed {
                Some(packed) => unpack(&hand, packed).await,
                None => None,
            };
            let json = match preset {
                Some(preset) => Some(format::write(hand, &preset).await),
                None => None,
            };
            Outcome::ExportedClipboard(name, json)
        });
    }

    fn pick_bind_furni(&mut self) {
        if let Some(trouble) = self.trouble() {
            return self.say(trouble);
        }
        let Some(preset_id) = self
            .chosen
            .as_ref()
            .and_then(|chosen| self.config_row.and_then(|row| chosen.model.furni.get(row)).map(|piece| piece.id))
        else {
            return;
        };
        self.begin_picking(Goal::BindFurni(preset_id));
    }

    fn bind_clicked_furni(&mut self, click: &Click) {
        let Some(furni) = click.target.furni().filter(|f| !f.id.on_wall) else {
            self.say("Click a floor furni in the room.");
            return;
        };
        if build::STACKING_TILES.contains(&furni.class.code.as_str()) {
            self.say("A stacking tile cannot be bound in Post-Config.");
            return;
        }
        let Some(picking) = self.leave_picking() else { return };
        if let Goal::BindFurni(preset_id) = picking.goal {
            let live_id = furni.id.number;
            let already_bound = self
                .post_config
                .overrides
                .iter()
                .any(|(&other, rule)| other != preset_id && *rule == FurniOverride::ReuseExisting(live_id));
            if already_bound {
                self.say(format!("Room furni #{live_id} is already bound to another item."));
                self.side = Side::Config;
                Self::PANEL.open();
                return;
            }
            self.post_config.set(preset_id, FurniOverride::ReuseExisting(live_id));
            self.count_again();
            self.say(format!("Item #{preset_id} will reuse room furni #{live_id}."));
            self.side = Side::Config;
            Self::PANEL.open();
        }
    }

    fn toggle_selected_skip(&mut self) {
        let Some(preset_id) = self
            .chosen
            .as_ref()
            .and_then(|chosen| self.config_row.and_then(|row| chosen.model.furni.get(row)).map(|piece| piece.id))
        else {
            return;
        };
        self.post_config.toggle_skip(preset_id);
        self.count_again();
    }

    fn move_to(&mut self, folder: &str) {
        let Some(from) = self.chosen.as_ref().map(|chosen| chosen.name.clone()) else { return };
        let written = within(folder, split(&from).1);
        let Some(to) = tidy(&written) else {
            return self.say("This name does not work: leave nothing empty between two /, and make it shorter.");
        };
        if to == from {
            return;
        }
        if !self.library.rename(&from, &to) {
            return self.say(format!("There is already a preset called \"{to}\"."));
        }
        let to = self.library.entry(&to).map_or(to, |entry| entry.name.clone());
        if let Some(chosen) = &mut self.chosen {
            chosen.name.clone_from(&to);
        }
        self.unfold(&to);
        let (folder, title) = split(&to);
        self.say(if folder.is_empty() {
            format!("\"{title}\" is moved out of its folder.")
        } else {
            format!("\"{title}\" is moved to the folder \"{folder}\".")
        });
    }

    fn ask_to_delete(&mut self) {
        if let Some(chosen) = &self.chosen {
            let question = Hotel.translate(format!("Do you want to delete \"{}\"? It does not come back.", chosen.name));
            Windows.confirm(&question);
            self.deletes = Some((question, chosen.name.clone()));
        }
    }

    fn delete(&mut self, name: &str) {
        if self.chosen.as_ref().is_some_and(|chosen| chosen.name == name) {
            self.leave_views();
            self.chosen = None;
            self.post_config.clear();
            self.config_row = None;
            self.preview.clear();
        }
        self.library.delete(name);
        self.library.delete_folder(split(name).0);
        self.sort();
        self.say(format!("\"{name}\" is deleted."));
    }

    /// Opens its folders.
    fn unfold(&mut self, name: &str) {
        self.open.extend(library::parents(split(name).0).map(str::to_owned));
        self.sort();
    }

    /// Asks for the inventory too, the first time.
    fn count_needs(&mut self) {
        let Some(chosen) = self.chosen.as_mut().filter(|chosen| !chosen.is_counted) else { return };
        chosen.is_counted = true;
        let source = self.settings.source;
        let kinds = if source.needs_inventory() { Inventory.kinds() } else { Vec::new() };
        let owned: Owned = kinds.into_iter().map(|kind| ((kind.class.code, kind.class.on_wall), kind.count)).collect();
        let mut room_counts: HashMap<String, usize> = HashMap::new();
        if self.settings.use_room_furni && Room.info().is_some() {
            // Those that the player chose for one furni of the preset are not for another.
            let reserved = self.post_config.reserved_live_ids();
            for furni in Furniture.all() {
                let is_free = !furni.id.on_wall && !reserved.contains(&furni.id.number);
                if is_free && !build::STACKING_TILES.contains(&furni.class.code.as_str()) {
                    *room_counts.entry(furni.class.code).or_default() += 1;
                }
            }
        }
        chosen.needs = needs(&chosen.model, &chosen.kinds, &owned, &room_counts, &self.post_config, source, self.settings.part);
    }

    fn missing(&self) -> usize {
        self.chosen.iter().flat_map(|chosen| &chosen.needs).map(|need| need.missing).sum()
    }

    fn trouble(&self) -> Option<&'static str> {
        if self.work.is_some() || self.picking.is_some() || self.room_preview.is_some() {
            Some(BUSY)
        } else if Room.info().is_none() {
            Some(NO_ROOM)
        } else {
            None
        }
    }

    fn build_trouble(&mut self) -> Option<&'static str> {
        if let Some(trouble) = self.trouble() {
            return Some(trouble);
        }
        if self.chosen.is_none() {
            return Some("Choose a preset first.");
        }
        if !Room.can_build() {
            return Some("You need the rights of the room to build in it.");
        }
        if self.chosen.as_ref().is_some_and(|chosen| chosen.model.walls.is_empty()) && !self.settings.part.has_floor() {
            return Some("This preset has nothing on the walls.");
        }
        if self.chosen.as_ref().is_some_and(|chosen| chosen.model.furni.is_empty()) && !self.settings.part.has_walls() {
            return Some("This preset has nothing on the floor.");
        }
        // What the player has may be another one since the list was seen.
        self.count_again();
        self.count_needs();
        if self.settings.source.needs_inventory() && !Inventory.is_loaded(Belongings::Furni) {
            return Some("Your inventory is still loading. Try again in a moment.");
        }
        let is_whole = self.missing() == 0 || self.settings.skips_missing;
        (!is_whole).then_some("Some furni are missing. They are the ones in red.")
    }

    fn drop_tile(&self) -> Option<(i32, i32)> {
        self.drops.get(&Room.info()?.id).copied()
    }

    fn pick_drop(&mut self) {
        match self.trouble() {
            Some(trouble) => self.say(trouble),
            None => self.begin_picking(Goal::Drop),
        }
    }

    fn set_drop(&mut self, tile: Option<(i32, i32)>) {
        let Some(room) = Room.info() else { return };
        match tile {
            Some((x, y)) => {
                self.drops.insert(room.id, (x, y));
                self.say(format!("In this room the furni of a preset drop at {x}, {y}."));
            }
            None => {
                self.drops.remove(&room.id);
                self.say("In this room the furni of a preset drop on the first free floor.");
            }
        }
    }

    fn begin_picking(&mut self, goal: Goal) {
        let floor = self.eyes.floor();
        self.pick_with(Picking::new(goal, floor), LOOK_AGAIN);
    }

    /// The player chooses where the preset is built, and sees it there.
    fn begin_placing(&mut self) {
        let (floor, outline) = (self.eyes.floor(), self.outline());
        let crowd = Crowd::new(&floor, outline.classes(), self.taken());
        let wall_top = self.walls.top(floor.highest_floor());
        self.pick_with(Picking::placing(Placement::new(outline, crowd, wall_top), floor), TICK);
    }

    fn pick_with(&mut self, picking: Picking, tick: Duration) {
        self.said.clear();
        self.is_changed = false;
        self.picking = Some(picking);
        self.pointer.every(tick, |plugin: &mut Self| {
            let now = Clock.open_for();
            if now > plugin.picker_drawn + CLOSED {
                return plugin.stop_picking();
            }
            plugin.show_changed();
            if let Some(picking) = &mut plugin.picking {
                picking.follow(Pointer.tile(), now);
            }
        });
        self.picker_drawn = Clock.open_for() + CLOSED;
        Self::PANEL.close();
        Self::PICKER.open();
    }

    /// The furni of the room that the building would take.
    fn taken(&self) -> Taken {
        let needs = self.chosen.iter().flat_map(|chosen| &chosen.needs).filter(|_| self.settings.use_room_furni);
        Taken {
            ids: self.post_config.reserved_live_ids().into_iter().collect(),
            classes: needs.map(|need| (need.class.clone(), need.wanted)).collect(),
        }
    }

    /// Whether the player is choosing where a preset begins.
    fn is_placing(&self) -> bool {
        self.picking.as_ref().is_some_and(|picking| picking.goal == Goal::Root)
    }

    fn may_turn(&self) -> bool {
        self.is_placing() || self.may_choose_floor()
    }

    /// The preset is shown turned the next time that the pointer is looked at, so that a quick wheel turns it only once.
    fn turn_picked(&mut self, to_the_right: bool) {
        if let Some(carrying) = &mut self.carrying {
            // What hangs only looks to two sides.
            carrying.aim.is_turned = !carrying.aim.is_turned;
            return;
        }
        self.turn = if to_the_right { self.turn.next() } else { self.turn.previous() };
        self.is_changed = true;
    }

    fn show_changed(&mut self) {
        if self.is_placing() && std::mem::take(&mut self.is_changed) {
            self.count_needs();
            let outline = self.outline();
            if let Some(Picking { placement: Some(placement), floor, .. }) = &mut self.picking {
                placement.change(outline, floor);
            }
        }
    }

    fn leave_picking(&mut self) -> Option<Picking> {
        self.pointer.stop();
        self.picking.take().map(|mut picking| {
            picking.clear();
            Self::PICKER.close();
            picking
        })
    }

    /// The preset goes with the pointer again, or nothing is chosen any more.
    fn leave_place(&mut self) {
        match self.picking.as_mut().and_then(|picking| picking.placement.as_mut()).filter(|placement| placement.is_left) {
            Some(placement) => placement.take(),
            None => self.stop_picking(),
        }
    }

    /// Another preset is chosen, so this one is no longer seen in the room.
    fn leave_views(&mut self) {
        self.leave_room_preview();
        if self.is_placing() {
            self.leave_picking();
        }
    }

    fn stop_picking(&mut self) {
        if self.leave_picking().is_some() {
            self.say("Nothing was chosen.");
            Self::PANEL.open();
        }
    }

    fn begin_room_preview(&mut self) {
        if let Some(trouble) = self.trouble() {
            return self.say(trouble);
        }
        let Some(chosen) = &self.chosen else {
            return self.say("Choose a preset first.");
        };
        if chosen.model.furni.is_empty() && chosen.model.walls.is_empty() {
            return self.say("This preset has nothing on the floor.");
        }
        self.said.clear();
        self.room_preview = Some(RoomPreview::start(&chosen.model, &chosen.kinds, self.turn));
        self.pointer.every(LOOK_AGAIN, |plugin: &mut Self| {
            if Clock.open_for() > plugin.picker_drawn + CLOSED {
                return plugin.stop_room_preview();
            }
            if let Some(preview) = &mut plugin.room_preview {
                preview.step();
            }
        });
        self.picker_drawn = Clock.open_for() + CLOSED;
        Self::PANEL.close();
        Self::PICKER.open();
    }

    fn turn_room_preview(&mut self) {
        self.turn = self.turn.next();
        let (Some(chosen), Some(preview)) = (&self.chosen, &mut self.room_preview) else { return };
        preview.rebuild(&chosen.model, &chosen.kinds, self.turn);
    }

    fn leave_room_preview(&mut self) -> bool {
        let Some(preview) = self.room_preview.take() else { return false };
        self.pointer.stop();
        preview.clear();
        Self::PICKER.close();
        true
    }

    fn stop_room_preview(&mut self) {
        if self.leave_room_preview() {
            Self::PANEL.open();
        }
    }

    fn pick(&mut self, tile: Tile) {
        self.show_changed();
        let Some(area) = self.picking.as_mut().and_then(|picking| picking.click(tile)) else { return };
        let Some(picking) = self.leave_picking() else { return };
        match picking.goal {
            Goal::Corners(name) => self.begin_capture(name, area, false, None),
            Goal::Root | Goal::Furni(_) | Goal::BindFurni(_) => {}
            Goal::Drop => {
                self.set_drop(Some((area.x, area.y)));
                Self::PANEL.open();
            }
        }
    }

    /// The preset is built where the player left it. What is seen of it stays until the real furni come.
    fn build_here(&mut self) {
        let Some(mut picking) = self.picking.take() else { return };
        self.pointer.stop();
        let place = picking.placement.as_ref().and_then(Placement::place);
        if let Some(trouble) = self.build_trouble() {
            picking.clear();
            self.say(trouble);
            Self::PICKER.close();
            return Self::PANEL.open();
        }
        let (Some(placement), Some((corner, base))) = (picking.placement, place) else { return };
        self.site = Some(Site::of(placement, corner, base));
        self.begin_building(corner);
    }

    /// One of the furni to save, or all those of a tile.
    fn choose_furni(&mut self, click: &Click) {
        let furni = click.target.furni();
        let tile = furni.and_then(|furni| furni.tile).or(click.tile);
        let some: Vec<FurniId> = match (furni, tile) {
            (_, Some(tile)) if click.held.shift => {
                Furniture.near(tile, 0).into_iter().filter(|furni| furni.tile == Some(tile)).map(|furni| furni.id).collect()
            }
            (Some(furni), _) => vec![furni.id],
            _ => return,
        };
        if let Some(picking) = &mut self.picking {
            picking.choose(&some);
        }
    }

    /// Saves the furni that were clicked.
    fn save_chosen(&mut self) {
        let Some(picking) = &self.picking else { return };
        let (Goal::Furni(name), only) = (picking.goal.clone(), picking.chosen().clone()) else { return };
        let of_floor = only.iter().filter(|id| !id.on_wall).filter_map(|id| Furniture.with_id(*id)?.tile).map(|tile| (tile.x, tile.y));
        let of_floor: Vec<_> = of_floor.collect();
        let of_walls = || only.iter().filter(|id| id.on_wall).filter_map(|id| Some(self.walls.of(id.number)?.hook.tile())).collect();
        let tiles = if of_floor.is_empty() { of_walls() } else { of_floor };
        self.leave_picking();
        match Area::around(&tiles) {
            Some(area) => self.begin_capture(name, area, false, Some(only)),
            None => {
                self.say("There are no furni there.");
                Self::PANEL.open();
            }
        }
    }

    /// What of the chosen preset is seen before it is built.
    fn outline(&self) -> Outline {
        let Some(Chosen { model, kinds, needs, .. }) = &self.chosen else { return Outline::default() };
        let turned = (self.turn != Turn::None).then(|| turning::model(model, kinds, self.turn));
        let outline = Outline::of(turned.as_ref().unwrap_or(model), kinds, needs, &self.post_config);
        let part = self.settings.part;
        let walls = if part.has_walls() && !part.asks_for_walls() { model.walls.as_slice() } else { &[] };
        outline.with_walls(walls, self.turn.quarters(), model.size())
    }

    /// The player hangs it, with the small window open to say what it is.
    fn carry(&mut self, carry: Carry) {
        self.leave_carried();
        self.picker_drawn = Clock.open_for() + CLOSED;
        let is_turned = self.turn.quarters() % 2 == 1;
        let (since, wall_top) = (Clock.open_for(), self.walls.top(self.eyes.floor().highest_floor()));
        let aim = Aim { is_turned, ..Aim::default() };
        let is_alone = carry.group.is_empty();
        self.carrying = Some(Carrying {
            carry,
            is_held: false,
            held_as: None,
            since,
            pose: Vec::new(),
            sight: Sight::default(),
            pictured: LOOK,
            hangings: Hangings::default(),
            aim,
            is_aimed: false,
            pad: Pad::default(),
            wall_top,
        });
        if is_alone {
            self.hold(true);
        } else {
            if self.controls.uses_arrows {
                self.use_arrows();
            }
            self.pointer.every(LOOK_AGAIN, Self::follow_the_floor);
        }
        Self::PANEL.close();
        Self::PICKER.open();
    }

    fn may_choose_floor(&self) -> bool {
        self.carrying.as_ref().is_some_and(|carrying| !carrying.carry.group.is_empty())
    }

    /// Whether the client takes it with the pointer.
    fn hold(&mut self, is_held: bool) {
        let Some(carrying) = self.carrying.as_mut().filter(|carrying| carrying.is_held != is_held) else { return };
        if is_held && Inventory.carried().is_some() {
            return;
        }
        (carrying.is_held, carrying.since, carrying.held_as) = (is_held, Clock.open_for(), None);
        carry_out(if is_held { Order::Carry(carrying.carry.clone()) } else { Order::LeaveCarried });
    }

    /// Shows where they would go.
    fn follow_the_floor(&mut self) {
        let floor = self.eyes.floor();
        let tile = Pointer.tile().filter(|_| !self.controls.uses_arrows);
        let hangs = |target: Target| target == Target::Wall || target.furni().is_some_and(|furni| furni.id.on_wall);
        let is_on_wall = !self.controls.uses_arrows && tile.is_none() && hangs(Pointer.target());
        // When it is no longer carried, the player has just hung it and the client is about to say where.
        if is_on_wall || Inventory.carried().is_some() {
            self.hold(is_on_wall);
        }
        let Some(carrying) = &mut self.carrying else { return };
        carrying.aim.up = self.controls.up();
        match tile {
            Some(tile) => (carrying.aim.tile, carrying.is_aimed) = ((tile.x, tile.y), true),
            None if is_on_wall => carrying.is_aimed = false,
            None => {}
        }
        if let Some(push) = carrying.pad.go_on(carrying.aim.push, Clock.open_for(), self.controls.steps()) {
            carrying.aim.push = push;
        }
        let ground = Ground { look: &floor, wall_top: carrying.wall_top };
        let group = &carrying.carry.group;
        // The small picture shows them also before the pointer is over the floor.
        let aim = if carrying.is_aimed { carrying.aim } else { Aim { tile: floor.middle(), ..carrying.aim } };
        let hooks = around(group, aim, ground);
        let all: Vec<_> = hooks.into_iter().flatten().zip(group).map(|(hook, hung)| (hung.clone(), hook)).collect();
        carrying.hangings.show(if carrying.is_aimed { all.clone() } else { Vec::new() }, carrying.wall_top);
        carrying.pose = all;
    }

    /// The player clicked in the room. With the arrows it says where they begin, and they are built with the button.
    fn aim(&mut self, click: &mut Click) {
        let uses_arrows = self.controls.uses_arrows;
        let Some(carrying) = &mut self.carrying else { return };
        if let Some(tile) = click.tile {
            (carrying.aim.tile, carrying.is_aimed) = ((tile.x, tile.y), true);
            if uses_arrows {
                carrying.aim.push = (0, 0);
            }
        }
        let is_there = click.tile.is_some() || (carrying.is_aimed && click.target == Target::Nothing);
        // On a wall the client hangs the one that is carried.
        if !uses_arrows && !is_there && carrying.is_held {
            return;
        }
        click.cancel();
        if !uses_arrows && is_there {
            self.hang_around();
        }
    }

    /// They stay where they are seen until the arrows move them.
    fn use_arrows(&mut self) {
        self.controls.uses_arrows = true;
        let floor = self.eyes.floor();
        let Some(carrying) = &mut self.carrying else { return };
        if !carrying.is_aimed {
            // They are not seen anywhere yet.
            let near = Furniture.near(Tile::from(floor.middle()), CLEAREST + 3);
            let furni = near.into_iter().filter_map(|furni| furni.tile).map(|tile| (tile.x, tile.y)).collect();
            carrying.aim.tile = floor.clearest(&furni, CLEAREST);
        }
        carrying.is_aimed = true;
    }

    fn use_mouse(&mut self) {
        self.controls.uses_arrows = false;
        if let Some(carrying) = &mut self.carrying {
            carrying.aim.push = (0, 0);
        }
    }

    fn push_carried(&mut self, touch: &CanvasTouch) {
        self.use_arrows();
        let steps = self.controls.steps();
        let Some(carrying) = &mut self.carrying else { return };
        if let Some(push) = carrying.pad.touch(touch, carrying.aim.push, Clock.open_for(), steps) {
            carrying.aim.push = push;
        }
    }

    /// The player clicked, and not on a wall, so what is carried goes back.
    fn hang_around(&mut self) {
        let up = self.controls.up();
        if let Some(carrying) = &mut self.carrying {
            carrying.aim.up = up;
        }
        if let (Some(work), Some(carrying)) = (&self.work, &self.carrying) {
            work.job.heard(|heard| heard.clicked = Some(Clicked::Around(carrying.aim)));
        }
        self.leave_carried();
    }

    fn leave_carried(&mut self) {
        self.hold(false);
        let mut carrying = self.carrying.take();
        if let Some(carrying) = &mut carrying {
            self.pointer.stop();
            carrying.hangings.clear();
        }
        if carrying.is_some() {
            // It shows how far the building is now, also when the player closed it.
            Self::PICKER.open();
        }
    }

    /// The player pressed Escape, closed the small window or took something else, or the client could not take it.
    fn look_at_carried(&mut self) {
        let (now, is_closed) = (Clock.open_for(), Clock.open_for() > self.picker_drawn + CLOSED);
        let Some(carrying) = &mut self.carrying else { return };
        let carried = Inventory.carried().map(|carried| carried.class().map(|class| class.code.clone()).unwrap_or_default());
        if is_closed || (carrying.is_held && carried.is_none() && now > carrying.since + TAKING) {
            self.leave_carried();
            if let Some(work) = &self.work {
                work.job.heard(|heard| heard.clicked = Some(Clicked::GivenUp));
            }
        } else if !carrying.is_held {
            let is_alone = carrying.carry.group.is_empty();
            self.hold(is_alone);
        } else if let Some(class) = carried {
            carrying.since = now;
            carrying.is_held = *carrying.held_as.get_or_insert_with(|| class.clone()) == class;
        }
    }

    fn begin<W: Future<Output = Outcome> + 'static>(&mut self, task: Task, work: impl FnOnce(script::Hand) -> W) {
        self.said.clear();
        self.club = Club::Unasked;
        self.ticked = Clock.open_for();
        let tick = if task == Task::Capturing { TICK } else { SLOW_TICK };
        self.work = Some(Work { task, job: Job::new(work), clock_ms: 0.0, waiting: VecDeque::new() });
        self.timer.automate(tick, Self::go_on);
    }

    fn begin_building(&mut self, root: (i32, i32)) {
        self.begin_building_with(root, self.settings.apply_floorplan, self.settings.apply_room_settings, false);
    }

    fn begin_building_with(&mut self, root: (i32, i32), apply_floorplan: bool, apply_room_settings: bool, params_only: bool) {
        let Some(chosen) = &self.chosen else { return };
        let (name, shelved) = (chosen.name.clone(), self.library.shelved(&chosen.name));
        let mut kinds = chosen.kinds.clone();
        self.unwanted.clear();
        self.journal = Journal::default();
        self.lists.show_new_log();
        let room_info = Room.info();
        let room = room_info.as_ref().map_or(0, |room| room.id);
        let is_owner = room_info.as_ref().is_some_and(|room| room.is_mine());
        let (furni, wired) = self.library.entry(&name).map_or((0, 0), |entry| (entry.furni, entry.wired));
        let mut first = vec![(Weight::Title, format!("Building in the room {room}: {furni} furni, {wired} wired. {name}"))];
        if !params_only {
            for need in chosen.needs.iter().filter(|need| need.missing > 0) {
                let Need { class, name, wanted, missing } = need;
                first.push((Weight::Trouble, format!("{missing} of {wanted} are missing: {name} ({class})")));
            }
            if !self.walls.are_known && self.settings.part.has_walls() && !chosen.model.walls.is_empty() {
                let why = "What hangs on the walls may go too high or too low: the plugin was not here when you came in. Go out of the room and come back first.";
                first.push((Weight::Trouble, why.into()));
            }
        }
        for (weight, text) in first {
            self.journal.add(&Note { weight, text });
        }
        let settings = &self.settings;
        let (source, root, drop) = (settings.source, root, self.drop_tile());
        let (skips_missing, sets_wired, use_room_furni) = (settings.skips_missing, settings.sets_wired, settings.use_room_furni);
        let (tile, pace, checks) = (settings.tile, settings.pace(), settings.checks);
        let (part, turn, walls) = (settings.part, self.turn, self.walls.clone());
        let live = self.live.clone();
        let target_group_id = live.group_id;
        let post_config = self.post_config.clone();
        let offers = self.offers.clone().into_iter().collect();
        self.side = Side::Log;
        self.gauge = Gauge::default();
        if self.site.is_none() && !params_only && part.has_floor() {
            let base = self.eyes.floor().lowest(root, (1, 1)).unwrap_or_default();
            self.site = Some(Site::new(self.outline(), root, base));
        }
        self.begin(Task::Building, |hand| async move {
            hand.say(format!("Reading \"{name}\""));
            let packed = match shelved {
                Some(shelved) => shelved.take(&hand).await,
                None => None,
            };
            let preset = match &packed {
                Some(packed) => unpack(&hand, packed).await,
                None => None,
            };
            let Some(preset) = preset else { return Outcome::Built(Err(format!("\"{name}\" cannot be read."))) };
            hand.rest().await;
            // What only goes on the walls does not need the furni of the room.
            if !params_only && part.has_floor() && !preset.furni.is_empty() {
                kinds.add(hand.look().await.kinds);
                hand.rest().await;
                kinds.learn_all(&hand, build::STACKING_TILES).await;
                if source.uses_club() {
                    let classes: BTreeSet<_> = preset.furni.iter().filter_map(|furni| recolorable(&furni.class_name)).collect();
                    kinds.learn_all(&hand, classes.iter().map(String::as_str)).await;
                }
                hand.rest().await;
            }
            let shelf = if !params_only && source.needs_inventory() { shelf() } else { Some(HashMap::new()) };
            let (asks_inventory, shelf) = (shelf.is_none(), shelf.unwrap_or_default());
            hand.rest().await;
            let (preset, kinds, may_wire) = (Rc::new(preset), Rc::new(kinds), Wired.can_edit());
            let plan = Plan {
                preset,
                kinds,
                shelf,
                asks_inventory,
                source,
                root,
                drop,
                skips_missing,
                may_wire,
                sets_wired,
                use_room_furni,
                apply_room_settings,
                apply_floorplan,
                room_id: room,
                is_owner,
                target_group_id,
                live,
                post_config,
                tile,
                pace,
                checks,
                part,
                turn,
                walls,
                offers,
            };
            if params_only {
                Outcome::Built(build::room::apply_params_only(hand, plan).await)
            } else {
                Outcome::Built(build(hand, plan).await)
            }
        });
        if params_only {
            Self::PANEL.open();
        } else {
            Self::PANEL.close();
            Self::PICKER.open();
        }
    }

    fn begin_capture(&mut self, name: String, area: Area, full_room: bool, only: Option<BTreeSet<FurniId>>) {
        let has_walls = only.as_ref().map_or(self.settings.saves_walls, |only| only.iter().any(|id| id.on_wall));
        let walls = has_walls.then(|| self.walls.clone());
        let room_info = Room.info();
        let room_id = room_info.as_ref().map_or(0, |r| r.id);
        let is_owner = room_info.as_ref().is_some_and(|r| r.is_mine());
        let order = Capture {
            area,
            full_room,
            room_id,
            is_owner,
            live: self.live.clone(),
            may_read_wired: Wired.can_edit(),
            saves_furni_vars: self.settings.saves_furni_vars,
            labels: self.labels.clone(),
            walls,
            only,
        };
        self.begin(Task::Capturing, |hand| async {
            let packer = hand.clone();
            let captured = match capture(hand.clone(), order).await {
                Ok(captured) => {
                    let length = format::write(hand, &captured.preset).await.len() as u64;
                    let packed = pack(&packer, &captured.preset).await;
                    packer.rest_after(captured.preset.furni.len() / KEPT_AT_ONCE).await;
                    Ok((captured, Kept { packed, length }))
                }
                Err(why) => Err(why),
            };
            Outcome::Captured(name, captured)
        });
        Self::PANEL.open();
    }

    /// The name for a new preset, when it can be saved.
    fn name_to_save(&mut self) -> Option<String> {
        let Some(name) = tidy(&self.new_name) else {
            self.say(if self.new_name.trim().is_empty() {
                "Write the name of the new preset first."
            } else {
                "This name does not work: leave nothing empty between two /, and make it shorter."
            });
            return None;
        };
        let chosen = self.chosen.as_ref().map(|chosen| chosen.name.as_str());
        Some(self.library.destination(&name, chosen))
    }

    fn save_room(&mut self, what: What) {
        if let Some(trouble) = self.trouble() {
            return self.say(trouble);
        }
        let (Some(name), Some(room)) = (self.name_to_save(), Room.info()) else { return };
        match what {
            What::Room => self.begin_capture(name, Area { x: 0, y: 0, width: room.width, length: room.length }, true, None),
            What::Area => self.begin_picking(Goal::Corners(name)),
            What::Furni => self.begin_picking(Goal::Furni(name)),
        }
    }

    /// Reads one of the files that were left for it, to keep it with the others and show it.
    fn read_left(&mut self, file: String, title: &str) {
        self.leave_views();
        self.names_folder = false;
        self.lists.show_needs_from_the_top();
        self.chosen = None;
        self.post_config.clear();
        self.config_row = None;
        self.preview.clear();
        self.opening = Some(title.to_owned());
        let line = format!("Reading \"{title}\"");
        self.begin(Task::Reading, |hand| async move {
            hand.say(line);
            let bytes = files::read(&file).unwrap_or_default();
            let length = bytes.len() as u64;
            hand.rest_after(bytes.len() / TEXT_AT_ONCE).await;
            let text = String::from_utf8(bytes).unwrap_or_else(|why| String::from_utf8_lossy(why.as_bytes()).into_owned());
            hand.rest().await;
            let read = match format::read(hand.clone(), text).await {
                Ok(preset) => {
                    let packed = pack(&hand, &preset).await;
                    hand.rest_after(preset.furni.len() / KEPT_AT_ONCE).await;
                    Ok((preset, Kept { packed, length }))
                }
                Err(why) => Err(why),
            };
            Outcome::Read(file, read)
        });
    }

    /// Sends what the hotel can hear now. It says whether nothing is left.
    fn refill(&mut self) {
        let now = Clock.open_for();
        let passed = now.saturating_sub(std::mem::replace(&mut self.refilled, now));
        self.messages = (self.messages + passed.as_secs_f64() * MESSAGES_A_SECOND).min(MOST_AT_ONCE);
    }

    fn send_waiting(&mut self) -> bool {
        self.refill();
        let Some(work) = &mut self.work else { return true };
        let (mut carried, mut leaves) = (None, false);
        while let Some(order) = work.waiting.front() {
            let is_local = matches!(order, Order::Carry(_) | Order::LeaveCarried | Order::ExpectRoomReload(_));
            if !is_local && self.messages < 1.0 {
                break;
            }
            let Some(order) = work.waiting.pop_front() else { break };
            if !is_local {
                self.messages -= 1.0;
            }
            match order {
                Order::Carry(carry) => carried = Some(carry),
                Order::LeaveCarried => leaves = true,
                Order::ExpectRoomReload(room) => self.expecting_reload_room = room,
                order => carry_out(order),
            }
        }
        let is_empty = work.waiting.is_empty();
        if leaves {
            self.leave_carried();
        }
        if let Some(carry) = carried {
            self.carry(carry);
        }
        is_empty
    }

    fn go_on(&mut self) {
        let now = Clock.open_for();
        let passed = now.saturating_sub(std::mem::replace(&mut self.ticked, now));
        if passed > LONGEST_TICK {
            // The client was not seen, so it drew nothing.
            self.picker_drawn = now + CLOSED;
        }
        let passed = passed.min(LONGEST_TICK);
        if matches!(self.club, Club::Asked(..)) || self.lists.are_moving(now) {
            return;
        }
        self.look_at_carried();
        if let Some(site) = &mut self.site {
            site.step(self.settings.shows_site);
        }
        // The time of the work stands still while the hotel cannot hear more, or it would think that nobody answers.
        if !self.send_waiting() {
            return;
        }
        let Some(work) = &mut self.work else { return self.timer.stop() };
        work.clock_ms += passed.as_secs_f64() * 1_000.0;
        let eyes = &mut self.eyes;
        let done = work.job.step(work.clock_ms, |wish| eyes.look(wish));
        for note in work.job.take_notes().iter().filter(|_| work.is_building()) {
            self.journal.add(note);
        }
        work.waiting.extend(work.job.take_orders());
        if work.is_building() {
            let (progress, arrived, base) = (work.job.progress(), work.job.take_arrived(), work.job.base());
            self.gauge.follow(progress, now);
            if let Some(site) = &mut self.site {
                site.arrived(&arrived);
                base.into_iter().for_each(|base| site.stand_on(base));
                if progress.has_begun(Stage::Placing) {
                    site.leave_walls();
                }
            }
        }
        self.send_waiting();
        if let Poll::Ready(outcome) = done
            && let Some(work) = self.work.take()
        {
            self.finish(work, outcome);
        }
    }

    fn finish(&mut self, mut work: Work, outcome: Outcome) {
        match outcome {
            Outcome::Built(Ok(report)) => {
                self.say_farewell(&mut work);
                self.end_work(&work, report.told(), false);
            }
            Outcome::Built(Err(why)) => {
                self.say_farewell(&mut work);
                self.end_work(&work, vec![why], true);
            }
            Outcome::Captured(name, Ok((captured, kept))) => {
                let is_known = self.library.entry(&name).is_some();
                let lines = if captured.skips_wired && is_known {
                    vec![format!("\"{name}\" stays as it was: you may not see the settings of the wired here.")]
                } else if (captured.skips_walls || captured.untold > 0) && is_known {
                    vec![format!(
                        "\"{name}\" stays as it was: the hotel only tells what hangs on the walls and the texts of the labels when you come in. Go out of the room, come back and save it again."
                    )]
                } else {
                    let mut lines = self.keep(&name, &captured.preset, kept);
                    if captured.skips_wired {
                        lines.push("The wired are saved without their settings: you may not see them here.".into());
                    }
                    let Captured { unread, contracts, untold, skips_walls, notes, strays, .. } = captured;
                    if unread > 0 {
                        lines.push(format!("Furni saved without their settings, because the hotel did not show them: {unread}."));
                    }
                    if contracts > 0 {
                        lines.push(format!("Contracts saved without their settings, because only you can set them up: {contracts}."));
                    }
                    if untold > 0 {
                        lines.push(format!("Labels saved without their text: {untold}. Go out of the room, come back and save it again."));
                    }
                    if strays > 0 {
                        lines.push(format!("Furni that the wired use and are not saved, because they are out of what you chose: {strays}."));
                    }
                    if skips_walls {
                        lines.push("What hangs on the walls is not saved. Go out of the room, come back and save it again.".into());
                    }
                    if notes > 0 {
                        lines.push(format!("Sticky notes are not saved: {notes}."));
                    }
                    lines
                };
                self.end_work(&work, lines, false);
            }
            Outcome::Opened(name, Some(opened)) => {
                let Opened { model, kinds, painting } = *opened;
                self.preview.show(painting);
                self.chosen = Some(Chosen { name, model, kinds, needs: Vec::new(), is_counted: false });
                let said = std::mem::take(&mut self.said);
                self.end_work(&work, said, false);
            }
            Outcome::Opened(name, None) => self.end_work(&work, vec![format!("\"{name}\" cannot be read.")], false),
            Outcome::Captured(_, Err(why)) => self.end_work(&work, vec![why], true),
            Outcome::Read(file, read) => {
                let line = match read {
                    Ok((preset, kept)) => return self.keep_left(&work, &file, &preset, kept),
                    Err(ReadError::NotAPreset) => format!("\"{file}\" is not a preset."),
                    Err(ReadError::TooFar(furni)) => format!("\"{furni}\" is too far away for any room."),
                };
                self.end_work(&work, vec![line], false);
            }
            Outcome::ImportedClipboard(title, read) => match read {
                Ok((preset, kept)) => {
                    let lines = self.keep(&title, &preset, kept);
                    self.end_work(&work, lines, false);
                }
                Err(ReadError::NotAPreset) => {
                    self.end_work(&work, vec!["The clipboard text is not a valid G-Presets JSON.".into()], true);
                }
                Err(ReadError::TooFar(furni)) => {
                    self.end_work(&work, vec![format!("\"{furni}\" is too far away for any room.")], true);
                }
            },
            Outcome::ExportedClipboard(name, Some(json)) => {
                let kb = (json.len() as u64).div_ceil(1024);
                Clipboard.write(&json);
                self.end_work(&work, vec![format!("Copied \"{name}\" JSON to clipboard ({kb} KB).")], false);
            }
            Outcome::ExportedClipboard(name, None) => {
                self.end_work(&work, vec![format!("\"{name}\" cannot be read.")], true);
            }
        }
    }

    /// Only deletes the dropped `.json` file after the compacted entry is written and verified on disk.
    fn keep_left(&mut self, work: &Work, file: &str, preset: &Preset, kept: Kept) {
        let name = self.library.free_name(&title_of(file).unwrap_or_default());
        let expected = kept.packed.clone();
        if !self.library.write(&name, preset, kept.packed, kept.length) {
            return self.end_work(work, vec![no_room(&name)], false);
        }
        if !self.library.verify_stored(&name, &expected) {
            return self.end_work(
                work,
                vec![format!("\"{name}\" could not be verified on disk. The original file was kept.")],
                true,
            );
        }
        Storage.delete(file);
        self.library.left.retain(|(left, _)| left != file);
        self.sort();
        self.end_work(work, vec![format!("The preset \"{name}\" is saved.")], false);
        self.choose(&name);
    }

    /// Puts back what was moved, and picks up what is not of the preset as fast as the hotel hears it.
    fn say_farewell(&mut self, work: &mut Work) {
        self.leaving.extend(work.job.take_farewell());
        self.leave_the_rest();
        if !self.leaving.is_empty() {
            self.leaver.automate(SLOW_TICK, Self::leave_the_rest);
        }
    }

    /// Whether it is a stacking tile that was asked for just before a stop.
    fn is_unwanted(&mut self, added: &FurniAdded) -> bool {
        let now = Clock.open_for();
        self.unwanted.retain(|(.., until)| now < *until);
        let Some(tile) = added.furni.tile.filter(|_| !added.furni.id.on_wall) else { return false };
        let is_it = |(class, at, _): &(&'static str, (i32, i32), Duration)| *class == added.furni.class.code && *at == (tile.x, tile.y);
        self.unwanted.iter().position(is_it).map(|index| self.unwanted.swap_remove(index)).is_some()
    }

    fn leave_the_rest(&mut self) {
        self.refill();
        while self.messages >= 1.0
            && let Some(order) = self.leaving.pop_front()
        {
            if let Order::PickUpLater { class, at } = order {
                self.unwanted.push((class, at, Clock.open_for() + LATE));
                continue;
            }
            self.messages -= 1.0;
            carry_out(order);
        }
        if self.leaving.is_empty() {
            self.leaver.stop();
        }
    }

    fn keep(&mut self, name: &str, preset: &Preset, kept: Kept) -> Vec<String> {
        if !self.library.write(name, preset, kept.packed, kept.length) {
            return vec![no_room(name)];
        }
        self.new_name.clear();
        self.show(name);
        vec![format!("The preset \"{name}\" is saved.")]
    }

    /// Chooses it, with its folders open.
    fn show(&mut self, name: &str) {
        self.words.clear();
        self.unfold(name);
        self.choose(name);
    }

    fn end_work(&mut self, work: &Work, lines: Vec<String>, is_trouble: bool) {
        self.work = None;
        self.expecting_reload_room = None;
        self.leave_carried();
        self.opening = None;
        self.timer.stop();
        self.club = Club::Unasked;
        self.hushed = Clock.open_for() + HUSH;
        self.count_again();
        if let Some(mut site) = self.site.take() {
            site.clear();
        }
        if work.is_building() {
            self.gauge.end(is_trouble);
            let weight = if is_trouble { Weight::Trouble } else { Weight::Title };
            for text in &lines {
                self.journal.add(&Note { weight, text: text.clone() });
            }
            self.journal.save();
        }
        if work.is_in_room() {
            self.tell(lines);
        } else {
            self.said = lines;
        }
    }

    /// The small window while the place of a preset is chosen.
    fn place(&mut self, ui: &mut Ui) {
        let Some(picking) = &mut self.picking else { return };
        let help = picking.help();
        let Some(placement) = &mut picking.placement else { return };
        let is_ready = placement.is_ready(self.settings.skips_missing);
        let (touch, turns, builds, stops) = ui.view(|placer: &mut Placer| {
            placer.placer_text.text(help);
            placer.build_button.enable(is_ready);
            let wheel = by_wheel(placer.placer_wheel.draw(|draw| placement.explain(draw, LEGEND)).follow_wheel().touched());
            let touch = placer.placer_pad.draw(|draw| pad::draw_tiles(draw, placement.is_left)).touched();
            let turns = if placer.turn_button.clicked() { Some(true) } else { wheel };
            (touch, turns, placer.build_button.clicked(), placer.stop_button.clicked())
        });
        if let Some(step) = touch.filter(|_| placement.is_left).and_then(|touch| placement.pad.touch(&touch, Clock.open_for())) {
            placement.push(step, &picking.floor);
        }
        if let Some(to_the_right) = turns {
            self.turn_picked(to_the_right);
        }
        if builds {
            self.build_here();
        } else if stops {
            self.stop_picking();
        }
    }

    /// The small window while a preset is built, and what came of it.
    fn follow(&mut self, ui: &mut Ui) {
        let is_building = self.work.as_ref().is_some_and(Work::is_building);
        let (line, left) = (self.line(), self.gauge.left(Clock.open_for()).filter(|_| is_building));
        let (gauge, shows_site) = (&self.gauge, &mut self.settings.shows_site);
        let (shows_log, stops) = ui.view(|follower: &mut Follower| {
            follower.follower_text.text(line);
            follower.follower_bar.draw(|draw| gauge.draw(draw, BAR));
            follower.follower_left.text(left.unwrap_or_default());
            follower.site_checkbox.toggle(shows_site);
            follower.stop_button.text(if is_building { "Stop" } else { "Close" });
            (follower.log_button.clicked(), follower.stop_button.clicked())
        });
        if shows_log {
            self.side = Side::Log;
            Self::PANEL.open();
        }
        if stops && is_building {
            self.stop();
        } else if stops {
            Self::PICKER.close();
        }
    }

    fn stop(&mut self) {
        self.stop_room_preview();
        self.stop_picking();
        if let Some(mut work) = self.work.take() {
            self.say_farewell(&mut work);
            self.end_work(&work, vec![STOPPED.into()], true);
        }
    }
}

/// Whether the wheel went to the right.
fn by_wheel(touch: Option<CanvasTouch>) -> Option<bool> {
    match touch?.gesture {
        Gesture::Wheel(steps) => Some(steps > 0),
        _ => None,
    }
}

fn no_room(name: &str) -> String {
    format!("\"{name}\" is not saved: there is no more room. Delete other presets first.")
}

fn parse_tile_arg(raw: &str) -> Option<(i32, i32)> {
    let cleaned = raw.trim().trim_matches(|ch| matches!(ch, '(' | ')'));
    let mut parts = cleaned.split(|ch: char| ch == ',' || ch.is_whitespace()).filter(|part| !part.is_empty());
    let x = parts.next()?.parse::<i32>().ok()?;
    let y = parts.next()?.parse::<i32>().ok()?;
    parts.next().is_none().then_some((x, y))
}

#[actions]
impl Presets {
    /// Opens Duplex.
    #[window("Duplex", width = 1032)]
    #[command("duplex")]
    #[toolbar("icon.png", "Duplex", active = self.work.is_some() || self.picking.is_some() || self.room_preview.is_some())]
    fn panel(&mut self, ui: &mut Ui) {
        ui.frame(FRAME);
        self.draw(ui);
    }

    /// The small window while a place is chosen, and then while the preset is built.
    #[window("Duplex", width = 452)]
    fn picker(&mut self, ui: &mut Ui) {
        self.picker_drawn = Clock.open_for();
        ui.frame(FRAME);
        if self.is_placing() {
            return self.place(ui);
        }
        if self.picking.is_none() && self.carrying.is_none() && self.room_preview.is_none() {
            return self.follow(ui);
        }
        let may_turn = self.may_turn();
        let (stops, turns) = if let Some(preview) = &self.room_preview {
            let help = preview.help();
            let (can_out, can_in) = (RoomPreview::can_zoom_out(), RoomPreview::can_zoom_in());
            let (stops, turns, zoom_delta, centers) = ui.view(|picker: &mut Picker| {
                picker.picker_text.text(help);
                picker.zoom_out_button.show(true);
                picker.zoom_in_button.show(true);
                picker.center_button.show(true);
                picker.zoom_out_button.enable(can_out);
                picker.zoom_in_button.enable(can_in);
                picker.turn_button.show(true);
                picker.save_button.show(false);
                picker.stop_button.text("Close");
                let wheel = picker.picker_wheel.draw(|_| {}).follow_wheel().touched().and_then(|touch| match touch.gesture {
                    Gesture::Wheel(steps) => Some(steps.signum()),
                    _ => None,
                });
                let zoom_delta = if picker.zoom_out_button.clicked() {
                    Some(-1)
                } else if picker.zoom_in_button.clicked() {
                    Some(1)
                } else {
                    wheel
                };
                (picker.stop_button.clicked(), picker.turn_button.clicked(), zoom_delta, picker.center_button.clicked())
            });
            if let Some(delta) = zoom_delta {
                RoomPreview::step_zoom(delta);
            }
            if centers && let Some(preview) = &self.room_preview {
                preview.center_camera();
            }
            if turns {
                self.turn_room_preview();
            }
            if stops {
                self.stop_room_preview();
            }
            return;
        } else if self.may_choose_floor() {
            let help = if self.controls.uses_arrows {
                Hotel.translate("Click the floor to put them there, or move them with the arrows. Then press Build.")
            } else {
                self.carrying.as_ref().map(|carrying| Hotel.translate(&carrying.carry.help)).unwrap_or_default()
            };
            let (controls, carrying) = (&mut self.controls, &mut self.carrying);
            let (stops, turns, push, picks) = ui.view(|carrier: &mut Carrier| {
                carrier.carrier_text.text(help);
                carrier.mouse_button.active(!controls.uses_arrows);
                carrier.arrows_button.active(controls.uses_arrows);
                carrier.steps.input(&mut controls.steps);
                carrier.altitude.input(&mut controls.altitude);
                let clicks = i32::from(carrier.higher_button.clicked()) - i32::from(carrier.lower_button.clicked());
                if clicks != 0 {
                    controls.rise(clicks);
                    carrier.altitude.input(&mut controls.altitude);
                }
                let wheel = by_wheel(carrier.carrier_wheel.draw(|_| {}).follow_wheel().touched());
                if let Some(carrying) = carrying {
                    let size = picture_size(&carrying.pose, LOOK);
                    if size != carrying.pictured {
                        carrying.pictured = size;
                        carrying.sight.corner = ((size.0 - LOOK.0) / 2, (size.1 - LOOK.1) / 2).into();
                    }
                    carrier.carrier_look.draw(|draw| picture(draw, &carrying.pose, size)).sight(&mut carrying.sight).drag_to_move();
                }
                carrier.build_button.show(controls.uses_arrows);
                let push = carrier.carrier_pad.draw(pad::draw).touched();
                let turns = if carrier.turn_button.clicked() { Some(true) } else { wheel };
                (
                    carrier.stop_button.clicked(),
                    turns,
                    push,
                    (carrier.mouse_button.clicked(), carrier.arrows_button.clicked(), carrier.build_button.clicked()),
                )
            });
            match picks {
                (true, ..) => self.use_mouse(),
                (_, true, _) => self.use_arrows(),
                (.., true) => return self.hang_around(),
                _ => push.into_iter().for_each(|touch| self.push_carried(&touch)),
            }
            (stops, turns)
        } else {
            let carried = self.carrying.as_ref().map(|carrying| Hotel.translate(&carrying.carry.help));
            let help = carried.or_else(|| self.picking.as_ref().map(Picking::help)).unwrap_or_default();
            let chosen = self.picking.as_ref().filter(|picking| picking.is_of_furni()).map(|picking| picking.chosen().len());
            let (stops, turns, saves) = ui.view(|picker: &mut Picker| {
                picker.picker_text.text(help);
                picker.zoom_out_button.show(false);
                picker.zoom_in_button.show(false);
                picker.center_button.show(false);
                picker.turn_button.show(may_turn);
                picker.save_button.show(chosen.is_some());
                picker.save_button.enable(chosen.is_some_and(|count| count > 0));
                picker.stop_button.text("Stop");
                let wheel = by_wheel(picker.picker_wheel.draw(|_| {}).follow_wheel().touched());
                let turns = if picker.turn_button.clicked() { Some(true) } else { wheel };
                (picker.stop_button.clicked(), turns.filter(|_| may_turn), picker.save_button.clicked())
            });
            if saves {
                return self.save_chosen();
            }
            (stops, turns)
        };
        if let Some(to_the_right) = turns {
            self.turn_picked(to_the_right);
        }
        if stops && self.carrying.is_some() {
            self.stop();
        } else if stops {
            self.stop_picking();
        }
    }

    /// Builds the chosen preset, where you click or from a tile (`0,0` or `0 0`).
    #[command("dbuild")]
    fn build_chosen(&mut self, tile: Option<String>) {
        if let Some(trouble) = self.build_trouble() {
            self.say(trouble);
            return Self::PANEL.open();
        }
        if let Some(raw) = tile.filter(|text| !text.trim().is_empty()) {
            let Some(root) = parse_tile_arg(&raw) else {
                self.say("Write tile coordinates as x,y or x y (for example: 0,0).");
                return Self::PANEL.open();
            };
            return self.begin_building(root);
        }
        let has_floor = self.chosen.as_ref().is_some_and(|chosen| !chosen.model.furni.is_empty());
        let has_layout = self.chosen.as_ref().is_some_and(|chosen| chosen.model.has_room_layout);
        if has_floor && self.settings.part != Part::OnlyWalls && !(self.settings.apply_floorplan && has_layout && self.turn == Turn::None) {
            self.begin_placing();
        } else {
            self.begin_building((0, 0));
        }
    }

    /// Builds the chosen preset at 0,0 and applies its saved floorplan, room settings and group.
    #[command("dclone")]
    fn clone_room(&mut self) {
        if let Some(trouble) = self.build_trouble() {
            self.say(trouble);
            return Self::PANEL.open();
        }
        self.turn = Turn::None;
        self.begin_building_with((0, 0), true, true, false);
    }

    /// Applies only the chosen preset's saved room settings, group, and floorplan (if enabled).
    #[command("dsettings")]
    fn apply_settings(&mut self) {
        if let Some(trouble) = self.trouble() {
            self.say(trouble);
            return Self::PANEL.open();
        }
        if self.chosen.is_none() {
            self.say("Choose a preset first.");
            return Self::PANEL.open();
        }
        self.begin_building_with((0, 0), self.settings.apply_floorplan, true, true);
    }

    /// Saves an area of the room as a preset with this name (or the whole room with `all`).
    #[command("dsave")]
    fn save_area(&mut self, name: Option<String>) {
        if let Some(raw) = name {
            let trimmed = raw.trim();
            if trimmed.eq_ignore_ascii_case("all") {
                self.save_room(What::Room);
                Self::PANEL.open();
                return;
            }
            if let Some((head, rest)) = trimmed.split_once(char::is_whitespace)
                && head.eq_ignore_ascii_case("all")
            {
                self.new_name = rest.trim().to_owned();
                self.save_room(What::Room);
                Self::PANEL.open();
                return;
            }
            self.new_name = raw;
        }
        self.save_room(What::Area);
        if self.picking.is_none() {
            Self::PANEL.open();
        }
    }

    /// Stops what Duplex is doing.
    #[command("dstop")]
    fn abort(&mut self) {
        self.stop();
    }

    #[overlay(if self.picking.is_some() || self.carrying.is_some() || self.site.as_ref().is_some_and(Site::has_walls))]
    fn guide(&self, over: &mut Overlay) {
        if let Some(site) = &self.site {
            site.draw(over);
        }
        if let Some(picking) = &self.picking {
            picking.draw(over);
        }
        if let Some(carrying) = &self.carrying {
            carrying.hangings.draw(over);
        }
    }
}

#[cfg(test)]
mod tests;
