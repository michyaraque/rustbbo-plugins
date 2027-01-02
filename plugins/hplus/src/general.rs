use plugins::prelude::*;

use crate::Toolbox;
use crate::feedback::alert;

impl Toolbox {
    /// The last tab: what is not as usual, the windows that are hard to find and the settings as a whole.
    pub fn general(&mut self, ui: &mut Ui) {
        ui.group("Not as usual", |ui| self.draw_changes(ui));
        ui.group("For the curious", |ui| {
            self.numbers.draw(ui);
            if ui.button("Open AutoClick").clicked() {
                self.autoclick.open_or_stop();
            }
            if ui.button("Advanced Quest Viewer").clicked() {
                self.quests.open();
            }
            if ui.button("Open Developer Wardrobe").clicked() {
                self.open_dev_wardrobe();
            }
        });
        ui.group("Extras", |ui| {
            ui.row(|ui| {
                if ui.button("Safety").clicked() {
                    Page::SafetyBook.open();
                }
                if ui.button("Rules").clicked() {
                    Page::RuleBook.open();
                }
                if ui.button("Calendar").clicked() {
                    Page::Calendar.open();
                }
                if ui.button("Floor Plan Editor").clicked() {
                    Page::FloorEditor.open();
                }
            });
        });
        ui.group("Your settings", |ui| self.draw_settings(ui));
    }

    fn draw_changes(&mut self, ui: &mut Ui) {
        let mut count = 0;
        for area in self.areas() {
            for (name, setting) in area.settings() {
                if setting.is_usual() {
                    continue;
                }
                count += 1;
                ui.id(name, |ui| {
                    ui.row(|ui| {
                        ui.text(name);
                        if ui.link("Undo").clicked() {
                            setting.forget();
                        }
                    });
                });
            }
        }
        if count == 0 {
            ui.text("Nothing: everything is as always.").small();
        }
    }

    fn draw_settings(&mut self, ui: &mut Ui) {
        ui.row(|ui| {
            if ui
                .button("Copy them")
                .tip("As a text, with your looks and your keys")
                .clicked()
            {
                Clipboard.write(self.settings());
                alert("Your settings are copied");
            }
            if ui
                .button("Paste them")
                .confirm("Change your settings for the ones you have copied?")
                .clicked()
            {
                self.paste();
            }
            if ui
                .button("Start again")
                .confirm("Forget all your settings, your looks and your keys?")
                .clicked()
            {
                self.forget_settings();
            }
        });
    }

    fn paste(&mut self) {
        let is_pasted = Clipboard
            .read()
            .is_some_and(|text| self.use_settings(&text));
        if !is_pasted {
            alert("What you have copied are not settings of the toolbox");
        }
    }
}
