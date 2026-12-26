use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::feedback::{be_quiet, switch};
use crate::widgets::words;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
enum Whose {
    #[default]
    Nobody,
    Mine,
    Everybody,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
enum LagBubble {
    #[default]
    #[label("Automatic")]
    Automatic,
    #[label("The one I use")]
    Mine,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
enum CommandColour {
    #[default]
    On,
    Off,
}

const BEFORE: &str = "Ping:";
const AFTER: &str = "ms";
const FLOOD_MIN_DELAY: u32 = 100;

/// What the chat of the room shows and what the others see of you in it.
#[part]
pub struct Talk {
    is_silent: bool,
    no_pets: bool,
    no_bots: bool,
    whose_bubble: Whose,
    #[default(Bubble::Normal)]
    bubble: Bubble,
    no_colors: bool,
    is_typing_hidden: bool,
    alarm: String,
    #[default(Sound::CuckooClock)]
    sound: Sound,
    colors_commands: CommandColour,
    is_quiet: bool,
    before_lag: Option<String>,
    after_lag: Option<String>,
    lag_bubble: LagBubble,
    #[skip]
    command_background: Option<Color>,
    #[skip]
    #[default("Ping:")]
    before_lag_text: String,
    #[skip]
    #[default("ms")]
    after_lag_text: String,
    #[skip]
    last_before_lag: Option<String>,
    #[skip]
    last_after_lag: Option<String>,
    #[skip]
    #[default(1000)]
    flood_delay: u32,
    #[skip]
    flood_line: String,
    #[skip]
    flood_timer: Timer,
}

fn show_bubbles(speaker: Speaker, is_out: bool) {
    if is_out {
        Chat.hide_bubbles_of(speaker)
    } else {
        Chat.show_bubbles_of(speaker)
    }
}

/// The background colour of a command being written: green for an exact match, yellow for a prefix, red for no match.
fn command_background(text: &str, commands: &[CommandInfo]) -> Option<Color> {
    let written = text.strip_prefix(':')?;
    let (name, is_whole) = written
        .split_once(' ')
        .map_or((written, false), |(name, _)| (name, true));
    if commands
        .iter()
        .any(|command| command.name.eq_ignore_ascii_case(name))
    {
        return Some(Color::rgb(0x81, 0xE3, 0x81));
    }
    let is_begun = !is_whole
        && commands.iter().any(|command| {
            command
                .name
                .to_lowercase()
                .starts_with(&name.to_lowercase())
        });
    if is_begun {
        Some(Color::YELLOW)
    } else {
        Some(Color::rgb(0xE3, 0x81, 0x8B))
    }
}

impl Area for Talk {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![
            ("Silence the room", &mut self.is_silent),
            ("Silence the pets", &mut self.no_pets),
            ("Silence the bots", &mut self.no_bots),
            ("Change the bubble of", &mut self.whose_bubble),
            ("Read every letter in the same colour", &mut self.no_colors),
            ("Do not show that I am writing", &mut self.is_typing_hidden),
            ("Ring when they say", &mut self.alarm),
            (
                "Colour the commands while I write them",
                &mut self.colors_commands,
            ),
            ("The commands do not answer", &mut self.is_quiet),
            ("Words before the time", &mut self.before_lag),
            ("Words after the time", &mut self.after_lag),
            ("Bubble to say it with", &mut self.lag_bubble),
        ]
    }
}

#[events]
impl Events for Talk {
    fn settings_changed(&mut self) {
        if self.before_lag != self.last_before_lag {
            self.before_lag_text = self.before_lag.clone().unwrap_or_else(|| BEFORE.to_owned());
            self.last_before_lag = self.before_lag.clone();
        }
        if self.after_lag != self.last_after_lag {
            self.after_lag_text = self.after_lag.clone().unwrap_or_else(|| AFTER.to_owned());
            self.last_after_lag = self.after_lag.clone();
        }
        show_bubbles(Speaker::Pet, self.no_pets);
        show_bubbles(Speaker::Bot, self.no_bots);
        be_quiet(self.is_quiet);
        if self.colors_commands == CommandColour::Off {
            self.set_command_background(None);
        }
    }

    fn chat(&mut self, line: &mut Line) {
        if words(&self.alarm).any(|word| line.contains(word)) {
            self.sound.play();
        }
        line.only_history |= self.is_silent;
        if self.no_colors {
            line.forget_color();
        }
        let is_changed = match self.whose_bubble {
            Whose::Nobody => false,
            Whose::Mine => line.is_mine,
            Whose::Everybody => true,
        };
        if is_changed {
            line.bubble = self.bubble;
        }
    }

    fn typing(&mut self, typing: &mut Typing) {
        if self.is_typing_hidden {
            typing.cancel();
        }
    }

    fn chat_written(&mut self, written: &Written) {
        let is_command = self.colors_commands == CommandColour::On && written.text.starts_with(':');
        self.set_command_background(if is_command {
            command_background(&written.text, &Chat.commands())
        } else {
            None
        });
    }

    fn room_entered(&mut self, _: &RoomEntered) {
        self.stop_flood();
    }

    fn room_left(&mut self, _: &RoomLeft) {
        self.stop_flood();
    }
}

impl Talk {
    fn set_command_background(&mut self, color: Option<Color>) {
        if self.command_background != color {
            self.command_background = color;
            Chat.color_box(color);
        }
    }

    fn stop_flood(&mut self) {
        self.flood_timer.stop();
        self.flood_line.clear();
    }

    fn flood_tick(&mut self) {
        if self.flood_line.is_empty() || Room.info().is_none() {
            self.stop_flood();
            return;
        }
        if self.flood_line.starts_with(':') {
            Chat.run(&self.flood_line);
        } else {
            Chat.say(&self.flood_line);
        }
    }

    fn set_flood(&mut self, line: String) {
        if line.trim().is_empty() {
            self.stop_flood();
            Chat.notice("Flood stopped");
            return;
        }
        if Room.info().is_none() {
            self.stop_flood();
            Chat.notice("You are not in a room");
            return;
        }
        self.flood_line = line;
        self.flood_timer.automate(
            Duration::from_millis(u64::from(self.flood_delay)),
            |talk: &mut Self| talk.flood_tick(),
        );
        Chat.notice(format!("Flood started every {} ms", self.flood_delay));
    }

    fn set_flood_delay(&mut self, milliseconds: u32) {
        self.flood_delay = milliseconds.max(FLOOD_MIN_DELAY);
        if self.flood_line.is_empty() {
            return;
        }
        if Room.info().is_none() {
            self.stop_flood();
            return;
        }
        self.flood_timer.automate(
            Duration::from_millis(u64::from(self.flood_delay)),
            |talk: &mut Self| talk.flood_tick(),
        );
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        ui.group("What you read", |ui| self.draw_lines(ui));
        ui.group("Alarm", |ui| {
            ui.input("Ring when they say", &mut self.alarm)
                .placeholder("Words between brackets");
            if ui.choice("Sound", &mut self.sound).changed() {
                self.sound.play();
            }
        });
        ui.group("What you write", |ui| {
            ui.toggle("Do not show that I am writing", &mut self.is_typing_hidden);
            let mut colors_commands = self.colors_commands == CommandColour::On;
            if ui
                .toggle(
                    "Colour the commands while I write them",
                    &mut colors_commands,
                )
                .changed()
            {
                self.colors_commands = if colors_commands {
                    CommandColour::On
                } else {
                    CommandColour::Off
                };
            }
            ui.toggle("The commands do not answer", &mut self.is_quiet);
        });
        ui.group("Your connection", |ui| self.draw_lag(ui));
    }

    fn draw_lines(&mut self, ui: &mut Ui) {
        ui.toggle("Silence the room", &mut self.is_silent)
            .tip("It stays in the history");
        ui.toggle("Silence the pets", &mut self.no_pets);
        ui.toggle("Silence the bots", &mut self.no_bots);
        ui.toggle("Read every letter in the same colour", &mut self.no_colors);
        ui.radio("Change the bubble of", &mut self.whose_bubble);
        if self.whose_bubble != Whose::Nobody
            && ui
                .choice("Bubble", &mut self.bubble)
                .tip("Only you see it")
                .changed()
        {
            self.bubble.notice("This is how it looks");
        }
        ui.row(|ui| {
            if ui.button("Clear the screen").clicked() {
                Chat.clear_screen();
            }
            if ui
                .button("Empty the history")
                .confirm("Forget everything that was said?")
                .clicked()
            {
                Chat.clear_history();
            }
        });
    }

    fn draw_lag(&mut self, ui: &mut Ui) {
        if ui
            .input("Words before the time", &mut self.before_lag_text)
            .placeholder(BEFORE)
            .changed()
        {
            self.before_lag = Some(self.before_lag_text.clone());
        }
        if ui
            .input("Words after the time", &mut self.after_lag_text)
            .placeholder(AFTER)
            .changed()
        {
            self.after_lag = Some(self.after_lag_text.clone());
        }
        ui.choice("Bubble to say it with", &mut self.lag_bubble);
        if ui.button("Say how fast the hotel answers me").clicked() {
            self.say_lag();
        }
    }

    fn lag_text(&self, milliseconds: u32, usual: impl Fn(&str) -> String) -> String {
        let or = |text: Option<&str>, other: &str| {
            if text.is_none_or(str::is_empty) {
                usual(other)
            } else {
                text.unwrap_or_default().to_owned()
            }
        };
        format!(
            "{} {milliseconds} {}",
            or(self.before_lag.as_deref(), BEFORE),
            or(self.after_lag.as_deref(), AFTER)
        )
    }
}

#[actions]
impl Talk {
    /// Silences the room, or hears it again. What is said stays in the history.
    #[command("chatmute")]
    fn silence(&mut self) {
        switch("Silence the room", &mut self.is_silent);
    }

    /// Silences the pets, or hears them again.
    #[command("fmutepets")]
    fn silence_pets(&mut self) {
        switch("Silence the pets", &mut self.no_pets);
    }

    /// Silences the bots, or hears them again.
    #[command("fmutebots")]
    fn silence_bots(&mut self) {
        switch("Silence the bots", &mut self.no_bots);
    }

    /// Reads everybody with the same colour of letters, or with theirs.
    #[command("chatcolor")]
    fn forget_colors(&mut self) {
        switch("Read every letter in the same colour", &mut self.no_colors);
    }

    /// Hides from the others that you are writing, or shows it.
    #[command("typing")]
    fn hide_typing(&mut self) {
        switch("Do not show that I am writing", &mut self.is_typing_hidden);
    }

    /// Rings when somebody says one of these words, written between square brackets. Without words, never.
    #[command("chatalarm")]
    fn set_alarm(&mut self, words: String) {
        self.alarm = words;
    }

    /// Clears the bubbles of the screen.
    #[command("clearchat")]
    fn clear(&mut self) {
        Chat.clear_screen();
    }

    /// Empties the history of the chat.
    #[command("clearhist")]
    fn forget_history(&mut self) {
        Chat.clear_history();
    }

    /// Says to the room how long the hotel takes to answer you.
    #[command("pingsay")]
    fn say_lag(&mut self) {
        let Some(milliseconds) = Hotel.ping() else {
            return Chat.notice("It is not known yet: try again in a moment");
        };
        let text = self.lag_text(milliseconds, |text| Hotel.translate(text));
        match self.lag_bubble {
            LagBubble::Automatic => lag_bubble(milliseconds).say(text),
            LagBubble::Mine => Chat.say(text),
        }
    }

    /// Says a phrase in the room every second, or stops without a phrase.
    #[command("flood")]
    fn flood(&mut self, line: String) {
        self.set_flood(line);
    }

    /// Changes the time between flood messages, with 100 milliseconds as the minimum.
    #[command("flooddelay")]
    #[ask("Delay in milliseconds (minimum 100)?")]
    fn change_flood_delay(&mut self, milliseconds: u32) {
        self.set_flood_delay(milliseconds);
        Chat.notice(format!("Flood delay: {} ms", self.flood_delay));
    }
}

fn lag_bubble(milliseconds: u32) -> Bubble {
    match milliseconds {
        0..=100 => Bubble::Green,
        101..=200 => Bubble::Yellow,
        _ => Bubble::Red,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_backgrounds_are_contrasting_for_exact_prefix_and_unknown_commands() {
        let known = [
            CommandInfo {
                name: "roomlight".into(),
                description: String::new(),
                plugin: None,
            },
            CommandInfo {
                name: "rotate".into(),
                description: String::new(),
                plugin: None,
            },
        ];
        let green = Color::rgb(0x81, 0xE3, 0x81);
        let yellow = Color::YELLOW;
        let red = Color::rgb(0xE3, 0x81, 0x8B);
        assert_eq!(command_background(":roomlight 40", &known), Some(green));
        assert_eq!(command_background(":ROOMLIGHT", &known), Some(green));
        assert_eq!(
            (
                command_background(":ro", &known),
                command_background("roomlight", &known)
            ),
            (Some(yellow), None)
        );
        assert_eq!(command_background(":r", &known), Some(yellow));
        assert_eq!(
            (
                command_background(":li 40", &known),
                command_background(":dark", &known)
            ),
            (Some(red), Some(red))
        );
    }

    #[test]
    fn command_colouring_is_enabled_by_default() {
        assert_eq!(Talk::default().colors_commands, CommandColour::On);
    }

    #[test]
    fn a_line_takes_the_bubble_that_was_chosen() {
        let mut talk = Talk {
            whose_bubble: Whose::Mine,
            bubble: Bubble::Hearts,
            no_colors: true,
            ..Talk::default()
        };
        let mut line = Line::said("Pip", "@red@hello");
        talk.chat(&mut line);
        assert_eq!((line.bubble, line.text.as_str()), (Bubble::Normal, "hello"));
        talk.whose_bubble = Whose::Everybody;
        talk.is_silent = true;
        talk.chat(&mut line);
        assert_eq!((line.bubble, line.only_history), (Bubble::Hearts, true));
    }

    #[test]
    fn the_delay_goes_between_the_words_of_the_player() {
        let mut talk = Talk::default();
        assert_eq!(talk.lag_text(40, str::to_owned), "Ping: 40 ms");
        talk.before_lag = Some("I am".into());
        talk.after_lag = Some("late".into());
        assert_eq!(talk.lag_text(40, str::to_owned), "I am 40 late");
    }

    #[test]
    fn automatic_lag_bubbles_follow_the_ping_ranges() {
        assert_eq!(
            [
                lag_bubble(100),
                lag_bubble(101),
                lag_bubble(200),
                lag_bubble(201),
            ],
            [Bubble::Green, Bubble::Yellow, Bubble::Yellow, Bubble::Red]
        );
    }

    #[test]
    fn flood_delay_is_temporary_and_never_below_one_hundred_milliseconds() {
        let talk = Talk::default();
        assert_eq!(talk.flood_delay, 1000);
        let mut talk = Talk::default();
        talk.set_flood_delay(0);
        assert_eq!(talk.flood_delay, FLOOD_MIN_DELAY);
    }
}
