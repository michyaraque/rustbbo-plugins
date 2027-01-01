use plugins::prelude::*;

use super::pages::Entry;
use crate::furni::Trait;

const MOST_EXPECTED: usize = 60;
const MOST_TRIES: u8 = 2;

/// A furni that is in the room and does not have its state yet.
#[derive(Debug)]
struct Wanting {
    id: FurniId,
    state: i32,
    tries: u8,
}

/// Gives the furni of the bar the state of their slot once the hotel has placed them.
#[derive(Debug, Default)]
pub struct States {
    /// What goes with the pointer, and its state.
    carried: Option<(String, i32)>,
    expected: Vec<(String, Tile, i32)>,
    wanting: Vec<Wanting>,
}

impl States {
    pub fn carry(&mut self, entry: &Entry) {
        self.carried = entry.look.state.filter(|_| Wired.can_edit()).map(|state| (entry.class.clone(), state));
        if self.carried.is_some() && Wired.variables().is_empty() {
            Wired.ask_variables();
        }
    }

    pub fn let_go(&mut self) {
        self.carried = None;
    }

    pub fn placing(&mut self, place: &PlaceFurni) {
        let Some((class, tile)) = place.class.as_ref().zip(place.tile) else { return };
        if let Some((carried, state)) = &self.carried
            && *carried == class.code
        {
            self.expected.truncate(MOST_EXPECTED - 1);
            self.expected.insert(0, (class.code.clone(), tile, *state));
        } else {
            self.expected.retain(|(expected, at, _)| *expected != class.code || *at != tile);
        }
    }

    /// Whether it was waiting for that furni, and it has to be looked at again a little later.
    pub fn placed(&mut self, furni: &Furni) -> bool {
        let is_it = |(class, tile, _): &(String, Tile, i32)| *class == furni.class.code && Some(*tile) == furni.tile;
        let Some(at) = self.expected.iter().position(is_it) else { return false };
        let (_, _, state) = self.expected.remove(at);
        self.wanting.push(Wanting { id: furni.id, state, tries: 0 });
        self.ask();
        true
    }

    /// Asks for the states the furni do not have. The ones that could not be asked for wait until the room says its variables.
    pub fn ask(&mut self) {
        let known = Wired.variables();
        let Some(variable) = Trait::State.variable(&known) else { return };
        self.wanting.retain_mut(|wanting| {
            let Some(furni) = Furniture.with_id(wanting.id) else { return false };
            if furni.state == wanting.state {
                return false;
            }
            if wanting.tries < MOST_TRIES {
                furni.set_wired_value(variable, wanting.state);
            }
            wanting.tries += 1;
            wanting.tries < MOST_TRIES
        });
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }
}
