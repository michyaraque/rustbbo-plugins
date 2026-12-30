use plugins::prelude::*;

const LONGEST_NAME: usize = 100;
const LONGEST_TEXT: usize = 1_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
pub enum Kind {
    #[default]
    Say,
    Shout,
    Whisper,
    Bot,
    Pet,
    Arrived,
    Left,
    Test,
}

impl Kind {
    pub fn color(self) -> u32 {
        match self {
            Kind::Say => 0x2ECC71,
            Kind::Shout => 0xF39C12,
            Kind::Whisper => 0x9B59B6,
            Kind::Bot | Kind::Pet => 0x95A5A6,
            Kind::Arrived => 0x3498DB,
            Kind::Left => 0xE74C3C,
            Kind::Test => 0x5865F2,
        }
    }

    pub fn tag(self) -> Option<&'static str> {
        match self {
            Kind::Say | Kind::Test => None,
            Kind::Shout => Some("Shout"),
            Kind::Whisper => Some("Whisper"),
            Kind::Bot => Some("Bot"),
            Kind::Pet => Some("Pet"),
            Kind::Arrived => Some("Join"),
            Kind::Left => Some("Leave"),
        }
    }

    pub fn is_arrival(self) -> bool {
        matches!(self, Kind::Arrived | Kind::Left)
    }
}

#[saved]
#[derive(Eq)]
pub struct Entry {
    pub at: i64,
    pub kind: Kind,
    pub who: String,
    pub to: String,
    pub text: String,
    pub room: String,
    pub look: Look,
}

impl Entry {
    pub fn new(at: i64, kind: Kind, who: &str, text: &str) -> Self {
        Self { at, kind, who: clipped(who, LONGEST_NAME), text: clipped(text, LONGEST_TEXT), ..Self::default() }
    }

    pub fn to(mut self, name: &str) -> Self {
        self.to = clipped(name, LONGEST_NAME);
        self
    }

    pub fn room(mut self, room: &str) -> Self {
        self.room = clipped(room, LONGEST_NAME);
        self
    }

    pub fn look(mut self, look: Option<Look>) -> Self {
        self.look = look.unwrap_or_default();
        self
    }

    pub fn author(&self) -> String {
        let speakers = if self.to.is_empty() { self.who.clone() } else { format!("{} → {}", self.who, self.to) };
        match self.kind.tag() {
            Some(tag) => format!("[{}] {speakers}", Hotel.translate(tag)),
            None => speakers,
        }
    }

    pub fn line(&self) -> String {
        format!("<t:{}:T> **{}**: {}", self.at, escaped(&self.author()), escaped(&self.text))
    }
}

pub fn clipped(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

pub fn escaped(text: &str) -> String {
    let mut safe = String::with_capacity(text.len());
    for character in text.chars() {
        if matches!(character, '\\' | '*' | '_' | '~' | '`' | '|' | '>' | '#' | '[' | ']' | '<' | '-') {
            safe.push('\\');
        }
        safe.push(character);
    }
    safe
}
