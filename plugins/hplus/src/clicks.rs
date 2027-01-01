use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::feedback::switch;

fn stop_turning_to_users(turn: &mut Turn, playing: bool, is_user_tile: bool) {
    if playing && is_user_tile {
        turn.cancel();
    }
}

/// What a click of the room does.
#[part]
pub struct Clicks {
    uses_at_once: bool,
    ctrl_uses: bool,
    never_uses: bool,
    shift_stays: bool,
    block_wired_user_clicks: bool,
    walk_behind_users: bool,
    #[skip]
    applied_walk_behind_users: Option<bool>,
    #[skip]
    applied_playing_cursor: Option<bool>,
    #[skip]
    allow_wired_user_click: Option<i32>,
}

/// What to do with a click on a furni.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    No,
    /// Uses it, and the click goes on.
    Too,
    /// Uses it in the place of what the click does.
    Instead,
}

impl Area for Clicks {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![
            ("Use the furni with one click", &mut self.uses_at_once),
            ("Use the furni with Ctrl and a click", &mut self.ctrl_uses),
            ("Do not use the furni with two clicks", &mut self.never_uses),
            ("Do not walk while Shift is held", &mut self.shift_stays),
            ("Walk behind users", &mut self.walk_behind_users),
        ]
    }
}

#[events]
impl Events for Clicks {
    fn click(&mut self, click: &mut Click) {
        let Target::Furni(furni) = &click.target else {
            return;
        };
        match self.use_for(click.held) {
            Use::No => {}
            Use::Too => furni.use_it(),
            Use::Instead => {
                furni.use_it();
                click.cancel();
            }
        }
    }

    fn double_click(&mut self, click: &mut DoubleClick) {
        let is_furni = click.target.furni().is_some();
        if is_furni && (self.never_uses || self.use_for(click.held) != Use::No) {
            click.cancel();
        }
    }

    fn walk(&mut self, step: &mut Walk) {
        if self.shift_stays && Modifier::Shift.is_held() {
            step.cancel();
        }
    }

    fn turn(&mut self, turn: &mut Turn) {
        let is_user_tile = Users
            .all()
            .iter()
            .any(|user| !user.is_me && user.spot().is_some_and(|spot| spot.tile == turn.tile));
        stop_turning_to_users(turn, self.walk_behind_users, is_user_tile);
    }

    fn settings_changed(&mut self) {
        self.sync_walk_behind_users();
    }

    #[packets(Outgoing::WiredClickUser)]
    fn packet_out(&mut self, packet: &mut PacketOut) {
        if let Some(index) = self.allow_wired_user_click
            && packet.read::<i32>() == Some(index)
        {
            self.allow_wired_user_click = None;
            return;
        }
        if self.block_wired_user_clicks {
            packet.cancel();
        }
    }
}

impl Clicks {
    fn sync_walk_behind_users(&mut self) {
        if self.applied_walk_behind_users == Some(self.walk_behind_users) {
            return;
        }
        match (self.applied_walk_behind_users, self.walk_behind_users) {
            (_, true) => Pointer.turn_on_walk_behind_users(),
            (Some(true), false) => Pointer.turn_off_walk_behind_users(),
            (Some(false), false) | (None, false) => {}
        }
        self.applied_walk_behind_users = Some(self.walk_behind_users);
    }

    fn set_playing_cursor(cursor: Cursor) {
        Things::Me.cursor(cursor);
        Things::Users.cursor(cursor);
        Things::Friends.cursor(cursor);
        Things::Bots.cursor(cursor);
        Things::Pets.cursor(cursor);
        Things::Furni.cursor(cursor);
        Things::Adverts.cursor(cursor);
    }

    fn use_for(&self, held: Held) -> Use {
        if self.ctrl_uses && held.ctrl {
            Use::Instead
        } else if self.uses_at_once && held.is_none() {
            Use::Too
        } else {
            Use::No
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        ui.group("Your clicks", |ui| {
            ui.toggle("Use the furni with one click", &mut self.uses_at_once);
            ui.toggle("Use the furni with Ctrl and a click", &mut self.ctrl_uses);
            ui.toggle("Do not use the furni with two clicks", &mut self.never_uses);
            if ui
                .toggle("Walk behind users", &mut self.walk_behind_users)
                .tip("Walk behind users while keeping the cursor as an arrow")
                .changed()
            {
                self.sync_walk_behind_users();
            }
            ui.toggle(
                "Block wired clicks on users",
                &mut self.block_wired_user_clicks,
            );
            ui.toggle("Do not walk while Shift is held", &mut self.shift_stays);
        });
    }
}

#[actions]
impl Clicks {
    #[overlay]
    fn playing_cursor(&mut self, _: &mut Overlay) {
        if self.walk_behind_users {
            Self::set_playing_cursor(Cursor::Arrow);
            self.applied_playing_cursor = Some(true);
        } else if self.applied_playing_cursor == Some(true) {
            Self::set_playing_cursor(Cursor::Usual);
            self.applied_playing_cursor = Some(false);
        }
    }

    /// Turns on using furni with Ctrl and a click, or turns it off.
    #[command("ctrl")]
    fn ctrl_uses(&mut self) {
        switch("Use the furni with Ctrl and a click", &mut self.ctrl_uses);
    }

    /// Turns on stopping while Shift is held, or turns it off.
    #[command("shift")]
    fn shift_stays(&mut self) {
        switch("Do not walk while Shift is held", &mut self.shift_stays);
    }

    /// Uses the furni with one click, or with two again.
    #[command("dc")]
    fn use_at_once(&mut self) {
        switch("Use the furni with one click", &mut self.uses_at_once);
    }

    /// Stops using the furni with two clicks, or uses them again.
    #[command("nodc")]
    fn never_use(&mut self) {
        switch("Do not use the furni with two clicks", &mut self.never_uses);
    }

    /// Blocks outgoing wired click messages for users, or allows them again.
    #[command("wcublock")]
    fn block_wired_user_clicks(&mut self) {
        switch(
            "Block wired clicks on users",
            &mut self.block_wired_user_clicks,
        );
    }

    /// Clicks a user: the one you say or the selected one.
    #[command("clickuser")]
    fn click_user(&mut self, user: User) {
        if self.block_wired_user_clicks {
            self.allow_wired_user_click = Some(user.index);
        }
        user.click();
    }

    /// Walks behind users, or restores the room's click behaviour.
    #[command("playing")]
    fn walk_behind_users(&mut self) {
        switch("Walk behind users", &mut self.walk_behind_users);
        self.sync_walk_behind_users();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playing_stops_turning_to_users_without_changing_other_turns() {
        let (mut playing, mut ordinary) = (Turn::new((4, 5)), Turn::new((4, 5)));
        stop_turning_to_users(&mut playing, true, true);
        stop_turning_to_users(&mut ordinary, true, false);
        assert!(playing.is_cancelled());
        assert!(!ordinary.is_cancelled());

        let mut playing_off = Turn::new((4, 5));
        stop_turning_to_users(&mut playing_off, false, true);
        assert!(!playing_off.is_cancelled());
    }

    #[test]
    fn ctrl_uses_a_furni_instead_of_what_the_click_does() {
        let clicks = Clicks {
            uses_at_once: true,
            ctrl_uses: true,
            ..Clicks::default()
        };
        let (none, ctrl) = (
            Held::default(),
            Held {
                ctrl: true,
                ..Held::default()
            },
        );
        assert_eq!(
            (clicks.use_for(none), clicks.use_for(ctrl)),
            (Use::Too, Use::Instead)
        );
        assert_eq!(clicks.use_for(Held { alt: true, ..none }), Use::No);
        assert_eq!(Clicks::default().use_for(ctrl), Use::No);
    }

    #[test]
    fn wired_user_clicks_are_cancelled_only_when_blocking_is_enabled() {
        let mut blocked = Clicks {
            block_wired_user_clicks: true,
            ..Clicks::default()
        };
        let mut allowed = Clicks::default();
        let mut blocked_packet = PacketOut::new(Outgoing::WiredClickUser, Vec::new());
        let mut allowed_packet = PacketOut::new(Outgoing::WiredClickUser, Vec::new());

        blocked.packet_out(&mut blocked_packet);
        allowed.packet_out(&mut allowed_packet);

        assert!(blocked_packet.is_cancelled());
        assert!(!allowed_packet.is_cancelled());
    }

    #[test]
    fn a_commanded_user_click_passes_through_the_wired_click_block() {
        let mut clicks = Clicks {
            block_wired_user_clicks: true,
            allow_wired_user_click: Some(7),
            ..Clicks::default()
        };
        let mut commanded = PacketOut::new(Outgoing::WiredClickUser, Vec::new());
        commanded.write(7i32);
        clicks.packet_out(&mut commanded);
        assert!(!commanded.is_cancelled());
        assert_eq!(clicks.allow_wired_user_click, None);

        let mut ordinary = PacketOut::new(Outgoing::WiredClickUser, Vec::new());
        ordinary.write(8i32);
        clicks.packet_out(&mut ordinary);
        assert!(ordinary.is_cancelled());
    }
}
