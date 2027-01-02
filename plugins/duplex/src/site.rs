//! What is still to be built, seen through in the room: each furni goes away when the real one is in its place.

use std::collections::{HashMap, VecDeque};

use plugins::prelude::*;

use crate::hangings::Hangings;
use crate::placement::{Fate, MOST_GHOSTS, Outline, Placement};

/// Little enough to leave time for the building.
const GHOSTS_AT_ONCE: usize = 200;
const FAINT: u8 = 40;

pub struct Site {
    outline: Outline,
    corner: (i32, i32),
    base: i32,
    /// Where each furni of the preset is in the outline.
    places: HashMap<i32, usize>,
    ghosts: Vec<Option<GhostId>>,
    shown: usize,
    is_done: Vec<bool>,
    /// Which ones are shown, or shown again, next.
    waiting: VecDeque<usize>,
    /// The ghosts of those that are done.
    leaving: Vec<GhostId>,
    hangings: Hangings,
    is_seen: bool,
}

impl Site {
    /// One that nobody saw before.
    pub fn new(outline: Outline, corner: (i32, i32), base: i32) -> Self {
        Self::with(outline, corner, base, Vec::new(), Hangings::default())
    }

    /// With what the player saw while its place was chosen.
    pub fn of(placement: Placement, corner: (i32, i32), base: i32) -> Self {
        let (outline, ghosts, hangings) = placement.into_parts();
        Self::with(outline, corner, base, ghosts, hangings)
    }

    fn with(outline: Outline, corner: (i32, i32), base: i32, ghosts: Vec<GhostId>, hangings: Hangings) -> Self {
        let count = outline.shapes.len();
        let shown = ghosts.len();
        let mut ghosts: Vec<_> = ghosts.into_iter().map(Some).collect();
        ghosts.resize(count, None);
        Self {
            places: outline.shapes.iter().enumerate().map(|(index, shape)| (shape.id, index)).collect(),
            outline,
            corner,
            base,
            ghosts,
            shown,
            is_done: vec![false; count],
            waiting: (0..count).collect(),
            leaving: Vec::new(),
            hangings,
            is_seen: true,
        }
    }

    /// These are in their places.
    pub fn arrived(&mut self, some: &[i32]) {
        for index in some.iter().filter_map(|id| self.places.get(id)) {
            self.is_done[*index] = true;
            self.leaving.extend(self.ghosts[*index].take());
        }
    }

    /// The floor under it was not known before, or it has changed.
    pub fn stand_on(&mut self, base: i32) {
        if self.base != base {
            self.base = base;
            self.begin_again();
        }
    }

    fn begin_again(&mut self) {
        self.waiting = (0..self.is_done.len()).filter(|index| !self.is_done[*index]).collect();
    }

    /// The client forgot them, as it does when the room is left.
    pub fn forget(&mut self) {
        self.ghosts.fill(None);
        self.leaving.clear();
        (self.shown, self.hangings) = (0, Hangings::default());
        self.begin_again();
    }

    pub fn has_walls(&self) -> bool {
        !self.hangings.is_empty()
    }

    pub fn draw(&self, over: &mut Overlay) {
        self.hangings.draw(over);
    }

    /// What hangs on the walls is there now.
    pub fn leave_walls(&mut self) {
        self.hangings.clear();
    }

    /// Shows a few more, and takes away the ones of those that are done.
    pub fn step(&mut self, is_seen: bool) {
        if is_seen != self.is_seen {
            self.is_seen = is_seen;
            self.clear();
            self.forget();
        }
        if !is_seen {
            return;
        }
        let some = self.leaving.len().min(GHOSTS_AT_ONCE);
        self.shown -= some;
        self.leaving.drain(..some).for_each(GhostId::remove);
        for _ in some..GHOSTS_AT_ONCE {
            let Some(index) = self.waiting.pop_front() else { break };
            if self.is_done[index] {
                continue;
            }
            let shape = &self.outline.shapes[index];
            let ghost = shape.ghost(self.corner, self.base, shape.is_missing.then_some(Fate::Missing), FAINT);
            match self.ghosts[index] {
                Some(id) => id.change(&ghost),
                None if self.shown < MOST_GHOSTS => {
                    self.ghosts[index] = Some(ghost.show());
                    self.shown += 1;
                }
                None => {
                    self.waiting.push_front(index);
                    break;
                }
            }
        }
    }

    pub fn clear(&mut self) {
        self.hangings.clear();
        if self.shown > 0 {
            Scenery.remove_ghosts();
        }
    }
}
