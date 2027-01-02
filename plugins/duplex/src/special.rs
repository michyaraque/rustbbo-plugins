//! The special furni: Area Hide, Chests, Wired Link networks,
//! plus wire/JSON conversion helpers for recolorables and Base64 wired UI payloads.

use std::collections::BTreeMap;

use plugins::packets::Fields;
use plugins::prelude::*;
use serde::{Deserialize, Serialize};

pub const AREA_HIDE_CLASS: &str = "conf_area_hide";
pub const NO_LINK_NETWORK: &str = "0";

/// Area Hide configuration stored on `conf_area_hide` furni.
/// `root_x` and `root_y` are stored relative to the preset origin (like furni coordinates).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AreaHideSpec {
    pub on: bool,
    pub root_x: i32,
    pub root_y: i32,
    pub width: i32,
    pub length: i32,
    pub invisible: bool,
    pub wall_items: bool,
    pub invert: bool,
}

impl AreaHideSpec {
    /// Reads Area Hide data from `conf_area_hide` `IntArray` stuff data (`[on, x, y, w, l, invis, wall, invert]`).
    pub fn from_ints(ints: &[i32]) -> Option<Self> {
        if ints.len() < 8 {
            return None;
        }
        Some(Self {
            on: ints[0] != 0,
            root_x: ints[1],
            root_y: ints[2],
            width: ints[3],
            length: ints[4],
            invisible: ints[5] == 1,
            wall_items: ints[6] == 1,
            invert: ints[7] == 1,
        })
    }
}

/// Chest configuration captured from a chest furni's map data and restored via
/// `SetChestPreferences` and `SetChestOptions`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChestSpec {
    pub chest_name: String,
    pub chest_desc: String,
    pub everyone_can_open: String,
    pub everyone_can_donate: String,
    pub state_control_mode: String,
    pub preview_mode: String,
    pub preview_amount: String,
    pub is_wired_enabled: String,
    pub locked: String,
    pub auto_lock: String,
    pub capacity: String,
}

impl ChestSpec {
    /// Reads chest preferences and options from `Wired.furni_values` map entries.
    pub fn from_furni_values(values: &[FurniValue]) -> Option<Self> {
        let pairs: Vec<(&str, &str)> = values.iter().map(|entry| (entry.name.as_str(), entry.value.as_str())).collect();
        Self::from_str_pairs(&pairs)
    }

    /// Reads chest preferences and options from `StuffData::Map` key-value pairs.
    pub fn from_map_pairs(pairs: &[(String, String)]) -> Option<Self> {
        let refs: Vec<(&str, &str)> = pairs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        Self::from_str_pairs(&refs)
    }

    fn from_str_pairs(pairs: &[(&str, &str)]) -> Option<Self> {
        let map: BTreeMap<&str, &str> = pairs.iter().copied().collect();
        let has_chest_keys = map.contains_key("chest_name")
            || map.contains_key("everyone_can_open")
            || map.contains_key("is_wired_enabled")
            || map.contains_key("auto_lock");
        if !has_chest_keys {
            return None;
        }
        let get = |key: &str| map.get(key).copied().unwrap_or_default().to_owned();
        Some(Self {
            chest_name: get("chest_name"),
            chest_desc: get("chest_desc"),
            everyone_can_open: get("everyone_can_open"),
            everyone_can_donate: get("everyone_can_donate"),
            state_control_mode: get("state_control_mode"),
            preview_mode: get("preview_mode"),
            preview_amount: get("preview_amount"),
            is_wired_enabled: get("is_wired_enabled"),
            locked: get("locked"),
            auto_lock: get("auto_lock"),
            capacity: get("capacity"),
        })
    }

    pub fn has_preferences(&self) -> bool {
        !self.chest_name.is_empty()
            || !self.chest_desc.is_empty()
            || !self.everyone_can_open.is_empty()
            || !self.everyone_can_donate.is_empty()
            || !self.state_control_mode.is_empty()
            || !self.preview_mode.is_empty()
            || !self.preview_amount.is_empty()
            || !self.is_wired_enabled.is_empty()
    }

    pub fn has_options(&self) -> bool {
        !self.locked.is_empty() || !self.auto_lock.is_empty() || !self.capacity.is_empty()
    }

    pub fn send_preferences(&self, chest_id: i32) {
        Outgoing::SetChestPreferences.send((
            (
                chest_id,
                self.chest_name.as_str(),
                self.chest_desc.as_str(),
                parse_bool_flag(&self.everyone_can_open),
                parse_bool_flag(&self.everyone_can_donate),
            ),
            (
                parse_i32_or(&self.state_control_mode, 0),
                parse_i32_or(&self.preview_mode, 0),
                parse_i32_or(&self.preview_amount, 0),
                parse_bool_flag(&self.is_wired_enabled),
            ),
        ));
    }

    pub fn send_options(&self, chest_id: i32) {
        Outgoing::SetChestOptions.send((
            chest_id,
            parse_bool_flag(&self.locked),
            parse_bool_flag(&self.auto_lock),
            parse_i32_or(&self.capacity, 0),
        ));
    }
}

/// Wired Link network assignment on a link furni (`wf_xtra_link*` / `wf_link*`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LinkSpec {
    pub network_id: String,
    pub network_name: String,
    pub receive_local: bool,
}

/// A known Wired Link network returned by `WiredLinkConfiguration` or `WiredLinkOperationResult`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WiredLinkNetwork {
    pub id: String,
    pub name: String,
    pub connection_count: i32,
    pub linked_in_current_room: bool,
}

/// Parsed `WiredLinkConfiguration` packet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkConfigReply {
    pub room_id: i32,
    pub furni_id: i32,
    pub selected_network: String,
    pub receive_local: bool,
    pub networks: Vec<WiredLinkNetwork>,
}

/// Parsed `WiredLinkOperationResult` packet.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkOpReply {
    pub room_id: i32,
    pub furni_id: i32,
    pub operation: i32,
    pub result_code: i32,
    pub selected_network: Option<String>,
    pub networks: Vec<WiredLinkNetwork>,
}

/// Special furni data attached to a preset furni ID (excluding `label`, `wired_ui` and `recolor`,
/// which are normalized into `Preset.labels`, `Preset.dialogs` and `Preset.recolorables`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SpecialData {
    AreaHide(AreaHideSpec),
    Chest(ChestSpec),
    Link(LinkSpec),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecialEntry {
    pub furni_id: i32,
    pub data: SpecialData,
}

/// Live Area Hide state observed from `FloorHeightMap` (for capture).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LiveAreaHide {
    pub furni_id: i32,
    pub on: bool,
    pub root_x: i32,
    pub root_y: i32,
    pub width: i32,
    pub length: i32,
    pub invert: bool,
}

pub fn is_area_hide(class: &str) -> bool {
    class == AREA_HIDE_CLASS
}

pub fn is_chest(class: &str) -> bool {
    class.starts_with("wf_storage_")
}

pub fn is_link(class: &str) -> bool {
    class.starts_with("wf_link")
}

/// Special furni payload extracted while scanning `StuffData` in `Objects` / `ObjectUpdate` / `ObjectDataUpdate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StuffSpecial {
    None,
    Chest(ChestSpec),
    AreaHide(AreaHideSpec),
}

/// Advances `fields` past one protocol-147 `StuffData` record and returns any chest or area-hide payload.
pub fn parse_stuff_data(fields: &mut Fields) -> Option<StuffSpecial> {
    const UNIQUE: i32 = 256;
    let word = fields.take::<i32>()?;
    let mut serial_allowed = true;
    let mut special = StuffSpecial::None;
    match word & 0xFF {
        0 => {
            let _ = fields.take::<String>()?;
        }
        1 => {
            let count = fields.take::<i32>()?.max(0) as usize;
            let mut pairs = Vec::with_capacity(count.min(256));
            for _ in 0..count {
                pairs.push(fields.take::<(String, String)>()?);
            }
            if let Some(chest) = ChestSpec::from_map_pairs(&pairs) {
                special = StuffSpecial::Chest(chest);
            }
        }
        2 => {
            let count = fields.take::<i32>()?.max(0);
            for _ in 0..count {
                let _ = fields.take::<String>()?;
            }
        }
        3 => {
            let _ = fields.take::<(String, i32)>()?;
        }
        5 => {
            let count = fields.take::<i32>()?.max(0) as usize;
            let mut ints = Vec::with_capacity(count.min(64));
            for _ in 0..count {
                ints.push(fields.take::<i32>()?);
            }
            if let Some(hide) = AreaHideSpec::from_ints(&ints) {
                special = StuffSpecial::AreaHide(hide);
            }
        }
        6 => {
            let _ = fields.take::<(String, i32, i32)>()?;
            let entries = fields.take::<i32>()?.max(0);
            for _ in 0..entries {
                let _ = fields.take::<i32>()?;
                let users = fields.take::<i32>()?.max(0);
                for _ in 0..users {
                    let _ = fields.take::<String>()?;
                }
            }
            serial_allowed = false;
        }
        7 => {
            let _ = fields.take::<(String, i32, i32)>()?;
        }
        _ => {}
    }
    if serial_allowed && (word & UNIQUE) != 0 {
        let _ = fields.take::<(i32, i32)>()?;
    }
    Some(special)
}

pub fn send_area_hide(furni_id: i32, spec: &AreaHideSpec, root: (i32, i32)) {
    Outgoing::SetAreaHideData.send((
        furni_id,
        spec.root_x + root.0,
        spec.root_y + root.1,
        spec.width,
        spec.length,
        spec.invisible,
        spec.wall_items,
        spec.invert,
    ));
}

pub fn send_link_get(furni_id: i32) {
    Outgoing::WiredLinkGetConfiguration.send(furni_id);
}

pub fn send_link_create(furni_id: i32, name: &str) {
    Outgoing::WiredLinkCreateNetwork.send((furni_id, name));
}

pub fn send_link_save(furni_id: i32, network_id: &str, receive_local: bool) {
    Outgoing::WiredLinkSaveConfiguration.send((furni_id, network_id, receive_local));
}

fn read_link_networks(fields: &mut Fields) -> Option<Vec<WiredLinkNetwork>> {
    let count = fields.take::<i32>()?.max(0) as usize;
    let mut networks = Vec::with_capacity(count.min(2048));
    for _ in 0..count {
        let (id, name, connection_count, linked_in_current_room) = fields.take()?;
        networks.push(WiredLinkNetwork { id, name, connection_count, linked_in_current_room });
    }
    Some(networks)
}

pub fn read_link_config(mut fields: Fields) -> Option<LinkConfigReply> {
    let (room_id, furni_id, selected_network, receive_local) = fields.take()?;
    let networks = read_link_networks(&mut fields)?;
    Some(LinkConfigReply { room_id, furni_id, selected_network, receive_local, networks })
}

pub fn read_link_op_result(mut fields: Fields) -> Option<LinkOpReply> {
    let (room_id, furni_id, operation, result_code, has_selection) = fields.take::<(i32, i32, i32, i32, bool)>()?;
    let selected_network = if has_selection {
        let (network, _receive_local) = fields.take::<(String, bool)>()?;
        Some(network)
    } else {
        None
    };
    let _removed = fields.take::<String>()?;
    let networks = read_link_networks(&mut fields)?;
    Some(LinkOpReply { room_id, furni_id, operation, result_code, selected_network, networks })
}

/// Parses `"#rrggbb"` or `"rrggbb"` into RGB components.
pub fn parse_hex_rgb(text: &str) -> Option<[u8; 3]> {
    let hex = text.trim().strip_prefix('#').unwrap_or(text.trim());
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

pub fn format_hex_rgb([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn parse_bool_flag(text: &str) -> bool {
    matches!(text.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes")
}

fn parse_i32_or(text: &str, default: i32) -> i32 {
    text.trim().parse().unwrap_or(default)
}

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes bytes into standard RFC 4648 Base64 without external dependencies.
pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 { u32::from(chunk[1]) } else { 0 };
        let b2 = if chunk.len() > 2 { u32::from(chunk[2]) } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TABLE[((n >> 18) & 63) as usize] as char);
        out.push(B64_TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { B64_TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { B64_TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Decodes standard Base64 (ignoring ASCII whitespace).
pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u8;
    for byte in input.bytes() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        if byte == b'=' {
            break;
        }
        let val = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1u32 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trips_all_lengths() {
        for sample in [&b""[..], b"a", b"ab", b"abc", b"hello wired ui!", &[0, 1, 255, 128, 64, 32, 7]] {
            let encoded = base64_encode(sample);
            assert_eq!(base64_decode(&encoded).as_deref(), Some(sample));
        }
        assert_eq!(base64_decode("not*base64"), None);
    }

    #[test]
    fn hex_rgb_parses_and_formats() {
        assert_eq!(parse_hex_rgb("#ff800a"), Some([255, 128, 10]));
        assert_eq!(parse_hex_rgb("00A0ff"), Some([0, 160, 255]));
        assert_eq!(parse_hex_rgb("#xyz"), None);
        assert_eq!(format_hex_rgb([16, 32, 255]), "#1020ff");
    }

    #[test]
    fn chest_values_extract_preferences_and_options() {
        let values = [
            ("chest_name", "Loot"),
            ("everyone_can_open", "true"),
            ("locked", "1"),
            ("capacity", "50"),
        ]
        .map(|(k, v)| FurniValue { name: k.into(), value: v.into() });
        let spec = ChestSpec::from_furni_values(&values).unwrap();
        assert_eq!(spec.chest_name, "Loot");
        assert!(spec.has_preferences() && spec.has_options());
        assert!(ChestSpec::from_furni_values(&[]).is_none());
    }
}
