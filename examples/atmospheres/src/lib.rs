use plugins::prelude::*;

const SPOTS: usize = 6;
const PARTY: [Color; SPOTS] = [
    Color::rgb(255, 0, 90),
    Color::rgb(0, 200, 255),
    Color::rgb(255, 210, 0),
    Color::rgb(140, 60, 255),
    Color::rgb(0, 255, 120),
    Color::rgb(255, 110, 0),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Choice)]
enum Air {
    #[default]
    Usual,
    Sunset,
    Moonlight,
    Candles,
    Disco,
    Dream,
    Film,
}

impl Air {
    fn atmosphere(self) -> Atmosphere {
        let air = Atmosphere::new();
        match self {
            Self::Usual => air,
            Self::Sunset => air.ambient(Color::rgb(255, 178, 128), 225).tint(Color::rgb(255, 240, 224)).saturation(115).vignette(20),
            Self::Moonlight => air.ambient(Color::rgb(108, 138, 255), 105).contrast(108).halo(90).vignette(35),
            Self::Candles => air.ambient(Color::rgb(255, 150, 96), 80).contrast(105).halo(100).vignette(40),
            Self::Disco => air.ambient(Color::rgb(120, 90, 210), 80).saturation(130).halo(120).vignette(25),
            Self::Dream => air.ambient(Color::rgb(255, 214, 245), 250).brightness(106).contrast(90).saturation(118).halo(130),
            Self::Film => air.saturation(0).contrast(125).vignette(55),
        }
    }
}

#[plugin]
struct Atmospheres {
    air: Air,
    #[default(100)]
    lamps: u8,
    has_lantern: bool,
    #[default(Color::rgb(255, 170, 80))]
    lantern_color: Color,
    #[skip]
    lantern: Option<LightId>,
    #[skip]
    spots: Vec<LightId>,
    #[skip]
    floor: Vec<Tile>,
    #[skip]
    beat: usize,
}

impl Atmospheres {
    fn light_up(&mut self) {
        Scenery.set_atmosphere(&self.air.atmosphere().lamps(self.lamps));
        Scenery.remove_lights();
        self.spots.clear();
        self.lantern = None;
        if let Some(me) = Me.user().filter(|_| self.has_lantern) {
            let light = Light::on(&me).color(self.lantern_color).strength(110).reach(4.5).height(1.2).flicker(18);
            self.lantern = Some(light.show());
        }
        if self.air == Air::Disco {
            self.floor = Room.tiles();
            self.spots = (0..SPOTS).filter_map(|spot| Some(self.spot(spot)?.show())).collect();
        }
    }

    fn spot(&self, spot: usize) -> Option<Light> {
        let steps = self.floor.len();
        let place = (spot * steps / SPOTS + self.beat * (spot * 2 + 3)) % steps.max(1);
        let color = PARTY[(spot + self.beat / 2) % SPOTS];
        Some(Light::on(*self.floor.get(place)?).color(color).strength(150).reach(4.0).height(2.0))
    }
}

#[events]
impl Events for Atmospheres {
    fn settings_changed(&mut self) {
        self.light_up();
    }

    fn room_entered(&mut self, _: &RoomEntered) {
        self.light_up();
    }
}

#[actions]
impl Atmospheres {
    /// Changes the light of the room: usual, sunset, moonlight, candles, disco, dream or film.
    #[command("air")]
    fn choose(&mut self, name: String) {
        match Air::OPTIONS.iter().find(|air| format!("{air:?}").eq_ignore_ascii_case(name.trim())) {
            Some(air) => self.air = *air,
            None => Chat.notice("There is no air with that name"),
        }
    }

    #[window("Atmospheres")]
    #[toolbar("icon.png", "Atmospheres", active = self.air != Air::Usual)]
    fn window(&mut self, ui: &mut Ui) {
        ui.radio("Light", &mut self.air);
        ui.slider("Lamps of the room", &mut self.lamps, 0..=200).step(10.0);
        ui.toggle("Carry a lantern", &mut self.has_lantern);
        if self.has_lantern {
            ui.color("Colour of the lantern", &mut self.lantern_color);
        }
    }

    #[every(Duration::from_millis(500))]
    fn dance(&mut self) {
        self.beat += 1;
        for (spot, id) in self.spots.iter().enumerate() {
            if let Some(light) = self.spot(spot) {
                id.change(&light);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    #[test]
    fn the_command_changes_the_air_of_the_room() {
        let mut client = Client::with(Atmospheres::default());
        client.command(":air film");
        assert_eq!(client.plugin().air, Air::Film);
        assert!(client.did(|| Scenery.set_atmosphere(&Air::Film.atmosphere().lamps(100))));
        client.command(":air soup");
        assert_eq!(client.plugin().air, Air::Film);
    }

    #[test]
    fn the_disco_moves_its_lights() {
        let mut client = Client::with(Atmospheres { air: Air::Disco, ..Atmospheres::default() });
        client.wait(Duration::from_secs(2));
        assert_eq!(client.plugin().spots.len(), SPOTS);
        assert!(client.plugin().beat > 1);
    }
}
