//! Room floorplan (`roomLayout`), room settings (`roomSettings`), group (`group`),
//! and group ID remapping inside wired boxes (`WiredGroups`).

use std::collections::HashMap;

use plugins::packets::Fields;
use plugins::prelude::*;
use serde::{Deserialize, Serialize};

use crate::look::RoomLook;
use crate::special::{AreaHideSpec, ChestSpec, LiveAreaHide, StuffSpecial, parse_stuff_data};

const THUMBNAIL_BIT: i32 = 1;
const GROUP_BIT: i32 = 2;
const ROOM_AD_BIT: i32 = 4;
const SHOW_OWNER_BIT: i32 = 8;
const ALLOW_PETS_BIT: i32 = 16;

/// Room door location and direction inside `roomLayout`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DoorInfo {
    pub x: i32,
    pub y: i32,
    pub dir: i32,
}

/// Room floorplan layout as written by G-Presets (`roomLayout`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RoomLayoutInfo {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_name: Option<String>,
    pub floorplan_width: i32,
    pub floorplan_height: i32,
    pub scale: i32,
    pub wall_height: i32,
    pub floorplan: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub door: Option<DoorInfo>,
    pub wall_thickness: i32,
    pub floor_thickness: i32,
    pub walls_hidden: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub floorplan_signature: Option<String>,
    pub full_room: bool,
}

impl RoomLayoutInfo {
    /// Normalizes a floorplan map string to `\r`-separated rows with a trailing `\r`.
    pub fn normalized_map(&self) -> Option<String> {
        let cleaned = self.floorplan.replace("\r\n", "\r").replace('\n', "\r");
        let rows: Vec<&str> = cleaned.split('\r').filter(|row| !row.is_empty()).collect();
        if rows.is_empty() || rows.len() > 64 {
            return None;
        }
        let width = rows[0].len();
        if !(1..=64).contains(&width) || !rows.iter().all(|row| row.len() == width) {
            return None;
        }
        let mut out = String::with_capacity((width + 1) * rows.len());
        for row in rows {
            for ch in row.bytes() {
                let lower = ch.to_ascii_lowercase();
                if lower != b'x' && !(lower as char).is_digit(36) {
                    return None;
                }
                out.push(lower as char);
            }
            out.push('\r');
        }
        Some(out)
    }

    /// Sends `UpdateFloorProperties` for this floorplan. Requires the player to be the room owner.
    pub fn send_update(&self, fallback_door: DoorInfo) -> Result<(), String> {
        let map = self.normalized_map().ok_or("The saved floorplan is invalid.")?;
        let door = self.door.unwrap_or(fallback_door);
        let dir = door.dir.rem_euclid(8);
        let wall_thick = self.wall_thickness.clamp(-2, 1);
        let floor_thick = self.floor_thickness.clamp(-2, 1);
        if self.wall_height >= 0 {
            Outgoing::UpdateFloorProperties.send((map.as_str(), door.x, door.y, dir, wall_thick, floor_thick, self.wall_height));
        } else {
            Outgoing::UpdateFloorProperties.send((map.as_str(), door.x, door.y, dir, wall_thick, floor_thick));
        }
        Ok(())
    }

    /// Compares two floorplan maps ignoring trailing `x` margins and casing.
    pub fn same_map(&self, other: &str) -> bool {
        fn trim_rows(map: &str) -> Vec<String> {
            let mut rows: Vec<String> = map
                .replace("\r\n", "\r")
                .replace('\n', "\r")
                .split('\r')
                .map(|row| row.trim_end_matches(['x', 'X']).to_ascii_lowercase())
                .collect();
            while rows.last().is_some_and(String::is_empty) {
                rows.pop();
            }
            rows
        }
        trim_rows(&self.floorplan) == trim_rows(other)
    }

    /// Compares tile map, door, thicknesses and wall height against the live room state.
    pub fn same_live_layout(&self, live: &RoomLiveState) -> bool {
        if live.map.is_empty() || !self.same_map(&live.map) {
            return false;
        }
        if let (Some(want), Some(now)) = (self.door, live.door)
            && want != now
        {
            return false;
        }
        if self.wall_thickness.clamp(-2, 1) != live.wall_thickness.clamp(-2, 1)
            || self.floor_thickness.clamp(-2, 1) != live.floor_thickness.clamp(-2, 1)
        {
            return false;
        }
        self.wall_height < 0 || self.wall_height == live.wall_height
    }

    /// Checks tile-for-tile that a `RoomLook` floor matches this layout's parsed heightmap.
    pub fn matches_look(&self, look: &RoomLook) -> bool {
        let Some(map) = self.normalized_map() else { return false };
        let rows: Vec<&str> = map.split('\r').filter(|row| !row.is_empty()).collect();
        let width = rows.first().map_or(0, |row| row.len()) as i32;
        let length = rows.len() as i32;
        let max_x = width.max(look.width);
        let max_y = length.max(look.length);
        for y in 0..max_y {
            let row = rows.get(y as usize).copied();
            for x in 0..max_x {
                let expected = row
                    .and_then(|r| r.as_bytes().get(x as usize).copied())
                    .and_then(|byte| match byte {
                        b'x' | b'X' => None,
                        other => (other as char).to_digit(36).map(|d| d as i32),
                    });
                if look.height(x, y) != expected {
                    return false;
                }
            }
        }
        true
    }
}

/// Room settings as written by G-Presets (`roomSettings`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RoomSettingsInfo {
    pub name: String,
    pub description: String,
    pub door_mode: i32,
    pub category_id: i32,
    pub max_visitors: i32,
    pub tags: Vec<String>,
    pub trade_mode: i32,
    pub allow_pets: bool,
    pub allow_pets_eat: bool,
    pub allow_walk_through: bool,
    pub hide_walls: bool,
    pub wall_thickness: i32,
    pub floor_thickness: i32,
    pub chat_flood_sensitivity: i32,
    pub leave_on_door_tile: bool,
    pub idle_sleep_enabled: bool,
    pub idle_sleep_seconds: i32,
    pub idle_kick_enabled: bool,
    pub idle_kick_seconds: i32,
    pub mute_all_pets: bool,
    pub who_can_mute: i32,
    pub who_can_kick: i32,
    pub who_can_ban: i32,
    #[serde(skip_serializing_if = "is_false")]
    pub partial: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

impl RoomSettingsInfo {
    /// Parses `Incoming::RoomSettingsData` (protocol 147 exact layout).
    pub fn parse_settings_data(mut fields: Fields) -> Option<(i32, Self)> {
        let (room_id, name, description) = fields.take::<(i32, String, String)>()?;
        let (door_mode, category_id, max_visitors, _max_limit) = fields.take::<(i32, i32, i32, i32)>()?;
        let tags = fields.take::<Vec<String>>()?;
        let trade_mode = fields.take::<i32>()?;
        let (pets, eat, walk, hide) = fields.take::<(i32, i32, i32, i32)>()?;
        let (wall_thickness, floor_thickness, chat_flood_sensitivity) = fields.take::<(i32, i32, i32)>()?;
        let (leave_on_door_tile, idle_sleep_enabled, idle_sleep_seconds) = fields.take::<(bool, bool, i32)>()?;
        let (idle_kick_enabled, idle_kick_seconds, mute_all_pets) = fields.take::<(bool, i32, bool)>()?;
        let (who_can_mute, who_can_kick, who_can_ban) = fields.take::<(i32, i32, i32)>()?;
        Some((
            room_id,
            Self {
                name,
                description,
                door_mode,
                category_id,
                max_visitors,
                tags,
                trade_mode,
                allow_pets: pets == 1,
                allow_pets_eat: eat == 1,
                allow_walk_through: walk == 1,
                hide_walls: hide == 1,
                wall_thickness,
                floor_thickness,
                chat_flood_sensitivity,
                leave_on_door_tile,
                idle_sleep_enabled,
                idle_sleep_seconds,
                idle_kick_enabled,
                idle_kick_seconds,
                mute_all_pets,
                who_can_mute,
                who_can_kick,
                who_can_ban,
                partial: false,
            },
        ))
    }

    /// Merges the public fields of a `partial` snapshot onto a full live `RoomSettingsInfo`,
    /// preserving target-room moderation, idle, thickness, and walkthrough settings.
    pub fn merged_onto(&self, live: &Self) -> Self {
        if !self.partial {
            return self.clone();
        }
        Self {
            name: if self.name.is_empty() { live.name.clone() } else { self.name.clone() },
            description: self.description.clone(),
            door_mode: self.door_mode,
            category_id: if self.category_id > 0 { self.category_id } else { live.category_id },
            max_visitors: if self.max_visitors >= 10 { self.max_visitors } else { live.max_visitors },
            tags: self.tags.clone(),
            trade_mode: self.trade_mode,
            allow_pets: self.allow_pets,
            partial: false,
            ..live.clone()
        }
    }

    /// Sends `Outgoing::SaveRoomSettings` for the given room.
    /// Passwords are never stored or sent; if `door_mode == 2` (password), defaults safely to
    /// Doorbell (`1`) rather than Open (`0`) so a restricted room is never accidentally opened.
    pub fn send_save(&self, room_id: i32) {
        let door = if self.door_mode == 2 { 1 } else { self.door_mode };
        let tags: Vec<String> = self.tags.iter().filter(|tag| !tag.is_empty()).take(2).cloned().collect();
        let head = (
            room_id,
            self.name.as_str(),
            self.description.as_str(),
            door,
            "",
            self.max_visitors.max(10),
            self.category_id,
            tags,
        );
        let flags = (self.trade_mode, self.allow_pets, self.allow_pets_eat, self.allow_walk_through, self.hide_walls);
        let mod_part = (
            self.wall_thickness.clamp(-2, 1),
            self.floor_thickness.clamp(-2, 1),
            self.who_can_mute,
            self.who_can_kick,
            self.who_can_ban,
            self.chat_flood_sensitivity,
        );
        let idle = (
            self.leave_on_door_tile,
            self.idle_sleep_enabled,
            self.idle_sleep_seconds,
            self.idle_kick_enabled,
            self.idle_kick_seconds,
            self.mute_all_pets,
        );
        Outgoing::SaveRoomSettings.send((head, flags, mod_part, idle));
    }
}

/// Group metadata as written by G-Presets (`group`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GroupInfo {
    pub name: String,
    pub description: String,
    pub color1: i32,
    pub color2: i32,
    #[serde(rename = "type")]
    pub group_type: i32,
    pub rights: i32,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<[i32; 3]>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub badge_code: String,
    pub private_invitations: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub partial: bool,
}

impl GroupInfo {
    /// Parses `Incoming::GuildEditInfo` (owner view, full settings and badge parts).
    pub fn parse_guild_edit_info(mut fields: Fields) -> Option<(i32, bool, Self)> {
        let room_count = fields.take::<i32>()?.max(0);
        for _ in 0..room_count {
            let _ = fields.take::<(i32, String, bool)>()?;
        }
        let (is_owner, group_id, name, description, _base_room) = fields.take::<(bool, i32, String, String, i32)>()?;
        let (color1, color2, group_type, rights, _locked, _url) = fields.take::<(i32, i32, i32, i32, bool, String)>()?;
        let part_count = fields.take::<i32>()?.max(0) as usize;
        let mut parts = Vec::with_capacity(part_count.min(64));
        for _ in 0..part_count {
            let (id, color, pos) = fields.take::<(i32, i32, i32)>()?;
            parts.push([id, color, pos]);
        }
        let badge_code = fields.take::<String>()?;
        Some((
            group_id,
            is_owner,
            Self {
                name,
                description,
                color1,
                color2,
                group_type,
                rights,
                parts,
                badge_code,
                private_invitations: false,
                partial: false,
            },
        ))
    }

    /// Parses `Incoming::GroupDetails` (public fallback when the player does not own the group).
    pub fn parse_group_details(mut fields: Fields) -> Option<(i32, bool, Self)> {
        let (group_id, _is_guild, group_type, name, description, badge_code) =
            fields.take::<(i32, bool, i32, String, String, String)>()?;
        let (_room_id, _room_name, _status, _members, _fav, _date) =
            fields.take::<(i32, String, i32, i32, bool, String)>()?;
        let (is_owner, _is_admin, _owner_name, _open, members_decorate) =
            fields.take::<(bool, bool, String, bool, bool)>()?;
        let parts = parse_badge_code(&badge_code);
        Some((
            group_id,
            is_owner,
            Self {
                name,
                description,
                color1: 0,
                color2: 0,
                group_type,
                rights: i32::from(!members_decorate),
                parts,
                badge_code,
                private_invitations: false,
                partial: true,
            },
        ))
    }

    /// Flattens badge parts into the `Vec<i32>` expected by `UpdateGuildBadge`.
    pub fn badge_ints(&self) -> Vec<i32> {
        let parts = if self.parts.is_empty() && !self.badge_code.is_empty() {
            parse_badge_code(&self.badge_code)
        } else {
            self.parts.clone()
        };
        parts.into_iter().flat_map(|triple| triple.into_iter()).collect()
    }
}

/// Parses a Habbo badge code string (`([bs])(\d{2})(\d{2})(\d)`, e.g. `b05114s02064`) into `[part_id, color_id, position]`.
pub fn parse_badge_code(code: &str) -> Vec<[i32; 3]> {
    let bytes = code.as_bytes();
    let mut parts = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let kind = bytes[i];
        if kind != b'b' && kind != b's' && kind != b'B' && kind != b'S' {
            i += 1;
            continue;
        }
        i += 1;
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        let digits = &code[start..i];
        if digits.len() == 5 {
            if let (Ok(id), Ok(color), Ok(pos)) = (digits[0..2].parse(), digits[2..4].parse(), digits[4..5].parse()) {
                parts.push([id, color, pos]);
            }
        } else if digits.len() == 6 {
            // Some extended symbols use 3-digit part IDs.
            if let (Ok(id), Ok(color), Ok(pos)) = (digits[0..3].parse(), digits[3..5].parse(), digits[5..6].parse()) {
                parts.push([id, color, pos]);
            }
        }
    }
    parts
}

/// Public room info parsed from `Incoming::GetGuestRoomResult` (for `sourceGroupId` and partial `roomSettings`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuestRoomSnapshot {
    pub room_id: i32,
    pub group_id: Option<i32>,
    pub partial_settings: RoomSettingsInfo,
}

pub fn parse_guest_room_result(mut fields: Fields) -> Option<GuestRoomSnapshot> {
    let _enter = fields.take::<bool>()?;
    let (room_id, name, _owner_id, _owner_name, door_mode) = fields.take::<(i32, String, i32, String, i32)>()?;
    let (_users, max_visitors, description, trade_mode, _score, _ranking, category_id) =
        fields.take::<(i32, i32, String, i32, i32, i32, i32)>()?;
    let tags = fields.take::<Vec<String>>()?;
    let bits = fields.take::<i32>()?;
    if bits & THUMBNAIL_BIT != 0 {
        let _ = fields.take::<String>()?;
    }
    let group_id = if bits & GROUP_BIT != 0 {
        let (gid, _gname, _gbadge) = fields.take::<(i32, String, String)>()?;
        (gid > 0).then_some(gid)
    } else {
        None
    };
    if bits & ROOM_AD_BIT != 0 {
        let _ = fields.take::<(String, String, i32)>()?;
    }
    let _show_owner = bits & SHOW_OWNER_BIT != 0;
    let allow_pets = bits & ALLOW_PETS_BIT != 0;
    Some(GuestRoomSnapshot {
        room_id,
        group_id,
        partial_settings: RoomSettingsInfo {
            name,
            description,
            door_mode,
            category_id,
            max_visitors,
            tags,
            trade_mode,
            allow_pets,
            partial: true,
            ..RoomSettingsInfo::default()
        },
    })
}

/// Live room layout, Area Hide, and chest state observed from room packets (`FloorHeightMap`,
/// `AreaHide`, `RoomEntryTile`, `RoomVisualizationSettings`, `GetGuestRoomResult`, `Objects`,
/// `ObjectAdd`, `ObjectUpdate`, `ObjectDataUpdate`, `ObjectRemove`).
#[derive(Debug, Clone, Default)]
pub struct RoomLiveState {
    pub map: String,
    pub small: bool,
    pub wall_height: i32,
    pub door: Option<DoorInfo>,
    pub walls_hidden: bool,
    pub wall_thickness: i32,
    pub floor_thickness: i32,
    pub group_id: Option<i32>,
    pub area_hides: Vec<LiveAreaHide>,
    pub area_hide_data: HashMap<i32, AreaHideSpec>,
    pub chests: HashMap<i32, ChestSpec>,
    pub model_name: Option<String>,
}

impl RoomLiveState {
    pub fn enter(&mut self, model_name: String) {
        *self = Self { model_name: Some(model_name), wall_height: -1, ..Self::default() };
    }

    pub fn hear_floor_map(&mut self, mut fields: Fields) {
        let Some((small, wall_height, map)) = fields.take::<(bool, i32, String)>() else { return };
        self.small = small;
        self.wall_height = wall_height;
        self.map = map;
        self.area_hides.clear();
        if let Some(count) = fields.take::<i32>() {
            for _ in 0..count.clamp(0, 512) {
                let Some((furni_id, on, root_x, root_y, width, length, invert)) = fields.take() else { break };
                self.area_hides.push(LiveAreaHide { furni_id, on, root_x, root_y, width, length, invert });
            }
        }
    }

    /// Updates live Area Hide state from `Incoming::AreaHide`.
    pub fn hear_area_hide(&mut self, mut fields: Fields) {
        let Some((furni_id, on, root_x, root_y, width, length, invert)) = fields.take() else { return };
        let updated = LiveAreaHide { furni_id, on, root_x, root_y, width, length, invert };
        if let Some(slot) = self.area_hides.iter_mut().find(|entry| entry.furni_id == furni_id) {
            *slot = updated;
        } else {
            self.area_hides.push(updated);
        }
        if let Some(spec) = self.area_hide_data.get_mut(&furni_id) {
            spec.on = on;
            spec.root_x = root_x;
            spec.root_y = root_y;
            spec.width = width;
            spec.length = length;
            spec.invert = invert;
        }
    }

    fn record_special(&mut self, furni_id: i32, special: StuffSpecial) {
        match special {
            StuffSpecial::None => {}
            StuffSpecial::Chest(spec) => {
                self.chests.insert(furni_id, spec);
            }
            StuffSpecial::AreaHide(spec) => {
                self.area_hide_data.insert(furni_id, spec);
            }
        }
    }

    fn parse_one_floor_object(&mut self, fields: &mut Fields, with_owner_name: bool) -> Option<()> {
        let (id, type_id, _x, _y, _dir) = fields.take::<(i32, i32, i32, i32, i32)>()?;
        let (_z, _size_z, _extra) = fields.take::<(String, String, i32)>()?;
        let special = parse_stuff_data(fields)?;
        let (_expiry, _usage, _owner) = fields.take::<(i32, i32, i32)>()?;
        if type_id < 0 {
            let _ = fields.take::<String>()?;
        }
        if with_owner_name {
            let _ = fields.take::<String>()?;
        }
        self.record_special(id, special);
        Some(())
    }

    /// Captures live chest `MapData` and Area Hide `IntArray` values from `Incoming::Objects`.
    pub fn hear_objects(&mut self, mut fields: Fields) {
        self.chests.clear();
        self.area_hide_data.clear();
        let Some(owner_count) = fields.take::<i32>() else { return };
        for _ in 0..owner_count.clamp(0, 4096) {
            if fields.take::<(i32, String)>().is_none() {
                return;
            }
        }
        let Some(count) = fields.take::<i32>() else { return };
        for _ in 0..count.clamp(0, 16_384) {
            if self.parse_one_floor_object(&mut fields, false).is_none() {
                break;
            }
        }
    }

    pub fn hear_object_added(&mut self, mut fields: Fields) {
        let _ = self.parse_one_floor_object(&mut fields, true);
    }

    pub fn hear_object_updated(&mut self, mut fields: Fields) {
        let _ = self.parse_one_floor_object(&mut fields, false);
    }

    pub fn hear_object_data_update(&mut self, mut fields: Fields) {
        let Some(id_str) = fields.take::<String>() else { return };
        let Ok(id) = id_str.trim().parse::<i32>() else { return };
        if let Some(special) = parse_stuff_data(&mut fields) {
            self.record_special(id, special);
        }
    }

    pub fn hear_object_removed(&mut self, mut fields: Fields) {
        let Some(id_str) = fields.take::<String>() else { return };
        let Ok(id) = id_str.trim().parse::<i32>() else { return };
        self.chests.remove(&id);
        self.area_hide_data.remove(&id);
        self.area_hides.retain(|entry| entry.furni_id != id);
    }

    pub fn hear_entry_tile(&mut self, mut fields: Fields) {
        if let Some((x, y, dir)) = fields.take::<(i32, i32, i32)>() {
            self.door = Some(DoorInfo { x, y, dir });
        }
    }

    pub fn hear_visualization(&mut self, mut fields: Fields) {
        if let Some((walls_hidden, wall_thickness, floor_thickness)) = fields.take() {
            self.walls_hidden = walls_hidden;
            self.wall_thickness = wall_thickness;
            self.floor_thickness = floor_thickness;
        }
    }

    pub fn to_layout_info(&self, width: i32, length: i32, full_room: bool) -> Option<RoomLayoutInfo> {
        if self.map.is_empty() {
            return None;
        }
        Some(RoomLayoutInfo {
            model_name: self.model_name.clone(),
            floorplan_width: width,
            floorplan_height: length,
            scale: if self.small { 32 } else { 64 },
            wall_height: self.wall_height,
            floorplan: self.map.clone(),
            door: self.door,
            wall_thickness: self.wall_thickness,
            floor_thickness: self.floor_thickness,
            walls_hidden: self.walls_hidden,
            floorplan_signature: None,
            full_room,
        })
    }
}

/// Wired classes that store the group ID in `options[0]`.
const GROUP_IN_OPTIONS: [&str; 2] = ["wf_act_invite_group", "wf_act_remove_group"];

/// Wired classes that store the group ID in `config`.
const GROUP_IN_CONFIG: [&str; 5] = [
    "wf_trg_group_membership",
    "wf_cnd_actor_in_group",
    "wf_cnd_not_in_group",
    "test_cnd_not_in_group",
    "wf_slc_users_group",
];

/// Remaps `source_group_id` to the current room's group inside group-referencing wired boxes.
/// Options-based effects use `target_group`,
/// while string-based group boxes clear `config` to `""` (current room group) when targeting `source_group`.
pub fn remap_wired_group(class: &str, options: &mut [i32], config: &mut String, source_group: i32, target_group: i32) -> bool {
    if source_group <= 0 {
        return false;
    }
    if GROUP_IN_OPTIONS.contains(&class) {
        if target_group <= 0 || source_group == target_group {
            return false;
        }
        if let Some(first) = options.first_mut()
            && *first == source_group
        {
            *first = target_group;
            return true;
        }
        return false;
    }
    if GROUP_IN_CONFIG.contains(&class) {
        let old = source_group.to_string();
        if config.trim() == old {
            config.clear();
            return true;
        }
        if target_group > 0 && source_group != target_group {
            let new = target_group.to_string();
            // Handle delimited config tokens cleanly without touching substrings of larger numbers.
            let replaced = replace_exact_number_token(config, &old, &new);
            if replaced != *config {
                *config = replaced;
                return true;
            }
        }
    }
    false
}

fn replace_exact_number_token(text: &str, old: &str, new: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut token = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            token.push(ch);
        } else {
            if !token.is_empty() {
                out.push_str(if token == old { new } else { &token });
                token.clear();
            }
            out.push(ch);
        }
    }
    if !token.is_empty() {
        out.push_str(if token == old { new } else { &token });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_code_parses_standard_and_extended_parts() {
        assert_eq!(parse_badge_code("b05114s02064"), vec![[5, 11, 4], [2, 6, 4]]);
        assert_eq!(parse_badge_code("b12034s104020"), vec![[12, 3, 4], [104, 2, 0]]);
        assert!(parse_badge_code("").is_empty());
    }

    #[test]
    fn wired_group_remaps_options_and_config_safely() {
        let mut opts = vec![42, 1];
        let mut cfg = String::new();
        assert!(remap_wired_group("wf_act_invite_group", &mut opts, &mut cfg, 42, 99));
        assert_eq!(opts, vec![99, 1]);

        let mut opts = vec![];
        let mut cfg = "42".to_owned();
        assert!(remap_wired_group("wf_cnd_actor_in_group", &mut opts, &mut cfg, 42, 99));
        assert_eq!(cfg, "");

        let mut cfg = "1420;42".to_owned();
        assert!(remap_wired_group("wf_slc_users_group", &mut opts, &mut cfg, 42, 99));
        assert_eq!(cfg, "1420;99");
    }

    #[test]
    fn floorplan_validation_and_comparison_ignore_trailing_holes() {
        let layout = RoomLayoutInfo { floorplan: "xxx00\r0000x\rxxxxx\r".into(), ..RoomLayoutInfo::default() };
        assert!(layout.normalized_map().is_some());
        assert!(layout.same_map("xxx00\r0000\r"));
        assert!(!layout.same_map("00000\r0000\r"));
    }
}
