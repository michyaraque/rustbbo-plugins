use plugins::prelude::*;

use crate::discord::Stage;
use crate::discord::api::PORTAL;
use crate::discord::keys::{token_of, webhook_of};
use crate::{Check, MessageLogger, Method, avatars, now_ms};

const WEBHOOKS_HELP: &str = "https://support.discord.com/hc/en-us/articles/228383668-Intro-to-Webhooks";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Method,
    Channel,
    Paste,
    Test,
}

const STEPS: [Step; 4] = [Step::Method, Step::Channel, Step::Paste, Step::Test];

impl Step {
    fn number(self) -> usize {
        STEPS.iter().position(|&step| step == self).unwrap_or_default() + 1
    }

    fn next(self) -> Self {
        STEPS.get(self.number()).copied().unwrap_or(Step::Test)
    }

    fn previous(self) -> Self {
        STEPS[self.number().saturating_sub(2)]
    }

    fn title(self) -> String {
        match self {
            Step::Method => Hotel.translate("How should it reach Discord?"),
            Step::Channel => Hotel.translate("Create the channel and its webhook"),
            Step::Paste => Hotel.translate("Paste the webhook"),
            Step::Test => Hotel.translate("Send a test"),
        }
    }
}

impl MessageLogger {
    pub(crate) fn draw_discord(&mut self, ui: &mut Ui) {
        if self.avatars.len() > 1 {
            ui.text(format!("{} {}", Hotel.translate("Each avatar has its own Discord. This is the one of"), self.playing)).small();
        }
        if !self.route.reaches_discord() {
            if self.route.reaches_logs() {
                ui.text("Discord is off: messages are only kept in Logs.");
            } else {
                ui.text("This avatar is off: nothing is kept or sent.");
            }
            self.draw_route(ui);
            return;
        }
        match self.method {
            Method::Bot => self.draw_bot(ui),
            Method::Webhook if !self.keys.webhook.is_empty() && !self.is_setting_up => self.draw_connected(ui),
            Method::Webhook | Method::Nothing => self.draw_wizard(ui),
        }
    }

    fn draw_counts(&self, ui: &mut Ui) {
        match &self.problem {
            Some(problem) => {
                ui.text(problem).color(Color::RED);
            }
            None => {
                let counts = format!(
                    "{} {}  ·  {} {}  ·  {} {}",
                    Hotel.translate("Sent:"),
                    self.outbox.sent,
                    Hotel.translate("Waiting:"),
                    self.outbox.waiting(),
                    Hotel.translate("Skipped:"),
                    self.outbox.skipped
                );
                ui.text(counts).small();
            }
        }
    }

    fn draw_connected(&mut self, ui: &mut Ui) {
        ui.title("Connected");
        ui.text("The address of the webhook is kept in the folder of the plugin, on this computer only.").small();
        self.draw_counts(ui);
        ui.row(|ui| {
            ui.enabled(self.check != Check::Sending, |ui| {
                if ui.button("Send a test").clicked() {
                    self.send_test();
                }
            });
            if ui.button("Change the webhook").clicked() {
                self.typed.clear();
                self.is_setting_up = true;
                self.step = Step::Paste;
            }
            if ui.button("Disconnect").confirm("Stop sending to this webhook?").clicked() {
                self.forget_webhook();
                self.method = Method::Nothing;
                self.step = Step::Method;
            }
        });
        self.draw_check(ui);
        ui.separator();
        self.draw_route(ui);
    }

    fn draw_wizard(&mut self, ui: &mut Ui) {
        let step = self.step;
        ui.progress(format!("{} {} / {}", Hotel.translate("Step"), step.number(), STEPS.len()), step.number() as f32 / STEPS.len() as f32);
        ui.title(step.title());
        match step {
            Step::Method => self.draw_method(ui),
            Step::Channel => draw_channel(ui),
            Step::Paste => self.draw_paste(ui),
            Step::Test => self.draw_test(ui),
        }
        ui.separator();
        ui.row(|ui| {
            if step != Step::Method && ui.button("Back").clicked() {
                self.step = step.previous();
            }
            ui.text("");
            match step {
                Step::Method => {}
                Step::Test => {
                    let finish =
                        if self.check == Check::Passed { Hotel.translate("Finish") } else { Hotel.translate("Finish without a test") };
                    if ui.button(finish).clicked() {
                        self.has_seen_discord = true;
                        self.is_setting_up = false;
                        self.step = Step::Method;
                    }
                }
                Step::Paste => ui.enabled(!self.keys.webhook.is_empty(), |ui| {
                    if ui.button("Next").clicked() {
                        self.step = step.next();
                    }
                }),
                Step::Channel => {
                    if ui.button("Next").clicked() {
                        self.step = step.next();
                    }
                }
            }
        });
    }

    fn draw_method(&mut self, ui: &mut Ui) {
        let others: Vec<(usize, String)> = self
            .avatars
            .iter()
            .enumerate()
            .filter(|(_, avatar)| !avatar.is(&self.playing, &self.playing_hotel) && avatar.method != Method::Nothing)
            .map(|(at, avatar)| (at, avatars::shown(avatar, &self.playing_hotel)))
            .collect();
        if !others.is_empty() {
            ui.group("Like another avatar", |ui| {
                ui.text("Send to the same webhook or bot as another of your avatars. With a bot, this one gets its own channels.").small();
                for (at, name) in &others {
                    if ui.id(at, |ui| ui.button(format!("{} {name}", Hotel.translate("Use the Discord of")))).clicked() {
                        self.take_the_discord_of(*at);
                    }
                }
            });
        }
        ui.group("Webhook", |ui| {
            ui.text("Everything goes to one channel of your server, in order, with the face of each avatar.");
            ui.text("Takes two minutes. You need to be able to manage that channel.").small();
            if ui.button("Use a webhook").clicked() {
                self.typed.clear();
                self.method = Method::Webhook;
                self.is_setting_up = true;
                self.step = Step::Channel;
            }
        });
        ui.group("Bot", |ui| {
            ui.text("A channel for each person you whisper with, and answers from Discord back to the hotel.");
            ui.text("Takes five minutes. You need a server where you can add a bot.").small();
            if ui.button("Use a bot").clicked() {
                self.typed.clear();
                self.method = Method::Bot;
                self.has_seen_discord = true;
                self.connect_bot();
            }
        });
        if ui.link("Do not send to Discord, only keep Logs").clicked() {
            self.route = crate::Route::OnlyLogs;
            self.has_seen_discord = true;
        }
    }

    fn draw_test(&mut self, ui: &mut Ui) {
        ui.text("Press the button, then look at your channel in Discord.");
        ui.enabled(self.check != Check::Sending, |ui| {
            if ui.button("Send a test message").clicked() {
                self.send_test();
            }
        });
        self.draw_check(ui);
    }

    fn draw_check(&self, ui: &mut Ui) {
        match &self.check {
            Check::NotYet => {}
            Check::Sending => {
                ui.text("Sending…").small();
            }
            Check::Passed => {
                ui.text("Discord received it: look at your channel.").color(Color::GREEN);
            }
            Check::Failed(why) => {
                ui.text(why).color(Color::RED);
            }
        }
    }

    fn draw_bot(&mut self, ui: &mut Ui) {
        if let Some(problem) = &self.bot.problem {
            ui.text(problem).color(Color::RED);
        }
        match self.bot.stage {
            Stage::NoToken => self.draw_new_bot(ui),
            Stage::Checking | Stage::Preparing => {
                ui.title("Bot");
                ui.text("Talking with Discord…");
            }
            Stage::Invite => self.draw_invite(ui),
            Stage::ChooseServer => self.draw_servers(ui),
            Stage::Ready => self.draw_bot_ready(ui),
        }
        ui.separator();
        if ui.link("Use a webhook instead").clicked() {
            self.forget_token();
            self.typed.clear();
            self.method = Method::Webhook;
            self.is_setting_up = true;
            self.step = Step::Channel;
        }
    }

    fn draw_invite(&mut self, ui: &mut Ui) {
        ui.title("Add the bot to your server");
        ui.text("Open the invite, choose your server and press Authorize. It asks to see, write and manage channels and messages.");
        let invite = self.bot.application.as_ref().map(|application| application.invite());
        ui.row(|ui| {
            if let Some(invite) = invite
                && ui.button("Open the invite").clicked()
            {
                Web.open(invite);
            }
            if ui.button("I added it").clicked() {
                self.bot.look_again();
                self.bot.poll(now_ms());
            }
        });
    }

    fn draw_servers(&mut self, ui: &mut Ui) {
        ui.title("Choose the server");
        ui.text("Each avatar gets its own category there, Message Logger · name, with a channel for its logs and one for each person it whispers with. Only you and the bot can see them.");
        let names: Vec<String> = self.bot.guilds.iter().map(|guild| guild.name.clone()).collect();
        ui.pick_text("Server", &mut self.chosen_server, &names);
        let chosen = self.bot.guilds.iter().find(|guild| guild.name == self.chosen_server).cloned();
        ui.row(|ui| {
            ui.enabled(chosen.is_some(), |ui| {
                if ui.button("Use this server").clicked()
                    && let Some(guild) = &chosen
                {
                    self.bot.choose(guild);
                    self.bot.poll(now_ms());
                }
            });
            if ui.button("Another server").clicked() {
                self.bot.stage = Stage::Invite;
            }
        });
    }

    fn draw_bot_ready(&mut self, ui: &mut Ui) {
        ui.title("Connected");
        let server = format!("{} {}", Hotel.translate("Server:"), self.bot.place.guild_name);
        ui.text(server);
        let people = format!("{} {}", self.bot.people(), Hotel.translate("people with their own channel"));
        ui.text(people).small();
        ui.text("Write in the logs channel to speak in the room, :shout to shout and :w name text to whisper. Write in the channel of a person to whisper to them. Only you, the owner of the bot, are heard.").small();
        self.draw_counts(ui);
        ui.row(|ui| {
            ui.enabled(self.check != Check::Sending, |ui| {
                if ui.button("Send a test").clicked() {
                    self.send_test();
                }
            });
            if ui.button("Change the server").clicked() {
                self.bot.stage = Stage::ChooseServer;
            }
            if ui.button("Disconnect").confirm("Forget the token of the bot?").clicked() {
                self.forget_token();
                self.method = Method::Nothing;
            }
        });
        self.draw_check(ui);
        ui.separator();
        self.draw_route(ui);
    }
}

impl MessageLogger {
    fn draw_new_bot(&mut self, ui: &mut Ui) {
        ui.title("Make your bot");
        ui.text("1. Open the Discord Developer Portal and press New Application. Give it a name, such as Message Logger.");
        ui.text("2. Open Bot, press Reset Token and copy it.");
        ui.text("3. On the same page, turn on Message Content Intent and save.");
        ui.text("4. Paste the token here. It is kept in the folder of the plugin, on this computer only, and only goes to Discord.");
        if ui.button("Open the Developer Portal").clicked() {
            Web.open(PORTAL);
        }
        ui.input("Token of the bot", &mut self.typed).password().placeholder("Paste the token");
        let token = token_of(&self.typed);
        let is_empty = self.typed.trim().is_empty();
        let is_saved = is_empty && !self.keys.token.is_empty();
        if token.is_none() && !is_empty {
            ui.text("This is not a token: copy it again with Reset Token.").color(Color::RED).small();
        } else if is_saved {
            ui.text("A token is saved. Paste another one to change it.").color(Color::GREEN).small();
        }
        ui.enabled(token.is_some() || is_saved, |ui| {
            if ui.button("Connect the bot").clicked() {
                match token {
                    Some(token) => {
                        self.typed.clear();
                        self.set_token(token);
                    }
                    None => self.connect_bot(),
                }
            }
        });
    }

    fn draw_paste(&mut self, ui: &mut Ui) {
        ui.input("Webhook address", &mut self.typed).password().placeholder("https://discord.com/api/webhooks/…");
        let address = webhook_of(&self.typed);
        match (&address, self.typed.trim().is_empty()) {
            (None, false) => {
                ui.text("This is not the address of a webhook: press Copy Webhook URL in Discord and paste it again.")
                    .color(Color::RED)
                    .small();
            }
            (None, true) if !self.keys.webhook.is_empty() => {
                ui.text("A webhook is saved. Paste another one to change it.").color(Color::GREEN).small();
            }
            _ => {}
        }
        ui.enabled(address.is_some(), |ui| {
            if ui.button("Save the webhook").clicked()
                && let Some(address) = address
            {
                self.typed.clear();
                self.set_webhook(address);
            }
        });
        ui.space(6);
        ui.text("It is kept in the folder of the plugin on this computer, apart from its settings, which can be shared.").small();
        ui.text("Keep this address secret: anybody who has it can write in the channel. If it leaks, delete the webhook in Discord and create another.").small();
    }
}

fn draw_channel(ui: &mut Ui) {
    ui.text("1. Open your server in Discord and press + beside a category.");
    ui.text("2. Choose Text, name it, for example hotel-log, and create it.");
    ui.text("3. Hover over the channel, press the gear, then Integrations, Webhooks and New Webhook.");
    ui.text("4. Give the webhook a name and a picture if you like, for example Message Logger.");
    ui.text("5. Press Copy Webhook URL.");
    ui.space(6);
    if ui.link("Discord's guide to webhooks").clicked() {
        Web.open(WEBHOOKS_HELP);
    }
    ui.text("Discord, Canary and PTB webhooks all work. A webhook with ?thread_id writes in that thread.").small();
}
