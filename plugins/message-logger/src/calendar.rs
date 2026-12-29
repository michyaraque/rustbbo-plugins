use std::collections::BTreeSet;

use plugins::prelude::*;

use crate::time::{LocalTime, date_of, days_in_month, days_since_1970, weekday_from_monday};

fn weekdays() -> [String; 7] {
    [
        Hotel.translate("Mo"),
        Hotel.translate("Tu"),
        Hotel.translate("We"),
        Hotel.translate("Th"),
        Hotel.translate("Fr"),
        Hotel.translate("Sa"),
        Hotel.translate("Su"),
    ]
}

fn month_name(month: i64) -> String {
    match month {
        1 => Hotel.translate("January"),
        2 => Hotel.translate("February"),
        3 => Hotel.translate("March"),
        4 => Hotel.translate("April"),
        5 => Hotel.translate("May"),
        6 => Hotel.translate("June"),
        7 => Hotel.translate("July"),
        8 => Hotel.translate("August"),
        9 => Hotel.translate("September"),
        10 => Hotel.translate("October"),
        11 => Hotel.translate("November"),
        _ => Hotel.translate("December"),
    }
}

pub fn describe(days: Option<(i64, i64)>, local: &LocalTime) -> String {
    match days {
        None => Hotel.translate("Every day"),
        Some((from, to)) if from == to => local.day_name(from),
        Some((from, to)) => format!("{} - {}", local.day_name(from), local.day_name(to)),
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
pub enum Span {
    #[default]
    #[label("Every day")]
    Every,
    Today,
    Yesterday,
    #[label("Last 7 days")]
    Week,
    #[label("Last 30 days")]
    Month,
    #[label("Pick on the calendar")]
    Calendar,
}

impl Span {
    pub fn days(self, today: i64) -> Option<(i64, i64)> {
        match self {
            Span::Every | Span::Calendar => None,
            Span::Today => Some((today, today)),
            Span::Yesterday => Some((today - 1, today - 1)),
            Span::Week => Some((today - 6, today)),
            Span::Month => Some((today - 29, today)),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Calendar {
    year: i64,
    month: i64,
    first_picked: Option<i64>,
}

impl Calendar {
    fn show_month_of(&mut self, day: i64) {
        let (year, month, _) = date_of(day);
        (self.year, self.month) = (year, month);
    }

    fn month_after(&self, months: i64) -> i64 {
        (self.year * 12 + self.month - 1 + months).rem_euclid(12) + 1
    }

    fn turn(&mut self, months: i64) {
        let index = self.year * 12 + self.month - 1 + months;
        (self.year, self.month) = (index.div_euclid(12), index.rem_euclid(12) + 1);
    }

    fn pick(&mut self, day: i64, days: &mut Option<(i64, i64)>) {
        match self.first_picked.take() {
            Some(first) => *days = Some((first.min(day), first.max(day))),
            None => {
                self.first_picked = Some(day);
                *days = Some((day, day));
            }
        }
    }

    pub fn open_at(&mut self, days: Option<(i64, i64)>, local: &LocalTime) {
        self.first_picked = None;
        self.show_month_of(days.map_or(local.today, |(_, to)| to));
    }

    pub fn draw(&mut self, ui: &mut Ui, days: &mut Option<(i64, i64)>, with_logs: &BTreeSet<i64>, local: &LocalTime) {
        if self.year == 0 {
            self.open_at(*days, local);
        }
        let first = days_since_1970(self.year, self.month, 1);
        let length = days_in_month(self.year, self.month);
        let mut picked = None;
        ui.group("", |ui| {
            ui.row(|ui| {
                if ui.link(format!("‹ {}", month_name(self.month_after(-1)))).tip("Month before").clicked() {
                    self.turn(-1);
                }
                ui.text(format!("{} {}", month_name(self.month), self.year)).bold().centred();
                if ui.link(format!("{} ›", month_name(self.month_after(1)))).tip("Month after").clicked() {
                    self.turn(1);
                }
            });
            ui.grid(7, |ui| {
                for weekday in weekdays() {
                    ui.text(weekday).small().bold().color(Color::GREY).centred();
                }
                for _ in 0..weekday_from_monday(first) {
                    ui.text("").small();
                }
                for day in first..first + length {
                    let number = (day - first + 1).to_string();
                    let is_chosen = days.is_some_and(|(from, to)| (from..=to).contains(&day));
                    if !with_logs.contains(&day) {
                        ui.text(number).small().color(Color::GREY).centred();
                        continue;
                    }
                    let clicked = ui.id(day, |ui| {
                        ui.row(|ui| {
                            let shown = ui.text(number).centred();
                            if is_chosen {
                                shown.bold().color(Color::BLUE);
                            } else if day == local.today {
                                shown.bold();
                            }
                        })
                        .clicked()
                    });
                    if clicked {
                        picked = Some(day);
                    }
                }
            });
            let hint = if self.first_picked.is_some() {
                "Click another day to see every day between them."
            } else {
                "Click a day with logs, or two days for the days between them."
            };
            ui.row(|ui| {
                ui.text(describe(*days, local)).small().bold();
                ui.text(hint).small().color(Color::GREY);
            });
        });
        if let Some(day) = picked {
            self.pick(day, days);
        }
    }
}
