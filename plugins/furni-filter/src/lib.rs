use std::collections::BTreeMap;

use plugins::prelude::*;

const MOST_ROWS: usize = 300;

#[derive(Debug, Clone)]
struct Single {
    number: i32,
    on_wall: bool,
    code: String,
    name: String,
}

#[plugin]
struct Mobis {
    #[skip]
    owner_names: Vec<String>,
    #[skip]
    singles: Vec<Single>,
    #[skip]
    search: String,
    #[skip]
    owner_search: String,
}

fn tell_the_rest(ui: &mut Ui, rows: usize) {
    if rows > MOST_ROWS {
        ui.text("Only the first ones are shown. Search to find the rest.").small();
    }
}

fn set_single(number: i32, on_wall: bool, hide: bool) {
    for furni in Furniture.all().iter() {
        if furni.id.number == number && furni.id.on_wall == on_wall {
            if hide {
                furni.things().hide();
            } else {
                furni.things().clean();
            }
        }
    }
}

fn set_owner(name: &str, hide: bool) {
    if hide {
        Things::OwnedBy(name.to_string()).hide();
    } else {
        Things::OwnedBy(name.to_string()).clean();
    }
}

#[events]
impl Events for Mobis {
    fn room_entered(&mut self, _: &RoomEntered) {
        for name in self.owner_names.drain(..) {
            Things::OwnedBy(name).clean();
        }
        self.singles.clear();
    }

    fn click(&mut self, click: &mut Click) {
        if !(click.held.ctrl && click.held.shift) {
            return;
        }
        let (number, on_wall, code, name) = match click.target.furni() {
            Some(furni) => (
                furni.id.number,
                furni.id.on_wall,
                furni.class.code.clone(),
                furni.class.name.clone(),
            ),
            None => return,
        };
        click.cancel();
        let was = self
            .singles
            .iter()
            .any(|s| s.number == number && s.on_wall == on_wall);
        set_single(number, on_wall, !was);
        if was {
            self.singles
                .retain(|s| !(s.number == number && s.on_wall == on_wall));
        } else {
            self.singles.push(Single {
                number,
                on_wall,
                code,
                name,
            });
        }
    }
}

#[actions]
impl Mobis {
    /// Opens the furni of the room, one by one.
    #[command("mobis")]
    #[window("Furni filter", width = 320)]
    fn panel(&mut self, ui: &mut Ui) {
        ui.frame(Color::of(0x235061));

        let furni = Furniture.all();
        if furni.is_empty() {
            ui.text("There are no furni in this room.");
            return;
        }
        let mut rows: Vec<(String, String, i32, bool)> = furni
            .iter()
            .map(|f| {
                (
                    f.class.code.clone(),
                    f.class.name.clone(),
                    f.id.number,
                    f.id.on_wall,
                )
            })
            .collect();
        let mut by_owner: BTreeMap<String, usize> = BTreeMap::new();
        for f in furni.iter() {
            *by_owner.entry(f.owner.clone()).or_insert(0) += 1;
        }
        drop(furni);
        rows.sort_by(|a, b| a.1.cmp(&b.1).then(a.2.cmp(&b.2)));

        let query = self.search.trim().to_lowercase();
        let owner_query = self.owner_search.trim().to_lowercase();

        ui.tab("Furni", |ui| {
            ui.text(format!("{} furni", rows.len()));
            ui.input("Search", &mut self.search);
            let found: Vec<&(String, String, i32, bool)> = rows
                .iter()
                .filter(|(_, name, ..)| query.is_empty() || name.to_lowercase().contains(&query))
                .collect();
            tell_the_rest(ui, found.len());
            ui.separator();

            ui.list(260, |ui| {
                for (index, (code, name, number, on_wall)) in found.into_iter().take(MOST_ROWS).enumerate() {
                    let hidden = self
                        .singles
                        .iter()
                        .any(|s| s.number == *number && s.on_wall == *on_wall);
                    let label = if *on_wall {
                        format!("{} ID {} (on the wall)", name, number)
                    } else {
                        format!("{} ID {}", name, number)
                    };
                    ui.id(format!("f-{}-{}", number, on_wall), |ui| {
                        ui.row(|ui| {
                            ui.slot(index as u32).furni(code);
                            ui.text(label);
                            if hidden {
                                if ui.link("Show").clicked() {
                                    self.singles.retain(|s| {
                                        !(s.number == *number && s.on_wall == *on_wall)
                                    });
                                    set_single(*number, *on_wall, false);
                                }
                            } else if ui.link("Hide").clicked() {
                                self.singles.push(Single {
                                    number: *number,
                                    on_wall: *on_wall,
                                    code: code.clone(),
                                    name: name.clone(),
                                });
                                set_single(*number, *on_wall, true);
                            }
                        });
                    });
                }
            });
        });

        ui.tab("Owners", |ui| {
            ui.input("Search", &mut self.owner_search);
            ui.separator();

            ui.list(260, |ui| {
                for (name, count) in &by_owner {
                    if !owner_query.is_empty() && !name.to_lowercase().contains(&owner_query) {
                        continue;
                    }
                    let is_hidden = self.owner_names.contains(name);
                    ui.id(name, |ui| {
                        ui.row(|ui| {
                            ui.text(format!("{} ({})", name, count));
                            if is_hidden {
                                if ui.link("Show").clicked() {
                                    self.owner_names.retain(|o| o != name);
                                    set_owner(name, false);
                                }
                            } else if ui.link("Hide").clicked() {
                                self.owner_names.push(name.clone());
                                set_owner(name, true);
                            }
                        });
                    });
                }
            });
        });

        let hidden_total = self.singles.len()
            + self
                .owner_names
                .iter()
                .map(|n| by_owner.get(n).copied().unwrap_or(0))
                .sum::<usize>();

        ui.tab(format!("Hidden ({})", hidden_total), |ui| {
            ui.title("Hidden");
            let mut any = false;
            if self.singles.len() >= 1800 {
                ui.text(format!(
                    "You have {} hidden furni. The limit is 2000 per plugin.",
                    self.singles.len()
                ));
            }

            for (index, single) in self.singles.clone().iter().enumerate() {
                any = true;
                let label = if single.on_wall {
                    format!("{} ID {} (on the wall)", single.name, single.number)
                } else {
                    format!("{} ID {}", single.name, single.number)
                };
                ui.id(format!("single-{}-{}", single.number, single.on_wall), |ui| {
                    ui.row(|ui| {
                        ui.slot(index as u32).furni(&single.code);
                        ui.text(label);
                        if ui.link("Show").clicked() {
                            let number = single.number;
                            let on_wall = single.on_wall;
                            self.singles
                                .retain(|s| !(s.number == number && s.on_wall == on_wall));
                            set_single(number, on_wall, false);
                        }
                    });
                });
            }

            if !self.owner_names.is_empty() {
                any = true;
                ui.title("Owners");
                for name in self.owner_names.clone().iter() {
                    ui.id(name, |ui| {
                        ui.row(|ui| {
                            ui.text(name.clone());
                            if ui.link("Show").clicked() {
                                self.owner_names.retain(|o| o != name);
                                set_owner(name, false);
                            }
                        });
                    });
                }
            }

            if !any {
                ui.text("Nothing is hidden.");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    #[test]
    fn it_opens_the_list_of_furni() {
        let mut client = Client::with(Mobis::default());
        client.open(Mobis::PANEL);
    }

    #[test]
    fn hidden_furni_come_back_in_the_next_room() {
        let mut client = Client::with(Mobis {
            singles: vec![Single {
                number: 1,
                on_wall: false,
                code: "chair".to_string(),
                name: "Chair".to_string(),
            }],
            owner_names: vec!["Pip".to_string()],
            ..Mobis::default()
        });
        client.enter_room("Other room");
        assert!(client.plugin().singles.is_empty());
        assert!(client.plugin().owner_names.is_empty());
    }

    #[test]
    fn two_furni_are_listed_apart() {
        let mut client = Client::with(Mobis::default());
        let _ = client.room_has("chair_a");
        let _ = client.room_has("chair_b");
        assert_eq!(Furniture.all().len(), 2);
    }

    fn hide_by_hand(client: &mut Client<Mobis>, furni: &Furni) {
        let held = Held { ctrl: true, shift: true, ..Held::default() };
        client.happens(Click::new(Target::Furni(furni.clone()), furni.tile, held));
    }

    #[test]
    fn what_was_hidden_is_not_listed_after_the_plugin_starts_again() {
        let mut client = Client::with(Mobis::default());
        let chair = client.room_has("chair");
        hide_by_hand(&mut client, &chair);
        assert!(client.did(|| chair.things().hide()));
        assert!(client.open(Mobis::PANEL).shows("Show"));
        client.restart();
        assert!(!client.open(Mobis::PANEL).shows("Show"));
    }

    #[test]
    fn a_full_room_says_that_there_are_more() {
        const MORE: &str = "Only the first ones are shown. Search to find the rest.";
        let mut client = Client::with(Mobis::default());
        (0..MOST_ROWS).for_each(|_| _ = client.room_has("chair"));
        assert!(!client.open(Mobis::PANEL).shows(MORE));
        let _ = client.room_has("chair");
        assert!(client.open(Mobis::PANEL).shows(MORE));
    }
}
