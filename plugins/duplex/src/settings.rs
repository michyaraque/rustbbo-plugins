use plugins::prelude::*;
use plugins::ui::MenuPart;

use crate::build::Pace;
use crate::stock::{Part, Source};

const TILES: [Option<(i32, i32)>; 7] = [None, Some((1, 1)), Some((1, 2)), Some((2, 2)), Some((4, 4)), Some((6, 6)), Some((8, 8))];
const PLACING: [Option<u32>; 9] = [None, Some(100), Some(150), Some(200), Some(250), Some(300), Some(400), Some(600), Some(1_000)];
const MOVING: [u32; 8] = [40, 60, 80, 100, 150, 200, 300, 500];
const WIRED: [u32; 7] = [200, 300, 400, 500, 700, 1_000, 2_000];
const CHECKS: [u32; 5] = [0, 1, 2, 3, 5];
const USUAL_MOVING: u32 = 60;
const USUAL_WIRED: u32 = 300;

#[saved]
pub struct Options {
    pub source: Source,
    /// The size of the stacking tile, or any.
    pub tile: Option<(i32, i32)>,
    pub placing: Option<u32>,
    #[default(60)]
    pub moving: u32,
    #[default(300)]
    pub wired: u32,
    #[default(2)]
    pub checks: u32,
    #[default(true)]
    pub skips_missing: bool,
    #[default(true)]
    pub sets_wired: bool,
    /// Reuse matching furni already placed in the target room before taking from inventory/BC.
    #[default(false)]
    pub use_room_furni: bool,
    /// Apply saved room settings and existing room group settings during import (owner only).
    #[default(false)]
    pub apply_room_settings: bool,
    /// Apply saved floorplan layout during import (owner only, whole room presets at 0, 0).
    #[default(false)]
    pub apply_floorplan: bool,
    /// Export custom furni variable values and furni ID links.
    #[default(true)]
    pub saves_furni_vars: bool,
    pub part: Part,
    /// Whether what hangs on the walls is saved with a preset.
    #[default(true)]
    pub saves_walls: bool,
    /// Whether what is still to be built is seen through in the room.
    #[default(true)]
    pub shows_site: bool,
}

fn time(ms: u32, usual: u32) -> String {
    if ms == usual { format!("{ms} ms (normal)") } else { format!("{ms} ms") }
}

fn times(checks: u32) -> String {
    match checks {
        0 => "Never".into(),
        1 => "Once".into(),
        2 => "Twice (normal)".into(),
        _ => format!("{checks} times"),
    }
}

/// Ties a menu to one of some values. It says whether another one was picked.
fn pick<T: Copy + PartialEq>(menu: &mut MenuPart, value: &mut T, all: &[T], name: impl Fn(T) -> String) -> bool {
    let names: Vec<String> = all.iter().map(|one| name(*one)).collect();
    let mut chosen = name(*value);
    let is_picked = menu.pick_text(&mut chosen, &names);
    if let Some(at) = names.iter().position(|one| is_picked && *one == chosen) {
        *value = all[at];
    }
    is_picked
}

impl Options {
    pub fn pace(&self) -> Pace {
        Pace { placing: self.placing, moving: self.moving, wired: self.wired }
    }

    pub fn reset(&mut self) {
        let Self { source, part, saves_walls, shows_site, .. } = *self;
        *self = Self { source, part, saves_walls, shows_site, ..Self::default() };
    }

    pub fn pick_tile(&mut self, menu: &mut MenuPart) -> bool {
        let name = |(width, length)| format!("{width} x {length}");
        pick(menu, &mut self.tile, &TILES, |size| size.map_or_else(|| "Automatic".into(), name))
    }

    pub fn pick_placing(&mut self, menu: &mut MenuPart) -> bool {
        pick(menu, &mut self.placing, &PLACING, |ms| ms.map_or_else(|| "Automatic".into(), |ms| format!("{ms} ms")))
    }

    pub fn pick_moving(&mut self, menu: &mut MenuPart) -> bool {
        pick(menu, &mut self.moving, &MOVING, |ms| time(ms, USUAL_MOVING))
    }

    pub fn pick_wired(&mut self, menu: &mut MenuPart) -> bool {
        pick(menu, &mut self.wired, &WIRED, |ms| time(ms, USUAL_WIRED))
    }

    pub fn pick_checks(&mut self, menu: &mut MenuPart) -> bool {
        pick(menu, &mut self.checks, &CHECKS, times)
    }
}
