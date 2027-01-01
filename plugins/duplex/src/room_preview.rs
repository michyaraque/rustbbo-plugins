//! Exact Habbo 3D room preview using local scenery ghosts and native camera controls.
//!
//! Hides the current room locally (zero packets sent) and renders up to 5,000 preset floor and wall furni
//! through Habbo's native room engine at their exact coordinates, altitudes, directions, states, and recolorable tints.

use std::rc::Rc;

use plugins::prelude::*;

use crate::hangings;
use crate::look::{Kinds, direction_of};
use crate::pack::{Model, Piece};
use crate::turning::{self, Turn};
use crate::walls::{self, Corner};

/// Matches Rustbbo's per-plugin scenery ghost cap.
pub const MOST_GHOSTS: usize = 5_000;
/// Ghosts submitted per tick so large presets appear in ~200 ms without exceeding per-tick host call limits.
const GHOSTS_AT_ONCE: usize = 350;
/// Neutral dark studio backdrop while previewing a preset in isolation, in the room and in the window.
pub const BACKDROP: Color = Color::of(0x18_1c_24);
/// Standard Habbo wall top reference used for preset wall-item heights.
const WALL_TOP: f64 = 3.6;
/// Elevations above this are typically hidden control helpers (e.g. `z = 79`) and should not pull camera focus.
const SKY_Z: f64 = 40.0;
const OUTLIER_MIN: usize = 20;
const OUTLIER_IQR: f64 = 2.5;
const MIN_IQR: f64 = 4.0;
const PARTS: f64 = 10_000.0;

pub struct RoomPreview {
    ghosts: Vec<Ghost>,
    placed: usize,
    center_tile: Tile,
    center_z: f64,
    saved_zoom: Zoom,
    total_count: usize,
}

fn is_invisible_helper(class: &str) -> bool {
    class == "conf_invis_control" || class.starts_with("room_invisible_")
}

fn is_wired_class(class: &str) -> bool {
    class.starts_with("wf_")
}

/// What is seen of a preset: the tiles that only the wired use are not, unless it shows them or has nothing else.
pub fn visible(model: &Model) -> Vec<&Piece> {
    let class_of = |piece: &Piece| model.classes.get(piece.class).map(|(class, _)| &**class);
    let shows_invis = model.furni.iter().any(|piece| class_of(piece) == Some("conf_invis_control") && piece.state != 0);
    let has_visible = model.furni.iter().any(|piece| class_of(piece).is_some_and(|class| !is_invisible_helper(class)));
    let is_seen = |piece: &&Piece| match class_of(piece) {
        _ if !has_visible => true,
        Some("conf_invis_control") | None => false,
        Some(class) => shows_invis || !class.starts_with("room_invisible_"),
    };
    model.furni.iter().filter(is_seen).collect()
}

/// The wired go last, and of the others the highest ones hide the rest, so they go first.
pub fn by_sight(model: &Model, piece: &Piece) -> (bool, i64) {
    (model.classes.get(piece.class).is_some_and(|(class, _)| is_wired_class(class)), -(piece.at.z * PARTS) as i64)
}

fn median(mut values: Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn robust_span(mut values: Vec<f64>) -> Option<(f64, f64)> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    if values.len() < OUTLIER_MIN {
        return Some((values[0], *values.last()?));
    }
    let q1 = values[values.len() / 4];
    let q3 = values[(values.len() * 3) / 4];
    let iqr = (q3 - q1).max(MIN_IQR);
    let (lo, hi) = (q1 - OUTLIER_IQR * iqr, q3 + OUTLIER_IQR * iqr);
    let first = values.iter().copied().find(|v| *v >= lo).unwrap_or(values[0]);
    let last = values.iter().rev().copied().find(|v| *v <= hi).unwrap_or(*values.last()?);
    Some((first, last.max(first)))
}

fn framing(pieces: &[&Piece], classes: &[(Rc<str>, usize)]) -> (Tile, f64) {
    if pieces.is_empty() {
        return (Tile { x: 0, y: 0 }, 0.0);
    }
    let low: Vec<&Piece> = pieces.iter().copied().filter(|p| p.at.z <= SKY_Z).collect();
    let base: &[&Piece] = if low.is_empty() { pieces } else { &low };
    let (x0, x1) = robust_span(base.iter().map(|p| f64::from(p.at.x)).collect()).unwrap_or((0.0, 0.0));
    let (y0, y1) = robust_span(base.iter().map(|p| f64::from(p.at.y)).collect()).unwrap_or((0.0, 0.0));
    let in_core = |p: &&Piece| {
        let (x, y) = (f64::from(p.at.x), f64::from(p.at.y));
        x >= x0 && x <= x1 && y >= y0 && y <= y1
    };
    let deco: Vec<&Piece> = base
        .iter()
        .copied()
        .filter(|p| in_core(p) && classes.get(p.class).is_some_and(|(c, _)| !is_wired_class(c)))
        .collect();
    let pool: Vec<&Piece> = if !deco.is_empty() {
        deco
    } else {
        let core: Vec<&Piece> = base.iter().copied().filter(in_core).collect();
        if !core.is_empty() { core } else { base.to_vec() }
    };
    let cx = median(pool.iter().map(|p| f64::from(p.at.x)).collect()).round() as i32;
    let cy = median(pool.iter().map(|p| f64::from(p.at.y)).collect()).round() as i32;
    let cz = median(pool.iter().map(|p| p.at.z).collect());
    (Tile { x: cx, y: cy }, cz)
}

fn build_ghosts(model: &Model, kinds: &Kinds, turn: Turn) -> (Vec<Ghost>, Tile, f64, usize) {
    let orig_size = model.size();
    let turned = turning::model(model, kinds, turn);
    let mut floor = visible(&turned);
    let wall_rotated: Vec<_> = model
        .walls
        .iter()
        .filter_map(|hung| walls::turned(hung, turn.quarters(), orig_size))
        .collect();
    let total_count = floor.len() + wall_rotated.len();
    let (mut center_tile, mut center_z) = framing(&floor, &turned.classes);
    if floor.len() > MOST_GHOSTS {
        floor.sort_by_cached_key(|piece| by_sight(&turned, piece));
        floor.truncate(MOST_GHOSTS);
    }
    let mut ghosts = Vec::with_capacity((floor.len() + wall_rotated.len()).min(MOST_GHOSTS));
    for piece in &floor {
        let Some((class, _)) = turned.classes.get(piece.class) else { continue };
        let mut ghost = Ghost::new(&**class, (piece.at.x, piece.at.y))
            .direction(direction_of(piece.rotation))
            .state(piece.state)
            .height(piece.at.z as f32);
        if let Some(&[r, g, b]) = turned.colours.get(&piece.id) {
            ghost = ghost.tint(Color::rgb(r, g, b));
        }
        ghosts.push(ghost);
    }
    let corner = Corner { tile: (0, 0), base: 0, wall_top: WALL_TOP };
    for hung in &wall_rotated {
        if ghosts.len() >= MOST_GHOSTS {
            break;
        }
        let hook = corner.hook(hung);
        ghosts.push(hangings::solid_ghost(hung, hook, WALL_TOP));
    }
    if floor.is_empty() && !ghosts.is_empty() {
        let cx = median(ghosts.iter().map(|g| f64::from(g.tile.x)).collect()).round() as i32;
        let cy = median(ghosts.iter().map(|g| f64::from(g.tile.y)).collect()).round() as i32;
        let cz = median(ghosts.iter().filter_map(|g| g.height.map(f64::from)).collect());
        (center_tile, center_z) = (Tile { x: cx, y: cy }, cz);
    }
    (ghosts, center_tile, center_z, total_count)
}

fn hide_current_room() {
    let hide = Paint::new().hide();
    Scenery.paint(&Things::Furni, &hide);
    Scenery.paint(&Things::Users, &hide);
    Scenery.paint(&Things::Me, &hide);
    Scenery.paint(&Things::Bots, &hide);
    Scenery.paint(&Things::Pets, &hide);
    Scenery.hide_floor();
    Scenery.hide_walls();
    Scenery.background(BACKDROP);
}

impl RoomPreview {
    /// Hides the current room locally, spawns the preset as native 3D ghosts, centres on the main build,
    /// and zooms out to 50% so large rooms are visible in full.
    pub fn start(model: &Model, kinds: &Kinds, turn: Turn) -> Self {
        let saved_zoom = Camera.zoom();
        let (ghosts, center_tile, center_z, total_count) = build_ghosts(model, kinds, turn);
        hide_current_room();
        let mut preview = Self { ghosts, placed: 0, center_tile, center_z, saved_zoom, total_count };
        preview.step();
        preview.center_camera();
        Camera.set_zoom(Zoom::Half);
        preview
    }

    /// Rebuilds the 3D preview after rotating, keeping the room hidden and preserving the current zoom.
    pub fn rebuild(&mut self, model: &Model, kinds: &Kinds, turn: Turn) {
        Scenery.remove_ghosts();
        let (ghosts, center_tile, center_z, total_count) = build_ghosts(model, kinds, turn);
        self.ghosts = ghosts;
        self.placed = 0;
        self.center_tile = center_tile;
        self.center_z = center_z;
        self.total_count = total_count;
        self.step();
        self.center_camera();
    }

    /// Submits the next batch of ghosts. No-op once every ghost has been placed.
    pub fn step(&mut self) {
        if self.placed >= self.ghosts.len() {
            return;
        }
        let end = (self.placed + GHOSTS_AT_ONCE).min(self.ghosts.len());
        for ghost in &self.ghosts[self.placed..end] {
            ghost.show();
        }
        self.placed = end;
    }

    /// Centres the room camera on the preset's main decorative core and median elevation.
    pub fn center_camera(&self) {
        let scale = hangings::scale();
        Camera.look_at(self.center_tile);
        let room_z = f64::from(Room.floor_height(self.center_tile).unwrap_or(0.0));
        let dy = ((self.center_z - room_z) * 32.0 * scale).round() as i32;
        if dy != 0 {
            Camera.move_by(0, dy);
        }
    }

    pub fn step_zoom(delta: i32) {
        let current = Camera.zoom();
        let index = Zoom::ALL.iter().position(|&z| z == current).unwrap_or(1) as i32;
        let next = (index + delta).clamp(0, Zoom::ALL.len() as i32 - 1) as usize;
        if Zoom::ALL[next] != current {
            Camera.set_zoom(Zoom::ALL[next]);
        }
    }

    pub fn can_zoom_out() -> bool {
        Camera.zoom() != Zoom::Half
    }

    pub fn can_zoom_in() -> bool {
        Camera.zoom() != Zoom::Sixteen
    }

    pub fn help(&self) -> String {
        let mut text = Hotel.translate("3D preview (exact Habbo render). Drag to move, Ctrl+wheel or -/+ to zoom, Esc to close.");
        if self.placed < self.ghosts.len() {
            text += " ";
            text += &Hotel.translate(format!("Loading: {} of {}.", self.placed, self.ghosts.len()));
        } else if self.total_count > self.ghosts.len() {
            text += " ";
            text += &Hotel.translate(format!("Showing {} of {} furni.", self.ghosts.len(), self.total_count));
        }
        text
    }

    /// Restores the original room scenery and camera zoom.
    pub fn clear(&self) {
        Scenery.clean_all();
        Camera.reset();
        if self.saved_zoom != Zoom::Normal {
            Camera.set_zoom(self.saved_zoom);
        }
    }
}
