//! Saving what there is in an area or a whole room as a preset:
//! floor furni, wall furni, wired, dialogs, labels, specials (area hide, chests, links),
//! custom furni variables + furniIdLinks, floorplan layout, room settings, and room group.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use plugins::prelude::FurniId;

use crate::area::Area;
use crate::dialogs::{is_contract, is_dialog};
use crate::format::{AdsBackground, Binding, Dialog, Labelled, Location, Preset, PresetFurni, Recolorable, Spot, WiredBox, Wireds};
use crate::labels::{Known, Label, Labels, is_label};
use crate::look::{Dress, RoomFurni, RoomLook};
use crate::memory;
use crate::room_copy::{GroupInfo, RoomLiveState, RoomSettingsInfo};
use crate::script::{Hand, Heard, Order, Wish};
use crate::special::{AreaHideSpec, ChestSpec, LinkSpec, SpecialData, SpecialEntry, is_area_hide, is_chest, is_link};
use crate::turning::names_tiles;
use crate::variables::build_furni_id_links;
use crate::walls::{Corner, Ground, Hook, Hung, Walls, is_note, number_on_wall};
use crate::wired::{Extra, Named, WiredKind, WiredSettings};

const BETWEEN_WIRED_MS: f64 = 110.0;
const LAST_WIRED_MS: f64 = 1_500.0;
const VARIABLES_MS: f64 = 5_000.0;
const HOLDERS_MS: f64 = 1_800.0;
const LINK_MS: f64 = 2_500.0;
const ROOM_INFO_INITIAL_MS: f64 = 750.0;
const ROOM_INFO_FOLLOW_MS: f64 = 1_500.0;
const DRESS_AT_ONCE: usize = 60;
const GATHERED_AT_ONCE: usize = 80;
const ROUNDS: usize = 5;
/// Target code for furni-attached custom variables in `WiredAllVariablesDiffs`.
const FURNI_TARGET: i32 = 0;

pub struct Capture {
    pub area: Area,
    pub full_room: bool,
    pub room_id: i32,
    pub is_owner: bool,
    pub live: RoomLiveState,
    pub may_read_wired: bool,
    pub saves_furni_vars: bool,
    pub labels: Labels,
    /// What hangs on the walls, when it is saved too.
    pub walls: Option<Walls>,
    /// Only these, when they are chosen one by one. What hangs can then be out of the area.
    pub only: Option<BTreeSet<FurniId>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Captured {
    pub preset: Preset,
    pub skips_wired: bool,
    /// How many windows and old wired the hotel did not show.
    pub unread: usize,
    pub contracts: usize,
    /// How many labels were written before the plugin could hear them.
    pub untold: usize,
    /// Whether something was hung on the walls before the plugin could hear where.
    pub skips_walls: bool,
    /// The sticky notes, which are not saved.
    pub notes: usize,
    /// How many furni the saved wired choose that are not saved with them.
    pub strays: usize,
}

fn inside(look: &RoomLook, area: Area) -> Vec<(i32, &RoomFurni)> {
    let is_inside = |furni: &RoomFurni| area.has((furni.place.x, furni.place.y));
    let mut inside: Vec<_> = look.furni.iter().filter(|(_, furni)| is_inside(furni)).map(|(id, furni)| (*id, furni)).collect();
    inside.sort_by(|(id, a), (other, b)| {
        let tiles = (a.place.x, a.place.y).cmp(&(b.place.x, b.place.y));
        tiles.then(a.z.total_cmp(&b.z)).then(id.cmp(other))
    });
    inside
}

pub async fn capture(hand: Hand, order: Capture) -> Result<Captured, String> {
    let mut look = hand.look().await;
    let room_has_furni_vars = look.furni.values().any(|f| f.class.starts_with("wf_var_"));
    if let Some(only) = &order.only {
        look.furni.retain(|id, _| only.contains(&FurniId { number: *id, on_wall: false }));
    }
    let furni = inside(&look, order.area);
    let (hung, notes) = match order.walls.as_ref().filter(|walls| walls.are_known) {
        Some(walls) => hanging(&hand, walls, &look, &order).await,
        None => (Vec::new(), 0),
    };
    if furni.is_empty() && hung.is_empty() {
        return Err("There are no furni there.".into());
    }
    let asked: Vec<(i32, Asked)> = furni.iter().filter_map(|(id, furni)| Some((*id, Asked::of(&furni.class)?))).collect();
    let contracts = furni.iter().filter(|(_, furni)| is_contract(&furni.class)).count();
    let (mut labels, mut untold, mut hides) = (HashMap::new(), 0, false);
    for (id, _) in furni.iter().filter(|(_, furni)| is_label(&furni.class)) {
        match order.labels.of(*id) {
            Known::Written(label) if label.is_of_the_wired() && !order.may_read_wired => hides = true,
            Known::Written(label) => _ = labels.insert(*id, label),
            Known::Untold => untold += 1,
            Known::Blank => {}
        }
    }
    let skips_wired = (!asked.is_empty() || hides) && !order.may_read_wired;
    let (mut settings, mut unread, mut variables) = (Settings::default(), 0, Vec::new());
    if !asked.is_empty() && !skips_wired {
        (settings, unread) = read_settings(&hand, &asked).await?;
    }
    settings.labels = labels;
    if (!settings.wired.is_empty() || (order.saves_furni_vars && room_has_furni_vars)) && order.may_read_wired {
        hand.say("Reading the variables");
        if let Some(found) = hand.ask_variables(VARIABLES_MS).await {
            variables = found;
        } else if !settings.wired.is_empty() {
            return Err("Stopped: the hotel did not send the wired variables.".into());
        }
    }
    // Capture custom furni variable values via `WiredGetAllVariableHolders` when requested.
    let furni_var_values = if order.saves_furni_vars && room_has_furni_vars && order.may_read_wired && !variables.is_empty() {
        read_furni_variables(&hand, &variables).await
    } else {
        HashMap::new()
    };
    // Capture Wired Link networks when link furni are present.
    let link_ids: Vec<i32> = furni.iter().filter(|(_, f)| is_link(&f.class)).map(|(id, _)| *id).collect();
    let links = if !link_ids.is_empty() && order.may_read_wired {
        read_links(&hand, &link_ids).await
    } else {
        HashMap::new()
    };
    // Capture room settings & group when capturing a whole room (or when room metadata is requested).
    let (room_settings, group, source_group_id) = read_room_and_group(&hand, &order).await;

    let mut dress = HashMap::new();
    let mut raw_values = HashMap::new();
    for some in furni.chunks(DRESS_AT_ONCE) {
        let ids: Vec<i32> = some.iter().map(|(id, _)| *id).collect();
        dress.extend(hand.look_at_dress(ids.clone()).await);
        let value_ids: Vec<i32> = some
            .iter()
            .filter(|(_, f)| is_chest(&f.class) || is_area_hide(&f.class))
            .map(|(id, _)| *id)
            .collect();
        if !value_ids.is_empty() {
            raw_values.extend(hand.look_at_values(value_ids).await);
        }
        hand.rest().await;
    }
    let (hung_ids, walls): (Vec<i32>, Vec<Hung>) = hung.into_iter().unzip();
    let on_wall = hung_ids.iter().enumerate().map(|(index, id)| (-id, number_on_wall(index)));
    let numbers: HashMap<i32, i32> = furni.iter().zip(1..).map(|((id, _), number)| (*id, number)).chain(on_wall).collect();
    let chosen = settings.wired.values().flat_map(|wired| wired.items.iter().chain(&wired.second_items));
    let strays = chosen.filter(|id| !numbers.contains_key(id)).collect::<BTreeSet<_>>().len();
    let mut preset = gather(
        &hand,
        &look,
        &order,
        &numbers,
        &dress,
        &raw_values,
        &links,
        &furni_var_values,
        &settings,
        &variables,
    )
    .await;
    preset.walls = walls;
    if order.full_room {
        preset.room_layout = order.live.to_layout_info(look.width, look.length, true);
    }
    preset.room_settings = room_settings;
    preset.group = group;
    preset.source_group_id = source_group_id.or(order.live.group_id);
    let skips_walls = order.walls.is_some_and(|walls| !walls.are_known);
    Ok(Captured { preset, skips_wired, unread, contracts, untold, skips_walls, notes, strays })
}

async fn read_room_and_group(hand: &Hand, order: &Capture) -> (Option<RoomSettingsInfo>, Option<GroupInfo>, Option<i32>) {
    if !order.full_room || order.room_id <= 0 {
        return (None, None, order.live.group_id);
    }
    hand.say("Reading room settings");
    hand.heard(|heard| {
        heard.guest_room = None;
        heard.room_settings = None;
        heard.guild_edit = None;
        heard.group_details = None;
    });
    hand.send(Order::AskGuestRoom(order.room_id));
    if order.is_owner {
        hand.send(Order::AskRoomSettings(order.room_id));
    }
    // Wait for the first response (both packets are sent together; skip waiting longer if silent).
    let got_any = hand
        .hear(ROOM_INFO_INITIAL_MS, |heard| {
            let ready = if order.is_owner {
                heard.guest_room.is_some() && heard.room_settings.is_some()
            } else {
                heard.guest_room.is_some()
            };
            ready.then_some(true)
        })
        .await
        .unwrap_or(false);
    if !got_any {
        let saw_one = hand.heard(|heard| heard.guest_room.is_some() || heard.room_settings.is_some());
        if saw_one && order.is_owner {
            let _ = hand
                .hear(ROOM_INFO_FOLLOW_MS, |heard| (heard.guest_room.is_some() && heard.room_settings.is_some()).then_some(()))
                .await;
        }
    }
    let (guest, full_settings) = hand.heard(|heard| (heard.guest_room.take(), heard.room_settings.take().map(|(_, s)| s)));
    let group_id = guest.as_ref().and_then(|snap| snap.group_id).or(order.live.group_id);
    let settings = full_settings.or_else(|| guest.map(|snap| snap.partial_settings));
    let group = if let Some(gid) = group_id.filter(|gid| *gid > 0) {
        if order.is_owner {
            hand.send(Order::AskGuildEditInfo(gid));
            if let Some((_, _, info)) = hand.hear(ROOM_INFO_FOLLOW_MS, |heard| heard.guild_edit.take()).await {
                Some(info)
            } else {
                hand.send(Order::AskGroupDetails(gid));
                hand.hear(ROOM_INFO_FOLLOW_MS, |heard| heard.group_details.take().map(|(_, _, info)| info)).await
            }
        } else {
            hand.send(Order::AskGroupDetails(gid));
            hand.hear(ROOM_INFO_FOLLOW_MS, |heard| heard.group_details.take().map(|(_, _, info)| info)).await
        }
    } else {
        None
    };
    (settings, group, group_id)
}

async fn read_furni_variables(hand: &Hand, variables: &[Named]) -> HashMap<i32, BTreeMap<String, i32>> {
    let custom_furni: Vec<&Named> = variables.iter().filter(|var| var.is_custom && var.target == FURNI_TARGET).collect();
    if custom_furni.is_empty() {
        return HashMap::new();
    }
    let mut by_furni: HashMap<i32, BTreeMap<String, i32>> = HashMap::new();
    let total = custom_furni.len();
    for (index, var) in custom_furni.into_iter().enumerate() {
        hand.say(format!("Reading furni variables: {} of {total}", index + 1));
        hand.heard(|heard| heard.variable_holders.remove(&var.id));
        hand.send(Order::AskVariableHolders(var.id.clone()));
        if let Some(reply) = hand.hear(HOLDERS_MS, |heard| heard.variable_holders.remove(&var.id)).await {
            for (furni_id, value) in reply.holders {
                by_furni.entry(furni_id).or_default().insert(var.name.clone(), value);
            }
        }
        hand.sleep(BETWEEN_WIRED_MS).await;
    }
    by_furni
}

async fn read_links(hand: &Hand, link_ids: &[i32]) -> HashMap<i32, LinkSpec> {
    let mut specs = HashMap::new();
    for &id in link_ids {
        hand.heard(|heard| heard.link_configs.remove(&id));
        hand.send(Order::AskLinkConfig(id));
        if let Some(reply) = hand.hear(LINK_MS, |heard| heard.link_configs.remove(&id)).await {
            let network_name = reply
                .networks
                .iter()
                .find(|net| net.id == reply.selected_network)
                .map(|net| net.name.clone())
                .unwrap_or_default();
            specs.insert(
                id,
                LinkSpec { network_id: reply.selected_network, network_name, receive_local: reply.receive_local },
            );
        }
        hand.sleep(BETWEEN_WIRED_MS).await;
    }
    specs
}

/// What hangs over the area with its number in the room, and how many sticky notes are left out.
async fn hanging(hand: &Hand, walls: &Walls, look: &RoomLook, order: &Capture) -> (Vec<(i32, Hung)>, usize) {
    let area = order.area;
    let is_there = |id: i32, hook: Hook| match &order.only {
        Some(only) => only.contains(&FurniId { number: id, on_wall: true }),
        None => area.has(hook.tile()),
    };
    let mut there: Vec<_> = walls.iter().filter(|(id, hanging)| is_there(*id, hanging.hook)).collect();
    there.sort_by_key(|(id, hanging)| (hanging.hook.is_right, hanging.hook.depth, hanging.hook.along, hanging.hook.drop, *id));
    let base = look.lowest((area.x, area.y), (area.width, area.length)).unwrap_or_default();
    let wall_top = walls.top(look.highest_floor());
    let (corner, ground) = (Corner { tile: (area.x, area.y), base, wall_top }, Ground { look, wall_top });
    let (mut hung, mut notes) = (Vec::new(), 0);
    for some in there.chunks(DRESS_AT_ONCE) {
        let seen = hand.look_with(Wish::OnWall(some.iter().map(|(id, _)| *id).collect())).await.on_wall;
        for (id, hanging) in some {
            match seen.get(id) {
                Some((class, _)) if is_note(class) => notes += 1,
                Some((class, state)) if !class.is_empty() => {
                    hung.push((*id, corner.hung(class, hanging.hook.under_the_top(ground), *state, &hanging.text)));
                }
                _ => {}
            }
        }
        hand.rest().await;
    }
    (hung, notes)
}

/// What the hotel is asked about a furni.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asked {
    Wired,
    /// It may have nothing to show.
    OldWired,
    Dialog,
}

impl Asked {
    fn of(class: &str) -> Option<Self> {
        if is_dialog(class) {
            return Some(Self::Dialog);
        }
        WiredKind::of(class).map(|_| if WiredKind::is_old(class) { Self::OldWired } else { Self::Wired })
    }
}

#[derive(Default)]
struct Settings {
    wired: HashMap<i32, WiredSettings>,
    dialogs: HashMap<i32, Vec<u8>>,
    labels: HashMap<i32, Label>,
}

/// The settings of the wired and of the windows, and how many of those that may be left out did not arrive.
async fn read_settings(hand: &Hand, asked: &[(i32, Asked)]) -> Result<(Settings, usize), String> {
    let (all, mut count) = (asked.len(), 0);
    let lacks = |heard: &Heard, id: &i32| !heard.wired.contains_key(id) && !heard.dialogs.contains_key(id);
    let missing = || hand.heard(|heard| asked.iter().filter(|(id, _)| lacks(heard, id)).copied().collect::<Vec<_>>());
    for _ in 0..ROUNDS {
        for (id, what) in missing() {
            count += 1;
            let done = all.min(count);
            hand.say(format!("Reading the wired: {done} of {all}"));
            hand.send(if what == Asked::Dialog { Order::OpenDialog(id) } else { Order::OpenWired(id) });
            hand.sleep(BETWEEN_WIRED_MS).await;
        }
        let is_all = hand.hear(LAST_WIRED_MS, |heard| (!asked.iter().any(|(id, _)| lacks(heard, id))).then_some(())).await;
        if is_all.is_some() {
            break;
        }
    }
    let (needed, others): (Vec<_>, Vec<_>) = missing().into_iter().partition(|(_, what)| *what == Asked::Wired);
    if !needed.is_empty() {
        let count = needed.len();
        return Err(format!("Stopped: the hotel did not show {count} of the {all} wired."));
    }
    let (wired, dialogs) = hand.heard(|heard| (std::mem::take(&mut heard.wired), std::mem::take(&mut heard.dialogs)));
    let wired = wired.into_iter().map(|(id, (_, settings))| (id, settings)).collect();
    Ok((Settings { wired, dialogs, labels: HashMap::new() }, others.len()))
}

fn boxed(settings: &WiredSettings, wired_id: i32, numbers: &HashMap<i32, i32>) -> WiredBox {
    let numbered = |ids: &[i32]| ids.iter().filter_map(|id| numbers.get(id).copied()).collect();
    let mut wired = WiredBox {
        wired_id,
        options: settings.options.clone(),
        config: settings.config.clone(),
        items: numbered(&settings.items),
        second_items: numbered(&settings.second_items),
        furni_sources: settings.furni_sources.clone(),
        user_sources: settings.user_sources.clone(),
        variable_ids: settings.variable_ids.clone(),
        ..WiredBox::default()
    };
    match settings.extra {
        Extra::Delay(delay) => wired.delay = Some(delay),
        Extra::Quantifier(quantifier) => wired.quantifier = Some(quantifier),
        Extra::Selector { filter, inverse } => (wired.filter, wired.inverse) = (Some(filter), Some(inverse)),
        Extra::None => {}
    }
    wired
}

/// The hotel never says more than four decimals of a height.
fn exact(height: f64) -> f64 {
    (height * 10_000.0).round() / 10_000.0
}

#[allow(clippy::too_many_arguments)]
async fn gather(
    hand: &Hand,
    look: &RoomLook,
    order: &Capture,
    numbers: &HashMap<i32, i32>,
    dress: &HashMap<i32, Dress>,
    raw_values: &HashMap<i32, Vec<plugins::prelude::FurniValue>>,
    links: &HashMap<i32, LinkSpec>,
    furni_var_values: &HashMap<i32, BTreeMap<String, i32>>,
    settings: &Settings,
    variables: &[Named],
) -> Preset {
    let area = order.area;
    let furni = inside(look, area);
    let base = look.lowest((area.x, area.y), (area.width, area.length)).unwrap_or_default();
    let custom = variables.iter().filter(|variable| variable.is_custom);
    let variables_map: BTreeMap<_, _> = custom.map(|variable| (variable.name.clone(), variable.id.clone())).collect();
    let mut preset = Preset { wired: Wireds { variables_map, ..Wireds::default() }, ..Preset::default() };
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut per_preset_vars: HashMap<i32, BTreeMap<String, i32>> = HashMap::new();

    for (index, (id, furni)) in furni.iter().enumerate() {
        if index % GATHERED_AT_ONCE == GATHERED_AT_ONCE - 1 {
            hand.rest().await;
        }
        let (number, class) = (numbers[id], &*furni.class);
        let kind = WiredKind::of(class);
        let count = counts.entry(class).or_default();
        let item_vars = furni_var_values.get(id).cloned().unwrap_or_default();
        if !item_vars.is_empty() {
            per_preset_vars.insert(number, item_vars.clone());
        }
        let state = if kind.is_none() && !is_area_hide(class) {
            furni.state.map(|state| state.to_string())
        } else {
            None
        };
        preset.furni.push(PresetFurni {
            id: number,
            name: format!("{class}[{count}]"),
            class_name: class.to_owned(),
            location: Location { x: furni.place.x - area.x, y: furni.place.y - area.y, z: exact(furni.z - f64::from(base)) },
            rotation: furni.place.direction,
            state,
            variables: item_vars,
        });
        *count += 1;
        match dress.get(id).cloned() {
            Some(Dress::Background([image_url, offset_x, offset_y, offset_z])) => {
                preset.ads_backgrounds.push(AdsBackground { furni_id: number, image_url, offset_x, offset_y, offset_z });
            }
            Some(Dress::Colour(parts)) => {
                let [red, green, blue] = parts.map(|part| part.to_string());
                preset.recolorables.push(Recolorable { furni_id: number, red, green, blue });
            }
            None => {}
        }
        if is_area_hide(class) {
            let from_data = order.live.area_hide_data.get(id).cloned();
            let from_map = order.live.area_hides.iter().find(|entry| entry.furni_id == *id);
            let spec = match (from_data, from_map) {
                (Some(mut full), Some(live)) => {
                    full.on = live.on || furni.state.unwrap_or(0) != 0;
                    full.root_x = live.root_x - area.x;
                    full.root_y = live.root_y - area.y;
                    full.width = live.width;
                    full.length = live.length;
                    full.invert = live.invert;
                    Some(full)
                }
                (Some(mut full), None) => {
                    full.on = full.on || furni.state.unwrap_or(0) != 0;
                    full.root_x -= area.x;
                    full.root_y -= area.y;
                    Some(full)
                }
                (None, Some(live)) => Some(AreaHideSpec {
                    on: live.on || furni.state.unwrap_or(0) != 0,
                    root_x: live.root_x - area.x,
                    root_y: live.root_y - area.y,
                    width: live.width,
                    length: live.length,
                    invisible: false,
                    wall_items: false,
                    invert: live.invert,
                }),
                (None, None) => None,
            };
            if let Some(spec) = spec {
                preset.specials.push(SpecialEntry { furni_id: number, data: SpecialData::AreaHide(spec) });
            }
        } else if is_chest(class) {
            let chest = order
                .live
                .chests
                .get(id)
                .cloned()
                .or_else(|| raw_values.get(id).and_then(|values| ChestSpec::from_furni_values(values)));
            if let Some(chest) = chest {
                preset.specials.push(SpecialEntry { furni_id: number, data: SpecialData::Chest(chest) });
            }
        } else if let Some(link) = links.get(id).cloned() {
            preset.specials.push(SpecialEntry { furni_id: number, data: SpecialData::Link(link) });
        }
        if let Some(settings) = settings.dialogs.get(id).cloned() {
            preset.dialogs.push(Dialog { furni_id: number, settings });
        }
        if let Some(label) = settings.labels.get(id).cloned() {
            preset.labels.push(Labelled { furni_id: number, label });
        }
        let (Some(kind), Some(settings)) = (kind, settings.wired.get(id)) else { continue };
        let mut wired = boxed(settings, number, numbers);
        if kind == WiredKind::Variable {
            wired.variable_id = preset.wired.variables_map.get(&wired.config).cloned();
        }
        if memory::remembers(class) && !wired.config.is_empty() {
            for binding in memory::read(number, &std::mem::take(&mut wired.config)) {
                let Some(&furni_id) = numbers.get(&binding.furni_id) else { continue };
                let location = binding.location.map(|spot| Spot { x: spot.x - area.x, y: spot.y - area.y });
                let altitude = binding.altitude.map(|height| height - base * 100);
                preset.bindings.push(Binding { furni_id, location, altitude, ..binding });
            }
        }
        if names_tiles(class) {
            preset.origin = Some(Spot { x: area.x, y: area.y });
        }
        preset.wired.of_mut(kind).push(wired);
    }
    if !per_preset_vars.is_empty() {
        preset.furni_id_links = build_furni_id_links(&per_preset_vars, numbers);
    }
    preset
}
