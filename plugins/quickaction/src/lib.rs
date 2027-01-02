use plugins::prelude::*;

const WINDOW_NAME: &str = "Quick";
const DEFAULT_ACTIONS: [u8; 9] = [0, 1, 2, 5, 3, 7, 6, 4, 8];
const DEFAULT_DANCE_TOP: [u8; 3] = [0, 1, 2];
const DEFAULT_DANCE_BOTTOM: [u8; 2] = [3, 4];
const DEFAULT_SIGNS: [u8; 18] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17,
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Actions,
    DanceTop,
    DanceBottom,
    Signs,
}

#[plugin]
struct QuickAction {
    /// Keep the panel closed when entering a room.
    stay_closed: bool,
    /// Saved order of the 9 action buttons (Sit..Thumbs Up).
    action_order: Vec<u8>,
    /// Saved order of the top dance row (Normal, Pogo, Stop).
    dance_top_order: Vec<u8>,
    /// Saved order of the bottom dance row (Rollie, Duck).
    dance_bottom_order: Vec<u8>,
    /// Saved order of the 18 sign buttons.
    sign_order: Vec<u8>,
    /// Whether live reorder mode is active.
    #[skip]
    editing_order: bool,
    /// First selected button while swapping in reorder mode.
    #[skip]
    selected_slot: Option<(Group, usize)>,
}

impl QuickAction {
    fn ensure_orders(&mut self) {
        if !is_permutation(&self.action_order, DEFAULT_ACTIONS.len()) {
            self.action_order = DEFAULT_ACTIONS.to_vec();
        }
        if !is_permutation(&self.dance_top_order, DEFAULT_DANCE_TOP.len()) {
            self.dance_top_order = DEFAULT_DANCE_TOP.to_vec();
        }
        if !is_permutation(&self.dance_bottom_order, DEFAULT_DANCE_BOTTOM.len()) {
            self.dance_bottom_order = DEFAULT_DANCE_BOTTOM.to_vec();
        }
        if !is_permutation(&self.sign_order, DEFAULT_SIGNS.len()) {
            self.sign_order = DEFAULT_SIGNS.to_vec();
        }
    }

    fn is_selected(&self, group: Group, pos: usize) -> bool {
        self.editing_order && self.selected_slot == Some((group, pos))
    }

    fn swap_or_select(&mut self, group: Group, pos: usize) {
        match self.selected_slot {
            Some((sel_group, sel_pos)) if sel_group == group => {
                self.order_mut(group).swap(sel_pos, pos);
                self.selected_slot = None;
            }
            _ => {
                self.selected_slot = Some((group, pos));
            }
        }
    }

    fn order_mut(&mut self, group: Group) -> &mut Vec<u8> {
        match group {
            Group::Actions => &mut self.action_order,
            Group::DanceTop => &mut self.dance_top_order,
            Group::DanceBottom => &mut self.dance_bottom_order,
            Group::Signs => &mut self.sign_order,
        }
    }

    fn button_style(&self, base: u32, border: u32, ink: u32, selected: bool) -> Style {
        if selected {
            Style::new()
                .color(Color::of(0x4A3A14))
                .border(Color::of(0xF5A623), 1)
                .round(4)
                .ink(Color::of(0xFEF08A))
        } else {
            Style::new()
                .color(Color::of(base))
                .border(Color::of(border), 1)
                .round(4)
                .ink(Color::of(ink))
        }
    }

    fn handle_action_click(&mut self, pos: usize, id: u8) {
        if self.editing_order {
            self.swap_or_select(Group::Actions, pos);
            return;
        }
        match id {
            0 => Me.rest(Posture::Sit),
            1 => Me.rest(Posture::Stand),
            2 => Me.express(Expression::Wave),
            3 => Me.express(Expression::Kiss),
            4 => Me.express(Expression::SixSeven),
            5 => Me.express(Expression::Laugh),
            6 => Me.express(Expression::Sleep),
            7 => Me.express(Expression::Jump),
            8 => Me.express(Expression::ThumbUp),
            _ => {}
        }
    }

    fn handle_dance_top_click(&mut self, pos: usize, id: u8) {
        if self.editing_order {
            self.swap_or_select(Group::DanceTop, pos);
            return;
        }
        match id {
            0 => Me.dance(Dance::Normal),
            1 => Me.dance(Dance::PogoMogo),
            2 => Me.dance(Dance::Stop),
            _ => {}
        }
    }

    fn handle_dance_bottom_click(&mut self, pos: usize, id: u8) {
        if self.editing_order {
            self.swap_or_select(Group::DanceBottom, pos);
            return;
        }
        match id {
            3 => Me.dance(Dance::Rollie),
            4 => Me.dance(Dance::DuckFunk),
            _ => {}
        }
    }

    fn handle_sign_click(&mut self, pos: usize, id: u8) {
        if self.editing_order {
            self.swap_or_select(Group::Signs, pos);
            return;
        }
        let sign = match id {
            0 => Sign::One,
            1 => Sign::Two,
            2 => Sign::Three,
            3 => Sign::Four,
            4 => Sign::Five,
            5 => Sign::Six,
            6 => Sign::Seven,
            7 => Sign::Eight,
            8 => Sign::Nine,
            9 => Sign::Ten,
            10 => Sign::Zero,
            11 => Sign::Smile,
            12 => Sign::Skull,
            13 => Sign::Heart,
            14 => Sign::YellowCard,
            15 => Sign::RedCard,
            16 => Sign::Football,
            17 => Sign::Exclamation,
            _ => return,
        };
        Me.hold_sign(sign);
    }

    fn draw_action_button(&mut self, ui: &mut Ui, pos: usize, id: u8) {
        let (img, label, tip) = match id {
            0 => (image!("ic_sit.png"), "Sit", "Sit"),
            1 => (image!("ic_stand.png"), "Stand", "Stand"),
            2 => (image!("ic_wave.png"), "Wave", "Wave"),
            3 => (image!("ic_kiss.png"), "Kiss", "Kiss (HC/VIP)"),
            4 => (image!("ic_sixseven.png"), "67", "67 (HC/VIP)"),
            5 => (image!("ic_laugh.png"), "Laugh", "Laugh (HC/VIP)"),
            6 => (image!("ic_idle.png"), "Idle", "Idle (ZzZ)"),
            7 => (image!("ic_jump.png"), "Jump", "Jump (HC/VIP)"),
            8 => (image!("ic_thumbs.png"), "Thumbs Up", "Thumbs Up"),
            _ => return,
        };
        let style = self.button_style(0x2B303A, 0x3E4552, 0xFFFFFF, self.is_selected(Group::Actions, pos));
        if ui.button(label).icon(img).tip(tip).style(style).clicked() {
            self.handle_action_click(pos, id);
        }
    }

    fn draw_dance_top_button(&mut self, ui: &mut Ui, pos: usize, id: u8) {
        let (label, tip, is_stop) = match id {
            0 => ("Norm", "Normal", false),
            1 => ("Pogo", "Pogo Mogo (HC)", false),
            2 => ("Stop", "Stop dance", true),
            _ => return,
        };
        let (bg, border) = if is_stop {
            (0xA61E2A, 0xD93845)
        } else {
            (0x2B303A, 0x3E4552)
        };
        let style = self.button_style(bg, border, 0xFFFFFF, self.is_selected(Group::DanceTop, pos));
        if ui.button(label).tip(tip).style(style).clicked() {
            self.handle_dance_top_click(pos, id);
        }
    }

    fn draw_dance_bottom_button(&mut self, ui: &mut Ui, pos: usize, id: u8) {
        let (label, tip) = match id {
            3 => ("Rollie", "Rollie (HC)"),
            4 => ("Duck", "Duck Funk (HC)"),
            _ => return,
        };
        let style = self.button_style(0x2B303A, 0x3E4552, 0xFFFFFF, self.is_selected(Group::DanceBottom, pos));
        if ui.button(label).tip(tip).style(style).clicked() {
            self.handle_dance_bottom_click(pos, id);
        }
    }

    fn draw_sign_button(&mut self, ui: &mut Ui, pos: usize, id: u8) {
        let selected = self.is_selected(Group::Signs, pos);
        let clicked = match id {
            0..=10 => {
                let text = match id {
                    0 => "1",
                    1 => "2",
                    2 => "3",
                    3 => "4",
                    4 => "5",
                    5 => "6",
                    6 => "7",
                    7 => "8",
                    8 => "9",
                    9 => "10",
                    _ => "0",
                };
                let style = self.button_style(0x2B303A, 0x3E4552, 0xFFFFFF, selected);
                ui.button(text).style(style).clicked()
            }
            11 => {
                let style = self.button_style(0x2B303A, 0x3E4552, 0xFFFFFF, selected);
                ui.button("").icon(image!("ic_smile.png")).tip("Smile").style(style).clicked()
            }
            12 => {
                let style = self.button_style(0x2B303A, 0x3E4552, 0xFFFFFF, selected);
                ui.button("").icon(image!("ic_skull.png")).tip("Skull").style(style).clicked()
            }
            13 => {
                let style = self.button_style(0xC2255C, 0xE64980, 0xFFFFFF, selected);
                ui.button("").icon(image!("ic_heart.png")).tip("Heart").style(style).clicked()
            }
            14 => {
                let style = self.button_style(0xD9920B, 0xF5B638, 0x111318, selected);
                ui.button("").icon(image!("ic_yellow.png")).tip("Yellow Card").style(style).clicked()
            }
            15 => {
                let style = self.button_style(0xC92A2A, 0xE85959, 0xFFFFFF, selected);
                ui.button("").icon(image!("ic_red.png")).tip("Red Card").style(style).clicked()
            }
            16 => {
                let style = self.button_style(0x2B303A, 0x3E4552, 0xFFFFFF, selected);
                ui.button("").icon(image!("ic_ball.png")).tip("Football").style(style).clicked()
            }
            17 => {
                let style = self.button_style(0x1D8A4E, 0x2FB36B, 0xFFFFFF, selected);
                ui.button("!").tip("Exclamation").style(style).clicked()
            }
            _ => false,
        };
        if clicked {
            self.handle_sign_click(pos, id);
        }
    }
}

#[events]
impl Events for QuickAction {
    fn room_entered(&mut self, _: &RoomEntered) {
        if self.stay_closed {
            Windows.show(WINDOW_NAME, false);
        }
    }
}

#[actions]
impl QuickAction {
    /// Opens or closes the Quick panel.
    #[window("Quick", width = 180)]
    #[command("qa")]
    #[toolbar("icon.png", "Quick")]
    fn show_panel(&mut self, ui: &mut Ui) {
        self.ensure_orders();

        // Top pencil edit bar: click once to enter reorder mode, again to confirm.
        let (edit_img, edit_label, edit_style) = if self.editing_order {
            (
                image!("ic_check.png"),
                "Confirm order",
                Style::new()
                    .color(Color::of(0xF5A623))
                    .border(Color::of(0xFBBF24), 1)
                    .round(4)
                    .ink(Color::of(0x111318)),
            )
        } else {
            (
                image!("ic_edit.png"),
                "Edit order",
                Style::new()
                    .color(Color::of(0x20242B))
                    .border(Color::of(0x383E4A), 1)
                    .round(4)
                    .ink(Color::of(0xE2E8F0)),
            )
        };
        if ui.button(edit_label).icon(edit_img).style(edit_style).clicked() {
            self.editing_order = !self.editing_order;
            self.selected_slot = None;
        }

        // Actions column (Thumbs Up sits right below 67 by default).
        let actions = self.action_order.clone();
        for (pos, id) in actions.into_iter().enumerate() {
            self.draw_action_button(ui, pos, id);
        }

        ui.separator();

        // Dances section header (translated text + music note icon).
        ui.boxed(|ui| {
            ui.row(|ui| {
                ui.image(image!("ic_music.png"));
                ui.text("Dances");
            });
        })
        .color(Color::of(0x2E223E))
        .border(Color::of(0x6D4FA8))
        .round(4)
        .padding(4);

        let dance_top = self.dance_top_order.clone();
        ui.row(|ui| {
            for (pos, id) in dance_top.into_iter().enumerate() {
                self.draw_dance_top_button(ui, pos, id);
            }
        });

        let dance_bottom = self.dance_bottom_order.clone();
        ui.row(|ui| {
            for (pos, id) in dance_bottom.into_iter().enumerate() {
                self.draw_dance_bottom_button(ui, pos, id);
            }
        });

        ui.separator();

        // Signs 2x9 grid.
        let signs = self.sign_order.clone();
        for (row_idx, chunk) in signs.chunks(2).enumerate() {
            ui.row(|ui| {
                for (offset, &id) in chunk.iter().enumerate() {
                    self.draw_sign_button(ui, row_idx * 2 + offset, id);
                }
            });
        }

        ui.toggle("Keep closed on room enter", &mut self.stay_closed);
    }
}

fn is_permutation(list: &[u8], len: usize) -> bool {
    if list.len() != len {
        return false;
    }
    let mut seen = vec![false; len];
    for &id in list {
        let idx = id as usize;
        if idx >= len || seen[idx] {
            return false;
        }
        seen[idx] = true;
    }
    true
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;
    use super::*;

    #[test]
    fn default_order_places_thumbs_up_below_sixseven() {
        let mut plugin = QuickAction::default();
        plugin.ensure_orders();
        assert_eq!(plugin.action_order[7], 4); // 67
        assert_eq!(plugin.action_order[8], 8); // Thumbs Up
    }

    #[test]
    fn reorder_swaps_two_slots_in_same_group() {
        let mut qa = QuickAction::default();
        qa.ensure_orders();
        qa.editing_order = true;
        qa.handle_action_click(0, 0);
        qa.handle_action_click(8, 8);
        assert_eq!(qa.action_order[0], 8);
        assert_eq!(qa.action_order[8], 0);
        assert!(qa.selected_slot.is_none());
    }

    #[test]
    fn permutation_validator_rejects_duplicates() {
        assert!(is_permutation(&DEFAULT_ACTIONS, DEFAULT_ACTIONS.len()));
        assert!(!is_permutation(&[0, 0, 1, 2, 3, 4, 5, 6, 7], 9));
        assert!(!is_permutation(&[0, 1, 2], 9));
    }

    #[test]
    fn stay_closed_hides_window_on_room_enter() {
        let mut client = Client::with(QuickAction {
            stay_closed: true,
            ..QuickAction::default()
        });
        client.enters("Lobby");
        assert!(client.did(|| Windows.show(WINDOW_NAME, false)));
    }

    #[test]
    fn window_stays_open_when_stay_closed_is_off() {
        let mut client = Client::with(QuickAction::default());
        client.enters("Lobby");
        assert!(!client.did(|| Windows.show(WINDOW_NAME, false)));
    }
}
