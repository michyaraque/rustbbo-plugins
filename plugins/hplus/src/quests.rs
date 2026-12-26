use plugins::prelude::*;

/// The quests with their numbers.
#[part]
pub struct QuestList {
    #[skip]
    all: Vec<Quest>,
}

#[events]
impl Events for QuestList {
    fn quests(&mut self, quests: &Quests) {
        self.all.clone_from(&quests.all);
    }
}

fn listed_quests(quests: &[Quest]) -> impl Iterator<Item = &Quest> {
    quests.iter().filter(|quest| quest.id != 0)
}

#[actions]
impl QuestList {
    /// Opens the quests with their numbers.
    #[command("questsids")]
    pub fn open(&mut self) {
        Self::VIEWER.open();
        Progress.ask_quests();
    }

    /// Begins a quest by its number.
    #[command("acceptquest")]
    fn begin(&mut self, number: i32) {
        Progress.accept_quest(number);
    }

    #[window("Advanced Quest Viewer", width = 400, height = 420)]
    fn viewer(&mut self, ui: &mut Ui) {
        if listed_quests(&self.all).next().is_none() {
            ui.text("There are no quests now.");
        }
        for quest in listed_quests(&self.all) {
            ui.id(quest.id, |ui| {
                ui.row(|ui| {
                    ui.text(format!("{} · {}", quest.id, quest.name));
                    ui.enabled(!quest.is_accepted, |ui| {
                        if ui.button("Begin").clicked() {
                            Progress.accept_quest(quest.id);
                            Progress.ask_quests();
                        }
                    });
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn completed_quests_with_zero_ids_are_not_listed() {
        let quest = |id| Quest {
            id,
            name: String::new(),
            campaign: String::new(),
            done: 0,
            needed: 0,
            is_accepted: false,
            reward: None,
            time_left: None,
        };
        assert_eq!(
            listed_quests(&[quest(0), quest(12)])
                .map(|quest| quest.id)
                .collect::<Vec<_>>(),
            [12]
        );
    }
}
