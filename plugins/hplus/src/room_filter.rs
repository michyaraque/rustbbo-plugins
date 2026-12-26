use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::feedback::{switch, tell};
use crate::widgets::words;

/// The rooms the player does not want to find in the navigator. The lists are theirs: they are empty at first.
#[part]
pub struct RoomFilter {
    is_on: bool,
    names: String,
    owners: String,
    last: String,
}

/// Looks for a text without minding capitals or blanks, since many names have them between their letters.
fn has(text: &str, word: &str) -> bool {
    let bare = |text: &str| {
        text.chars()
            .filter(|letter| !letter.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    bare(text).contains(&bare(word))
}

impl RoomFilter {
    fn leaves_out(&self, room: &FoundRoom) -> bool {
        let is_owner =
            words(&self.owners).any(|owner| owner.to_lowercase() == room.owner.to_lowercase());
        is_owner || words(&self.names).any(|word| has(&room.name, word))
    }

    fn goes_last(&self, room: &FoundRoom) -> bool {
        words(&self.last).any(|word| has(&room.name, word))
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        ui.group("Rooms you do not want to find", |ui| {
            ui.toggle("Filter the navigator", &mut self.is_on)
                .tip("Not when you look for something by its name");
            ui.enabled(self.is_on, |ui| {
                ui.input("With these words in the name", &mut self.names)
                    .placeholder("Words between brackets")
                    .lines(2);
                ui.input("Of these owners", &mut self.owners)
                    .placeholder("Names between brackets")
                    .lines(2);
                ui.input("At the end of the list", &mut self.last)
                    .placeholder("Words between brackets")
                    .lines(2);
                if ui.button("Leave out the owner of this room").clicked() {
                    self.leave_out_owner();
                }
            });
        });
    }
}

impl Area for RoomFilter {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![("Filter the navigator", &mut self.is_on)]
    }
}

#[events]
impl Events for RoomFilter {
    fn navigator_results(&mut self, found: &mut NavigatorResults) {
        if !self.is_on || !found.words.is_empty() {
            return;
        }
        found.keep(|room| !self.leaves_out(room));
        for list in &mut found.lists {
            list.rooms.sort_by_key(|room| self.goes_last(room));
        }
    }
}

#[actions]
impl RoomFilter {
    /// Filters the rooms of the navigator with your lists, or shows them all.
    #[command("navfilter")]
    fn turn(&mut self) {
        switch("Filter the navigator", &mut self.is_on);
    }

    fn leave_out_owner(&mut self) {
        let Some(room) = Room.info().filter(|room| !room.is_mine()) else {
            return;
        };
        if !words(&self.owners).any(|owner| owner.to_lowercase() == room.owner.to_lowercase()) {
            let separator = if self.owners.trim().is_empty() {
                ""
            } else {
                " "
            };
            self.owners = format!("{}{separator}[{}]", self.owners.trim(), room.owner);
        }
        self.is_on = true;
        tell("The navigator leaves out the rooms of this owner");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(id: i32, name: &str, owner: &str) -> FoundRoom {
        let (name, owner) = (name.to_owned(), owner.to_owned());
        FoundRoom {
            id,
            name,
            owner,
            description: String::new(),
            users: 1,
            most_users: 25,
            score: 0,
            tags: Vec::new(),
            door: Door::Open,
            group: None,
        }
    }

    fn filter() -> RoomFilter {
        RoomFilter {
            is_on: true,
            names: "[casino][lucky shop]".into(),
            owners: "[Rolo]".into(),
            last: "[tower]".into(),
        }
    }

    fn left(filter: &mut RoomFilter, searched: &str) -> Vec<i32> {
        let rooms = vec![
            room(1, "The Tower", "Pip"),
            room(2, "C A S I N O", "Pip"),
            room(3, "Garden", "rolo"),
            room(4, "Garden", "Lou"),
        ];
        let lists = vec![FoundList {
            code: "popular".into(),
            title: String::new(),
            rooms,
        }];
        let mut found = NavigatorResults::new(searched.into(), lists);
        filter.navigator_results(&mut found);
        found.lists[0].rooms.iter().map(|room| room.id).collect()
    }

    #[test]
    fn it_leaves_out_what_the_player_wrote() {
        assert_eq!(left(&mut filter(), ""), [4, 1]);
    }

    #[test]
    fn a_search_and_an_empty_list_show_everything() {
        assert_eq!(left(&mut filter(), "garden"), [1, 2, 3, 4]);
        assert_eq!(
            left(
                &mut RoomFilter {
                    is_on: true,
                    ..RoomFilter::default()
                },
                ""
            ),
            [1, 2, 3, 4]
        );
    }
}
