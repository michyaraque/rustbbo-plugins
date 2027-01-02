//! A preset as it is kept: about a tenth of its text, because all the files of a plugin together can have 8 MB.
//! Appends a versioned trailer (`EXTRA`) so room layout, settings, group, specials,
//! furni variables, furni ID links, and `serverDefault` flags survive compact storage without slowing `Model::unpack`.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

use serde::{Deserialize, Serialize};

use crate::format::{AdsBackground, Binding, Dialog, Labelled, Location, Preset, PresetFurni, Recolorable, Spot, WiredBox, Wireds};
use crate::labels::Label;
use crate::room_copy::{DoorInfo, GroupInfo, RoomLayoutInfo, RoomSettingsInfo};
use crate::script::Hand;
use crate::special::{AreaHideSpec, ChestSpec, LinkSpec, SpecialData, SpecialEntry};
use crate::walls::Hung;
use crate::wired::WiredKind;

/// How many things are read before the client goes on.
const AT_ONCE: usize = 100;
/// The heights are kept with four decimals.
const PARTS: f64 = 10_000.0;
/// A preset with something on the walls ends with it, with its length and with this, so that it is found without reading the rest.
const WALLS: &[u8; 8] = b"\xF5walls\xF5\x01";
/// The trailer placed after `WALLS` (if present).
const EXTRA: &[u8; 8] = b"\xF5gprex\xF5\x02";
const LENGTH: usize = size_of::<u32>();

type PackedFurni<T> = (i32, u32, i32, i32, i32, i32, Option<T>);
type Lists = (Vec<i32>, Vec<i32>, Vec<i32>, Vec<i32>, Vec<i32>, Vec<String>);
type Extras = (Option<i32>, Option<i32>, Option<bool>, Option<bool>, Option<String>);
type Boxed = (i32, String, Lists, Extras);
type Pose = (i32, i32, Option<(i32, i32)>, Option<i32>, Option<i32>, Option<String>);

#[derive(Serialize)]
struct Packed {
    classes: Vec<String>,
    furni: Vec<PackedFurni<String>>,
    wired: [Vec<Boxed>; 6],
    variables: BTreeMap<String, String>,
    poses: Vec<Pose>,
    backgrounds: Vec<(i32, [String; 4])>,
    colours: Vec<(i32, [String; 3])>,
}

/// Postcard-safe representations (no `skip_serializing_if` or internally tagged enums).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PackedLayout {
    model_name: Option<String>,
    floorplan_width: i32,
    floorplan_height: i32,
    scale: i32,
    wall_height: i32,
    floorplan: String,
    door: Option<(i32, i32, i32)>,
    wall_thickness: i32,
    floor_thickness: i32,
    walls_hidden: bool,
    floorplan_signature: Option<String>,
    full_room: bool,
}

impl From<&RoomLayoutInfo> for PackedLayout {
    fn from(v: &RoomLayoutInfo) -> Self {
        Self {
            model_name: v.model_name.clone(),
            floorplan_width: v.floorplan_width,
            floorplan_height: v.floorplan_height,
            scale: v.scale,
            wall_height: v.wall_height,
            floorplan: v.floorplan.clone(),
            door: v.door.map(|d| (d.x, d.y, d.dir)),
            wall_thickness: v.wall_thickness,
            floor_thickness: v.floor_thickness,
            walls_hidden: v.walls_hidden,
            floorplan_signature: v.floorplan_signature.clone(),
            full_room: v.full_room,
        }
    }
}

impl From<PackedLayout> for RoomLayoutInfo {
    fn from(v: PackedLayout) -> Self {
        Self {
            model_name: v.model_name,
            floorplan_width: v.floorplan_width,
            floorplan_height: v.floorplan_height,
            scale: v.scale,
            wall_height: v.wall_height,
            floorplan: v.floorplan,
            door: v.door.map(|(x, y, dir)| DoorInfo { x, y, dir }),
            wall_thickness: v.wall_thickness,
            floor_thickness: v.floor_thickness,
            walls_hidden: v.walls_hidden,
            floorplan_signature: v.floorplan_signature,
            full_room: v.full_room,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PackedRoomSettings {
    name: String,
    description: String,
    door_mode: i32,
    category_id: i32,
    max_visitors: i32,
    tags: Vec<String>,
    trade_mode: i32,
    allow_pets: bool,
    allow_pets_eat: bool,
    allow_walk_through: bool,
    hide_walls: bool,
    wall_thickness: i32,
    floor_thickness: i32,
    chat_flood_sensitivity: i32,
    leave_on_door_tile: bool,
    idle_sleep_enabled: bool,
    idle_sleep_seconds: i32,
    idle_kick_enabled: bool,
    idle_kick_seconds: i32,
    mute_all_pets: bool,
    who_can_mute: i32,
    who_can_kick: i32,
    who_can_ban: i32,
    partial: bool,
}

impl From<&RoomSettingsInfo> for PackedRoomSettings {
    fn from(v: &RoomSettingsInfo) -> Self {
        Self {
            name: v.name.clone(),
            description: v.description.clone(),
            door_mode: v.door_mode,
            category_id: v.category_id,
            max_visitors: v.max_visitors,
            tags: v.tags.clone(),
            trade_mode: v.trade_mode,
            allow_pets: v.allow_pets,
            allow_pets_eat: v.allow_pets_eat,
            allow_walk_through: v.allow_walk_through,
            hide_walls: v.hide_walls,
            wall_thickness: v.wall_thickness,
            floor_thickness: v.floor_thickness,
            chat_flood_sensitivity: v.chat_flood_sensitivity,
            leave_on_door_tile: v.leave_on_door_tile,
            idle_sleep_enabled: v.idle_sleep_enabled,
            idle_sleep_seconds: v.idle_sleep_seconds,
            idle_kick_enabled: v.idle_kick_enabled,
            idle_kick_seconds: v.idle_kick_seconds,
            mute_all_pets: v.mute_all_pets,
            who_can_mute: v.who_can_mute,
            who_can_kick: v.who_can_kick,
            who_can_ban: v.who_can_ban,
            partial: v.partial,
        }
    }
}

impl From<PackedRoomSettings> for RoomSettingsInfo {
    fn from(v: PackedRoomSettings) -> Self {
        Self {
            name: v.name,
            description: v.description,
            door_mode: v.door_mode,
            category_id: v.category_id,
            max_visitors: v.max_visitors,
            tags: v.tags,
            trade_mode: v.trade_mode,
            allow_pets: v.allow_pets,
            allow_pets_eat: v.allow_pets_eat,
            allow_walk_through: v.allow_walk_through,
            hide_walls: v.hide_walls,
            wall_thickness: v.wall_thickness,
            floor_thickness: v.floor_thickness,
            chat_flood_sensitivity: v.chat_flood_sensitivity,
            leave_on_door_tile: v.leave_on_door_tile,
            idle_sleep_enabled: v.idle_sleep_enabled,
            idle_sleep_seconds: v.idle_sleep_seconds,
            idle_kick_enabled: v.idle_kick_enabled,
            idle_kick_seconds: v.idle_kick_seconds,
            mute_all_pets: v.mute_all_pets,
            who_can_mute: v.who_can_mute,
            who_can_kick: v.who_can_kick,
            who_can_ban: v.who_can_ban,
            partial: v.partial,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PackedGroup {
    name: String,
    description: String,
    color1: i32,
    color2: i32,
    group_type: i32,
    rights: i32,
    parts: Vec<[i32; 3]>,
    badge_code: String,
    private_invitations: bool,
    partial: bool,
}

impl From<&GroupInfo> for PackedGroup {
    fn from(v: &GroupInfo) -> Self {
        Self {
            name: v.name.clone(),
            description: v.description.clone(),
            color1: v.color1,
            color2: v.color2,
            group_type: v.group_type,
            rights: v.rights,
            parts: v.parts.clone(),
            badge_code: v.badge_code.clone(),
            private_invitations: v.private_invitations,
            partial: v.partial,
        }
    }
}

impl From<PackedGroup> for GroupInfo {
    fn from(v: PackedGroup) -> Self {
        Self {
            name: v.name,
            description: v.description,
            color1: v.color1,
            color2: v.color2,
            group_type: v.group_type,
            rights: v.rights,
            parts: v.parts,
            badge_code: v.badge_code,
            private_invitations: v.private_invitations,
            partial: v.partial,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum PackedSpecialData {
    AreaHide(AreaHideSpec),
    Chest(ChestSpec),
    Link(LinkSpec),
}

impl From<&SpecialData> for PackedSpecialData {
    fn from(v: &SpecialData) -> Self {
        match v {
            SpecialData::AreaHide(s) => Self::AreaHide(s.clone()),
            SpecialData::Chest(s) => Self::Chest(s.clone()),
            SpecialData::Link(s) => Self::Link(s.clone()),
        }
    }
}

impl From<PackedSpecialData> for SpecialData {
    fn from(v: PackedSpecialData) -> Self {
        match v {
            PackedSpecialData::AreaHide(s) => Self::AreaHide(s),
            PackedSpecialData::Chest(s) => Self::Chest(s),
            PackedSpecialData::Link(s) => Self::Link(s),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PackedExtra {
    room_layout: Option<PackedLayout>,
    room_settings: Option<PackedRoomSettings>,
    group: Option<PackedGroup>,
    source_group_id: Option<i32>,
    hotel: Option<String>,
    furni_id_links: BTreeMap<String, BTreeMap<String, i32>>,
    furni_variables: Vec<(i32, BTreeMap<String, i32>)>,
    specials: Vec<(i32, PackedSpecialData)>,
    server_defaults: Vec<i32>,
}

impl PackedExtra {
    fn from_preset(preset: &Preset) -> Option<Self> {
        let furni_variables: Vec<_> = preset
            .furni
            .iter()
            .filter(|f| !f.variables.is_empty())
            .map(|f| (f.id, f.variables.clone()))
            .collect();
        let server_defaults: Vec<i32> = WiredKind::ALL
            .into_iter()
            .flat_map(|kind| preset.wired.of(kind))
            .filter(|w| w.server_default)
            .map(|w| w.wired_id)
            .collect();
        let is_empty = preset.room_layout.is_none()
            && preset.room_settings.is_none()
            && preset.group.is_none()
            && preset.source_group_id.is_none()
            && preset.hotel.is_none()
            && preset.furni_id_links.is_empty()
            && furni_variables.is_empty()
            && preset.specials.is_empty()
            && server_defaults.is_empty();
        if is_empty {
            return None;
        }
        Some(Self {
            room_layout: preset.room_layout.as_ref().map(PackedLayout::from),
            room_settings: preset.room_settings.as_ref().map(PackedRoomSettings::from),
            group: preset.group.as_ref().map(PackedGroup::from),
            source_group_id: preset.source_group_id,
            hotel: preset.hotel.clone(),
            furni_id_links: preset.furni_id_links.clone(),
            furni_variables,
            specials: preset.specials.iter().map(|s| (s.furni_id, PackedSpecialData::from(&s.data))).collect(),
            server_defaults,
        })
    }
}

fn boxed(wired: &WiredBox) -> Boxed {
    let WiredBox { options, items, second_items, furni_sources, user_sources, variable_ids, .. } = wired.clone();
    let lists = (options, items, second_items, furni_sources, user_sources, variable_ids);
    let extras = (wired.delay, wired.quantifier, wired.filter, wired.inverse, wired.variable_id.clone());
    (wired.wired_id, wired.config.clone(), lists, extras)
}

fn unboxed((wired_id, config, lists, extras): Boxed) -> WiredBox {
    let (options, items, second_items, furni_sources, user_sources, variable_ids) = lists;
    let (delay, quantifier, filter, inverse, variable_id) = extras;
    WiredBox {
        wired_id,
        options,
        config,
        items,
        second_items,
        furni_sources,
        user_sources,
        variable_ids,
        delay,
        quantifier,
        filter,
        inverse,
        variable_id,
        server_default: false,
    }
}

async fn all_boxed(hand: &Hand, wired: &[WiredBox]) -> Vec<Boxed> {
    let mut all = Vec::with_capacity(wired.len());
    for some in wired.chunks(AT_ONCE) {
        all.extend(some.iter().map(boxed));
        if some.len() == AT_ONCE {
            hand.rest().await;
        }
    }
    all
}

pub async fn pack(hand: &Hand, preset: &Preset) -> Vec<u8> {
    let is_large = preset.furni.len() > AT_ONCE;
    let (mut classes, mut numbers) = (Vec::new(), HashMap::new());
    let mut number = |class: &str| {
        *numbers.entry(class.to_owned()).or_insert_with(|| {
            classes.push(class.to_owned());
            classes.len() as u32 - 1
        })
    };
    let pieces = preset.furni.iter().map(|furni| {
        let Location { x, y, z } = furni.location;
        (furni.id, number(&furni.class_name), x, y, (z * PARTS).round() as i32, furni.rotation, furni.state.clone())
    });
    let furni = pieces.collect();
    if is_large {
        hand.rest_after(preset.furni.len() / AT_ONCE / 3).await;
    }
    let [one, two, three, four, five, six] = WiredKind::ALL.map(|kind| all_boxed(hand, preset.wired.of(kind)));
    let wired = [one.await, two.await, three.await, four.await, five.await, six.await];
    let pose = |binding: &Binding| {
        let Binding { furni_id, wired_id, location, rotation, altitude, state } = binding.clone();
        (furni_id, wired_id, location.map(|spot| (spot.x, spot.y)), rotation, altitude, state)
    };
    let background = |ads: &AdsBackground| {
        let AdsBackground { furni_id, image_url, offset_x, offset_y, offset_z } = ads.clone();
        (furni_id, [image_url, offset_x, offset_y, offset_z])
    };
    let colour = |painted: &Recolorable| {
        let Recolorable { furni_id, red, green, blue } = painted.clone();
        (furni_id, [red, green, blue])
    };
    let packed = Packed {
        classes,
        furni,
        wired,
        variables: preset.wired.variables_map.clone(),
        poses: preset.bindings.iter().map(pose).collect(),
        backgrounds: preset.ads_backgrounds.iter().map(background).collect(),
        colours: preset.recolorables.iter().map(colour).collect(),
    };
    if is_large {
        hand.rest_after(preset.furni.len() / AT_ONCE / 3).await;
    }
    let bytes = postcard::to_allocvec(&packed).unwrap_or_default();
    let dialogs: Vec<(i32, &[u8])> = preset.dialogs.iter().map(|dialog| (dialog.furni_id, dialog.settings.as_slice())).collect();
    let labels: Vec<_> = preset.labels.iter().map(|Labelled { furni_id, label }| (furni_id, label)).collect();
    let mut bytes = match (dialogs.is_empty(), labels.is_empty()) {
        (true, true) => bytes,
        (false, true) => postcard::to_extend(&dialogs, bytes).unwrap_or_default(),
        (_, false) => postcard::to_extend(&(dialogs, labels), bytes).unwrap_or_default(),
    };
    if !preset.walls.is_empty() || preset.origin.is_some() {
        let own = bytes.len();
        let origin = preset.origin.map(|origin| (origin.x, origin.y));
        let walls: Vec<_> = preset.walls.iter().map(packed_hung).collect();
        bytes = postcard::to_extend(&(origin, walls), bytes).unwrap_or_default();
        bytes.extend(((bytes.len() - own) as u32).to_le_bytes());
        bytes.extend(WALLS);
    }
    if let Some(extra) = PackedExtra::from_preset(preset) {
        let own = bytes.len();
        if let Ok(mut extended) = postcard::to_extend(&extra, bytes.clone()) {
            extended.extend(((extended.len() - own) as u32).to_le_bytes());
            extended.extend(EXTRA);
            bytes = extended;
        }
    }
    bytes
}

type PackedHung<T> = (T, bool, i32, i32, i32, i32, T);

fn packed_hung(hung: &Hung) -> PackedHung<&str> {
    let Hung { class_name, is_right, along, depth, height, state, text } = hung;
    (class_name, *is_right, *along, *depth, *height, *state, text)
}

fn split_extra(bytes: &[u8]) -> Option<(&[u8], Option<&[u8]>)> {
    let Some((rest, length)) = bytes.strip_suffix(EXTRA).and_then(|rest| rest.split_last_chunk::<LENGTH>()) else {
        return Some((bytes, None));
    };
    let (rest, extra) = rest.split_at_checked(rest.len().checked_sub(u32::from_le_bytes(*length) as usize)?)?;
    Some((rest, Some(extra)))
}

type Parted<'a> = (&'a [u8], Vec<Hung>, Option<Spot>, Option<&'a [u8]>);

/// What is not on the walls, and what is there with the tile where the preset was.
fn parted(bytes: &[u8]) -> Option<Parted<'_>> {
    let (bytes, extra) = split_extra(bytes)?;
    let Some((rest, length)) = bytes.strip_suffix(WALLS).and_then(|rest| rest.split_last_chunk::<LENGTH>()) else {
        return Some((bytes, Vec::new(), None, extra));
    };
    let (rest, walls) = rest.split_at_checked(rest.len().checked_sub(u32::from_le_bytes(*length) as usize)?)?;
    let (origin, walls): (Option<(i32, i32)>, Vec<PackedHung<String>>) = postcard::from_bytes(walls).ok()?;
    let hung = |(class_name, is_right, along, depth, height, state, text)| Hung { class_name, is_right, along, depth, height, state, text };
    Some((rest, walls.into_iter().map(hung).collect(), origin.map(|(x, y)| Spot { x, y }), extra))
}

#[cfg(test)]
pub fn pack_now(preset: &Preset) -> Vec<u8> {
    let preset = preset.clone();
    crate::script::tests::finish(|hand| async move { pack(&hand, &preset).await })
}

/// Only the furni of a preset, which is all that is seen of it before it is built.
#[derive(Debug, Default)]
pub struct Model {
    /// The kinds, with how many furni there are of each one.
    pub classes: Vec<(Rc<str>, usize)>,
    pub furni: Vec<Piece>,
    pub walls: Vec<Hung>,
    /// Saved RGB paint colours for recolorable blocks, keyed by furni ID.
    pub colours: HashMap<i32, [u8; 3]>,
    pub has_room_layout: bool,
    pub has_room_settings: bool,
    pub has_group: bool,
}

/// A furni of a model.
#[derive(Debug, Clone, Copy)]
pub struct Piece {
    pub id: i32,
    /// The place of its kind in the list.
    pub class: usize,
    pub at: Location,
    pub rotation: i32,
    pub state: i32,
}

impl Model {
    pub async fn unpack(hand: &Hand, bytes: &[u8]) -> Option<Self> {
        let (bytes, walls, _, extra) = parted(bytes)?;
        let mut reader = Reader { hand, rest: bytes };
        let mut classes = reader.all(|class: Cow<'_, str>| Some((Rc::from(&*class), 0))).await?;
        let piece = |(id, class, x, y, z, rotation, state): PackedFurni<Cow<'_, str>>| {
            let class = class as usize;
            classes.get_mut(class)?.1 += 1;
            let state = state.and_then(|state| state.trim().parse().ok()).unwrap_or_default();
            Some(Piece { id, class, at: Location { x, y, z: f64::from(z) / PARTS }, rotation, state })
        };
        let furni = reader.all(piece).await?;
        let colours = read_colours(&mut reader).await.unwrap_or_default();
        let (has_room_layout, has_room_settings, has_group) = extra
            .and_then(|raw| postcard::from_bytes::<PackedExtra>(raw).ok())
            .map_or((false, false, false), |w| {
                (w.room_layout.as_ref().is_some_and(|l| l.full_room), w.room_settings.is_some(), w.group.is_some())
            });
        Some(Self { classes, furni, walls, colours, has_room_layout, has_room_settings, has_group })
    }

    #[cfg(test)]
    pub fn of(preset: &Preset) -> Self {
        let packed = pack_now(preset);
        crate::script::tests::finish(|hand| async move { Self::unpack(&hand, &packed).await }).unwrap()
    }

    pub fn size(&self) -> (i32, i32) {
        let end = |of: fn(&Location) -> i32| self.furni.iter().map(|furni| of(&furni.at) + 1).max().unwrap_or(0);
        (end(|at| at.x), end(|at| at.y))
    }
}

/// Reads what is packed one after another, and lets the client go on now and then.
struct Reader<'a> {
    hand: &'a Hand,
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn next<T: Deserialize<'a>>(&mut self) -> Option<T> {
        let (found, rest) = postcard::take_from_bytes(self.rest).ok()?;
        self.rest = rest;
        Some(found)
    }

    async fn all<T: Deserialize<'a>, R>(&mut self, mut turn: impl FnMut(T) -> Option<R>) -> Option<Vec<R>> {
        let count: usize = self.next()?;
        let mut found = Vec::new();
        for index in 0..count {
            if index % AT_ONCE == AT_ONCE - 1 {
                self.hand.rest().await;
            }
            found.push(turn(self.next()?)?);
        }
        Some(found)
    }

    async fn skip_all<T: Deserialize<'a>>(&mut self) -> Option<()> {
        let count: usize = self.next()?;
        for index in 0..count {
            if index % AT_ONCE == AT_ONCE - 1 {
                self.hand.rest().await;
            }
            let _: T = self.next()?;
        }
        Some(())
    }
}

type SkipLists<'a> = (Vec<i32>, Vec<i32>, Vec<i32>, Vec<i32>, Vec<i32>, Vec<Cow<'a, str>>);
type SkipExtras<'a> = (Option<i32>, Option<i32>, Option<bool>, Option<bool>, Option<Cow<'a, str>>);
type SkipBoxed<'a> = (i32, Cow<'a, str>, SkipLists<'a>, SkipExtras<'a>);
type SkipPose<'a> = (i32, i32, Option<(i32, i32)>, Option<i32>, Option<i32>, Option<Cow<'a, str>>);

async fn read_colours<'a>(reader: &mut Reader<'a>) -> Option<HashMap<i32, [u8; 3]>> {
    for _ in 0..6 {
        reader.skip_all::<SkipBoxed<'a>>().await?;
    }
    reader.skip_all::<(Cow<'a, str>, Cow<'a, str>)>().await?;
    reader.skip_all::<SkipPose<'a>>().await?;
    reader.skip_all::<(i32, [Cow<'a, str>; 4])>().await?;
    let count: usize = reader.next()?;
    let mut colours = HashMap::with_capacity(count.min(4_096));
    for index in 0..count {
        if index % AT_ONCE == AT_ONCE - 1 {
            reader.hand.rest().await;
        }
        let (id, [r, g, b]): (i32, [Cow<'a, str>; 3]) = reader.next()?;
        if let (Ok(r), Ok(g), Ok(b)) = (r.trim().parse::<u8>(), g.trim().parse::<u8>(), b.trim().parse::<u8>()) {
            colours.insert(id, [r, g, b]);
        }
    }
    Some(colours)
}

pub async fn unpack(hand: &Hand, bytes: &[u8]) -> Option<Preset> {
    let (bytes, walls, origin, extra_bytes) = parted(bytes)?;
    let mut reader = Reader { hand, rest: bytes };
    let classes: Vec<String> = reader.next()?;
    let mut counts: HashMap<u32, usize> = HashMap::new();
    let furni = reader.all(|(id, class, x, y, z, rotation, state): PackedFurni<String>| {
        let class_name = classes.get(class as usize)?.clone();
        let count = counts.entry(class).or_default();
        let name = format!("{class_name}[{count}]");
        *count += 1;
        Some(PresetFurni {
            id,
            name,
            class_name,
            location: Location { x, y, z: f64::from(z) / PARTS },
            rotation,
            state,
            variables: BTreeMap::new(),
        })
    });
    let mut furni = furni.await?;
    let mut wired = Wireds::default();
    for kind in WiredKind::ALL {
        *wired.of_mut(kind) = reader.all(|one| Some(unboxed(one))).await?;
    }
    wired.variables_map = reader.next()?;
    let binding = |(furni_id, wired_id, location, rotation, altitude, state): Pose| {
        let location = location.map(|(x, y)| Spot { x, y });
        Some(Binding { furni_id, wired_id, location, rotation, altitude, state })
    };
    let bindings = reader.all(binding).await?;
    let background = |(furni_id, [image_url, offset_x, offset_y, offset_z]): (i32, [String; 4])| {
        Some(AdsBackground { furni_id, image_url, offset_x, offset_y, offset_z })
    };
    let ads_backgrounds = reader.all(background).await?;
    let recolorables =
        reader.all(|(furni_id, [red, green, blue]): (i32, [String; 3])| Some(Recolorable { furni_id, red, green, blue })).await?;
    let dialogs = if reader.rest.is_empty() {
        Vec::new()
    } else {
        reader.all(|(furni_id, settings): (i32, Vec<u8>)| Some(Dialog { furni_id, settings })).await?
    };
    let labels = if reader.rest.is_empty() {
        Vec::new()
    } else {
        reader.all(|(furni_id, label): (i32, Label)| Some(Labelled { furni_id, label })).await?
    };
    let extra: PackedExtra = extra_bytes
        .and_then(|raw| postcard::from_bytes(raw).ok())
        .unwrap_or_default();
    if !extra.furni_variables.is_empty() {
        let mut by_id: HashMap<i32, BTreeMap<String, i32>> = extra.furni_variables.into_iter().collect();
        for item in &mut furni {
            if let Some(vars) = by_id.remove(&item.id) {
                item.variables = vars;
            }
        }
    }
    if !extra.server_defaults.is_empty() {
        let defaults: HashSet<i32> = extra.server_defaults.into_iter().collect();
        for kind in WiredKind::ALL {
            for item in wired.of_mut(kind) {
                item.server_default = defaults.contains(&item.wired_id);
            }
        }
    }
    let mut preset = Preset {
        furni,
        wired,
        bindings,
        ads_backgrounds,
        recolorables,
        dialogs,
        labels,
        walls,
        origin,
        room_layout: extra.room_layout.map(RoomLayoutInfo::from),
        room_settings: extra.room_settings.map(RoomSettingsInfo::from),
        group: extra.group.map(GroupInfo::from),
        source_group_id: extra.source_group_id,
        hotel: extra.hotel,
        furni_id_links: extra.furni_id_links,
        specials: extra
            .specials
            .into_iter()
            .map(|(furni_id, data)| SpecialEntry { furni_id, data: SpecialData::from(data) })
            .collect(),
    };
    // Repair mojibake even for presets that were packed by an older plugin version before label/special repair existed.
    preset.repair_texts();
    Some(preset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::tests::read_now;

    #[test]
    fn the_trailer_survives_compact_pack_round_trip() {
        let json = r##"{
            "srcAnchorFloorHeight": 1.0,
            "sourceGroupId": 55,
            "hotel": "fr",
            "furni": [
                {"id": 1, "name": "chair[0]", "className": "chair", "location": {"x": 0, "y": 0, "z": 1.5}, "rotation": 2, "variables": {"hp": 100}, "special": {"type": "recolor", "rgb": "#525252"}},
                {"id": 2, "name": "wf_var_furni[0]", "className": "wf_var_furni", "location": {"x": 1, "y": 0, "z": 1.0}, "rotation": 0}
            ],
            "wired": {
                "variables": [{"wiredId": 2, "config": "hp", "variableId": "44", "serverDefault": true}],
                "variables_map": {"hp": "44"}
            },
            "roomSettings": {"name": "Arena", "maxVisitors": 50},
            "group": {"name": "Guild", "badgeCode": "b01014"},
            "furniIdLinks": {"hp": {"900": 1}}
        }"##;
        let preset = read_now(json).unwrap();
        let bytes = pack_now(&preset);
        let unpacked = crate::script::tests::finish(|hand| async move { unpack(&hand, &bytes).await }).unwrap();
        assert_eq!(unpacked, preset);
        let model = Model::of(&preset);
        assert!(model.has_room_settings && model.has_group && !model.has_room_layout);
        assert_eq!(model.colours.get(&1), Some(&[0x52, 0x52, 0x52]));
    }

    #[test]
    fn unpack_repairs_legacy_mojibake_in_labels_and_specials() {
        let mut legacy = Preset::default();
        legacy.labels.push(Labelled {
            furni_id: 1094,
            label: Label {
                text: "Â¥ CafÃ© crÃ¨me Â¥\rgarÃ§on, menu Ã\u{00A0} midi".into(),
                colour: 8_416_562,
                visibility: 0,
                always_open: true,
            },
        });
        legacy.specials.push(SpecialEntry {
            furni_id: 57,
            data: SpecialData::Chest(crate::special::ChestSpec {
                chest_name: "Coffre dorÃ©".into(),
                chest_desc: "Fragile. Ã\u{0080} garder".into(),
                ..Default::default()
            }),
        });
        legacy.specials.push(SpecialEntry {
            furni_id: 58,
            data: SpecialData::Link(crate::special::LinkSpec {
                network_id: "0".into(),
                network_name: "RÃ©seau du jardin".into(),
                receive_local: true,
            }),
        });
        let bytes = pack_now(&legacy);
        let unpacked = crate::script::tests::finish(|hand| async move { unpack(&hand, &bytes).await }).unwrap();
        assert_eq!(unpacked.labels[0].label.text, "¥ Café crème ¥\rgarçon, menu à midi");
        match &unpacked.specials[0].data {
            SpecialData::Chest(spec) => {
                assert_eq!(spec.chest_name, "Coffre doré");
                assert_eq!(spec.chest_desc, "Fragile. À garder");
            }
            other => panic!("expected chest, got {other:?}"),
        }
        match &unpacked.specials[1].data {
            SpecialData::Link(spec) => assert_eq!(spec.network_name, "Réseau du jardin"),
            other => panic!("expected link, got {other:?}"),
        }
    }
}
