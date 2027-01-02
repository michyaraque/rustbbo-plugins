//! The main Habbo Classic window of the plugin.

use std::path::Path;
use std::time::Duration;

use plugins::prelude::*;
use plugins::ui::{Canvas, CanvasPart};

use crate::journal::{DEFAULT_LETTERS, MAX_LETTERS, MIN_LETTERS};
use crate::letters::{cut, width, wrap};
use crate::library::{Entry, Row, split};
use crate::list::{List, Shape, soft_box};
use crate::post_config::FurniOverride;
use crate::script::Weight;
use crate::stock::Need;
use crate::waiting::draw_waiting;
use crate::{Presets, tidy};

const ROOT: &str = "No folder";
const NEW_FOLDER: &str = "New folder...";
const DELETE: &str = "Delete this preset...";
const NOTHING_CHOSEN: &str = "Choose a preset";
const INDENT: i32 = 14;
const KILOBYTE: u64 = 1_024;
/// What stands for the size of a file that is not read yet.
const LEFT: &str = "json";
const LONGEST_NAME: usize = 80;
/// The log grows several times each second while it builds, and to draw its lines is most of what the window takes.
const LOG_AGAIN: Duration = Duration::from_secs(1);
/// Show the full in-memory journal (up to `Journal::MOST_LINES`) so users can scroll back to the start.
const MOST_LOGGED: usize = 6_000;

const PRESETS: Shape = Shape { width: 290, height: 386, row: 22, count: 0 };
const NEEDS: Shape = Shape { width: 338, height: 254, row: 30, count: 0 };
const LOG_WIDTH: i32 = 656;
const LOG_HEIGHT: i32 = 356;
const LOG_TEXT_WIDTH: i32 = 640;
const CONFIG: Shape = Shape { width: 298, height: 270, row: 22, count: 0 };
const PREVIEW: (i32, i32) = (302, 330);
const STATUS: i32 = 970;
const HEADING: i32 = 176;

const TITLE: Color = Color::of(0x39_7a_91);
const QUIET: Color = Color::of(0x5a_5a_5a);
const LOGGED: Color = Color::of(0x3c_3c_3c);
const MISSING: Color = Color::of(0xb3_26_1e);
const CHOSEN: Color = Color::of(0xc3_d8_df);
const ACCENT: Color = Color::of(0x2a_7d_46);

#[view("panel.html")]
pub struct Page;

#[view("picker.html")]
pub struct Picker;

#[view("carrier.html")]
pub struct Carrier;

#[view("placer.html")]
pub struct Placer;

#[view("follower.html")]
pub struct Follower;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Preview,
    Settings,
    Log,
    Config,
}

impl Side {
    fn toggle(&mut self, other: Self) {
        *self = if *self == other { Self::Preview } else { other };
    }
}

/// What of the room is saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Area,
    /// The furni that the player clicks.
    Furni,
    Room,
}

/// What the player did in the window, to do it when the window is drawn.
enum Touch {
    Row(usize),
    ConfigRow(usize),
    ConfigBind,
    ConfigSkip,
    ConfigClear,
    ImportJson,
    CopyJson,
    CopyLog,
    ReloadRoom,
    Folder(String),
    NamedFolder,
    NewFolder,
    Delete,
    Drop,
    DropAnywhere,
    Usual,
    Build,
    Stop,
    RoomPreview,
    Save(What),
}

#[derive(Default)]
pub struct Lists {
    pub presets: List,
    needs: List,
    log: List,
    config: List,
    /// Up to which line the log is shown, and since when. It stands still while an older one is being read.
    logged: usize,
    logged_at: Duration,
    /// Font size of log lines (`0` means `DEFAULT_LETTERS`).
    log_size: u32,
    /// When true, the log view filters to errors (`!`) and section headers (`==`).
    log_errors_only: bool,
    is_over_heading: bool,
}

impl Lists {
    fn log_font(&self) -> u32 {
        if self.log_size == 0 { DEFAULT_LETTERS } else { self.log_size.clamp(MIN_LETTERS, MAX_LETTERS) }
    }

    fn log_shape(&self, count: usize) -> Shape {
        let row = self.log_font() as i32 + 5;
        Shape { width: LOG_WIDTH, height: LOG_HEIGHT, row, count }
    }
    pub fn show_needs_from_the_top(&mut self) {
        self.needs.go_to_top();
        self.config.go_to_top();
    }

    /// Shows the end of the log, that begins again.
    pub fn show_new_log(&mut self) {
        self.logged = 0;
        self.log.go_to_top();
    }

    /// Whether the player is going through one of them, which leaves no time for much more.
    pub fn are_moving(&self, now: Duration) -> bool {
        [&self.presets, &self.needs, &self.log, &self.config].iter().any(|list| list.is_turning(now))
    }
}

/// What the player did in a list. The wheel is always told, or some of its steps would be lost. While the list rests, the client
/// does not tell where the pointer goes, and while something is being done there is no time to follow it.
fn told(drawn: Canvas, listens: bool, is_working: bool) -> Option<CanvasTouch> {
    if listens && !is_working { drawn.follow_pointer().follow_wheel().touched() } else { drawn.follow_wheel().touched() }
}

fn right(draw: &mut Sketch, text: &str, (end, y): (i32, i32), color: Color) {
    draw.text(text, (end - width(text, 11, false), y)).size(11).color(color);
}

fn size(length: u64) -> String {
    format!("{} KB", length.div_ceil(KILOBYTE))
}

fn draw_folder(draw: &mut Sketch, (name, depth): (&str, i32), (count, is_open): (usize, bool), y: i32) {
    let arrow = if is_open { "arrow_down_black_png" } else { "arrow_right_black_png" };
    let by = (INDENT * depth).min(98);
    draw.client_image(arrow, (if is_open { 7 } else { 9 } + by, if is_open { y + 9 } else { y + 7 }));
    draw.text(cut(split(name).1, 196 - by, 12, true), (22 + by, y + 3)).bold().color(TITLE);
    right(draw, &count.to_string(), (272, y + 4), QUIET);
}

fn draw_preset(draw: &mut Sketch, (title, depth): (&str, i32), (fact, is_chosen): (&str, bool), y: i32) {
    if is_chosen {
        soft_box(draw, (0, y), (278, 22), (CHOSEN, None));
    }
    let by = (INDENT * depth).min(105);
    draw.text(cut(title, 210 - by, 12, false), (8 + by, y + 3));
    right(draw, fact, (272, y + 4), QUIET);
}

fn draw_need(draw: &mut Sketch, need: &Need, y: i32) {
    let Need { class, name, wanted, missing } = need;
    let (color, quiet) = if *missing > 0 { (MISSING, MISSING) } else { (Color::BLACK, QUIET) };
    draw.furni_icon(class, (18, y + 15));
    draw.text(cut(name, 206, 11, false), (40, y + 7)).size(11).color(color);
    let count = if *missing > 0 { Hotel.translate(format!("{} of {wanted}", wanted - missing)) } else { wanted.to_string() };
    right(draw, &count, (320, y + 7), quiet);
}

impl Presets {
    fn draw_presets(&mut self, canvas: &mut CanvasPart) -> Option<Touch> {
        let shape = Shape { count: self.rows.len(), ..PRESETS };
        let is_search = !self.words.trim().is_empty();
        let chosen = self.chosen.as_ref().map(|chosen| chosen.name.as_str()).or(self.opening.as_deref());
        let library = &self.library;
        let list = &mut self.lists.presets;
        let seen: Vec<_> = list.rows(shape).filter_map(|(index, y)| Some((self.rows.get(index)?, y))).collect();
        let fact_of = |row: &Row| match row {
            Row::Preset { index, .. } => library.entries.get(*index).map(|entry| size(entry.bytes)),
            _ => Some(LEFT.to_owned()),
        };
        let named: Vec<_> = seen.iter().map(|(row, _)| (row, library.name_of(row), fact_of(row))).collect();
        let drawn = canvas.draw(|draw| {
            draw.layer((list.sight(shape), named, is_search, chosen), |draw| {
                for (row, y) in &seen {
                    match row {
                        Row::Folder { name, depth, count, is_open } => {
                            draw_folder(draw, (name, *depth as i32), (*count, *is_open), *y);
                        }
                        Row::Preset { .. } | Row::Left { .. } => {
                            let (Some(name), Some(fact)) = (library.name_of(row), fact_of(row)) else { continue };
                            let depth = if let Row::Preset { depth, .. } = row { *depth as i32 } else { 0 };
                            let title = if is_search { name } else { split(name).1 };
                            draw_preset(draw, (title, depth), (&fact, chosen == Some(name)), *y);
                        }
                    }
                }
                list.draw_over(draw, shape, |index| library.name_of(self.rows.get(index)?).map(str::to_owned));
            });
        });
        let touch = told(drawn, list.listens(), self.work.is_some())?;
        let row = list.follow(&touch, shape, Clock.open_for());
        list.rest(&touch, |plugin| &mut plugin.lists.presets);
        row.map(Touch::Row)
    }

    fn draw_needs(&mut self, canvas: &mut CanvasPart) {
        if self.opening.is_some() {
            canvas.draw(|draw| draw_waiting(draw, (0, 0), (NEEDS.width, NEEDS.height)));
            return;
        }
        let needs = self.chosen.as_ref().map_or(&[][..], |chosen| &chosen.needs);
        let shape = Shape { count: needs.len(), ..NEEDS };
        let list = &mut self.lists.needs;
        let seen: Vec<_> = list.rows(shape).filter_map(|(index, y)| Some((needs.get(index)?, y))).collect();
        let drawn = canvas.draw(|draw| {
            draw.layer((list.sight(shape), &seen), |draw| {
                for (need, y) in &seen {
                    draw_need(draw, need, *y);
                }
                list.draw_over(draw, shape, |index| needs.get(index).map(|need| format!("{} ({})", need.name, need.class)));
            });
        });
        if let Some(touch) = told(drawn, list.listens(), self.work.is_some()) {
            list.follow(&touch, shape, Clock.open_for());
            list.rest(&touch, |plugin| &mut plugin.lists.needs);
        }
    }

    fn draw_config_list(&mut self, canvas: &mut CanvasPart) -> Option<Touch> {
        let Some(chosen) = &self.chosen else {
            canvas.draw(|draw| _ = draw.text(Hotel.translate(NOTHING_CHOSEN), (6, 8)).color(QUIET));
            return None;
        };
        let count = chosen.model.furni.len();
        let shape = Shape { count, ..CONFIG };
        let selected = self.config_row;
        let list = &mut self.lists.config;
        let post = &self.post_config;
        let rows: Vec<_> = list
            .rows(shape)
            .filter_map(|(index, y)| {
                let piece = chosen.model.furni.get(index)?;
                let class = chosen.model.classes.get(piece.class).map(|(c, _)| &**c).unwrap_or("?");
                let badge = match post.get(piece.id) {
                    Some(FurniOverride::ReuseExisting(id)) => (format!("#{id}"), ACCENT),
                    Some(FurniOverride::SubstituteClass(other)) => (other.clone(), TITLE),
                    Some(FurniOverride::Skip) => (Hotel.translate("Skip"), MISSING),
                    None => (String::new(), QUIET),
                };
                Some((index, y, piece.id, class.to_owned(), badge))
            })
            .collect();
        let key: Vec<_> = rows.iter().map(|(i, _, id, c, (b, _))| (*i, *id, c.clone(), b.clone())).collect();
        let drawn = canvas.draw(|draw| {
            draw.layer((list.sight(shape), key, selected), |draw| {
                for (index, y, id, class, (badge, badge_color)) in &rows {
                    if selected == Some(*index) {
                        soft_box(draw, (0, *y), (284, 22), (CHOSEN, None));
                    }
                    let label = format!("#{id} {class}");
                    draw.text(cut(&label, 200, 11, false), (6, *y + 4)).size(11);
                    if !badge.is_empty() {
                        right(draw, badge, (280, *y + 4), *badge_color);
                    }
                }
                list.draw_over(draw, shape, |index| {
                    let piece = chosen.model.furni.get(index)?;
                    let class = chosen.model.classes.get(piece.class).map(|(c, _)| &**c).unwrap_or("?");
                    Some(format!("#{} {} ({}, {})", piece.id, class, piece.at.x, piece.at.y))
                });
            });
        });
        let touch = told(drawn, list.listens(), self.work.is_some())?;
        let row = list.follow(&touch, shape, Clock.open_for());
        list.rest(&touch, |plugin| &mut plugin.lists.config);
        row.map(Touch::ConfigRow)
    }

    fn draw_log(&mut self, page: &mut Page) -> Option<Touch> {
        let is_working = self.work.is_some();
        let font = self.lists.log_font();
        let only_errors = self.lists.log_errors_only;
        page.log_all_button.enable(only_errors);
        page.log_errors_button.enable(!only_errors);
        page.log_smaller_button.enable(font > MIN_LETTERS);
        page.log_larger_button.enable(font < MAX_LETTERS);
        page.log_copy_button.enable(self.journal.count() > 0);
        let mut refilter = false;
        if page.log_all_button.clicked() {
            self.lists.log_errors_only = false;
            refilter = true;
        } else if page.log_errors_button.clicked() {
            self.lists.log_errors_only = true;
            refilter = true;
        } else if page.log_smaller_button.clicked() {
            self.lists.log_size = font.saturating_sub(1).max(MIN_LETTERS);
            refilter = true;
        } else if page.log_larger_button.clicked() {
            self.lists.log_size = (font + 1).min(MAX_LETTERS);
            refilter = true;
        }
        let font = self.lists.log_font();
        let only_errors = self.lists.log_errors_only;
        let (journal, lists, now) = (&self.journal, &mut self.lists, Clock.open_for());
        let before_count = journal.view(lists.logged, MOST_LOGGED, only_errors).len();
        let is_at_end = lists.log.is_at_end(lists.log_shape(before_count));
        if refilter || (lists.logged != journal.count() && is_at_end && (!is_working || now >= lists.logged_at + LOG_AGAIN)) {
            (lists.logged, lists.logged_at) = (journal.count(), now);
            let next_count = journal.view(lists.logged, MOST_LOGGED, only_errors).len();
            lists.log.go_to_end(lists.log_shape(next_count));
        }
        let lines = journal.view(lists.logged, MOST_LOGGED, only_errors);
        let shape = lists.log_shape(lines.len());
        let list = &mut lists.log;
        let seen: Vec<_> = list.rows(shape).filter_map(|(index, y)| Some((*lines.get(index)?, y))).collect();
        let drawn = page.log_lines.draw(|draw| {
            draw.layer((list.sight(shape), font, only_errors, &seen), |draw| {
                for (line, y) in &seen {
                    let color = match line.weight {
                        Weight::Trouble => MISSING,
                        Weight::Title => TITLE,
                        Weight::Line | Weight::Detail => LOGGED,
                    };
                    let shown = cut(&line.text, LOG_TEXT_WIDTH, font, false);
                    draw.text(shown, (3, y + 1)).size(font).color(color);
                }
                list.draw_over(draw, shape, |index| lines.get(index).map(|line| line.text.clone()));
            });
        });
        if let Some(touch) = told(drawn, list.listens(), is_working) {
            list.follow(&touch, shape, now);
            list.rest(&touch, |plugin| &mut plugin.lists.log);
        }
        page.log_copy_button.clicked().then_some(Touch::CopyLog)
    }

    /// The name of the preset and what it has. With the pointer over it, its whole name.
    fn draw_heading(&mut self, canvas: &mut CanvasPart) {
        let name = self.chosen.as_ref().map(|chosen| chosen.name.clone()).or_else(|| self.opening.clone());
        let entry = name.as_deref().and_then(|name| self.library.entry(name));
        let extras = self.chosen.as_ref().map(|chosen| {
            let mut tags = Vec::new();
            if chosen.model.has_room_layout {
                tags.push("F");
            }
            if chosen.model.has_room_settings {
                tags.push("S");
            }
            if chosen.model.has_group {
                tags.push("G");
            }
            if tags.is_empty() { String::new() } else { format!(" [{}]", tags.join("+")) }
        });
        let facts = entry.map(|Entry { furni, wired, width, length, .. }| {
            let base = Hotel.translate(match (width, length) {
                (0, _) | (_, 0) => format!("{furni} furni on the walls"),
                _ => format!("{furni} furni, {wired} wired, {width} x {length}"),
            });
            format!("{base}{}", extras.as_deref().unwrap_or_default())
        });
        let is_over = self.lists.is_over_heading;
        let drawn = canvas.draw(|draw| match &name {
            Some(name) if is_over => {
                for (index, line) in (0..).zip(wrap(name, HEADING, 11).iter().take(2)) {
                    draw.text(line, (0, 2 + index * 15)).size(11).color(TITLE);
                }
            }
            name => {
                let title = name.as_deref().map_or_else(|| Hotel.translate(NOTHING_CHOSEN), |name| split(name).1.to_owned());
                draw.text(cut(&title, HEADING, 13, true), (0, 0)).size(13).bold().color(TITLE);
                draw.text(cut(facts.as_deref().unwrap_or_default(), HEADING, 11, false), (0, 18)).size(11).color(QUIET);
            }
        });
        if let Some(touch) = drawn.follow_pointer().touched() {
            self.lists.is_over_heading = touch.gesture != Gesture::Left;
        }
    }

    /// What it is doing, or the last thing it said.
    pub fn line(&self) -> String {
        match &self.work {
            Some(work) => Hotel.translate(work.job.line()),
            None => self.said.iter().map(|line| Hotel.translate(line)).collect::<Vec<_>>().join(" "),
        }
    }

    fn draw_folders(&mut self, page: &mut Page) -> Option<Touch> {
        let name = self.chosen.as_ref().map(|chosen| chosen.name.clone());
        let is_free = self.work.is_none();
        let visible = self.side != Side::Log;
        self.names_folder &= name.is_some();
        page.folder_label.show(visible && name.is_some());
        page.folder_menu.show(visible && name.is_some() && !self.names_folder);
        page.folder_menu.enable(is_free);
        page.folder_box.show(visible && self.names_folder);
        page.folder_done.show(visible && self.names_folder);
        page.folder_name.input(&mut self.folder_name);
        let name = name?;
        let called = |own: &str| Hotel.translate(own);
        let folders = &self.library.folders;
        let options: Vec<String> =
            std::iter::once(called(ROOT)).chain(folders.iter().cloned()).chain([called(NEW_FOLDER), called(DELETE)]).collect();
        let folder = split(&name).0;
        let mut picked = if folder.is_empty() { called(ROOT) } else { folder.to_owned() };
        if page.folder_menu.pick_text(&mut picked, &options) {
            let at = options.iter().position(|option| *option == picked)?;
            return Some(match at.checked_sub(folders.len() + 1) {
                Some(0) => Touch::NewFolder,
                Some(_) => Touch::Delete,
                None if at == 0 => Touch::Folder(String::new()),
                None => Touch::Folder(picked),
            });
        }
        page.folder_done.clicked().then_some(Touch::NamedFolder)
    }

    fn draw_settings(&mut self, page: &mut Page) -> Option<Touch> {
        let is_free = self.work.is_none();
        let settings = &mut self.settings;
        settings.pick_tile(&mut page.tile_menu);
        settings.pick_placing(&mut page.placing_menu);
        settings.pick_moving(&mut page.moving_menu);
        settings.pick_wired(&mut page.wired_menu);
        settings.pick_checks(&mut page.checks_menu);
        page.skip_checkbox.toggle(&mut settings.skips_missing);
        page.wired_checkbox.toggle(&mut settings.sets_wired);
        let reuse_changed = page.room_furni_checkbox.toggle(&mut settings.use_room_furni);
        page.room_settings_checkbox.toggle(&mut settings.apply_room_settings);
        page.floorplan_checkbox.toggle(&mut settings.apply_floorplan);
        page.furni_vars_checkbox.toggle(&mut settings.saves_furni_vars);
        for menu in [&mut page.tile_menu, &mut page.placing_menu, &mut page.moving_menu, &mut page.wired_menu, &mut page.checks_menu] {
            menu.enable(is_free);
        }
        for box_ui in [
            &mut page.skip_checkbox,
            &mut page.wired_checkbox,
            &mut page.room_furni_checkbox,
            &mut page.room_settings_checkbox,
            &mut page.floorplan_checkbox,
            &mut page.furni_vars_checkbox,
        ] {
            box_ui.enable(is_free);
        }
        page.usual_button.enable(is_free);
        page.reload_button.enable(is_free && Room.info().is_some());
        if reuse_changed {
            self.count_again();
        }
        if page.usual_button.clicked() {
            return Some(Touch::Usual);
        }
        page.reload_button.clicked().then_some(Touch::ReloadRoom)
    }

    fn draw_config_panel(&mut self, page: &mut Page) -> Option<Touch> {
        let is_free = self.work.is_none();
        let has_row = self.chosen.as_ref().is_some_and(|c| self.config_row.is_some_and(|r| r < c.model.furni.len()));
        let row_touch = self.draw_config_list(&mut page.config_lines);
        page.config_bind_button.enable(is_free && has_row && Room.info().is_some());
        page.config_skip_button.enable(is_free && has_row);
        page.config_clear_button.enable(is_free && !self.post_config.is_empty());
        row_touch
            .or_else(|| page.config_bind_button.clicked().then_some(Touch::ConfigBind))
            .or_else(|| page.config_skip_button.clicked().then_some(Touch::ConfigSkip))
            .or_else(|| page.config_clear_button.clicked().then_some(Touch::ConfigClear))
    }

    fn draw_sides(&mut self, page: &mut Page) -> Option<Touch> {
        let is_log = self.side == Side::Log;
        let show_mid = !is_log;
        page.need_box.show(show_mid);
        page.part_label.show(show_mid);
        page.part_menu.show(show_mid);
        page.turn_menu.show(show_mid);
        page.source_label.show(show_mid);
        page.source_menu.show(show_mid);
        page.drop_button.show(show_mid);
        page.free_button.show(show_mid);
        page.new_label.show(show_mid);
        page.walls_checkbox.show(show_mid);
        page.walls_label.show(show_mid);
        page.name_box.show(show_mid);
        page.settings_box.show(self.side == Side::Settings);
        page.log_box.show(is_log);
        page.config_box.show(self.side == Side::Config);
        page.preview_box.show(self.side == Side::Preview);
        let mut touch = None;
        match self.side {
            Side::Settings => touch = self.draw_settings(page),
            Side::Config => touch = self.draw_config_panel(page),
            Side::Log => touch = self.draw_log(page),
            Side::Preview => {
                self.preview.draw(&mut page.preview, PREVIEW, self.opening.is_some());
                page.preview_out_button.enable(self.preview.can_zoom_out(PREVIEW));
                page.preview_in_button.enable(self.preview.can_zoom_in());
                page.preview_center_button.enable(!self.preview.is_empty());
                page.preview_view_button.enable(!self.preview.is_empty() && (!self.preview.is_real() || self.preview.can_overview(PREVIEW)));
                page.preview_view_button.text(if self.preview.is_real() { "Overview" } else { "Real furni" });
                page.preview_room_button.enable(self.work.is_none() && self.chosen.is_some() && Room.info().is_some());
                if page.preview_out_button.clicked() {
                    self.preview.zoom_step(-1, PREVIEW);
                } else if page.preview_in_button.clicked() {
                    self.preview.zoom_step(1, PREVIEW);
                } else if page.preview_center_button.clicked() {
                    self.preview.center_real(PREVIEW);
                } else if page.preview_view_button.clicked() {
                    self.preview.toggle_view(PREVIEW);
                } else if page.preview_room_button.clicked() {
                    touch = Some(Touch::RoomPreview);
                }
            }
        }
        if page.settings_button.clicked() {
            self.side.toggle(Side::Settings);
        }
        if page.log_button.clicked() {
            self.side.toggle(Side::Log);
        }
        if page.config_button.clicked() {
            self.side.toggle(Side::Config);
        }
        touch
    }

    fn draw_building(&mut self, page: &mut Page) -> Option<Touch> {
        let (is_free, drop) = (self.work.is_none(), self.drop_tile());
        page.import_json_button.enable(is_free);
        page.copy_json_button.enable(is_free && self.chosen.is_some());
        if page.source_menu.choice(&mut self.settings.source) {
            self.count_again();
        }
        page.source_menu.enable(is_free);
        if page.part_menu.choice(&mut self.settings.part) {
            self.count_again();
        }
        page.part_menu.enable(is_free);
        self.is_changed |= page.turn_menu.choice(&mut self.turn);
        page.turn_menu.enable(is_free && self.chosen.is_some());
        page.drop_button.text(match drop {
            Some((x, y)) => format!("Furni drop at {x}, {y}"),
            None => "Choose where the furni drop".into(),
        });
        page.drop_button.enable(is_free && Room.info().is_some());
        page.free_button.enable(is_free && drop.is_some());
        page.build_button.enable(is_free && self.chosen.is_some());
        page.stop_button.enable(!is_free);
        let touches = [
            (page.import_json_button.clicked(), Touch::ImportJson),
            (page.copy_json_button.clicked(), Touch::CopyJson),
            (page.drop_button.clicked(), Touch::Drop),
            (page.free_button.clicked(), Touch::DropAnywhere),
            (page.build_button.clicked(), Touch::Build),
            (page.stop_button.clicked(), Touch::Stop),
        ];
        touches.into_iter().find_map(|(is_clicked, touch)| is_clicked.then_some(touch))
    }

    fn draw_saving(&mut self, page: &mut Page) -> Option<Touch> {
        page.new_name.input(&mut self.new_name);
        let chosen = self.chosen.as_ref().map(|chosen| chosen.name.as_str());
        let replaced = tidy(&self.new_name).and_then(|name| self.library.replaced_by(&name, chosen));
        page.new_label.text(match replaced {
            Some(entry) => format!("Saving replaces \"{}\"", split(&entry.name).1),
            None => "Save a new preset".into(),
        });
        let is_free = self.work.is_none();
        page.walls_checkbox.toggle(&mut self.settings.saves_walls);
        page.walls_checkbox.enable(is_free);
        page.area_button.enable(is_free);
        page.furni_button.enable(is_free);
        page.room_button.enable(is_free);
        let touches = [
            (page.area_button.clicked(), What::Area),
            (page.furni_button.clicked(), What::Furni),
            (page.room_button.clicked(), What::Room),
        ];
        touches.into_iter().find_map(|(is_clicked, what)| is_clicked.then_some(Touch::Save(what)))
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        self.count_needs();
        let submits = self.names_folder && ui.key(Key::Enter);
        let touch = ui.view(|page: &mut Page| {
            if page.words.input(&mut self.words) {
                self.lists.presets.go_to_top();
                self.sort();
            }
            self.draw_heading(&mut page.heading);
            if self.side != Side::Log {
                self.draw_needs(&mut page.needs);
            }
            let line = cut(&self.line(), STATUS, 12, false);
            page.status.draw(|draw| _ = draw.text(line, (0, 0)).color(QUIET));
            [
                self.draw_presets(&mut page.presets),
                self.draw_folders(page),
                self.draw_sides(page),
                self.draw_building(page),
                self.draw_saving(page),
            ]
            .into_iter()
            .flatten()
            .next()
        });
        if let Some(touch) = touch.or(submits.then_some(Touch::NamedFolder)) {
            self.obey(touch);
        }
    }

    fn obey(&mut self, touch: Touch) {
        match touch {
            Touch::Row(row) => match self.rows.get(row) {
                Some(Row::Folder { name, .. }) => {
                    let name = name.clone();
                    if !self.open.remove(&name) {
                        self.open.insert(name);
                    }
                    self.sort();
                }
                Some(Row::Preset { index, .. }) if self.work.is_none() => {
                    if let Some(name) = self.library.entries.get(*index).map(|entry| entry.name.clone()) {
                        self.choose(&name);
                    }
                }
                Some(Row::Left { index }) if self.work.is_none() => {
                    if let Some((file, title)) = self.library.left.get(*index).cloned() {
                        self.read_left(file, &title);
                    }
                }
                _ => {}
            },
            Touch::ConfigRow(row) => self.config_row = Some(row),
            Touch::ConfigBind => self.pick_bind_furni(),
            Touch::ConfigSkip => self.toggle_selected_skip(),
            Touch::ConfigClear => {
                self.post_config.clear();
                self.count_again();
                self.say("Post-Config overrides cleared.");
            }
            Touch::ImportJson => self.import_from_clipboard(),
            Touch::CopyJson => self.copy_chosen_to_clipboard(),
            Touch::CopyLog => {
                let (text, count) = self.journal.export_text(self.lists.log_errors_only);
                if count == 0 {
                    self.say("The log is empty.");
                } else {
                    Clipboard.write(&text);
                    self.say(format!("Log copied to clipboard ({count} lines)."));
                }
            }
            Touch::ReloadRoom => {
                Room.reload();
                self.say("Reloading the room...");
            }
            Touch::NewFolder => {
                self.names_folder = true;
                self.folder_name.clear();
                self.say("Write the name of the folder and press OK. Games/Mazes is the folder Mazes inside Games.");
            }
            Touch::NamedFolder => {
                self.names_folder = false;
                let folder = std::mem::take(&mut self.folder_name);
                self.move_to(folder.trim().trim_matches('/'));
            }
            Touch::Folder(folder) => self.move_to(&folder),
            Touch::Delete => self.ask_to_delete(),
            Touch::Drop => self.pick_drop(),
            Touch::DropAnywhere => self.set_drop(None),
            Touch::Usual => {
                self.settings.reset();
                self.count_again();
            }
            Touch::Build => self.build_chosen(None),
            Touch::Stop => self.stop(),
            Touch::RoomPreview => self.begin_room_preview(),
            Touch::Save(what) => self.save_room(what),
        }
    }
}

/// The name of a preset from the one of its file, when it can be read.
pub fn title_of(file: &str) -> Option<String> {
    let path = Path::new(file);
    let is_text = path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("json"));
    let stem = path.file_stem()?.to_str()?.replace('_', " ");
    tidy(&stem.chars().take(LONGEST_NAME).collect::<String>()).filter(|_| is_text)
}
