use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::widgets::words;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Choice)]
enum FriendsToAlert {
    #[default]
    #[label("All friends")]
    All,
    #[label("Only friends with a relationship")]
    Related,
}

#[part]
pub struct Arrivals {
    alert_users: String,
    alert_friends: bool,
    friends_to_alert: FriendsToAlert,
    #[default(Sound::CuckooClock)]
    sound: Sound,
    hide_friend_arrival_tag: bool,
    #[skip]
    applied_friend_arrival_tag: Option<bool>,
}

impl Area for Arrivals {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![
            ("Users to alert on arrival", &mut self.alert_users),
            ("Alert when friends enter", &mut self.alert_friends),
            ("Friends to alert", &mut self.friends_to_alert),
            (
                "Hide the green friend arrival tag",
                &mut self.hide_friend_arrival_tag,
            ),
        ]
    }
}

#[events]
impl Events for Arrivals {
    fn settings_changed(&mut self) {
        self.sync_friend_arrival_tag();
    }

    fn room_entered(&mut self) {
        self.applied_friend_arrival_tag = None;
        self.sync_friend_arrival_tag();
    }

    fn user_entered(&mut self, user: &User) {
        if user.is_me {
            return;
        }

        let is_selected =
            words(&self.alert_users).any(|pattern| matches_name_pattern(&user.name, pattern));
        let is_friend = self.alert_friends
            && user.is_friend
            && (self.friends_to_alert == FriendsToAlert::All || user.relationship.is_some());
        if is_selected || is_friend {
            self.sound.play();
            Notifications.show_with(
                format!("{} has entered the room", user.name),
                NotificationPicture::Face(user.look.clone()),
            );
        }
    }
}

fn matches_name_pattern(name: &str, pattern: &str) -> bool {
    let name = name
        .chars()
        .flat_map(char::to_lowercase)
        .collect::<Vec<_>>();
    let pattern = pattern
        .chars()
        .flat_map(char::to_lowercase)
        .collect::<Vec<_>>();
    let (mut name_at, mut pattern_at) = (0, 0);
    let mut last_star = None;
    let mut matched_after_star = 0;

    while name_at < name.len() {
        if pattern_at < pattern.len()
            && pattern[pattern_at] != '*'
            && pattern[pattern_at] == name[name_at]
        {
            name_at += 1;
            pattern_at += 1;
        } else if pattern.get(pattern_at) == Some(&'*') {
            last_star = Some(pattern_at);
            pattern_at += 1;
            matched_after_star = name_at;
        } else if let Some(star_at) = last_star {
            pattern_at = star_at + 1;
            matched_after_star += 1;
            name_at = matched_after_star;
        } else {
            return false;
        }
    }

    while pattern.get(pattern_at) == Some(&'*') {
        pattern_at += 1;
    }

    pattern_at == pattern.len()
}

impl Arrivals {
    fn sync_friend_arrival_tag(&mut self) {
        if self.applied_friend_arrival_tag == Some(self.hide_friend_arrival_tag) {
            return;
        }
        if self.hide_friend_arrival_tag {
            Things::Friends.hide_friend_name();
        } else {
            Things::Friends.show_friend_name();
        }
        self.applied_friend_arrival_tag = Some(self.hide_friend_arrival_tag);
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        ui.group("Room arrival alerts", |ui| {
            ui.input("Users to alert on arrival", &mut self.alert_users)
                .placeholder("Names between brackets, * for partial names");
            ui.toggle("Alert when friends enter", &mut self.alert_friends);
            if self.alert_friends {
                ui.radio("Friends to alert", &mut self.friends_to_alert);
            }
            if ui.choice("Sound", &mut self.sound).changed() {
                self.sound.play();
            }
        });
    }

    pub fn draw_in_room(&mut self, ui: &mut Ui) {
        ui.toggle(
            "Hide the green friend arrival tag",
            &mut self.hide_friend_arrival_tag,
        )
        .tip("The native green tag shown when you or a friend enter a room");
    }
}

#[actions]
impl Arrivals {
    /// Hides the client's green friend arrival tag, or shows it again.
    #[command("friendhl")]
    fn hide_friend_arrival_tag(&mut self) {
        crate::feedback::switch(
            "Hide the green friend arrival tag",
            &mut self.hide_friend_arrival_tag,
        );
        self.sync_friend_arrival_tag();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrival_name_patterns_match_exact_names_and_partial_wildcards() {
        assert!(matches_name_pattern("LilithExample", "LilithExample"));
        assert!(matches_name_pattern("LilithExample", "lIlItH*"));
        assert!(matches_name_pattern("RainLilithExample", "*Lilith*"));
        assert!(!matches_name_pattern("RainLilithExample", "Lilith*"));
        assert!(!matches_name_pattern("LilithExample", "Lilith"));
    }
}
