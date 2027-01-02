use std::collections::HashMap;
use std::rc::Rc;

use super::Plan;
use crate::look::RoomLook;
use crate::progress::Stage;
use crate::script::{Arrival, Carry, Clicked, Hand, Heard, Order, Supplied, Weight, Wish};
use crate::stock::{Source, Supply};
use crate::walls::{Aim, Corner, Ground, Hook, Hung, Shift, around, has_states, number_on_wall, usual_hooks};

const ARRIVES_MS: f64 = 3_000.0;
const LEAVES_MS: f64 = 2_000.0;
const LOOK_AGAIN_MS: f64 = 60.0;
const AFTER_ONE_MS: f64 = 150.0;
const STATE_MS: f64 = 1_000.0;
/// How long it waits for the player to choose a place.
const PATIENCE_MS: f64 = 600_000.0;
const MOST_STATES: usize = 20;
const TRIES: usize = 2;
/// How long the hotel has to say that one is in its new place, and how many times it is asked.
const MOVES_MS: f64 = 1_200.0;
const MOVES: usize = 4;
/// The hotel forgets some of them when they come faster.
const BETWEEN_MOVES_MS: f64 = 150.0;
/// How many that look the same are hung to find the one of the preset.
const MOST_ALIKE: usize = 100;
const MOST_REFUSED: usize = 5;

/// Hangs what a preset has on the walls. What the hotel says of a furni when it hangs is more than the inventory says, so each one
/// is looked at then, and those that are not of the preset are picked up at the end.
pub struct Hanger<'a> {
    pub hand: &'a Hand,
    pub plan: &'a Plan,
    pub floor: &'a RoomLook,
    pub corner: Corner,
    /// The size of the preset before it was turned.
    pub size: (i32, i32),
    offers: HashMap<String, i32>,
    /// Those that were hung and are not of the preset.
    others: Vec<Arrival>,
    /// What else puts the room back when it is stopped.
    farewell: Vec<Order>,
    /// The one of the inventory that was just hung.
    last: Option<i32>,
    /// Whether the player clicked the floor, which is for both walls.
    are_around: bool,
    refused: usize,
    hung: usize,
    /// The number in the room of each one of the preset, as the wired say both.
    numbers: HashMap<i32, i32>,
}

/// What hangs at the end.
#[derive(Debug, Default)]
pub struct Done {
    pub hung: usize,
    pub numbers: HashMap<i32, i32>,
}

impl<'a> Hanger<'a> {
    pub fn new(hand: &'a Hand, plan: &'a Plan, floor: &'a RoomLook, corner: Corner, size: (i32, i32)) -> Self {
        let offers = plan.offers.clone();
        let numbers = HashMap::new();
        Self {
            hand,
            plan,
            floor,
            corner,
            size,
            offers,
            others: Vec::new(),
            farewell: Vec::new(),
            last: None,
            are_around: false,
            refused: 0,
            hung: 0,
            numbers,
        }
    }

    pub fn leaving_too(self, farewell: Vec<Order>) -> Self {
        Self { farewell, ..self }
    }

    fn note(&self, weight: Weight, text: impl Into<String>) {
        self.hand.note(weight, text);
    }

    fn name(&self, class: &str) -> String {
        self.plan.kinds.on_wall(class).map_or(class, |kind| &kind.name).to_owned()
    }

    pub async fn hang_all(mut self) -> Done {
        let preset = self.plan.preset.clone();
        self.note(Weight::Title, format!("Hanging {} furni on the walls", preset.walls.len()));
        let mut sides = [false, true].map(|is_right| preset.walls.iter().filter(|hung| hung.is_right == is_right).collect::<Vec<&Hung>>());
        // The place is chosen with one that does not have to be looked for.
        sides.iter_mut().for_each(|group| group.sort_by_key(|hung| !hung.text.is_empty()));
        for (index, group) in sides.iter().enumerate() {
            if group.is_empty() || self.is_over() || (self.are_around && self.usual_hooks(group).is_none()) {
                continue;
            }
            match self.usual_hooks(group) {
                Some(hooks) => {
                    for (hung, hook) in group.iter().zip(hooks) {
                        self.hang(hung, hook.for_hotel(self.ground()), false).await;
                    }
                }
                None => {
                    let later = sides[index + 1..].iter().filter(|group| self.usual_hooks(group).is_none()).flatten();
                    let all: Vec<Hung> = group.iter().chain(later).map(|hung| (*hung).clone()).collect();
                    self.hang_by_hand(group, all).await;
                }
            }
        }
        self.pick_up_others().await;
        self.note(Weight::Line, format!("{} of {} furni hang on the walls", self.hung, preset.walls.len()));
        Done { hung: self.hung, numbers: self.numbers }
    }

    /// Of several that are the same in the preset, any of them can be each one.
    fn learn(&mut self, hung: &Hung, id: i32) {
        let mut same = self.plan.preset.walls.iter().enumerate().filter(|(_, other)| *other == hung).map(|(index, _)| number_on_wall(index));
        if let Some(number) = same.find(|number| !self.numbers.contains_key(number)) {
            self.numbers.insert(number, -id);
        }
    }

    fn is_over(&self) -> bool {
        self.refused >= MOST_REFUSED || self.hand.heard(|heard| heard.is_full)
    }

    /// Where they go when nobody chooses it, if there is a wall for most of them. Without a floor there is no tile that says it.
    fn usual_hooks(&self, group: &[&Hung]) -> Option<Vec<Hook>> {
        if self.plan.part.asks_for_walls() || self.plan.preset.furni.is_empty() {
            return None;
        }
        usual_hooks(group, self.corner, self.plan.turn.quarters(), self.size, |x, y| self.floor.height(x, y))
    }

    fn ground(&self) -> Ground<'a> {
        Ground { look: self.floor, wall_top: self.corner.wall_top }
    }

    /// Those from this one on are hung there, where the player saw all of them. It says whether there is floor.
    async fn hang_around(&mut self, all: &[Hung], from: usize, aim: Aim) -> bool {
        let Some(hooks) = around(all, aim, self.ground()) else { return false };
        self.are_around = true;
        for (hung, hook) in all.iter().zip(hooks).skip(from) {
            self.hang(hung, hook.for_hotel(self.ground()), false).await;
        }
        true
    }

    /// With all those that a click on the floor hangs, which can be of the other wall too.
    async fn hang_by_hand(&mut self, group: &[&Hung], all: Vec<Hung>) {
        for (index, hung) in group.iter().enumerate() {
            let (name, others) = (self.name(&hung.class_name), group.len() - index - 1);
            let Some(what) = self.supply(hung).await else {
                self.note(Weight::Trouble, format!("Missing, there is none left: {name}"));
                continue;
            };
            let help = match others {
                0 => format!("Click where it goes, on a wall or on the floor: {name}"),
                _ => format!("Click where it goes, on a wall or on the floor. The other {others} go with it: {name}"),
            };
            let hook = match self.carry(what, None, help, all.clone()).await {
                Some(Clicked::Hung(hook)) => hook,
                Some(Clicked::Around(aim)) if self.hang_around(&all, index, aim).await => return,
                _ => return self.note(Weight::Trouble, format!("{} furni are not hung: you did not choose where", others + 1)),
            };
            let shift = Shift::between(hung, hook.under_the_top(self.ground()));
            self.hang(hung, hook, true).await;
            for hung in &group[index + 1..] {
                self.hang(hung, shift.hook(hung).for_hotel(self.ground()), false).await;
            }
            return;
        }
    }

    /// The player hangs it, there or in the place that is known.
    async fn carry(&mut self, what: Supplied, goes: Option<Hook>, help: String, group: Vec<Hung>) -> Option<Clicked> {
        self.hand.heard(|heard| heard.clicked = None);
        self.hand.say(help.clone());
        self.hand.send(Order::Carry(Carry { what, goes, help, group }));
        let clicked = self.hand.hear(PATIENCE_MS, |heard| heard.clicked.take()).await;
        match clicked {
            Some(Clicked::Hung(_) | Clicked::Around(_)) => {
                self.offers.extend(self.hand.heard(|heard| std::mem::take(&mut heard.offers)));
                self.hand.say("Hanging the furni on the walls");
            }
            Some(Clicked::GivenUp) => {}
            None => self.hand.send(Order::LeaveCarried),
        }
        clicked
    }

    /// The first one of the inventory, once the one before has left it.
    async fn yours(&mut self, class: &str) -> Option<i32> {
        let end = self.hand.now() + LEAVES_MS;
        loop {
            let found = self.hand.first_to_hang(class).await?;
            if self.last != Some(found) || self.hand.now() >= end {
                return Some(found);
            }
            self.hand.sleep(LOOK_AGAIN_MS).await;
        }
    }

    async fn supply(&mut self, hung: &Hung) -> Option<Supplied> {
        let class = &hung.class_name;
        // The Builders Club lends any of them, and not the one that was there.
        let is_lent = hung.text.is_empty() && self.plan.kinds.on_wall(class).is_some_and(|kind| kind.is_lent);
        let source = self.plan.source;
        let lent = || Some(Supplied { from: Supply::Lent, class: Rc::from(&**class) });
        if is_lent && matches!(source, Source::ClubFirst | Source::OnlyClub) {
            return lent();
        }
        if source.needs_inventory()
            && let Some(item) = self.yours(class).await
        {
            return Some(Supplied { from: Supply::Owned(item), class: Rc::from(&**class) });
        }
        if is_lent && source.uses_club() { lent() } else { None }
    }

    /// Asks the hotel for one, or the player when only the client knows how to ask for it.
    async fn send(&mut self, what: Supplied, hook: Hook) -> bool {
        let offer = self.offers.get(&*what.class).copied();
        match (what.from, offer) {
            (Supply::Owned(item), _) => {
                self.last = Some(item);
                self.hand.send(Order::HangOwned { item, hook });
            }
            (Supply::Lent, Some(offer)) => self.hand.send(Order::HangLent { offer, hook }),
            (Supply::Lent, None) => {
                let help = format!("Click any wall, and it goes to its place: {}", self.name(&what.class));
                return matches!(self.carry(what, Some(hook), help, Vec::new()).await, Some(Clicked::Hung(_)));
            }
        }
        true
    }

    /// What came to hang where it was asked for, or the one that is wanted somewhere else. Any other is of somebody else.
    async fn arrival(&self, hung: &Hung, hook: Hook) -> Option<Arrival> {
        let is_this = |one: &Arrival| one.hook.is_at(hook) || (one.is_yours && hung.is_shown_by(one));
        self.hand
            .hear(ARRIVES_MS, |heard| {
                let index = heard.hung.iter().position(is_this)?;
                heard.hung.remove(index)
            })
            .await
    }

    async fn hang(&mut self, hung: &Hung, hook: Hook, is_sent: bool) {
        let name = self.name(&hung.class_name);
        let is_right = |one: &Arrival| hung.is_shown_by(one);
        if !is_sent && let Some(index) = self.others.iter().position(is_right) {
            let one = self.others.remove(index);
            self.keep_farewell();
            return self.settle(hung, hook, &one).await;
        }
        let (mut tries, mut alike, mut is_sent) = (0, 0, is_sent);
        while !self.is_over() {
            if !is_sent {
                let Some(what) = self.supply(hung).await else {
                    return self.note(Weight::Trouble, format!("Missing, there is none left: {name}"));
                };
                self.note(Weight::Line, format!("Hanging it at {}: {name}", hook.written()));
                if !self.send(what, hook).await {
                    return self.note(Weight::Trouble, format!("It is not hung: {name}"));
                }
            }
            is_sent = false;
            let Some(one) = self.arrival(hung, hook).await else {
                for why in self.hand.heard(|heard| std::mem::take(&mut heard.refusals)) {
                    self.note(Weight::Trouble, format!("The hotel refuses it: {why}"));
                }
                // Perhaps what the club asks for it has changed since the last time.
                self.offers.remove(&hung.class_name);
                (tries, self.last) = (tries + 1, None);
                if tries >= TRIES {
                    self.refused += 1;
                    return self.note(Weight::Trouble, format!("It is not hung: {name}"));
                }
                continue;
            };
            self.refused = 0;
            self.hand.sleep(AFTER_ONE_MS).await;
            if is_right(&one) {
                return self.settle(hung, hook, &one).await;
            }
            self.note(Weight::Detail, format!("It is another one, it is picked up at the end: {name} ({})", one.id));
            self.others.push(one);
            self.keep_farewell();
            alike += 1;
            if alike >= MOST_ALIKE {
                return self.note(Weight::Trouble, format!("None of yours is the one of the preset: {name}"));
            }
        }
    }

    async fn settle(&mut self, hung: &Hung, hook: Hook, one: &Arrival) {
        self.learn(hung, one.id);
        if self.take_to(hung, hook, one).await {
            self.hung += 1;
            self.hand.go(Stage::Walls, self.hung, self.plan.preset.walls.len());
        } else {
            self.note(Weight::Trouble, format!("It hangs, but not in its place: {}", self.name(&hung.class_name)));
        }
        if has_states(&hung.class_name) && hung.text.is_empty() {
            self.set_state(one.id, one.state, hung.state).await;
        }
    }

    /// Moves it until the hotel says that it is there.
    async fn take_to(&self, hung: &Hung, hook: Hook, one: &Arrival) -> bool {
        if one.hook.is_at(hook) {
            return true;
        }
        let name = self.name(&hung.class_name);
        self.note(Weight::Line, format!("Moving it to {}: {name}", hook.written()));
        for index in 0..MOVES {
            if index > 0 {
                self.note(Weight::Detail, format!("The hotel did not move it, once more: {name}"));
            }
            self.hand.heard(|heard| heard.moved.remove(&one.id));
            self.hand.send(Order::MoveOnWall { id: one.id, hook });
            // The hotel may write the same place in another way.
            let left = |heard: &mut Heard| heard.moved.remove(&one.id).filter(|now| !now.is_at(one.hook)).map(|_| ());
            let is_there = self.hand.hear(MOVES_MS, left).await.is_some();
            self.hand.sleep(f64::from(self.plan.pace.moving).max(BETWEEN_MOVES_MS)).await;
            if is_there {
                return true;
            }
        }
        false
    }

    async fn set_state(&self, id: i32, mut now: i32, wanted: i32) {
        for _ in 0..MOST_STATES {
            if now == wanted {
                return;
            }
            self.hand.send(Order::UseOnWall(id));
            let (before, end) = (now, self.hand.now() + STATE_MS);
            while now == before && self.hand.now() < end {
                self.hand.sleep(LOOK_AGAIN_MS).await;
                now = self.hand.look_with(Wish::OnWall(vec![id])).await.on_wall.get(&id).map_or(now, |(_, state)| *state);
            }
            if now == before {
                return;
            }
        }
    }

    /// Those that are not of the preset are picked up although it is stopped.
    fn keep_farewell(&self) {
        let others = self.others.iter().map(|one| Order::TakeDown(one.id));
        self.hand.leave_with(self.farewell.iter().cloned().chain(others).collect());
    }

    async fn pick_up_others(&mut self) {
        if self.others.is_empty() {
            return;
        }
        self.note(Weight::Line, format!("Picking up {} furni that are not of the preset", self.others.len()));
        for one in std::mem::take(&mut self.others) {
            self.hand.send(Order::TakeDown(one.id));
            self.hand.sleep(AFTER_ONE_MS).await;
        }
        self.keep_farewell();
    }
}
