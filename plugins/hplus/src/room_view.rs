use plugins::prelude::*;

use crate::area::{Area, Named};
use crate::feedback::{switch, tell};
use crate::widgets::{optional, own_color};

const USUAL_LIGHT: u8 = 160;
const USUAL_SIZE: u32 = 100;

fn show(part: ScreenPart, is_out: bool) {
    if is_out {
        Theme.hide(part)
    } else {
        Theme.show(part)
    }
}

/// How you see the room. Nobody else sees it.
#[part]
pub struct RoomView {
    brightness: Option<u8>,
    light: Option<Color>,
    background: Option<Color>,
    size: Option<u32>,
    no_wheel: bool,
    is_kept: bool,
    no_adverts: bool,
    no_information: bool,
    no_ignored_mark: bool,
    no_right_click_context_menu: bool,
    #[skip]
    fitted: Option<u32>,
    #[skip]
    furni: String,
    #[skip]
    state: i32,
}

impl Area for RoomView {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![
            ("Another light", &mut self.brightness),
            ("Colour of the light", &mut self.light),
            ("Another background", &mut self.background),
            ("Always this size", &mut self.size),
            ("The wheel does not change the size", &mut self.no_wheel),
            ("Keep the room as it is", &mut self.is_kept),
            ("Hide advertisements", &mut self.no_adverts),
            ("Hide the information panel", &mut self.no_information),
            (
                "Hide the mark of those you ignore",
                &mut self.no_ignored_mark,
            ),
            (
                "Block right-click context menu",
                &mut self.no_right_click_context_menu,
            ),
        ]
    }
}

#[events]
impl Events for RoomView {
    fn settings_changed(&mut self) {
        match self.brightness {
            Some(brightness) => Scenery.light(self.light.unwrap_or(Color::WHITE), brightness),
            None => Scenery.usual_light(),
        }
        match self.background {
            Some(color) => Scenery.background(color),
            None => Scenery.usual_background(),
        }
        if self.no_adverts {
            Things::Adverts.hide()
        } else {
            Things::Adverts.clean()
        }
        show(ScreenPart::Information, self.no_information);
        show(ScreenPart::IgnoredMark, self.no_ignored_mark);
        if self.fitted != self.size {
            self.fit();
        }
    }

    fn room_entered(&mut self) {
        self.is_kept = false;
        self.fit();
    }

    fn room_left(&mut self) {
        self.is_kept = false;
    }

    fn zoom(&mut self, zoom: &mut ZoomChange) {
        if self.no_wheel && zoom.by_wheel {
            zoom.cancel();
        }
    }

    fn right_click(&mut self, click: &mut RightClick) {
        if self.no_right_click_context_menu {
            click.cancel();
        }
    }

    #[packets(
        Incoming::HeightMapUpdate,
        Incoming::AreaHide,
        Incoming::ObjectRemoveMultiple,
        Incoming::ItemRemoveMultiple
    )]
    fn packet_in(&mut self, packet: &mut PacketIn) {
        if self.is_kept {
            packet.cancel();
        }
    }
}

impl RoomView {
    fn set_fixed_size(&mut self, percent: Option<u32>) {
        self.size = percent.map(|percent| percent.clamp(50, 400));
    }

    fn fit(&mut self) {
        match self.size {
            Some(size) => Camera.set_zoom_percent(size),
            None if self.fitted.is_some() => Camera.set_zoom(Zoom::Normal),
            None => {}
        }
        self.fitted = self.size;
    }

    pub fn draw(&mut self, ui: &mut Ui, draw_extra: impl FnOnce(&mut Ui)) {
        ui.group("Light and background", |ui| self.draw_light(ui));
        ui.group("The view", |ui| {
            self.draw_view(ui);
            draw_extra(ui);
            ui.row(|ui| {
                if ui.button("Centre the room").clicked() {
                    Camera.reset();
                }
                if ui.button("Spin the room").clicked() {
                    RoomShow::Spin.play();
                }
            });
        });
    }

    pub fn draw_in_room(&mut self, ui: &mut Ui) {
        ui.toggle("Hide the information panel", &mut self.no_information)
            .tip("What opens on the right when you click something");
        ui.toggle(
            "Hide the mark of those you ignore",
            &mut self.no_ignored_mark,
        );
        ui.toggle(
            "Block right-click context menu",
            &mut self.no_right_click_context_menu,
        );
    }

    pub fn draw_ghosts(&mut self, ui: &mut Ui) {
        ui.group("A furni that only you see", |ui| {
            self.draw_ghost_controls(ui)
        });
    }

    fn draw_light(&mut self, ui: &mut Ui) {
        optional(
            ui,
            "Another light",
            &mut self.brightness,
            USUAL_LIGHT,
            |ui, brightness| {
                ui.slider("Brightness", brightness, 0..=255);
                own_color(ui, "Colour of the light", &mut self.light);
            },
        );
        own_color(ui, "Another background", &mut self.background);
    }

    fn draw_view(&mut self, ui: &mut Ui) {
        optional(
            ui,
            "Always this size",
            &mut self.size,
            USUAL_SIZE,
            |ui, size| {
                ui.slider("Size", size, 50..=400).step(10.0);
            },
        );
        ui.toggle("The wheel does not change the size", &mut self.no_wheel);
        ui.toggle("Keep the room as it is", &mut self.is_kept)
            .tip("The floor, the walls and the hidden parts stay as you see them now");
        ui.toggle("Hide advertisements", &mut self.no_adverts);
    }

    fn draw_ghost_controls(&mut self, ui: &mut Ui) {
        ui.input("Its name", &mut self.furni)
            .placeholder("The one of the shop");
        ui.slider("Its state", &mut self.state, 0..=20);
        ui.row(|ui| {
            if ui.button("Put it where I am").clicked() {
                self.show_furni();
            }
            if ui.button("Take them all away").clicked() {
                Scenery.remove_ghosts();
            }
        });
    }

    fn show_furni(&self) {
        let Some(spot) = Me.user().and_then(|me| me.spot()) else {
            return;
        };
        match FurniClass::named(&self.furni) {
            Some(class) => class.show_ghost(spot.tile, spot.direction, self.state),
            None => tell("There is nothing with that name"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM_UPDATES: [Incoming; 4] = [
        Incoming::HeightMapUpdate,
        Incoming::AreaHide,
        Incoming::ObjectRemoveMultiple,
        Incoming::ItemRemoveMultiple,
    ];

    #[test]
    fn keep_room_blocks_room_updates_and_unblocks_them_when_disabled() {
        for name in ROOM_UPDATES {
            let mut view = RoomView {
                is_kept: true,
                ..RoomView::default()
            };
            let mut packet = PacketIn::new(name, Vec::new());
            view.packet_in(&mut packet);
            assert!(packet.is_cancelled(), "{name:?} should be blocked");

            view.is_kept = false;
            let mut packet = PacketIn::new(name, Vec::new());
            view.packet_in(&mut packet);
            assert!(!packet.is_cancelled(), "{name:?} should pass through");
        }
    }

    #[test]
    fn keeping_a_room_resets_when_leaving_a_room() {
        let mut view = RoomView {
            is_kept: true,
            ..RoomView::default()
        };
        view.room_left(&RoomLeft { id: 1 });
        assert!(!view.is_kept);
    }

    #[test]
    fn right_click_context_menus_are_blocked_only_when_enabled() {
        let mut blocked = RoomView {
            no_right_click_context_menu: true,
            ..RoomView::default()
        };
        let mut allowed = RoomView::default();
        let mut blocked_click = RightClick::new(Target::Nothing, None, Held::default());
        let mut allowed_click = RightClick::new(Target::Nothing, None, Held::default());

        blocked.right_click(&mut blocked_click);
        allowed.right_click(&mut allowed_click);

        assert!(blocked_click.is_cancelled());
        assert!(!allowed_click.is_cancelled());
    }
}

#[actions]
impl RoomView {
    /// Lights the room from 0 to 255. Without a number, as always.
    #[command("roomlight")]
    fn set_light(&mut self, brightness: Option<u8>) {
        self.brightness = brightness;
    }

    /// Changes the colour behind the room: `:bgcolor blue`. Without a colour, as always.
    #[command("bgcolor")]
    fn set_background(&mut self, color: Option<Color>) {
        self.background = color;
    }

    /// Sees every room at this size: 100 is the usual one, 200 is double. Without a number, as always.
    #[command("size")]
    fn set_size(&mut self, percent: Option<u32>) {
        self.set_fixed_size(percent);
    }

    /// Sees every room at this size: 100 is the usual one, 200 is double. Without a number, as always.
    #[command("zoomf")]
    fn set_fixed_zoom(&mut self, percent: Option<u32>) {
        self.set_fixed_size(percent);
    }

    /// Puts the room back in the middle.
    #[command("rescam")]
    fn centre(&mut self) {
        Camera.reset();
    }

    /// Spins the room for a moment.
    #[command("rotate")]
    fn spin(&mut self) {
        RoomShow::Spin.play();
    }

    /// Keeps the floor and the walls as you see them, or lets them change.
    #[command("changes")]
    fn keep_room(&mut self) {
        switch("Keep the room as it is", &mut self.is_kept);
    }

    /// Hides the advertisements, or shows them.
    #[command("adblock")]
    fn hide_adverts(&mut self) {
        switch("Hide advertisements", &mut self.no_adverts);
    }

    /// Hides the information panel on the right, or shows it.
    #[command("infostand")]
    fn hide_information(&mut self) {
        switch("Hide the information panel", &mut self.no_information);
    }

    /// Puts a furni where you are that only you see, by its name.
    #[command("spawn")]
    #[ask("Which furni?")]
    fn show_ghost(&mut self, name: String) {
        self.furni = name;
        self.show_furni();
    }

    /// Takes away the furni that only you see.
    #[command("cspawn")]
    fn remove_ghosts(&mut self) {
        Scenery.remove_ghosts();
    }
}
