use std::collections::BTreeMap;

use plugins::prelude::*;

/// A rectangle of tiles: the smallest x and y, then the largest x and y.
type Area = [i32; 4];

#[plugin]
struct Mobis {
    /// The codes of the kinds of furni that are hidden now. A code is the same in every hotel, unlike a name.
    hidden: Vec<String>,
    /// The areas of the room whose furni are hidden.
    areas: Vec<Area>,
    /// The account numbers of the owners whose furni are hidden. A number stays the same, unlike a name.
    owners: Vec<i32>,
    /// What is typed in the search box. It is not saved.
    #[skip]
    search: String,
    /// What is typed in the owners' search box. It is not saved.
    #[skip]
    owner_search: String,
    /// Whether the next clicks on the room choose an area. It is not saved.
    #[skip]
    selecting: bool,
    /// The first corner of the area being chosen. It is not saved.
    #[skip]
    corner: Option<(i32, i32)>,
}

/// What hides a furni: its kind, an area or its owner.
struct Rules<'a> {
    hidden: &'a [String],
    areas: &'a [Area],
    owners: &'a [i32],
}

fn in_area(area: &Area, at: Option<(i32, i32)>) -> bool {
    match at {
        Some((x, y)) => area[0] <= x && x <= area[2] && area[1] <= y && y <= area[3],
        None => false,
    }
}

/// Whether some rule still keeps this furni hidden.
fn blocked(rules: &Rules, code: &str, at: Option<(i32, i32)>, owner: i32) -> bool {
    rules.hidden.iter().any(|h| h == code)
        || rules.areas.iter().any(|area| in_area(area, at))
        || rules.owners.contains(&owner)
}

/// Hides the furni that `pick` chooses. Showing them only happens when no other rule keeps them hidden,
/// so the rules must already be updated when it is called to show.
fn apply(pick: &dyn Fn(&str, Option<(i32, i32)>, i32) -> bool, hide: bool, rules: &Rules) {
    for furni in Furniture.all() {
        let code = furni.class.code.as_str();
        let at = furni.tile.as_ref().map(|t| (t.x, t.y));
        let owner = furni.owner_id;
        if !pick(code, at, owner) {
            continue;
        }
        if hide {
            furni.hide();
        } else if !blocked(rules, code, at, owner) {
            furni.show();
        }
    }
}

/// Hides every furni that some rule keeps hidden. Done when the plugin starts and when its settings change.
fn apply_all(rules: &Rules) {
    if rules.hidden.is_empty() && rules.areas.is_empty() && rules.owners.is_empty() {
        return;
    }
    for furni in Furniture.all() {
        let at = furni.tile.as_ref().map(|t| (t.x, t.y));
        if blocked(rules, furni.class.code.as_str(), at, furni.owner_id) {
            furni.hide();
        }
    }
}

#[events]
impl Events for Mobis {
    fn settings_changed(&mut self) {
        // What the plugin changes goes away when it stops, so it hides again what was hidden when it starts.
        apply_all(&Rules {
            hidden: &self.hidden,
            areas: &self.areas,
            owners: &self.owners,
        });
    }

    fn click(&mut self, click: &mut Click) {
        if !self.selecting {
            return;
        }
        let Some(tile) = click.tile.clone() else {
            return;
        };
        // The click chooses a corner, so the avatar does not walk there.
        click.cancel();
        match self.corner.take() {
            None => self.corner = Some((tile.x, tile.y)),
            Some((x, y)) => {
                let area: Area = [x.min(tile.x), y.min(tile.y), x.max(tile.x), y.max(tile.y)];
                self.selecting = false;
                self.areas.push(area);
                apply(
                    &|_: &str, at: Option<(i32, i32)>, _: i32| in_area(&area, at),
                    true,
                    &Rules {
                        hidden: &self.hidden,
                        areas: &self.areas,
                        owners: &self.owners,
                    },
                );
            }
        }
    }
}

#[actions]
impl Mobis {
    /// Opens the furni of the room, grouped by kind, with a way to hide or show each kind.
    #[command("mobis")]
    #[window("Furni filter", width = 320)]
    fn panel(&mut self, ui: &mut Ui) {
        ui.frame(Color::of(0x235061));

        let furni = Furniture.all();
        if furni.is_empty() {
            ui.text("There are no furni in this room.");
            return;
        }

        // Grouped by kind name, which is what the player reads. The code is what gets saved.
        let mut kinds: BTreeMap<String, (String, usize)> = BTreeMap::new();
        // Grouped by owner name and account number.
        let mut by_owner: BTreeMap<(String, i32), usize> = BTreeMap::new();
        for item in &furni {
            let entry = kinds
                .entry(item.class.name.clone())
                .or_insert_with(|| (item.class.code.clone(), 0));
            entry.1 += 1;
            *by_owner.entry((item.owner.clone(), item.owner_id)).or_insert(0) += 1;
        }
        drop(furni);

        let total: usize = kinds.values().map(|(_, n)| *n).sum();
        let query = self.search.trim().to_lowercase();
        let owner_query = self.owner_search.trim().to_lowercase();
        // The kinds that the search leaves. Hide all acts on these.
        let shown: Vec<String> = kinds
            .iter()
            .filter(|(name, _)| query.is_empty() || name.to_lowercase().contains(&query))
            .map(|(_, (code, _))| code.clone())
            .collect();

        ui.tab("Furnis", |ui| {
            ui.text(format!("{} furni", total));
            ui.input("Search", &mut self.search);
            ui.separator();

            ui.row(|ui| {
                let label = if self.selecting { "Cancel selection" } else { "Select area" };
                if ui.link(label).clicked() {
                    self.selecting = !self.selecting;
                    self.corner = None;
                }
                if !self.areas.is_empty() && ui.link("Clear areas").clicked() {
                    let removed = std::mem::take(&mut self.areas);
                    for area in &removed {
                        apply(
                            &|_: &str, at: Option<(i32, i32)>, _: i32| in_area(area, at),
                            false,
                            &Rules {
                                hidden: &self.hidden,
                                areas: &self.areas,
                                owners: &self.owners,
                            },
                        );
                    }
                }
            });
            if self.selecting {
                ui.text("Click two tiles of the room: the corners of the area.");
            }

            // The switch is on when every kind it covers is hidden, so it also follows the kinds hidden one by one.
            // The window is drawn again and again, so orders are given only inside a change of the switch.
            let mut all_hidden = !shown.is_empty() && shown.iter().all(|code| self.hidden.contains(code));
            if ui.toggle("Hide all", &mut all_hidden).changed() {
                if all_hidden {
                    for code in &shown {
                        if !self.hidden.contains(code) {
                            self.hidden.push(code.clone());
                        }
                    }
                    apply(
                        &|c: &str, _: Option<(i32, i32)>, _: i32| shown.iter().any(|s| s.as_str() == c),
                        true,
                        &Rules {
                            hidden: &self.hidden,
                            areas: &self.areas,
                            owners: &self.owners,
                        },
                    );
                } else {
                    let to_show: Vec<String> = shown
                        .iter()
                        .filter(|code| self.hidden.contains(*code))
                        .cloned()
                        .collect();
                    if query.is_empty() {
                        self.hidden.clear();
                    } else {
                        self.hidden.retain(|code| !shown.contains(code));
                    }
                    apply(
                        &|c: &str, _: Option<(i32, i32)>, _: i32| to_show.iter().any(|s| s.as_str() == c),
                        false,
                        &Rules {
                            hidden: &self.hidden,
                            areas: &self.areas,
                            owners: &self.owners,
                        },
                    );
                }
            }

            ui.list(260, |ui| {
                for (index, (name, (code, count))) in kinds.iter().enumerate() {
                    if !shown.contains(code) {
                        continue;
                    }
                    let is_hidden = self.hidden.contains(code);
                    ui.id(code, |ui| {
                        ui.row(|ui| {
                            ui.slot(index as u32).furni(code);
                            ui.text(format!("{} ({})", name, count));
                            if is_hidden {
                                if ui.link("Show").clicked() {
                                    self.hidden.retain(|h| h != code);
                                    apply(
                                        &|c: &str, _: Option<(i32, i32)>, _: i32| c == code.as_str(),
                                        false,
                                        &Rules {
                                            hidden: &self.hidden,
                                            areas: &self.areas,
                                            owners: &self.owners,
                                        },
                                    );
                                }
                            } else if ui.link("Hide").clicked() {
                                self.hidden.push(code.clone());
                                apply(
                                    &|c: &str, _: Option<(i32, i32)>, _: i32| c == code.as_str(),
                                    true,
                                    &Rules {
                                        hidden: &self.hidden,
                                        areas: &self.areas,
                                        owners: &self.owners,
                                    },
                                );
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
                for ((name, owner_id), count) in &by_owner {
                    if !owner_query.is_empty() && !name.to_lowercase().contains(&owner_query) {
                        continue;
                    }
                    let owner_id = *owner_id;
                    let is_hidden = self.owners.contains(&owner_id);
                    ui.id(owner_id, |ui| {
                        ui.row(|ui| {
                            ui.text(format!("{} ({})", name, count));
                            if is_hidden {
                                if ui.link("Show").clicked() {
                                    self.owners.retain(|o| *o != owner_id);
                                    apply(
                                        &|_: &str, _: Option<(i32, i32)>, o: i32| o == owner_id,
                                        false,
                                        &Rules {
                                            hidden: &self.hidden,
                                            areas: &self.areas,
                                            owners: &self.owners,
                                        },
                                    );
                                }
                            } else if ui.link("Hide").clicked() {
                                self.owners.push(owner_id);
                                apply(
                                    &|_: &str, _: Option<(i32, i32)>, o: i32| o == owner_id,
                                    true,
                                    &Rules {
                                        hidden: &self.hidden,
                                        areas: &self.areas,
                                        owners: &self.owners,
                                    },
                                );
                            }
                        });
                    });
                }
            });
        });

        ui.tab("Hidden", |ui| {
            ui.title("Hidden");
            let mut any = false;
            for (index, (name, (code, count))) in kinds.iter().enumerate() {
                if !self.hidden.contains(code) {
                    continue;
                }
                any = true;
                ui.id(code, |ui| {
                    ui.row(|ui| {
                        ui.slot(index as u32).furni(code);
                        ui.text(format!("{} ({})", name, count));
                        if ui.link("Show").clicked() {
                            self.hidden.retain(|h| h != code);
                            apply(
                                &|c: &str, _: Option<(i32, i32)>, _: i32| c == code.as_str(),
                                false,
                                &Rules {
                                    hidden: &self.hidden,
                                    areas: &self.areas,
                                    owners: &self.owners,
                                },
                            );
                        }
                    });
                });
            }

            if by_owner.keys().any(|(_, id)| self.owners.contains(id)) {
                any = true;
                ui.title("Owners");
                for ((name, owner_id), count) in &by_owner {
                    if !self.owners.contains(owner_id) {
                        continue;
                    }
                    let owner_id = *owner_id;
                    ui.id(owner_id, |ui| {
                        ui.row(|ui| {
                            ui.text(format!("{} ({})", name, count));
                            if ui.link("Show").clicked() {
                                self.owners.retain(|o| *o != owner_id);
                                apply(
                                    &|_: &str, _: Option<(i32, i32)>, o: i32| o == owner_id,
                                    false,
                                    &Rules {
                                        hidden: &self.hidden,
                                        areas: &self.areas,
                                        owners: &self.owners,
                                    },
                                );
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
}
