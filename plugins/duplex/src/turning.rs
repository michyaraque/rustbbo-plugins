//! Turning a preset before it is built: its furni, how the wired remember them, and the wired that say a direction or an area.

use std::collections::{HashMap, HashSet};

use plugins::prelude::*;

use crate::format::{Preset, PresetFurni, Spot};
use crate::look::{Kinds, turned};
use crate::pack::Model;
use crate::special::SpecialData;
use crate::wired::WiredKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Choice)]
pub enum Turn {
    #[default]
    #[label("Not turned")]
    None,
    #[label("90° right")]
    Right,
    #[label("180°")]
    Half,
    #[label("90° left")]
    Left,
}

impl Turn {
    /// How many quarters of a turn to the right.
    pub fn quarters(self) -> i32 {
        self as i32
    }

    pub fn next(self) -> Self {
        match self {
            Self::None => Self::Right,
            Self::Right => Self::Half,
            Self::Half => Self::Left,
            Self::Left => Self::None,
        }
    }

    pub fn previous(self) -> Self {
        self.next().next().next()
    }
}

/// Where each kind of furni can look, for those that are known.
pub type Facings = HashMap<String, Vec<i32>>;

const DIRECTIONS: i32 = 8;
const AREAS: [&str; 2] = ["wf_slc_furni_area", "wf_slc_users_area"];
const NEIGHBORHOODS: [&str; 2] = ["wf_slc_furni_neighborhood", "wf_slc_users_neighborhood"];

/// It shows the values of a variable on a tile of the room, which is that of the wired itself until another one is chosen.
const LEADERBOARD: &str = "wf_xtra_var_leaderboard";
/// Where the tile of a leaderboard is in its options.
const BOARD_TILE: usize = 10;

fn is_area(class: &str) -> bool {
    AREAS.contains(&class)
}

/// Whether its settings name tiles of the room, which are elsewhere where the preset is built.
pub fn names_tiles(class: &str) -> bool {
    is_area(class) || class == LEADERBOARD
}

fn board_tile(options: &mut [i32]) -> Option<(&mut i32, &mut i32)> {
    match options.get_mut(BOARD_TILE..) {
        Some([x, y, ..]) => Some((x, y)),
        _ => None,
    }
}

/// The tiles of what is turned, and how much.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub size: (i32, i32),
    pub quarters: i32,
}

impl Frame {
    /// Where the first tile of something of this size goes, with the size that it has before.
    fn corner(self, (mut x, mut y): (i32, i32), (mut width, mut length): (i32, i32)) -> (i32, i32) {
        let mut size = self.size;
        for _ in 0..self.quarters {
            (x, y) = (size.1 - y - length, x);
            (width, length) = (length, width);
            size = (size.1, size.0);
        }
        (x, y)
    }

    /// A step, or a tile from the middle.
    fn step(self, step: (i32, i32)) -> (i32, i32) {
        (0..self.quarters).fold(step, |(x, y), _| (-y, x))
    }

    fn direction(self, direction: i32) -> i32 {
        (direction + 2 * self.quarters).rem_euclid(DIRECTIONS)
    }

    /// The same, or the nearest thing that a furni can do: what looks the same from both sides only has half of the directions.
    fn facing(self, direction: i32, facings: Option<&Vec<i32>>) -> i32 {
        let wanted = self.direction(direction);
        let Some(facings) = facings.filter(|facings| !facings.is_empty() && !facings.contains(&wanted)) else { return wanted };
        let back = (wanted + DIRECTIONS / 2) % DIRECTIONS;
        if facings.contains(&back) { back } else { direction }
    }
}

/// The tiles that a preset takes, with all of its furni.
fn size(furni: impl Iterator<Item = ((i32, i32), (i32, i32))>) -> (i32, i32) {
    furni.fold((0, 0), |(width, length), ((x, y), size)| (width.max(x + size.0), length.max(y + size.1)))
}

/// The preset that is seen before it is built. It gives back its size too.
pub fn model(model: &Model, kinds: &Kinds, turn: Turn) -> Model {
    // Each kind is looked for only once, as thousands of furni are of a few ones.
    let sizes: Vec<_> = model.classes.iter().map(|(class, _)| kinds.size(class)).collect();
    let size_of = |class: usize, rotation| sizes.get(class).map_or((1, 1), |size| turned(*size, rotation));
    let all = model.furni.iter().map(|piece| ((piece.at.x, piece.at.y), size_of(piece.class, piece.rotation)));
    let frame = Frame { size: size(all), quarters: turn.quarters() };
    let mut furni = model.furni.clone();
    for piece in &mut furni {
        (piece.at.x, piece.at.y) = frame.corner((piece.at.x, piece.at.y), size_of(piece.class, piece.rotation));
        piece.rotation = frame.direction(piece.rotation);
    }
    Model {
        classes: model.classes.clone(),
        furni,
        walls: model.walls.clone(),
        colours: model.colours.clone(),
        has_room_layout: model.has_room_layout,
        has_room_settings: model.has_room_settings,
        has_group: model.has_group,
    }
}

#[derive(Debug)]
pub struct Turned {
    pub preset: Preset,
    /// The size it had.
    pub size: (i32, i32),
    /// How many furni look to another side than they should, because they cannot look there.
    pub stiff: usize,
    /// How many areas of the wired stay as they were: it is not known where they were.
    pub lost_areas: usize,
}

/// Puts the bits of the tiles around the middle, which are in a spiral, where they go.
fn turn_tiles(frame: Frame, words: &mut [i32]) {
    const BITS: usize = i32::BITS as usize;
    let spiral = spiral(words.len() * BITS);
    let ranks: HashMap<(i32, i32), usize> = spiral.iter().enumerate().map(|(rank, tile)| (*tile, rank)).collect();
    let before = words.to_vec();
    words.fill(0);
    for (rank, tile) in spiral.iter().enumerate().filter(|(rank, _)| before[rank / BITS] >> (rank % BITS) & 1 == 1) {
        let rank = ranks.get(&frame.step(*tile)).copied().unwrap_or(rank);
        words[rank / BITS] |= 1 << (rank % BITS);
    }
}

/// The tiles from the middle outwards, as the wired count them.
fn spiral(count: usize) -> Vec<(i32, i32)> {
    let (mut tiles, mut at, mut step) = (Vec::with_capacity(count), (0, 0), (1, 0));
    for run in 1.. {
        for _ in 0..2 {
            for _ in 0..run {
                if tiles.len() == count {
                    return tiles;
                }
                tiles.push(at);
                at = (at.0 + step.0, at.1 + step.1);
            }
            step = (step.1, -step.0);
        }
    }
    tiles
}

/// Turns what a wired says of a direction. It says whether it could.
fn turn_options(frame: Frame, class: &str, options: &mut [i32], origin: Option<Spot>) -> bool {
    let direction = |option: &mut i32| {
        if (0..DIRECTIONS).contains(option) {
            *option = frame.direction(*option);
        }
    };
    match (class, options) {
        // To the sides or up and down, then the four straight ones and then the four between them.
        ("wf_act_move_rotate", [way, ..]) => {
            *way = match *way {
                2 | 3 if frame.quarters % 2 == 1 => 5 - *way,
                4..=7 => 4 + (*way - 4 + frame.quarters) % 4,
                8..=11 => 8 + (*way - 8 + frame.quarters) % 4,
                other => other,
            }
        }
        ("wf_act_move_to_dir" | "wf_act_move_furni_to", [way, ..]) => direction(way),
        ("wf_act_move_rotate_user", [way, look, ..]) => {
            direction(way);
            direction(look);
        }
        ("wf_act_rel_mov", [across, along, ..])
        | ("wf_act_move_furni_as_group", [_, across, along, ..])
        | ("wf_act_place_furni", [_, _, _, across, along, ..]) => (*across, *along) = frame.step((*across, *along)),
        // Which of both differences count for how far a projectile goes.
        ("wf_xtra_rotate_to_dir", [_, _, _, _, _, _, across, along, ..]) if frame.quarters % 2 == 1 => std::mem::swap(across, along),
        ("wf_cnd_actor_dir", [sides, ..]) => {
            let is_on = |side: &i32| *sides >> side & 1 == 1;
            *sides = (0..DIRECTIONS).filter(is_on).fold(0, |all, side| all | 1 << frame.direction(side));
        }
        (class, [x, y, width, length, ..]) if is_area(class) => {
            let Some(origin) = origin else { return *width == 0 || *length == 0 };
            let (new_x, new_y) = frame.corner((*x - origin.x, *y - origin.y), (*width, *length));
            (*x, *y) = (new_x + origin.x, new_y + origin.y);
            if frame.quarters % 2 == 1 {
                std::mem::swap(width, length);
            }
        }
        (LEADERBOARD, options) => {
            if let Some(((x, y), origin)) = board_tile(options).zip(origin) {
                let (new_x, new_y) = frame.corner((*x - origin.x, *y - origin.y), (1, 1));
                (*x, *y) = (new_x + origin.x, new_y + origin.y);
            }
        }
        (class, [_, x, y, tiles @ ..]) if NEIGHBORHOODS.contains(&class) => {
            (*x, *y) = frame.step((*x, *y));
            turn_tiles(frame, tiles);
        }
        _ => {}
    }
    true
}

/// Turns all but the walls, which depend on the room.
pub fn preset(mut preset: Preset, kinds: &Kinds, facings: &Facings, turn: Turn) -> Turned {
    let size_of = |furni: &PresetFurni, rotation| turned(kinds.size(&furni.class_name), rotation);
    let all = preset.furni.iter().map(|furni| ((furni.location.x, furni.location.y), size_of(furni, furni.rotation)));
    let frame = Frame { size: size(all), quarters: turn.quarters() };
    let mut result = Turned { preset: Preset::default(), size: frame.size, stiff: 0, lost_areas: 0 };
    if turn == Turn::None {
        result.preset = preset;
        return result;
    }
    let before: HashMap<i32, PresetFurni> = preset.furni.iter().map(|furni| (furni.id, furni.clone())).collect();
    for furni in &mut preset.furni {
        let own = size_of(furni, furni.rotation);
        (furni.location.x, furni.location.y) = frame.corner((furni.location.x, furni.location.y), own);
        let rotation = frame.facing(furni.rotation, facings.get(&furni.class_name));
        // What looks the same from all sides has nowhere else to look.
        let has_sides = facings.get(&furni.class_name).is_some_and(|facings| facings.len() > 1);
        result.stiff += usize::from(has_sides && rotation % 4 != frame.direction(furni.rotation) % 4);
        furni.rotation = rotation;
    }
    for binding in &mut preset.bindings {
        let Some(furni) = before.get(&binding.furni_id) else { continue };
        let own = size_of(furni, binding.rotation.unwrap_or(furni.rotation));
        binding.location = binding.location.map(|spot| {
            let (x, y) = frame.corner((spot.x, spot.y), own);
            Spot { x, y }
        });
        binding.rotation = binding.rotation.map(|rotation| frame.facing(rotation, facings.get(&furni.class_name)));
    }
    let origin = preset.origin;
    for kind in WiredKind::ALL {
        for wired in preset.wired.of_mut(kind) {
            let class = before.get(&wired.wired_id).map_or("", |furni| &furni.class_name);
            result.lost_areas += usize::from(!turn_options(frame, class, &mut wired.options, origin));
        }
    }
    for entry in &mut preset.specials {
        if let SpecialData::AreaHide(spec) = &mut entry.data
            && spec.width > 0
            && spec.length > 0
        {
            (spec.root_x, spec.root_y) = frame.corner((spec.root_x, spec.root_y), (spec.width, spec.length));
            if frame.quarters % 2 == 1 {
                std::mem::swap(&mut spec.width, &mut spec.length);
            }
        }
    }
    result.preset = preset;
    result
}

/// Takes the tile of each leaderboard to where the preset is built, or to the leaderboard itself when it is not known where it was.
fn move_boards(preset: &mut Preset, (root_x, root_y): (i32, i32)) {
    let boards = preset.furni.iter().filter(|furni| furni.class_name == LEADERBOARD);
    let boards: HashMap<i32, (i32, i32)> = boards.map(|furni| (furni.id, (furni.location.x, furni.location.y))).collect();
    for wired in &mut preset.wired.addons {
        let Some(&(own_x, own_y)) = boards.get(&wired.wired_id) else { continue };
        let Some((x, y)) = board_tile(&mut wired.options) else { continue };
        let (from_x, from_y) = preset.origin.map_or((own_x, own_y), |origin| (*x - origin.x, *y - origin.y));
        (*x, *y) = (from_x + root_x, from_y + root_y);
    }
}

/// Takes the areas of the wired to where the preset is built, as far as there is a room, and the tiles that the others name.
pub fn move_areas(preset: &mut Preset, (root_x, root_y): (i32, i32), (width, length): (i32, i32)) {
    move_boards(preset, (root_x, root_y));
    let Some(origin) = preset.origin else { return };
    let areas: HashSet<i32> = preset.furni.iter().filter(|furni| is_area(&furni.class_name)).map(|furni| furni.id).collect();
    for wired in preset.wired.selectors.iter_mut().filter(|wired| areas.contains(&wired.wired_id)) {
        let [x, y, wide, long, ..] = &mut wired.options[..] else { continue };
        if *wide == 0 || *long == 0 {
            continue;
        }
        let (from_x, from_y) = (*x - origin.x + root_x, *y - origin.y + root_y);
        let (to_x, to_y) = ((from_x + *wide).min(width), (from_y + *long).min(length));
        let (new_x, new_y) = (from_x.max(0), from_y.max(0));
        if to_x > new_x && to_y > new_y {
            (*x, *y, *wide, *long) = (new_x, new_y, to_x - new_x, to_y - new_y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{Binding, Location, WiredBox};
    use crate::look::Kind;

    const RIGHT: Frame = Frame { size: (5, 3), quarters: 1 };

    fn kinds() -> Kinds {
        let kind = |class: &str, size| Kind { class: class.into(), name: class.into(), size, is_lent: true, colour: None };
        Kinds::new([kind("sofa", (1, 3)), kind("chair", (1, 1)), kind("table", (2, 1))])
    }

    fn furni(id: i32, class: &str, (x, y): (i32, i32), rotation: i32) -> PresetFurni {
        PresetFurni { id, class_name: class.into(), location: Location { x, y, z: 0.0 }, rotation, ..PresetFurni::default() }
    }

    fn tiles(preset: &Preset) -> Vec<(i32, i32, i32)> {
        preset.furni.iter().map(|furni| (furni.location.x, furni.location.y, furni.rotation)).collect()
    }

    #[test]
    fn each_furni_goes_round_with_the_tiles_it_takes() {
        let one = Preset {
            furni: vec![furni(1, "sofa", (0, 0), 0), furni(2, "chair", (4, 2), 2), furni(3, "table", (1, 0), 0)],
            bindings: vec![Binding {
                furni_id: 1,
                wired_id: 2,
                location: Some(Spot { x: 2, y: 0 }),
                rotation: Some(2),
                ..Binding::default()
            }],
            ..Preset::default()
        };
        let right = preset(one.clone(), &kinds(), &Facings::new(), Turn::Right);
        assert_eq!((tiles(&right.preset), right.size), (vec![(0, 0, 2), (0, 4, 4), (2, 1, 2)], (5, 3)));
        assert_eq!((right.preset.bindings[0].location, right.preset.bindings[0].rotation), (Some(Spot { x: 2, y: 2 }), Some(4)));
        let again = (0..3).fold(right.preset, |one, _| preset(one, &kinds(), &Facings::new(), Turn::Right).preset);
        assert_eq!(again, one, "four times is the same");
        let half = preset(one.clone(), &kinds(), &Facings::new(), Turn::Half).preset;
        assert_eq!(preset(half, &kinds(), &Facings::new(), Turn::Half).preset, one);
        let left = preset(one.clone(), &kinds(), &Facings::new(), Turn::Left).preset;
        assert_eq!(preset(left, &kinds(), &Facings::new(), Turn::Right).preset, one);
    }

    #[test]
    fn a_furni_looks_where_it_can() {
        let all = vec![furni(1, "table", (0, 0), 2), furni(2, "chair", (3, 0), 0), furni(3, "sofa", (4, 0), 0)];
        let one = Preset { furni: all, ..Preset::default() };
        let facings = Facings::from([("table".to_owned(), vec![0, 2]), ("chair".to_owned(), vec![0]), ("sofa".to_owned(), vec![0, 4])]);
        let right = preset(one, &kinds(), &facings, Turn::Right);
        assert_eq!(
            (tiles(&right.preset).iter().map(|(.., rotation)| *rotation).collect::<Vec<_>>(), right.stiff),
            (vec![0, 0, 0], 1),
            "only the sofa has sides"
        );
    }

    #[test]
    fn the_wired_go_the_other_way() {
        let turned = |class, options: &[i32]| {
            let mut options = options.to_vec();
            assert!(turn_options(RIGHT, class, &mut options, Some(Spot { x: 10, y: 20 })));
            options
        };
        assert_eq!([0, 1, 2, 3, 4, 7, 8, 11].map(|way| turned("wf_act_move_rotate", &[way, 1])[0]), [0, 1, 3, 2, 5, 4, 9, 8]);
        assert_eq!(turned("wf_act_move_to_dir", &[7, 1]), [1, 1]);
        assert_eq!(turned("wf_act_move_rotate_user", &[-1, 9]), [-1, 9]);
        assert_eq!(turned("wf_act_move_rotate_user", &[0, 6]), [2, 0]);
        assert_eq!(turned("wf_act_move_furni_to", &[6, 2]), [0, 2]);
        assert_eq!(turned("wf_act_rel_mov", &[0, -3]), [3, 0], "from up to the right");
        assert_eq!(turned("wf_act_move_furni_as_group", &[1, 0, -3]), [1, 3, 0]);
        assert_eq!(turned("wf_act_place_furni", &[0, 1, 2, 4, 1, 50, 0]), [0, 1, 2, -1, 4, 50, 0]);
        assert_eq!(turned("wf_xtra_rotate_to_dir", &[1, 1, 0, 0, 100, -20, 1, 0, 0]), [1, 1, 0, 0, 100, -20, 0, 1, 0]);
        assert_eq!(turned("wf_cnd_actor_dir", &[0b1000_0001]), [0b0000_0110]);
        assert_eq!(turned("wf_slc_users_area", &[11, 20, 3, 1]), [12, 21, 1, 3]);
        assert_eq!(turned("chair", &[3]), [3]);
        assert!(!turn_options(RIGHT, "wf_slc_furni_area", &mut [11, 20, 3, 1], None));
        assert_eq!(turned(LEADERBOARD, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 14, 20, 1, 50]), [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 24, 1, 50]);
        assert_eq!(turned(LEADERBOARD, &[0, 1]), [0, 1]);
    }

    #[test]
    fn the_tiles_around_a_wired_go_round() {
        let ranks = spiral(480);
        assert_eq!(ranks[..9], [(0, 0), (1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1), (1, 1)]);
        let mut options = vec![0; 18];
        (options[1], options[2]) = (2, -1);
        options[3] = 0b1011;
        let before = options.clone();
        turn_options(RIGHT, "wf_slc_furni_neighborhood", &mut options, None);
        assert_eq!((options[1], options[2], options[3]), (1, 2, 0b1000_0011), "right goes down and up goes right");
        (0..3).for_each(|_| _ = turn_options(RIGHT, "wf_slc_furni_neighborhood", &mut options, None));
        assert_eq!(options, before);
    }

    #[test]
    fn an_area_goes_with_the_preset() {
        let area = |options: &[i32]| WiredBox { wired_id: 1, options: options.to_vec(), ..WiredBox::default() };
        let moved = |options: &[i32], origin, root| {
            let mut one = Preset { furni: vec![furni(1, "wf_slc_furni_area", (0, 0), 0)], origin, ..Preset::default() };
            one.wired.selectors = vec![area(options)];
            move_areas(&mut one, root, (12, 9));
            one.wired.selectors[0].options.clone()
        };
        let origin = Some(Spot { x: 5, y: 5 });
        assert_eq!(moved(&[6, 5, 2, 3], origin, (1, 2)), [2, 2, 2, 3]);
        assert_eq!(moved(&[3, 5, 4, 9], origin, (1, 2)), [0, 2, 3, 7], "only what is in the room");
        assert_eq!(moved(&[3, 5, 4, 9], None, (1, 2)), [3, 5, 4, 9]);
        assert_eq!(moved(&[0, 0, 0, 0], origin, (1, 2)), [0, 0, 0, 0]);
    }

    #[test]
    fn a_leaderboard_shows_where_the_preset_is() {
        let moved = |origin| {
            let mut one = Preset { furni: vec![furni(1, LEADERBOARD, (3, 1), 0)], origin, ..Preset::default() };
            let options = vec![0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 6, 1, 50];
            one.wired.addons = vec![WiredBox { wired_id: 1, options, ..WiredBox::default() }];
            move_areas(&mut one, (10, 20), (30, 30));
            one.wired.addons[0].options[10..].to_vec()
        };
        assert_eq!(moved(Some(Spot { x: 5, y: 5 })), [14, 21, 1, 50]);
        assert_eq!(moved(None), [13, 21, 1, 50], "on the wired itself when it is not known where the room was");
    }

    #[test]
    fn a_wired_keeps_its_settings() {
        let area = WiredBox { wired_id: 1, options: vec![3, 4, 0, 0], ..WiredBox::default() };
        let mut one = Preset { furni: vec![furni(1, "wf_slc_furni_area", (0, 0), 0)], ..Preset::default() };
        one.wired.selectors = vec![area.clone()];
        let turned = preset(one.clone(), &kinds(), &Facings::new(), Turn::Left);
        assert_eq!((turned.preset.wired.selectors, turned.lost_areas), (vec![area], 0), "no area is chosen in it");
        one.wired.selectors[0].options = vec![3, 4, 1, 1];
        assert_eq!(preset(one, &kinds(), &Facings::new(), Turn::Left).lost_areas, 1);
    }
}
