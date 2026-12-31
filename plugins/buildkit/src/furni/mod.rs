mod traits;

use std::ops::RangeInclusive;

use plugins::prelude::*;

use traits::{Means, state_of};
pub use traits::{SMALL_STEP, STEP, Trait};

/// The numbers of the selected furni, on the floor or on a wall, to write where the player may.
#[part]
pub struct FurniInfo {
    #[default(true)]
    is_shown: bool,
    #[skip]
    has_asked: bool,
    /// Whether the player could edit the wired when it asked. With other rights the hotel may answer more.
    #[skip]
    could_edit: bool,
    /// Whether the hotel has said the variables of the room.
    #[skip]
    is_known: bool,
    /// The furni whose values were asked for, with what it drew then.
    #[skip]
    asked: Option<(FurniId, i32)>,
    /// Whether the hotel has said the values of that furni.
    #[skip]
    is_answered: bool,
}

#[events]
impl Events for FurniInfo {
    fn room_entered(&mut self) {
        *self = Self { is_shown: self.is_shown, ..Self::default() };
        if self.can_edit() {
            self.ask_variables_once();
        }
    }

    fn wired_variables(&mut self, _: &WiredVariables) {
        self.is_known = true;
    }

    fn wired_values(&mut self, values: &WiredValues) {
        self.is_answered |= self.asked.is_some_and(|(id, _)| values.owner == WiredOwner::Furni(id));
    }
}

impl FurniInfo {
    pub fn draw_options(&mut self, ui: &mut Ui) {
        ui.toggle("Position and state of the furni", &mut self.is_shown);
    }

    fn can_edit(&mut self) -> bool {
        let can_edit = Wired.can_edit();
        if can_edit != self.could_edit {
            (self.could_edit, self.has_asked, self.asked) = (can_edit, false, None);
        }
        can_edit
    }

    fn ask_variables_once(&mut self) {
        if !self.has_asked {
            self.has_asked = true;
            Wired.ask_variables();
        }
    }

    /// Asks for the values of a furni when it is selected, and again when it draws something else.
    fn ask_values_of(&mut self, furni: &Furni) {
        let now = (furni.id, furni.state);
        if self.asked != Some(now) {
            self.is_answered &= self.asked.is_some_and(|(id, _)| id == furni.id);
            self.asked = Some(now);
            furni.ask_wired_values();
        }
    }
}

#[actions]
impl FurniInfo {
    #[panel(Panel::Furni, "BuildKit", if self.is_shown)]
    fn info(&mut self, ui: &mut Ui, furni: Furni) {
        let can_edit = self.can_edit();
        self.ask_variables_once();
        self.ask_values_of(&furni);
        let variables = if can_edit { Wired.variables() } else { Vec::new() };
        let is_known = self.is_known || !can_edit || !variables.is_empty();
        ui.grid(2, |ui| {
            for &part in Trait::of(&furni) {
                let is_read = part != Trait::State || state_of(&furni).is_some();
                let means = part.means(&furni, &variables, can_edit);
                let is_known = is_known && (is_read || self.is_answered || means.is_none());
                let means = means.filter(|_| is_read);
                let is_written = ui.id((furni.id, part.label()), |ui| draw_trait(ui, &furni, part, (means, is_known)));
                if is_written && part == Trait::State {
                    self.asked = None;
                }
            }
        });
    }
}

/// Draws a number, and says whether the player has just written another one.
fn draw_trait(ui: &mut Ui, furni: &Furni, part: Trait, (means, is_known): (Option<Means>, bool)) -> bool {
    let mut is_written = false;
    ui.row(|ui| {
        ui.image(part.icon()).tip(part.label());
        match means.zip(part.range(furni)) {
            Some((means, range)) => is_written = draw_number(ui, furni, part, (means, range)),
            None if !is_known && let Some(range) = part.range(furni) => {
                ui.enabled(false, |ui| _ = ui.number("", &mut part.number(furni), range).decimals(part.decimals()).step(1.0).tip(part.label()));
            }
            None if part == Trait::Id => {
                if ui.link(part.text(furni)).tip("Copy the ID").clicked() {
                    Clipboard.write(part.text(furni));
                    Notifications.show("ID copied");
                }
            }
            None => _ = ui.text(part.text(furni)),
        }
    });
    is_written
}

fn draw_number(ui: &mut Ui, furni: &Furni, part: Trait, (means, range): (Means, RangeInclusive<f64>)) -> bool {
    let mut number = part.number(furni);
    let field = ui.number("", &mut number, range).decimals(part.decimals()).step(part.step());
    if !field.tip(part.label()).changed() {
        return false;
    }
    match means {
        Means::Wired(variable) => part.written(furni, number).map(|value| furni.set_wired_value(variable, value)),
        Means::Hand(spot) => part.moved(spot, number).map(|spot| furni.move_to(spot)),
    }
    .is_some()
}

#[cfg(test)]
mod tests;
