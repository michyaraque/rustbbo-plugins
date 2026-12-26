use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::feedback::switch;

/// A key and what is written when it is pressed.
#[saved]
pub struct Hotkey {
    shortcut: Option<Shortcut>,
    line: String,
}

/// The keys of the player, for a command or a phrase.
#[part]
pub struct Hotkeys {
    hotkeys: Vec<Hotkey>,
    when_released: bool,
    #[skip]
    waiting: Option<usize>,
    #[skip]
    held: Option<(Key, String)>,
}

impl Area for Hotkeys {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![("Run them when the key goes up", &mut self.when_released)]
    }
}

#[events]
impl Events for Hotkeys {
    fn key_pressed(&mut self, press: &mut KeyPress) {
        if matches!(press.key, Key::Ctrl | Key::Alt | Key::Shift) {
            return;
        }
        let Some(shortcut) = press.shortcut() else {
            return;
        };
        if let Some(at) = self.waiting.take() {
            press.cancel();
            if press.key != Key::Escape {
                self.assign(at, shortcut);
            }
        } else if let Some(line) = self.line_of(shortcut).map(str::to_owned) {
            press.cancel();
            if self.when_released {
                self.held = Some((press.key, line));
            } else {
                Chat.run(line);
            }
        }
    }

    fn key_released(&mut self, release: &KeyRelease) {
        if let Some((_, line)) = self.held.take_if(|(key, _)| *key == release.key) {
            Chat.run(line);
        }
    }
}

impl Hotkeys {
    fn line_of(&self, shortcut: Shortcut) -> Option<&str> {
        let hotkey = self
            .hotkeys
            .iter()
            .find(|hotkey| hotkey.shortcut == Some(shortcut))?;
        Some(hotkey.line.trim()).filter(|line| !line.is_empty())
    }

    /// Gives a key to one of them and takes it from the one that had it.
    fn assign(&mut self, at: usize, shortcut: Shortcut) {
        for (index, hotkey) in self.hotkeys.iter_mut().enumerate() {
            if index == at {
                hotkey.shortcut = Some(shortcut);
            } else if hotkey.shortcut == Some(shortcut) {
                hotkey.shortcut = None;
            }
        }
    }

    fn set_function_key(&mut self, key: Key, line: String) -> bool {
        let shortcut = Shortcut::new(key);
        if line.trim().is_empty() {
            if let Some(hotkey) = self
                .hotkeys
                .iter_mut()
                .find(|hotkey| hotkey.shortcut == Some(shortcut))
            {
                hotkey.shortcut = None;
                hotkey.line.clear();
            }
            return false;
        }

        let at = self
            .hotkeys
            .iter()
            .position(|hotkey| hotkey.shortcut == Some(shortcut))
            .or_else(|| {
                self.hotkeys
                    .iter()
                    .position(|hotkey| hotkey.shortcut.is_none() && hotkey.line.trim().is_empty())
            })
            .unwrap_or_else(|| {
                self.hotkeys.push(Hotkey::default());
                self.hotkeys.len() - 1
            });
        self.hotkeys[at].line = line;
        self.assign(at, shortcut);
        true
    }

    fn set_function_key_with_notice(&mut self, key: Key, line: String) {
        let is_set = self.set_function_key(key, line);
        Chat.notice(if is_set {
            "Hotkey ready!"
        } else {
            "Hotkey cleaned!"
        });
    }

    fn clear_assignments(&mut self) {
        for hotkey in &mut self.hotkeys {
            hotkey.shortcut = None;
        }
        self.waiting = None;
        self.held = None;
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        ui.text("Click a key to change it. What you write next to it is said in the room, or done if it is a command such as :roomlight 200.").small();
        let mut removed = None;
        for (at, hotkey) in self.hotkeys.iter_mut().enumerate() {
            ui.row(|ui| {
                let label = match hotkey.shortcut {
                    _ if self.waiting == Some(at) => "Press a key…".to_owned(),
                    Some(shortcut) => shortcut.to_string(),
                    None => "Choose a key".to_owned(),
                };
                if ui.button(label).clicked() {
                    self.waiting = Some(at);
                }
                ui.input("", &mut hotkey.line)
                    .placeholder("A phrase or a command");
                if ui.button("Remove").clicked() {
                    removed = Some(at);
                }
            });
        }
        if let Some(at) = removed {
            self.hotkeys.remove(at);
            self.waiting = None;
        }
        if ui.button("Add a key").clicked() {
            self.hotkeys.push(Hotkey::default());
            self.waiting = Some(self.hotkeys.len() - 1);
        }
        if ui
            .button("Clear all key assignments")
            .confirm("Clear every assigned key?")
            .clicked()
        {
            self.clear_assignments();
        }
        ui.toggle("Run them when the key goes up", &mut self.when_released);
    }
}

#[actions]
impl Hotkeys {
    /// Assigns a phrase or command to F1, or clears F1 without one.
    #[command("f1")]
    fn function_one(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F1, line);
    }

    /// Assigns a phrase or command to F2, or clears F2 without one.
    #[command("f2")]
    fn function_two(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F2, line);
    }

    /// Assigns a phrase or command to F3, or clears F3 without one.
    #[command("f3")]
    fn function_three(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F3, line);
    }

    /// Assigns a phrase or command to F4, or clears F4 without one.
    #[command("f4")]
    fn function_four(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F4, line);
    }

    /// Assigns a phrase or command to F5, or clears F5 without one.
    #[command("f5")]
    fn function_five(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F5, line);
    }

    /// Assigns a phrase or command to F6, or clears F6 without one.
    #[command("f6")]
    fn function_six(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F6, line);
    }

    /// Assigns a phrase or command to F7, or clears F7 without one.
    #[command("f7")]
    fn function_seven(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F7, line);
    }

    /// Assigns a phrase or command to F8, or clears F8 without one.
    #[command("f8")]
    fn function_eight(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F8, line);
    }

    /// Assigns a phrase or command to F9, or clears F9 without one.
    #[command("f9")]
    fn function_nine(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F9, line);
    }

    /// Assigns a phrase or command to F10, or clears F10 without one.
    #[command("f10")]
    fn function_ten(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F10, line);
    }

    /// Assigns a phrase or command to F11, or clears F11 without one.
    #[command("f11")]
    fn function_eleven(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F11, line);
    }

    /// Assigns a phrase or command to F12, or clears F12 without one.
    #[command("f12")]
    fn function_twelve(&mut self, line: String) {
        self.set_function_key_with_notice(Key::F12, line);
    }

    /// Clears every assigned key while keeping the phrases.
    #[command("hkclear")]
    fn clear_all_assignments(&mut self) {
        self.clear_assignments();
        Chat.notice("All key assignments cleared");
    }

    /// Toggles whether assigned keys run when pressed or when released.
    #[command("hkmode")]
    fn toggle_mode(&mut self) {
        switch("Run them when the key goes up", &mut self.when_released);
        self.held = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hotkey(key: Key, line: &str) -> Hotkey {
        Hotkey {
            shortcut: Some(Shortcut::new(key)),
            line: line.into(),
        }
    }

    #[test]
    fn a_key_has_only_one_line() {
        let mut keys = Hotkeys {
            hotkeys: vec![hotkey(Key::F2, ":roomlight 40"), hotkey(Key::F3, "hello")],
            ..Hotkeys::default()
        };
        keys.assign(1, Shortcut::new(Key::F2));
        assert_eq!(
            (
                keys.line_of(Shortcut::new(Key::F2)),
                keys.hotkeys[0].shortcut
            ),
            (Some("hello"), None)
        );
        keys.hotkeys[1].line = "  ".into();
        assert_eq!(keys.line_of(Shortcut::new(Key::F2)), None);
    }

    #[test]
    fn the_next_key_is_the_one_it_was_waiting_for() {
        let mut keys = Hotkeys {
            hotkeys: vec![hotkey(Key::F2, "hello")],
            waiting: Some(0),
            ..Hotkeys::default()
        };
        let held = Held {
            ctrl: true,
            ..Held::default()
        };
        let mut press = KeyPress::new(Key::Ctrl, Held::default());
        keys.key_pressed(&mut press);
        assert!(!press.is_cancelled());
        press = KeyPress::new(Key::B, held);
        keys.key_pressed(&mut press);
        assert!(press.is_cancelled());
        assert_eq!(
            keys.hotkeys[0].shortcut,
            Some(Shortcut::with(Modifier::Ctrl, Key::B))
        );
    }

    #[test]
    fn function_keys_can_be_set_cleared_and_reassigned() {
        let mut keys = Hotkeys::default();
        keys.set_function_key(Key::F1, "hello".into());
        assert_eq!(keys.line_of(Shortcut::new(Key::F1)), Some("hello"));
        keys.set_function_key(Key::F1, "goodbye".into());
        assert_eq!(keys.hotkeys.len(), 1);
        assert_eq!(keys.line_of(Shortcut::new(Key::F1)), Some("goodbye"));
        keys.set_function_key(Key::F1, String::new());
        assert_eq!(keys.line_of(Shortcut::new(Key::F1)), None);
        assert!(keys.hotkeys[0].line.is_empty());
    }

    #[test]
    fn clearing_assignments_keeps_the_lines_but_drops_active_state() {
        let mut keys = Hotkeys {
            hotkeys: vec![hotkey(Key::F2, "hello")],
            waiting: Some(0),
            held: Some((Key::F2, "hello".into())),
            ..Hotkeys::default()
        };
        keys.clear_assignments();
        assert_eq!(
            (
                keys.hotkeys[0].shortcut,
                keys.hotkeys[0].line.as_str(),
                keys.waiting,
                keys.held,
            ),
            (None, "hello", None, None)
        );
    }
}
