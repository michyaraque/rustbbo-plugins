use std::collections::{BTreeMap, VecDeque};

use plugins::prelude::*;

use super::api::{self, Application, CATEGORY, Channel, Guild, Overwrite, Posted, TEXT, User};
use super::rest::Rest;
use crate::message::Message;

const ACTIVE_FOR_MS: u64 = 10 * 60 * 1_000;
const ACTIVE_EVERY_MS: u64 = 2_000;
const LIVELY_FOR_MS: u64 = 60_000;
const CALM_EVERY_MS: u64 = 4_000;
const LOGS_EVERY_MS: u64 = 4_000;
const LONGEST_LINE: usize = 100;
const MOST_IN_CATEGORY: usize = 50;
const SHOUT: &str = ":shout ";
const WHISPER: &str = ":w ";
const FULL: &str = "CHANNEL_PARENT_MAX_CHANNELS";
const OVERWRITES: &str = "permission_overwrites";
const UNAUTHORIZED: u16 = 401;
const BAD_REQUEST: u16 = 400;
const TYPED: [u8; 2] = [0, 19];

#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Me,
    BotUser,
    Guilds,
    Channels,
    Category,
    Room,
    Logs,
    Person { name: String, category: String },
    Post(String),
    Latest(String),
    Read(String),
    Remove { channel: String, message: String },
    React { channel: String, message: String },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    NoToken,
    Checking,
    Invite,
    ChooseServer,
    Preparing,
    Ready,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Order {
    Say(String),
    Shout(String),
    Whisper { to: String, text: String },
    Saved,
    ForgetToken,
}

#[derive(Debug, Clone, Default)]
struct Watch {
    id: String,
    after: Option<String>,
    next_at: u64,
    active_until: u64,
    is_reading: bool,
}

impl Watch {
    fn new(id: &str, after: Option<String>) -> Self {
        Self { id: id.to_owned(), after, ..Self::default() }
    }

    fn is_due(&self, now: u64, is_logs: bool) -> bool {
        let is_active = now < self.active_until;
        !self.is_reading && now >= self.next_at && (is_active || is_logs)
    }

    fn every(&self, now: u64, is_logs: bool) -> u64 {
        let since = (now + ACTIVE_FOR_MS).saturating_sub(self.active_until);
        match (now < self.active_until, is_logs) {
            (true, _) if since < LIVELY_FOR_MS => ACTIVE_EVERY_MS,
            (true, _) | (false, false) => CALM_EVERY_MS,
            (false, true) => LOGS_EVERY_MS,
        }
    }

    fn read(&mut self, now: u64, is_logs: bool) -> Job {
        self.is_reading = true;
        self.next_at = now + self.every(now, is_logs);
        match &self.after {
            Some(_) => Job::Read(self.id.clone()),
            None => Job::Latest(self.id.clone()),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    pub guild: String,
    pub guild_name: String,
    pub category: String,
    pub logs: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Room {
    id: String,
    count: usize,
}

#[derive(Default)]
pub struct Bot {
    rest: Rest<Job>,
    pub stage: Stage,
    pub application: Option<Application>,
    pub guilds: Vec<Guild>,
    pub place: Place,
    me: String,
    hotel: String,
    token: String,
    bot_id: String,
    without_owners: bool,
    logs: Option<Watch>,
    rooms: Vec<Room>,
    is_opening_a_room: bool,
    homeless: Vec<String>,
    people: BTreeMap<String, (String, Watch)>,
    waiting: BTreeMap<String, Vec<Message>>,
    told: VecDeque<(String, String)>,
    pub problem: Option<String>,
    pub sent: usize,
}

fn key(name: &str) -> String {
    name.to_lowercase()
}

fn short(text: &str) -> String {
    text.chars().take(LONGEST_LINE).collect()
}

impl Bot {
    pub fn start(&mut self, place: Place, me: &str, hotel: &str, token: &str) {
        self.rest.clear();
        self.place = place;
        self.me = me.to_owned();
        self.hotel = hotel.to_owned();
        self.token = token.to_owned();
        self.problem = None;
        self.stage = Stage::Checking;
        self.push(Job::Me, api::me());
    }

    pub fn stop(&mut self) {
        let (place, mut rest) = (std::mem::take(&mut self.place), std::mem::take(&mut self.rest));
        rest.clear();
        *self = Self { place, rest, ..Self::default() };
    }

    pub fn look_again(&mut self) {
        self.stage = Stage::Checking;
        self.problem = None;
        self.push(Job::Guilds, api::guilds());
    }

    fn push(&mut self, job: Job, request: Request) {
        let is_reading = matches!(job, Job::Read(_) | Job::Latest(_));
        let dropped = if is_reading { self.rest.push_first(job, request) } else { self.rest.push(job, request) };
        if let Some(Job::Read(channel) | Job::Latest(channel)) = dropped
            && let Some(watch) = self.watch_mut(&channel)
        {
            watch.is_reading = false;
        }
    }

    fn private(&self) -> Vec<Overwrite> {
        let owners = self.application.as_ref().map(Application::owners).filter(|_| !self.without_owners).unwrap_or_default();
        api::private(&self.place.guild, &self.bot_id, &owners)
    }

    pub fn delivered(&mut self, refusal: Option<String>, now: u64) {
        let Some((channel, message)) = self.told.pop_front() else { return };
        match refusal {
            None => self.push(Job::Remove { channel: channel.clone(), message: message.clone() }, api::remove(&channel, &message)),
            Some(why) => {
                self.push(Job::React { channel: channel.clone(), message: message.clone() }, api::react(&channel, &message, api::UNSENT));
                self.push(Job::Post(channel.clone()), api::post(&channel, &Message::answer(&message, why)));
            }
        }
        self.rest.send(now, &self.token);
    }

    pub fn logs_lost(&mut self) {
        if self.is_ready() {
            self.prepare();
        }
    }

    pub fn choose(&mut self, guild: &Guild) {
        if guild.id != self.place.guild {
            self.place = Place { guild: guild.id.clone(), guild_name: guild.name.clone(), ..Place::default() };
        }
        self.prepare();
    }

    fn prepare(&mut self) {
        self.stage = Stage::Preparing;
        self.logs = None;
        self.people.clear();
        self.rooms.clear();
        self.homeless.clear();
        self.is_opening_a_room = false;
        self.push(Job::Channels, api::channels(&self.place.guild));
    }

    pub fn is_ready(&self) -> bool {
        self.stage == Stage::Ready
    }

    pub fn is_idle(&self) -> bool {
        self.rest.is_idle() && self.stage != Stage::Ready
    }

    pub fn people(&self) -> usize {
        self.people.len()
    }

    pub fn logs_channel(&self) -> Option<&str> {
        self.logs.as_ref().map(|logs| logs.id.as_str()).filter(|_| self.is_ready())
    }

    pub fn whispered(&mut self, other: &str, message: Message, now: u64) {
        if !self.is_ready() || other.is_empty() {
            return;
        }
        let name = key(other);
        if let Some((_, watch)) = self.people.get_mut(&name) {
            if now >= watch.active_until {
                watch.after = None;
            }
            watch.active_until = now + ACTIVE_FOR_MS;
            let id = watch.id.clone();
            self.push(Job::Post(id.clone()), api::post(&id, &message));
            return;
        }
        let is_making = self.rest.waits_for(|job| matches!(job, Job::Person { name: made, .. } if key(made) == name))
            || self.homeless.iter().any(|made| key(made) == name);
        self.waiting.entry(name).or_default().push(message);
        if !is_making {
            self.make_person(other.to_owned());
        }
    }

    fn make_person(&mut self, other: String) {
        let Some(category) = self.rooms.iter().find(|room| room.count < MOST_IN_CATEGORY).map(|room| room.id.clone()) else {
            if !self.is_opening_a_room {
                self.is_opening_a_room = true;
                self.open_a_room();
            }
            self.homeless.push(other);
            return;
        };
        let channel = api::person_channel(&self.me, &other, &self.hotel);
        let topic = api::person_topic(&self.me, &other);
        let request = api::new_channel(&self.place.guild, &category, &channel, &topic, &self.private());
        self.push(Job::Person { name: other, category }, request);
    }

    fn open_a_room(&mut self) {
        let name = format!("{} {}", api::category_name(&self.me, &self.hotel), self.rooms.len() + 1);
        let request = api::new_category(&self.place.guild, &name, &self.private());
        self.push(Job::Room, request);
    }

    pub fn poll(&mut self, now: u64) {
        if self.is_ready() {
            let logs = self.logs.as_mut().filter(|logs| logs.is_due(now, true)).map(|logs| logs.read(now, true));
            let people = self.people.values_mut().filter(|(_, watch)| watch.is_due(now, false)).map(|(_, watch)| watch.read(now, false));
            let jobs: Vec<Job> = logs.into_iter().chain(people).collect();
            for job in jobs {
                let request = match &job {
                    Job::Read(channel) => api::read(channel, &self.after_of(channel)),
                    Job::Latest(channel) => api::latest(channel),
                    _ => continue,
                };
                self.push(job, request);
            }
        }
        self.rest.send(now, &self.token);
    }

    fn after_of(&self, channel: &str) -> String {
        self.watch(channel).and_then(|watch| watch.after.clone()).unwrap_or_default()
    }

    fn watch(&self, channel: &str) -> Option<&Watch> {
        self.logs.iter().chain(self.people.values().map(|(_, watch)| watch)).find(|watch| watch.id == channel)
    }

    fn watch_mut(&mut self, channel: &str) -> Option<&mut Watch> {
        if self.logs.as_ref().is_some_and(|logs| logs.id == channel) {
            return self.logs.as_mut();
        }
        self.people.values_mut().map(|(_, watch)| watch).find(|watch| watch.id == channel)
    }

    fn fail(&mut self, problem: String, stage: Stage) {
        self.problem = Some(problem);
        self.stage = stage;
    }

    pub fn heard(&mut self, reply: &WebReply, now: u64) -> Vec<Order> {
        let Some(job) = self.rest.heard(reply, now) else {
            return Vec::new();
        };
        let orders = self.answered(job, reply, now);
        self.rest.send(now, &self.token);
        orders
    }

    fn answered(&mut self, job: Job, reply: &WebReply, now: u64) -> Vec<Order> {
        if !reply.is_fine() {
            return self.refused(job, reply);
        }
        match job {
            Job::Me => {
                let Some(application) = reply.json::<Application>().filter(|application| !application.id.is_empty()) else {
                    self.fail(Hotel.translate("Discord answered something unexpected. Try again later."), Stage::NoToken);
                    return Vec::new();
                };
                self.application = Some(application);
                self.push(Job::BotUser, api::bot_user());
            }
            Job::BotUser => {
                self.bot_id = reply.json::<User>().unwrap_or_default().id;
                self.push(Job::Guilds, api::guilds());
            }
            Job::Guilds => {
                self.guilds = reply.json().unwrap_or_default();
                let only = match self.guilds.as_slice() {
                    [only] => Some(only),
                    _ => None,
                };
                let saved = self.guilds.iter().find(|guild| guild.id == self.place.guild).or(only).cloned();
                match saved {
                    Some(guild) => self.choose(&guild),
                    None if self.guilds.is_empty() => self.stage = Stage::Invite,
                    None => self.stage = Stage::ChooseServer,
                }
            }
            Job::Channels => return self.found(&reply.json::<Vec<Channel>>().unwrap_or_default()),
            Job::Category => {
                self.place.category = reply.json::<Channel>().unwrap_or_default().id;
                self.rooms = vec![Room { id: self.place.category.clone(), count: 0 }];
                return self.make_logs();
            }
            Job::Room => {
                self.rooms.push(Room { id: reply.json::<Channel>().unwrap_or_default().id, count: 0 });
                self.is_opening_a_room = false;
                for other in std::mem::take(&mut self.homeless) {
                    self.make_person(other);
                }
            }
            Job::Logs => {
                let channel = reply.json::<Channel>().unwrap_or_default();
                self.place.logs = channel.id.clone();
                self.logs = Some(Watch::new(&channel.id, Some(channel.id.clone())));
                self.count_in(&self.place.category.clone(), 1);
                self.stage = Stage::Ready;
                return vec![Order::Saved];
            }
            Job::Person { name: other, category } => {
                let channel = reply.json::<Channel>().unwrap_or_default();
                let mut watch = Watch::new(&channel.id, Some(channel.id.clone()));
                watch.active_until = now + ACTIVE_FOR_MS;
                for message in self.waiting.remove(&key(&other)).unwrap_or_default() {
                    self.push(Job::Post(channel.id.clone()), api::post(&channel.id, &message));
                }
                self.count_in(&category, 1);
                self.people.insert(key(&other), (other, watch));
            }
            Job::Post(_) => self.sent += 1,
            Job::Latest(channel) | Job::Read(channel) => return self.read(&channel, reply, now),
            Job::Remove { .. } | Job::React { .. } => {}
        }
        Vec::new()
    }

    fn count_in(&mut self, category: &str, by: usize) {
        if let Some(room) = self.rooms.iter_mut().find(|room| room.id == category) {
            room.count += by;
        }
    }

    fn refused(&mut self, job: Job, reply: &WebReply) -> Vec<Order> {
        let code = reply.status;
        if code == UNAUTHORIZED {
            self.fail(Hotel.translate("Discord does not know this token. Copy it again with Reset Token and paste it."), Stage::NoToken);
            self.rest.clear();
            self.token.clear();
            return vec![Order::ForgetToken];
        }
        let says = |part: &str| code == BAD_REQUEST && reply.text().contains(part);
        let is_creating = matches!(job, Job::Category | Job::Room | Job::Logs | Job::Person { .. });
        if is_creating && says(OVERWRITES) && !self.without_owners {
            self.without_owners = true;
            return self.again(job);
        }
        match job {
            Job::Me | Job::BotUser | Job::Guilds => self.fail(problem_of(reply), Stage::NoToken),
            Job::Channels if matches!(code, 403 | 404) => {
                self.fail(Hotel.translate("The bot is not in that server any more. Add it again with the invite."), Stage::Invite);
            }
            Job::Category | Job::Room | Job::Logs | Job::Person { .. } if code == 403 => {
                self.fail(
                    Hotel.translate("The bot cannot make channels. Add it again with the invite, which gives it Manage Channels."),
                    Stage::Invite,
                );
            }
            Job::Person { name, category } if says(FULL) => {
                if let Some(room) = self.rooms.iter_mut().find(|room| room.id == category) {
                    room.count = MOST_IN_CATEGORY;
                }
                self.make_person(name);
            }
            Job::Room => {
                self.is_opening_a_room = false;
                for other in std::mem::take(&mut self.homeless) {
                    self.waiting.remove(&key(&other));
                }
                self.problem = Some(problem_of(reply));
            }
            Job::Channels | Job::Category | Job::Logs => self.fail(problem_of(reply), Stage::ChooseServer),
            Job::Person { name, .. } => {
                self.waiting.remove(&key(&name));
                self.problem = Some(problem_of(reply));
            }
            Job::Post(channel) if code == 404 => self.lost(&channel),
            Job::Read(channel) | Job::Latest(channel) => {
                if let Some(watch) = self.watch_mut(&channel) {
                    watch.is_reading = false;
                }
                if code == 404 {
                    self.lost(&channel);
                } else if code == 403 {
                    self.problem =
                        Some(Hotel.translate(
                            "The bot cannot read its channels. Add it again with the invite, which gives it Read Message History.",
                        ));
                }
            }
            Job::Remove { channel, message } if code == 403 => {
                self.push(Job::React { channel: channel.clone(), message: message.clone() }, api::react(&channel, &message, api::SENT))
            }
            Job::Post(_) | Job::Remove { .. } | Job::React { .. } => {}
        }
        Vec::new()
    }

    fn again(&mut self, job: Job) -> Vec<Order> {
        match job {
            Job::Category => {
                let request = api::new_category(&self.place.guild, &api::category_name(&self.me, &self.hotel), &self.private());
                self.push(Job::Category, request);
            }
            Job::Room => self.open_a_room(),
            Job::Logs => return self.make_logs(),
            Job::Person { name, .. } => self.make_person(name),
            _ => {}
        }
        Vec::new()
    }

    fn lost(&mut self, channel: &str) {
        if self.logs.as_ref().is_some_and(|logs| logs.id == channel) {
            self.prepare();
        } else {
            self.people.retain(|_, (_, watch)| watch.id != channel);
        }
    }

    fn found(&mut self, channels: &[Channel]) -> Vec<Order> {
        let wanted = api::category_name(&self.me, &self.hotel);
        let mut categories = channels.iter().filter(|channel| channel.kind == CATEGORY && channel.name == wanted);
        let category = categories.clone().find(|channel| channel.id == self.place.category).or_else(|| categories.next());
        let Some(category) = category else {
            let request = api::new_category(&self.place.guild, &wanted, &self.private());
            self.push(Job::Category, request);
            return Vec::new();
        };
        self.place.category = category.id.clone();
        let is_more =
            |name: &str| name.strip_prefix(&wanted).and_then(|rest| rest.strip_prefix(' ')).is_some_and(|n| n.parse::<u32>().is_ok());
        let more = channels.iter().filter(|channel| channel.kind == CATEGORY && is_more(&channel.name));
        self.rooms = std::iter::once(category).chain(more).map(|room| Room { id: room.id.clone(), count: 0 }).collect();
        let rooms: Vec<String> = self.rooms.iter().map(|room| room.id.clone()).collect();
        let inside = |channel: &&Channel| channel.kind == TEXT && channel.parent_id.as_ref().is_some_and(|parent| rooms.contains(parent));
        for channel in channels.iter().filter(inside) {
            self.count_in(channel.parent_id.as_deref().unwrap_or_default(), 1);
            let target = channel.target().filter(|target| channel.name == api::person_channel(&self.me, target, &self.hotel));
            if let Some(target) = target {
                let watch = Watch::new(&channel.id, channel.last_message_id.clone().or_else(|| Some(channel.id.clone())));
                self.people.insert(key(&target), (target, watch));
            }
        }
        let logs_name = api::logs_channel(&self.me, &self.hotel);
        let in_main = |channel: &&Channel| channel.kind == TEXT && channel.parent_id.as_deref() == Some(category.id.as_str());
        let logs = channels.iter().filter(in_main).find(|channel| channel.id == self.place.logs || channel.name == logs_name);
        match logs {
            Some(logs) => {
                self.place.logs = logs.id.clone();
                self.logs = Some(Watch::new(&logs.id, logs.last_message_id.clone().or_else(|| Some(logs.id.clone()))));
                self.stage = Stage::Ready;
                vec![Order::Saved]
            }
            None => self.make_logs(),
        }
    }

    fn make_logs(&mut self) -> Vec<Order> {
        let name = api::logs_channel(&self.me, &self.hotel);
        let topic = Hotel.translate(format!(
            "What is said around {} in the hotel. Write here to speak in the room, :shout to shout, :w name text to whisper.",
            self.me
        ));
        let request = api::new_channel(&self.place.guild, &self.place.category, &name, &topic, &self.private());
        self.push(Job::Logs, request);
        Vec::new()
    }

    fn read(&mut self, channel: &str, reply: &WebReply, now: u64) -> Vec<Order> {
        let mut posted: Vec<Posted> = reply.json().unwrap_or_default();
        posted.sort_by(|a, b| (a.id.len(), &a.id).cmp(&(b.id.len(), &b.id)));
        let is_logs = self.logs.as_ref().is_some_and(|logs| logs.id == channel);
        let target = self.people.values().find(|(_, watch)| watch.id == channel).map(|(name, _)| name.clone());
        let owners = self.application.as_ref().map(Application::owners).unwrap_or_default();
        let wanted: Vec<Posted> = posted
            .iter()
            .filter(|message| !message.author.bot && message.webhook_id.is_none() && owners.contains(&message.author.id))
            .cloned()
            .collect();
        let Some(watch) = self.watch_mut(channel) else { return Vec::new() };
        watch.is_reading = false;
        let is_first = watch.after.is_none();
        if let Some(last) = posted.last().filter(|last| watch.after.as_ref().is_none_or(|after| api::is_later(&last.id, after))) {
            watch.after = Some(last.id.clone());
        }
        if is_first {
            return Vec::new();
        }
        if !wanted.is_empty() {
            watch.active_until = now + ACTIVE_FOR_MS;
        }
        let mut orders = Vec::new();
        for message in wanted {
            let text = message.content.trim();
            if !TYPED.contains(&message.kind) || (text.is_empty() && !message.attachments.is_empty()) {
                continue;
            }
            if text.is_empty() {
                self.problem = Some(
                    Hotel.translate("Discord sent an empty message. Turn on Message Content Intent in the Bot page of your application."),
                );
                continue;
            }
            let order = match (&target, is_logs) {
                (Some(to), _) => Some(Order::Whisper { to: to.clone(), text: short(text) }),
                (None, true) => command(text),
                (None, false) => None,
            };
            if let Some(order) = order {
                orders.push(order);
                self.told.push_back((channel.to_owned(), message.id.clone()));
            }
        }
        orders
    }
}

fn command(text: &str) -> Option<Order> {
    if let Some(shout) = text.strip_prefix(SHOUT) {
        return Some(Order::Shout(short(shout.trim())));
    }
    if let Some(rest) = text.strip_prefix(WHISPER) {
        let (to, said) = rest.trim().split_once(' ')?;
        return Some(Order::Whisper { to: to.to_owned(), text: short(said.trim()) });
    }
    Some(Order::Say(short(text)))
}

fn problem_of(reply: &WebReply) -> String {
    match (&reply.failure, reply.status) {
        (Some(_), _) | (None, 0) => Hotel.translate("Discord did not answer. Check your internet and try again."),
        (None, code) => Hotel.translate(format!("Discord said no ({code}).")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_in_the_logs_channel_speaks_shouts_or_whispers() {
        assert_eq!(command("hello all"), Some(Order::Say("hello all".into())));
        assert_eq!(command(":shout HEY"), Some(Order::Shout("HEY".into())));
        assert_eq!(command(":w Pip see you at 8"), Some(Order::Whisper { to: "Pip".into(), text: "see you at 8".into() }));
        assert_eq!(command(":w Pip"), None);
        assert_eq!(command(&"a".repeat(300)), Some(Order::Say("a".repeat(LONGEST_LINE))));
    }

    fn message() -> Message {
        Message::of(Vec::new(), false)
    }

    fn ready() -> Bot {
        let place = Place { guild: "9".into(), category: "100".into(), ..Place::default() };
        let rooms = vec![Room { id: "100".into(), count: 1 }];
        Bot { stage: Stage::Ready, place, me: "Me".into(), hotel: "us".into(), rooms, ..Bot::default() }
    }

    #[test]
    fn a_channel_that_wakes_up_does_not_say_what_was_written_while_it_slept() {
        let mut bot = ready();
        let mut watch = Watch::new("200", Some("250".into()));
        watch.active_until = 1_000;
        bot.people.insert("pip".into(), ("Pip".into(), watch));
        bot.whispered("Pip", message(), 500);
        assert_eq!(bot.people["pip"].1.after.as_deref(), Some("250"), "awake, it goes on where it was");
        bot.whispered("Pip", message(), 2_000_000);
        assert_eq!(bot.people["pip"].1.after, None, "asleep, it starts again from the newest message");
    }

    #[test]
    fn a_quiet_conversation_is_read_less_often() {
        let mut watch = Watch::new("200", None);
        watch.active_until = ACTIVE_FOR_MS;
        assert_eq!(watch.every(0, false), ACTIVE_EVERY_MS, "right after a whisper");
        assert_eq!(watch.every(LIVELY_FOR_MS, false), CALM_EVERY_MS, "after the first minute");
        assert_eq!(watch.every(ACTIVE_FOR_MS, true), LOGS_EVERY_MS, "a logs channel nobody wrote in for a while");
    }
    #[test]
    fn a_full_category_opens_another_for_the_next_people() {
        let _client = plugins::testing::Client::with(crate::MessageLogger::default());
        let mut bot = ready();
        bot.rooms[0].count = MOST_IN_CATEGORY;
        bot.whispered("Pip", message(), 0);
        bot.whispered("Ann", message(), 0);
        assert!(bot.rest.waits_for(|job| *job == Job::Room) && bot.homeless == ["Pip", "Ann"]);
        let made = WebReply { status: 200, body: br#"{"id": "300", "type": 4}"#.to_vec(), ..WebReply::default() };
        bot.answered(Job::Room, &made, 0);
        let in_the_new =
            |name: &str| bot.rest.waits_for(|job| matches!(job, Job::Person { name: made, category } if made == name && category == "300"));
        assert!(in_the_new("Pip") && in_the_new("Ann") && bot.homeless.is_empty());
    }

    #[test]
    fn only_the_owner_and_the_members_who_build_the_application_are_heard() {
        let member = |id: &str, membership_state: u8, role: &str| api::Member {
            user: User { id: id.into(), bot: false },
            membership_state,
            role: role.into(),
        };
        let team = api::Team {
            members: vec![member("1", 2, "admin"), member("2", 2, "developer"), member("3", 1, "admin"), member("4", 2, "read_only")],
        };
        let application = Application { owner: User { id: "99".into(), bot: false }, team: Some(team), ..Application::default() };
        assert_eq!(application.owners(), ["1", "2"]);
        let alone = Application { owner: User { id: "7".into(), bot: false }, ..Application::default() };
        assert_eq!(alone.owners(), ["7"]);
    }

    #[test]
    fn a_channel_is_found_again_by_its_topic() {
        let _client = plugins::testing::Client::with(crate::MessageLogger::default());
        let channel = Channel { topic: Some(api::person_topic("Me", "Pip.Pop")), ..Channel::default() };
        assert_eq!(channel.target().as_deref(), Some("Pip.Pop"));
        assert_eq!(api::person_channel("Me", "Pip.Pop", "br"), "me-pippop-br");
        assert_eq!(api::person_channel("Señor:)", "-x-", "us"), "se-or-x-us");
        assert!(api::is_later("1000", "999") && !api::is_later("999", "1000"));
    }
}
