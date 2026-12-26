use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::feedback::{switch, tell};

/// What can happen to you without you wanting it.
#[part]
pub struct Guard {
    stays: bool,
    no_turn: bool,
    no_trade: bool,
    no_wired: bool,
    hide_moderator_alerts: bool,
}

impl Area for Guard {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![
            ("Do not walk", &mut self.stays),
            ("Do not turn to look", &mut self.no_turn),
            ("Do not trade", &mut self.no_trade),
            ("Hide moderator warnings", &mut self.hide_moderator_alerts),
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
}

impl Guard {
    pub fn draw(&mut self, ui: &mut Ui) {
        ui.group("Your avatar", |ui| {
            ui.toggle("Do not walk", &mut self.stays);
            ui.toggle("Do not turn to look", &mut self.no_turn)
                .tip("When you click somebody");
            ui.toggle("Do not trade", &mut self.no_trade)
                .tip("The trades close on their own");
            ui.toggle("Hide moderator warnings", &mut self.hide_moderator_alerts);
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

    /// Says that hiding wired clicks is temporarily unavailable.
    #[command("wcublock")]
    fn hide_clicks(&mut self) {
        tell("This feature is temporarily unavailable.");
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
}
