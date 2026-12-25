mod finds;

use plugins::prelude::*;

#[plugin]
struct EasyInteraction {
    #[default(true)]
    has_commands: bool,
    #[default(true)]
    sends_commands: bool,
    #[default(true)]
    has_links: bool,
}

/// Sends a command and keeps what the player was writing. The client leaves in the chat box the ones it does not send for a plugin.
fn send(command: &str) {
    let written = Chat.written();
    Chat.write("");
    Chat.run(command);
    if Chat.written().is_empty() {
        Chat.write(written);
    }
}

#[events]
impl Events for EasyInteraction {
    fn text_shown(&mut self, text: &mut ShownText) {
        self.choose(text);
    }

    fn message_shown(&mut self, message: &mut ShownText) {
        self.choose(message);
    }

    fn words_clicked(&mut self, click: &WordsClicked) {
        let address = finds::address(&click.words);
        match click.words.starts_with(':') {
            true if self.sends_commands != click.held.ctrl => send(&click.words),
            true => Chat.write(&click.words),
            false if click.held.shift => {
                Clipboard.write(&address);
                Chat.notice("Link copied");
            }
            false => Web.open(address),
        }
    }
}

impl EasyInteraction {
    fn choose(&self, text: &mut ShownText) {
        if self.has_links {
            for (at, word) in text.words() {
                if let Some(link) = finds::link(&word) {
                    text.make_clickable(at.start + link.start..at.start + link.end, WordLook::Underlined);
                }
            }
        }
        if self.has_commands {
            for command in finds::commands(&text.text) {
                text.make_clickable(command, WordLook::Plain);
            }
        }
    }
}

#[actions]
impl EasyInteraction {
    #[settings]
    fn options(&mut self, ui: &mut Ui) {
        ui.toggle("Commands", &mut self.has_commands);
        ui.enabled(self.has_commands, |ui| {
            ui.toggle("Send with one click", &mut self.sends_commands);
            ui.text("When it is off, the command is only written in your chat box. Ctrl + click does the opposite.").small();
        });
        ui.toggle("Links", &mut self.has_links);
        ui.text("You see the address before you open it. Shift + click copies it.").small();
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    #[test]
    fn a_clicked_command_is_sent() {
        let mut client = Client::with(EasyInteraction::default());
        client.clicks_words("Say (:life) to see it", ":life");
        assert!(client.did(|| Chat.run(":life")));
        assert_eq!(client.written(), "");
    }

    #[test]
    fn a_command_can_be_only_written_and_stays_there_when_another_is_sent() {
        let mut client = Client::with(EasyInteraction { sends_commands: false, ..EasyInteraction::default() });
        client.clicks_words("Say :life", ":life");
        assert_eq!(client.written(), ":life");
        assert!(!client.did(|| Chat.run(":life")));
        client.open(EasyInteraction::OPTIONS).toggle("Send with one click");
        client.clicks_words("Say :top", ":top");
        assert!(client.did(|| Chat.run(":top")));
        assert_eq!(client.written(), ":life");
    }

    #[test]
    fn a_clicked_link_asks_before_opening() {
        let mut client = Client::with(EasyInteraction::default());
        client.clicks_words("Look: www.Example.com/A, it is good", "www.Example.com/A");
        assert!(client.did(|| Web.open("https://www.example.com/A")));
    }

    #[test]
    fn ctrl_only_writes_a_command_and_shift_copies_a_link() {
        let mut client = Client::with(EasyInteraction::default());
        let mut text = ShownText::said("Pip", "example.com or \":color red\"");
        text.place = TextPlace::PrivateMessage;
        client.clicks_words_with(text.clone(), ":color red", Held { ctrl: true, ..Held::default() });
        assert_eq!(client.written(), ":color red");
        assert!(!client.did(|| Chat.run(":color red")));
        client.clicks_words_with(text, "example.com", Held { shift: true, ..Held::default() });
        assert!(client.did(|| Clipboard.write("https://example.com")));
        assert!(!client.did(|| Web.open("https://example.com")));
    }

    #[test]
    fn what_is_turned_off_cannot_be_clicked() {
        let mut client = Client::with(EasyInteraction { has_commands: false, ..EasyInteraction::default() });
        let shown = client.reads(ShownText::said("Pip", ":life https://example.com"));
        assert_eq!(shown.clickable.len(), 1);
        assert_eq!(shown.clickable[0].look, WordLook::Underlined);
    }
}
