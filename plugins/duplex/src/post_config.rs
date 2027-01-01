//! Per-furni Post-Config overrides:
//! lets the player bind any preset furni to a specific existing furni in the room,
//! substitute its class name, or skip placing it altogether.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Override applied to one preset furni before building.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FurniOverride {
    /// Reuse a specific live furni already in the target room instead of placing a new one.
    ReuseExisting(i32),
    /// Substitute another furni class when placing this item.
    SubstituteClass(String),
    /// Skip placing this furni.
    Skip,
}

/// Collection of overrides keyed by preset furni ID (`PresetFurni.id`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PostConfig {
    pub overrides: BTreeMap<i32, FurniOverride>,
}

impl PostConfig {
    pub fn is_empty(&self) -> bool {
        self.overrides.is_empty()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.overrides.len()
    }

    pub fn clear(&mut self) {
        self.overrides.clear();
    }

    pub fn get(&self, preset_furni_id: i32) -> Option<&FurniOverride> {
        self.overrides.get(&preset_furni_id)
    }

    pub fn set(&mut self, preset_furni_id: i32, rule: FurniOverride) {
        self.overrides.insert(preset_furni_id, rule);
    }

    pub fn toggle_skip(&mut self, preset_furni_id: i32) {
        match self.overrides.get(&preset_furni_id) {
            Some(FurniOverride::Skip) => {
                self.overrides.remove(&preset_furni_id);
            }
            _ => {
                self.overrides.insert(preset_furni_id, FurniOverride::Skip);
            }
        }
    }

    /// Returns all live room furni IDs explicitly reserved by `ReuseExisting` overrides.
    pub fn reserved_live_ids(&self) -> Vec<i32> {
        self.overrides
            .values()
            .filter_map(|rule| match rule {
                FurniOverride::ReuseExisting(id) => Some(*id),
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_toggle_and_report_reserved_ids() {
        let mut config = PostConfig::default();
        config.set(1, FurniOverride::ReuseExisting(501));
        config.toggle_skip(2);
        assert_eq!(config.len(), 2);
        assert_eq!(config.reserved_live_ids(), vec![501]);
        assert_eq!(config.get(2), Some(&FurniOverride::Skip));
        config.toggle_skip(2);
        assert_eq!(config.get(2), None);
    }
}
