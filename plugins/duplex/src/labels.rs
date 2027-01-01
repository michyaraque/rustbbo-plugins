//! The texts over the labels of the wired. The hotel tells them all when you enter a room and then only what changes, and there is no way
//! to ask for them.

use std::collections::HashMap;

use plugins::packets::Fields;
use plugins::prelude::*;
use serde::{Deserialize, Serialize};

const LABEL: &str = "wf_label";
const OF_A_LABEL: i32 = 0;
const OF_A_REGION: i32 = 1;
const PLAIN: i32 = 0x41_4A80;
/// Only those who may see the wired of the room see it.
const OF_THE_WIRED: i32 = 1;

pub fn is_label(class: &str) -> bool {
    class == LABEL
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Label {
    pub text: String,
    pub colour: i32,
    pub visibility: i32,
    pub always_open: bool,
}

/// As it comes from the shop.
impl Default for Label {
    fn default() -> Self {
        Self { text: String::new(), colour: PLAIN, visibility: 0, always_open: false }
    }
}

impl Label {
    pub fn is_of_the_wired(&self) -> bool {
        self.visibility == OF_THE_WIRED
    }

    /// Whether only the text may be another.
    pub fn looks_like(&self, other: &Self) -> bool {
        (self.colour, self.visibility, self.always_open) == (other.colour, other.visibility, other.always_open)
    }
}

/// The labels of the room.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Labels {
    all: HashMap<i32, Label>,
    /// Whether the plugin was there when the hotel told them.
    are_known: bool,
}

/// What is known of a label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Known {
    Written(Label),
    Blank,
    Untold,
}

/// The labels of a message, without the regions that come between them.
fn read(fields: &mut Fields) -> Option<Vec<(i32, Label)>> {
    let mut labels = Vec::new();
    for _ in 0..fields.take::<i32>()? {
        let (what, id, text) = fields.take::<(i32, i32, String)>()?;
        match what {
            OF_A_LABEL => {
                let (colour, visibility, always_open) = fields.take()?;
                labels.push((id, Label { text, colour, visibility, always_open }));
            }
            OF_A_REGION => {
                fields.take::<(String, i32, i32, i32, i32, String)>()?;
                fields.take::<Vec<(i32, i32, i32, i32)>>()?;
            }
            _ => return None,
        }
    }
    Some(labels)
}

impl Labels {
    /// Another room begins. The furni of the Builders Club have the same numbers in all of them.
    pub fn enter(&mut self) {
        *self = Self { all: HashMap::new(), are_known: true };
    }

    pub fn hear_all(&mut self, mut fields: Fields) {
        if let Some(labels) = read(&mut fields) {
            *self = Self { all: labels.into_iter().collect(), are_known: true };
        }
    }

    /// Gives back those that changed.
    pub fn hear_changes(&mut self, mut fields: Fields) -> Vec<(i32, Label)> {
        let Some(labels) = read(&mut fields) else { return Vec::new() };
        for id in fields.take::<Vec<i32>>().unwrap_or_default() {
            self.all.remove(&id);
        }
        self.all.extend(labels.iter().cloned());
        labels
    }

    pub fn of(&self, id: i32) -> Known {
        match self.all.get(&id) {
            Some(label) if *label == Label::default() => Known::Blank,
            Some(label) => Known::Written(label.clone()),
            None if self.are_known => Known::Blank,
            None => Known::Untold,
        }
    }
}

pub fn save_text(id: i32, text: String) {
    Outgoing::SetFurnitureLabelData.send((id, text));
}

pub fn save_look(id: i32, label: &Label) {
    Outgoing::SetFurnitureLabelSettings.send((id, label.colour, label.visibility, label.always_open));
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn text(text: &str) -> Vec<u8> {
        [(text.len() as u16).to_be_bytes().as_slice(), text.as_bytes()].concat()
    }

    fn numbers(numbers: &[i32]) -> Vec<u8> {
        numbers.iter().flat_map(|number| number.to_be_bytes()).collect()
    }

    pub fn label(text: &str, colour: i32) -> Label {
        Label { text: text.into(), colour, visibility: 0, always_open: true }
    }

    /// As the hotel tells them, with a region before each one.
    pub fn told(labels: &[(i32, Label)]) -> Vec<u8> {
        let mut body = numbers(&[labels.len() as i32 * 2]);
        for (id, Label { text: words, colour, visibility, always_open }) in labels {
            body.extend(
                [numbers(&[1, 900]), text("a"), text("b"), numbers(&[1, 2, 3, 4]), text("red"), numbers(&[1, 5, 6, 7, 8])].concat(),
            );
            body.extend([numbers(&[0, *id]), text(words), numbers(&[*colour, *visibility]), vec![(*always_open).into()]].concat());
        }
        body
    }

    #[test]
    fn the_labels_are_those_of_this_room() {
        let (one, two) = (label("¡Sí!\rniño", 5), label("two", 6));
        let mut labels = Labels::default();
        assert_eq!(labels.of(1), Known::Untold);
        labels.hear_all(Fields::new(told(&[(1, one.clone())])));
        assert_eq!((labels.of(1), labels.of(2)), (Known::Written(one.clone()), Known::Blank));
        let changes = [told(&[(2, two.clone())]), numbers(&[1, 1])].concat();
        assert_eq!(labels.hear_changes(Fields::new(changes)), [(2, two.clone())]);
        assert_eq!((labels.of(1), labels.of(2)), (Known::Blank, Known::Written(two)));
        labels.enter();
        assert_eq!(labels.of(2), Known::Blank);
        labels.hear_all(Fields::new(told(&[(3, Label::default())])));
        assert_eq!(labels.of(3), Known::Blank);
        let broken = told(&[(1, one)]);
        labels.hear_all(Fields::new(broken[..broken.len() - 1].to_vec()));
        assert_eq!(labels.of(1), Known::Blank, "what is not whole is left out");
    }
}
