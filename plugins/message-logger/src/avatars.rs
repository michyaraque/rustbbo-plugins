use plugins::prelude::*;

use crate::entry::{Entry, Kind};
use crate::{Method, Route};

const FILE: &str = "avatars.json";

#[saved]
#[derive(Eq)]
pub struct Avatar {
    pub name: String,
    pub hotel: String,
    pub route: Route,
    #[default(true)]
    pub logs_chat: bool,
    #[default(true)]
    pub logs_shouts: bool,
    #[default(true)]
    pub logs_whispers: bool,
    pub logs_bots: bool,
    #[default(true)]
    pub logs_arrivals: bool,
    pub method: Method,
    pub guild: String,
    pub guild_name: String,
    pub category: String,
    pub logs_channel: String,
    pub webhook: String,
    pub token: String,
}

pub fn is_named(name: &str, other: &str) -> bool {
    name.eq_ignore_ascii_case(other)
}

pub fn load() -> Vec<Avatar> {
    Storage.load(FILE).unwrap_or_default()
}

pub fn save(avatars: &[Avatar]) {
    Storage.save(FILE, avatars);
}

impl Avatar {
    pub fn is(&self, name: &str, hotel: &str) -> bool {
        is_named(&self.name, name) && (self.hotel.is_empty() || self.hotel == hotel)
    }
}

pub fn shown(avatar: &Avatar, hotel: &str) -> String {
    if avatar.hotel.is_empty() || avatar.hotel == hotel { avatar.name.clone() } else { format!("{} ({})", avatar.name, avatar.hotel) }
}

pub fn find<'a>(avatars: &'a [Avatar], name: &str, hotel: &str) -> Option<&'a Avatar> {
    avatars.iter().find(|avatar| avatar.is(name, hotel))
}

pub fn put(avatars: &mut Vec<Avatar>, avatar: Avatar) {
    match avatars.iter_mut().find(|known| known.is(&avatar.name, &avatar.hotel)) {
        Some(known) => *known = avatar,
        None => avatars.push(avatar),
    }
}

pub fn add(avatars: &mut Vec<Avatar>, typed: &str, like: &Avatar) -> bool {
    let name = typed.trim();
    let is_new = !name.is_empty() && find(avatars, name, &like.hotel).is_none();
    if is_new {
        avatars.push(Avatar { name: name.to_owned(), category: String::new(), logs_channel: String::new(), ..like.clone() });
    }
    is_new
}

fn place(avatar: &Avatar) -> Option<&str> {
    let place = match avatar.method {
        Method::Webhook => &avatar.webhook,
        Method::Bot => &avatar.guild,
        Method::Nothing => return None,
    };
    Some(place.as_str()).filter(|place| !place.is_empty())
}

impl Avatar {
    fn keeps(&self, kind: Kind) -> bool {
        match kind {
            Kind::Say => self.logs_chat,
            Kind::Shout => self.logs_shouts,
            Kind::Whisper => self.logs_whispers,
            Kind::Bot | Kind::Pet => self.logs_bots,
            Kind::Arrived | Kind::Left => self.logs_arrivals,
            Kind::Test => true,
        }
    }
}

pub fn forget_keys(avatars: &mut [Avatar], token: &str, webhook: &str) {
    for avatar in avatars {
        if !token.is_empty() && avatar.token == token {
            avatar.token.clear();
            if avatar.method == Method::Bot {
                avatar.method = Method::Nothing;
            }
        }
        if !webhook.is_empty() && avatar.webhook == webhook {
            avatar.webhook.clear();
            if avatar.method == Method::Webhook {
                avatar.method = Method::Nothing;
            }
        }
    }
}

pub fn sends(avatars: &[Avatar], me: &Avatar, in_the_room: &[String], entry: &Entry) -> bool {
    if entry.kind == Kind::Test {
        return true;
    }
    let Some(at) = avatars.iter().position(|avatar| avatar.is(&me.name, &me.hotel)) else { return true };
    let shares =
        |other: &&Avatar| other.route.reaches_discord() && other.keeps(entry.kind) && place(other).is_some() && place(other) == place(me);
    let first: Vec<&str> = avatars[..at].iter().filter(shares).map(|avatar| avatar.name.as_str()).collect();
    let is_first = |name: &str| first.iter().any(|known| is_named(known, name));
    if !in_the_room.iter().any(|name| is_first(name)) {
        return true;
    }
    match entry.kind {
        Kind::Arrived | Kind::Left => is_first(&entry.who),
        Kind::Whisper => !is_first(&entry.who) && !is_first(&entry.to),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Avatar {
        Avatar { name: name.to_owned(), method: Method::Webhook, webhook: "hook-a".to_owned(), ..Avatar::default() }
    }

    fn avatars() -> Vec<Avatar> {
        ["Pip", "Ann", "Bob"].into_iter().map(named).collect()
    }

    #[test]
    fn each_avatar_is_kept_once_and_a_new_one_starts_like_another() {
        let mut avatars = avatars();
        put(&mut avatars, Avatar { route: Route::OnlyLogs, ..named("pip") });
        let like = avatars[0].clone();
        assert!(!add(&mut avatars, " ANN ", &named("x")) && add(&mut avatars, "Zoe", &like));
        let names: Vec<&str> = avatars.iter().map(|avatar| avatar.name.as_str()).collect();
        assert_eq!(names, ["pip", "Ann", "Bob", "Zoe"]);
        assert_eq!((avatars[3].route, avatars[3].webhook.as_str()), (Route::OnlyLogs, "hook-a"));
    }

    #[test]
    fn in_the_room_of_the_first_avatar_the_others_only_send_their_own_whispers() {
        let avatars = avatars();
        let here = ["Kim".to_owned(), "pip".to_owned(), "Ann".to_owned()];
        let said = Entry::new(0, Kind::Say, "Kim", "hello");
        let whispered = Entry::new(0, Kind::Whisper, "Kim", "psst").to("Ann");
        let between_them = Entry::new(0, Kind::Whisper, "Pip", "hi me").to("Ann");
        assert!(sends(&avatars, &avatars[0], &here, &said), "the first sends what is said in the room");
        assert!(!sends(&avatars, &avatars[1], &here, &said));
        assert!(sends(&avatars, &avatars[1], &here, &whispered));
        assert!(!sends(&avatars, &avatars[1], &here, &between_them), "the first sends what it whispers itself");
        assert!(sends(&avatars, &avatars[1], &["Kim".to_owned()], &said), "alone in a room it sends everything");
        assert!(sends(&avatars, &named("Zoe"), &here, &said), "an avatar that is not on the list sends everything");
    }

    #[test]
    fn only_avatars_that_send_to_the_same_discord_hold_back() {
        let mut avatars = avatars();
        let here = ["Pip".to_owned(), "Ann".to_owned()];
        let said = Entry::new(0, Kind::Say, "Kim", "hello");
        avatars[0].webhook = "hook-b".to_owned();
        assert!(sends(&avatars, &avatars[1], &here, &said), "another webhook is another channel");
        avatars[0] = Avatar { route: Route::Nowhere, ..named("Pip") };
        assert!(sends(&avatars, &avatars[1], &here, &said), "an avatar that is off does not count as the first");
        avatars[0] = Avatar { logs_chat: false, ..named("Pip") };
        assert!(sends(&avatars, &avatars[1], &here, &said), "the first does not keep the chat, so it does not send it");
        let arrived = Entry::new(0, Kind::Arrived, "Pip", "entered the room");
        assert!(sends(&avatars, &avatars[1], &here, &arrived), "the first never logs itself coming in");
        assert!(!sends(&avatars, &avatars[1], &here, &Entry::new(0, Kind::Arrived, "Kim", "entered the room")));
        avatars[0] = Avatar { method: Method::Bot, guild: "1".to_owned(), ..named("Pip") };
        avatars[1] = Avatar { method: Method::Bot, guild: "1".to_owned(), ..named("Ann") };
        assert!(!sends(&avatars, &avatars[1], &here, &said), "a bot in the same server");
        avatars[1].guild = "2".to_owned();
        assert!(sends(&avatars, &avatars[1], &here, &said), "a bot in another server");
    }
}
