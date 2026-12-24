mod boxes;
mod stack;
mod worker;

use std::collections::BTreeSet;

use plugins::prelude::*;

use crate::boxes::{Kind, Side, USUAL_ORDER};
use crate::stack::{Plan, Stack, Step};
use crate::worker::{Goal, Now, PACE, Worker};

/// The hotel knows its own variables by a number.
const ALTITUDE: &str = "-123";
const ROTATION: &str = "-122";
const ALL: &str = "all";
const LOOK_AGAIN: Duration = Duration::from_millis(100);
const WAIT_FOR_A_CLICK: Duration = Duration::from_secs(30);
const LOAD_ITS_PICTURES: Duration = Duration::from_millis(300);
const WAIT_FOR_THE_HOTEL: Duration = Duration::from_secs(3);

/// What to do with a box, or with its stack.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Task {
    Sort,
    Move(i32),
    Turn(Side),
}

impl Task {
    fn question(self) -> String {
        match self {
            Self::Sort => "Click a box of the stack you want to sort".into(),
            Self::Move(places) if places > 0 => "Click the box you want to move up".into(),
            Self::Move(_) => "Click the box you want to move down".into(),
            Self::Turn(_) => "Click a box of the stack you want to turn".into(),
        }
    }
}

/// A task that waits for the player to click a box.
#[derive(Clone, Debug)]
struct Asked {
    task: Task,
    selected: Option<FurniId>,
    until: Duration,
}

/// Something the player has just done, until the hotel answers.
#[derive(Clone, Debug)]
struct Touched {
    id: Option<FurniId>,
    until: Duration,
}

#[plugin]
struct Robosort {
    sorts_while_building: bool,
    #[default(true)]
    turns_when_sorting: bool,
    turns_new_boxes: bool,
    has_menu: bool,
    side: Side,
    #[default(USUAL_ORDER.to_vec())]
    order: Vec<Kind>,
    #[skip]
    worker: Worker,
    #[skip]
    timer: Timer,
    #[skip]
    asked: Option<Asked>,
    #[skip]
    touched: Vec<Touched>,
    #[skip]
    before: Vec<(Tile, Plan)>,
    /// The stacks where the player has put the boxes as they want, which are not sorted while they build.
    #[skip]
    by_hand: BTreeSet<Tile>,
}

fn is_box(furni: &Furni) -> bool {
    Kind::of(&furni.class.code).is_some()
}

fn every_stack() -> BTreeSet<Tile> {
    Furniture.all().iter().filter(|furni| is_box(furni)).filter_map(|furni| furni.tile).collect()
}

impl Robosort {
    fn may_edit() -> bool {
        let may = Wired.can_edit();
        if !may {
            Chat.notice("You cannot change the wired of this room");
        }
        may
    }

    fn arrange(&mut self, tile: Tile, goal: Goal, plan: Plan) {
        self.worker.arrange(tile, goal, plan);
        if self.timer.is_stopped() {
            self.timer.every(PACE, Self::work);
        }
    }

    fn tidy(&self, stack: &Stack) -> Plan {
        let turns = if self.turns_when_sorting { stack.turned(self.side).turns } else { Vec::new() };
        Plan { turns, ..stack.sorted(&self.order) }
    }

    /// The stack as it will be when what it is waiting for is done.
    fn expected(&self, tile: Tile) -> Stack {
        let stack = Stack::at(tile);
        match self.worker.plan_of(tile) {
            Some(plan) => stack.after(plan),
            None => stack,
        }
    }

    fn sort(&mut self, tile: Tile) {
        let plan = self.tidy(&Stack::at(tile));
        self.arrange(tile, Goal::Sorted, plan);
    }

    fn turn(&mut self, tile: Tile, side: Side) -> usize {
        let plan = self.expected(tile).turned(side);
        let count = plan.turns.len();
        if count > 0 {
            self.arrange(tile, Goal::AsPlanned, plan);
        }
        count
    }

    fn remember(&mut self, tiles: impl IntoIterator<Item = Tile>) {
        self.before = tiles.into_iter().map(|tile| (tile, Stack::at(tile).as_it_is())).collect();
    }

    /// With the box that is selected, or with the next one the player clicks.
    fn ask_for_a_box(&mut self, task: Task) {
        if !Self::may_edit() {
            return;
        }
        match Furniture.selected() {
            Some(furni) if is_box(&furni) => self.act(task, &furni),
            selected => {
                let until = Clock.open_for() + WAIT_FOR_A_CLICK;
                let is_waiting = self.asked.replace(Asked { task, selected: selected.map(|furni| furni.id), until }).is_some();
                Chat.notice(task.question());
                if !is_waiting {
                    Clock.after(LOOK_AGAIN, Self::look_for_the_click);
                }
            }
        }
    }

    fn look_for_the_click(&mut self) {
        let Some(asked) = self.asked.clone() else { return };
        let clicked = Furniture.selected().filter(|furni| Some(furni.id) != asked.selected);
        match clicked {
            Some(furni) if is_box(&furni) => {
                self.asked = None;
                self.act(asked.task, &furni);
            }
            _ if Clock.open_for() >= asked.until => self.asked = None,
            _ => Clock.after(LOOK_AGAIN, Self::look_for_the_click),
        }
    }

    fn act(&mut self, task: Task, furni: &Furni) {
        let Some(tile) = furni.tile else { return };
        self.asked = None;
        self.remember([tile]);
        match task {
            Task::Sort => {
                self.by_hand.remove(&tile);
                self.sort(tile);
            }
            Task::Turn(side) => {
                self.turn(tile, side);
            }
            Task::Move(places) => match self.expected(tile).moved(furni.id, places) {
                Some(plan) => {
                    self.by_hand.insert(tile);
                    self.arrange(tile, Goal::AsPlanned, plan);
                }
                None if places > 0 => Chat.notice("It is at the top already"),
                None => Chat.notice("It is at the bottom already"),
            },
        }
    }

    fn sort_all(&mut self) {
        if !Self::may_edit() {
            return;
        }
        let is_untidy = |tile: &Tile| {
            let stack = Stack::at(*tile);
            !self.tidy(&stack).left(&stack).is_empty()
        };
        let tiles: Vec<Tile> = every_stack().into_iter().filter(is_untidy).collect();
        if tiles.is_empty() {
            return Chat.notice("Every stack is sorted already");
        }
        self.by_hand.clear();
        self.remember(tiles.iter().copied());
        Chat.notice(format!("Sorting {} stacks", tiles.len()));
        tiles.into_iter().rev().for_each(|tile| self.sort(tile));
    }

    fn turn_all(&mut self, side: Side) {
        if !Self::may_edit() {
            return;
        }
        let count: usize = every_stack().into_iter().rev().map(|tile| self.turn(tile, side)).sum();
        Chat.notice(format!("Turning {count} boxes"));
    }

    fn turn_with(&mut self, which: Option<String>, side: Side) {
        if which.is_some_and(|which| which.eq_ignore_ascii_case(ALL)) { self.turn_all(side) } else { self.ask_for_a_box(Task::Turn(side)) }
    }

    fn work(&mut self) {
        let Self { worker, order, .. } = self;
        match worker.next(Stack::at, |stack| stack.sorted(order)) {
            Now::Send(Step::Raise(id, altitude)) => Wired.set_value(WiredOwner::Furni(id), ALTITUDE, altitude),
            Now::Send(Step::Turn(id, place)) => Wired.set_value(WiredOwner::Furni(id), ROTATION, place as i32),
            Now::GiveUp(tile) => Chat.notice(format!("The hotel does not let me move the stack of {tile}")),
            Now::Wait => {}
            Now::Rest => self.timer.stop(),
        }
    }

    fn forget_the_room(&mut self) {
        self.worker.stop();
        self.timer.stop();
        self.asked = None;
        self.touched.clear();
        self.before.clear();
        self.by_hand.clear();
    }

    fn touch(&mut self, id: Option<FurniId>) {
        if self.sorts_while_building || self.turns_new_boxes {
            self.touched.push(Touched { id, until: Clock.open_for() + WAIT_FOR_THE_HOTEL });
        }
    }

    /// Whether it was the player who did it.
    fn was_touched(&mut self, id: Option<FurniId>) -> bool {
        let now = Clock.open_for();
        self.touched.retain(|touched| touched.until > now);
        let at = self.touched.iter().position(|touched| touched.id == id);
        at.map(|at| self.touched.remove(at)).is_some() && Wired.can_edit()
    }

    fn welcome(&mut self, tile: Tile, id: FurniId) {
        let stack = Stack::at(tile);
        if !stack.has(id) {
            return;
        }
        let turns = if self.turns_new_boxes { stack.turned_one(id, self.side) } else { Vec::new() };
        if self.sorts_while_building && !self.by_hand.contains(&tile) {
            let mut plan = self.tidy(&stack);
            if plan.turns.is_empty() {
                plan.turns = turns;
            }
            self.arrange(tile, Goal::Sorted, plan);
        } else if !turns.is_empty() {
            self.arrange(tile, Goal::AsPlanned, Plan { turns, ..stack.kept() });
        }
    }

    fn sort_after_building(&mut self, tiles: impl IntoIterator<Item = Tile>) {
        if self.sorts_while_building {
            let is_wanted = |tile: &Tile| !self.by_hand.contains(tile) && !Stack::at(*tile).boxes.is_empty();
            let tiles: Vec<Tile> = tiles.into_iter().filter(is_wanted).collect();
            tiles.into_iter().for_each(|tile| self.sort(tile));
        }
    }
}

#[events]
impl Events for Robosort {
    fn started(&mut self) {
        let missing: Vec<Kind> = USUAL_ORDER.into_iter().filter(|kind| !self.order.contains(kind)).collect();
        self.order.extend(missing);
    }

    fn room_left(&mut self) {
        self.forget_the_room();
    }

    fn room_entered(&mut self) {
        self.forget_the_room();
    }

    fn place_furni(&mut self, place: &mut PlaceFurni) {
        if place.class.as_ref().is_none_or(|class| Kind::of(&class.code).is_some()) {
            self.touch(None);
        }
    }

    fn move_furni(&mut self, moved: &mut MoveFurni) {
        if is_box(&moved.furni) {
            self.touch(Some(moved.furni.id));
        }
    }

    fn pick_up_furni(&mut self, picked: &mut PickUpFurni) {
        if is_box(&picked.furni) {
            self.touch(Some(picked.furni.id));
        }
    }

    fn furni_added(&mut self, added: &FurniAdded) {
        let Some(tile) = added.furni.tile.filter(|_| is_box(&added.furni) && self.was_touched(None)) else { return };
        let id = added.furni.id;
        Clock.after(LOAD_ITS_PICTURES, move |plugin: &mut Self| plugin.welcome(tile, id));
    }

    fn furni_moved(&mut self, moved: &FurniMoved) {
        if is_box(&moved.furni) && self.was_touched(Some(moved.furni.id)) {
            let from = moved.from.filter(|&from| Some(from) != moved.furni.tile);
            self.sort_after_building(from.into_iter().chain(moved.furni.tile));
        }
    }

    fn furni_removed(&mut self, removed: &FurniRemoved) {
        if is_box(&removed.furni) && self.was_touched(Some(removed.furni.id)) {
            self.sort_after_building(removed.furni.tile);
        }
    }
}

#[actions]
impl Robosort {
    /// Opens Robosort.
    #[window("Robosort", width = 400)]
    #[command("robosort")]
    fn panel(&mut self, ui: &mut Ui) {
        if !Wired.can_edit() {
            ui.text("You cannot change the wired of this room").color(Color::RED);
        }
        ui.row(|ui| {
            ui.enabled(Wired.can_edit(), |ui| {
                if ui.button("Sort every stack").clicked() {
                    self.sort_all();
                }
            });
            ui.enabled(!self.before.is_empty(), |ui| {
                if ui.button("Undo").tip("Puts the boxes back as they were").clicked() {
                    self.undo();
                }
            });
            ui.enabled(self.worker.is_busy(), |ui| {
                if ui.button("Stop").clicked() {
                    self.abort();
                }
            });
        });
        match self.worker.stacks_left() {
            0 => ui.text("Nothing left to do").small(),
            left => ui.text(format!("{left} stacks left")).small(),
        };
        ui.separator();
        ui.toggle("Sort while I build", &mut self.sorts_while_building).tip("Sorts each stack where you put, move or pick up a box");
        ui.toggle("Turn the boxes when sorting", &mut self.turns_when_sorting).tip("All the boxes of a sorted stack look to the same side");
        ui.toggle("Turn the new boxes", &mut self.turns_new_boxes).tip("All the boxes you place look to the same side");
        if self.turns_when_sorting || self.turns_new_boxes {
            ui.choice("Side", &mut self.side);
        }
        ui.toggle("Menu when I click a box", &mut self.has_menu).tip("The keys do the same with the box you have selected");
        ui.group("Order of a stack, from top to bottom", |ui| {
            let mut swap = None;
            let last = self.order.len() - 1;
            for (at, kind) in self.order.iter().enumerate().rev() {
                ui.id(kind.name(), |ui| {
                    ui.row(|ui| {
                        ui.furni_icon(kind.example());
                        ui.text(kind.name());
                        if at < last && ui.link("Up").clicked() {
                            swap = Some((at, at + 1));
                        }
                        if at > 0 && ui.link("Down").clicked() {
                            swap = Some((at, at - 1));
                        }
                    });
                });
            }
            if let Some((one, other)) = swap {
                self.order.swap(one, other);
            }
            if self.order != USUAL_ORDER && ui.link("As it was at first").clicked() {
                self.order = USUAL_ORDER.to_vec();
            }
        });
    }

    /// Sorts the stack of a box, or every stack with "all".
    #[command("sort")]
    #[key(Modifier::Alt, Key::Q)]
    fn sort_command(&mut self, which: Option<String>) {
        if which.is_some_and(|which| which.eq_ignore_ascii_case(ALL)) { self.sort_all() } else { self.ask_for_a_box(Task::Sort) }
    }

    /// Moves a box up in its stack.
    #[command("up")]
    #[key(Modifier::Alt, Key::W)]
    fn up_command(&mut self, places: Option<u32>) {
        self.ask_for_a_box(Task::Move(places.unwrap_or(1).clamp(1, 99) as i32));
    }

    /// Moves a box down in its stack.
    #[command("down")]
    #[key(Modifier::Alt, Key::S)]
    fn down_command(&mut self, places: Option<u32>) {
        self.ask_for_a_box(Task::Move(-(places.unwrap_or(1).clamp(1, 99) as i32)));
    }

    /// Turns the boxes of a stack to the left, or those of every stack with "all".
    #[command("left")]
    #[key(Modifier::Alt, Key::A)]
    fn left_command(&mut self, which: Option<String>) {
        self.turn_with(which, Side::Left);
    }

    /// Turns the boxes of a stack to the right, or those of every stack with "all".
    #[command("right")]
    #[key(Modifier::Alt, Key::D)]
    fn right_command(&mut self, which: Option<String>) {
        self.turn_with(which, Side::Right);
    }

    /// Puts the boxes back as they were.
    #[command("undo")]
    fn undo(&mut self) {
        if self.before.is_empty() || !Self::may_edit() {
            return;
        }
        self.worker.stop();
        std::mem::take(&mut self.before).into_iter().rev().for_each(|(tile, plan)| self.arrange(tile, Goal::AsPlanned, plan));
    }

    /// Stops what Robosort is doing.
    #[command("abort")]
    fn abort(&mut self) {
        self.worker.stop();
        self.timer.stop();
        self.asked = None;
        Chat.notice("Stopped");
    }

    #[menu(Menu::Furni, "Sort the stack", if self.has_menu && is_box(&furni) && Wired.can_edit())]
    fn sort_one(&mut self, furni: Furni) {
        self.act(Task::Sort, &furni);
    }

    #[menu(Menu::Furni, "Move up", if self.has_menu && is_box(&furni) && Wired.can_edit())]
    fn move_up(&mut self, furni: Furni) {
        self.act(Task::Move(1), &furni);
    }

    #[menu(Menu::Furni, "Move down", if self.has_menu && is_box(&furni) && Wired.can_edit())]
    fn move_down(&mut self, furni: Furni) {
        self.act(Task::Move(-1), &furni);
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    const HERE: Tile = Tile { x: 3, y: 4 };

    fn boxes(client: &mut Client<Robosort>, codes: &[&str]) -> Vec<Furni> {
        let mut altitude = 0.0;
        let place = |code: &&str| {
            let furni = Furni { tile: Some(HERE), height: altitude, ..client.room_has(code) };
            altitude += 0.65;
            client.furni_moves(furni.clone());
            furni
        };
        codes.iter().map(place).collect()
    }

    fn builder() -> Client<Robosort> {
        let mut client = Client::with(Robosort::default());
        client.room_is_mine();
        client
    }

    #[test]
    fn it_sorts_every_stack_of_the_room() {
        let mut client = builder();
        let [effect, trigger] = &boxes(&mut client, &["wf_act_toggle_state", "wf_trg_periodically"])[..] else { panic!() };
        client.command("sort all");
        client.wait(Duration::from_secs(1));
        assert!(client.did(|| effect.set_wired_value(ALTITUDE, 100)));
        assert!(client.did(|| trigger.set_wired_value(ALTITUDE, 0)));
    }

    #[test]
    fn nothing_is_touched_without_rights() {
        let mut client = Client::with(Robosort::default());
        boxes(&mut client, &["wf_act_toggle_state", "wf_trg_periodically"]);
        client.command("sort all");
        client.wait(Duration::from_secs(2));
        assert!(client.did(|| Chat.notice("You cannot change the wired of this room")));
        assert_eq!(client.done().len(), 1);
    }

    #[test]
    fn it_only_sorts_by_itself_what_the_player_moves() {
        let mut client = builder();
        client.open(Robosort::PANEL).toggle("Sort while I build");
        let [_, trigger] = &boxes(&mut client, &["wf_act_toggle_state", "wf_trg_periodically"])[..] else { panic!() };
        client.wait(Duration::from_secs(1));
        assert!(client.done().is_empty(), "a wired moved them");
        client.happens(MoveFurni::new(trigger.clone(), HERE, Direction::North));
        client.furni_moves(trigger.clone());
        client.wait(Duration::from_secs(1));
        assert!(client.did(|| trigger.set_wired_value(ALTITUDE, 0)));
    }

    #[test]
    fn the_order_is_changed_in_the_window() {
        let mut client = builder();
        client.open(Robosort::PANEL).row("Triggers").click("Up");
        assert_eq!(client.plugin().order[..2], [Kind::Selector, Kind::Trigger]);
        client.open(Robosort::PANEL).click("As it was at first");
        assert_eq!(client.plugin().order, USUAL_ORDER);
    }

    #[test]
    fn a_box_is_asked_for_when_none_is_selected() {
        let mut client = builder();
        let [effect, _] = &boxes(&mut client, &["wf_act_toggle_state", "wf_trg_periodically"])[..] else { panic!() };
        client.command("sort");
        assert!(client.did(|| Chat.notice("Click a box of the stack you want to sort")));
        client.when(|| Furniture.selected(), Some(effect.clone()));
        client.wait(Duration::from_secs(1));
        assert!(client.did(|| effect.set_wired_value(ALTITUDE, 100)));
    }

    #[test]
    fn the_last_thing_is_undone() {
        let mut client = builder();
        let [effect, trigger] = &boxes(&mut client, &["wf_act_toggle_state", "wf_trg_periodically"])[..] else { panic!() };
        client.command("sort all");
        client.furni_moves(Furni { height: 0.65, ..effect.clone() });
        client.furni_moves(Furni { height: 0.0, ..trigger.clone() });
        client.forget();
        client.command("undo");
        client.wait(Duration::from_secs(1));
        assert!(client.did(|| effect.set_wired_value(ALTITUDE, 0)));
        assert!(client.did(|| trigger.set_wired_value(ALTITUDE, 65)));
    }

    #[test]
    fn the_keys_work_on_the_selected_box_and_the_menu_is_not_in_the_way() {
        let mut client = builder();
        let [_, trigger] = &boxes(&mut client, &["wf_act_toggle_state", "wf_trg_periodically"])[..] else { panic!() };
        assert!(client.menu_of("wf_act_toggle_state").is_empty());
        client.when(|| Furniture.selected(), Some(trigger.clone()));
        client.press_with(Modifier::Alt, Key::Q);
        client.wait(Duration::from_secs(1));
        assert!(client.did(|| trigger.set_wired_value(ALTITUDE, 0)));
        client.open(Robosort::PANEL).toggle("Menu when I click a box");
        assert_eq!(client.menu_of("wf_act_toggle_state").len(), 3);
    }

    #[test]
    fn a_sorted_stack_looks_to_one_side() {
        let mut client = builder();
        let [trigger] = &boxes(&mut client, &["wf_trg_periodically"])[..] else { panic!() };
        client.furni_moves(Furni { direction: Direction::East, ..trigger.clone() });
        client.command("sort all");
        client.wait(Duration::from_secs(1));
        assert!(client.did(|| trigger.set_wired_value(ROTATION, 0)));
        client.command("abort");
        client.forget();
        client.open(Robosort::PANEL).toggle("Turn the boxes when sorting");
        client.command("sort all");
        assert!(client.did(|| Chat.notice("Every stack is sorted already")));
    }
}
