use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::feedback::{switch, tell};

/// IDs and positions of users and furni.
#[part]
pub struct Numbers {
    is_shown: bool,
}

impl Area for Numbers {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![("Show IDs and positions", &mut self.is_shown)]
    }
}

fn copy(number: impl ToString) {
    Clipboard.write(number);
    tell("The number is copied");
}

fn draw(
    ui: &mut Ui,
    id: impl ToString,
    position: Option<String>,
    rotation: Option<String>,
    state: Option<String>,
) {
    let id = id.to_string();
    ui.row(|ui| {
        ui.text(format!("ID: {id}"));
        if ui.link("Copy").clicked() {
            copy(&id);
        }
    });
    ui.text(format!(
        "Position (X, Y, Z): {}",
        position.unwrap_or_else(|| "not available".to_owned())
    ))
    .small();
    if let Some(rotation) = rotation {
        ui.text(format!("Rotation: {rotation}")).small();
    }
    if let Some(state) = state {
        ui.text(format!("State: {state}")).small();
    }
}

impl Numbers {
    pub fn is_shown(&self) -> bool {
        self.is_shown
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        ui.toggle("Show IDs and positions", &mut self.is_shown);
        ui.text("IDs, X/Y/Z positions, rotation and state appear in user and furni information.")
            .small();
    }
}

fn user_details(user: &User) -> (Option<String>, Option<String>, Option<String>) {
    let Some(spot) = user.spot() else {
        return (None, None, None);
    };
    (
        Some(format!("{}, {}, {}", spot.tile.x, spot.tile.y, spot.height)),
        Some(format!("{:?}", spot.direction)),
        Some(format!("{:?}", spot.pose)),
    )
}

fn furni_position(furni: &Furni) -> Option<String> {
    let tile = furni.tile?;
    Some(format!("{}, {}, {}", tile.x, tile.y, furni.height))
}

fn furni_rotation(furni: &Furni) -> String {
    format!("{:?}", furni.direction)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn furni_position_uses_the_furnis_actual_z_instead_of_the_tile_surface() {
        let furni = Furni {
            tile: Some((8, 41).into()),
            height: 2.0,
            ..Furni::default()
        };
        assert_eq!(furni_position(&furni).as_deref(), Some("8, 41, 2"));
    }
}

#[actions]
impl Numbers {
    #[panel(Panel::User, "Info", if self.is_shown)]
    fn of_user(&mut self, ui: &mut Ui, user: User) {
        let (position, rotation, state) = user_details(&user);
        draw(ui, user.id, position, rotation, state);
    }

    #[panel(Panel::Furni, "Info", if self.is_shown)]
    fn of_furni(&mut self, ui: &mut Ui, furni: Furni) {
        draw(
            ui,
            furni.id,
            furni_position(&furni),
            Some(furni_rotation(&furni)),
            Some(furni.state.to_string()),
        );
    }

    #[menu(Menu::Pet, "Show ID and position", if self.is_shown)]
    fn of_pet(&mut self, pet: Pet) {
        let position = pet.spot().map_or_else(
            || "not available".to_owned(),
            |spot| format!("{}, {}, {}", spot.tile.x, spot.tile.y, spot.height),
        );
        Chat.notice(format!("ID: {}; Position (X, Y, Z): {}", pet.id, position));
    }

    /// Shows IDs, positions, rotation and state in user and furni information, or stops.
    #[command("showinfo")]
    fn show(&mut self) {
        switch("Show IDs and positions", &mut self.is_shown);
    }

    /// Copies the number of the user or the furni that is selected.
    #[command("copyid")]
    fn copy_selected(&mut self) {
        if let Some(user) = Users.selected() {
            copy(user.id);
        } else if let Some(furni) = Furniture.selected() {
            copy(furni.id);
        } else {
            tell("Click a user or a furni first");
        }
    }
}
