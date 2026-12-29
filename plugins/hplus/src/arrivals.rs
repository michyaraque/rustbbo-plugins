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
    hide_friend_names: bool,
    #[skip]
    arrived: Vec<User>,
    #[skip]
    applied_playing: Option<bool>,
    #[skip]
    applied_friend_name_visibility: Option<bool>,
}

impl Area for Arrivals {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![
            ("Users to alert on arrival", &mut self.alert_users),
            ("Alert when friends enter", &mut self.alert_friends),
            ("Friends to alert", &mut self.friends_to_alert),
            (
                "Do not show the name of a friend who comes in",
                &mut self.hide_friend_names,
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

        if user.is_friend && !self.hide_friend_names && !ClientSetting::ClickThroughAvatars.is_on()
        {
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
    fn set_playing_cursor(cursor: Cursor) {
        Things::Me.cursor(cursor);
        Things::Users.cursor(cursor);
        Things::Friends.cursor(cursor);
        Things::Bots.cursor(cursor);
        Things::Pets.cursor(cursor);
        Things::Furni.cursor(cursor);
        Things::Adverts.cursor(cursor);
    }

    fn sync_room_display(&mut self) {
        let playing = ClientSetting::ClickThroughAvatars.is_on();
        if self.applied_playing != Some(playing) {
            if playing {
                Things::Users.hide_name();
                Things::Friends.hide_name();
                Things::Bots.hide_name();
                Things::Pets.hide_name();
                Things::Me.hide_name();
            } else if self.applied_playing == Some(true) {
                Things::Users.show_name();
                Things::Friends.show_name();
                Things::Bots.show_name();
                Things::Pets.show_name();
                Things::Me.show_name();
                Self::set_playing_cursor(Cursor::Usual);
            }
            self.applied_playing = Some(playing);
        }
        if playing {
            Self::set_playing_cursor(Cursor::Arrow);
        }

        let show_friend_name = !(self.hide_friend_names || playing);
        if self.applied_friend_name_visibility != Some(show_friend_name) {
            if show_friend_name {
                Things::Friends.show_friend_name();
            } else {
                Things::Friends.hide_friend_name();
            }
            self.applied_friend_name_visibility = Some(show_friend_name);
        }
    }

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
            "Do not show the name of a friend who comes in",
            &mut self.hide_friend_names,
        )
        .tip("The name HPlus shows over their head, for some seconds");
    }
}

#[actions]
impl Arrivals {
    #[overlay]
    fn names(&mut self, over: &mut Overlay) {
        self.sync_room_display();
        if self.arrived.is_empty()
            || self.hide_friend_names
            || ClientSetting::ClickThroughAvatars.is_on()
        {
            return;
        }
        for user in &self.arrived {
            over.user(user)
                .text(&user.name)
                .background(color_of(user))
                .moved(0, ABOVE);
        }
    }

    /// Hides the names the client shows over friends who enter, or shows them again.
    #[command("friendhl")]
    fn hide_friend_names(&mut self) {
        switch(
            "Do not show the name of a friend who comes in",
            &mut self.hide_friend_names,
        );
    }
}
