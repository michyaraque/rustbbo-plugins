use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::feedback::switch;

const AFK_PERIOD: Duration = Duration::from_secs(60);

fn should_send_expression(sitting: bool, dance: Dance) -> bool {
    sitting || dance == Dance::Stop
}

fn own_sitting_pose(is_me: bool, pose: Pose) -> Option<bool> {
    is_me.then_some(pose == Pose::Sit)
}

/// What can happen to you without you wanting it.
#[part]
pub struct Guard {
    stays: bool,
    no_turn: bool,
    no_trade: bool,
    no_wired: bool,
    hide_moderator_alerts: bool,
    keep_active: bool,
    afk_debug: bool,
    #[skip]
    timer: Timer,
    #[skip]
    afk_running: bool,
    #[skip]
    sitting: bool,
    #[skip]
    sitting_room: Option<i32>,
}

impl Area for Guard {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![
            ("Do not walk", &mut self.stays),
            ("Do not turn to look", &mut self.no_turn),
            ("Do not trade", &mut self.no_trade),
            ("Hide moderator warnings", &mut self.hide_moderator_alerts),
            ("Stay active while away", &mut self.keep_active),
        ]
    }
}

#[events]
impl Events for Guard {
    fn walk(&mut self, step: &mut Walk) {
        if self.stays {
            step.cancel();
        }
    }

    fn turn(&mut self, turn: &mut Turn) {
        if self.no_turn {
            turn.cancel();
        }
    }

    fn trade_opened(&mut self, opened: &mut TradeOpened) {
        if self.no_trade {
            opened.cancel();
        }
    }

    fn wired_click(&mut self, click: &mut WiredClick) {
        if self.no_wired {
            click.cancel();
        }
    }

    fn moderator_alert(&mut self, alert: &mut ModeratorAlert) {
        if self.hide_moderator_alerts && alert.is_warning {
            alert.cancel();
        }
    }

    fn settings_changed(&mut self) {
        self.sync_afk_timer();
    }

    fn room_entered(&mut self, _: &RoomEntered) {
        self.stays = false;
        self.sync_afk_timer();
    }

    fn user_posed(&mut self, posed: &Posed) {
        let Some(sitting) = own_sitting_pose(posed.user.is_me, posed.pose) else {
            return;
        };
        let Some(room) = Room.info() else {
            return;
        };
        self.sitting_room = Some(room.id);
        self.sitting = sitting;
    }

    fn room_left(&mut self) {
        self.stays = false;
        self.sitting = false;
        self.sitting_room = None;
        self.stop_afk_timer();
    }
}

impl Guard {
    fn sync_afk_timer(&mut self) {
        let should_run = self.keep_active && Room.info().is_some();
        if self.afk_running == should_run {
            return;
        }
        self.timer.stop();
        self.afk_running = should_run;
        if should_run {
            self.timer
                .automate(AFK_PERIOD, |guard: &mut Self| guard.send_afk_activity());
        }
    }

    fn stop_afk_timer(&mut self) {
        self.timer.stop();
        self.afk_running = false;
    }

    fn send_afk_activity(&mut self) {
        if !self.keep_active || Room.info().is_none() {
            self.stop_afk_timer();
            return;
        }
        let Some(me) = Me.user() else {
            return;
        };
        let sitting = self.sitting_room == Room.info().map(|room| room.id) && self.sitting;
        if should_send_expression(sitting, me.dance) {
            Outgoing::AvatarExpression.send(0);
            self.afk_debug("Sent avatar expression 0");
            return;
        }
        let tiles = Room.tiles();
        let Some(max_x) = tiles.iter().map(|tile| tile.x).max() else {
            return;
        };
        let Some(max_y) = tiles.iter().map(|tile| tile.y).max() else {
            return;
        };
        let (x, y) = (max_x + 1, max_y + 1);
        Outgoing::MoveAvatar.send((x, y));
        let message = Hotel
            .translate("Moved avatar to {}, {}")
            .replacen("{}", &x.to_string(), 1)
            .replacen("{}", &y.to_string(), 1);
        self.afk_debug(&message);
    }

    fn afk_debug(&self, message: &str) {
        if self.afk_debug {
            let notice = Hotel.translate("[AfkDebug] {}").replacen("{}", message, 1);
            Chat.notice(notice);
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        ui.group("Your avatar", |ui| {
            ui.toggle("Do not walk", &mut self.stays);
            ui.toggle("Do not turn to look", &mut self.no_turn)
                .tip("When you click somebody");
            ui.toggle("Do not trade", &mut self.no_trade)
                .tip("The trades close on their own");
            ui.toggle("Hide moderator warnings", &mut self.hide_moderator_alerts);
            if ui
                .toggle("Stay active while away", &mut self.keep_active)
                .changed()
            {
                self.sync_afk_timer();
            }
        });
    }
}

#[actions]
impl Guard {
    /// Stops walking, or walks again.
    #[command("walkblock")]
    fn stand_still(&mut self) {
        switch("Do not walk", &mut self.stays);
    }

    /// Stops turning to look at those you click, or turns again.
    #[command("turnblock")]
    fn face_front(&mut self) {
        switch("Do not turn to look", &mut self.no_turn);
    }

    /// Refuses every trade, or accepts them again.
    #[command("tradeblock")]
    fn refuse_trades(&mut self) {
        switch("Do not trade", &mut self.no_trade);
    }

    /// Toggles periodic activity while you are in a room to avoid going idle.
    #[command("afk")]
    fn toggle_afk(&mut self) {
        switch("Stay active while away", &mut self.keep_active);
        self.sync_afk_timer();
    }

    /// Shows what :afk sends in each room, or hides those messages.
    #[command("afkdebug")]
    fn toggle_afk_debug(&mut self) {
        switch("AFK debug", &mut self.afk_debug);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_only_stops_what_was_asked() {
        let mut guard = Guard {
            stays: true,
            ..Guard::default()
        };
        let (mut step, mut turn) = (Walk::new((4, 5)), Turn::new((4, 5)));
        guard.walk(&mut step);
        guard.turn(&mut turn);
        assert_eq!((step.is_cancelled(), turn.is_cancelled()), (true, false));
    }

    #[test]
    fn moderator_warnings_are_hidden_without_replacing_them_with_a_notice() {
        let mut guard = Guard {
            hide_moderator_alerts: true,
            ..Guard::default()
        };
        let mut warning = ModeratorAlert::new(true, "Warning".to_owned());
        guard.moderator_alert(&mut warning);
        assert!(warning.is_cancelled());

        let mut message = ModeratorAlert::new(false, "Message".to_owned());
        guard.moderator_alert(&mut message);
        assert!(!message.is_cancelled());
    }

    #[test]
    fn only_tracks_posture_changes_for_the_own_avatar() {
        assert_eq!(own_sitting_pose(true, Pose::Sit), Some(true));
        assert_eq!(own_sitting_pose(true, Pose::Stand), Some(false));
        assert_eq!(own_sitting_pose(false, Pose::Sit), None);
    }

    #[test]
    fn sitting_takes_priority_over_dancing_for_afk_activity() {
        assert!(should_send_expression(true, Dance::Normal));
        assert!(should_send_expression(true, Dance::Rollie));
        assert!(should_send_expression(false, Dance::Stop));
        assert!(!should_send_expression(false, Dance::Normal));
    }

    #[test]
    fn leaving_a_room_restores_walk_block_to_its_default() {
        let mut guard = Guard {
            stays: true,
            ..Guard::default()
        };

        guard.room_left(&RoomLeft { id: 1 });

        let mut step = Walk::new((4, 5));
        guard.walk(&mut step);
        assert!(!step.is_cancelled());
    }
}
