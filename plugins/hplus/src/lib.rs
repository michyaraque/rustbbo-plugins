mod appearance;
mod area;
mod arrivals;
mod clicks;
mod feedback;
mod furnimarks;
mod general;
mod guard;
mod hotkeys;
mod mpu;
mod numbers;
mod orders;
mod plants;
mod quests;
mod rewards;
mod room_additions;
mod room_filter;
mod room_view;
mod seasons;
mod talk;
mod totem;
mod wardrobe;
mod widgets;

use plugins::prelude::*;

use appearance::Appearance;
use area::Area;
use arrivals::Arrivals;
use clicks::Clicks;
use furnimarks::Furnimarks;
use guard::Guard;
use hotkeys::Hotkeys;
use mpu::Mpu;
use numbers::Numbers;
use orders::Orders;
use plants::Plants;
use quests::QuestList;
use rewards::Rewards;
use room_additions::RoomAdditions;
use room_filter::RoomFilter;
use room_view::RoomView;
use talk::Talk;
use totem::TotemHelper;
use wardrobe::Wardrobe;

const WARDROBE: &str = "Wardrobe";

#[plugin]
struct Toolbox {
    #[part]
    appearance: Appearance,
    #[part]
    room: RoomView,
    #[part]
    talk: Talk,
    #[part]
    guard: Guard,
    #[part]
    clicks: Clicks,
    #[part]
    wardrobe: Wardrobe,
    #[part]
    hotkeys: Hotkeys,
    #[part]
    arrivals: Arrivals,
    #[part]
    filter: RoomFilter,
    #[part]
    numbers: Numbers,
    #[part]
    quests: QuestList,
    #[part]
    orders: Orders,
    #[part]
    totem: TotemHelper,
    #[part]
    plants: Plants,
    #[part]
    furnimarks: Furnimarks,
    #[part]
    room_additions: RoomAdditions,
    #[part]
    mpu: Mpu,
    #[part]
    rewards: Rewards,
    #[skip]
    next_tab: Option<&'static str>,
}

impl Toolbox {
    fn areas(&mut self) -> [&mut dyn Area; 10] {
        [
            &mut self.appearance,
            &mut self.room,
            &mut self.talk,
            &mut self.guard,
            &mut self.clicks,
            &mut self.hotkeys,
            &mut self.arrivals,
            &mut self.filter,
            &mut self.numbers,
            &mut self.room_additions,
        ]
    }
}

#[actions]
impl Toolbox {
    /// Opens HPlus Tools.
    #[window("HPlus Tools", width = 580, height = 420)]
    #[command("hplus")]
    #[toolbar("icon.png", "HPlus Tools")]
    fn panel(&mut self, ui: &mut Ui) {
        if let Some(tab) = self.next_tab.take() {
            ui.open_tab(tab);
        }
        ui.tab("Client", |ui| self.appearance.draw(ui));
        ui.tab("Room", |ui| {
            self.room
                .draw(ui, |ui| self.room_additions.draw_spoofed(ui));
            self.arrivals.draw(ui);
            ui.group("In the room", |ui| {
                self.arrivals.draw_in_room(ui);
                self.room.draw_in_room(ui);
                self.clicks.draw_in_room(ui);
            });
        });
        ui.tab("Chat", |ui| self.talk.draw(ui));
        ui.tab("Actions", |ui| {
            self.guard.draw(ui);
            self.clicks.draw(ui);
            self.appearance.draw_me(ui);
            self.room.draw_ghosts(ui);
        });
        ui.tab(WARDROBE, |ui| self.wardrobe.draw(ui));
        ui.tab("Keys", |ui| self.hotkeys.draw(ui));
        ui.tab("Navigator", |ui| self.filter.draw(ui));
        ui.tab("Rewards", |ui| self.rewards.draw(ui));
        ui.tab("General", |ui| self.general(ui));
    }

    /// Opens your wardrobe.
    #[command("looks")]
    fn open_wardrobe(&mut self) {
        self.next_tab = Some(WARDROBE);
        Self::PANEL.open();
    }

    /// Opens the floor plan editor.
    #[command("bcfloor")]
    fn floor_editor(&mut self) {
        Page::FloorEditor.open();
    }

    /// Opens the furni chooser in any room.
    #[command("furni")]
    fn open_furni_chooser(&mut self) {
        Page::FurniList.unlock();
        Page::FurniList.open();
    }

    /// Opens the user chooser in any room.
    #[command("chooser")]
    fn open_user_chooser(&mut self) {
        Page::UserList.unlock();
        Page::UserList.open();
    }

    /// Clicks a user: the one you say or the selected one.
    #[command("clickuser")]
    fn click_user(&mut self, user: User) {
        self.clicks.click_user(user);
    }

    /// Opens the safety book.
    #[command("safetybook")]
    fn safety_book(&mut self) {
        Page::SafetyBook.open();
    }

    /// Opens the Habbo Way rules.
    #[command("habboway")]
    fn habboway(&mut self) {
        Page::RuleBook.open();
    }

    /// Opens the calendar.
    #[command("calendar")]
    fn calendar(&mut self) {
        Page::Calendar.open();
    }

    /// Forces the avatar to sit.
    #[command("sit")]
    fn sit(&mut self) {
        Me.rest(Posture::Sit);
    }

    /// Forces the avatar to stand.
    #[command("stand")]
    fn stand(&mut self) {
        Me.rest(Posture::Stand);
    }
}

#[cfg(test)]
mod tests;
