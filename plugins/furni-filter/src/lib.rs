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
    /// The furni hidden one by one, with Ctrl and Shift held.
    singles: Vec<Single>,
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
    /// The area chosen and waiting for confirmation. It is not saved.
    #[skip]
    pending: Option<Area>,
    /// The areas whose list of kinds is collapsed in the Hidden tab. It is not saved.
    #[skip]
    collapsed: Vec<String>,
}

/// A furni hidden by itself: its number, and whether it hangs on a wall, since a floor and a wall can share a number.
#[saved]
struct Single {
    number: i32,
    on_wall: bool,
    /// The code of its kind, to draw its picture.
    code: String,
    /// The name of its kind, to read.
    name: String,
}

/// What hides a furni: its kind, an area, its owner or the furni itself.
struct Rules<'a> {
    hidden: &'a [String],
    areas: &'a [Area],
    owners: &'a [i32],
    singles: &'a [Single],
}

fn in_area(area: &Area, at: Option<(i32, i32)>) -> bool {
    match at {
        Some((x, y)) => area[0] <= x && x <= area[2] && area[1] <= y && y <= area[3],
        None => false,
    }
}

/// The color of the furni that are chosen or inside a chosen area. Bright cyan, so it stands out on the room.
fn highlight() -> Color {
    Color::of(0x00E5FF)
}

/// The kinds of furni inside an area, with their codes and how many of each.
fn kinds_in_area(area: &Area) -> BTreeMap<String, (String, usize)> {
    let mut kinds: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for furni in Furniture.all().iter() {
        if !in_area(area, furni.tile.as_ref().map(|t| (t.x, t.y))) {
            continue;
        }
        let entry = kinds
            .entry(furni.class.name.clone())
            .or_insert_with(|| (furni.class.code.clone(), 0));
        entry.1 += 1;
    }
    kinds
}

/// How many furni stand inside an area of the room.
fn furni_in_area(area: &Area) -> usize {
    Furniture
        .all()
        .iter()
        .filter(|f| in_area(area, f.tile.as_ref().map(|t| (t.x, t.y))))
        .count()
}

/// How many furni there are, with the right plural: "1 furni", "92 furnis".
fn count_furni(n: usize) -> String {
    if n == 1 {
        "1 furni".to_string()
    } else {
        format!("{} furnis", n)
    }
}

/// Whether some rule still keeps this furni hidden.
fn blocked(rules: &Rules, code: &str, at: Option<(i32, i32)>, owner: i32, id: (i32, bool)) -> bool {
    rules.hidden.iter().any(|h| h == code)
        || rules.areas.iter().any(|area| in_area(area, at))
        || rules.owners.contains(&owner)
        || rules.singles.iter().any(|s| s.number == id.0 && s.on_wall == id.1)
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
        } else if !blocked(rules, code, at, owner, (furni.id.number, furni.id.on_wall)) {
            furni.show();
        }
    }
}

/// Puts the look of every furni again from the rules: what is hidden stays hidden, and the furni
/// inside a selected area glows. Done when the plugin starts, when its settings change, and when an area changes.
/// The area waiting for confirmation glows too, so the player sees what would be hidden.
fn refresh(rules: &Rules, pending: Option<Area>) {
    for furni in Furniture.all() {
        furni.clean();
    }
    apply_all(rules);
    for furni in Furniture.all() {
        let at = furni.tile.as_ref().map(|t| (t.x, t.y));
        let chosen = rules.areas.iter().any(|area| in_area(area, at))
            || pending.map_or(false, |area| in_area(&area, at));
        if chosen {
            furni.outline(highlight());
        }
    }
}

/// Hides every furni that some rule keeps hidden.
fn apply_all(rules: &Rules) {
    if rules.hidden.is_empty() && rules.areas.is_empty() && rules.owners.is_empty() && rules.singles.is_empty() {
        return;
    }
    for furni in Furniture.all() {
        let at = furni.tile.as_ref().map(|t| (t.x, t.y));
        if blocked(rules, furni.class.code.as_str(), at, furni.owner_id, (furni.id.number, furni.id.on_wall)) {
            furni.hide();
        }
    }
}

#[events]
impl Events for Mobis {
    fn settings_changed(&mut self) {
        // What the plugin changes goes away when it stops, so it paints again what was painted when it starts.
        refresh(
            &Rules {
                hidden: &self.hidden,
                areas: &self.areas,
                owners: &self.owners,
                singles: &self.singles,
            },
            self.pending,
        );
    }

    fn click(&mut self, click: &mut Click) {
        // Ctrl and Shift together on a furni: it is hidden, or shown again if it already was.
        if click.held.ctrl && click.held.shift && !self.selecting {
            if let Some(furni) = click.target.furni() {
                let number = furni.id.number;
                let on_wall = furni.id.on_wall;
                let code = furni.class.code.clone();
                let name = furni.class.name.clone();
                click.cancel();
                let was = self.singles.iter().any(|s| s.number == number && s.on_wall == on_wall);
                if was {
                    self.singles.retain(|s| !(s.number == number && s.on_wall == on_wall));
                } else {
                    self.singles.push(Single { number, on_wall, code, name });
                }
                refresh(
                    &Rules {
                        hidden: &self.hidden,
                        areas: &self.areas,
                        owners: &self.owners,
                        singles: &self.singles,
                    },
                    self.pending,
                );
            }
            return;
        }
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
                self.pending = Some(area);
                refresh(
                    &Rules {
                        hidden: &self.hidden,
                        areas: &self.areas,
                        owners: &self.owners,
                        singles: &self.singles,
                    },
                    self.pending,
                );
            }
        }
    }
}

#[actions]
impl Mobis {
    /// Paints a yellow rectangle over each selected area of the room.
    #[overlay(if !self.areas.is_empty())]
    fn area_marks(&mut self, over: &mut Overlay) {
        for area in &self.areas {
            for x in area[0]..=area[2] {
                for y in area[1]..=area[3] {
                    over.tile((x, y)).paint(highlight()).opacity(35);
                }
            }
        }
    }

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
        let pending = self.pending;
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
            ui.text(count_furni(total));
            ui.input("Search", &mut self.search);
            ui.separator();

            ui.row(|ui| {
                let label = if self.selecting { "Cancel selection" } else { "Select area" };
                if ui.link(label).clicked() {
                    self.selecting = !self.selecting;
                    self.corner = None;
                    self.pending = None;
                    refresh(
                        &Rules {
                            hidden: &self.hidden,
                            areas: &self.areas,
                            owners: &self.owners,
                            singles: &self.singles,
                        },
                        None,
                    );
                }
                if !self.areas.is_empty() && ui.link("Clear areas").clicked() {
                    self.areas.clear();
                    refresh(
                        &Rules {
                            hidden: &self.hidden,
                            areas: &self.areas,
                            owners: &self.owners,
                            singles: &self.singles,
                        },
                        self.pending,
                    );
                }
            });
            if self.selecting {
                ui.text("Click two tiles of the room: the corners of the area.");
            }

            // Nothing is hidden until the player confirms.
            if let Some(area) = pending {
                let n = furni_in_area(&area);
                ui.text(format!("Hide {} furni in this area?", n));
                ui.row(|ui| {
                    if ui.link("Yes").clicked() {
                        self.areas.push(area);
                        self.pending = None;
                        refresh(
                            &Rules {
                                hidden: &self.hidden,
                                areas: &self.areas,
                                owners: &self.owners,
                                singles: &self.singles,
                            },
                            None,
                        );
                    }
                    if ui.link("No").clicked() {
                        self.pending = None;
                        refresh(
                            &Rules {
                                hidden: &self.hidden,
                                areas: &self.areas,
                                owners: &self.owners,
                                singles: &self.singles,
                            },
                            None,
                        );
                    }
                });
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
                            singles: &self.singles,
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
                            singles: &self.singles,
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
                                            singles: &self.singles,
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
                                        singles: &self.singles,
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
                                            singles: &self.singles,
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
                                        singles: &self.singles,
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
                                    singles: &self.singles,
                                },
                            );
                        }
                    });
                });
            }

            // The furni hidden one by one, in the same list as the kinds, with their picture.
            for (index, single) in self.singles.clone().iter().enumerate() {
                any = true;
                let number = single.number;
                let on_wall = single.on_wall;
                let code = single.code.clone();
                let name = single.name.clone();
                let key = format!("single-{}-{}", number, on_wall);
                ui.id(&key, |ui| {
                    ui.row(|ui| {
                        ui.slot((kinds.len() + index) as u32).furni(&code);
                        let place = if on_wall { " (on the wall)" } else { "" };
                        ui.text(format!("{}{}", name, place));
                        if ui.link("Show").clicked() {
                            self.singles.retain(|s| !(s.number == number && s.on_wall == on_wall));
                            refresh(
                                &Rules {
                                    hidden: &self.hidden,
                                    areas: &self.areas,
                                    owners: &self.owners,
                                    singles: &self.singles,
                                },
                                self.pending,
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
                                        singles: &self.singles,
                                    },
                                );
                            }
                        });
                    });
                }
            }

            if !self.areas.is_empty() {
                any = true;
                ui.title("Areas");
                for (index, area) in self.areas.clone().iter().enumerate() {
                    let area = *area;
                    let key = format!("area-{}", index);
                    let id = format!("{:?}", area);
                    let open = !self.collapsed.contains(&id);
                    let kinds_here = kinds_in_area(&area);
                    let count: usize = kinds_here.values().map(|(_, n)| *n).sum();
                    ui.id(&key, |ui| {
                        ui.row(|ui| {
                            ui.text(format!(
                                "Area ({}, {}) to ({}, {}): {} furni",
                                area[0], area[1], area[2], area[3], count
                            ));
                            if ui.link(if open { "Collapse" } else { "Expand" }).clicked() {
                                if open {
                                    self.collapsed.push(id.clone());
                                } else {
                                    self.collapsed.retain(|c| *c != id);
                                }
                            }
                            if ui.link("Show").clicked() {
                                self.areas.retain(|a| *a != area);
                                refresh(
                                    &Rules {
                                        hidden: &self.hidden,
                                        areas: &self.areas,
                                        owners: &self.owners,
                                        singles: &self.singles,
                                    },
                                    self.pending,
                                );
                            }
                        });
                        if open {
                            for (slot, (name, (code, n))) in kinds_here.iter().enumerate() {
                                ui.id(code, |ui| {
                                    ui.row(|ui| {
                                        ui.slot(slot as u32).furni(code);
                                        ui.text(format!("{} ({})", name, n));
                                    });
                                });
                            }
                        }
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
