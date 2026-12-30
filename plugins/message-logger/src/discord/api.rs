use plugins::prelude::*;
use plugins::serde::{Deserialize, Serialize};

use crate::message::Message;

pub const API: &str = "https://discord.com/api/v10";
pub const PORTAL: &str = "https://discord.com/developers/applications";
pub const CATEGORY_NAME: &str = "Message Logger";
pub const TEXT: u8 = 0;
pub const CATEGORY: u8 = 4;
const PERMISSIONS: u64 = (1 << 4) | (1 << 6) | (1 << 10) | (1 << 11) | (1 << 13) | (1 << 14) | (1 << 16);
const AGENT: &str = concat!("DiscordBot (https://github.com/michyaraque/rustbbo-plugins, ", env!("CARGO_PKG_VERSION"), ")");
const LONGEST_CHANNEL_NAME: usize = 100;
const TARGET: &str = "target:";
const VIEW_CHANNEL: u64 = 1 << 10;
const OWNER_ALLOWS: u64 = VIEW_CHANNEL | (1 << 11) | (1 << 16);
const BOT_ALLOWS: u64 = (1 << 6) | VIEW_CHANNEL | (1 << 11) | (1 << 13) | (1 << 14) | (1 << 16);
const ROLE: u8 = 0;
const MEMBER: u8 = 1;
const ACCEPTED: u8 = 2;
const TRUSTED_ROLES: [&str; 2] = ["admin", "developer"];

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
    pub membership_state: u8,
    pub role: String,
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
        let Some(team) = &self.team else { return Some(self.owner.id.clone()).filter(|id| !id.is_empty()).into_iter().collect() };
        let trusted = |member: &&Member| member.membership_state == ACCEPTED && TRUSTED_ROLES.contains(&member.role.as_str());
        team.members.iter().filter(trusted).map(|member| member.user.id.clone()).filter(|id| !id.is_empty()).collect()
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
        let at = topic.rfind(TARGET)?;
        let target = topic[at + TARGET.len()..].trim();
        (!target.is_empty()).then(|| target.to_owned())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(crate = "plugins::serde", default)]
pub struct Posted {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: u8,
    pub author: User,
    pub content: String,
    pub webhook_id: Option<String>,
    pub attachments: Vec<Attachment>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(crate = "plugins::serde", default)]
pub struct Attachment {
    pub id: String,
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
    permission_overwrites: Vec<Overwrite>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(crate = "plugins::serde")]
pub struct Overwrite {
    id: String,
    #[serde(rename = "type")]
    kind: u8,
    allow: String,
    deny: String,
}

pub fn private(guild: &str, bot: &str, owners: &[String]) -> Vec<Overwrite> {
    let member = |id: &str, allow: u64| Overwrite { id: id.to_owned(), kind: MEMBER, allow: allow.to_string(), deny: "0".to_owned() };
    let everyone = Overwrite { id: guild.to_owned(), kind: ROLE, allow: "0".to_owned(), deny: VIEW_CHANNEL.to_string() };
    let people = owners.iter().filter(|owner| !owner.is_empty() && *owner != bot).map(|owner| member(owner, OWNER_ALLOWS));
    std::iter::once(everyone).chain((!bot.is_empty()).then(|| member(bot, BOT_ALLOWS))).chain(people).collect()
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

pub fn bot_user() -> Request {
    with_bot(Request::get(format!("{API}/users/@me")))
}

pub fn new_category(guild: &str, name: &str, private: &[Overwrite]) -> Request {
    let channel = NewChannel { name, kind: CATEGORY, parent_id: None, topic: None, permission_overwrites: private.to_vec() };
    with_bot(Request::post(format!("{API}/guilds/{guild}/channels")).json(&channel))
}

pub fn new_channel(guild: &str, category: &str, name: &str, topic: &str, private: &[Overwrite]) -> Request {
    let channel = NewChannel { name, kind: TEXT, parent_id: Some(category), topic: Some(topic), permission_overwrites: private.to_vec() };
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

pub const SENT: &str = "%E2%9C%85";
pub const UNSENT: &str = "%E2%9D%8C";

pub fn react(channel: &str, message: &str, emoji: &str) -> Request {
    with_bot(Request::put(format!("{API}/channels/{channel}/messages/{message}/reactions/{emoji}/@me")))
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
    let about = Hotel.translate(format!("Whispers of {me} and {other}. Write here to whisper to them."));
    format!("{about} {TARGET}{other}")
}

pub fn is_later(id: &str, than: &str) -> bool {
    (id.len(), id) > (than.len(), than)
}
