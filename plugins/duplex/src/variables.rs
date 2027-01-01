//! Furni variable capture & restoration (`WiredGetAllVariableHolders`, `WiredAllVariableHolders`,
//! `WiredSetObjectVariableValue`) and `@id` (`-100`) furni ID links (`furniIdLinks`).

use std::collections::{BTreeMap, HashMap};

use plugins::packets::Fields;
use plugins::prelude::*;

const TARGET_FURNI: i32 = 0;
const ACTION_CREATE: i32 = 1;
const ACTION_SET: i32 = 0;
/// From this value on it warns when a custom furni variable holds a large ID
/// that looks like an unmapped furni ID.
pub const LARGE_ID_WARN_THRESHOLD: i32 = 100_000;

/// Result of `Incoming::WiredAllVariableHolders`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariableHolders {
    pub variable_id: String,
    pub variable_name: String,
    pub has_value: bool,
    pub holders: Vec<(i32, i32)>,
}

/// Requests all holders of one variable from the hotel.
pub fn ask_holders(variable_id: &str) {
    Outgoing::WiredGetAllVariableHolders.send(variable_id);
}

/// Creates or sets a variable value on a floor furni (positive ID) or wall furni (negative ID).
pub fn set_furni_variable(furni_id: i32, variable_id: &str, value: i32, create: bool) {
    let action = if create { ACTION_CREATE } else { ACTION_SET };
    Outgoing::WiredSetObjectVariableValue.send((TARGET_FURNI, furni_id, variable_id, value, action));
}

/// Parses `Incoming::WiredAllVariableHolders` (protocol 147 exact layout).
pub fn read_holders(mut fields: Fields) -> Option<VariableHolders> {
    let _header = fields.take::<i32>()?;
    let (variable_id, _origin, variable_name, _availability, _target) = fields.take::<(String, i32, String, i32, i32)>()?;
    let ((_, _, has_value, _), (_, _, _, _), _) = fields.take::<((bool, bool, bool, bool), (bool, bool, bool, bool), bool)>()?;
    if fields.take::<bool>()? {
        let _texts = fields.take::<Vec<(i32, String)>>()?;
        if fields.take::<bool>()? {
            let _other = fields.take::<String>()?;
        }
    }
    let holders = fields.take::<Vec<(i32, i32)>>()?;
    Some(VariableHolders { variable_id, variable_name, has_value, holders })
}

/// Detects furni variable values that point to another captured furni's room ID,
/// producing G-Presets' `furniIdLinks` map (`{ var_name: { old_room_furni_id_str: preset_furni_id } }`).
pub fn build_furni_id_links(
    per_furni: &HashMap<i32, BTreeMap<String, i32>>,
    room_to_preset: &HashMap<i32, i32>,
) -> BTreeMap<String, BTreeMap<String, i32>> {
    let mut links: BTreeMap<String, BTreeMap<String, i32>> = BTreeMap::new();
    for vars in per_furni.values() {
        for (var_name, &value) in vars {
            if value > 0
                && let Some(&target_preset_id) = room_to_preset.get(&value)
            {
                links.entry(var_name.clone()).or_default().insert(value.to_string(), target_preset_id);
            }
        }
    }
    links
}

/// Resolves a furni variable value using `furniIdLinks` and the live `preset_id -> live_room_id` map.
/// Returns `(resolved_value, was_remapped, looks_like_unmapped_id)`.
pub fn resolve_variable_value(
    var_name: &str,
    raw_value: i32,
    links: &BTreeMap<String, BTreeMap<String, i32>>,
    preset_to_live: &HashMap<i32, i32>,
) -> (i32, bool, bool) {
    if let Some(target_preset_id) = links.get(var_name).and_then(|map| map.get(&raw_value.to_string()))
        && let Some(&live_id) = preset_to_live.get(target_preset_id)
    {
        return (live_id, true, false);
    }
    let suspicious = raw_value.unsigned_abs() >= LARGE_ID_WARN_THRESHOLD as u32;
    (raw_value, false, suspicious)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn furni_id_links_detect_and_remap_references() {
        let room_to_preset = HashMap::from([(900_001, 1), (900_002, 2)]);
        let per_furni = HashMap::from([
            (1, BTreeMap::from([("target".into(), 900_002), ("score".into(), 5)])),
            (2, BTreeMap::from([("target".into(), 777_777)])),
        ]);
        let links = build_furni_id_links(&per_furni, &room_to_preset);
        assert_eq!(links["target"]["900002"], 2);
        assert!(!links.contains_key("score"));

        let preset_to_live = HashMap::from([(1, 500_001), (2, 500_002)]);
        assert_eq!(resolve_variable_value("target", 900_002, &links, &preset_to_live), (500_002, true, false));
        assert_eq!(resolve_variable_value("score", 5, &links, &preset_to_live), (5, false, false));
        assert_eq!(resolve_variable_value("target", 777_777, &links, &preset_to_live), (777_777, false, true));
    }
}
