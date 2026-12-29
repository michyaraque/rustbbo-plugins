pub mod discord;
pub mod logs;
pub mod settings;

use plugins::prelude::*;

use crate::MessageLogger;
use crate::entry::{Entry, Kind};
use crate::groups::Block;
use crate::time::LocalTime;

pub const DISCORD: &str = "Discord";
pub const LOGS: &str = "Logs";
pub const SETTINGS: &str = "Settings";

fn person(ui: &mut Ui, name: &str, click: &mut Option<String>) {
    if ui.link(name).tip("Only this person").clicked() {
        *click = Some(name.to_owned());
    }
}

fn what_happened(entry: &Entry) -> String {
    match entry.kind {
        Kind::Arrived => Hotel.translate(format!("joined room {}", entry.room)),
        Kind::Left => Hotel.translate(format!("left room {}", entry.room)),
        _ => entry.text.clone(),
    }
}

fn line(ui: &mut Ui, entry: &Entry, local: &LocalTime, click: &mut Option<String>) {
    ui.text(local.short_clock(entry.at)).small().color(Color::GREY);
    if !entry.look.figure.is_empty() {
        ui.avatar(&entry.look).face();
    }
    person(ui, &entry.who, click);
    if !entry.to.is_empty() {
        ui.text("›").small().color(Color::GREY);
        person(ui, &entry.to, click);
    }
    let text = ui.text(what_happened(entry));
    let text = match entry.kind {
        Kind::Whisper => text.color(Color::PURPLE).italic(),
        Kind::Bot | Kind::Pet => text.color(Color::GREY),
        Kind::Arrived => text.small().color(Color::BLUE),
        Kind::Left => text.small().color(Color::RED),
        Kind::Say | Kind::Shout | Kind::Test => text,
    };
    if entry.kind == Kind::Shout {
        text.bold();
    }
}

pub fn draw_blocks(ui: &mut Ui, blocks: &[Block], local: &LocalTime) -> Option<String> {
    let mut click = None;
    for block in blocks {
        match block {
            Block::Day(day) => {
                ui.space(4);
                ui.text(local.day_name(*day)).bold().centred();
            }
            Block::Room(room) => {
                ui.text(format!("{} {room}", Hotel.translate("Room:"))).small().color(Color::BLUE);
            }
            Block::Line { spot, entry } => {
                ui.id(spot, |ui| ui.row(|ui| line(ui, entry, local, &mut click)));
            }
        }
    }
    click
}

impl MessageLogger {
    pub(crate) fn draw_panel(&mut self, ui: &mut Ui) {
        if let Some(tab) = self.wanted_tab.take() {
            ui.open_tab(tab);
        }
        ui.tab(LOGS, |ui| self.draw_logs(ui));
        ui.tab(DISCORD, |ui| self.draw_discord(ui));
        ui.tab(SETTINGS, |ui| self.draw_settings(ui));
    }

    pub(crate) fn draw_route(&mut self, ui: &mut Ui) {
        ui.radio("Where messages go", &mut self.route);
    }

    fn draw_status(&mut self, ui: &mut Ui) {
        if self.route.reaches_logs() {
            let kept = format!(
                "{} {}, {} {}",
                self.journal.lines(),
                Hotel.translate("lines kept"),
                self.journal.days().len(),
                Hotel.translate("days")
            );
            ui.text(kept).small();
        } else {
            ui.text("New messages are not kept. What was saved before can still be searched.").small().color(Color::ORANGE);
        }
        if !self.route.reaches_discord() {
            ui.text("Nothing goes to Discord.").small().color(Color::GREY);
        } else if self.problem.is_some() {
            if ui.link("Discord stopped: see why").clicked() {
                self.wanted_tab = Some(DISCORD);
            }
        } else if self.reaches_discord() {
            ui.text("Discord is connected.").small().color(Color::GREEN);
        } else if ui.link("Connect Discord").clicked() {
            self.wanted_tab = Some(DISCORD);
        }
    }

    pub(crate) fn draw_header(&mut self, ui: &mut Ui) {
        ui.row(|ui| {
            self.draw_route(ui);
            ui.column(|ui| self.draw_status(ui));
        });
    }
}
