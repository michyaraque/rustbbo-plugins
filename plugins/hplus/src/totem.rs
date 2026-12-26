use plugins::prelude::*;

use crate::feedback::tell;

const TICK: Duration = Duration::from_millis(500);
const SUPPORTED: [&str; 2] = ["lt_r26_totem3", "totem_planet"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Use,
    PickUp,
    Place,
}

#[part]
pub struct TotemHelper {
    #[skip]
    timer: Timer,
    #[skip]
    target: Option<(FurniId, Tile, Step)>,
}

#[events]
impl Events for TotemHelper {
    fn room_left(&mut self, _: &RoomLeft) {
        self.stop();
    }
}

impl TotemHelper {
    fn stop(&mut self) {
        self.timer.stop();
        self.target = None;
    }

    fn tick(&mut self) {
        if Room.info().is_none() {
            self.stop();
            return;
        }
        let Some((id, tile, step)) = self.target else {
            self.timer.stop();
            return;
        };
        match step {
            Step::Use => {
                if let Some(furni) = Furniture.with_id(id) {
                    furni.use_it();
                }
                self.target = Some((id, tile, Step::PickUp));
            }
            Step::PickUp => {
                if let Some(furni) = Furniture.with_id(id) {
                    furni.pick_up();
                }
                self.target = Some((id, tile, Step::Place));
            }
            Step::Place => {
                Outgoing::PlaceObject.send(format!("-{} {} {} 0", id.number, tile.x, tile.y));
                self.target = Some((id, tile, Step::Use));
            }
        }
    }
}

#[actions]
impl TotemHelper {
    /// Repeats using, picking up and placing a selected totem every 500 ms, or stops.
    #[command("totem")]
    fn toggle(&mut self) {
        if self.target.is_some() {
            self.stop();
            tell("Totem helper stopped");
            return;
        }
        let Some(furni) = Furniture.selected() else {
            tell("Select a totem first");
            return;
        };
        if !SUPPORTED.contains(&furni.class.code.as_str()) || furni.id.on_wall {
            tell("Unsupported furni");
            return;
        }
        let Some(tile) = furni.tile else {
            tell("The totem has no floor position");
            return;
        };
        if Room.info().is_none() {
            tell("You are not in a room");
            return;
        }
        self.target = Some((furni.id, tile, Step::Use));
        self.timer.automate(TICK, |helper: &mut Self| helper.tick());
        tell("Totem helper started");
    }
}
