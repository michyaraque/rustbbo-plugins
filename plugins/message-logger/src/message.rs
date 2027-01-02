use plugins::serde::Serialize;

use crate::avatar;
use crate::entry::{Entry, escaped};
use crate::time;

pub const MOST_EMBEDS: usize = 10;
pub const SUPPRESS_NOTIFICATIONS: u32 = 1 << 12;
const MOST_CHARACTERS: usize = 5_800;
const COMPACT_EMBED_CHARACTERS: usize = 1_900;
const COMPACT_COLOR: u32 = 0x4F545C;
const REFUSAL_COLOR: u32 = 0xED4245;

#[derive(Debug, Serialize)]
#[serde(crate = "plugins::serde")]
pub struct Message {
    pub embeds: Vec<Embed>,
    pub allowed_mentions: NoMentions,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_reference: Option<Reference>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flags: Option<u32>,
}

#[derive(Debug, Default, Serialize)]
#[serde(crate = "plugins::serde")]
pub struct NoMentions {
    pub parse: [&'static str; 0],
}

#[derive(Debug, Serialize)]
#[serde(crate = "plugins::serde")]
pub struct Reference {
    pub message_id: String,
    pub fail_if_not_exists: bool,
}

impl Message {
    pub fn of(embeds: Vec<Embed>, is_silent: bool) -> Self {
        let flags = is_silent.then_some(SUPPRESS_NOTIFICATIONS);
        Self { embeds, allowed_mentions: NoMentions::default(), message_reference: None, flags }
    }

    pub fn answer(message_id: &str, why: String) -> Self {
        let reference = Reference { message_id: message_id.to_owned(), fail_if_not_exists: false };
        let refusal = Embed { author: None, description: escaped(&why), color: REFUSAL_COLOR, footer: None, timestamp: None };
        Self { message_reference: Some(reference), ..Self::of(vec![refusal], false) }
    }
}

#[derive(Debug, Serialize)]
#[serde(crate = "plugins::serde")]
pub struct Embed {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<Author>,
    pub description: String,
    pub color: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footer: Option<Footer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timestamp: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(crate = "plugins::serde")]
pub struct Author {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(crate = "plugins::serde")]
pub struct Footer {
    pub text: String,
}

impl Embed {
    fn of(entry: &Entry, imager: &str) -> Self {
        Self {
            author: Some(Author { name: entry.author(), icon_url: avatar::head_of(imager, &entry.look) }),
            description: escaped(&entry.text),
            color: entry.kind.color(),
            footer: (!entry.room.is_empty()).then(|| Footer { text: entry.room.clone() }),
            timestamp: Some(time::iso(entry.at)),
        }
    }

    fn compact(description: String) -> Self {
        Self { author: None, description, color: COMPACT_COLOR, footer: None, timestamp: None }
    }

    fn characters(&self) -> usize {
        let author = self.author.as_ref().map_or(0, |author| author.name.chars().count());
        let footer = self.footer.as_ref().map_or(0, |footer| footer.text.chars().count());
        author + footer + self.description.chars().count()
    }
}

pub fn one_embed_each(entries: &[Entry], imager: &str) -> Vec<Embed> {
    let mut embeds = Vec::new();
    let mut characters = 0;
    for entry in entries.iter().take(MOST_EMBEDS) {
        let embed = Embed::of(entry, imager);
        characters += embed.characters();
        if !embeds.is_empty() && characters > MOST_CHARACTERS {
            break;
        }
        embeds.push(embed);
    }
    embeds
}

pub fn lines_together(entries: &[Entry]) -> (Vec<Embed>, usize) {
    let mut embeds = Vec::new();
    let mut description = String::new();
    let (mut characters, mut characters_in_embed, mut taken) = (0, 0, 0);
    for entry in entries {
        let line = entry.line();
        let length = line.chars().count() + 1;
        if taken > 0 && characters + length > MOST_CHARACTERS {
            break;
        }
        if !description.is_empty() && characters_in_embed + length > COMPACT_EMBED_CHARACTERS {
            embeds.push(Embed::compact(std::mem::take(&mut description)));
            characters_in_embed = 0;
        }
        if !description.is_empty() {
            description.push('\n');
        }
        description.push_str(&line);
        characters += length;
        characters_in_embed += length;
        taken += 1;
    }
    if !description.is_empty() {
        embeds.push(Embed::compact(description));
    }
    (embeds, taken)
}
