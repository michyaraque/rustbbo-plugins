//! What some wired remember of their furni: how each one was when the wired was saved.

use std::collections::{HashMap, HashSet};

use crate::format::{Binding, Preset, PresetFurni, Spot};
use crate::wired::WiredKind;

const NOTHING: &str = "N";
/// They say in their options whether they keep the state, the direction, the tile and the height.
const SNAPSHOTS: [&str; 4] = ["wf_act_match_to_sshot", "wf_cnd_match_snapshot", "wf_cnd_not_match_snap", "test_cnd_not_match_snap"];
/// It puts another furni where the one that is chosen was.
const TEMPORARY: &str = "wf_act_place_furni";
/// It waits for any state, or for the one that its furni had.
const NEW_STATE: &str = "wf_trg_stuff_state";

pub fn remembers(class: &str) -> bool {
    SNAPSHOTS.contains(&class) || class == TEMPORARY || class == NEW_STATE
}

/// Whether it keeps the state, the direction, the tile and the height.
fn kept(class: &str, options: &[i32]) -> [bool; 4] {
    match class {
        TEMPORARY => [true; 4],
        NEW_STATE => [options.first() == Some(&1), false, false, false],
        _ if SNAPSHOTS.contains(&class) => std::array::from_fn(|index| options.get(index) == Some(&1)),
        _ => [false; 4],
    }
}

/// From `id,state,direction,x,y,altitude;…`, with an `N` for what it does not keep.
pub fn read(wired_id: i32, config: &str) -> Vec<Binding> {
    let one = |text: &str| {
        let parts: Vec<&str> = text.split(',').collect();
        let number = |index: usize| parts.get(index).filter(|part| **part != NOTHING)?.trim().parse::<i32>().ok();
        let location = number(3).zip(number(4)).map(|(x, y)| Spot { x, y });
        let state = parts.get(1).filter(|state| **state != NOTHING).map(|state| (*state).to_owned());
        // What hangs on the walls has a negative number, and its place is said in another way.
        Some(Binding { furni_id: number(0).filter(|id| *id > 0)?, wired_id, location, rotation: number(2), altitude: number(5), state })
    };
    config.split(';').filter_map(one).collect()
}

/// How a furni is at home, as far as it is kept.
fn at_home(furni: &PresetFurni, wired_id: i32, [state, direction, tile, height]: [bool; 4]) -> Binding {
    Binding {
        furni_id: furni.id,
        wired_id,
        location: tile.then_some(Spot { x: furni.location.x, y: furni.location.y }),
        rotation: direction.then_some(furni.rotation),
        altitude: height.then_some((furni.location.z * 100.0).round() as i32),
        state: furni.state.clone().filter(|_| state),
    }
}

/// A preset that does not say how a wired remembers a furni means the way it is at home. Without it the wired would remember the pile
/// where they are all placed first.
pub fn fill(preset: &mut Preset) {
    let furni: HashMap<i32, &PresetFurni> = preset.furni.iter().map(|furni| (furni.id, furni)).collect();
    let mut known: HashSet<(i32, i32)> = preset.bindings.iter().map(|binding| (binding.wired_id, binding.furni_id)).collect();
    let mut missing = Vec::new();
    for kind in WiredKind::ALL {
        for wired in preset.wired.of_mut(kind) {
            let class = furni.get(&wired.wired_id).map_or("", |own| &own.class_name);
            if !remembers(class) {
                continue;
            }
            // This is of the furni of the room where it was saved.
            wired.config.clear();
            let kept = kept(class, &wired.options);
            if !kept.contains(&true) {
                continue;
            }
            let homes = wired.items.iter().filter_map(|id| furni.get(id));
            missing.extend(homes.filter(|one| known.insert((wired.wired_id, one.id))).map(|one| at_home(one, wired.wired_id, kept)));
        }
    }
    preset.bindings.extend(missing);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{Location, WiredBox, Wireds};

    #[test]
    fn what_a_wired_remembers_is_read() {
        let read = read(7, "5,1,2,3,4,150;6,N,N,N,N,N;-7,0,3,8,16,360,l;what");
        let whole = Binding {
            furni_id: 5,
            wired_id: 7,
            location: Some(Spot { x: 3, y: 4 }),
            rotation: Some(2),
            altitude: Some(150),
            state: Some("1".into()),
        };
        assert_eq!(read, [whole, Binding { furni_id: 6, wired_id: 7, ..Binding::default() }]);
    }

    #[test]
    fn what_a_preset_does_not_say_is_as_at_home() {
        let furni = |id, class: &str| PresetFurni {
            id,
            class_name: class.into(),
            location: Location { x: id, y: 2, z: 1.295 },
            rotation: 4,
            state: Some("3".into()),
            ..PresetFurni::default()
        };
        let classes = ["wf_act_match_to_sshot", "wf_act_place_furni", "wf_act_toggle_state", "chair", "dice"];
        let wired = |wired_id, options: &[i32]| WiredBox {
            wired_id,
            options: options.to_vec(),
            config: "812,0,0,1,1,0".into(),
            items: vec![4, 5, 99],
            ..WiredBox::default()
        };
        let effects = vec![wired(1, &[1, 0, 1, 0, 0]), wired(2, &[0, 0, 0]), wired(3, &[1])];
        let told = Binding { furni_id: 4, wired_id: 1, rotation: Some(6), ..Binding::default() };
        let mut preset = Preset {
            furni: (1..).zip(classes).map(|(id, class)| furni(id, class)).collect(),
            bindings: vec![told.clone()],
            wired: Wireds { effects, ..Wireds::default() },
            ..Preset::default()
        };
        fill(&mut preset);
        let home = |furni_id, wired_id| Binding {
            furni_id,
            wired_id,
            location: Some(Spot { x: furni_id, y: 2 }),
            rotation: Some(4),
            altitude: Some(130),
            state: Some("3".into()),
        };
        let some = Binding { rotation: None, altitude: None, ..home(5, 1) };
        assert_eq!(preset.bindings, [told, some, home(4, 2), home(5, 2)], "only what is kept and is not known");
        assert_eq!([0, 1, 2].map(|index| preset.wired.effects[index].config.is_empty()), [true, true, false]);
        let before = preset.clone();
        fill(&mut preset);
        assert_eq!(preset, before);
    }
}
