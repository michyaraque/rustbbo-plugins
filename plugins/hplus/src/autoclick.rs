use plugins::prelude::*;

const MIN_DELAY: u32 = 100;
const DEFAULT_DELAY: u32 = 250;
const DEFAULT_ONE_WAY_DELAY: u32 = 500;
const MAX_DELAY: u32 = 60_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
enum FurniAction {
    #[default]
    Auto,
    Walk,
    Use,
}

#[derive(Debug, Clone)]
struct AutoClickItem {
    id: FurniId,
    action: FurniAction,
    is_one_way_door: bool,
}

#[derive(Clone, Copy)]
struct FurniFootprint {
    origin: Tile,
    width: i32,
    length: i32,
}

impl FurniFootprint {
    fn contains(self, tile: Tile) -> bool {
        tile.x >= self.origin.x
            && tile.x < self.origin.x + self.width
            && tile.y >= self.origin.y
            && tile.y < self.origin.y + self.length
    }
}

#[derive(Clone, Copy)]
enum ArrivalTarget {
    OnTile(Tile),
    WithinOneTile(Tile),
    InsideFurni(FurniFootprint),
}

impl ArrivalTarget {
    fn reached(self, tile: Tile) -> bool {
        match self {
            Self::OnTile(target) => tile == target,
            Self::WithinOneTile(target) => tile.distance_to(target) <= 1,
            Self::InsideFurni(footprint) => footprint.contains(tile),
        }
    }
}

#[part]
pub struct AutoClick {
    #[skip]
    items: Vec<AutoClickItem>,
    #[skip]
    window_open: bool,
    #[skip]
    running: bool,
    #[skip]
    #[default(false)]
    capture_clicks: bool,
    #[skip]
    #[default(true)]
    repeat: bool,
    #[skip]
    #[default(true)]
    wait_for_arrival: bool,
    #[skip]
    #[default(DEFAULT_DELAY)]
    delay: u32,
    #[skip]
    #[default(DEFAULT_ONE_WAY_DELAY)]
    one_way_delay: u32,
    #[skip]
    #[default(DEFAULT_DELAY)]
    delay_after_action: u32,
    #[skip]
    next: usize,
    #[skip]
    waiting_for: Option<(FurniId, ArrivalTarget)>,
    #[skip]
    timer: Timer,
}

#[events]
impl Events for AutoClick {
    fn walk(&mut self, step: &mut Walk) {
        if self.capture_clicks {
            step.cancel();
        }
    }

    fn click(&mut self, click: &mut Click) {
        if !self.window_open || !self.capture_clicks || self.running {
            return;
        }
        let Some(furni) = click.target.furni() else {
            return;
        };
        if let Some(index) = self.items.iter().position(|item| item.id == furni.id) {
            self.items.remove(index);
        } else {
            self.items.push(AutoClickItem {
                id: furni.id,
                action: FurniAction::Auto,
                is_one_way_door: Self::is_one_way_door(furni),
            });
        }
        click.cancel();
    }

    fn room_left(&mut self, _: &RoomLeft) {
        self.stop();
        self.items.clear();
        self.window_open = false;
        Self::WINDOW.close();
    }

    fn arrived(&mut self, arrived: &Arrived) {
        let Some((id, target)) = self.waiting_for else {
            return;
        };
        let Some(furni) = Furniture.with_id(id) else {
            self.waiting_for = None;
            self.schedule_next();
            return;
        };
        if furni.tile.is_none() || target.reached(arrived.tile) {
            self.waiting_for = None;
            if matches!(target, ArrivalTarget::OnTile(_)) {
                self.run_next_at(Some(arrived.tile));
            }
            self.schedule_next();
            return;
        }
        match target {
            ArrivalTarget::OnTile(destination) => Self::walk_to_tile(arrived.tile, destination),
            ArrivalTarget::InsideFurni(_) => {
                Self::walk_to_furni(&furni, Some(arrived.tile));
            }
            ArrivalTarget::WithinOneTile(_) => {}
        }
        self.schedule_next();
    }
}

impl AutoClick {
    fn is_one_way_door(furni: &Furni) -> bool {
        furni
            .class
            .code
            .split('*')
            .next()
            .is_some_and(|code| code.eq_ignore_ascii_case("one_way_door"))
    }

    fn previous_item_is_one_way_door(&self) -> bool {
        self.next
            .checked_sub(1)
            .and_then(|index| self.items.get(index))
            .is_some_and(|item| item.action != FurniAction::Walk && item.is_one_way_door)
    }

    fn walk_to_tile(current: Tile, destination: Tile) {
        if current != destination {
            Me.walk(destination);
        }
    }

    fn use_one_way_door(&self, furni: &Furni) {
        furni.use_it();
    }

    fn walk_to_furni(furni: &Furni, current: Option<Tile>) -> Option<FurniFootprint> {
        let target = furni.tile?;
        let current = current?;
        let (width, length) = if matches!(
            furni.direction,
            Direction::NorthEast | Direction::East | Direction::SouthWest | Direction::West
        ) {
            (furni.class.length.max(1), furni.class.width.max(1))
        } else {
            (furni.class.width.max(1), furni.class.length.max(1))
        };
        let footprint = FurniFootprint {
            origin: target,
            width: i32::from(width),
            length: i32::from(length),
        };
        let destination = Room
            .tiles()
            .into_iter()
            .filter(|tile| footprint.contains(*tile))
            .filter_map(|tile| {
                if tile == current {
                    Some((0, tile))
                } else {
                    let path = Room.way(current, tile);
                    (!path.is_empty()).then_some((path.len(), tile))
                }
            })
            .min_by_key(|(steps, tile)| (*steps, tile.x, tile.y))
            .map(|(_, tile)| tile);
        let destination = destination?;
        if current != destination {
            Me.walk(destination);
        }
        Some(footprint)
    }

    fn stop(&mut self) {
        self.timer.stop();
        self.running = false;
        self.next = 0;
        self.waiting_for = None;
    }

    fn schedule_next(&mut self) {
        if !self.running {
            self.timer.stop();
            return;
        }
        if self.waiting_for.is_some_and(|(_, target)| {
            matches!(
                target,
                ArrivalTarget::OnTile(_) | ArrivalTarget::WithinOneTile(_)
            )
        }) {
            self.timer.stop();
            return;
        }
        self.timer.automate(
            Duration::from_millis(u64::from(self.delay_after_action.max(MIN_DELAY))),
            |auto_click: &mut Self| auto_click.run_next(),
        );
    }

    fn clear(&mut self) {
        self.stop();
        self.items.clear();
    }

    fn start(&mut self) {
        if Room.info().is_none() {
            Chat.notice("You are not in a room");
            return;
        }
        if self.items.is_empty() {
            Chat.notice("Add at least one furni first");
            return;
        }
        self.capture_clicks = false;
        self.running = true;
        self.next = 0;
        self.waiting_for = None;
        self.run_next_at(Me.tile());
        self.schedule_next();
    }

    fn run_next(&mut self) {
        if !self.running {
            return;
        }
        if let Some((id, target)) = self.waiting_for {
            let Some(furni) = Furniture.with_id(id) else {
                self.waiting_for = None;
                self.run_next_at(Me.tile());
                self.schedule_next();
                return;
            };
            if furni.tile.is_some() {
                match target {
                    ArrivalTarget::OnTile(destination) => {
                        if let Some(current) = Me.tile() {
                            Self::walk_to_tile(current, destination);
                        }
                    }
                    ArrivalTarget::InsideFurni(_) => {
                        Self::walk_to_furni(&furni, Me.tile());
                    }
                    ArrivalTarget::WithinOneTile(_) => self.timer.stop(),
                }
                self.schedule_next();
                return;
            }
            self.waiting_for = None;
        }
        self.run_next_at(Me.tile());
        self.schedule_next();
    }

    fn run_next_at(&mut self, current: Option<Tile>) {
        if !self.running {
            return;
        }

        if self.next >= self.items.len() {
            if self.repeat {
                self.next = 0;
            } else {
                self.stop();
                return;
            }
        }

        let item = self.items[self.next].clone();
        let Some(furni) = Furniture.with_id(item.id) else {
            self.finish_item();
            return;
        };

        if item.action != FurniAction::Walk
            && Self::is_one_way_door(&furni)
            && !self.previous_item_is_one_way_door()
            && self.wait_for_arrival
            && let Some(target) = furni.tile
        {
            let approach = furni.direction.from(target);
            if current != Some(approach) {
                let Some(current) = current else {
                    return;
                };
                Self::walk_to_tile(current, approach);
                self.waiting_for = Some((item.id, ArrivalTarget::OnTile(approach)));
                return;
            }
        }

        self.delay_after_action = if item.action != FurniAction::Walk && item.is_one_way_door {
            self.one_way_delay
        } else {
            self.delay
        };
        let arrival_target = match item.action {
            FurniAction::Auto if Self::is_one_way_door(&furni) => {
                self.use_one_way_door(&furni);
                None
            }
            FurniAction::Auto
                if furni.class.can_sit || furni.class.can_walk || furni.class.can_lie =>
            {
                let Some(destination) = Self::walk_to_furni(&furni, current) else {
                    if self.wait_for_arrival {
                        return;
                    }
                    Chat.notice("No reachable tile near this furni");
                    self.finish_item();
                    return;
                };
                Some(ArrivalTarget::InsideFurni(destination))
            }
            FurniAction::Auto => {
                furni.use_it();
                furni.tile.map(ArrivalTarget::WithinOneTile)
            }
            FurniAction::Walk => {
                let Some(destination) = Self::walk_to_furni(&furni, current) else {
                    if self.wait_for_arrival {
                        return;
                    }
                    Chat.notice("No reachable tile near this furni");
                    self.finish_item();
                    return;
                };
                Some(ArrivalTarget::InsideFurni(destination))
            }
            FurniAction::Use => {
                if Self::is_one_way_door(&furni) {
                    self.use_one_way_door(&furni);
                    None
                } else {
                    furni.use_it();
                    furni.tile.map(ArrivalTarget::WithinOneTile)
                }
            }
        };
        self.next += 1;
        if self.wait_for_arrival
            && let Some(target) = arrival_target
            && current.is_none_or(|current| !target.reached(current))
        {
            self.waiting_for = Some((item.id, target));
        }
        if self.next >= self.items.len() && !self.repeat {
            self.stop();
        }
    }

    fn finish_item(&mut self) {
        self.next += 1;
        if self.next >= self.items.len() && !self.repeat {
            self.stop();
        }
    }
}

#[actions]
impl AutoClick {
    #[window("AutoClick", width = 460, height = 420)]
    fn window(&mut self, ui: &mut Ui) {
        ui.text("Enable Capture room clicks to select furni in the room.");
        ui.text("Starting keeps the window open. Press Stop to end the sequence.");
        ui.toggle("Capture room clicks", &mut self.capture_clicks);
        ui.toggle("Repeat the sequence", &mut self.repeat);
        let wait_changed = ui
            .toggle(
                "Wait for the user to reach each furni before the next action",
                &mut self.wait_for_arrival,
            )
            .changed();
        let delay_changed = ui
            .number(
                "Delay between actions (ms)",
                &mut self.delay,
                MIN_DELAY..=MAX_DELAY,
            )
            .changed();
        let one_way_delay_changed = ui
            .number(
                "Delay between one-way gates (ms)",
                &mut self.one_way_delay,
                MIN_DELAY..=MAX_DELAY,
            )
            .changed();
        if self.running && (wait_changed || delay_changed || one_way_delay_changed) {
            if wait_changed && !self.wait_for_arrival {
                self.waiting_for = None;
            }
            self.schedule_next();
        }

        ui.row(|ui| {
            if self.running {
                if ui.button("Stop").clicked() {
                    self.stop();
                }
            } else if ui.button("Start").clicked() {
                self.start();
            }
            if ui.button("Clear items").clicked() {
                self.clear();
            }
        });

        ui.title("Sequence - Drag rows to change the order");
        let mut remove = None;
        let mut index = 0;
        ui.enabled(!self.running, |ui| {
            let _ = ui.sortable(&mut self.items, |ui, item| {
                let name = Furniture
                    .with_id(item.id)
                    .map(|furni| {
                        if furni.class.name.is_empty() {
                            format!("Furni {}", item.id.number)
                        } else {
                            format!("{} ({})", furni.class.name, item.id.number)
                        }
                    })
                    .unwrap_or_else(|| format!("Furni {} (left room)", item.id.number));
                ui.text(name);
                ui.choice("Action", &mut item.action);
                if ui.button("Remove").clicked() {
                    remove = Some(index);
                }
                index += 1;
            });
        });
        if let Some(index) = remove {
            self.items.remove(index);
            if self.next > index {
                self.next -= 1;
            }
            if self.items.is_empty() {
                self.stop();
            }
        }
    }

    /// Opens the auto-click sequence, or stops it while keeping its items.
    #[command("autoclick")]
    pub(crate) fn open_or_stop(&mut self) {
        if self.running {
            self.stop();
        }
        self.window_open = true;
        Self::WINDOW.open();
    }

    #[overlay]
    fn mark_items(&self, over: &mut Overlay) {
        for (index, item) in self.items.iter().enumerate() {
            if Furniture.with_id(item.id).is_some() {
                over.furni(item.id)
                    .text((index + 1).to_string())
                    .color(Color::WHITE)
                    .background(Color::of(0xB00020));
            }
        }
    }
}
