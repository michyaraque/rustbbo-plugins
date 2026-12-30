use plugins::prelude::*;

use crate::{MessageLogger, avatars};

impl MessageLogger {
    pub(crate) fn draw_settings(&mut self, ui: &mut Ui) {
        ui.title("What it keeps");
        if !self.playing.is_empty() {
            ui.text(format!("{} {}", Hotel.translate("For"), self.playing)).small();
        }
        ui.toggle("Chat", &mut self.logs_chat);
        ui.toggle("Shouts", &mut self.logs_shouts);
        ui.toggle("Whispers", &mut self.logs_whispers);
        ui.toggle("Bots and pets", &mut self.logs_bots);
        ui.toggle("Who enters and leaves", &mut self.logs_arrivals);
        self.draw_avatars(ui);
        ui.title("Logs on this computer");
        ui.toggle("Save the logs when the client closes", &mut self.keeps_logs);
        if self.keeps_logs {
            ui.text("They are written to the folder of the plugin, in the plugins folder of Rustbbo, every few seconds and when the client closes. Past 6 MB or 180 days the oldest are deleted.").small();
        } else {
            ui.text("They are only kept while the client is open, the last 6,000 lines.").small();
        }
        let lines = Hotel.translate(format!("{} lines", self.journal.lines()));
        let kept = format!("{lines}, {}", Hotel.translate(format!("{} days", self.journal.days().len())));
        ui.text(kept).small();
        if ui.button("Clear the logs").confirm("Delete every log kept on this computer?").clicked() {
            self.clear_logs();
        }
        ui.title("Bottom bar");
        ui.toggle("Show its icon in the bottom bar", &mut self.shows_icon);
        if !self.shows_icon {
            ui.text("Open it with :logger, or from its settings in the plugins.").small();
        }
    }

    fn draw_avatars(&mut self, ui: &mut Ui) {
        ui.title("Your avatars");
        ui.text("Each avatar has its own settings and its own Discord. When two of them send to the same Discord and are in the same room, only the first one in this list sends what is said there, and the others send only their own whispers.").small();
        let before = self.avatars.clone();
        let (mut raised, mut forgotten) = (None, None);
        for (at, avatar) in self.avatars.iter_mut().enumerate() {
            let is_me = avatar.is(&self.playing, &self.playing_hotel);
            let shown = avatars::shown(avatar, &self.playing_hotel);
            let name = if is_me { format!("{shown} ({})", Hotel.translate("playing now")) } else { shown };
            let route = if is_me { &mut self.route } else { &mut avatar.route };
            ui.id((avatar.name.to_lowercase(), avatar.hotel.clone()), |ui| {
                ui.row(|ui| {
                    ui.text(name).bold();
                    ui.choice("Where messages go", route);
                    if at > 0 && ui.link("Move up").tip("Make it go before the one above").clicked() {
                        raised = Some(at);
                    }
                    if !is_me && ui.button("Forget").confirm("Forget this avatar and its settings?").clicked() {
                        forgotten = Some(at);
                    }
                });
            });
        }
        if let Some(at) = raised {
            self.avatars.swap(at - 1, at);
        }
        if let Some(at) = forgotten {
            self.avatars.remove(at);
        }
        let like = self.mine();
        ui.row(|ui| {
            ui.input("Another avatar", &mut self.typed_avatar).placeholder("Its name in this hotel");
            if ui.button("Add").clicked() && avatars::add(&mut self.avatars, &self.typed_avatar, &like) {
                self.typed_avatar.clear();
            }
        });
        if self.avatars != before {
            if !self.playing.is_empty() {
                let mine = self.mine();
                avatars::put(&mut self.avatars, mine);
            }
            avatars::save(&self.avatars);
        }
    }
}
