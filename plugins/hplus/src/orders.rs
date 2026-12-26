use plugins::prelude::*;

/// Commands for what the client does with the mouse, to write them or to give them a key.
#[part]
pub struct Orders;

#[actions]
impl Orders {
    /// Leaves the room and enters it again.
    #[command("rr")]
    fn reenter_room(&mut self) {
        Room.reload();
    }

    /// Says something as it is, even when it looks like a command.
    #[command("say")]
    fn say(&mut self, text: String) {
        Chat.say(text);
    }

    /// Shouts something as it is, even when it looks like a command.
    #[command("shout")]
    fn shout(&mut self, text: String) {
        Chat.shout(text);
    }

    /// Whispers something to the user you have selected.
    #[command("whisper")]
    fn whisper(&mut self, text: String) {
        match Users.selected() {
            Some(user) => user.whisper(text),
            None => Chat.notice("Click a user first"),
        }
    }

    /// Dances from 1 to 4, or stops with 0.
    #[command("dance")]
    fn dance(&mut self, number: usize) {
        if let Some(dance) = Dance::ALL.get(number) {
            Me.dance(*dance);
        }
    }

    /// Gives respect to a user: the one you say or the selected one.
    #[command("respect")]
    fn respect(&mut self, user: User) {
        user.respect();
    }

    /// Gives what you have in the hand to the user or the pet you have selected, or to the one you say.
    #[command("pass")]
    fn pass(&mut self, name: String) {
        let pet = Room
            .pets()
            .into_iter()
            .find(|pet| pet.name.eq_ignore_ascii_case(&name));
        let user = if name.is_empty() {
            Users.selected()
        } else {
            Users.named(&name)
        };
        match (pet, user) {
            (Some(pet), _) => pet.give_hand_item(),
            (None, Some(user)) => user.give_hand_item(),
            (None, None) => Chat.notice("Click a user first"),
        }
    }

    /// Clicks a user: the one you say or the selected one.
    #[command("clickuser")]
    fn click_user(&mut self, user: User) {
        user.click();
    }

    /// Clicks a furni by its name, code or number, or the selected one.
    #[command("clickfurni")]
    fn click_furni(&mut self, furni: Furni) {
        furni.click();
    }

    /// Uses a furni by its name, code or number, or the selected one.
    #[command("usefurni")]
    fn use_furni(&mut self, furni: Furni) {
        furni.use_it();
    }

    /// Walks to a furni by its name, code or number, or to the selected one.
    #[command("movetofurni")]
    fn walk_to(&mut self, furni: Furni) {
        furni.walk_to();
    }

    /// Opens a profile by the number of its account.
    #[command("profile")]
    fn open_profile(&mut self, number: i32) {
        Users.open_profile(number);
    }
}
