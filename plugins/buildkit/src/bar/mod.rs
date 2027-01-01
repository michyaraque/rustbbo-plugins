mod height;
mod pages;
mod ruler;
mod stacker;
mod states;

use plugins::prelude::*;

use height::FixedHeight;
use pages::{Entry, Pages};
use stacker::{Stacker, Wait};
use states::States;

const LONGEST_NAME: u32 = 14;
const FIRST_STATE: u32 = 100;
const STATE_COLUMNS: u32 = 4;
const MOST_AT_ONCE: usize = 8;
const STATES_HEIGHT: u32 = 108;
const MOST_LOOKS: u8 = 3;
const CHOOSER_COLUMNS: u32 = 6;
const CHOOSER_HEIGHT: u32 = 260;
const MOST_SHOWN: usize = 180;
const FULL: &str = "This group is full";
const MOST_LENT: usize = 100;
const MORE: &str = "There are more. Search by name";
/// How long the hotel may take to answer.
const PATIENCE: Duration = Duration::from_secs(5);
/// How long it may take to bring a stacking tile.
const LONG_PATIENCE: Duration = Duration::from_secs(12);
/// How long the inventory may take to come. The ones with many furni need it.
const LONGEST_PATIENCE: Duration = Duration::from_secs(90);
/// When the state of what has been placed is looked at again.
const SECOND_LOOK: Duration = Duration::from_millis(1500);
/// How long the stacking tile waits for another furni.
const REST: Duration = Duration::from_secs(1);

/// Whether the furni of the slot in use goes already with the pointer.
#[derive(Default, Clone, Copy, PartialEq)]
enum Hold {
    #[default]
    Free,
    Waiting(u8),
    Held,
}

/// A bar over the chat box with the furni the player uses most, to place them one after another.
#[part]
pub struct QuickBar {
    #[default(true)]
    is_shown: bool,
    #[default(true)]
    is_in_menu: bool,
    pages: Pages,
    height: FixedHeight,
    stacker: Stacker,
    /// Whether the furni under the pointer are measured.
    #[skip]
    is_measuring: bool,
    #[skip]
    patience: Timer,
    #[skip]
    second_look: Timer,
    #[skip]
    active: Option<usize>,
    #[skip]
    taken: Option<String>,
    #[skip]
    hold: Hold,
    #[skip]
    states: States,
    /// The slot whose menu is open.
    #[skip]
    changing: Option<usize>,
    /// Whether the menu of the page is open.
    #[skip]
    is_page_open: bool,
    /// The slot the player chooses a furni for.
    #[skip]
    choosing: Option<usize>,
    #[skip]
    search: String,
    /// What the Builders Club has for the last search.
    #[skip]
    lent: Vec<FurniClass>,
    #[skip]
    lent_for: Option<String>,
}

fn is_lent(class: &str) -> bool {
    Inventory.count(class) == 0 && Inventory.is_lent(class)
}

/// Takes a furni with the pointer, to leave it where the player releases the button.
fn take_one(class: &str, is_lent: bool) {
    if is_lent {
        Inventory.place_lent(class);
    } else if let Some(furni) = Inventory.find(class) {
        furni.place();
    }
}

/// The one before or after another among some, going round.
fn beside<T: Copy + PartialEq>(all: &[T], now: Option<T>, way: Way) -> Option<T> {
    let at = all.iter().position(|&one| Some(one) == now).unwrap_or_default();
    let steps = if way == Way::Back { all.len().checked_sub(1)? } else { 1 };
    all.get((at + steps) % all.len().max(1)).copied()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Back,
    On,
}

/// What can be done with a whole page.
#[derive(Debug, Clone, Copy)]
enum PageChange {
    Empty,
    Delete,
    Undo,
}

/// Something between two arrows, and the one the player has clicked.
fn arrows(ui: &mut Ui, tips: [&str; 2], between: impl FnOnce(&mut Ui)) -> Option<Way> {
    let mut way = None;
    ui.row(|ui| {
        if ui.image(image!("left.png")).tip(tips[0]).clicked() {
            way = Some(Way::Back);
        }
        between(ui);
        if ui.image(image!("right.png")).tip(tips[1]).clicked() {
            way = Some(Way::On);
        }
    });
    way
}

fn draw_look(ui: &mut Ui, entry: &mut Entry) -> Option<Entry> {
    ui.text(&entry.name).bold().centred();
    let class = FurniClass { code: entry.class.clone(), ..FurniClass::default() };
    let sides = class.shape().map(|shape| shape.directions).unwrap_or_default();
    if sides.len() < 2 {
        ui.furni_view(&entry.class, entry.look).centred();
    } else if let Some(way) = arrows(ui, ["Turn left", "Turn right"], |ui| _ = ui.furni_view(&entry.class, entry.look).centred()) {
        entry.look.direction = beside(&sides, entry.look.direction, way);
    }
    let states = class.states();
    if states.len() < 2 || !Wired.can_edit() {
        return None;
    }
    ui.text("State").small();
    let mut pulled = None;
    if states.len() > MOST_AT_ONCE {
        ui.list(STATES_HEIGHT, |ui| pulled = draw_states(ui, entry, &states));
    } else {
        pulled = draw_states(ui, entry, &states);
    }
    pulled
}

fn draw_states(ui: &mut Ui, entry: &mut Entry, states: &[i32]) -> Option<Entry> {
    let now = entry.look.state.or(states.first().copied());
    let mut pulled = None;
    ui.grid(STATE_COLUMNS, |ui| {
        for (place, &state) in (1..).zip(states) {
            let look = FurniLook { state: Some(state), ..entry.look };
            let slot = ui.slot(FIRST_STATE + place).label(place).furni_view(&entry.class, look).active(now == Some(state));
            match slot.touched() {
                Some(SlotTouch::Clicked) => entry.look.state = Some(state),
                Some(SlotTouch::PulledOut) => pulled = Some(Entry { look, ..entry.clone() }),
                _ => {}
            }
        }
    });
    pulled
}

#[events]
impl Events for QuickBar {
    fn room_left(&mut self) {
        self.patience.stop();
        self.second_look.stop();
        self.stacker.leave_room();
        self.height.use_stacking_tile(false);
        self.height.free();
        self.taken = None;
        self.states.forget();
    }

    fn place_furni(&mut self, place: &mut PlaceFurni) {
        self.states.placing(place);
        if self.stacker.takes(place, self.height.fixed()) {
            self.go_on();
        } else {
            self.height.placing(place);
        }
    }

    fn move_furni(&mut self, moved: &mut MoveFurni) {
        self.height.moving(moved);
    }

    fn furni_added(&mut self, added: &FurniAdded) {
        self.height.placed(&added.furni);
        if self.states.placed(&added.furni) {
            self.second_look.after(SECOND_LOOK, |bar: &mut Self| bar.states.ask());
        }
        if self.stacker.added(&added.furni) {
            self.go_on();
        }
    }

    fn inventory_loaded(&mut self, loaded: &InventoryLoaded) {
        if loaded.part == Belongings::Furni && self.stacker.loaded() {
            self.go_on();
        }
    }

    fn wired_variables(&mut self, _: &WiredVariables) {
        self.states.ask();
    }

    fn furni_moved(&mut self, moved: &FurniMoved) {
        self.height.moved(&moved.furni);
        if self.stacker.moved(&moved.furni) {
            self.wait(Wait::Hotel);
        }
    }
}

impl QuickBar {
    pub fn draw_options(&mut self, ui: &mut Ui) {
        if ui.toggle("Quick bar", &mut self.is_shown).changed() && !self.is_shown {
            self.hide();
        }
        if self.is_shown {
            ui.choice("Stacking tile", &mut self.stacker.source).tip("Which one is used to place on anything");
        }
    }

    fn hide(&mut self) {
        self.leave();
        self.stop_stacking();
        self.height.free();
        self.is_measuring = false;
    }

    fn stop_stacking(&mut self) {
        self.stacker.turn_off();
        self.height.use_stacking_tile(false);
    }

    /// Begins to place furni where the hotel does not let them be, or stops.
    fn turn_stacking(&mut self) {
        if self.stacker.is_on() {
            self.stop_stacking();
        } else if Room.can_build() {
            self.stacker.turn_on();
            self.height.use_stacking_tile(true);
        } else {
            Notifications.show("You cannot move the furni of this room");
        }
    }

    fn go_on(&mut self) {
        if let Some(wait) = self.stacker.go_on() {
            self.wait(wait);
        }
    }

    fn wait(&mut self, wait: Wait) {
        match wait {
            Wait::Hotel => self.patience.after(PATIENCE, Self::lose_patience),
            Wait::Tile => self.patience.after(LONG_PATIENCE, Self::lose_patience),
            Wait::Inventory => self.patience.after(LONGEST_PATIENCE, Self::lose_patience),
            Wait::Player => self.patience.after(REST, |bar: &mut Self| bar.stacker.put_back()),
        }
    }

    fn lose_patience(&mut self) {
        if self.stacker.lose_patience() {
            Notifications.show("The hotel did not let them be placed there");
        }
    }

    fn draw_stacking(&mut self, ui: &mut Ui) {
        if !Room.can_build() {
            return;
        }
        let icon = if self.stacker.is_on() { image!("stack_on.png") } else { image!("stack.png") };
        if ui.image(icon).tip("Place on anything (Alt + G)").clicked() {
            self.turn_stacking();
        }
    }

    /// Whether the menu of the furni of the room has the option to add them.
    fn draw_adding(&mut self, ui: &mut Ui) {
        let icon = if self.is_in_menu { image!("add_on.png") } else { image!("add.png") };
        if ui.image(icon).tip("\"Add to the bar\" in the menu of furni").clicked() {
            self.is_in_menu = !self.is_in_menu;
        }
    }

    fn draw_measuring(&mut self, ui: &mut Ui) {
        let icon = if self.is_measuring { image!("measure_on.png") } else { image!("measure.png") };
        if ui.image(icon).tip("Height of the furni under the pointer (Alt + R)").clicked() {
            self.is_measuring = !self.is_measuring;
        }
    }

    /// Leaves the furni of the slot in use.
    fn leave(&mut self) {
        if self.active.take().is_some() {
            Inventory.stop_placing();
            self.let_go();
        }
    }

    fn let_go(&mut self) {
        (self.active, self.taken) = (None, None);
        self.states.let_go();
    }

    fn carry(&mut self, entry: &Entry) {
        Furniture.carry_like(entry.look);
        self.states.carry(entry);
        (self.taken, self.hold) = (Some(entry.class.clone()), Hold::Waiting(MOST_LOOKS));
    }

    fn take(&mut self, slot: usize) {
        if !self.is_shown || self.active == Some(slot) {
            return self.leave();
        }
        let Some(entry) = self.pages.entry(slot).cloned() else { return };
        if entry.is_lent {
            Inventory.place_many_lent(&entry.class);
        } else if Inventory.count(&entry.class) == 0 && !Inventory.is_loaded(Belongings::Furni) {
            return Notifications.show("Your inventory is still loading");
        } else {
            Inventory.place_many(&entry.class);
        }
        self.carry(&entry);
        self.active = Some(slot);
    }

    /// Takes only one, to leave it where the player releases the button.
    fn pull(&mut self, entry: &Entry) {
        self.active = None;
        take_one(&entry.class, entry.is_lent);
        self.carry(entry);
    }

    fn put(&mut self, slot: usize, class: &FurniClass, is_lent: bool, color: Option<Color>) {
        let look = FurniLook { color, ..FurniLook::default() };
        self.pages.put(slot, Entry { class: class.code.clone(), name: class.name.clone(), is_lent, look });
        self.active = None;
    }

    /// Forgets the slot in use when the player has placed the last one or has pressed Escape.
    fn follow_pointer(&mut self) {
        let Some(taken) = &self.taken else { return };
        let is_held = Inventory.carried().is_some_and(|carried| carried.class().is_some_and(|class| class.code == *taken));
        self.hold = match self.hold {
            _ if is_held => Hold::Held,
            Hold::Waiting(looks) if looks > 0 => Hold::Waiting(looks - 1),
            _ => Hold::Free,
        };
        if self.hold == Hold::Free {
            self.let_go();
        }
    }

    fn copy_with_state(&mut self, place: u32, slot: usize) {
        let Some(entry) = self.changing.and_then(|from| self.pages.entry(from)) else { return };
        let states = FurniClass { code: entry.class.clone(), ..FurniClass::default() }.states();
        if let Some((_, &state)) = (1..).zip(&states).find(|&(at, _)| at == place) {
            let look = FurniLook { state: Some(state), ..entry.look };
            self.pages.put(slot, Entry { look, ..entry.clone() });
            self.active = None;
        }
    }

    fn draw_slot(&self, ui: &mut Ui, slot: usize) -> Option<SlotTouch> {
        let number = slot as u32 + 1;
        let Some(entry) = self.pages.entry(slot) else {
            return ui.slot(number).label(number).tip("Add a furni").touched();
        };
        let shown = ui
            .slot(number)
            .label(number)
            .furni(&entry.class)
            .color(entry.look.color)
            .active([self.active, self.changing].contains(&Some(slot)));
        let has_key = slot < Pages::ROW;
        let shown = shown.tip(if has_key { format!("{} (Alt + {number})", entry.name) } else { entry.name.clone() });
        match entry.is_lent {
            true if Inventory.is_lent(&entry.class) => shown.mark(image!("helmet.png")).touched(),
            true => shown.count(0).touched(),
            false => shown.count(Inventory.count(&entry.class)).touched(),
        }
    }

    fn choose(&mut self, slot: usize) {
        (self.choosing, self.search) = (Some(slot), String::new());
        Self::CHOOSER.open();
    }

    fn draw_menu(&mut self, ui: &mut Ui, slot: usize) {
        let mut is_open = self.changing == Some(slot);
        let (mut is_changed, mut is_taken_off, mut pulled) = (false, false, None);
        ui.popup(&mut is_open, |ui| {
            if let Some(entry) = self.pages.entry_mut(slot) {
                pulled = draw_look(ui, entry);
            }
            ui.grid(2, |ui| {
                is_changed = ui.row(|ui| _ = ui.text("Change").centred()).clicked();
                is_taken_off = ui.row(|ui| _ = ui.text("Take off").centred()).clicked();
            });
        });
        if let Some(entry) = pulled {
            self.pull(&entry);
        }
        if is_changed {
            self.choose(slot);
        }
        if is_taken_off {
            self.pages.clear(slot);
        }
        if self.changing == Some(slot) && (is_changed || is_taken_off || !is_open) {
            self.changing = None;
        }
    }

    /// One tab for each group: the open one, where its name is written, and the others behind.
    fn draw_groups(&mut self, ui: &mut Ui) {
        let mut wanted = None;
        for at in 0..self.pages.count() {
            if at == self.pages.open() {
                ui.group("", |ui| self.draw_open_group(ui, at));
                self.is_page_open |= ui.right_clicked();
                self.draw_page_menu(ui);
                continue;
            }
            let name = self.pages.name_of(at).map_or_else(|| format!("Group {}", at + 1), str::to_owned);
            if ui.id(at, |ui| ui.tab_behind(name)).clicked() {
                wanted = Some((at, false));
            }
            if ui.right_clicked() {
                wanted = Some((at, true));
            }
        }
        if let Some((at, has_menu)) = wanted {
            self.leave();
            self.changing = None;
            self.pages.turn_to(at);
            self.is_page_open = has_menu;
        }
    }

    fn draw_open_group(&mut self, ui: &mut Ui, at: usize) {
        let mut name = self.pages.name_of(at).unwrap_or_default().to_owned();
        let is_written = ui.id(at, |ui| {
            let field = ui.input("", &mut name).placeholder(format!("Group {}", at + 1)).longest(LONGEST_NAME);
            field.tip("Name of the group. Right click for more").changed()
        });
        if is_written {
            self.pages.rename(name);
        }
        let rows = if self.pages.is_expanded() {
            ui.image(image!("collapse.png")).tip("Leave 9 slots. What the others have is kept")
        } else {
            ui.image(image!("expand.png")).tip("Expand to 18 slots")
        };
        if rows.clicked() {
            self.leave();
            self.changing = None;
            self.pages.expand_or_collapse();
        }
        if self.pages.can_grow() && ui.image(image!("plus.png")).tip("Add a group").clicked() {
            self.leave();
            self.changing = None;
            self.pages.add();
        }
    }

    /// What can be done with the whole page. It is only seen with a right click, not to lose one by mistake.
    fn draw_page_menu(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        let mut way = None;
        let mut is_open = self.is_page_open;
        ui.popup(&mut is_open, |ui| {
            if self.pages.count() > 1 {
                way = self.draw_move(ui);
            }
            let options = [
                (image!("page_empty.png"), "Empty the group", PageChange::Empty, self.pages.can_be_emptied()),
                (image!("page_delete.png"), "Delete the group", PageChange::Delete, self.pages.can_be_deleted()),
                (image!("page_undo.png"), "Undo", PageChange::Undo, self.pages.can_be_undone()),
            ];
            let possible: Vec<_> = options.into_iter().filter(|&(.., is_possible)| is_possible).collect();
            if possible.is_empty() {
                ui.text("This group is empty").small();
            }
            for (icon, label, change, _) in possible {
                let option = ui.id(label, |ui| {
                    ui.row(|ui| {
                        ui.image(icon);
                        ui.text(label);
                    })
                });
                if option.clicked() {
                    chosen = Some(change);
                }
            }
        });
        self.is_page_open = is_open && chosen.is_none();
        if let Some(way) = way {
            self.pages.move_open(way);
        }
        if let Some(change) = chosen {
            self.change_page(change);
        }
    }

    /// The arrows that move the open group. The menu stays open, to move it several places.
    fn draw_move(&self, ui: &mut Ui) -> Option<Way> {
        let mut chosen = None;
        ui.row(|ui| {
            for (icon, tip, way) in [(image!("left.png"), "One place back", Way::Back), (image!("right.png"), "One place on", Way::On)] {
                ui.enabled(self.pages.can_move(way), |ui| {
                    if ui.image(icon).tip(tip).clicked() {
                        chosen = Some(way);
                    }
                });
            }
            ui.text("Move the group");
        });
        chosen
    }

    fn change_page(&mut self, change: PageChange) {
        self.leave();
        match change {
            PageChange::Empty => self.pages.empty(),
            PageChange::Delete => self.pages.delete(),
            PageChange::Undo if !self.pages.undo() => Notifications.show("There are already 9 groups. Delete one first"),
            PageChange::Undo => {}
        }
    }

    fn draw_own(&self, ui: &mut Ui) -> Option<(FurniClass, bool)> {
        let wanted = self.search.to_lowercase();
        let mut kinds = Inventory.kinds();
        kinds.retain(|kind| kind.class.name.to_lowercase().contains(&wanted));
        let mut chosen = None;
        ui.list(CHOOSER_HEIGHT, |ui| {
            if kinds.is_empty() {
                let words = match self.search.as_str() {
                    "" => "You have no furni in your inventory".to_owned(),
                    search => format!("You have no furni with \"{search}\""),
                };
                ui.text(words).centred();
            }
            ui.grid(CHOOSER_COLUMNS, |ui| {
                for (number, kind) in (1..).zip(kinds.iter().take(MOST_SHOWN)) {
                    let touch = ui.id(&kind.class.code, |ui| {
                        let slot = ui.slot(number).furni(&kind.class.code).tip(&kind.class.name);
                        if kind.count > 1 { slot.count(kind.count).touched() } else { slot.touched() }
                    });
                    match touch {
                        Some(SlotTouch::Clicked) => chosen = Some((kind.class.clone(), false)),
                        Some(SlotTouch::PulledOut) => take_one(&kind.class.code, false),
                        _ => {}
                    }
                }
            });
            if kinds.len() > MOST_SHOWN {
                ui.text(MORE).small();
            }
        });
        chosen
    }

    fn draw_lent(&mut self, ui: &mut Ui) -> Option<(FurniClass, bool)> {
        if self.lent_for.as_ref() != Some(&self.search) {
            self.lent = Inventory.search_lent(&self.search);
            self.lent_for = Some(self.search.clone());
        }
        let mut chosen = None;
        ui.list(CHOOSER_HEIGHT, |ui| {
            match self.lent.first() {
                None => drop(ui.text(format!("The Builders Club has no furni with \"{}\"", self.search)).centred()),
                Some(first) if !Inventory.is_lent(&first.code) => {
                    ui.text("You cannot place them in this room now").small();
                }
                Some(_) => {}
            }
            ui.grid(CHOOSER_COLUMNS, |ui| {
                for (number, class) in (1..).zip(&self.lent) {
                    match ui.id(&class.code, |ui| ui.slot(number).furni(&class.code).tip(&class.name).touched()) {
                        Some(SlotTouch::Clicked) => chosen = Some((class.clone(), true)),
                        Some(SlotTouch::PulledOut) => take_one(&class.code, true),
                        _ => {}
                    }
                }
            });
            if self.lent.len() >= MOST_LENT {
                ui.text(MORE).small();
            }
        });
        chosen
    }

    fn follow(&mut self, slot: usize, touch: SlotTouch) {
        match touch {
            SlotTouch::Clicked if self.pages.entry(slot).is_none() => {
                self.choose(slot);
            }
            SlotTouch::Clicked => self.take(slot),
            SlotTouch::PulledOut => {
                if let Some(entry) = self.pages.entry(slot).cloned() {
                    self.pull(&entry);
                }
            }
            SlotTouch::ClickedRight if self.pages.entry(slot).is_some() => {
                self.leave();
                self.changing = (self.changing != Some(slot)).then_some(slot);
            }
            SlotTouch::Dropped(Carried::Furni(class)) => self.put(slot, &class, false, None),
            SlotTouch::Dropped(Carried::Lent { class, color }) => self.put(slot, &class, true, color),
            SlotTouch::Dropped(_) => Notifications.show("The bar only takes furni"),
            SlotTouch::Moved(from) if from < FIRST_STATE => {
                self.pages.swap(from as usize - 1, slot);
                self.active = None;
            }
            SlotTouch::Moved(from) => self.copy_with_state(from - FIRST_STATE, slot),
            _ => {}
        }
    }
}

#[actions]
impl QuickBar {
    #[panel(Panel::Bottom, "Quick bar", if self.is_shown)]
    fn bar(&mut self, ui: &mut Ui) {
        self.follow_pointer();
        if let Some(entry) = self.active.and_then(|slot| self.pages.entry(slot)) {
            ui.title(format!("{} - Esc to stop", entry.name));
        }
        let mut touched = None;
        ui.grid(Pages::ROW as u32, |ui| {
            for slot in 0..self.pages.slots_shown() {
                if let Some(touch) = self.draw_slot(ui, slot) {
                    touched = Some((slot, touch));
                }
                self.draw_menu(ui, slot);
            }
        });
        self.draw_groups(ui);
        ui.separator();
        ui.column(|ui| {
            self.draw_stacking(ui);
            self.draw_measuring(ui);
        });
        ui.column(|ui| {
            self.height.draw_button(ui);
            self.draw_adding(ui);
        });
        self.height.draw_field(ui);
        if let Some((slot, touch)) = touched {
            self.follow(slot, touch);
        }
    }

    #[overlay(if self.is_shown && self.is_measuring)]
    fn ruler(&mut self, over: &mut Overlay) {
        if Inventory.carried().is_some() || Furniture.carried_spot().is_some() {
            return;
        }
        if let Some(furni) = Furniture.under_pointer() {
            ruler::measure(over, &furni);
        }
    }

    #[window("Choose a furni", width = 314)]
    fn chooser(&mut self, ui: &mut Ui) {
        ui.input("", &mut self.search).placeholder("Search by name");
        let mut chosen = None;
        ui.tab("My furni", |ui| chosen = self.draw_own(ui));
        ui.tab("Builders Club", |ui| chosen = self.draw_lent(ui));
        if let Some((class, is_lent)) = chosen {
            match self.choosing.take().or(self.pages.free()) {
                Some(slot) => self.put(slot, &class, is_lent, None),
                None => Notifications.show(FULL),
            }
            Self::CHOOSER.close();
        }
    }

    /// Adds a furni of the room to the first free slot of the quick bar.
    #[menu(Menu::Furni, "Add to the bar", if self.is_shown && self.is_in_menu)]
    fn add(&mut self, furni: Furni) {
        match self.pages.free() {
            Some(slot) => self.put(slot, &furni.class, is_lent(&furni.class.code), furni.color()),
            None => Notifications.show(FULL),
        }
    }

    /// Fixes the height of what you place or move, or frees it.
    #[key(Modifier::Alt, Key::H, if self.is_shown)]
    fn fix_height(&mut self) {
        self.height.turn();
    }

    /// Places furni also where the hotel does not let them be, with a stacking tile, or stops.
    #[key(Modifier::Alt, Key::G, if self.is_shown)]
    fn place_on_anything(&mut self) {
        self.turn_stacking();
    }

    /// Shows how high the furni under the pointer is, or stops.
    #[key(Modifier::Alt, Key::R, if self.is_shown)]
    fn measure(&mut self) {
        self.is_measuring = !self.is_measuring;
    }

    /// Raises the fixed height.
    #[key(Modifier::Alt, Key::Up, if self.height.fixed().is_some())]
    fn raise(&mut self) {
        self.height.raise();
    }

    /// Lowers the fixed height.
    #[key(Modifier::Alt, Key::Down, if self.height.fixed().is_some())]
    fn lower(&mut self) {
        self.height.lower();
    }

    /// Hides the quick bar, or shows it again.
    #[key(Modifier::Alt, Key::Digit0)]
    fn show_or_hide(&mut self) {
        self.is_shown = !self.is_shown;
        if !self.is_shown {
            self.hide();
            Notifications.show("Quick bar hidden. The same key shows it again");
        }
    }

    /// Slot 1 of the quick bar.
    #[key(Modifier::Alt, Key::Digit1, if self.is_shown)]
    fn first(&mut self) {
        self.take(0);
    }

    /// Slot 2 of the quick bar.
    #[key(Modifier::Alt, Key::Digit2, if self.is_shown)]
    fn second(&mut self) {
        self.take(1);
    }

    /// Slot 3 of the quick bar.
    #[key(Modifier::Alt, Key::Digit3, if self.is_shown)]
    fn third(&mut self) {
        self.take(2);
    }

    /// Slot 4 of the quick bar.
    #[key(Modifier::Alt, Key::Digit4, if self.is_shown)]
    fn fourth(&mut self) {
        self.take(3);
    }

    /// Slot 5 of the quick bar.
    #[key(Modifier::Alt, Key::Digit5, if self.is_shown)]
    fn fifth(&mut self) {
        self.take(4);
    }

    /// Slot 6 of the quick bar.
    #[key(Modifier::Alt, Key::Digit6, if self.is_shown)]
    fn sixth(&mut self) {
        self.take(5);
    }

    /// Slot 7 of the quick bar.
    #[key(Modifier::Alt, Key::Digit7, if self.is_shown)]
    fn seventh(&mut self) {
        self.take(6);
    }

    /// Slot 8 of the quick bar.
    #[key(Modifier::Alt, Key::Digit8, if self.is_shown)]
    fn eighth(&mut self) {
        self.take(7);
    }

    /// Slot 9 of the quick bar.
    #[key(Modifier::Alt, Key::Digit9, if self.is_shown)]
    fn ninth(&mut self) {
        self.take(8);
    }
}

#[cfg(test)]
mod tests;
