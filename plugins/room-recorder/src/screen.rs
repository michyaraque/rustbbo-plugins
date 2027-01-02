use std::ops::RangeInclusive;
use std::rc::Rc;

use plugins::prelude::*;
use plugins::ui::Gesture;

use crate::library::Job;
use crate::tape::{Kind, Moment};
use crate::{Recorder, now};

const WIDTH: u32 = 240;
const HEIGHT: u32 = 26;
const RAIL: i32 = 18;
const EDGE: i32 = 7;
const RUN: u32 = WIDTH - 2 * EDGE as u32;
const BEFORE_A_MOMENT: u32 = 1_500;
const MOST_ROWS: usize = 60;
const LIST: u32 = 200;
const LIST_WATCHING: u32 = 238;
const LIST_OF_CLIPS: u32 = 259;
const WHEN: u32 = 36;
const LEAP: f64 = 10_000.0;

const RED: Color = Color::of(0xC62828);
const GREEN: Color = Color::of(0x2E7D32);
const BLUE: Color = Color::of(0x3A7CA5);
const PALE: Color = Color::of(0xB8C4CA);
const QUIET: Color = Color::of(0x666666);
const LIT: Color = Color::of(0xFF5252);
const DARK_RED: Color = Color::of(0x7E1E1E);

enum Wish {
    Play,
    Stop,
    Rename,
    Forget,
}

fn clock(milliseconds: u32) -> String {
    let seconds = milliseconds / 1000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

const fn color_of(kind: Kind) -> Color {
    match kind {
        Kind::Said => BLUE,
        Kind::CameIn => GREEN,
        Kind::Left => RED,
    }
}

fn told(moment: &Moment) -> String {
    match moment.kind {
        Kind::Said => moment.words.to_string(),
        Kind::CameIn => "came in".into(),
        Kind::Left => "left".into(),
    }
}

fn dot(ui: &mut Ui, color: Color) {
    ui.canvas(9, 12, |draw| _ = draw.circle((4, 6), 4).color(color).smooth());
}

fn empty(ui: &mut Ui, title: &str, detail: &str) {
    ui.space(28);
    ui.image(image!("icon.png")).centred();
    ui.space(4);
    ui.text(title).bold().centred();
    ui.text(detail).small().color(QUIET).centred();
}

#[actions]
impl Recorder {
    /// Opens the recorder of the room.
    #[window("Room recorder", width = 400, height = 430)]
    #[command("recorder")]
    #[toolbar("icon.png", "Room recorder", active = self.player.is_some())]
    fn panel(&mut self, ui: &mut Ui) {
        ui.scrollbar(Scrollbar::hidden());
        self.draw_head(ui);
        let clips = if self.clips.is_empty() { "My clips".to_owned() } else { format!("My clips ({})", self.clips.len()) };
        ui.id("tabs", |ui| {
            if std::mem::take(&mut self.shows_clips) {
                ui.open_tab(&clips);
            }
            ui.tab("Replay", |ui| self.draw_recorder(ui));
            ui.tab(clips, |ui| self.draw_clips(ui));
        });
    }

    /// Plays the room again: all of it, or only the last seconds.
    #[command("replay")]
    fn watch_again(&mut self, seconds: Option<u32>) {
        self.watch_from(seconds.map(|seconds| seconds.saturating_mul(1000)));
    }

    /// Keeps a clip of the room: all of it, or only the last seconds.
    #[command("keep")]
    fn keep_this(&mut self, seconds: Option<u32>) {
        self.keep(seconds.map(|seconds| seconds.saturating_mul(1000)), true);
    }

    #[settings]
    fn settings(&mut self, ui: &mut Ui) {
        ui.segments("Remember the last", &mut self.kept);
    }

    #[every(Duration::from_secs(1))]
    fn watch(&mut self) {
        self.tape.start(now() as u32, &self.live);
    }

    #[overlay]
    fn sign(&mut self, over: &mut Overlay) {
        let Some(player) = &self.player else { return };
        let text = format!("  REPLAY  {}  ", clock(player.at as u32 - player.from));
        over.corner(Corner::TopLeft).text(text).color(Color::WHITE).background(RED);
    }

    fn draw_head(&mut self, ui: &mut Ui) {
        let length = self.tape.is_on().then(|| clock(self.tape.length(now() as u32)));
        if self.player.is_some() {
            ui.header("Watching a replay", |_| {}).color(DARK_RED);
        } else {
            ui.header(if length.is_some() { "Live" } else { "Room recorder" }, |ui| {
                if let Some(length) = length {
                    ui.row(|ui| {
                        dot(ui, LIT);
                        ui.text(length).bold().color(Color::WHITE);
                    });
                }
            });
        }
    }

    fn draw_trouble(&mut self, ui: &mut Ui) {
        if !self.trouble.is_empty() && ui.alert(Tone::Warning, &self.trouble).button("OK").clicked() {
            self.trouble.clear();
        }
    }

    fn draw_recorder(&mut self, ui: &mut Ui) {
        if self.player.is_none() && !self.tape.is_on() {
            return empty(ui, "Nothing to replay yet", "Go into a room and it starts recording by itself.");
        }
        let is_saving = matches!(self.job, Some(Job::Save { .. }));
        let (back, can_keep) = (self.span.milliseconds(), self.watched.is_none());
        if self.player.is_none() {
            ui.segments("How far back", &mut self.span);
            ui.row(|ui| {
                if ui.button("Replay").icon(image!("watch.png")).main().tip("The live room waits behind it").clicked() {
                    self.watch_from(back);
                }
                if ui.button("Keep").icon(image!("keep.png")).busy(is_saving).tip("Saves a clip to watch whenever you want").clicked() {
                    self.keep(back, false);
                }
            });
        } else {
            ui.row(|ui| {
                if can_keep && ui.button("Keep this clip").icon(image!("keep.png")).busy(is_saving).clicked() {
                    self.keep(None, false);
                }
                if ui.button("Back to live").danger().clicked() {
                    self.back_to_live();
                }
            });
        }
        self.draw_trouble(ui);
        ui.separator();
        self.draw_moments(ui);
    }

    fn draw_moments(&mut self, ui: &mut Ui) {
        let from = self.player.as_ref().map(|player| player.from).or(self.tape.from()).unwrap_or_default();
        let mut chosen = None;
        let mut draw = |ui: &mut Ui, moments: &mut dyn Iterator<Item = &Moment>| {
            for (row, moment) in moments.take(MOST_ROWS).enumerate() {
                let at = moment.at.saturating_sub(from);
                let look = Look { figure: moment.figure.to_string(), ..Look::default() };
                let line = ui.id((row, moment.at), |ui| {
                    ui.row(|ui| {
                        ui.boxed(|ui| _ = ui.text(clock(at)).small().bold().color(color_of(moment.kind))).padding(0).width(WHEN);
                        ui.avatar(&look).face();
                        ui.text(&moment.who).bold();
                        ui.text(told(moment));
                    })
                });
                if line.tip("Replay this moment").clicked() {
                    chosen = Some(moment.at.saturating_sub(BEFORE_A_MOMENT));
                }
            }
        };
        let is_empty = self.player.as_ref().map_or(self.tape.moments.is_empty(), |player| player.moments.is_empty());
        if is_empty {
            return empty(ui, "Nothing has happened yet", "Whoever talks, comes in or leaves is listed here.");
        }
        let height = if self.player.is_some() { LIST_WATCHING } else { LIST };
        let list = ui.list(height, |ui| match &self.player {
            Some(player) => draw(ui, &mut player.moments.iter().rev()),
            None => draw(ui, &mut self.tape.moments.iter().rev()),
        });
        _ = list.scrollbar(Scrollbar::new());
        if let Some(at) = chosen {
            if self.player.is_none() {
                self.watch_from(None);
            }
            self.jump(f64::from(at));
        }
    }

    fn draw_clips(&mut self, ui: &mut Ui) {
        self.draw_trouble(ui);
        if self.clips.is_empty() {
            return empty(ui, "You have no clips yet", "Press Keep in the Replay tab, or write :keep 30");
        }
        let (loading, part) = match &self.job {
            Some(job @ Job::Load { id, .. }) => (Some(*id), job.part()),
            _ => (None, 0.0),
        };
        let mut wish = None;
        let here = Hotel.name();
        let list = ui.list(LIST_OF_CLIPS, |ui| {
            for clip in &self.clips {
                let is_shown = self.watched == Some(clip.id);
                let is_from_here = clip.hotel == here;
                let detail = if !is_from_here {
                    "Kept in another hotel".to_owned()
                } else if loading == Some(clip.id) {
                    format!("Loading… {} %", (part * 100.0) as u32)
                } else {
                    format!("{} · {}", clock(clip.length), clip.when)
                };
                let item = ui.id(clip.id, |ui| {
                    ui.item(&clip.name, |ui| {
                        let (icon, tip) = if is_shown { (image!("stop.png"), "Stop") } else { (image!("watch.png"), "Replay") };
                        if is_from_here && ui.button("").icon(icon).main().tip(tip).clicked() {
                            wish = Some((clip.clone(), if is_shown { Wish::Stop } else { Wish::Play }));
                        }
                        if ui.button("").icon(image!("rename.png")).tip("Rename").clicked() {
                            wish = Some((clip.clone(), Wish::Rename));
                        }
                        if ui.button("").icon(image!("bin.png")).tip("Delete").confirm(format!("Delete the clip {}?", clip.name)).clicked() {
                            wish = Some((clip.clone(), Wish::Forget));
                        }
                    })
                    .detail(detail)
                    .icon(Icon::from(image!("icon.png")))
                    .active(is_shown)
                });
                if item.tip(&clip.room).clicked() && wish.is_none() && !is_shown && is_from_here {
                    wish = Some((clip.clone(), Wish::Play));
                }
            }
        });
        _ = list.scrollbar(Scrollbar::new());
        ui.text(format!("Space used: {} %", self.space_used())).small().color(QUIET);
        match wish {
            Some((clip, Wish::Play)) => self.play(clip.id),
            Some((_, Wish::Stop)) => self.back_to_live(),
            Some((clip, Wish::Rename)) => self.ask_name(&clip),
            Some((clip, Wish::Forget)) => self.forget(clip.id),
            None => {}
        }
    }

    #[panel(Panel::Bottom, "Room recorder", if self.player.is_some())]
    fn bar(&mut self, ui: &mut Ui) {
        let Some(player) = &self.player else { return };
        let (from, to, at, moments) = (player.from, player.to, player.at, Rc::clone(&player.moments));
        let length = f64::from((to - from).max(1));
        let (is_paused, speed) = (self.is_paused, self.speed);
        let (watched, whole) = (clock((at as u32).saturating_sub(from)), clock(to - from));
        let mut leap = None;
        ui.row(|ui| {
            if ui.button("").icon(image!("back.png")).tip("Back 10 seconds").clicked() {
                leap = Some(at - LEAP);
            }
            let (icon, tip) = if is_paused { (image!("play.png"), "Play") } else { (image!("pause.png"), "Pause") };
            if ui.button("").icon(icon).tip(tip).clicked() {
                self.pause(!is_paused);
            }
            if ui.button("").icon(image!("forward.png")).tip("Forward 10 seconds").clicked() {
                leap = Some(at + LEAP);
            }
            leap = draw_rail(ui, from..=to, at, &moments).map(|part| f64::from(from) + part * length).or(leap);
            ui.text(format!("{watched} / {whole}"));
            if ui.button(speed.name()).tip("Speed").clicked() {
                self.speed = speed.next();
            }
            if ui.button("Live").danger().tip("Back to live").clicked() {
                self.back_to_live();
            }
        });
        if let Some(to) = leap {
            self.jump(to);
        }
    }
}

fn draw_rail(ui: &mut Ui, all: RangeInclusive<u32>, at: f64, moments: &[Moment]) -> Option<f64> {
    let from = f64::from(*all.start());
    let length = (f64::from(*all.end()) - from).max(1.0);
    let place = |moment: f64| ((moment - from) / length * f64::from(RUN)) as i32 + EDGE;
    let touch = ui
        .canvas(WIDTH, HEIGHT, |draw| {
            for moment in moments.iter().filter(|moment| all.contains(&moment.at)) {
                draw.rect((place(f64::from(moment.at)), 3), (2, 8)).color(color_of(moment.kind));
            }
            draw.rect((EDGE, RAIL - 2), (RUN, 5)).color(PALE).round(2);
            draw.rect((EDGE, RAIL - 2), ((place(at) - EDGE).max(1) as u32, 5)).color(RED).round(2);
            draw.circle((place(at), RAIL), 6).color(Color::WHITE).smooth();
        })
        .touched()?;
    let is_held = matches!(touch.gesture, Gesture::Pressed | Gesture::Dragged);
    is_held.then(|| f64::from(touch.at.x - EDGE) / f64::from(RUN))
}
