//! Work that takes a while, written as if it could wait: the plugin goes on with it a bit at a time.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::future::poll_fn;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use plugins::prelude::FurniValue;

use crate::labels::Label;
use crate::look::{Dress, Place, REACH, RoomFurni, RoomLook, squares};
use crate::progress::{Progress, Stage};
use crate::room_copy::{DoorInfo, GroupInfo, GuestRoomSnapshot, RoomLayoutInfo, RoomSettingsInfo};
use crate::special::{AreaHideSpec, ChestSpec, LinkConfigReply, LinkOpReply};
use crate::stock::Supply;
use crate::variables::VariableHolders;
use crate::walls::{Aim, Hook, Hung};
use crate::wired::{Named, ValidationError, WiredKind, WiredSettings};

/// A wait that ended late is made up for in the next one, up to this much.
const CATCH_UP_MS: f64 = 100.0;
/// The rest after a piece of work, which is less than a million steps.
const REST_MS: f64 = 100.0;
const LOOKS_AT_ONCE: usize = 10;
const FURNI_AT_ONCE: usize = 100;
const ROOM_IS_FULL: &str = "max_furni";
pub const TOO_FAST: &str = "too_fast";

/// Something for the hotel.
#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    OpenWired(i32),
    AskVariables,
    AskVariableHolders(String),
    SetFurniVariable { furni_id: i32, variable_id: String, value: i32, create: bool },
    SaveWired(WiredKind, WiredSettings),
    OpenDialog(i32),
    SaveDialog { id: i32, settings: Vec<u8> },
    SaveLabelText { id: i32, text: String },
    SaveLabelLook { id: i32, label: Label },
    SetAreaHide { id: i32, spec: AreaHideSpec, root: (i32, i32) },
    SetChestPreferences { id: i32, spec: ChestSpec },
    SetChestOptions { id: i32, spec: ChestSpec },
    AskLinkConfig(i32),
    CreateLinkNetwork { id: i32, name: String },
    SaveLinkConfig { id: i32, network_id: String, receive_local: bool },
    AskRoomSettings(i32),
    AskGuestRoom(i32),
    AskGuildEditInfo(i32),
    AskGroupDetails(i32),
    ExpectRoomReload(Option<i32>),
    UpdateFloor { layout: RoomLayoutInfo, fallback_door: DoorInfo },
    SaveRoomSettings { room_id: i32, settings: RoomSettingsInfo },
    UpdateGuildIdentity { group_id: i32, name: String, description: String },
    UpdateGuildColors { group_id: i32, color1: i32, color2: i32 },
    UpdateGuildBadge { group_id: i32, badge: Vec<i32> },
    UpdateGuildSettings { group_id: i32, group_type: i32, rights: i32 },
    PlaceOwned { item: i32, place: Place },
    PlaceLent { class: Rc<str>, place: Place, colour: Option<[u8; 3]> },
    Move { id: i32, place: Place },
    Raise { id: i32, centimeters: i32 },
    Use(i32),
    SetState { id: i32, state: i32 },
    Paint { id: i32, colour: [u8; 3] },
    SetBackground { id: i32, values: Vec<(String, String)> },
    HangOwned { item: i32, hook: Hook },
    HangLent { offer: i32, hook: Hook },
    MoveOnWall { id: i32, hook: Hook },
    UseOnWall(i32),
    TakeDown(i32),
    PickUp(i32),
    /// One of the floor that was asked for and has not come yet: it is picked up when it comes.
    PickUpLater { class: &'static str, at: (i32, i32) },
    Carry(Carry),
    LeaveCarried,
}

/// A furni to hang and where it comes from.
#[derive(Debug, Clone, PartialEq)]
pub struct Supplied {
    pub from: Supply,
    pub class: Rc<str>,
}

/// A furni that the player hangs with the pointer.
#[derive(Debug, Clone, PartialEq)]
pub struct Carry {
    pub what: Supplied,
    /// Where it goes, wherever the player clicks.
    pub goes: Option<Hook>,
    pub help: String,
    /// Those that go around a tile when the player clicks the floor.
    pub group: Vec<Hung>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clicked {
    Hung(Hook),
    /// Somewhere that is not a wall. Nothing was hung.
    Around(Aim),
    GivenUp,
}

/// A furni that somebody has just hung.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arrival {
    pub id: i32,
    pub class: String,
    pub hook: Hook,
    pub text: String,
    pub state: i32,
    pub is_yours: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    pub id: i32,
    pub class: String,
    pub at: (i32, i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    Well,
    /// Another window of the room has the same identifier.
    Taken,
    Refused(String),
    Validation(ValidationError),
}

/// What the hotel has said since the work began.
#[derive(Default)]
pub struct Heard {
    pub added: VecDeque<Added>,
    /// What was hung on the walls.
    pub hung: VecDeque<Arrival>,
    /// Where the hotel says that those that were moved on the walls are now.
    pub moved: HashMap<i32, Hook>,
    pub clicked: Option<Clicked>,
    /// The offers of the Builders Club that were seen, by the class of their furni.
    pub offers: HashMap<String, i32>,
    pub saved: Option<Saved>,
    pub variables: Vec<Named>,
    pub has_all_variables: bool,
    pub variable_holders: HashMap<String, VariableHolders>,
    pub wired: HashMap<i32, (WiredKind, WiredSettings)>,
    /// The settings of the windows, by their furni.
    pub dialogs: HashMap<i32, Vec<u8>>,
    /// The labels that changed.
    pub labels: HashMap<i32, Label>,
    pub link_configs: HashMap<i32, LinkConfigReply>,
    pub link_op: Option<LinkOpReply>,
    pub chest_saved: Option<i32>,
    pub room_settings: Option<(i32, RoomSettingsInfo)>,
    pub room_settings_saved: Option<Result<(), String>>,
    pub guest_room: Option<GuestRoomSnapshot>,
    pub guild_edit: Option<(i32, bool, GroupInfo)>,
    pub group_details: Option<(i32, bool, GroupInfo)>,
    pub guild_edit_failed: Option<i32>,
    pub floor_map: Option<String>,
    pub room_reloaded: bool,
    pub refusals: Vec<String>,
    /// How many times the hotel failed at what it was asked for, without saying at what.
    pub failures: usize,
    pub is_full: bool,
    /// The hotel wants the furni slower. What it did not place is still in the inventory.
    pub is_too_fast: bool,
    /// The furni that left the inventory.
    pub gone: Vec<i32>,
}

impl Heard {
    pub fn refuse(&mut self, why: String) {
        self.is_full |= why.contains(ROOM_IS_FULL);
        self.is_too_fast |= why.contains(TOO_FAST);
        self.refusals.push(why);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    Title,
    Line,
    Detail,
    Trouble,
}

/// A line of the log, in English until it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub weight: Weight,
    pub text: String,
}

/// What the work wants to see of the room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    /// The floor, and where there is somebody.
    Floor,
    /// Only where there is somebody.
    People,
    /// The furni that begin around a tile, this far or less.
    Around((i32, i32), i32),
    Furni(Vec<i32>),
    /// The backgrounds and the colours of these furni.
    Dress(Vec<i32>),
    /// Raw `Wired.furni_values` for chests and other map-data furni.
    FurniValues(Vec<i32>),
    /// The first furni of this class in the inventory.
    Owned(String),
    /// The same for one of the walls.
    ToHang(String),
    /// The class and the state of these furni of the walls.
    OnWall(Vec<i32>),
    /// Where these classes can look.
    Facings(Vec<String>),
}

#[derive(Default)]
struct Desk {
    now: f64,
    due: f64,
    wish: Option<Wish>,
    look: Option<RoomLook>,
    orders: Vec<Order>,
    farewell: Vec<Order>,
    heard: Heard,
    line: String,
    notes: Vec<Note>,
    progress: Progress,
    /// The lowest floor under what is built, once it is known.
    base: Option<i32>,
    /// The furni of the preset that are where they should, by their number in it.
    arrived: Vec<i32>,
}

/// What the work uses to wait, to look and to ask for things.
#[derive(Clone, Default)]
pub struct Hand(Rc<RefCell<Desk>>);

impl Hand {
    pub fn send(&self, order: Order) {
        self.0.borrow_mut().orders.push(order);
    }

    pub fn say(&self, line: impl Into<String>) {
        self.0.borrow_mut().line = line.into();
    }

    pub fn note(&self, weight: Weight, text: impl Into<String>) {
        self.0.borrow_mut().notes.push(Note { weight, text: text.into() });
    }

    /// About how long a part of the building takes in all.
    pub fn expect(&self, stage: Stage, ms: f64) {
        self.0.borrow_mut().progress.expect(stage, ms);
    }

    /// So many of all of them are done.
    pub fn go(&self, stage: Stage, done: usize, all: usize) {
        self.0.borrow_mut().progress.go(stage, done, all);
    }

    pub fn stand_on(&self, base: i32) {
        self.0.borrow_mut().base = Some(base);
    }

    /// One of the preset is where it should be, so it is no longer shown as something to build.
    pub fn arrived(&self, id: i32) {
        self.0.borrow_mut().arrived.push(id);
    }

    /// What is asked for when the work is stopped before its end.
    pub fn leave_with(&self, farewell: Vec<Order>) {
        self.0.borrow_mut().farewell = farewell;
    }

    pub fn heard<R>(&self, read: impl FnOnce(&mut Heard) -> R) -> R {
        read(&mut self.0.borrow_mut().heard)
    }

    pub fn now(&self) -> f64 {
        self.0.borrow().now
    }

    pub async fn sleep(&self, ms: f64) {
        let due = {
            let mut desk = self.0.borrow_mut();
            desk.due = desk.due.max(desk.now - CATCH_UP_MS) + ms;
            desk.due
        };
        poll_fn(|_| if self.now() >= due { Poll::Ready(()) } else { Poll::Pending }).await;
    }

    /// Lets the client go on for a while. The client stops a plugin that works for almost half of the time, and in a browser each
    /// piece of work takes many times longer.
    pub async fn rest(&self) {
        self.rest_after(1).await;
    }

    /// Rests as much as after so many pieces of work.
    pub async fn rest_after(&self, pieces: usize) {
        if pieces == 0 {
            return;
        }
        let (mut has_rested, end) = (false, self.now() + REST_MS * pieces as f64);
        poll_fn(|_| if std::mem::replace(&mut has_rested, true) && self.now() >= end { Poll::Ready(()) } else { Poll::Pending }).await;
    }

    pub async fn hear<R>(&self, patience_ms: f64, mut check: impl FnMut(&mut Heard) -> Option<R>) -> Option<R> {
        let end = self.now() + patience_ms;
        poll_fn(|_| match self.heard(&mut check) {
            Some(found) => Poll::Ready(Some(found)),
            None if self.now() >= end => Poll::Ready(None),
            None => Poll::Pending,
        })
        .await
    }

    async fn see(&self, wish: Wish) -> RoomLook {
        self.0.borrow_mut().wish = Some(wish);
        poll_fn(|_| self.0.borrow_mut().look.take().map_or(Poll::Pending, Poll::Ready)).await
    }

    pub async fn look(&self) -> RoomLook {
        let mut look = self.see(Wish::Floor).await;
        let mut seen = 0;
        for (x, y) in squares(look.width, look.length) {
            let RoomLook { furni, kinds, .. } = self.see(Wish::Around((x, y), REACH)).await;
            seen += furni.len();
            look.furni.extend(furni);
            look.kinds.extend(kinds);
            if seen > FURNI_AT_ONCE {
                seen = 0;
                self.rest().await;
            }
        }
        look
    }

    pub async fn look_at(&self, furni: Vec<i32>) -> HashMap<i32, RoomFurni> {
        self.see(Wish::Furni(furni)).await.furni
    }

    pub async fn look_at_dress(&self, furni: Vec<i32>) -> HashMap<i32, Dress> {
        self.see(Wish::Dress(furni)).await.dress
    }

    pub async fn look_at_values(&self, furni: Vec<i32>) -> HashMap<i32, Vec<FurniValue>> {
        self.see(Wish::FurniValues(furni)).await.furni_values
    }

    pub async fn first_owned(&self, class: &str) -> Option<i32> {
        self.see(Wish::Owned(class.to_owned())).await.owned
    }

    pub async fn first_to_hang(&self, class: &str) -> Option<i32> {
        self.see(Wish::ToHang(class.to_owned())).await.owned
    }

    pub async fn look_with(&self, wish: Wish) -> RoomLook {
        self.see(wish).await
    }

    pub async fn ask_variables(&self, patience_ms: f64) -> Option<Vec<Named>> {
        self.heard(|heard| (heard.variables, heard.has_all_variables) = (Vec::new(), false));
        self.send(Order::AskVariables);
        self.hear(patience_ms, |heard| heard.has_all_variables.then(|| std::mem::take(&mut heard.variables))).await
    }
}

/// Some work that is being done.
pub struct Job<T> {
    hand: Hand,
    work: Pin<Box<dyn Future<Output = T>>>,
}

impl<T> Job<T> {
    pub fn new<W: Future<Output = T> + 'static>(work: impl FnOnce(Hand) -> W) -> Self {
        let hand = Hand::default();
        Self { work: Box::pin(work(hand.clone())), hand }
    }

    /// Goes on until the work has to wait.
    pub fn step(&mut self, now: f64, mut look: impl FnMut(&Wish) -> RoomLook) -> Poll<T> {
        self.hand.0.borrow_mut().now = now;
        for _ in 0..LOOKS_AT_ONCE {
            if let Poll::Ready(done) = self.work.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                return Poll::Ready(done);
            }
            let Some(wish) = self.hand.0.borrow_mut().wish.take() else { break };
            let seen = look(&wish);
            self.hand.0.borrow_mut().look = Some(seen);
        }
        Poll::Pending
    }

    pub fn take_orders(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.hand.0.borrow_mut().orders)
    }

    #[cfg(test)]
    pub fn leave_with(&self, farewell: Vec<Order>) {
        self.hand.leave_with(farewell);
    }

    pub fn take_farewell(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.hand.0.borrow_mut().farewell)
    }

    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.hand.0.borrow_mut().notes)
    }

    pub fn take_arrived(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.hand.0.borrow_mut().arrived)
    }

    pub fn progress(&self) -> Progress {
        self.hand.0.borrow().progress
    }

    pub fn base(&self) -> Option<i32> {
        self.hand.0.borrow().base
    }

    pub fn line(&self) -> String {
        self.hand.0.borrow().line.clone()
    }

    pub fn heard<R>(&self, read: impl FnOnce(&mut Heard) -> R) -> R {
        self.hand.heard(read)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Runs some work that only rests until its end.
    pub fn finish<T, W: Future<Output = T> + 'static>(work: impl FnOnce(Hand) -> W) -> T {
        let mut job = Job::new(work);
        for step in 0..100_000 {
            if let Poll::Ready(done) = job.step(f64::from(step) * REST_MS, |_| RoomLook::default()) {
                return done;
            }
        }
        panic!("the work never ends");
    }

    #[test]
    fn it_waits_by_the_clock_and_makes_up_for_a_late_one() {
        let mut job = Job::new(|hand| async move {
            for id in 0..3 {
                hand.send(Order::OpenWired(id));
                hand.sleep(20.0).await;
            }
        });
        let sent = |job: &mut Job<()>, now| {
            let _ = job.step(now, |_| RoomLook::default());
            job.take_orders().len()
        };
        assert_eq!([0.0, 10.0, 20.0, 39.0].map(|now| sent(&mut job, now)), [1, 0, 1, 0]);
        assert!(job.step(60.0, |_| RoomLook::default()).is_ready());
        assert_eq!(job.take_orders().len(), 1);
    }
}
