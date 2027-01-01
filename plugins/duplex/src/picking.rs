//! Choosing a place in the room with the pointer.

use std::collections::BTreeSet;

use plugins::prelude::*;

use crate::area::Area;
use crate::look::RoomLook;
use crate::placement::{FITS, Placement};

/// The marks over the room are 500 at most.
const MOST_PAINTED: i32 = 400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Goal {
    /// Where the preset begins.
    Root,
    /// Where the furni are dropped in this room.
    Drop,
    /// The area to save with this name.
    Corners(String),
    /// Which furni to save with this name.
    Furni(String),
    /// Pick an existing room furni to reuse for this preset furni ID (Post-Config).
    BindFurni(i32),
}

pub struct Picking {
    pub goal: Goal,
    /// What is seen where the preset would be built.
    pub placement: Option<Placement>,
    first: Option<(i32, i32)>,
    tile: Option<(i32, i32)>,
    pub floor: RoomLook,
    /// The furni that are chosen one by one.
    chosen: BTreeSet<FurniId>,
}

impl Picking {
    pub fn new(goal: Goal, floor: RoomLook) -> Self {
        Self { goal, placement: None, first: None, tile: None, floor, chosen: BTreeSet::new() }
    }

    pub fn placing(placement: Placement, floor: RoomLook) -> Self {
        Self { placement: Some(placement), ..Self::new(Goal::Root, floor) }
    }

    pub fn follow(&mut self, tile: Option<Tile>, now: Duration) {
        if let Some(placement) = &mut self.placement {
            placement.follow(tile, now, &self.floor);
        } else if let Some(tile) = tile {
            self.tile = Some((tile.x, tile.y));
        }
    }

    /// Whether they are clicked one by one.
    pub fn is_of_furni(&self) -> bool {
        matches!(self.goal, Goal::Furni(_))
    }

    pub fn is_bind_furni(&self) -> bool {
        matches!(self.goal, Goal::BindFurni(_))
    }

    pub fn chosen(&self) -> &BTreeSet<FurniId> {
        &self.chosen
    }

    /// Takes these, or leaves them out when all of them were taken already.
    pub fn choose(&mut self, some: &[FurniId]) {
        let is_out = some.iter().all(|id| self.chosen.contains(id));
        for id in some {
            if is_out {
                self.chosen.remove(id);
                Things::OneFurni(*id).clean();
            } else if self.chosen.insert(*id) {
                Things::OneFurni(*id).paint(&Paint::new().outline(FITS).tint(FITS));
            }
        }
    }

    /// The area that was chosen, when this click ends it. A preset stays there, until the player says that it is built.
    pub fn click(&mut self, tile: Tile) -> Option<Area> {
        let tile = (tile.x, tile.y);
        if let Some(placement) = &mut self.placement {
            placement.leave(tile, &self.floor);
            return None;
        }
        if matches!(self.goal, Goal::Corners(_)) && self.first.is_none() {
            (self.first, self.tile) = (Some(tile), Some(tile));
            return None;
        }
        Some(Area::between(self.first.unwrap_or(tile), tile))
    }

    fn area(&self) -> Option<Area> {
        let tile = self.tile.filter(|_| !self.is_of_furni() && !self.is_bind_furni())?;
        Some(Area::between(self.first.unwrap_or(tile), tile))
    }

    /// What the player has to do now.
    pub fn help(&self) -> String {
        let help = match (&self.goal, self.first) {
            (Goal::Root, _) if self.placement.as_ref().is_some_and(|placement| placement.is_left) => {
                "Move it with the arrows or click another tile. Turn it with the wheel. Then press Build here."
            }
            (Goal::Root, _) => "Click the floor to leave the preset there. Turn it with the button or with the wheel.",
            (Goal::Drop, _) => "Click the tile where the furni of a preset drop in this room.",
            (Goal::Corners(_), None) => "Click a corner of the area.",
            (Goal::Corners(_), Some(_)) => "Now click the opposite corner.",
            (Goal::Furni(_), _) => {
                "Click the furni to save, one by one, and again to leave one out. With Shift it is all that is on its tile."
            }
            (Goal::BindFurni(_), _) => "Click the existing room furni to reuse for this item, or press Escape.",
        };
        let mut help = Hotel.translate(help);
        if self.is_of_furni() {
            help += " ";
            help += &Hotel.translate(format!("{} chosen.", self.chosen.len()));
        }
        help
    }

    pub fn draw(&self, over: &mut Overlay) {
        if let Some(placement) = &self.placement {
            return placement.draw(over, &self.floor);
        }
        let Some(area) = self.area() else { return };
        let tiles = area.outlined(MOST_PAINTED).filter(|(x, y)| self.floor.height(*x, *y).is_some());
        for tile in tiles.take(MOST_PAINTED as usize) {
            over.tile(tile).paint(FITS).opacity(45);
        }
    }

    pub fn clear(&mut self) {
        std::mem::take(&mut self.chosen).into_iter().for_each(|id| Things::OneFurni(id).clean());
        if let Some(placement) = &mut self.placement {
            placement.clear();
        }
    }
}
