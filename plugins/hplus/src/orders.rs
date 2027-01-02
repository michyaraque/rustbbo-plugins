use plugins::prelude::*;

/// Commands for what the client does with the mouse, to write them or to give them a key.
#[part]
pub struct Orders {
    #[skip]
    whisper_recipient: Option<String>,
}

#[events]
impl Events for Orders {
    fn room_left(&mut self, _: &RoomLeft) {
        self.whisper_recipient = None;
    }

    fn chat_written(&mut self, written: &Written) {
        let Some((command, arguments)) = written
            .text
            .strip_prefix(':')
            .and_then(|line| line.split_once(' '))
        else {
            if !written.text.is_empty() {
                self.whisper_recipient = None;
            }
            return;
        };
        if !command.eq_ignore_ascii_case("whisper") {
            self.whisper_recipient = None;
            return;
        }

        let arguments = arguments.trim_start();
        if arguments.ends_with(char::is_whitespace) && !arguments.starts_with('[') {
            let name = arguments.trim_end();
            if let Some(user) = Users.named(name) {
                self.whisper_recipient = Some(user.name.clone());
                Chat.write(format!(":whisper [{}] ", user.name));
                return;
            }
        }

        let Some(bracket_contents) = arguments.strip_prefix('[') else {
            self.whisper_recipient = None;
            return;
        };
        let Some(end) = bracket_contents.find(']') else {
            self.whisper_recipient = None;
            return;
        };
        let recipient = &bracket_contents[..end];
        let after_recipient = &bracket_contents[end + 1..];
        if !after_recipient.starts_with(char::is_whitespace) {
            self.whisper_recipient = None;
            return;
        }

        self.whisper_recipient = recipient
            .parse::<i32>()
            .ok()
            .and_then(|id| Users.with_id(id))
            .or_else(|| Users.named(recipient))
            .map(|user| user.name);
    }
}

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

    /// Whispers to a user by name or account ID, or to the selected user.
    #[command("whisper")]
    fn whisper(&mut self, text: String) {
        let users = Users.all();
        let bracketed = text.strip_prefix('[').and_then(|text| {
            let end = text.find(']')?;
            Some((&text[..end], &text[end + 1..]))
        });
        if let Some((recipient, message)) = bracketed {
            if message.trim().is_empty() {
                let user = recipient
                    .parse::<i32>()
                    .ok()
                    .and_then(|id| users.iter().find(|user| user.id == id))
                    .or_else(|| {
                        users
                            .iter()
                            .find(|user| user.name.eq_ignore_ascii_case(recipient))
                    });
                let active = self.whisper_recipient.as_deref();
                if let Some(user) = user.filter(|user| {
                    active.is_some_and(|active| active.eq_ignore_ascii_case(&user.name))
                }) {
                    Chat.write(format!(":whisper [{}] ", user.name));
                    return;
                }
            }
            if message.trim().is_empty() {
                match Users.selected() {
                    Some(user) => user.whisper(recipient),
                    None => Chat.notice("Click a user first"),
                }
                return;
            }

            let user = recipient
                .parse::<i32>()
                .ok()
                .and_then(|id| users.iter().find(|user| user.id == id))
                .or_else(|| {
                    users
                        .iter()
                        .find(|user| user.name.eq_ignore_ascii_case(recipient))
                });
            match user {
                Some(user) => {
                    user.whisper(message.trim_start());
                    if self
                        .whisper_recipient
                        .as_deref()
                        .is_some_and(|active| active.eq_ignore_ascii_case(&user.name))
                    {
                        Chat.write(format!(":whisper [{}] ", user.name));
                    }
                }
                None => Chat.notice("No user was found to whisper to"),
            }
            return;
        }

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
