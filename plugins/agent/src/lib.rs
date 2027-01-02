mod chat;
mod furni_db;
mod mentions;
mod plan;
mod prompt;
mod room;
mod wired;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use plugins::prelude::*;
use serde::{Deserialize, Serialize};

use crate::plan::{FloorProposal, Piece};
use crate::prompt::{Message, user_content};
use crate::wired::Wired;

const CHATS_FILE: &str = "chats.json";
const MOST_TURNS: usize = 6;
const MOST_ANSWER_BYTES: usize = 128 * 1024;
const PLAN_STEP_WAIT: Duration = Duration::from_millis(3000);
const PLUGINS_REFRESH: Duration = Duration::from_secs(5);
const BLUEPRINT_TINT: Color = Color::of(0xA8E6FF);
const BLUEPRINT_OUTLINE: Color = Color::of(0x2F9BFF);
pub(crate) const ACCENT: Color = Color::of(0x0f7794);
pub(crate) const USER_BG: Color = Color::of(0xe6f4f8);
pub(crate) const CARD_BG: Color = Color::of(0xffffff);
pub(crate) const CARD_BORDER: Color = Color::of(0xd5e6ec);
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
enum BotShape {
    #[default]
    #[label("Circle")]
    Circle,
    #[label("Squircle")]
    Squircle,
    #[label("Pebble")]
    Pebble,
    #[label("Hexagon")]
    Hexagon,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
enum BotColor {
    #[default]
    #[label("Mint")]
    Mint,
    #[label("Sky")]
    Sky,
    #[label("Cobalt")]
    Cobalt,
    #[label("Lilac")]
    Lilac,
    #[label("Bubblegum")]
    Bubblegum,
    #[label("Cherry")]
    Cherry,
    #[label("Honey")]
    Honey,
    #[label("Lime")]
    Lime,
}

impl BotColor {
    fn palette(self) -> (Color, Color, Color, Color) {
        match self {
            Self::Mint => (
                Color::of(0xe0fff7),
                Color::of(0x6fe3bd),
                Color::of(0x2f9f84),
                Color::of(0x1c6b58),
            ),
            Self::Sky => (
                Color::of(0xe6f6ff),
                Color::of(0x45b6ff),
                Color::of(0x2a6fd6),
                Color::of(0x14407a),
            ),
            Self::Cobalt => (
                Color::of(0xe3eaff),
                Color::of(0x3b6cff),
                Color::of(0x2547c4),
                Color::of(0x111f6b),
            ),
            Self::Lilac => (
                Color::of(0xf6f0ff),
                Color::of(0xb9a2ff),
                Color::of(0x7e63e0),
                Color::of(0x4b368f),
            ),
            Self::Bubblegum => (
                Color::of(0xffeef8),
                Color::of(0xff7cc0),
                Color::of(0xd34b98),
                Color::of(0x85265c),
            ),
            Self::Cherry => (
                Color::of(0xffe1e3),
                Color::of(0xf43f4b),
                Color::of(0xb5203a),
                Color::of(0x6e1124),
            ),
            Self::Honey => (
                Color::of(0xfff8dc),
                Color::of(0xffc02e),
                Color::of(0xcc8d13),
                Color::of(0x755008),
            ),
            Self::Lime => (
                Color::of(0xf2ffd6),
                Color::of(0xa5dc3a),
                Color::of(0x6fa21f),
                Color::of(0x3f5f10),
            ),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Turn {
    ask: String,
    reply: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct PlanStep {
    label: String,
    up_to: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Chat {
    id: i64,
    title: String,
    turns: Vec<Turn>,
    #[serde(default)]
    pieces: Vec<Piece>,
    #[serde(default)]
    wired: Wired,
    #[serde(default)]
    floor: Option<FloorProposal>,
    #[serde(default)]
    saved: String,
    #[serde(default)]
    dropped: usize,
    #[serde(default)]
    missing: Vec<(String, i32)>,
    #[serde(default)]
    door_blocked: bool,
    #[serde(default)]
    wired_dropped: usize,
}

#[plugin]
struct Agent {
    shape: BotShape,
    color: BotColor,
    #[default(true)]
    send_inventory: bool,
    #[default(true)]
    use_club: bool,
    #[default(true)]
    show_ghosts: bool,
    prompt: String,
    #[skip]
    active_talk: String,
    #[skip]
    asking: bool,
    #[skip]
    answer: String,
    #[skip]
    pieces: Vec<Piece>,
    #[skip]
    wired: Wired,
    #[skip]
    floor: Option<FloorProposal>,
    #[skip]
    floor_previewed: bool,
    #[skip]
    saved: String,
    #[skip]
    dropped: usize,
    #[skip]
    missing: Vec<(String, i32)>,
    #[skip]
    door_blocked: bool,
    #[skip]
    door: Option<(i32, i32)>,
    #[skip]
    wired_dropped: usize,
    #[skip]
    error: String,
    #[skip]
    ghosts: bool,
    #[skip]
    copied: bool,
    #[skip]
    turns: Vec<Turn>,
    #[skip]
    chats: Vec<Chat>,
    #[skip]
    chat_id: i64,
    #[skip]
    history: Vec<Message>,
    #[skip]
    asked: String,
    #[skip]
    sent: String,
    #[skip]
    width: i32,
    #[skip]
    length: i32,
    #[skip]
    allowed: BTreeMap<String, i32>,
    #[skip]
    joy_until: Option<Duration>,
    #[skip]
    mentions_open: bool,
    #[skip]
    mention_start: Option<usize>,
    #[skip]
    mention_query: String,
    #[skip]
    mention_seen: String,
    #[skip]
    plan_steps: Vec<PlanStep>,
    #[skip]
    step_now: Option<usize>,
    #[skip]
    plan_running: bool,
    #[skip]
    plan_complete: bool,
    #[skip]
    revealed: usize,
    #[skip]
    plan_timer: Timer,
    #[skip]
    builders: Vec<String>,
    #[skip]
    installed_plugins: Vec<mentions::InstalledPlugin>,
    #[skip]
    plugins_ready: bool,
    #[skip]
    plugins_refresh_at: Option<Duration>,
}

impl Agent {
    fn show(&mut self) {
        if self.plan_steps.is_empty() || self.plan_finished() {
            self.revealed = self.pieces.len();
        }
        self.draw_revealed();
    }

    fn hide(&mut self) {
        Scenery.remove_ghosts();
        self.ghosts = false;
    }

    fn draw_revealed(&mut self) {
        Scenery.remove_ghosts();
        self.ghosts = false;
        if !self.show_ghosts {
            return;
        }
        for piece in self.pieces.iter().take(self.revealed) {
            let direction = Direction::ALL
                .get(piece.rotation.rem_euclid(8) as usize)
                .copied()
                .unwrap_or(Direction::North);
            Ghost::new(&piece.code, (piece.x, piece.y))
                .direction(direction)
                .state(piece.state)
                .height(piece.z)
                .opacity(72)
                .tint(BLUEPRINT_TINT)
                .outline(BLUEPRINT_OUTLINE)
                .show();
        }
        self.ghosts = self.revealed > 0 && !self.pieces.is_empty();
    }

    fn build_plan(&mut self) {
        self.plan_steps.clear();
        if self.floor.is_some() {
            self.plan_steps.push(PlanStep {
                label: Hotel.translate("Change the floor and the door"),
                up_to: 0,
            });
        }
        let chunks = self.pieces.len().div_ceil(4);
        for chunk in 0..chunks {
            let up_to = ((chunk + 1) * 4).min(self.pieces.len());
            self.plan_steps.push(PlanStep {
                label: format!("{} ({}/{})", Hotel.translate("Place furniture"), chunk + 1, chunks),
                up_to,
            });
        }
        if self.wired.boxes() > 0 {
            self.plan_steps.push(PlanStep {
                label: Hotel.translate("Program the wired and its variables"),
                up_to: self.pieces.len(),
            });
        }
    }

    fn start_plan(&mut self) {
        self.plan_timer.stop();
        self.build_plan();
        self.builders.clear();
        self.step_now = None;
        self.plan_complete = false;
        self.revealed = 0;
        self.plan_running = !self.plan_steps.is_empty();
        if self.plan_running {
            self.hide();
            self.plan_timer.after(PLAN_STEP_WAIT, Self::advance_plan);
        } else if self.show_ghosts && !self.pieces.is_empty() {
            self.show();
        } else {
            self.hide();
        }
    }

    fn advance_plan(&mut self) {
        if !self.plan_running {
            return;
        }
        let next = self.step_now.map_or(0, |index| index + 1);
        let Some(step) = self.plan_steps.get(next) else {
            self.plan_running = false;
            self.plan_complete = true;
            self.builders = self.construction_plugins();
            return;
        };
        self.step_now = Some(next);
        self.revealed = self.revealed.max(step.up_to);
        if self.show_ghosts {
            self.draw_revealed();
        } else {
            self.hide();
        }
        self.plan_timer.after(PLAN_STEP_WAIT, Self::advance_plan);
    }

    fn stop_plan(&mut self) {
        if self.plan_running {
            self.plan_timer.stop();
            self.plan_running = false;
        }
    }

    fn resume_plan(&mut self) {
        if self.plan_running || self.plan_steps.is_empty() || self.plan_complete {
            return;
        }
        self.plan_running = true;
        self.advance_plan();
    }

    fn plan_finished(&self) -> bool {
        self.plan_complete
    }

    fn construction_plugins(&self) -> Vec<String> {
        let found = Plugins.search("");
        found.offers.into_iter()
            .filter(|offer| offer.installed && offer.id != "agent" && offer.category.as_deref() == Some("building"))
            .map(|offer| offer.name)
            .collect()
    }

    fn forget_plan(&mut self) {
        self.hide();
        self.answer.clear();
        self.pieces.clear();
        self.wired = Wired::default();
        self.floor = None;
        self.floor_previewed = false;
        self.saved.clear();
        self.dropped = 0;
        self.missing.clear();
        self.door_blocked = false;
        self.door = None;
        self.wired_dropped = 0;
        self.error.clear();
        self.copied = false;
        self.asking = false;
        self.turns.clear();
        self.chat_id = 0;
        self.active_talk.clear();
        self.history.clear();
        self.asked.clear();
        self.sent.clear();
        self.width = 0;
        self.length = 0;
        self.allowed.clear();
        self.joy_until = None;
        self.prompt.clear();
        self.plan_timer.stop();
        self.plan_steps.clear();
        self.step_now = None;
        self.plan_running = false;
        self.plan_complete = false;
        self.revealed = 0;
        self.builders.clear();
    }

    fn ask(&mut self) {
        let words = self.prompt.trim().to_owned();
        if self.ask_words(&words) {
            self.prompt.clear();
        }
        self.clear_mentions();
    }

    fn clear_mentions(&mut self) {
        self.mentions_open = false;
        self.mention_start = None;
        self.mention_query.clear();
        self.mention_seen.clear();
        self.mention_seen.push_str(&self.prompt);
    }

    fn sync_mentions(&mut self) {
        self.mention_query.clear();
        if let Some((start, query)) = mentions::active_token(&self.prompt) {
            self.mention_start = Some(start);
            self.mention_query.push_str(&query);
            self.mentions_open = true;
        } else {
            self.mention_start = None;
            self.mentions_open = false;
        }
    }

    fn propose_another(&mut self) {
        let instruction = "Give me another idea for my last request: a different layout and style, same room and rules. Reply in the same language as my last request.";
        if self.ask_words(instruction) {
            self.asked = Hotel.translate("Another idea");
        }
    }

    fn ask_words(&mut self, words: &str) -> bool {
        self.ask_words_as(words, false)
    }

    fn ask_words_as(&mut self, words: &str, automate: bool) -> bool {
        if self.asking {
            return false;
        }
        let words = words.trim();
        if words.is_empty() {
            self.error = "Write what you want first".to_owned();
            return false;
        }
        if !Ai.is_ready() {
            self.error = "Choose an AI in AI for plugins".to_owned();
            return false;
        }
        let snapshot = room::current(self.send_inventory, self.use_club).unwrap_or_default();
        self.error.clear();
        self.copied = false;
        self.saved.clear();
        self.missing.clear();
        self.door_blocked = false;
        self.width = snapshot.width;
        self.length = snapshot.length;
        self.door = snapshot.door;
        self.allowed = snapshot.allowed.clone();
        let mut content = user_content(words, &snapshot);
        let (ready, installed) = mentions::installed();
        content.push_str("\nInstalled plugins visible to Agent (id | name | description):\n");
        if installed.is_empty() {
            content.push_str("- none found\n");
        } else {
            for plugin in installed {
                content.push_str(&format!("- {} | {} | {}\n", plugin.id, plugin.name, plugin.description));
            }
        }
        if !ready {
            content.push_str("The shop list is still loading; this list may be incomplete.\n");
        }
        self.asked = words.to_owned();
        self.sent = content.clone();
        if self.chat_id == 0 {
            self.create_chat(words);
        }
        self.active_talk = format!("agent-{}", self.chat_id);
        self.asking = true;
        self.send_talk(content, automate);
        true
    }

    fn build_with_plugins(&mut self) {
        if !self.plan_finished() || (self.builders.is_empty() && self.wired.boxes() == 0) {
            return;
        }
        let builders = self.builders.join(", ");
        let words = if builders.is_empty() {
            "The room plan is finished. Apply its wired programming with the available WiredTools in small, visible phases. First inspect the existing room and Wired state, then make one coherent change at a time, verify it before continuing, and report progress as you go. Stop if a step needs a purchase or confirmation the player has not given. At the end, summarize what worked and what could not be completed.".to_owned()
        } else {
            format!(
                "The room plan is finished. Use these installed building plugins where they fit: {builders}. Before changing anything, inspect their commands and controls with PluginTools.search and PluginTools.read, and inspect the current room and Wired state. Follow the plan in small, visible phases in this order: (1) floor and room layout, using FloorTools when appropriate; (2) walls, rugs, and large structural pieces; (3) furniture and decoration in coherent batches; (4) Wired programming with WiredTools. Use PluginTools.run or PluginTools.touch for the installed plugins. After each phase, verify the result and report progress before continuing. Do not claim a phase is done until it has been checked. Stop if a step needs a purchase or a confirmation the player has not given. At the end, summarize what worked and what could not be completed."
            )
        };
        self.ask_words_as(&words, true);
    }

    fn send_talk(&mut self, content: String, automate: bool) {
        let talk = Talk::new(crate::prompt::instructions_for(&self.asked))
            .named(self.active_talk.clone())
            .with(FloorTools)
            .with(WiredTools)
            .with(PluginTools)
            .say(content);
        if automate {
            Ai.automate(&talk);
        } else {
            Ai.ask(&talk);
        }
    }

    fn create_chat(&mut self, words: &str) {
        let mut id = Clock.seconds();
        while self.chats.iter().any(|chat| chat.id == id) {
            id += 1;
        }
        let mut title = String::new();
        let mut was_cut = false;
        for word in words.split_whitespace() {
            let extra = usize::from(!title.is_empty());
            if title.chars().count() + extra + word.chars().count() > 31 {
                was_cut = true;
                break;
            }
            if extra == 1 {
                title.push(' ');
            }
            title.push_str(word);
        }
        if title.is_empty() {
            title = words.chars().take(31).collect();
            was_cut = words.chars().count() > 31;
        }
        if was_cut {
            title.push('…');
        }
        let title = if title.is_empty() {
            "New chat".to_owned()
        } else {
            title
        };
        self.chats.insert(
            0,
            Chat {
                id,
                title,
                ..Default::default()
            },
        );
        self.chat_id = id;
    }

    fn store_chat(&mut self) {
        if self.chat_id == 0 {
            return;
        }
        if let Some(chat) = self.chats.iter_mut().find(|chat| chat.id == self.chat_id) {
            chat.turns = self.turns.clone();
            chat.pieces = self.pieces.clone();
            chat.wired = self.wired.clone();
            chat.floor = self.floor.clone();
            chat.saved = self.saved.clone();
            chat.dropped = self.dropped;
            chat.missing = self.missing.clone();
            chat.door_blocked = self.door_blocked;
            chat.wired_dropped = self.wired_dropped;
        }
        Storage.save(CHATS_FILE, &self.chats);
    }

    fn open_chat(&mut self, id: i64) {
        if self.asking {
            return;
        }
        let Some(chat) = self.chats.iter().find(|chat| chat.id == id).cloned() else {
            return;
        };
        self.forget_plan();
        self.chat_id = chat.id;
        self.active_talk = format!("agent-{}", chat.id);
        self.turns = chat.turns;
        self.history.clear();
        self.pieces = chat.pieces;
        self.wired = chat.wired;
        self.floor = chat.floor;
        self.floor_previewed = false;
        self.saved = chat.saved;
        self.dropped = chat.dropped;
        self.missing = chat.missing;
        self.door_blocked = chat.door_blocked;
        self.wired_dropped = chat.wired_dropped;
        self.answer = self
            .turns
            .last()
            .map(|turn| turn.reply.clone())
            .unwrap_or_default();
        self.build_plan();
        self.revealed = self.pieces.len();
        self.step_now = self.plan_steps.len().checked_sub(1);
        self.plan_running = false;
        self.plan_complete = !self.plan_steps.is_empty();
        self.builders = self.construction_plugins();
        if self.show_ghosts && !self.pieces.is_empty() {
            self.show();
        } else {
            self.hide();
        }
    }

    fn delete_chat(&mut self, id: i64) {
        if self.asking {
            return;
        }
        self.chats.retain(|chat| chat.id != id);
        Ai.forget(format!("agent-{id}"));
        if self.chat_id == id {
            self.forget_plan();
        }
        Storage.save(CHATS_FILE, &self.chats);
    }

    fn fail(&mut self, why: String) {
        self.asking = false;
        self.error = why;
        self.joy_until = None;
        if self.prompt.trim().is_empty() {
            self.prompt = std::mem::take(&mut self.asked);
        } else {
            self.asked.clear();
        }
        self.clear_mentions();
        self.sent.clear();
    }

    fn finish_text(&mut self, content: String) {
        self.asking = false;
        self.copied = false;
        let allowed = std::mem::take(&mut self.allowed);
        let parsed = plan::parse(&content, self.width, self.length, &allowed);
        let has_plan = parsed.pieces.is_some() || parsed.floor.is_some() || parsed.wired.is_some();
        if has_plan && (self.width <= 0 || self.length <= 0) {
            self.error = "You are not in a room".to_owned();
            return;
        }
        if parsed.reply.is_empty()
            && parsed
                .pieces
                .as_ref()
                .is_none_or(|pieces| pieces.is_empty())
            && parsed.wired.as_ref().is_none_or(|wired| wired.is_empty())
            && parsed.floor.is_none()
        {
            self.error = "The answer was empty".to_owned();
            self.asked.clear();
            self.sent.clear();
            return;
        }
        let missing = parsed.missing.clone();
        let door_blocked = parsed.pieces.as_ref().is_some_and(|pieces| {
            self.door
                .is_some_and(|(x, y)| pieces.iter().any(|piece| piece.x == x && piece.y == y))
        });
        self.answer = parsed.reply.clone();
        if let Some(floor) = parsed.floor {
            self.floor = Some(floor);
            self.floor_previewed = false;
        }
        if let Some(pieces) = parsed.pieces {
            self.pieces = pieces;
            self.dropped = parsed.dropped;
            self.missing = missing;
            self.door_blocked = door_blocked;
            self.wired_dropped = parsed.wired_dropped;
            self.wired = match parsed.wired {
                Some(wired) => wired,
                None => self.wired.prune(&self.pieces),
            };
        } else if let Some(wired) = parsed.wired {
            self.wired_dropped = parsed.wired_dropped;
            self.wired = wired;
        }
        if has_plan {
            self.start_plan();
        }
        if let Some(name) = parsed.save.clone()
            && !self.pieces.is_empty()
        {
            let json = plan::preset_json(&self.pieces, &self.wired);
            if Storage.write_bytes(&name, json.as_bytes()) {
                self.saved = name;
            } else {
                self.error = "There is no room to save the file".to_owned();
            }
        }
        let ask = std::mem::take(&mut self.asked);
        self.turns.push(Turn {
            ask,
            reply: parsed.reply,
        });
        while self.turns.len() > MOST_TURNS {
            self.turns.remove(0);
        }
        self.history.push(Message {
            role: "user".to_owned(),
            content: std::mem::take(&mut self.sent),
        });
        self.history.push(Message {
            role: "assistant".to_owned(),
            content,
        });
        while self.history.len() > MOST_TURNS * 2 {
            self.history.remove(0);
        }
        self.store_chat();
        self.joy_until = Some(Clock.open_for() + Duration::from_millis(1800));
    }

    fn copy(&mut self) {
        if self.pieces.is_empty() {
            return;
        }
        Clipboard.write(plan::preset_json(&self.pieces, &self.wired));
        self.copied = true;
    }

    fn suggest(&mut self, words: &str) {
        if self.asking {
            return;
        }
        self.prompt = Hotel.translate(words);
        self.ask();
    }

    fn draw_shape_preview(&self, draw: &mut Sketch, shape: BotShape, color: Color) {
        match shape {
            BotShape::Circle => {
                draw.circle((22, 22), 13).color(color);
            }
            BotShape::Squircle => {
                let (x, y, size, radius) = (9i32, 9i32, 26u32, 8u32);
                let radius_i = radius as i32;
                let size_i = size as i32;
                draw.rect((x + radius_i, y), (size - radius * 2, size))
                    .color(color);
                draw.rect((x, y + radius_i), (size, size - radius * 2))
                    .color(color);
                for (cx, cy) in [
                    (x + radius_i, y + radius_i),
                    (x + size_i - radius_i, y + radius_i),
                    (x + radius_i, y + size_i - radius_i),
                    (x + size_i - radius_i, y + size_i - radius_i),
                ] {
                    draw.circle((cx, cy), radius).color(color);
                }
            }
            BotShape::Pebble => {
                for (cx, cy, radius) in [(17, 25, 11), (27, 24, 12), (24, 17, 10)] {
                    draw.circle((cx, cy), radius).color(color);
                }
            }
            BotShape::Hexagon => {
                let radius = 13.0f32;
                let mut corners = [(0, 0); 6];
                for (at, corner) in corners.iter_mut().enumerate() {
                    let angle = at as f32 * std::f32::consts::TAU / 6.0;
                    *corner = (
                        (22.0 + angle.cos() * radius).round() as i32,
                        (22.0 + (angle.sin() * radius).round()) as i32,
                    );
                }
                draw.polygon(corners).color(color);
            }
        }
    }

    fn draw_shape(&self, draw: &mut Sketch, color: Color, grow: i32, bob: i32) {
        match self.shape {
            BotShape::Circle => {
                draw.circle((24, 23 + bob), (16 + grow) as u32).color(color);
            }
            BotShape::Squircle => {
                let x = 8 - grow;
                let y = 7 - grow + bob;
                let size = (32 + grow * 2) as u32;
                let radius = (9 + grow) as u32;
                let r = radius as i32;
                let s = size as i32;
                draw.rect((x + r, y), (size - radius * 2, size))
                    .color(color);
                draw.rect((x, y + r), (size, size - radius * 2))
                    .color(color);
                for (cx, cy) in [
                    (x + r, y + r),
                    (x + s - r, y + r),
                    (x + r, y + s - r),
                    (x + s - r, y + s - r),
                ] {
                    draw.circle((cx, cy), radius).color(color);
                }
            }
            BotShape::Pebble => {
                for (cx, cy, radius) in [(18, 26 + bob, 12), (29, 25 + bob, 13), (26, 19 + bob, 11)]
                {
                    draw.circle((cx, cy), (radius + grow) as u32).color(color);
                }
            }
            BotShape::Hexagon => {
                let radius = (17 + grow) as f32;
                let mut corners = [(0, 0); 6];
                for (at, corner) in corners.iter_mut().enumerate() {
                    let angle = at as f32 * std::f32::consts::TAU / 6.0;
                    *corner = (
                        (24.0 + angle.cos() * radius).round() as i32,
                        (23 + bob + (angle.sin() * radius).round() as i32),
                    );
                }
                draw.polygon(corners).color(color);
            }
        }
    }

    fn draw_agent(&self, draw: &mut Sketch) {
        let now = Clock.open_for();
        let tick = now.as_millis() as i64;
        let joy = self.joy_until.is_some_and(|until| now < until);
        let worried = !self.error.is_empty();
        let mode = if self.asking {
            ((tick / 1500) % 4) as i32
        } else {
            -1
        };
        let bob = if self.asking {
            ((tick / 170) % 2) as i32
        } else if joy {
            if ((tick / 140) % 3) == 1 { -3 } else { 0 }
        } else {
            ((tick / 420) % 2) as i32
        };
        let blink = !self.asking && !joy && ((tick / 2100) % 6 == 0);
        let look = if self.asking && mode == 3 {
            match ((tick / 260) % 3) as i32 {
                0 => -2,
                1 => 0,
                _ => 2,
            }
        } else if worried {
            0
        } else {
            match ((tick / 1200) % 4) as i32 {
                0 => -1,
                2 => 1,
                _ => 0,
            }
        };
        let (lit, base, deep, dark) = self.color.palette();
        let white = Color::WHITE;
        let glow = Color::of(0xf7c948);
        let pale = Color::of(0xffe98a);
        draw.rect((12, 42), (24, 2)).color(dark).opacity(18);
        if self.asking && mode == 2 {
            let pulse = ((tick / 240) % 3) as u32;
            draw.circle((24, 23 + bob), 17 + pulse)
                .color(lit)
                .opacity(20);
        }
        self.draw_shape(draw, dark, 1, bob);
        self.draw_shape(draw, base, 0, bob);
        let (hx, hy, hr, sx, sy) = match self.shape {
            BotShape::Circle => (20, 18 + bob, 9, 17, 14 + bob),
            BotShape::Squircle => (19, 17 + bob, 8, 16, 13 + bob),
            BotShape::Pebble => (19, 19 + bob, 7, 16, 16 + bob),
            BotShape::Hexagon => (19, 18 + bob, 7, 16, 15 + bob),
        };
        draw.circle((hx, hy), hr).color(lit).opacity(55);
        draw.circle((sx, sy), 3).color(white).opacity(65);
        let (dx, dy, dr) = match self.shape {
            BotShape::Circle => (28, 29 + bob, 7),
            BotShape::Squircle => (28, 29 + bob, 6),
            BotShape::Pebble => (29, 28 + bob, 6),
            BotShape::Hexagon => (27, 29 + bob, 5),
        };
        draw.circle((dx, dy), dr).color(deep).opacity(38);
        let eye = if self.asking { 18 + bob } else { 20 + bob };
        if joy {
            for x0 in [18 + look, 27 + look] {
                draw.rect((x0, eye + 3), (1, 2)).color(dark);
                draw.rect((x0 + 1, eye + 1), (3, 2)).color(dark);
                draw.rect((x0 + 4, eye + 3), (1, 2)).color(dark);
            }
        } else if blink || worried {
            draw.rect((19 + look, eye + 4), (5, 2)).color(dark);
            draw.rect((27 + look, eye + 4), (5, 2)).color(dark);
        } else {
            for x0 in [18 + look, 26 + look] {
                draw.rect((x0 + 1, eye), (3, 1)).color(dark);
                draw.rect((x0, eye + 1), (5, 6)).color(dark);
                draw.rect((x0 + 1, eye + 7), (3, 1)).color(dark);
                draw.rect((x0 + 1, eye + 2), (2, 2)).color(white);
            }
        }
        if self.asking {
            match mode {
                0 => {
                    for dot in 0..3 {
                        let phase = ((tick / 150) as i32 + dot) % 3;
                        let lift = if phase == 0 { 2 } else { 0 };
                        draw.circle((20 + dot * 4, 42 + bob - lift), 1).color(pale);
                    }
                }
                1 => {
                    let angle = (tick as f32 / 140.0) % std::f32::consts::TAU;
                    for dot in 0..6 {
                        let a = angle + dot as f32 * std::f32::consts::TAU / 6.0;
                        let px = (24.0 + a.cos() * 19.0).round() as i32;
                        let py = (23.0 + bob as f32 + a.sin() * 19.0).round() as i32;
                        draw.circle((px, py), if dot % 2 == 0 { 2 } else { 1 })
                            .color(glow)
                            .opacity(if dot % 2 == 0 { 90 } else { 55 });
                    }
                }
                2 => {
                    let angle = (tick as f32 / -160.0) % std::f32::consts::TAU;
                    for dot in 0..4 {
                        let a = angle + dot as f32 * std::f32::consts::TAU / 4.0;
                        let px = (24.0 + a.cos() * 20.0).round() as i32;
                        let py = (23.0 + bob as f32 + a.sin() * 20.0).round() as i32;
                        draw.circle((px, py), 1).color(pale);
                    }
                }
                _ => {
                    let angle = (tick as f32 / 110.0) % std::f32::consts::TAU;
                    for dot in 0..3 {
                        let a = angle + dot as f32 * std::f32::consts::TAU / 3.0;
                        let px = (24.0 + a.cos() * 20.0).round() as i32;
                        let py = (23.0 + bob as f32 + a.sin() * 14.0).round() as i32;
                        draw.circle((px, py), 1).color(glow);
                    }
                }
            }
        } else if worried && ((tick / 320) % 2) == 0 {
            draw.circle((40, 7), 3).color(Color::RED);
        }
    }
}

#[events]
impl Events for Agent {
    fn started(&mut self, _: &Started) {
        let chats: Option<Vec<Chat>> = Storage.load(CHATS_FILE);
        if let Some(chats) = chats {
            self.chats = chats;
        }
    }

    fn room_entered(&mut self) {
        self.forget_plan();
    }

    fn ai_reply(&mut self, reply: &AiReply) {
        if reply.talk != self.active_talk {
            return;
        }
        if let Some(failure) = &reply.failure {
            self.fail(failure.clone());
            return;
        }
        if reply.text.len() > MOST_ANSWER_BYTES {
            self.fail("The answer was too long".to_owned());
            return;
        }
        self.finish_text(reply.text.trim().to_owned());
    }
}
#[actions]
impl Agent {
    /// Looks up wired classes by name or purpose in the Wired Club catalog. Use it before adding any wired class not already shown in the guide; it returns matching class codes, their purpose, options and limits.
    #[tool]
    fn wired_reference(&mut self, words: String) -> String {
        crate::wired::reference(&words)
    }

    /// Searches the shop of plugins for plugins that can do something Agent cannot do. Use it when the player asks for a plugin or a capability no installed plugin offers. The answer says if the shop is still loading, or lists matching plugins with whether they are installed.
    #[tool]
    fn search_plugins(&mut self, words: String) -> String {
        let found = Plugins.search(&words);
        if !found.ready {
            let mut installed = BTreeMap::new();
            for action in found.actions {
                installed.entry(action.plugin).or_insert((action.plugin_name, action.help));
            }
            let mut answer = "The plugin shop is still loading; its list may be incomplete.".to_owned();
            for (id, (name, help)) in installed {
                answer.push_str(&format!("\n- {name} ({id}), installed: {help}"));
            }
            return answer;
        }
        if found.offers.is_empty() {
            return format!("No plugin in the shop matches \"{}\".", words.trim());
        }
        found
            .offers
            .into_iter()
            .map(|offer| {
                let authors = offer.authors.join(", ");
                let state = if offer.installed { "installed" } else { "not installed" };
                let category = offer
                    .category
                    .map(|category| format!(" [{category}]"))
                    .unwrap_or_default();
                format!(
                    "- {} ({}) by {}: {} ({}, version {}){}",
                    offer.name, offer.id, authors, offer.description, state, offer.version, category
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Plans a room with AI and copies it as a preset for Ezbuilder or Presets.
    #[window("Agent", width = 720, resizable = true)]
    #[command("agent")]
    #[toolbar("icon.png", "Open Agent")]
    fn panel(&mut self, ui: &mut Ui) {
        self.draw_panel(ui);
    }

    /// Opens the settings of Agent: bot look and what it may read.
    #[window("Agent settings", width = 400)]
    fn options_window(&mut self, ui: &mut Ui) {
        ui.accent(Color::of(0x0f7794));
        self.draw_settings_window(ui);
    }

    /// Asks Agent a question or a room design and opens the chat.
    #[command("agent-ask")]
    fn ask_command(&mut self, words: String) {
        self.prompt = words;
        self.ask();
        Self::PANEL.open();
    }
}
