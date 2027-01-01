use plugins::prelude::*;

use crate::feedback::{alert, tell};

const IN_PAGE: usize = 10;
const IN_ROW: u32 = 5;
const FEMALE: &str = "F";
const MALE: &str = "M";

/// A look and the name the player gave it.
#[saved]
pub struct Outfit {
    look: Look,
    name: String,
}

/// The looks you keep.
#[part]
pub struct Wardrobe {
    outfits: Vec<Outfit>,
    #[skip]
    search: String,
    #[skip]
    page: usize,
    #[skip]
    chosen: Option<usize>,
    #[skip]
    new_name: String,
}

/// A look as a text that `:figure` reads.
fn shared(look: &Look, name: &str) -> String {
    let letter = if look.gender == Gender::Female {
        FEMALE
    } else {
        MALE
    };
    format!("{} {letter} {name}", look.figure)
}

fn read(text: &str, usual: Gender) -> Look {
    read_named(text, usual).0
}

fn read_named(text: &str, usual: Gender) -> (Look, Option<String>) {
    let mut parts = text.split_whitespace();
    let figure = parts.next().unwrap_or_default();
    let letter = parts.next().unwrap_or_default();
    let gender = match letter {
        letter if letter.eq_ignore_ascii_case(FEMALE) => Gender::Female,
        letter if letter.eq_ignore_ascii_case(MALE) => Gender::Male,
        _ => usual,
    };
    let name = parts.collect::<Vec<_>>().join(" ");
    (
        Look::new(figure, gender),
        (!name.is_empty()).then_some(name),
    )
}

fn is_valid_look(look: &Look) -> bool {
    !look.garments().is_empty()
}

fn all_shared(outfits: &[Outfit]) -> Result<String, serde_json::Error> {
    serde_json::to_string(outfits)
}

fn read_all(text: &str) -> Result<Vec<Outfit>, serde_json::Error> {
    serde_json::from_str(text)
}

impl Wardrobe {
    fn pages(&self) -> usize {
        self.visible_count().div_ceil(IN_PAGE).max(1)
    }

    fn previous_page(page: usize, pages: usize) -> usize {
        if page == 0 { pages - 1 } else { page - 1 }
    }

    fn next_page(page: usize, pages: usize) -> usize {
        (page + 1) % pages
    }

    fn visible_count(&self) -> usize {
        self.outfits
            .iter()
            .filter(|outfit| Self::matches_search(&outfit.name, &self.search))
            .count()
    }

    fn matches_search(name: &str, search: &str) -> bool {
        let search = search.trim();
        search.is_empty() || name.to_lowercase().contains(&search.to_lowercase())
    }

    fn place_of(&self, name: &str) -> Option<usize> {
        self.outfits
            .iter()
            .position(|outfit| outfit.name.to_lowercase() == name.trim().to_lowercase())
    }

    /// Keeps a look under a name, in the place of the one that had it.
    fn keep(&mut self, name: &str, look: Look) {
        let name = if name.trim().is_empty() {
            self.free_name()
        } else {
            name.trim().to_owned()
        };
        let at = self.place_of(&name).unwrap_or(self.outfits.len());
        let outfit = Outfit { name, look };
        match self.outfits.get_mut(at) {
            Some(before) => *before = outfit,
            None => self.outfits.push(outfit),
        }
        self.search.clear();
        self.page = at / IN_PAGE;
        self.chosen = Some(at);
    }

    fn free_name(&self) -> String {
        let mut names = (self.outfits.len() + 1..).map(|number| number.to_string());
        names
            .find(|name| self.place_of(name).is_none())
            .unwrap_or_default()
    }

    fn pasted_name(&self) -> String {
        (1..)
            .map(|number| format!("PastedLook{number}"))
            .find(|name| self.place_of(name).is_none())
            .unwrap_or_default()
    }

    fn remove(&mut self, at: usize) {
        self.outfits.remove(at);
        self.chosen = None;
        self.page = self.page.min(self.pages() - 1);
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        ui.group("Save a look", |ui| {
            ui.row(|ui| {
                ui.input("Name", &mut self.new_name)
                    .placeholder("For what you wear now")
                    .longest(24);
                if ui.button("Save").clicked()
                    && let Some(me) = Me.about()
                {
                    let name = std::mem::take(&mut self.new_name);
                    self.keep(&name, me.look);
                }
            });
        });
        ui.group("Your saved looks", |ui| {
            if self.outfits.is_empty() {
                ui.text("Nothing here yet. You can keep another user's look with :saveclone.")
                    .small();
            }
            ui.row(|ui| {
                if ui.button("Copy all looks").clicked() {
                    match all_shared(&self.outfits) {
                        Ok(text) => {
                            Clipboard.write(text);
                            alert("Your looks are copied");
                        }
                        Err(_) => alert("Could not encode saved looks as JSON"),
                    }
                }
                if ui.button("Paste look").clicked() {
                    let Some(text) = Clipboard.read() else {
                        alert("The clipboard does not contain a valid look");
                        return;
                    };
                    let usual = Me.about().map_or(Gender::Female, |me| me.look.gender);
                    let (look, pasted_name) = read_named(&text, usual);
                    if !is_valid_look(&look) {
                        alert("The clipboard does not contain a valid look");
                    } else {
                        let name = pasted_name.unwrap_or_else(|| {
                            let name = std::mem::take(&mut self.new_name);
                            if name.trim().is_empty() {
                                self.pasted_name()
                            } else {
                                name
                            }
                        });
                        self.new_name.clear();
                        self.keep(&name, look);
                        alert("The look is in your wardrobe");
                    }
                }
                if ui
                    .button("Paste all looks")
                    .confirm("Replace all your saved looks with the copied ones?")
                    .clicked()
                {
                    match Clipboard.read().map(|text| read_all(&text)) {
                        Some(Ok(outfits)) => {
                            self.outfits = outfits;
                            (self.page, self.chosen) = (0, None);
                            self.search.clear();
                        }
                        Some(Err(_)) => alert("What you copied are not saved looks of HPlus"),
                        None => alert("What you copied are not saved looks of HPlus"),
                    }
                }
                if ui
                    .button("Clear all looks")
                    .confirm("Delete all your looks?")
                    .clicked()
                {
                    self.clear();
                }
            });
            if self.outfits.is_empty() {
                return;
            }
            if ui.input("Find a look", &mut self.search).changed() {
                self.page = 0;
                self.chosen = None;
            }
            if self.visible_count() == 0 {
                ui.text("No looks match your search.").small();
                return;
            }
            self.draw_page(ui);
            if self.pages() > 1 {
                self.draw_turner(ui);
            }
            if let Some(at) = self
                .chosen
                .filter(|&at| at < self.outfits.len())
                .filter(|&at| Self::matches_search(&self.outfits[at].name, &self.search))
            {
                self.draw_chosen(ui, at);
            }
        });
    }

    fn draw_page(&mut self, ui: &mut Ui) {
        self.page = self.page.min(self.pages() - 1);
        let search = self.search.trim().to_lowercase();
        ui.grid(IN_ROW, |ui| {
            for (at, outfit) in self
                .outfits
                .iter()
                .enumerate()
                .filter(|(_, outfit)| {
                    search.is_empty() || outfit.name.to_lowercase().contains(&search)
                })
                .skip(self.page * IN_PAGE)
                .take(IN_PAGE)
            {
                ui.column(|ui| {
                    if ui.avatar(&outfit.look).centred().clicked() {
                        self.chosen = Some(at);
                    }
                    let name = ui.text(&outfit.name).centred();
                    if self.chosen == Some(at) {
                        name.bold();
                    }
                });
            }
        });
    }

    fn draw_turner(&mut self, ui: &mut Ui) {
        let (page, pages) = (self.page, self.pages());
        ui.row(|ui| {
            if ui.button("Previous").clicked() {
                self.page = Self::previous_page(page, pages);
            }
            ui.text(format!("{} / {pages}", page + 1)).centred();
            if ui.button("Next").clicked() {
                self.page = Self::next_page(page, pages);
            }
        });
    }

    fn draw_chosen(&mut self, ui: &mut Ui, at: usize) {
        let mut is_removed = false;
        let Some(outfit) = self.outfits.get_mut(at) else {
            return;
        };
        ui.group("Selected look", |ui| {
            ui.input("Its name", &mut outfit.name).longest(24);
            ui.row(|ui| {
                if ui.button("Wear it").clicked() {
                    Me.wear(&outfit.look);
                }
                if ui.button("Copy to share it").clicked() {
                    Clipboard.write(shared(&outfit.look, &outfit.name));
                }
                is_removed = ui
                    .button("Delete it")
                    .confirm("Delete this look?")
                    .clicked();
            });
        });
        if is_removed {
            self.remove(at);
        }
    }
}

#[actions]
impl Wardrobe {
    /// Dresses you like a user: the one you say or the selected one. What you do not have is left out.
    #[command("clone")]
    fn copy(&mut self, user: User) {
        user.copy_look();
    }

    /// Keeps the look of a user among yours.
    #[command("saveclone")]
    fn keep_look(&mut self, user: User) {
        self.keep(&user.name, user.look);
    }

    /// Keeps what you wear with a name.
    #[command("savelook")]
    #[ask("What do you call it?")]
    fn save(&mut self, name: String) {
        if let Some(me) = Me.about() {
            self.keep(&name, me.look);
        }
    }

    /// Wears a look of your wardrobe by its name.
    #[command("uselook")]
    #[ask("Which look?")]
    fn wear(&mut self, name: String) {
        match self.place_of(&name) {
            Some(at) => Me.wear(&self.outfits[at].look),
            None => tell("There is nothing with that name"),
        }
    }

    /// Deletes a look of your wardrobe by its name.
    #[command("removelook")]
    #[ask("Which look?")]
    fn throw_away(&mut self, name: String) {
        match self.place_of(&name) {
            Some(at) => self.remove(at),
            None => tell("There is nothing with that name"),
        }
    }

    /// Deletes every look of your wardrobe.
    #[command("clearlooks")]
    #[confirm("Delete all your looks?")]
    fn empty(&mut self) {
        self.clear();
    }

    fn clear(&mut self) {
        self.outfits.clear();
        (self.search, self.page, self.chosen) = (String::new(), 0, None);
    }

    /// Wears a look that somebody shared with you: paste it after the command.
    #[command("figure")]
    fn wear_shared(&mut self, text: String) {
        if let Some(me) = Me.about().filter(|_| !text.is_empty()) {
            Me.wear(&read(&text, me.look.gender));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(figure: &str) -> Look {
        Look::new(figure, Gender::Female)
    }

    #[test]
    fn a_look_is_shared_as_a_text() {
        assert_eq!(
            read(&shared(&look("hd-180-1"), "Party"), Gender::Male),
            look("hd-180-1")
        );
        assert_eq!(read("hd-180-1", Gender::Male).gender, Gender::Male);
    }

    #[test]
    fn shared_look_appends_its_name_after_figure_and_gender() {
        assert_eq!(
            shared(&look("hd-180-1"), "Party Outfit"),
            "hd-180-1 F Party Outfit"
        );
    }

    #[test]
    fn shared_look_can_carry_a_multiword_name_after_its_gender() {
        let (look, name) = read_named(
            "hr-515-40.hd-600-10.ch-665-1408 F Lilithcita de oro",
            Gender::Male,
        );
        assert_eq!(look.figure, "hr-515-40.hd-600-10.ch-665-1408");
        assert_eq!(look.gender, Gender::Female);
        assert_eq!(name.as_deref(), Some("Lilithcita de oro"));
    }

    #[test]
    fn empty_or_unrecognized_figures_are_not_valid_shared_looks() {
        assert!(!is_valid_look(&read("", Gender::Female)));
        assert!(!is_valid_look(&read("anything at all", Gender::Female)));
        assert!(is_valid_look(&read(
            "hd-600-10.ch-665-1408",
            Gender::Female
        )));
    }

    #[test]
    fn a_name_has_only_one_look() {
        let mut wardrobe = Wardrobe::default();
        wardrobe.keep("Party", look("hd-180-1"));
        wardrobe.keep(" party ", look("hd-190-2"));
        assert_eq!(
            (wardrobe.outfits.len(), &wardrobe.outfits[0].look),
            (1, &look("hd-190-2"))
        );
        wardrobe.keep("", look("hd-1-1"));
        assert_eq!(
            (wardrobe.outfits[1].name.as_str(), wardrobe.place_of("2")),
            ("2", Some(1))
        );
    }

    #[test]
    fn pasted_looks_use_a_unique_default_name_or_the_entered_name() {
        let mut wardrobe = Wardrobe::default();
        wardrobe.keep("PastedLook1", look("existing"));
        assert_eq!(wardrobe.pasted_name(), "PastedLook2");

        let name = wardrobe.pasted_name();
        let (look, pasted_name) = read_named("hr-515-40.hd-600-10.ch-665-1408 F", Gender::Male);
        wardrobe.keep(&name, look);
        assert_eq!(pasted_name, None);
        assert_eq!(wardrobe.outfits[1].name, "PastedLook2");
        assert_eq!(
            wardrobe.outfits[1].look.figure,
            "hr-515-40.hd-600-10.ch-665-1408"
        );
        assert_eq!(wardrobe.outfits[1].look.gender, Gender::Female);

        wardrobe.keep("Custom name", read("figure M", Gender::Female));
        assert_eq!(wardrobe.outfits[2].name, "Custom name");
        assert_eq!(wardrobe.outfits[2].look.gender, Gender::Male);
    }

    #[test]
    fn search_matches_look_names_without_case_sensitivity() {
        assert!(Wardrobe::matches_search("Summer Outfit", "summer"));
        assert!(Wardrobe::matches_search("Summer Outfit", "OUT"));
        assert!(!Wardrobe::matches_search("Summer Outfit", "winter"));
        assert!(Wardrobe::matches_search("Summer Outfit", "  "));
    }

    #[test]
    fn every_saved_look_round_trips_through_the_clipboard_format() {
        let outfits = vec![
            Outfit {
                look: look("hd-180-1.hr-100-61"),
                name: "Summer: party\nlook".into(),
            },
            Outfit {
                look: Look::new("", Gender::Male),
                name: "Empty".into(),
            },
        ];
        let json = all_shared(&outfits).expect("looks serialize");
        assert_eq!(
            json,
            r#"[{"look":{"figure":"hd-180-1.hr-100-61","gender":"Female"},"name":"Summer: party\nlook"},{"look":{"figure":"","gender":"Male"},"name":"Empty"}]"#
        );
        assert_eq!(read_all(&json).expect("looks deserialize"), outfits);
        assert!(read_all("[]").expect("empty look list is valid").is_empty());
        assert!(read_all("not valid JSON").is_err());
    }

    #[test]
    fn the_page_is_the_one_of_the_look_that_was_kept_and_never_an_empty_one() {
        let mut wardrobe = Wardrobe::default();
        (0..=IN_PAGE).for_each(|_| wardrobe.keep("", look("hd-1-1")));
        assert_eq!((wardrobe.pages(), wardrobe.page), (2, 1));
        wardrobe.remove(IN_PAGE);
        assert_eq!(
            (wardrobe.pages(), wardrobe.page, wardrobe.chosen),
            (1, 0, None)
        );
    }

    #[test]
    fn wardrobe_pages_wrap_in_both_directions() {
        assert_eq!(
            (
                Wardrobe::previous_page(0, 3),
                Wardrobe::previous_page(1, 3),
                Wardrobe::next_page(2, 3),
                Wardrobe::next_page(0, 3),
            ),
            (2, 0, 0, 1)
        );
    }
}
