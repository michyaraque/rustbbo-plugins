use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::feedback::switch;
use crate::widgets::words;

const SHOWN_FOR: Duration = Duration::from_secs(6);
const ABOVE: i32 = -14;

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
    names_friends: bool,
    #[skip]
    arrived: Vec<User>,
}

impl Area for Arrivals {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![
            ("Users to alert on arrival", &mut self.alert_users),
            ("Alert when friends enter", &mut self.alert_friends),
            ("Friends to alert", &mut self.friends_to_alert),
            (
                "Show the name of a friend who comes in",
                &mut self.names_friends,
            ),
        ]
    }
}

#[events]
impl Events for Arrivals {
    fn user_entered(&mut self, user: &User) {
        if user.is_me {
            return;
        }

        let is_selected =
            words(&self.alert_users).any(|name| name.eq_ignore_ascii_case(&user.name));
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

        if self.names_friends && user.is_friend {
            let index = user.index;
            self.arrived.push(user.clone());
            Clock.after(SHOWN_FOR, move |arrivals: &mut Self| {
                arrivals.arrived.retain(|arrived| arrived.index != index)
            });
        }
    }

    fn room_left(&mut self) {
        self.arrived.clear();
    }
}

fn color_of(friend: &User) -> Color {
    match friend.relationship {
        Some(Relationship::Heart) => Color::PINK,
        Some(Relationship::Smile) => Color::ORANGE,
        Some(Relationship::Skull) => Color::GREY,
        _ => Color::GREEN,
    }
}

impl Arrivals {
    pub fn draw(&mut self, ui: &mut Ui) {
        ui.group("Room arrival alerts", |ui| {
            ui.input("Users to alert on arrival", &mut self.alert_users)
                .placeholder("Names between brackets");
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
            "Show the name of a friend who comes in",
            &mut self.names_friends,
        )
        .tip("Over their head, for some seconds");
    }
}

#[actions]
impl Arrivals {
    #[overlay]
    fn names(&mut self, over: &mut Overlay) {
        for user in &self.arrived {
            over.user(user)
                .text(&user.name)
                .background(color_of(user))
                .moved(0, ABOVE);
        }
    }

    /// Shows the names of friends who enter, or stops.
    #[command("friendhl")]
    fn name_friends(&mut self) {
        switch(
            "Show the name of a friend who comes in",
            &mut self.names_friends,
        );
    }
}
