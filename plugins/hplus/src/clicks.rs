use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::feedback::switch;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Choice)]
enum DisabledChooserPolicy {
    #[default]
    #[label("Block")]
    Block,
    #[label("Allow")]
    Allow,
}

/// What a click of the room does.
#[part]
pub struct Clicks {
    uses_at_once: bool,
    ctrl_uses: bool,
    never_uses: bool,
    shift_stays: bool,
    block_wired_user_clicks: bool,
    block_wired_when_chooser_disabled: DisabledChooserPolicy,
    #[skip]
    chooser_disabled: Option<bool>,
    #[skip]
    manual_user_click: Option<(i32, u64)>,
    #[skip]
    manual_click_sequence: u64,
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
            (
                "Block wired clicks when the user chooser is open but the room owner disabled it",
                &mut self.block_wired_when_chooser_disabled,
            ),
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

    #[packets(Incoming::ConfigurationItemStates)]
    fn packet_in(&mut self, packet: &mut PacketIn) {
        if let Some((_, chooser_disabled)) = packet.read::<(bool, bool)>() {
            self.chooser_disabled = Some(chooser_disabled);
        }
    }

    #[packets(Outgoing::WiredClickUser)]
    fn packet_out(&mut self, packet: &mut PacketOut) {
        let manual_user_click = packet
            .read::<i32>()
            .is_some_and(|index| take_manual_user_click(index, &mut self.manual_user_click));
        if manual_user_click {
            return;
        }
        if blocks_wired_user_click(
            self.block_wired_user_clicks,
            self.block_wired_when_chooser_disabled == DisabledChooserPolicy::Block,
            Page::UserList.is_open(),
            self.chooser_disabled,
            false,
        ) {
            packet.cancel();
        }
    }

    fn room_left(&mut self, _: &RoomLeft) {
        self.chooser_disabled = None;
        self.manual_user_click = None;
    }
}

fn take_manual_user_click(index: i32, pending: &mut Option<(i32, u64)>) -> bool {
    if pending.is_some_and(|(user, _)| user == index) {
        *pending = None;
        true
    } else {
        false
    }
}

fn blocks_wired_user_click(
    block_all: bool,
    block_for_disabled_chooser: bool,
    chooser_open: bool,
    chooser_disabled: Option<bool>,
    manual_user_click: bool,
) -> bool {
    if manual_user_click {
        return false;
    }
    let owner_policy_blocks =
        block_for_disabled_chooser && chooser_open && chooser_disabled.unwrap_or(true);
    owner_policy_blocks || block_all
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

    pub fn draw_in_room(&mut self, ui: &mut Ui) {
        let mut block = self.block_wired_when_chooser_disabled == DisabledChooserPolicy::Block;
        if ui
            .toggle(
                "Block wired clicks when the user chooser is open but the room owner disabled it",
                &mut block,
            )
            .changed()
        {
            self.block_wired_when_chooser_disabled = if block {
                DisabledChooserPolicy::Block
            } else {
                DisabledChooserPolicy::Allow
            };
        }
    }

    pub fn click_user(&mut self, user: User) {
        self.manual_click_sequence = self.manual_click_sequence.wrapping_add(1);
        let request = (user.index, self.manual_click_sequence);
        self.manual_user_click = Some(request);
        user.click();
        Clock.after(Duration::from_secs(2), move |clicks: &mut Self| {
            if clicks.manual_user_click == Some(request) {
                clicks.manual_user_click = None;
            }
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
        assert!(blocks_wired_user_click(true, false, false, None, false));
        assert!(!blocks_wired_user_click(false, false, false, None, false));
    }

    #[test]
    fn chooser_policy_blocks_only_while_open_and_unknown_is_disabled() {
        assert!(blocks_wired_user_click(false, true, true, None, false));
        assert!(blocks_wired_user_click(
            false,
            true,
            true,
            Some(true),
            false
        ));
        assert!(!blocks_wired_user_click(
            false,
            true,
            true,
            Some(false),
            false
        ));
        assert!(!blocks_wired_user_click(
            false,
            true,
            false,
            Some(true),
            false
        ));
        assert!(!blocks_wired_user_click(
            false,
            false,
            true,
            Some(true),
            false
        ));
    }

    #[test]
    fn explicit_user_click_overrides_both_wired_click_blocks() {
        assert!(!blocks_wired_user_click(true, true, true, Some(true), true));
    }

    #[test]
    fn manual_click_marker_only_matches_its_target_user() {
        let mut pending = Some((42, 1));
        assert!(take_manual_user_click(42, &mut pending));
        assert_eq!(pending, None);

        pending = Some((42, 2));
        assert!(!take_manual_user_click(43, &mut pending));
        assert_eq!(pending, Some((42, 2)));
    }
}
