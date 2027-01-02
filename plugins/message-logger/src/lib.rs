mod avatar;
mod avatars;
mod calendar;
mod discord;
mod entry;
mod groups;
mod journal;
mod legacy;
mod message;
mod outbox;
mod query;
mod search;
mod store;
mod tabs;
mod time;

#[cfg(test)]
mod tests;

use plugins::prelude::*;

use crate::avatars::Avatar;
use crate::discord::api;
use crate::discord::{Bot, Keys, Order, Stage};
use crate::entry::{Entry, Kind};
use crate::journal::Journal;
use crate::message::{Message, one_embed_each};
use crate::outbox::{Outbox, Outcome, PARTING_TAG, TAG, has_test};
use crate::tabs::discord::Step;
use crate::tabs::logs::LogsView;
use crate::time::LocalTime;

const TICK: Duration = Duration::from_millis(500);
const POLL: Duration = Duration::from_secs(2);
const SAVE_ENTRIES_EVERY_MS: u64 = 2_000;
const SAVE_INDEX_EVERY_MS: u64 = 15_000;
const BAD_REQUEST: u16 = 400;
const NOT_FOUND: u16 = 404;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
enum Route {
    #[default]
    #[label("Discord and Logs")]
    Both,
    #[label("Only Discord")]
    OnlyDiscord,
    #[label("Only Logs")]
    OnlyLogs,
    #[label("Nowhere")]
    Nowhere,
}

impl Route {
    fn reaches_discord(self) -> bool {
        matches!(self, Route::Both | Route::OnlyDiscord)
    }

    fn reaches_logs(self) -> bool {
        matches!(self, Route::Both | Route::OnlyLogs)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
enum Method {
    #[default]
    #[label("Not chosen")]
    Nothing,
    #[label("Webhook")]
    Webhook,
    #[label("Bot")]
    Bot,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Check {
    #[default]
    NotYet,
    Sending,
    Passed,
    Failed(String),
}

struct Parting {
    outbox: Outbox,
    me: String,
    webhook: String,
    logs: Option<(String, String)>,
}

#[plugin]
struct MessageLogger {
    route: Route,
    method: Method,
    webhook: String,
    #[skip]
    guild: String,
    #[skip]
    guild_name: String,
    #[skip]
    category: String,
    #[skip]
    logs_channel: String,
    #[default(true)]
    logs_chat: bool,
    #[default(true)]
    logs_shouts: bool,
    #[default(true)]
    logs_whispers: bool,
    logs_bots: bool,
    #[default(true)]
    logs_arrivals: bool,
    #[default(true)]
    keeps_logs: bool,
    has_seen_discord: bool,
    #[skip]
    avatars: Vec<Avatar>,
    #[skip]
    playing: String,
    #[skip]
    playing_hotel: String,
    #[skip]
    typed_avatar: String,
    #[skip]
    keys: Keys,
    #[skip]
    typed: String,
    #[skip]
    outbox: Outbox,
    #[skip]
    parting: Option<Parting>,
    #[skip]
    bot: Bot,
    #[skip]
    journal: Journal,
    #[skip]
    ticker: Timer,
    #[skip]
    poller: Timer,
    #[skip]
    entries_saved_at: u64,
    #[skip]
    index_saved_at: u64,
    #[skip]
    problem: Option<String>,
    #[skip]
    check: Check,
    #[skip]
    step: Step,
    #[skip]
    is_setting_up: bool,
    #[skip]
    logs_view: LogsView,
    #[skip]
    wanted_tab: Option<&'static str>,
    #[skip]
    chosen_server: String,
}

fn now_ms() -> u64 {
    Clock.open_for().as_millis() as u64
}

fn hotel_code() -> String {
    api::hotel_code(Hotel.name()).to_owned()
}

fn my_name() -> String {
    Me.about().map(|me| me.name).unwrap_or_default()
}

fn problem_of(method: Method, code: u16) -> String {
    match (method, code) {
        (Method::Webhook, BAD_REQUEST) => {
            Hotel.translate("Discord refused the message. Is it the webhook of a text channel, or of a thread with ?thread_id?")
        }
        (Method::Webhook, 401 | 403 | 404 | 405) => {
            Hotel.translate("The webhook was deleted or its address is wrong: copy it again from Discord.")
        }
        (Method::Bot, 403) => Hotel.translate("The bot cannot write in its channel. Add it again with the invite."),
        _ => Hotel.translate(format!("Discord said no ({code}).")),
    }
}

#[events]
impl Events for MessageLogger {
    fn started(&mut self) {
        self.journal = Journal::open(self.keeps_logs);
        self.keep_ticking();
        self.keys = Keys::load();
        let older = std::mem::take(&mut self.webhook);
        if let Some(address) = discord::keys::webhook_of(&older).filter(|_| self.keys.webhook.is_empty()) {
            self.keys.webhook = address;
            self.keys.save();
            self.method = Method::Webhook;
        }
        if !self.has_seen_discord {
            self.wanted_tab = Some(tabs::DISCORD);
            Self::PANEL.open();
        }
        self.follow_me();
    }

    fn room_entered(&mut self, _: &RoomEntered) {
        self.follow_me();
    }

    fn settings_changed(&mut self) {
        if !self.playing.is_empty() {
            self.save_mine();
        }
        self.journal.persists(self.keeps_logs);
        if !self.route.reaches_discord() {
            self.outbox.clear();
            self.bot.stop();
            self.poller.stop();
        } else if self.poller.is_stopped() && self.bot.stage == Stage::NoToken {
            self.connect_bot();
        }
        self.keep_ticking();
    }

    fn chat(&mut self, line: &mut Line) {
        let kind = match (line.speaker, line.voice) {
            (Speaker::Bot, _) => Kind::Bot,
            (Speaker::Pet, _) => Kind::Pet,
            (_, Voice::Shout) => Kind::Shout,
            (_, Voice::Whisper) => Kind::Whisper,
            _ => Kind::Say,
        };
        if !self.is_logged(kind) || (kind == Kind::Whisper && line.is_mine) {
            return;
        }
        let look = match &line.user {
            Some(user) => Some(user.look.clone()),
            None if line.is_mine => Me.about().map(|me| me.look),
            None => None,
        };
        let entry = Self::entry(kind, &line.name, &line.text, look);
        let entry = if kind == Kind::Whisper { entry.to(&my_name()) } else { entry };
        self.record(entry);
    }

    fn speak(&mut self, speech: &mut Speech) {
        if speech.voice != Voice::Whisper || speech.to.is_empty() || speech.is_command() || !self.logs_whispers {
            return;
        }
        let me = Me.about().unwrap_or_default();
        self.record(Self::entry(Kind::Whisper, &me.name, &speech.text, Some(me.look)).to(&speech.to));
    }

    fn user_entered(&mut self, user: &User) {
        if self.logs_arrivals && !user.is_me {
            self.record(Self::entry(Kind::Arrived, &user.name, &Hotel.translate("entered the room"), Some(user.look.clone())));
        }
    }

    fn user_left(&mut self, user: &User) {
        if self.logs_arrivals && !user.is_me {
            self.record(Self::entry(Kind::Left, &user.name, &Hotel.translate("left the room"), Some(user.look.clone())));
        }
    }

    fn web_reply(&mut self, reply: &WebReply) {
        let parting =
            self.parting.as_mut().filter(|parting| [PARTING_TAG, TAG].iter().any(|tag| parting.outbox.is_waiting_for(reply, tag)));
        if self.outbox.is_waiting_for(reply, TAG) {
            let outcome = self.outbox.answered(now_ms(), reply);
            self.answered(outcome);
        } else if let Some(parting) = parting {
            if let Outcome::Rejected { .. } = parting.outbox.answered(now_ms(), reply) {
                self.parting = None;
            }
        } else if discord::is_ours(reply) {
            let orders = self.bot.heard(reply, now_ms());
            self.obey(orders);
        }
    }
}

impl MessageLogger {
    fn is_logged(&self, kind: Kind) -> bool {
        match kind {
            Kind::Say => self.logs_chat,
            Kind::Shout => self.logs_shouts,
            Kind::Whisper => self.logs_whispers,
            Kind::Bot | Kind::Pet => self.logs_bots,
            Kind::Arrived | Kind::Left => self.logs_arrivals,
            Kind::Test => true,
        }
    }

    fn mine(&self) -> Avatar {
        Avatar {
            name: self.playing.clone(),
            hotel: self.playing_hotel.clone(),
            route: self.route,
            logs_chat: self.logs_chat,
            logs_shouts: self.logs_shouts,
            logs_whispers: self.logs_whispers,
            logs_bots: self.logs_bots,
            logs_arrivals: self.logs_arrivals,
            method: self.method,
            guild: self.guild.clone(),
            guild_name: self.guild_name.clone(),
            category: self.category.clone(),
            logs_channel: self.logs_channel.clone(),
            webhook: self.keys.webhook.clone(),
            token: self.keys.token.clone(),
        }
    }

    fn wear(&mut self, avatar: Avatar) {
        self.route = avatar.route;
        self.logs_chat = avatar.logs_chat;
        self.logs_shouts = avatar.logs_shouts;
        self.logs_whispers = avatar.logs_whispers;
        self.logs_bots = avatar.logs_bots;
        self.logs_arrivals = avatar.logs_arrivals;
        self.method = avatar.method;
        (self.guild, self.guild_name, self.category, self.logs_channel) =
            (avatar.guild, avatar.guild_name, avatar.category, avatar.logs_channel);
        self.keys = Keys { webhook: avatar.webhook, token: avatar.token };
    }

    fn follow_me(&mut self) {
        let (me, hotel) = (my_name(), hotel_code());
        if me.is_empty() || (avatars::is_named(&me, &self.playing) && hotel == self.playing_hotel) {
            return;
        }
        self.part();
        self.avatars = avatars::load();
        match avatars::find(&self.avatars, &me, &hotel).cloned() {
            Some(avatar) => self.wear(avatar),
            None if self.avatars.is_empty() => (self.category, self.logs_channel) = (String::new(), String::new()),
            None => self.forget_discord(),
        }
        (self.playing, self.playing_hotel) = (me, hotel);
        self.save_mine();
        Keys::default().save();
        self.problem = None;
        self.check = Check::NotYet;
        self.bot.stop();
        self.poller.stop();
        self.connect_bot();
    }

    fn forget_discord(&mut self) {
        self.method = Method::Nothing;
        self.keys = Keys::default();
        (self.guild, self.guild_name, self.category, self.logs_channel) = Default::default();
    }

    fn save_mine(&mut self) {
        let mut avatars = avatars::load();
        avatars::put(&mut avatars, self.mine());
        avatars::save(&avatars);
        self.avatars = avatars;
    }

    fn save_keys(&mut self) {
        if self.playing.is_empty() {
            self.keys.save();
        } else {
            self.save_mine();
        }
    }

    fn forget_everywhere(&mut self, token: &str, webhook: &str) {
        self.save_keys();
        let mut avatars = avatars::load();
        avatars::forget_keys(&mut avatars, token, webhook);
        avatars::save(&avatars);
        self.avatars = avatars;
    }

    fn take_the_discord_of(&mut self, at: usize) {
        let Some(other) = self.avatars.get(at).cloned() else { return };
        self.method = other.method;
        (self.guild, self.guild_name) = (other.guild, other.guild_name);
        self.keys = Keys { webhook: other.webhook, token: other.token };
        self.has_seen_discord = true;
        self.is_setting_up = false;
        self.problem = None;
        self.check = Check::NotYet;
        self.save_keys();
        self.connect_bot();
    }

    fn reaches_discord(&self) -> bool {
        if !self.route.reaches_discord() {
            return false;
        }
        match self.method {
            Method::Webhook => !self.keys.webhook.is_empty(),
            Method::Bot => self.bot.is_ready(),
            Method::Nothing => false,
        }
    }

    fn imager(&self) -> String {
        avatar::imager_of(Hotel.name())
    }

    fn entry(kind: Kind, who: &str, text: &str, look: Option<Look>) -> Entry {
        let room = Room.info().map(|room| room.name).unwrap_or_default();
        Entry::new(Clock.seconds(), kind, who, text).look(look).room(&room)
    }

    fn record(&mut self, entry: Entry) {
        if self.route.reaches_logs() {
            let day = LocalTime::now().day(entry.at);
            self.journal.add(entry.clone(), day);
        }
        self.send_to_discord(entry);
        self.keep_ticking();
    }

    fn send_to_discord(&mut self, entry: Entry) {
        if self.problem.is_some() || !self.reaches_discord() {
            return;
        }
        let here: Vec<String> = Users.all().into_iter().map(|user| user.name).collect();
        if !avatars::sends(&self.avatars, &self.mine(), &here, &entry) {
            return;
        }
        let me = my_name();
        if self.method == Method::Bot && entry.kind == Kind::Whisper {
            let other = if entry.who.eq_ignore_ascii_case(&me) { entry.to.clone() } else { entry.who.clone() };
            let message = Message::of(one_embed_each(std::slice::from_ref(&entry), &self.imager()), entry.who.eq_ignore_ascii_case(&me));
            self.bot.whispered(&other, message, now_ms());
        }
        self.outbox.push(entry);
    }

    fn has_work(&self) -> bool {
        !self.outbox.is_idle() || self.journal.is_dirty() || self.parting.is_some()
    }

    fn part(&mut self) {
        let outbox = std::mem::take(&mut self.outbox);
        if outbox.is_idle() || !self.reaches_discord() {
            return;
        }
        let logs =
            self.bot.logs_channel().filter(|_| self.method == Method::Bot).map(|channel| (channel.to_owned(), self.keys.token.clone()));
        self.parting = Some(Parting { outbox, me: self.playing.clone(), webhook: self.keys.webhook.clone(), logs });
    }

    fn send_parting(&mut self, now: u64) {
        let imager = self.imager();
        let Some(parting) = self.parting.as_mut() else { return };
        _ = parting.outbox.stop_waiting_for_silence(now);
        if parting.outbox.is_idle() {
            self.parting = None;
            return;
        }
        if !parting.outbox.is_ready(now) {
            return;
        }
        let message = parting.outbox.send(now, &imager, &parting.me);
        let request = match &parting.logs {
            Some((channel, token)) => api::signed(api::post(channel, &message), token),
            None => api::to_webhook(&parting.webhook, &message),
        };
        Web.request(&request.tag(PARTING_TAG));
    }

    fn keep_ticking(&mut self) {
        if self.ticker.is_stopped() && self.has_work() {
            self.ticker.every(TICK, Self::tick);
        }
    }

    fn tick(&mut self) {
        let now = now_ms();
        if self.journal.has_rebuilds() {
            self.journal.rebuild_next();
        }
        if let Some(outcome) = self.outbox.stop_waiting_for_silence(now) {
            self.answered(outcome);
        }
        self.send_parting(now);
        self.send_next(now);
        if now >= self.entries_saved_at + SAVE_ENTRIES_EVERY_MS {
            self.journal.save_entries();
            self.entries_saved_at = now;
        }
        if now >= self.index_saved_at + SAVE_INDEX_EVERY_MS || (self.outbox.is_idle() && !self.journal.is_dirty()) {
            self.journal.save_index();
            self.index_saved_at = now;
        }
        if !self.has_work() {
            self.ticker.stop();
        }
    }

    fn send_next(&mut self, now: u64) {
        if !self.reaches_discord() {
            self.outbox.clear();
            return;
        }
        if self.parting.is_some() || !self.outbox.is_ready(now) {
            return;
        }
        let message = self.outbox.send(now, &self.imager(), &self.playing);
        let request = match (self.method, self.bot.logs_channel()) {
            (Method::Bot, Some(channel)) => api::signed(api::post(channel, &message), &self.keys.token),
            _ => api::to_webhook(&self.keys.webhook, &message),
        };
        Web.request(&request.tag(TAG));
    }

    fn answered(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Delivered { entries } if has_test(&entries) => self.check = Check::Passed,
            Outcome::Rejected { code: NOT_FOUND, .. } if self.method == Method::Bot => self.bot.logs_lost(),
            Outcome::Rejected { code: BAD_REQUEST, entries } if self.method == Method::Bot => self.outbox.skipped += entries.len(),
            Outcome::Rejected { code, .. } => {
                let problem = problem_of(self.method, code);
                self.outbox.clear();
                Chat.notice(format!("{} {problem}", Hotel.translate("Message Logger stopped sending to Discord.")));
                if self.check == Check::Sending {
                    self.check = Check::Failed(problem.clone());
                }
                self.problem = Some(problem);
            }
            Outcome::GaveUp { entries } if has_test(&entries) => {
                self.check = Check::Failed(Hotel.translate("Discord did not answer. Check your internet and try again."));
            }
            Outcome::Delivered { .. } | Outcome::GaveUp { .. } | Outcome::Retrying => {}
        }
    }

    fn send_test(&mut self) {
        self.problem = None;
        self.check = Check::Sending;
        self.send_to_discord(Entry::new(
            Clock.seconds(),
            Kind::Test,
            "Message Logger",
            &Hotel.translate("It works. What happens in the hotel will appear here."),
        ));
        self.keep_ticking();
    }

    fn clear_logs(&mut self) {
        self.journal.clear();
        self.logs_view = LogsView::default();
    }

    fn place(&self) -> discord::Place {
        discord::Place {
            guild: self.guild.clone(),
            guild_name: self.guild_name.clone(),
            category: self.category.clone(),
            logs: self.logs_channel.clone(),
        }
    }

    fn set_webhook(&mut self, address: String) {
        self.keys.webhook = address;
        self.save_keys();
        self.outbox.clear();
        self.method = Method::Webhook;
        self.step = Step::Method;
        self.is_setting_up = false;
        self.has_seen_discord = true;
        self.send_test();
    }

    fn forget_webhook(&mut self) {
        let webhook = std::mem::take(&mut self.keys.webhook);
        self.forget_everywhere("", &webhook);
        self.outbox.clear();
        self.problem = None;
        self.check = Check::NotYet;
    }

    fn set_token(&mut self, token: String) {
        self.keys.token = token;
        self.save_keys();
        self.method = Method::Bot;
        self.is_setting_up = true;
        self.connect_bot();
    }

    fn forget_token(&mut self) {
        let token = std::mem::take(&mut self.keys.token);
        self.forget_everywhere(&token, "");
        self.bot.stop();
        self.poller.stop();
    }

    fn connect_bot(&mut self) {
        if self.method != Method::Bot || self.keys.token.is_empty() || self.playing.is_empty() || !self.route.reaches_discord() {
            return;
        }
        let me = self.playing.clone();
        self.bot.start(self.place(), &me, api::hotel_code(Hotel.name()), &self.keys.token);
        if self.poller.is_stopped() {
            self.poller.automate(POLL, Self::poll);
        }
        self.bot.poll(now_ms());
    }

    fn poll(&mut self) {
        self.bot.poll(now_ms());
        if self.bot.stage == Stage::NoToken && self.bot.is_idle() {
            self.poller.stop();
        }
    }

    fn obey(&mut self, orders: Vec<Order>) {
        let speaks = self.route.reaches_discord() && Room.info().is_some();
        let is_here = |name: &str| Users.all().iter().any(|user| user.name.eq_ignore_ascii_case(name));
        for order in orders {
            match order {
                Order::Say(_) | Order::Shout(_) | Order::Whisper { .. } if !speaks => {
                    self.bot.delivered(Some(Hotel.translate("Not sent: you are not in a room.")), now_ms());
                }
                Order::Whisper { to, .. } if !is_here(&to) => {
                    self.bot.delivered(Some(Hotel.translate(format!("Not sent: {to} is not in the room."))), now_ms());
                }
                Order::Say(text) => {
                    Chat.say(text);
                    self.bot.delivered(None, now_ms());
                }
                Order::Shout(text) => {
                    Chat.shout(text);
                    self.bot.delivered(None, now_ms());
                }
                Order::Whisper { to, text } => {
                    Chat.whisper(to, text);
                    self.bot.delivered(None, now_ms());
                }
                Order::Saved => {
                    let place = self.bot.place.clone();
                    (self.guild, self.guild_name, self.category, self.logs_channel) =
                        (place.guild, place.guild_name, place.category, place.logs);
                    self.has_seen_discord = true;
                    self.save_keys();
                    if std::mem::take(&mut self.is_setting_up) {
                        self.send_test();
                        self.send_next(now_ms());
                    }
                }
                Order::ForgetToken => {
                    let token = std::mem::take(&mut self.keys.token);
                    self.forget_everywhere(&token, "");
                }
            }
        }
    }
}

#[actions]
impl MessageLogger {
    /// Opens Discord, the logs and the settings.
    #[window("Message Logger", width = 600, height = 680, resizable = true)]
    #[command("logger")]
    #[toolbar("icon.png", "Chat Logs")]
    fn panel(&mut self, ui: &mut Ui) {
        self.draw_panel(ui);
    }

    /// Searches the logs of this user.
    #[menu(Menu::User, "Search their logs")]
    fn logs_of(&mut self, user: User) {
        self.logs_view.only_person(&user.name);
        self.wanted_tab = Some(tabs::LOGS);
        Self::PANEL.open();
    }

    #[settings]
    fn options(&mut self, ui: &mut Ui) {
        self.draw_settings(ui);
    }

    #[every(Duration::from_millis(250))]
    fn read_logs(&mut self) {
        self.follow_me();
        if !self.journal.has_rebuilds() && self.logs_view.is_reading() {
            self.logs_view.read_more(&mut self.journal);
        }
    }
}
