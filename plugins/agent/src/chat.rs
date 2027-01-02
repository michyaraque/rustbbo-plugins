use plugins::prelude::*;

use crate::mentions;
use crate::plan::FloorProposal;
use crate::{ACCENT, Agent, BotColor, BotShape, CARD_BG, CARD_BORDER, PLUGINS_REFRESH, USER_BG};

const SIDEBAR_WIDTH: u32 = 168;
const SIDEBAR_BG: Color = Color::of(0xeff7f9);
const MAIN_BG: Color = Color::of(0xfbfeff);
const ACTIVE_BG: Color = Color::of(0xd6edf3);
const ACTIVE_BORDER: Color = Color::of(0x8fcbd8);
const CHAT_HEIGHT: u32 = 300;
const SIDEBAR_LIST_HEIGHT: u32 = 325;

fn mermaid(text: &str) -> Option<&str> {
    let start = text.find("```mermaid")? + "```mermaid".len();
    let tail = &text[start..];
    let end = tail.find("```")?;
    Some(tail[..end].trim())
}

impl Agent {
    pub(crate) fn draw_panel(&mut self, ui: &mut Ui) {
        ui.accent(Color::of(0x0f7794));
        if !Ai.is_ready() {
            self.draw_top(ui);
            self.draw_onboarding(ui);
            return;
        }
        ui.row(|ui| {
            self.draw_sidebar(ui);
            self.draw_main(ui);
        });
    }

    fn draw_sidebar(&mut self, ui: &mut Ui) {
        let mut chosen: Option<i64> = None;
        let mut new_chat = false;
        let mut delete_chat = false;
        let mut settings = false;
        ui.boxed(|ui| {
            ui.text("Chats").bold();
            if ui.button("New chat").main().clicked() {
                new_chat = true;
            }
            let chats = self.chats.clone();
            let active = self.chat_id;
            let asking = self.asking;
            ui.list(SIDEBAR_LIST_HEIGHT, |ui| {
                if chats.is_empty() {
                    ui.text("No chats yet").small();
                }
                for chat in &chats {
                    let is_active = chat.id == active;
                    ui.id(chat.id, |ui| {
                        if ui
                            .boxed(|ui| {
                                ui.text(&chat.title);
                            })
                            .color(if is_active { ACTIVE_BG } else { CARD_BG })
                            .border(if is_active { ACTIVE_BORDER } else { CARD_BORDER })
                            .round(8)
                            .padding(6)
                            .clicked()
                            && !asking
                        {
                            chosen = Some(chat.id);
                        }
                    });
                }
            });
            ui.row(|ui| {
                ui.enabled(self.chat_id != 0 && !self.asking, |ui| {
                    if ui
                        .button("")
                        .icon(image!("delete.png"))
                        .tip("Delete chat")
                        .clicked()
                    {
                        delete_chat = true;
                    }
                });
                if ui
                    .button("")
                    .icon(image!("settings.png"))
                    .tip("Settings")
                    .clicked()
                {
                    settings = true;
                }
            });
        })
        .width(SIDEBAR_WIDTH)
        .padding(8)
        .color(SIDEBAR_BG)
        .round(10);
        if new_chat && !self.asking {
            self.forget_plan();
        }
        if settings {
            Self::OPTIONS_WINDOW.open();
        }
        if let Some(id) = chosen {
            self.open_chat(id);
        }
        if delete_chat && self.chat_id != 0 {
            let id = self.chat_id;
            self.delete_chat(id);
        }
    }

    fn draw_main(&mut self, ui: &mut Ui) {
        ui.boxed(|ui| {
            self.draw_top(ui);
            ui.list(CHAT_HEIGHT, |ui| {
                self.draw_chat(ui);
                let now = Clock.open_for();
                if self.plugins_refresh_at.is_none_or(|at| now >= at) {
                    (self.plugins_ready, self.installed_plugins) = mentions::installed();
                    self.plugins_refresh_at = Some(now + PLUGINS_REFRESH);
                }
                let request = if self.asking { self.asked.as_str() } else { self.turns.last().map_or("", |turn| turn.ask.as_str()) };
                if mentions::show_installed_for(request, &self.installed_plugins) {
                    self.draw_installed_plugins(ui);
                }
                self.draw_alerts(ui);
                self.draw_floor_card(ui);
                self.draw_plan_card(ui);
            })
            .from_bottom()
            .stretch();
            ui.separator();
            self.draw_composer(ui);
        })
        .padding(8)
        .color(MAIN_BG)
        .round(10);
    }

    fn draw_top(&mut self, ui: &mut Ui) {
        ui.row(|ui| {
            ui.canvas(48, 46, |draw| self.draw_agent(draw));
            ui.column(|ui| {
                ui.text("Agent").bold().color(ACCENT);
                if self.asking {
                    ui.text("Thinking…").small();
                } else {
                    let place = match Room.info() {
                        Some(room) => format!("{} x {}", room.width, room.length),
                        None => "Not in a room".to_owned(),
                    };
                    ui.text(format!("AI assistant · {place}")).small();
                }
            });
        });
        ui.separator();
    }

    fn draw_onboarding(&mut self, ui: &mut Ui) {
        ui.text("Choose an AI in AI for plugins to start using Agent.");
        if ui.button("Choose AI").clicked() {
            Ai.choose();
        }
    }

    fn draw_installed_plugins(&mut self, ui: &mut Ui) {
        let (ready, plugins) = (self.plugins_ready, &self.installed_plugins);
        let mut picked = None;
        ui.boxed(|ui| {
            ui.fold("Installed plugins", |ui| {
                if plugins.is_empty() {
                    ui.text("No installed plugins found").small();
                } else {
                    ui.list((plugins.len() as u32 * 68).clamp(68, 204), |ui| {
                        for plugin in plugins {
                            ui.boxed(|ui| {
                                if ui.item(&plugin.name, |_| {}).detail(&plugin.description).icon(Icon::plugin(plugin.id.clone())).clicked() {
                                    picked = Some(mentions::slugify(&plugin.id));
                                }
                            })
                            .color(USER_BG)
                            .border(CARD_BORDER)
                            .round(8)
                            .padding(4);
                            ui.space(4);
                        }
                    });
                }
                if !ready {
                    ui.text("The plugin list may be incomplete while the shop loads").small();
                }
            });
        })
        .color(CARD_BG)
        .border(CARD_BORDER)
        .round(10)
        .padding(9);
        if let Some(slug) = picked {
            mentions::apply(&mut self.prompt, None, &slug);
            self.clear_mentions();
        }
    }

    pub(crate) fn draw_settings_window(&mut self, ui: &mut Ui) {
        self.draw_shape_picker(ui);
        self.draw_color_picker(ui);
        ui.toggle("Include my inventory", &mut self.send_inventory);
        ui.toggle("Include Builders Club", &mut self.use_club);
        ui.fold("Sources", |ui| {
            ui.text("Wired knowledge is based on the Wired Club documentation: https://docs.wiredclub.com.br/")
                .small();
            ui.text("Furniture descriptions and states come from the furniture index by cebolla1.")
                .small();
        });
    }

    fn draw_shape_picker(&mut self, ui: &mut Ui) {
        ui.text("Bot shape").small();
        let mut chosen = None;
        let current = self.shape;
        let base = self.color.palette().1;
        ui.row(|ui| {
            for shape in [
                BotShape::Circle,
                BotShape::Squircle,
                BotShape::Pebble,
                BotShape::Hexagon,
            ] {
                let label = match shape {
                    BotShape::Circle => "Circle",
                    BotShape::Squircle => "Squircle",
                    BotShape::Pebble => "Pebble",
                    BotShape::Hexagon => "Hexagon",
                };
                let background = if current == shape {
                    Color::of(0xd7edf3)
                } else {
                    CARD_BG
                };
                let touch = ui
                    .canvas(44, 44, |draw| {
                        draw.rect((0, 0), (44, 44)).color(background).id(1);
                        self.draw_shape_preview(draw, shape, base);
                    })
                    .tip(Hotel.translate(label))
                    .touched();
                if touch.and_then(|touch| touch.clicked()).is_some() {
                    chosen = Some(shape);
                }
            }
        });
        if let Some(shape) = chosen {
            self.shape = shape;
        }
    }

    fn draw_color_picker(&mut self, ui: &mut Ui) {
        ui.text("Bot colour").small();
        let mut chosen = None;
        let current = self.color;
        ui.row(|ui| {
            for color in [
                BotColor::Mint,
                BotColor::Sky,
                BotColor::Cobalt,
                BotColor::Lilac,
                BotColor::Bubblegum,
                BotColor::Cherry,
                BotColor::Honey,
                BotColor::Lime,
            ] {
                let label = match color {
                    BotColor::Mint => "Mint",
                    BotColor::Sky => "Sky",
                    BotColor::Cobalt => "Cobalt",
                    BotColor::Lilac => "Lilac",
                    BotColor::Bubblegum => "Bubblegum",
                    BotColor::Cherry => "Cherry",
                    BotColor::Honey => "Honey",
                    BotColor::Lime => "Lime",
                };
                let background = if current == color {
                    Color::of(0xd7edf3)
                } else {
                    CARD_BG
                };
                let (lit, base, _, _) = color.palette();
                let touch = ui
                    .canvas(36, 36, |draw| {
                        draw.rect((0, 0), (36, 36)).color(background).id(1);
                        draw.circle((18, 18), 12).color(base);
                        draw.circle((14, 13), 4).color(lit).opacity(70);
                    })
                    .tip(Hotel.translate(label))
                    .touched();
                if touch.and_then(|touch| touch.clicked()).is_some() {
                    chosen = Some(color);
                }
            }
        });
        if let Some(color) = chosen {
            self.color = color;
        }
    }

    fn draw_alerts(&mut self, ui: &mut Ui) {
        if !self.error.is_empty() {
            ui.alert(Tone::Danger, self.error.clone());
        }
        if self.dropped > 0 {
            ui.alert(
                Tone::Warning,
                format!("{} pieces cannot be placed and were left out", self.dropped),
            );
        }
        if !self.missing.is_empty() {
            let list: Vec<String> = self
                .missing
                .iter()
                .take(6)
                .map(|(code, count)| format!("{count} x {code}"))
                .collect();
            ui.alert(
                Tone::Warning,
                format!(
                    "Not enough in the room, inventory or Builders Club: {}",
                    list.join(", ")
                ),
            );
        }
        if self.door_blocked {
            ui.alert(
                Tone::Warning,
                "A piece is on the door tile; leave it free to walk in.",
            );
        }
        if self.wired_dropped > 0 {
            ui.alert(
                Tone::Warning,
                format!("{} wired settings were left out", self.wired_dropped),
            );
        }
    }

    fn draw_chat(&mut self, ui: &mut Ui) {
        let turns = self.turns.clone();
        let asking = self.asking;
        let pending = if asking {
            self.asked.clone()
        } else {
            String::new()
        };
        let mut chosen: Option<&'static str> = None;
        let mut start_build = false;
        let mut stop_ai = false;
        if turns.is_empty() {
            ui.boxed(|ui| {
                ui.text("Hi, I'm Agent. I can help you discover your plugins and design rooms.");
            })
            .color(USER_BG)
            .border(Color::of(0xcfe8ef))
            .round(10)
            .padding(10);
            if !asking {
                ui.text("Try one of these").small();
                ui.grid(1, |ui| {
                    for idea in [
                        "Design a cosy reading corner",
                        "What can my plugins do?",
                        "Find a plugin for furniture prices",
                    ] {
                        let clicked = ui
                            .boxed(|ui| {
                                ui.text(Hotel.translate(idea));
                            })
                            .color(CARD_BG)
                            .border(CARD_BORDER)
                            .round(10)
                            .padding(9)
                            .clicked();
                        if clicked {
                            chosen = Some(idea);
                        }
                    }
                });
            }
        }
        for (at, turn) in turns.iter().enumerate() {
            ui.id(at, |ui| {
                ui.boxed(|ui| {
                    ui.text("You").small().color(Color::of(0x5c7b86));
                    ui.text(&turn.ask);
                })
                .color(USER_BG)
                .border(Color::of(0xcfe8ef))
                .round(10)
                .padding(9);
                ui.space(4);
                ui.boxed(|ui| {
                    ui.text("Agent").small().bold().color(ACCENT);
                    ui.text(&turn.reply);
                })
                .color(CARD_BG)
                .border(CARD_BORDER)
                .round(10)
                .padding(9);
                if let Some(diagram) = mermaid(&turn.reply)
                    && ui.button(Hotel.translate("Copy diagram")).clicked()
                {
                    Clipboard.write(diagram.to_owned());
                }
                ui.space(8);
            });
        }
        if asking {
            if !pending.is_empty() {
                ui.boxed(|ui| {
                    ui.text("You").small().color(Color::of(0x5c7b86));
                    ui.text(&pending);
                })
                .color(USER_BG)
                .border(Color::of(0xcfe8ef))
                .round(10)
                .padding(9);
                ui.space(4);
            }
            let progress = Ai.progress(&self.active_talk);
            ui.boxed(|ui| {
                ui.text("Thinking…").color(Color::of(0x5c7b86));
                if let Some(progress) = &progress {
                    if !progress.note.trim().is_empty() {
                        ui.text(&progress.note);
                    }
                    if !progress.tool.trim().is_empty() {
                        ui.text(&progress.tool).small();
                    }
                }
                if ui.button(Hotel.translate("Stop")).clicked() {
                    stop_ai = true;
                }
            })
            .color(CARD_BG)
            .border(CARD_BORDER)
            .round(10)
            .padding(9);
            ui.space(8);
        }
        if let Some(now) = self.step_now {
            for (index, step) in self.plan_steps.iter().enumerate().take(now + 1) {
                let line = format!("{} {} / {}: {}", Hotel.translate("Step"), index + 1, self.plan_steps.len(), step.label);
                ui.boxed(|ui| {
                    ui.text("Agent").small().bold().color(ACCENT);
                    ui.text(line);
                })
                .color(CARD_BG)
                .border(CARD_BORDER)
                .round(10)
                .padding(9);
                ui.space(8);
            }
        }
        if !self.plan_steps.is_empty() && !self.plan_running && !self.plan_finished() {
            ui.boxed(|ui| {
                ui.text("Agent").small().bold().color(ACCENT);
                ui.text("Plan paused");
            })
            .color(CARD_BG)
            .border(CARD_BORDER)
            .round(10)
            .padding(9);
            ui.space(8);
        }
        if self.plan_finished() && (!self.builders.is_empty() || self.wired.boxes() > 0) {
            let builders = if self.builders.is_empty() { "WiredTools".to_owned() } else { self.builders.join(", ") };
            let line = format!(
                "{}: {}. {}",
                Hotel.translate("Plan finished"),
                builders,
                Hotel.translate("Do you want me to use one of them for the real build?")
            );
            ui.boxed(|ui| {
                ui.text("Agent").small().bold().color(ACCENT);
                ui.text(line);
                if ui.button(Hotel.translate("Build with plugins")).main().clicked() {
                    start_build = true;
                }
            })
            .color(USER_BG)
            .border(Color::of(0xcfe8ef))
            .round(10)
            .padding(9);
            ui.space(8);
        }
        if let Some(idea) = chosen {
            self.suggest(idea);
        }
        if stop_ai {
            Ai.stop(self.active_talk.clone());
            self.fail(Hotel.translate("Stopped"));
        }
        if start_build {
            self.build_with_plugins();
        }
    }

    fn draw_floor_card(&mut self, ui: &mut Ui) {
        let Some(floor) = self.floor.clone() else {
            return;
        };
        let editor_open = FloorEditor.plan().is_some();
        let can_save = FloorEditor.can_save();
        let previewed = self.floor_previewed;
        let mut open = false;
        let mut preview = false;
        let mut save = false;
        let mut discard = false;
        ui.boxed(|ui| {
            ui.text("Floor plan").bold();
            floor_preview(ui, &floor);
            if !editor_open {
                if ui.button("Open floor editor").clicked() {
                    open = true;
                }
            } else if !previewed {
                if ui.button("Preview floor").main().clicked() {
                    preview = true;
                }
            } else {
                if !can_save {
                    ui.text("The floor editor cannot save yet").small();
                }
                if ui
                    .button("Save floor to the room")
                    .main()
                    .busy(!can_save)
                    .clicked()
                {
                    save = true;
                }
            }
            if ui.button("Discard floor plan").clicked() {
                discard = true;
            }
        })
        .color(CARD_BG)
        .border(CARD_BORDER)
        .round(10)
        .padding(8);
        if open {
            Page::FloorEditor.open();
        } else if preview {
            if let Some(base) = FloorEditor.plan() {
                let door = floor
                    .door
                    .or_else(|| base.door.map(|tile| (tile.x, tile.y)))
                    .map(|(x, y)| Tile { x, y });
                let door_direction = floor
                    .door_direction
                    .and_then(|direction| Direction::ALL.get(direction as usize).copied())
                    .unwrap_or(base.door_direction);
                let plan = FloorPlan {
                    rows: floor.rows.clone(),
                    door,
                    door_direction,
                };
                FloorEditor.set_plan(&plan);
                self.floor_previewed = true;
            } else {
                Page::FloorEditor.open();
            }
        } else if save {
            if FloorEditor.can_save() {
                FloorEditor.save();
                self.floor = None;
                self.floor_previewed = false;
            }
        } else if discard {
            self.floor = None;
            self.floor_previewed = false;
        }
    }

    fn draw_plan_card(&mut self, ui: &mut Ui) {
        if self.pieces.is_empty() && self.wired.boxes() == 0 && self.plan_steps.is_empty() {
            return;
        }
        let mut stop_plan = false;
        let mut resume_plan = false;
        ui.boxed(|ui| {
            ui.grid(3, |ui| {
                metric(ui, "Pieces", self.pieces.len() as i32);
                metric(ui, "Wired boxes", self.wired.boxes() as i32);
                metric(ui, "Variables", self.wired.variables_map.len() as i32);
            });
            let steps = self.plan_steps.clone();
            if !steps.is_empty() {
                ui.separator();
                ui.text("Plan").bold();
                let running = self.plan_running;
                let finished = self.plan_finished();
                let now = self.step_now;
                for (index, step) in steps.iter().enumerate() {
                    let marker = if running {
                        if now == Some(index) {
                            "[>]"
                        } else if now.is_some_and(|at| index < at) {
                            "[x]"
                        } else {
                            "[ ]"
                        }
                    } else if finished {
                        "[x]"
                    } else if let Some(at) = now {
                        if index < at {
                            "[x]"
                        } else if index == at {
                            "[>]"
                        } else {
                            "[ ]"
                        }
                    } else {
                        "[ ]"
                    };
                    ui.text(format!("{marker} {}", step.label));
                }
                if running {
                    if ui.button("Stop").clicked() {
                        stop_plan = true;
                    }
                } else if !finished
                    && ui.button("Continue").main().clicked()
                {
                    resume_plan = true;
                }
            }
            let mut toggle = false;
            let mut copy = false;
            let mut another = false;
            ui.row(|ui| {
                if ui.toggle("Show as blueprints", &mut self.show_ghosts).changed() {
                    toggle = true;
                }
                if ui.button("Copy preset").main().clicked() {
                    copy = true;
                }
                if ui.button("Another idea").busy(self.asking).clicked() {
                    another = true;
                }
            });
            if toggle {
                if self.show_ghosts {
                    self.show();
                } else {
                    self.hide();
                }
            }
            if copy {
                self.copy();
            }
            if another {
                self.propose_another();
            }
            if self.copied {
                ui.alert(
                    Tone::Good,
                    "Copied. Open Ezbuilder, choose From clipboard, and paste it. Presets reads it from presets.data.",
                );
            }
            if !self.saved.is_empty() {
                ui.alert(Tone::Good, format!("Saved {} in this plugin's folder", self.saved));
            }
            if !self.pieces.is_empty() {
                ui.fold("Pieces", |ui| {
                    for (at, piece) in self.pieces.iter().enumerate() {
                        ui.id(at, |ui| {
                            let line = if piece.z > 0.0 {
                                format!("{} · ({}, {}) · {}° · z{}", piece.code, piece.x, piece.y, piece.rotation * 45, piece.z)
                            } else {
                                format!("{} · ({}, {}) · {}°", piece.code, piece.x, piece.y, piece.rotation * 45)
                            };
                            ui.text(line);
                        });
                    }
                });
            }
        })
        .color(CARD_BG)
        .border(CARD_BORDER)
        .round(10)
        .padding(8);
        if stop_plan {
            self.stop_plan();
        }
        if resume_plan {
            self.resume_plan();
        }
    }

    fn draw_composer(&mut self, ui: &mut Ui) {
        let mut ready = false;
        let mut send = false;
        let mut picked = None;
        ui.row(|ui| {
            if ui
                .button("")
                .icon(image!("plus.png"))
                .tip("Mention a plugin or tool")
                .clicked()
            {
                self.mentions_open = !self.mentions_open;
                self.mention_start = None;
                self.mention_query.clear();
            }
            let mut open = self.mentions_open;
            ui.popup(&mut open, |ui| {
                picked = mentions::pick(ui, &self.mention_query);
            });
            self.mentions_open = open;
            ready = ui
                .input("", &mut self.prompt)
                .lines(2)
                .longest(600)
                .submitted();
            if ui
                .button("")
                .icon(image!("send.png"))
                .tip("Send")
                .main()
                .busy(self.asking)
                .clicked()
            {
                send = true;
            }
        });
        ui.text("Type @ or press + to mention a plugin or tool").small().color(Color::of(0x6d8f99));
        if self.prompt != self.mention_seen {
            self.mention_seen.clear();
            self.mention_seen.push_str(&self.prompt);
            self.sync_mentions();
        }
        if let Some(slug) = picked {
            mentions::apply(&mut self.prompt, self.mention_start, &slug);
            self.clear_mentions();
        }
        if ready || send {
            self.ask();
        }
    }
}

fn metric(ui: &mut Ui, label: &str, value: i32) {
    ui.boxed(|ui| {
        ui.text(value.to_string()).bold();
        ui.text(label).small();
    })
    .color(USER_BG)
    .round(8)
    .padding(6);
}

fn floor_preview(ui: &mut Ui, floor: &FloorProposal) {
    let rows = floor.rows.clone();
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let tile = (380 / cols as u32).clamp(4, 12);
    let width = tile * cols as u32;
    let height = tile * rows.len().max(1) as u32;
    ui.canvas(width, height, move |draw| {
        for (y, row) in rows.iter().enumerate() {
            for (x, cell) in row.iter().enumerate() {
                let color = match cell {
                    Some(height) => FloorPlan::color(*height),
                    None => Color::of(0x24343c),
                };
                draw.rect(
                    ((x as u32 * tile) as i32, (y as u32 * tile) as i32),
                    (tile.saturating_sub(1), tile.saturating_sub(1)),
                )
                .color(color);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::mermaid;

    #[test]
    fn a_mermaid_card_copies_only_its_diagram() {
        assert_eq!(mermaid("Wired map\n```mermaid\nflowchart TD\n A --> B\n```"), Some("flowchart TD\n A --> B"));
        assert_eq!(mermaid("No diagram"), None);
        assert_eq!(mermaid("```mermaid\nmissing closing fence"), None);
    }
}
