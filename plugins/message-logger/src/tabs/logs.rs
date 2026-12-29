use plugins::prelude::*;

use crate::MessageLogger;
use crate::calendar::{Calendar, Span};
use crate::groups::blocks;
use crate::query::Query;
use crate::search::Search;
use crate::tabs::draw_blocks;
use crate::time::LocalTime;

const PAGE: usize = 50;
const WINDOW: usize = 100;
const MOST_SHOWN: usize = 150;
const FILES_PER_TICK: usize = 1;
const LIST_HEIGHT: u32 = 300;
const SUGGESTIONS: usize = 6;
const EVERY_ROOM: &str = "Every room";

#[derive(Default)]
pub struct LogsView {
    query: Query,
    span: Span,
    typed_person: String,
    room: String,
    calendar: Calendar,
    is_helping: bool,
    search: Search,
    rows: usize,
    newer_skipped: usize,
    arrived: usize,
}

impl LogsView {
    pub fn only_person(&mut self, name: &str) {
        self.query.people = vec![name.to_owned()];
    }

    fn add_person(&mut self, name: &str) {
        let name = name.trim();
        if !name.is_empty() && !self.query.people.iter().any(|person| person.eq_ignore_ascii_case(name)) {
            self.query.people.push(name.to_owned());
        }
        self.typed_person.clear();
    }

    fn clear_filters(&mut self) {
        self.query = Query::default();
        self.span = Span::default();
        self.typed_person.clear();
        self.room.clear();
        self.calendar = Calendar::default();
    }

    fn has_filters(&self) -> bool {
        self.query != Query::default()
    }

    pub fn is_reading(&self) -> bool {
        self.search.is_reading()
    }

    pub fn read_more(&mut self, journal: &mut crate::journal::Journal) {
        self.search.step(journal, &LocalTime::now(), FILES_PER_TICK);
    }
}

impl MessageLogger {
    pub(crate) fn draw_logs(&mut self, ui: &mut Ui) {
        self.draw_header(ui);
        if self.journal.chunks.is_empty() {
            ui.space(12);
            ui.text("No logs yet. What is said around you appears here.").color(Color::GREY).centred();
            return;
        }
        let local = LocalTime::now();
        self.draw_search_box(ui);
        self.draw_filters(ui, &local);
        self.draw_results(ui, &local);
    }

    fn draw_search_box(&mut self, ui: &mut Ui) {
        let view = &mut self.logs_view;
        ui.row(|ui| {
            ui.input("Search", &mut view.query.text).placeholder("Words, from:name, in:room, is:whisper, before:2030-06-01, -word");
            if ui.link("?").tip("How to search").clicked() {
                view.is_helping = !view.is_helping;
            }
        });
        if view.is_helping {
            ui.group("How to search", |ui| {
                ui.text("Words: every word has to be in the message. \"Two words\" together, -word leaves it out.").small();
                ui.text("from:name and to:name: who said it, and to whom it was whispered. with:name: either of the two.").small();
                ui.text("in:room: rooms whose name has it. is:chat, is:shout, is:whisper, is:bot, is:pet, is:join, is:leave.").small();
                ui.text("on:, before:, after: with today, yesterday or a day such as 2030-06-01.").small();
            });
        }
    }

    fn draw_filters(&mut self, ui: &mut Ui, local: &LocalTime) {
        let view = &mut self.logs_view;
        let mut rooms: Vec<String> = self.journal.rooms().into_iter().map(str::to_owned).collect();
        rooms.insert(0, Hotel.translate(EVERY_ROOM));
        if view.room.is_empty() || !rooms.contains(&view.room) {
            view.room = rooms[0].clone();
        }
        let mut is_turned = false;
        ui.row(|ui| {
            is_turned = ui.choice("Days", &mut view.span).changed();
            ui.pick_text("Room", &mut view.room, &rooms);
        });
        view.query.room = (view.room != rooms[0]).then(|| view.room.clone());
        if is_turned && view.span == Span::Calendar {
            view.calendar.open_at(view.query.days, local);
        }
        if view.span == Span::Calendar {
            view.calendar.draw(ui, &mut view.query.days, &self.journal.days(), local);
        } else {
            view.query.days = view.span.days(local.today);
        }
        let typed = view.typed_person.trim().to_lowercase();
        let suggestions = if typed.is_empty() { Vec::new() } else { self.journal.people_like(&typed, SUGGESTIONS) };
        ui.row(|ui| {
            ui.choice("Show", &mut view.query.shown);
            ui.input("People", &mut view.typed_person).placeholder("Type a name");
        });
        if !suggestions.is_empty() {
            ui.row(|ui| {
                for name in &suggestions {
                    if ui.id(name, |ui| ui.link(format!("+ {name}"))).tip("Add this person").clicked() {
                        view.add_person(name);
                    }
                }
                ui.text("Click a name to add it to the search.").small().color(Color::GREY);
            });
        }
        if !view.query.people.is_empty() {
            let mut removed = None;
            ui.row(|ui| {
                for (at, person) in view.query.people.iter().enumerate() {
                    if ui.id(person, |ui| ui.link(format!("{person} ×"))).tip("Remove").clicked() {
                        removed = Some(at);
                    }
                }
                ui.text("Lines with these people. Click a name to take it away.").small().color(Color::GREY);
            });
            if let Some(at) = removed {
                view.query.people.remove(at);
            }
            if view.query.people.len() > 1 {
                ui.toggle("Only between them", &mut view.query.only_between_them);
            }
        }
    }

    fn draw_results(&mut self, ui: &mut Ui, local: &LocalTime) {
        let view = &mut self.logs_view;
        let before = view.search.hits.len();
        view.search.follow(&view.query, &self.journal, local);
        if view.search.hits.len() < before || view.search.arrived < view.arrived {
            (view.rows, view.newer_skipped, view.arrived) = (0, 0, 0);
        }
        view.search.step(&mut self.journal, local, 0);
        let arrived = view.search.arrived - view.arrived;
        view.arrived = view.search.arrived;
        view.rows = view.rows.max(WINDOW);
        if view.newer_skipped > 0 {
            view.newer_skipped += arrived;
        } else {
            view.rows = (view.rows + arrived).min(MOST_SHOWN);
        }
        view.newer_skipped = view.newer_skipped.min(view.search.hits.len().saturating_sub(view.rows));
        let (from, rows) = (view.newer_skipped, view.rows);
        let is_capped = view.search.is_capped;
        let hits = &view.search.hits;
        let to = (from + rows).min(hits.len());
        let (has_older, has_newer) = (to < hits.len(), from > 0);
        let found = match view.search.progress() {
            Some((read, total)) => {
                format!("{} {}  ·  {} {read} / {total}", hits.len(), Hotel.translate("found"), Hotel.translate("reading"))
            }
            None => format!("{} {}", hits.len(), Hotel.translate("found")),
        };
        let summary = if has_older || has_newer {
            format!("{found}  ·  {} {}-{}, {}", Hotel.translate("showing"), from + 1, to, Hotel.translate("counted from the newest"))
        } else {
            format!("{found}, {}", Hotel.translate("newest at the bottom"))
        };
        let has_filters = view.has_filters();
        let mut is_cleared = false;
        ui.row(|ui| {
            ui.text(summary).small().color(Color::GREY);
            if has_filters && ui.link("Clear the filters").clicked() {
                is_cleared = true;
            }
        });
        if is_cleared {
            view.clear_filters();
            return;
        }
        if hits.is_empty() {
            if view.search.progress().is_none() {
                ui.space(12);
                ui.text(if view.has_filters() { "Nothing found with these filters." } else { "Nothing kept yet." })
                    .color(Color::GREY)
                    .centred();
            }
            return;
        }
        let page = hits[from..to].iter().rev().map(|hit| ((hit.key, hit.index), &hit.entry));
        let grouped = blocks(page, local);
        let mut click = None;
        let mut moved = None;
        let reached_top = ui
            .list(LIST_HEIGHT, |ui| {
                if has_older && ui.link("Show earlier").clicked() {
                    moved = Some(Moved::Older);
                } else if !has_older && is_capped {
                    ui.text("The search keeps only the newest lines. Narrow it to go further back.").small().color(Color::GREY).centred();
                }
                click = draw_blocks(ui, &grouped, local);
                if has_newer {
                    ui.row(|ui| {
                        if ui.link("Show later").clicked() {
                            moved = Some(Moved::Newer);
                        }
                        if ui.link("Back to the newest").clicked() {
                            moved = Some(Moved::Newest);
                        }
                    });
                }
            })
            .from_bottom()
            .reached_top();
        match moved.or((reached_top && has_older).then_some(Moved::Older)) {
            Some(Moved::Older) => {
                let grown = rows + PAGE;
                let dropped = grown.saturating_sub(MOST_SHOWN);
                (view.newer_skipped, view.rows) = (from + dropped, grown - dropped);
            }
            Some(Moved::Newer) => view.newer_skipped = from.saturating_sub(PAGE),
            Some(Moved::Newest) => (view.newer_skipped, view.rows) = (0, WINDOW),
            None => {}
        }
        if let Some(name) = click {
            view.add_person(&name);
        }
    }
}

enum Moved {
    Older,
    Newer,
    Newest,
}
