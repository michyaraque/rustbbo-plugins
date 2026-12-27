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

fn z_axis(height: f32) -> String {
    let rounded = format!("{height:.2}");
    rounded
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn rotation(direction: Direction) -> String {
    let (number, compass) = match direction {
        Direction::North => (0, "N"),
        Direction::NorthEast => (1, "NE"),
        Direction::East => (2, "E"),
        Direction::SouthEast => (3, "SE"),
        Direction::South => (4, "S"),
        Direction::SouthWest => (5, "SW"),
        Direction::West => (6, "W"),
        Direction::NorthWest => (7, "NW"),
        _ => (0, "?"),
    };
    format!("{number} ({compass})")
}

fn user_details(user: &User) -> (Option<String>, Option<String>, Option<String>) {
    let Some(spot) = user.spot() else {
        return (None, None, None);
    };
    (
        Some(format!(
            "{}, {}, {}",
            spot.tile.x,
            spot.tile.y,
            z_axis(spot.height)
        )),
        Some(rotation(spot.direction)),
        Some(format!("{:?}", spot.pose)),
    )
}

fn furni_position(furni: &Furni) -> Option<String> {
    let tile = furni.tile?;
    Some(format!("{}, {}, {}", tile.x, tile.y, z_axis(furni.height)))
}

fn furni_rotation(furni: &Furni) -> String {
    rotation(furni.direction)
}

fn pet_details(pet: &Pet) -> (Option<String>, Option<String>, Option<String>) {
    let Some(spot) = pet.spot() else {
        return (None, None, None);
    };
    (
        Some(format!(
            "{}, {}, {}",
            spot.tile.x,
            spot.tile.y,
            z_axis(spot.height)
        )),
        Some(rotation(spot.direction)),
        Some(format!("{:?}", spot.pose)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn furni_position_uses_the_furnis_actual_z_instead_of_the_tile_surface() {
        let furni = Furni {
            tile: Some((8, 41).into()),
            height: 2.126,
            ..Furni::default()
        };
        assert_eq!(furni_position(&furni).as_deref(), Some("8, 41, 2.13"));
    }

    #[test]
    fn z_axis_is_rounded_to_two_decimals_and_trims_trailing_zeroes() {
        assert_eq!(
            ["2.0", "2.1", "2.13", "0.0"].map(|height| z_axis(height.parse().unwrap())),
            ["2", "2.1", "2.13", "0"]
        );
    }

    #[test]
    fn rotations_use_the_clients_numeric_order_and_compass_names() {
        assert_eq!(
            [
                Direction::North,
                Direction::NorthEast,
                Direction::East,
                Direction::SouthEast,
                Direction::South,
                Direction::SouthWest,
                Direction::West,
                Direction::NorthWest,
            ]
            .map(rotation),
            [
                "0 (N)", "1 (NE)", "2 (E)", "3 (SE)", "4 (S)", "5 (SW)", "6 (W)", "7 (NW)"
            ]
        );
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

    #[panel(Panel::Pet, "Info", if self.is_shown)]
    fn of_pet(&mut self, ui: &mut Ui, pet: Pet) {
        let (position, rotation, state) = pet_details(&pet);
        draw(ui, pet.id, position, rotation, state);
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
