use plugins::prelude::*;

fn code_without_color_variant(code: &str) -> &str {
    code.rsplit_once('*')
        .filter(|(_, variant)| {
            !variant.is_empty() && variant.chars().all(|char| char.is_ascii_digit())
        })
        .map_or(code, |(base, _)| base)
}

fn code_matches(candidate: &str, target: &str) -> bool {
    if target.contains('*') {
        candidate.eq_ignore_ascii_case(target)
    } else {
        code_without_color_variant(candidate).eq_ignore_ascii_case(target)
    }
}

/// Temporary room marks that remain visible above other furni.
#[part]
pub struct Furnimarks {
    #[skip]
    marked: Vec<FurniId>,
    #[skip]
    removed: Vec<FurniId>,
}

impl Furnimarks {
    fn matching(&self, targets: &str) -> Vec<Furni> {
        let all = Furniture.all();
        let targets: Vec<_> = targets.split_whitespace().collect();
        if targets
            .iter()
            .any(|target| target.eq_ignore_ascii_case("all"))
        {
            let Some(selected) = Furniture.selected() else {
                return Vec::new();
            };
            return all
                .into_iter()
                .filter(|furni| {
                    code_without_color_variant(&furni.class.code)
                        .eq_ignore_ascii_case(code_without_color_variant(&selected.class.code))
                })
                .collect();
        }

        all.into_iter()
            .filter(|furni| {
                targets.iter().any(|target| {
                    if let Ok(number) = target.parse::<i32>() {
                        furni.id.number == number
                    } else {
                        code_matches(&furni.class.code, target)
                            || code_matches(&furni.class.name, target)
                    }
                })
            })
            .collect()
    }

    fn mark(&mut self, furni: &Furni) -> bool {
        if self.marked.contains(&furni.id) {
            return false;
        }
        if self.removed.contains(&furni.id) {
            self.removed.retain(|id| *id != furni.id);
            Scenery.clean(&Things::OneFurni(furni.id));
        }
        furni.outline(Color::YELLOW);
        self.marked.push(furni.id);
        true
    }

    fn remove(&mut self, furni: &Furni) -> bool {
        if self.removed.contains(&furni.id) {
            return false;
        }
        if self.marked.contains(&furni.id) {
            self.marked.retain(|id| *id != furni.id);
            Scenery.clean(&Things::OneFurni(furni.id));
        }
        furni.hide();
        self.removed.push(furni.id);
        true
    }

    fn clear(&mut self) {
        for id in self.marked.drain(..).chain(self.removed.drain(..)) {
            Scenery.clean(&Things::OneFurni(id));
        }
    }

    fn reset_marks(&mut self) {
        for id in self.marked.drain(..) {
            Scenery.clean(&Things::OneFurni(id));
        }
    }

    fn restore_removed(&mut self) {
        for id in self.removed.drain(..) {
            Scenery.clean(&Things::OneFurni(id));
        }
    }
}

#[events]
impl Events for Furnimarks {
    fn room_left(&mut self) {
        self.clear();
    }
}

#[actions]
impl Furnimarks {
    #[overlay]
    fn draw_marks(&self, over: &mut Overlay) {
        for &id in &self.marked {
            over.furni(id)
                .text("FURNI")
                .color(Color::WHITE)
                .background(Color::RED)
                .moved(0, -24);
        }
    }

    /// Marks the selected furni, or those matching an ID, technical code or `all` for the selected furni's code.
    #[command("furnimark")]
    fn mark_furni(&mut self, targets: String) {
        let mut added = 0;
        if targets.trim().is_empty() {
            if let Some(furni) = Furniture.selected() {
                added += usize::from(self.mark(&furni));
            } else {
                Chat.notice("Select a furni or provide its ID or technical code");
                return;
            }
        } else {
            if targets
                .split_whitespace()
                .any(|target| target.eq_ignore_ascii_case("all"))
                && Furniture.selected().is_none()
            {
                Chat.notice("Select a furni to use its technical code");
                return;
            }
            for furni in self.matching(&targets) {
                added += usize::from(self.mark(&furni));
            }
        }

        if added == 0 {
            Chat.notice("No new furni were marked");
        } else {
            Chat.notice(format!("Furnimarks added: {}", added));
        }
    }

    /// Clears every furni mark in the room.
    #[command("fmclear")]
    #[command("furnimarkclear")]
    fn clear_marks(&mut self) {
        self.reset_marks();
        Chat.notice("Furnimarks cleared");
    }

    /// Hides the selected furni, or those matching an ID, technical code or `all` for the selected furni's code.
    #[command("furnirem")]
    fn remove_furni(&mut self, targets: String) {
        let mut removed = 0;
        if targets.trim().is_empty() {
            if let Some(furni) = Furniture.selected() {
                removed += usize::from(self.remove(&furni));
            } else {
                Chat.notice("Select a furni or provide its ID or technical code");
                return;
            }
        } else {
            if targets
                .split_whitespace()
                .any(|target| target.eq_ignore_ascii_case("all"))
                && Furniture.selected().is_none()
            {
                Chat.notice("Select a furni to use its technical code");
                return;
            }
            for furni in self.matching(&targets) {
                removed += usize::from(self.remove(&furni));
            }
        }

        if removed == 0 {
            Chat.notice("No new furni were removed");
        } else {
            Chat.notice(format!("Furnis removed: {}", removed));
        }
    }

    /// Restores every furni hidden by :furnirem in the room.
    #[command("frclear")]
    #[command("furniremclear")]
    fn clear_removed(&mut self) {
        self.restore_removed();
        Chat.notice("Removed furnis restored");
    }
}
