use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::feedback::switch;

/// What a click of the room does.
#[part]
pub struct Clicks {
    uses_at_once: bool,
    ctrl_uses: bool,
    never_uses: bool,
    shift_stays: bool,
    block_wired_user_clicks: bool,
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
        stop_turning_in_playing_mode(
            turn,
            ClientSetting::ClickThroughAvatars.is_on(),
            is_user_tile,
        );
    }

    #[packets(Outgoing::WiredClickUser)]
    fn packet_out(&mut self, packet: &mut PacketOut) {
        if self.block_wired_user_clicks {
            packet.cancel();
        }
    }
}

fn stop_turning_in_playing_mode(turn: &mut Turn, is_playing: bool, is_user_tile: bool) {
    if is_playing && is_user_tile {
        turn.cancel();
    }
}

impl Clicks {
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
            let setting = ClientSetting::ClickThroughAvatars;
            let mut click_through = setting.is_on();
            if ui
                .toggle("Click through people", &mut click_through)
                .tip("To reach what is behind them")
                .changed()
            {
                if click_through {
                    setting.turn_on();
                } else {
                    setting.turn_off();
                }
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

    /// Clicks through people to reach what is behind, or clicks them again.
    #[command("playing")]
    fn click_through(&mut self) {
        let setting = ClientSetting::ClickThroughAvatars;
        let mut click_through = setting.is_on();
        switch("Click through people", &mut click_through);
        if click_through {
            setting.turn_on();
        } else {
            setting.turn_off();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn playing_mode_stops_turning_but_does_not_change_other_turns() {
        let (mut playing, mut ordinary) = (Turn::new((4, 5)), Turn::new((4, 5)));
        stop_turning_in_playing_mode(&mut playing, true, true);
        stop_turning_in_playing_mode(&mut ordinary, true, false);
        assert!(playing.is_cancelled());
        assert!(!ordinary.is_cancelled());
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
}
