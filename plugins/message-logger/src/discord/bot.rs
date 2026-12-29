use std::collections::BTreeMap;

use plugins::prelude::*;

use super::api::{self, Application, CATEGORY, Channel, Guild, Posted, TEXT};
use super::rest::Rest;
use crate::message::Message;

const ACTIVE_FOR_MS: u64 = 10 * 60 * 1_000;
const ACTIVE_EVERY_MS: u64 = 2_000;
const LOGS_EVERY_MS: u64 = 30_000;
const LONGEST_LINE: usize = 100;
const SHOUT: &str = ":shout ";
const WHISPER: &str = ":w ";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Job {
    Me,
    Guilds,
    Channels,
    Category,
    Logs,
    Person(String),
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

    fn read(&mut self, now: u64, is_logs: bool) -> Job {
        self.is_reading = true;
        let every = if now < self.active_until || !is_logs { ACTIVE_EVERY_MS } else { LOGS_EVERY_MS };
        self.next_at = now + every;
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
    logs: Option<Watch>,
    people: BTreeMap<String, (String, Watch)>,
    waiting: BTreeMap<String, Vec<Message>>,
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
        self.rest.push(Job::Me, api::me());
    }

    pub fn stop(&mut self) {
        let place = std::mem::take(&mut self.place);
        *self = Self { place, ..Self::default() };
    }

    pub fn look_again(&mut self) {
        self.stage = Stage::Checking;
        self.problem = None;
        self.rest.push(Job::Guilds, api::guilds());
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
        self.rest.push(Job::Channels, api::channels(&self.place.guild));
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
            watch.active_until = now + ACTIVE_FOR_MS;
            let id = watch.id.clone();
            self.rest.push(Job::Post(id.clone()), api::post(&id, &message));
            return;
        }
        let is_making = self.rest.waits_for(|job| matches!(job, Job::Person(made) if key(made) == name));
        self.waiting.entry(name).or_default().push(message);
        if !is_making {
            let channel = api::person_channel(&self.me, other, &self.hotel);
            let topic = api::person_topic(&self.me, other);
            self.rest.push(Job::Person(other.to_owned()), api::new_channel(&self.place.guild, &self.place.category, &channel, &topic));
        }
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
                self.rest.push(job, request);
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
                self.rest.push(Job::Guilds, api::guilds());
            }
            Job::Guilds => {
                self.guilds = reply.json().unwrap_or_default();
                let saved = self.guilds.iter().find(|guild| guild.id == self.place.guild).cloned();
                match saved {
                    Some(guild) => self.choose(&guild),
                    None if self.guilds.is_empty() => self.stage = Stage::Invite,
                    None => self.stage = Stage::ChooseServer,
                }
            }
            Job::Channels => return self.found(&reply.json::<Vec<Channel>>().unwrap_or_default()),
            Job::Category => {
                self.place.category = reply.json::<Channel>().unwrap_or_default().id;
                return self.make_logs();
            }
            Job::Logs => {
                let channel = reply.json::<Channel>().unwrap_or_default();
                self.place.logs = channel.id.clone();
                self.logs = Some(Watch::new(&channel.id, Some(channel.id.clone())));
                self.stage = Stage::Ready;
                return vec![Order::Saved];
            }
            Job::Person(other) => {
                let channel = reply.json::<Channel>().unwrap_or_default();
                let mut watch = Watch::new(&channel.id, Some(channel.id.clone()));
                watch.active_until = now + ACTIVE_FOR_MS;
                for message in self.waiting.remove(&key(&other)).unwrap_or_default() {
                    self.rest.push(Job::Post(channel.id.clone()), api::post(&channel.id, &message));
                }
                self.people.insert(key(&other), (other, watch));
            }
            Job::Post(_) => self.sent += 1,
            Job::Latest(channel) | Job::Read(channel) => return self.read(&channel, reply, now),
            Job::Remove { .. } | Job::React { .. } => {}
        }
        Vec::new()
    }

    fn refused(&mut self, job: Job, reply: &WebReply) -> Vec<Order> {
        let code = reply.status;
        match job {
            Job::Me | Job::Guilds if code == 401 => {
                self.fail(
                    Hotel.translate("Discord does not know this token. Copy it again with Reset Token and paste it."),
                    Stage::NoToken,
                );
                self.rest.clear();
                self.token.clear();
                return vec![Order::ForgetToken];
            }
            Job::Me | Job::Guilds => self.fail(problem_of(reply), Stage::NoToken),
            Job::Channels if matches!(code, 403 | 404) => {
                self.fail(Hotel.translate("The bot is not in that server any more. Add it again with the invite."), Stage::Invite);
            }
            Job::Category | Job::Logs | Job::Person(_) if code == 403 => {
                self.fail(
                    Hotel.translate("The bot cannot make channels. Add it again with the invite, which gives it Manage Channels."),
                    Stage::Invite,
                );
            }
            Job::Channels | Job::Category | Job::Logs => self.fail(problem_of(reply), Stage::ChooseServer),
            Job::Person(other) => {
                self.waiting.remove(&key(&other));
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
                self.rest.push(Job::React { channel: channel.clone(), message: message.clone() }, api::react(&channel, &message))
            }
            Job::Post(_) | Job::Remove { .. } | Job::React { .. } => {}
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
            self.rest.push(Job::Category, api::new_category(&self.place.guild, &wanted));
            return Vec::new();
        };
        self.place.category = category.id.clone();
        let inside = |channel: &&Channel| channel.kind == TEXT && channel.parent_id.as_deref() == Some(category.id.as_str());
        let logs_name = api::logs_channel(&self.me, &self.hotel);
        let mine = format!("{}-", api::plain(&self.me));
        let ending = format!("-{}", self.hotel);
        for channel in channels.iter().filter(inside) {
            let is_mine = channel.name.starts_with(&mine) && channel.name.ends_with(&ending);
            if let Some(target) = channel.target().filter(|_| is_mine) {
                let watch = Watch::new(&channel.id, channel.last_message_id.clone().or_else(|| Some(channel.id.clone())));
                self.people.insert(key(&target), (target, watch));
            }
        }
        let logs = channels.iter().filter(inside).find(|channel| channel.id == self.place.logs || channel.name == logs_name);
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
        let topic = format!(
            "What is said around {} in the hotel. Write here to speak in the room, :shout to shout, :w name text to whisper.",
            self.me
        );
        self.rest.push(Job::Logs, api::new_channel(&self.place.guild, &self.place.category, &name, &topic));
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
                self.rest.push(Job::Remove { channel: channel.to_owned(), message: message.id.clone() }, api::remove(channel, &message.id));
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

    #[test]
    fn a_channel_is_found_again_by_its_topic() {
        let channel = Channel { topic: Some(api::person_topic("Me", "Pip.Pop")), ..Channel::default() };
        assert_eq!(channel.target().as_deref(), Some("Pip.Pop"));
        assert_eq!(api::person_channel("Me", "Pip.Pop", "br"), "me-pippop-br");
        assert_eq!(api::person_channel("Señor:)", "-x-", "us"), "se-or-x-us");
        assert!(api::is_later("1000", "999") && !api::is_later("999", "1000"));
    }
}
