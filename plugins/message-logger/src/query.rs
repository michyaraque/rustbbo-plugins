use plugins::prelude::*;

use crate::entry::{Entry, Kind};
use crate::journal::Chunk;
use crate::time::{LocalTime, day_of_text};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
pub enum Shown {
    #[default]
    #[label("Everything")]
    Everything,
    Chat,
    Shouts,
    Whispers,
    #[label("Bots and pets")]
    BotsAndPets,
    #[label("Enters and leaves")]
    Arrivals,
}

impl Shown {
    fn contains(self, kind: Kind) -> bool {
        match self {
            Shown::Everything => kind != Kind::Test,
            Shown::Chat => kind == Kind::Say,
            Shown::Shouts => kind == Kind::Shout,
            Shown::Whispers => kind == Kind::Whisper,
            Shown::BotsAndPets => matches!(kind, Kind::Bot | Kind::Pet),
            Shown::Arrivals => kind.is_arrival(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    pub people: Vec<String>,
    pub only_between_them: bool,
    pub shown: Shown,
    pub room: Option<String>,
    pub days: Option<(i64, i64)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prepared {
    words: Vec<String>,
    excluded: Vec<String>,
    with: Vec<String>,
    from: Vec<String>,
    to: Vec<String>,
    only_between_them: bool,
    shown: Shown,
    kinds: Vec<Kind>,
    room: Option<String>,
    room_part: Vec<String>,
    days: Option<(i64, i64)>,
}

fn tokens(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current = String::new();
    let mut is_quoted = false;
    for character in text.chars() {
        match character {
            '"' => is_quoted = !is_quoted,
            _ if character.is_whitespace() && !is_quoted => {
                if !current.is_empty() {
                    found.push(std::mem::take(&mut current));
                }
            }
            _ => current.push(character),
        }
    }
    if !current.is_empty() {
        found.push(current);
    }
    found
}

fn kind_named(name: &str) -> Vec<Kind> {
    match name {
        "chat" | "say" => vec![Kind::Say],
        "shout" | "shouts" => vec![Kind::Shout],
        "whisper" | "whispers" => vec![Kind::Whisper],
        "bot" | "bots" => vec![Kind::Bot],
        "pet" | "pets" => vec![Kind::Pet],
        "join" | "enter" | "enters" => vec![Kind::Arrived],
        "leave" | "leaves" => vec![Kind::Left],
        _ => Vec::new(),
    }
}

fn day_named(text: &str, local: &LocalTime) -> Option<i64> {
    match text {
        "today" => Some(local.today),
        "yesterday" => Some(local.today - 1),
        _ => day_of_text(text),
    }
}

fn narrowed(days: Option<(i64, i64)>, from: Option<i64>, to: Option<i64>) -> Option<(i64, i64)> {
    let (low, high) = days.unwrap_or((i64::MIN, i64::MAX));
    let (low, high) = (from.map_or(low, |from| from.max(low)), to.map_or(high, |to| to.min(high)));
    (days.is_some() || from.is_some() || to.is_some()).then_some((low, high))
}

impl Query {
    pub fn prepare(&self, local: &LocalTime) -> Prepared {
        let mut prepared = Prepared {
            with: self.people.iter().map(|person| person.trim().to_lowercase()).filter(|person| !person.is_empty()).collect(),
            only_between_them: self.only_between_them,
            shown: self.shown,
            room: self.room.clone(),
            ..Prepared::default()
        };
        let (mut after, mut before) = (None, None);
        for token in tokens(&self.text.to_lowercase()) {
            let (name, value) = token.split_once(':').unwrap_or_default();
            match name {
                "from" if !value.is_empty() => prepared.from.push(value.to_owned()),
                "to" if !value.is_empty() => prepared.to.push(value.to_owned()),
                "with" if !value.is_empty() => prepared.with.push(value.to_owned()),
                "in" if !value.is_empty() => prepared.room_part.push(value.to_owned()),
                "is" if !kind_named(value).is_empty() => prepared.kinds.extend(kind_named(value)),
                "on" if day_named(value, local).is_some() => (after, before) = (day_named(value, local), day_named(value, local)),
                "after" if day_named(value, local).is_some() => after = day_named(value, local).map(|day| day + 1),
                "before" if day_named(value, local).is_some() => before = day_named(value, local).map(|day| day - 1),
                _ => match token.strip_prefix('-').filter(|word| !word.is_empty()) {
                    Some(word) => prepared.excluded.push(word.to_owned()),
                    None => prepared.words.push(token),
                },
            }
        }
        prepared.days = narrowed(self.days, after, before);
        prepared
    }
}

fn is_named(names: &[String], name: &str) -> bool {
    names.iter().any(|known| known.eq_ignore_ascii_case(name))
}

impl Prepared {
    pub fn has_day(&self, day: i64) -> bool {
        self.days.is_none_or(|(from, to)| (from..=to).contains(&day))
    }

    pub fn may_be_in(&self, chunk: &Chunk) -> bool {
        if !self.has_day(chunk.day) {
            return false;
        }
        if chunk.is_unread {
            return true;
        }
        let names: Vec<&String> = self.with.iter().chain(&self.from).chain(&self.to).collect();
        let is_full = chunk.people.len() >= crate::journal::MOST_NAMES_PER_CHUNK;
        let has_people =
            names.is_empty() || is_full || chunk.people.iter().any(|person| names.iter().any(|name| name.eq_ignore_ascii_case(person)));
        let has_room = self.room.as_ref().is_none_or(|room| chunk.rooms.contains(room))
            && self.room_part.iter().all(|part| chunk.rooms.iter().any(|room| room.to_lowercase().contains(part)));
        has_people && has_room
    }

    fn has_people(&self, entry: &Entry) -> bool {
        let from = self.from.is_empty() || is_named(&self.from, &entry.who);
        let to = self.to.is_empty() || is_named(&self.to, &entry.to);
        let with = if self.with.is_empty() {
            true
        } else if self.only_between_them && self.with.len() > 1 {
            is_named(&self.with, &entry.who) && (entry.to.is_empty() || is_named(&self.with, &entry.to))
        } else {
            is_named(&self.with, &entry.who) || is_named(&self.with, &entry.to)
        };
        from && to && with
    }

    fn has_words(&self, entry: &Entry) -> bool {
        if self.words.is_empty() && self.excluded.is_empty() {
            return true;
        }
        let text = entry.text.to_lowercase();
        self.words.iter().all(|word| text.contains(word.as_str())) && !self.excluded.iter().any(|word| text.contains(word.as_str()))
    }

    pub fn matches(&self, entry: &Entry, local: &LocalTime) -> bool {
        self.shown.contains(entry.kind)
            && (self.kinds.is_empty() || self.kinds.contains(&entry.kind))
            && self.has_day(local.day(entry.at))
            && self.room.as_ref().is_none_or(|room| entry.room == *room)
            && self.room_part.iter().all(|part| entry.room.to_lowercase().contains(part.as_str()))
            && self.has_people(entry)
            && self.has_words(entry)
    }
}
