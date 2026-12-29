use plugins::prelude::*;
use plugins::serde::{Deserialize, Serialize};

use crate::message::Message;

pub const API: &str = "https://discord.com/api/v10";
pub const PORTAL: &str = "https://discord.com/developers/applications";
pub const CATEGORY_NAME: &str = "Message Logger";
pub const TEXT: u8 = 0;
pub const CATEGORY: u8 = 4;
const PERMISSIONS: u64 = (1 << 4) | (1 << 6) | (1 << 10) | (1 << 11) | (1 << 13) | (1 << 14) | (1 << 16);
const AGENT: &str = "DiscordBot (https://github.com/michyaraque/rustbbo-plugins, 1.1)";
const LONGEST_CHANNEL_NAME: usize = 100;
const TARGET: &str = "target:";

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(crate = "plugins::serde", default)]
pub struct User {
    pub id: String,
    pub bot: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(crate = "plugins::serde", default)]
pub struct Member {
    pub user: User,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(crate = "plugins::serde", default)]
pub struct Team {
    pub members: Vec<Member>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(crate = "plugins::serde", default)]
pub struct Application {
    pub id: String,
    pub name: String,
    pub owner: User,
    pub team: Option<Team>,
}

impl Application {
    pub fn owners(&self) -> Vec<String> {
        let team = self.team.iter().flat_map(|team| team.members.iter().map(|member| member.user.id.clone()));
        std::iter::once(self.owner.id.clone()).chain(team).filter(|id| !id.is_empty()).collect()
    }

    pub fn invite(&self) -> String {
        format!("https://discord.com/oauth2/authorize?client_id={}&scope=bot&permissions={PERMISSIONS}", self.id)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(crate = "plugins::serde", default)]
pub struct Guild {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(crate = "plugins::serde", default)]
pub struct Channel {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: u8,
    pub name: String,
    pub parent_id: Option<String>,
    pub topic: Option<String>,
    pub last_message_id: Option<String>,
}

impl Channel {
    pub fn target(&self) -> Option<String> {
        let topic = self.topic.as_deref()?;
        let at = topic.find(TARGET)?;
        let target = topic[at + TARGET.len()..].trim();
        (!target.is_empty()).then(|| target.to_owned())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(crate = "plugins::serde", default)]
pub struct Posted {
    pub id: String,
    pub author: User,
    pub content: String,
    pub webhook_id: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(crate = "plugins::serde")]
struct NewChannel<'a> {
    name: &'a str,
    #[serde(rename = "type")]
    kind: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    parent_id: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    topic: Option<&'a str>,
}

fn with_bot(request: Request) -> Request {
    request.header("User-Agent", AGENT)
}

pub fn signed(request: Request, token: &str) -> Request {
    request.header("Authorization", format!("Bot {token}"))
}

pub fn me() -> Request {
    with_bot(Request::get(format!("{API}/oauth2/applications/@me")))
}

pub fn guilds() -> Request {
    with_bot(Request::get(format!("{API}/users/@me/guilds")))
}

pub fn channels(guild: &str) -> Request {
    with_bot(Request::get(format!("{API}/guilds/{guild}/channels")))
}

pub fn category_name(me: &str, hotel: &str) -> String {
    format!("{CATEGORY_NAME} · {me} ({hotel})").chars().take(LONGEST_CHANNEL_NAME).collect()
}

pub fn new_category(guild: &str, name: &str) -> Request {
    let channel = NewChannel { name, kind: CATEGORY, parent_id: None, topic: None };
    with_bot(Request::post(format!("{API}/guilds/{guild}/channels")).json(&channel))
}

pub fn new_channel(guild: &str, category: &str, name: &str, topic: &str) -> Request {
    let channel = NewChannel { name, kind: TEXT, parent_id: Some(category), topic: Some(topic) };
    with_bot(Request::post(format!("{API}/guilds/{guild}/channels")).json(&channel))
}

pub fn post(channel: &str, message: &Message) -> Request {
    with_bot(Request::post(format!("{API}/channels/{channel}/messages")).json(message))
}

pub fn read(channel: &str, after: &str) -> Request {
    with_bot(Request::get(format!("{API}/channels/{channel}/messages")).query("after", after).query("limit", 50))
}

pub fn latest(channel: &str) -> Request {
    with_bot(Request::get(format!("{API}/channels/{channel}/messages")).query("limit", 1))
}

pub fn remove(channel: &str, message: &str) -> Request {
    with_bot(Request::delete(format!("{API}/channels/{channel}/messages/{message}")).header("X-Audit-Log-Reason", "Sent to the hotel"))
}

pub fn react(channel: &str, message: &str) -> Request {
    with_bot(Request::put(format!("{API}/channels/{channel}/messages/{message}/reactions/%E2%9C%85/@me")))
}

pub fn to_webhook(address: &str, message: &Message) -> Request {
    Request::post(address).json(message)
}

pub fn plain(name: &str) -> String {
    let mut plain = String::new();
    for letter in name.to_lowercase().chars().filter(|letter| *letter != '.') {
        let letter = if letter.is_ascii_alphanumeric() { letter } else { '-' };
        if !(letter == '-' && plain.ends_with('-')) {
            plain.push(letter);
        }
    }
    let plain = plain.trim_matches('-');
    if plain.is_empty() { "unknown".to_owned() } else { plain.to_owned() }
}

pub fn hotel_code(hotel: Option<HotelName>) -> &'static str {
    match hotel {
        Some(HotelName::ComBr) => "br",
        Some(HotelName::ComTr) => "tr",
        Some(HotelName::Es) => "es",
        Some(HotelName::De) => "de",
        Some(HotelName::Fr) => "fr",
        Some(HotelName::It) => "it",
        Some(HotelName::Nl) => "nl",
        Some(HotelName::Fi) => "fi",
        _ => "us",
    }
}

pub fn person_channel(me: &str, other: &str, hotel: &str) -> String {
    let name = format!("{}-{}-{hotel}", plain(me), plain(other));
    name.chars().take(LONGEST_CHANNEL_NAME).collect()
}

pub fn logs_channel(me: &str, hotel: &str) -> String {
    format!("logs-{}-{hotel}", plain(me)).chars().take(LONGEST_CHANNEL_NAME).collect()
}

pub fn person_topic(me: &str, other: &str) -> String {
    format!("Whispers of {me} and {other}. Write here to whisper to them. {TARGET}{other}")
}

pub fn is_later(id: &str, than: &str) -> bool {
    (id.len(), id) > (than.len(), than)
}
