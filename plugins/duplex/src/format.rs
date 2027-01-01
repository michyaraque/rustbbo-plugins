//! A preset, and dual JSON compatibility: reads and writes both the files of G-Presets v1.3.7-wiredfix
//! (`wallFurni`, `srcAnchorFloorHeight`, `roomLayout`, `roomSettings`, `group`, `sourceGroupId`,
//! `hotel`, `furniIdLinks`, `variables`, `special`, `serverDefault`) and classic Rustbbo `presets` JSON.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::de::{self, DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Deserializer, Serialize};

use crate::accents::{repair, repaired};
use crate::dialogs::{are_whole, is_dialog};
use crate::labels::{Label, is_label};
use crate::room_copy::{GroupInfo, RoomLayoutInfo, RoomSettingsInfo};
use crate::script::Hand;
use crate::special::{
    AreaHideSpec, ChestSpec, LinkSpec, SpecialData, SpecialEntry, base64_decode, base64_encode, format_hex_rgb, parse_hex_rgb,
};
use crate::walls::{Corner, Hook, Hung};
use crate::wired::WiredKind;

const WIDEST: i32 = 256;
const HIGHEST: f64 = 10_000.0;
/// In pixels, from where the preset begins.
const FURTHEST_ON_A_WALL: i32 = 1 << 20;
/// How much of a text is read or written before the client goes on with its own work.
const AT_ONCE: usize = 3 << 10;
/// How many furni are checked before a rest.
const CHECKED_AT_ONCE: usize = 100;

fn is_false(value: &bool) -> bool {
    !*value
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Preset {
    pub furni: Vec<PresetFurni>,
    pub wired: Wireds,
    pub bindings: Vec<Binding>,
    pub ads_backgrounds: Vec<AdsBackground>,
    pub recolorables: Vec<Recolorable>,
    pub dialogs: Vec<Dialog>,
    pub labels: Vec<Labelled>,
    pub walls: Vec<Hung>,
    /// The tile of the room where it was saved from. The areas of the wired are counted from the corner of that room.
    pub origin: Option<Spot>,
    /// What only the newer files of G-Presets have.
    pub room_layout: Option<RoomLayoutInfo>,
    pub room_settings: Option<RoomSettingsInfo>,
    pub group: Option<GroupInfo>,
    pub source_group_id: Option<i32>,
    pub hotel: Option<String>,
    pub furni_id_links: BTreeMap<String, BTreeMap<String, i32>>,
    pub specials: Vec<SpecialEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresetFurni {
    pub id: i32,
    #[serde(default)]
    pub name: String,
    pub class_name: String,
    pub location: Location,
    pub rotation: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, i32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Location {
    pub x: i32,
    pub y: i32,
    pub z: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wireds {
    pub conditions: Vec<WiredBox>,
    pub effects: Vec<WiredBox>,
    pub triggers: Vec<WiredBox>,
    pub addons: Vec<WiredBox>,
    pub selectors: Vec<WiredBox>,
    pub variables: Vec<WiredBox>,
    /// The number each variable had in the room it was saved in, by its name.
    pub variables_map: BTreeMap<String, String>,
}

fn de_opt_string_or_int<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    struct Visitor;
    impl<'de> de::Visitor<'de> for Visitor {
        type Value = Option<String>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a string, integer, or null")
        }
        fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }
        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            Ok(Some(v.to_owned()))
        }
        fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
            Ok(Some(v))
        }
        fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }
        fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
            Ok(Some(v.to_string()))
        }
    }
    deserializer.deserialize_any(Visitor)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WiredBox {
    pub wired_id: i32,
    pub options: Vec<i32>,
    pub config: String,
    pub items: Vec<i32>,
    pub second_items: Vec<i32>,
    pub furni_sources: Vec<i32>,
    pub user_sources: Vec<i32>,
    pub variable_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantifier: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inverse: Option<bool>,
    #[serde(default, deserialize_with = "de_opt_string_or_int", skip_serializing_if = "Option::is_none")]
    pub variable_id: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub server_default: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
}

/// How a furni has to be while the settings of a wired are saved: the wired remembers it so.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Binding {
    pub furni_id: i32,
    pub wired_id: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Spot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub altitude: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AdsBackground {
    pub furni_id: i32,
    pub image_url: String,
    pub offset_x: String,
    pub offset_y: String,
    pub offset_z: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Recolorable {
    pub furni_id: i32,
    pub red: String,
    pub green: String,
    pub blue: String,
}

/// A window that the wired show, with its settings as they travel.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Dialog {
    pub furni_id: i32,
    pub settings: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Labelled {
    pub furni_id: i32,
    pub label: Label,
}

impl Wireds {
    pub fn of(&self, kind: WiredKind) -> &[WiredBox] {
        match kind {
            WiredKind::Trigger => &self.triggers,
            WiredKind::Action => &self.effects,
            WiredKind::Condition => &self.conditions,
            WiredKind::Addon => &self.addons,
            WiredKind::Selector => &self.selectors,
            WiredKind::Variable => &self.variables,
        }
    }

    pub fn of_mut(&mut self, kind: WiredKind) -> &mut Vec<WiredBox> {
        match kind {
            WiredKind::Trigger => &mut self.triggers,
            WiredKind::Action => &mut self.effects,
            WiredKind::Condition => &mut self.conditions,
            WiredKind::Addon => &mut self.addons,
            WiredKind::Selector => &mut self.selectors,
            WiredKind::Variable => &mut self.variables,
        }
    }

    pub fn count(&self) -> usize {
        WiredKind::ALL.map(|kind| self.of(kind).len()).iter().sum()
    }
}

impl Preset {
    pub fn size(&self) -> (i32, i32) {
        let furthest = |of: fn(&Location) -> i32| {
            let ends = self.furni.iter().map(|furni| of(&furni.location) + 1);
            ends.max().unwrap_or(0)
        };
        (furthest(|at| at.x), furthest(|at| at.y))
    }

    /// The wired, the windows that they show and the labels.
    pub fn count_wired(&self) -> usize {
        self.wired.count() + self.dialogs.len() + self.labels.len()
    }

    pub fn colour_of(&self, furni_id: i32) -> Option<[u8; 3]> {
        let mut colours = self.recolorables.iter();
        let colour = colours.find(|colour| colour.furni_id == furni_id)?;
        let part = |text: &str| text.trim().parse::<u8>().ok();
        Some([part(&colour.red)?, part(&colour.green)?, part(&colour.blue)?])
    }

    /// What was written by hand or by another tool can have two furni with the same number, or the settings of a wired that is
    /// not one.
    fn checked(mut self) -> Result<Self, ReadError> {
        let is_near = |furni: &PresetFurni| {
            let Location { x, y, z } = furni.location;
            (0..WIDEST).contains(&x) && (0..WIDEST).contains(&y) && z.abs() < HIGHEST
        };
        if let Some(furni) = self.furni.iter().find(|furni| !is_near(furni)) {
            return Err(ReadError::TooFar(furni.class_name.clone()));
        }
        let is_far = |hung: &&Hung| [hung.along, hung.depth, hung.height].iter().any(|far| far.unsigned_abs() > FURTHEST_ON_A_WALL as u32);
        if let Some(hung) = self.walls.iter().find(is_far) {
            return Err(ReadError::TooFar(hung.class_name.clone()));
        }
        self.repair_texts();
        let ids = self.furni.iter().map(|furni| furni.id);
        let mut free = ids.max().unwrap_or_default();
        let mut seen = HashSet::new();
        for furni in &mut self.furni {
            if !seen.insert(furni.id) {
                free = free.saturating_add(1);
                furni.id = free;
            }
        }
        let kind_of = |furni: &PresetFurni| Some((furni.id, WiredKind::of(&furni.class_name)?));
        let kinds: HashMap<i32, WiredKind> = self.furni.iter().filter_map(kind_of).collect();
        for kind in WiredKind::ALL {
            let is_one = |wired: &WiredBox| kinds.get(&wired.wired_id) == Some(&kind);
            self.wired.of_mut(kind).retain(is_one);
        }
        let those = |is_one: fn(&str) -> bool| {
            let furni = self.furni.iter().filter(|furni| is_one(&furni.class_name));
            furni.map(|furni| furni.id).collect::<HashSet<_>>()
        };
        let (shown, written) = (those(is_dialog), those(is_label));
        self.dialogs.retain(|dialog| shown.contains(&dialog.furni_id) && are_whole(&dialog.settings));
        self.labels.retain(|label| written.contains(&label.furni_id));
        Ok(self)
    }
}

impl Preset {
    pub fn repair_texts(&mut self) {
        for furni in &mut self.furni {
            repair(&mut furni.name);
            if !furni.variables.is_empty() {
                let vars = std::mem::take(&mut furni.variables);
                furni.variables = vars.into_iter().map(|(name, value)| (repaired(&name), value)).collect();
            }
        }
        for kind in WiredKind::ALL {
            self.wired.of_mut(kind).iter_mut().for_each(|wired| repair(&mut wired.config));
        }
        for labelled in &mut self.labels {
            repair(&mut labelled.label.text);
        }
        for hung in &mut self.walls {
            repair(&mut hung.text);
        }
        for entry in &mut self.specials {
            match &mut entry.data {
                SpecialData::Chest(spec) => {
                    repair(&mut spec.chest_name);
                    repair(&mut spec.chest_desc);
                }
                SpecialData::Link(spec) => repair(&mut spec.network_name),
                SpecialData::AreaHide(_) => {}
            }
        }
        if let Some(settings) = &mut self.room_settings {
            repair(&mut settings.name);
            repair(&mut settings.description);
            settings.tags.iter_mut().for_each(repair);
        }
        if let Some(group) = &mut self.group {
            repair(&mut group.name);
            repair(&mut group.description);
        }
        let known = std::mem::take(&mut self.wired.variables_map);
        self.wired.variables_map = known.into_iter().map(|(name, id)| (repaired(&name), id)).collect();
        if !self.furni_id_links.is_empty() {
            let links = std::mem::take(&mut self.furni_id_links);
            self.furni_id_links = links.into_iter().map(|(name, map)| (repaired(&name), map)).collect();
        }
    }

    /// The name of one of its variables, or its number when it has none.
    pub fn variable_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.wired.variables_map.iter().find(|(_, known)| *known == id).map_or(id, |(name, _)| name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    NotAPreset,
    TooFar(String),
}

/// Raw JSON representation of a floor furni item that may carry `special` and `variables`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPresetFurni {
    id: i32,
    #[serde(default)]
    name: String,
    class_name: String,
    location: Location,
    rotation: i32,
    #[serde(default)]
    state: Option<String>,
    #[serde(default)]
    variables: BTreeMap<String, i32>,
    #[serde(default)]
    special: Option<serde_json::Value>,
}

/// Raw JSON representation of a wall item (`wallFurni[]`).
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct RawWallLocation {
    x: i32,
    y: i32,
    offset_x: i32,
    offset_y: i32,
    direction: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    altitude: Option<f64>,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
struct RawWallFurni {
    id: i32,
    class_name: String,
    name: String,
    location: RawWallLocation,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    src_floor_height: Option<f64>,
}

fn wall_furni_to_hung(raw: &RawWallFurni, default_anchor: f64) -> Option<Hung> {
    let dir = match raw.location.direction.trim() {
        "r" | "R" => "r",
        "l" | "L" => "l",
        _ => return None,
    };
    let loc = format!(":w={},{} l={},{} {dir}", raw.location.x, raw.location.y, raw.location.offset_x, raw.location.offset_y);
    let hook = Hook::read(&loc)?;
    let anchor = raw.src_floor_height.unwrap_or(default_anchor).round() as i32;
    let corner = Corner { tile: (0, 0), base: anchor, wall_top: f64::from(anchor) + 3.6 };
    let text = raw.state.as_deref().unwrap_or_default();
    let state = text.trim().parse::<i32>().unwrap_or(0);
    Some(corner.hung(&raw.class_name, hook, state, text))
}

fn hung_to_wall_furni(hung: &Hung, id: i32, count: usize) -> RawWallFurni {
    let corner = Corner { tile: (0, 0), base: 0, wall_top: 3.6 };
    let hook = corner.hook(hung);
    let written = hook.written();
    // Parse back `:w=X,Y l=OX,OY DIR` so offsets always match Habbo's wire representation.
    let mut parts = written.split_whitespace();
    let (x, y) = parts
        .next()
        .and_then(|p| p.strip_prefix(":w="))
        .and_then(|p| p.split_once(','))
        .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
        .unwrap_or((0, 0));
    let (offset_x, offset_y) = parts
        .next()
        .and_then(|p| p.strip_prefix("l="))
        .and_then(|p| p.split_once(','))
        .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
        .unwrap_or((0, 0));
    let direction = if hung.is_right { "r" } else { "l" }.to_owned();
    let state = if !hung.text.is_empty() { Some(hung.text.clone()) } else { Some(hung.state.to_string()) };
    RawWallFurni {
        id,
        class_name: hung.class_name.clone(),
        name: format!("{}[{count}]", hung.class_name),
        location: RawWallLocation { x, y, offset_x, offset_y, direction, altitude: None },
        state,
        src_floor_height: Some(0.0),
    }
}

/// Extracts G-Presets `furni[].special` into normalized fields of `Preset`.
fn ingest_special(furni_id: i32, raw: &serde_json::Value, preset: &mut Preset) {
    let Some(obj) = raw.as_object() else { return };
    let Some(kind) = obj.get("type").and_then(|v| v.as_str()) else { return };
    match kind {
        "recolor" => {
            if let Some(rgb) = obj.get("rgb").and_then(|v| v.as_str()).and_then(parse_hex_rgb)
                && !preset.recolorables.iter().any(|r| r.furni_id == furni_id)
            {
                preset.recolorables.push(Recolorable {
                    furni_id,
                    red: rgb[0].to_string(),
                    green: rgb[1].to_string(),
                    blue: rgb[2].to_string(),
                });
            }
        }
        "label" => {
            if !preset.labels.iter().any(|l| l.furni_id == furni_id) {
                let text = obj.get("text").and_then(|v| v.as_str()).unwrap_or_default().to_owned();
                let colour = obj.get("color").or_else(|| obj.get("colour")).and_then(|v| v.as_i64()).unwrap_or(0x41_4A80) as i32;
                let visibility = obj.get("visibility").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                let always_open = obj.get("alwaysOpen").and_then(|v| v.as_bool()).unwrap_or(false);
                preset.labels.push(Labelled { furni_id, label: Label { text, colour, visibility, always_open } });
            }
        }
        "wired_ui" => {
            if let Some(data) = obj.get("data").and_then(|v| v.as_str()).and_then(base64_decode)
                && !preset.dialogs.iter().any(|d| d.furni_id == furni_id)
            {
                preset.dialogs.push(Dialog { furni_id, settings: data });
            }
        }
        "area_hide" => {
            if !preset.specials.iter().any(|s| s.furni_id == furni_id)
                && let Ok(spec) = serde_json::from_value::<AreaHideSpec>(raw.clone())
            {
                preset.specials.push(SpecialEntry { furni_id, data: SpecialData::AreaHide(spec) });
            }
        }
        "chest" => {
            if !preset.specials.iter().any(|s| s.furni_id == furni_id)
                && let Ok(spec) = serde_json::from_value::<ChestSpec>(raw.clone())
            {
                preset.specials.push(SpecialEntry { furni_id, data: SpecialData::Chest(spec) });
            }
        }
        "link" => {
            if !preset.specials.iter().any(|s| s.furni_id == furni_id)
                && let Ok(spec) = serde_json::from_value::<LinkSpec>(raw.clone())
            {
                preset.specials.push(SpecialEntry { furni_id, data: SpecialData::Link(spec) });
            }
        }
        _ => {}
    }
}

/// Reads a long text little by little, because a plugin that works too long in one go is paused.
struct Reader<'a> {
    hand: &'a Hand,
    text: &'a str,
    at: usize,
    rested: usize,
}

impl Reader<'_> {
    /// What comes after the blanks.
    fn next(&mut self) -> Option<u8> {
        let left = self.text.as_bytes().get(self.at..)?;
        let blanks = left.iter().position(|byte| !byte.is_ascii_whitespace())?;
        self.at += blanks;
        Some(left[blanks])
    }

    fn take(&mut self, wanted: u8) -> Result<(), ReadError> {
        let is_there = self.next() == Some(wanted);
        self.at += 1;
        is_there.then_some(()).ok_or(ReadError::NotAPreset)
    }

    /// Whether there is another one before the end of a list or an object.
    fn goes_on(&mut self, end: u8, is_first: bool) -> Result<bool, ReadError> {
        match self.next() {
            Some(byte) if byte == end => {
                self.at += 1;
                Ok(false)
            }
            Some(b',') if !is_first => {
                self.at += 1;
                Ok(true)
            }
            Some(_) if is_first => Ok(true),
            _ => Err(ReadError::NotAPreset),
        }
    }

    fn read<T: DeserializeOwned>(&mut self) -> Result<T, ReadError> {
        let left = self.text.get(self.at..).ok_or(ReadError::NotAPreset)?;
        let mut values = serde_json::Deserializer::from_str(left).into_iter();
        let value = values.next().and_then(Result::ok).ok_or(ReadError::NotAPreset)?;
        self.at += values.byte_offset();
        Ok(value)
    }

    fn key(&mut self) -> Result<String, ReadError> {
        let key = self.read()?;
        self.take(b':')?;
        Ok(key)
    }

    async fn list<T: DeserializeOwned>(&mut self) -> Result<Vec<T>, ReadError> {
        let mut all = Vec::new();
        self.take(b'[')?;
        while self.goes_on(b']', all.is_empty())? {
            all.push(self.read()?);
            if self.at - self.rested > AT_ONCE {
                self.rested = self.at;
                self.hand.rest().await;
            }
        }
        Ok(all)
    }

    async fn wired(&mut self) -> Result<Wireds, ReadError> {
        let (mut wired, mut is_first) = (Wireds::default(), true);
        self.take(b'{')?;
        while self.goes_on(b'}', std::mem::take(&mut is_first))? {
            match self.key()?.as_str() {
                "conditions" => wired.conditions = self.list().await?,
                "effects" => wired.effects = self.list().await?,
                "triggers" => wired.triggers = self.list().await?,
                "addons" => wired.addons = self.list().await?,
                "selectors" => wired.selectors = self.list().await?,
                "variables" => wired.variables = self.list().await?,
                "variables_map" => wired.variables_map = self.read()?,
                _ => _ = self.read::<IgnoredAny>()?,
            }
        }
        Ok(wired)
    }

    async fn preset(&mut self) -> Result<Preset, ReadError> {
        let (mut preset, mut is_first) = (Preset::default(), true);
        let mut raw_furni: Vec<RawPresetFurni> = Vec::new();
        let mut raw_wall_furni: Vec<RawWallFurni> = Vec::new();
        let mut src_anchor: Option<f64> = None;
        self.take(b'{')?;
        while self.goes_on(b'}', std::mem::take(&mut is_first))? {
            match self.key()?.as_str() {
                "furni" => raw_furni = self.list().await?,
                "wired" => preset.wired = self.wired().await?,
                "bindings" => preset.bindings = self.list().await?,
                "adsBackgrounds" => preset.ads_backgrounds = self.list().await?,
                "recolorables" => preset.recolorables = self.list().await?,
                "dialogs" => preset.dialogs = self.list().await?,
                "labels" => preset.labels = self.list().await?,
                "wallItems" => preset.walls = self.list().await?,
                "wallFurni" => raw_wall_furni = self.list().await?,
                "origin" => preset.origin = self.read()?,
                "roomLayout" => preset.room_layout = self.read()?,
                "roomSettings" => preset.room_settings = self.read()?,
                "group" => preset.group = self.read()?,
                "srcAnchorFloorHeight" => src_anchor = self.read()?,
                "sourceGroupId" => {
                    let id: Option<i32> = self.read()?;
                    preset.source_group_id = id.filter(|v| *v > 0);
                }
                "hotel" => preset.hotel = self.read()?,
                "furniIdLinks" => preset.furni_id_links = self.read()?,
                "specials" => preset.specials = self.list().await?,
                _ => _ = self.read::<IgnoredAny>()?,
            }
        }
        let z_offset = src_anchor.filter(|v| v.is_finite()).unwrap_or(0.0);
        let alt_offset = (z_offset * 100.0).round() as i32;
        for (index, item) in raw_furni.into_iter().enumerate() {
            if index % CHECKED_AT_ONCE == CHECKED_AT_ONCE - 1 {
                self.hand.rest().await;
            }
            if let Some(special) = &item.special {
                ingest_special(item.id, special, &mut preset);
            }
            let z = ((item.location.z - z_offset) * 10_000.0).round() / 10_000.0;
            preset.furni.push(PresetFurni {
                id: item.id,
                name: item.name,
                class_name: item.class_name,
                location: Location { x: item.location.x, y: item.location.y, z },
                rotation: item.rotation,
                state: item.state,
                variables: item.variables,
            });
        }
        if alt_offset != 0 {
            for binding in &mut preset.bindings {
                if let Some(alt) = &mut binding.altitude {
                    *alt -= alt_offset;
                }
            }
        }
        if preset.walls.is_empty() && !raw_wall_furni.is_empty() {
            preset.walls = raw_wall_furni.iter().filter_map(|raw| wall_furni_to_hung(raw, z_offset)).collect();
        }
        if preset.furni.is_empty() && preset.walls.is_empty() && preset.room_layout.is_none() {
            return Err(ReadError::NotAPreset);
        }
        let pieces = preset.furni.len() / CHECKED_AT_ONCE;
        self.hand.rest_after(pieces).await;
        let checked = preset.checked();
        self.hand.rest_after(pieces).await;
        checked
    }
}

pub async fn read(hand: Hand, text: String) -> Result<Preset, ReadError> {
    Reader { hand: &hand, text: &text, at: 0, rested: 0 }.preset().await
}

struct Writer<'a> {
    hand: &'a Hand,
    text: String,
    rested: usize,
}

impl Writer<'_> {
    fn put(&mut self, value: &impl Serialize) {
        self.text += &serde_json::to_string(value).unwrap_or_default();
    }

    async fn list<T: Serialize>(&mut self, key: &str, all: &[T]) {
        self.text += &format!("\"{key}\":[");
        for (index, one) in all.iter().enumerate() {
            self.text += if index > 0 { ",\n" } else { "\n" };
            self.put(one);
            if self.text.len() - self.rested > AT_ONCE {
                self.rested = self.text.len();
                self.hand.rest().await;
            }
        }
        self.text += "]";
    }
}

/// Serializable floor furni wrapper that embeds `special` blocks when present,
/// so that G-Presets reads the file too.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportFurni<'a> {
    id: i32,
    name: &'a str,
    class_name: &'a str,
    location: Location,
    rotation: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<&'a str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    variables: &'a BTreeMap<String, i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    special: Option<serde_json::Value>,
}

async fn export_specials_index(hand: &Hand, preset: &Preset) -> HashMap<i32, serde_json::Value> {
    let mut map = HashMap::new();
    let mut done = 0usize;
    for dialog in &preset.dialogs {
        map.insert(
            dialog.furni_id,
            serde_json::json!({ "type": "wired_ui", "data": base64_encode(&dialog.settings) }),
        );
        done += 1;
        if done.is_multiple_of(CHECKED_AT_ONCE) {
            hand.rest().await;
        }
    }
    for labelled in &preset.labels {
        map.insert(
            labelled.furni_id,
            serde_json::json!({
                "type": "label",
                "text": labelled.label.text,
                "color": labelled.label.colour,
                "visibility": labelled.label.visibility,
                "alwaysOpen": labelled.label.always_open,
            }),
        );
        done += 1;
        if done.is_multiple_of(CHECKED_AT_ONCE) {
            hand.rest().await;
        }
    }
    for painted in &preset.recolorables {
        let parts = [&painted.red, &painted.green, &painted.blue].map(|part| part.trim().parse::<u8>());
        if let [Ok(red), Ok(green), Ok(blue)] = parts {
            map.insert(painted.furni_id, serde_json::json!({ "type": "recolor", "rgb": format_hex_rgb([red, green, blue]) }));
        }
        done += 1;
        if done.is_multiple_of(CHECKED_AT_ONCE) {
            hand.rest().await;
        }
    }
    for entry in &preset.specials {
        if let Ok(value) = serde_json::to_value(&entry.data) {
            map.insert(entry.furni_id, value);
        }
        done += 1;
        if done.is_multiple_of(CHECKED_AT_ONCE) {
            hand.rest().await;
        }
    }
    map
}

pub async fn write(hand: Hand, preset: &Preset) -> String {
    let mut writer = Writer { hand: &hand, text: "{".into(), rested: 0 };
    let mut specials_by_id = export_specials_index(&hand, preset).await;
    writer.text += "\"furni\":[";
    for (index, furni) in preset.furni.iter().enumerate() {
        writer.text += if index > 0 { ",\n" } else { "\n" };
        let wrapped = ExportFurni {
            id: furni.id,
            name: &furni.name,
            class_name: &furni.class_name,
            location: furni.location,
            rotation: furni.rotation,
            state: furni.state.as_deref(),
            variables: &furni.variables,
            special: specials_by_id.remove(&furni.id),
        };
        writer.put(&wrapped);
        if writer.text.len() - writer.rested > AT_ONCE {
            writer.rested = writer.text.len();
            writer.hand.rest().await;
        }
    }
    writer.text += "]";
    writer.text += ",\"wired\":{";
    for (key, kind) in [
        ("conditions", WiredKind::Condition),
        ("effects", WiredKind::Action),
        ("triggers", WiredKind::Trigger),
        ("addons", WiredKind::Addon),
        ("selectors", WiredKind::Selector),
        ("variables", WiredKind::Variable),
    ] {
        writer.list(key, preset.wired.of(kind)).await;
        writer.text += ",";
    }
    writer.text += "\"variables_map\":";
    writer.put(&preset.wired.variables_map);
    writer.text += "},";
    writer.list("bindings", &preset.bindings).await;
    writer.text += ",";
    writer.list("adsBackgrounds", &preset.ads_backgrounds).await;
    if !preset.recolorables.is_empty() {
        writer.text += ",";
        writer.list("recolorables", &preset.recolorables).await;
    }
    if !preset.dialogs.is_empty() {
        writer.text += ",";
        writer.list("dialogs", &preset.dialogs).await;
    }
    if !preset.labels.is_empty() {
        writer.text += ",";
        writer.list("labels", &preset.labels).await;
    }
    if !preset.walls.is_empty() {
        writer.text += ",";
        writer.list("wallItems", &preset.walls).await;
        let next_id = preset.furni.iter().map(|f| f.id).max().unwrap_or(0);
        let mut counts: HashMap<&str, usize> = HashMap::new();
        let mut wall_furni = Vec::with_capacity(preset.walls.len());
        for (idx, hung) in preset.walls.iter().enumerate() {
            let c = counts.entry(hung.class_name.as_str()).or_default();
            wall_furni.push(hung_to_wall_furni(hung, next_id + idx as i32 + 1, *c));
            *c += 1;
            if idx % CHECKED_AT_ONCE == CHECKED_AT_ONCE - 1 {
                hand.rest().await;
            }
        }
        writer.text += ",";
        writer.list("wallFurni", &wall_furni).await;
    }
    if let Some(origin) = &preset.origin {
        writer.text += ",\"origin\":";
        writer.put(origin);
    }
    writer.text += ",\"srcAnchorFloorHeight\":0.0";
    if let Some(layout) = &preset.room_layout {
        writer.text += ",\"roomLayout\":";
        writer.put(layout);
    }
    if let Some(settings) = &preset.room_settings {
        writer.text += ",\"roomSettings\":";
        writer.put(settings);
    }
    if let Some(group) = &preset.group {
        writer.text += ",\"group\":";
        writer.put(group);
    }
    if let Some(group_id) = preset.source_group_id {
        writer.text += &format!(",\"sourceGroupId\":{group_id}");
    }
    if let Some(hotel) = &preset.hotel {
        writer.text += ",\"hotel\":";
        writer.put(hotel);
    }
    if !preset.furni_id_links.is_empty() {
        writer.text += ",\"furniIdLinks\":";
        writer.put(&preset.furni_id_links);
    }
    writer.text += "}";
    writer.text
}

#[cfg(test)]
pub mod tests {
    use std::rc::Rc;

    use super::*;
    use crate::script::tests::finish;

    pub fn read_now(text: &str) -> Result<Preset, ReadError> {
        let text = text.to_owned();
        finish(|hand| read(hand, text))
    }

    pub fn write_now(preset: &Preset) -> String {
        let preset = Rc::new(preset.clone());
        finish(|hand| async move { write(hand, &preset).await })
    }

    const SMALL: &str = r#"{ "version": {"a": [1, "}"]}, "furni": [
        {"id": 1, "name": "c[0]", "className": "chair", "location": {"x": 0, "y": 2, "z": 0.5}, "rotation": 2, "state": "1"},
        {"id": 1, "className": "wf_trg_enter_room", "location": {"x": 3, "y": 0, "z": 0}, "rotation": 0}],
        "wired": {"triggers": [{"wiredId": 2, "config": "a \"b\", [c"}, {"wiredId": 1}], "variables_map": {"x": "9"}}}"#;

    #[test]
    fn a_text_of_another_tool_is_read_and_put_in_order() {
        let preset = read_now(SMALL).unwrap();
        assert_eq!((preset.furni[1].id, preset.size()), (2, (4, 3)), "the second one with the same number has another");
        assert_eq!(preset.wired.triggers.len(), 1, "a chair has no settings of a wired");
        assert_eq!(preset.wired.triggers[0].config, "a \"b\", [c");
        assert_eq!(preset.wired.variables_map["x"], "9");
        assert_eq!(read_now(&write_now(&preset)).unwrap(), preset);
    }

    #[test]
    fn json_round_trips_specials_walls_anchor_and_settings() {
        let sample = r##"{
            "srcAnchorFloorHeight": 2.0,
            "sourceGroupId": 77,
            "hotel": "fr",
            "furni": [
                {"id": 1, "name": "bc[0]", "className": "bc_block_recolorable", "location": {"x": 1, "y": 1, "z": 3.5}, "rotation": 0, "variables": {"score": 42}, "special": {"type": "recolor", "rgb": "#ff8000"}},
                {"id": 2, "name": "hide[0]", "className": "conf_area_hide", "location": {"x": 0, "y": 0, "z": 2.0}, "rotation": 0, "special": {"type": "area_hide", "on": true, "rootX": 1, "rootY": 2, "width": 5, "length": 6, "invisible": true, "wallItems": false, "invert": false}},
                {"id": 3, "name": "var[0]", "className": "wf_var_furni", "location": {"x": 2, "y": 0, "z": 2.0}, "rotation": 0}
            ],
            "wallFurni": [
                {"id": 4, "className": "lamp", "name": "lamp[0]", "location": {"x": 3, "y": 2, "offsetX": 6, "offsetY": 58, "direction": "l"}, "state": "1"}
            ],
            "wired": {
                "variables": [{"wiredId": 3, "config": "score", "variableId": 9001, "serverDefault": true}],
                "variables_map": {"score": "9001"}
            },
            "bindings": [{"furniId": 1, "wiredId": 3, "altitude": 350}],
            "roomSettings": {"name": "Test Room", "maxVisitors": 25, "allowWalkThrough": true},
            "group": {"name": "Squad", "badgeCode": "b05114s02064"},
            "furniIdLinks": {"ref": {"1001": 1}}
        }"##;
        let preset = read_now(sample).unwrap();
        assert_eq!(preset.furni[0].location.z, 1.5, "anchor height subtracted");
        assert_eq!(preset.bindings[0].altitude, Some(150), "binding altitude adjusted by anchor");
        assert_eq!(preset.colour_of(1), Some([255, 128, 0]));
        assert_eq!(preset.furni[0].variables.get("score"), Some(&42));
        assert_eq!(preset.specials.len(), 1);
        assert_eq!(preset.walls.len(), 1);
        assert_eq!(preset.walls[0].class_name, "lamp");
        assert_eq!(preset.wired.variables[0].variable_id.as_deref(), Some("9001"));
        assert!(preset.wired.variables[0].server_default);
        assert_eq!(preset.source_group_id, Some(77));
        assert_eq!(preset.hotel.as_deref(), Some("fr"));
        assert_eq!(preset.room_settings.as_ref().unwrap().name, "Test Room");
        assert_eq!(preset.group.as_ref().unwrap().name, "Squad");
        assert_eq!(preset.furni_id_links["ref"]["1001"], 1);
        assert_eq!(read_now(&write_now(&preset)).unwrap(), preset);
    }

    #[test]
    fn what_is_not_a_preset_is_refused_wherever_it_is_cut() {
        for cut in (0..SMALL.len()).filter(|cut| SMALL.is_char_boundary(*cut)) {
            assert_eq!(read_now(&SMALL[..cut]), Err(ReadError::NotAPreset), "{cut}");
        }
        for text in ["[]", "{}", "hello", "{\"furni\": []}", "{\"furni\": 3}", "{\"furni\" [}", "\"\\"] {
            assert_eq!(read_now(text), Err(ReadError::NotAPreset), "{text}");
        }
        let far = SMALL.replace("\"x\": 3", "\"x\": 3000");
        assert_eq!(read_now(&far), Err(ReadError::TooFar("wf_trg_enter_room".into())));
    }

    #[test]
    fn a_long_preset_is_read_and_written_little_by_little() {
        let one = |id| PresetFurni { id, class_name: "chair".into(), name: "c".repeat(200), ..PresetFurni::default() };
        let preset = Preset { furni: (1..2_000).map(one).collect(), ..Preset::default() };
        let text = write_now(&preset);
        assert!(text.len() > 8 * AT_ONCE);
        assert_eq!(read_now(&text).unwrap(), preset);
    }
}
