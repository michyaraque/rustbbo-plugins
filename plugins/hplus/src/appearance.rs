use plugins::prelude::*;
use plugins::ui::Named;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::area::{Area, Named as AreaNamed};
use crate::feedback::{switch, tell};
use crate::seasons;

const DEFAULT_WINDOWS: Color = Color::rgb(193, 50, 112);
const DEFAULT_HEADER: Color = Color::rgb(117, 30, 75);
const DEFAULT_BAR: Color = Color::rgb(117, 30, 75);
const DEFAULT_WINDOWS_HEX: &str = "#C13270";
const DEFAULT_HEADER_HEX: &str = "#751E4B";
const DEFAULT_BAR_HEX: &str = "#751E4B";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Seasons {
    #[default]
    On,
    Off,
}

impl plugins::serde::Serialize for Seasons {
    fn serialize<S: plugins::serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(*self == Self::On)
    }
}

impl<'de> plugins::serde::Deserialize<'de> for Seasons {
    fn deserialize<D: plugins::serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        <bool as plugins::serde::Deserialize>::deserialize(deserializer)
            .map(|enabled| if enabled { Self::On } else { Self::Off })
    }
}

#[part]
pub struct Appearance {
    official_design: bool,
    window_hex: Option<String>,
    window_transparency: Option<String>,
    header_hex: Option<String>,
    bar_hex: Option<String>,
    bar_transparency: Option<String>,
    seasons: Seasons,
    effect: Option<Effect>,
    hand_item: Option<HandItem>,
    #[skip]
    #[default("#C13270")]
    window_hex_text: String,
    #[skip]
    #[default("0.0")]
    window_transparency_text: String,
    #[skip]
    #[default("#751E4B")]
    header_hex_text: String,
    #[skip]
    #[default("#751E4B")]
    bar_hex_text: String,
    #[skip]
    #[default("0.5")]
    bar_transparency_text: String,
    #[skip]
    last_window_hex: Option<String>,
    #[skip]
    last_window_transparency: Option<String>,
    #[skip]
    last_header_hex: Option<String>,
    #[skip]
    last_bar_hex: Option<String>,
    #[skip]
    last_bar_transparency: Option<String>,
    #[skip]
    effect_search: String,
    #[skip]
    hand_item_search: String,
    #[skip]
    applied_landing: Option<seasons::LandingSeason>,
    #[skip]
    applied_color_day: Option<Day>,
    #[skip]
    color_timer: Timer,
}

fn hex(color: Color) -> String {
    format!("#{:06X}", color.number())
}

fn transparency(text: &str) -> Option<u8> {
    let value = text.parse::<f32>().ok()?;
    (value.is_finite() && (0.0..=1.0).contains(&value)).then_some((value * 100.0).round() as u8)
}

fn seasonal_colors_active(seasons: Seasons, today: Day) -> bool {
    seasons == Seasons::On && seasons::colors(today).is_some()
}

fn sync_text(value: &Option<String>, text: &mut String, last: &mut Option<String>, default: &str) {
    if value != last {
        *text = value.clone().unwrap_or_else(|| default.to_owned());
        *last = value.clone();
    }
}

fn search_key(text: &str) -> String {
    text.nfkd()
        .filter(|character| !is_combining_mark(*character))
        .flat_map(char::to_lowercase)
        .collect()
}

impl Area for Appearance {
    fn settings(&mut self) -> Vec<AreaNamed<'_>> {
        vec![
            ("Official design", &mut self.official_design),
            ("Another colour for the windows", &mut self.window_hex),
            ("Transparency of the windows", &mut self.window_transparency),
            ("Another colour for the header", &mut self.header_hex),
            ("Another colour for the bottom bar", &mut self.bar_hex),
            ("Transparency of the bottom bar", &mut self.bar_transparency),
            ("Colours of the season", &mut self.seasons),
            ("Effect", &mut self.effect),
            ("In the hand", &mut self.hand_item),
        ]
    }
}

#[events]
impl Events for Appearance {
    fn settings_changed(&mut self) {
        sync_text(
            &self.window_hex,
            &mut self.window_hex_text,
            &mut self.last_window_hex,
            DEFAULT_WINDOWS_HEX,
        );
        sync_text(
            &self.window_transparency,
            &mut self.window_transparency_text,
            &mut self.last_window_transparency,
            "0.0",
        );
        sync_text(
            &self.header_hex,
            &mut self.header_hex_text,
            &mut self.last_header_hex,
            DEFAULT_HEADER_HEX,
        );
        sync_text(
            &self.bar_hex,
            &mut self.bar_hex_text,
            &mut self.last_bar_hex,
            DEFAULT_BAR_HEX,
        );
        sync_text(
            &self.bar_transparency,
            &mut self.bar_transparency_text,
            &mut self.last_bar_transparency,
            "0.5",
        );
        let today = Clock.today();
        self.sync_landing(today);
        self.apply_colors(today);
        self.dress();
        if !self.color_timer.is_running() {
            self.color_timer
                .every(Duration::from_secs(60), |appearance: &mut Self| {
                    appearance.refresh_season();
                });
        }
    }
}

impl Appearance {
    pub(super) fn header_color(&self) -> Option<Color> {
        self.header_color_for(Clock.today())
    }

    fn header_color_for(&self, today: Day) -> Option<Color> {
        if self.official_design {
            return None;
        }

        let season = if self.seasons == Seasons::On {
            seasons::colors(today)
        } else {
            None
        };

        Some(
            season
                .and_then(|_| seasons::header_color(today))
                .or_else(|| self.header_hex.as_deref().and_then(Color::named))
                .unwrap_or(DEFAULT_HEADER),
        )
    }

    fn sync_landing(&mut self, today: Day) {
        let landing = if !self.official_design && self.seasons == Seasons::On {
            seasons::for_day(today)
        } else {
            None
        };
        if self.applied_landing == landing {
            return;
        }
        if let Some(landing) = landing {
            for &(name, value) in seasons::variables(landing) {
                Hotel.set_external_variable(name, value);
            }
        } else if self.applied_landing.is_some() {
            for name in seasons::LANDING_VARIABLE_NAMES {
                Hotel.reset_external_variable(name);
            }
        }
        self.applied_landing = landing;
    }

    pub(super) fn refresh_season(&mut self) {
        let today = Clock.today();
        if self.applied_color_day != Some(today) {
            self.sync_landing(today);
            self.apply_colors(today);
        }
    }

    fn apply_colors(&mut self, today: Day) {
        if self.official_design {
            Theme.window_color(None);
            Theme.header_color(None);
            Theme.window_opacity(100);
            Theme.bar_color(None);
            Theme.bar_opacity(100);
            self.applied_color_day = Some(today);
            return;
        }

        let season = if self.seasons == Seasons::On {
            seasons::colors(today)
        } else {
            None
        };
        Theme.window_color(Some(season.map_or_else(
            || {
                self.window_hex
                    .as_deref()
                    .and_then(Color::named)
                    .unwrap_or(DEFAULT_WINDOWS)
            },
            |(windows, _)| windows,
        )));
        Theme.header_color(self.header_color_for(today));
        Theme.window_opacity(
            100 - self
                .window_transparency
                .as_deref()
                .and_then(transparency)
                .unwrap_or(0),
        );
        Theme.bar_color(Some(season.map_or_else(
            || {
                self.bar_hex
                    .as_deref()
                    .and_then(Color::named)
                    .unwrap_or(DEFAULT_BAR)
            },
            |(_, bar)| bar,
        )));
        Theme.bar_opacity(
            100 - self
                .bar_transparency
                .as_deref()
                .and_then(transparency)
                .unwrap_or(50),
        );
        self.applied_color_day = Some(today);
    }

    fn dress(&self) {
        Things::Me.clean();
        if let Some(effect) = &self.effect {
            Things::Me.pretend_effect(effect);
        }
        if let Some(item) = &self.hand_item {
            Things::Me.pretend_hand_item(item);
        }
    }

    pub fn draw(&mut self, ui: &mut Ui) {
        ui.text("What you change here, only you see. In the last tab you can undo it all.")
            .small();
        ui.group("Windows and bottom bar", |ui| self.draw_client(ui));
    }

    pub fn draw_me(&mut self, ui: &mut Ui) {
        ui.group("Your avatar, as you see it", |ui| self.draw_avatar(ui));
    }

    fn draw_client(&mut self, ui: &mut Ui) {
        ui.toggle("Official design", &mut self.official_design);
        if self.official_design {
            return;
        }

        let mut seasons = self.seasons == Seasons::On;
        if ui.toggle("Colours of the season", &mut seasons).changed() {
            self.seasons = if seasons { Seasons::On } else { Seasons::Off };
        }
        let season_colors_active = seasonal_colors_active(self.seasons, Clock.today());
        if !season_colors_active {
            Self::draw_color(
                ui,
                "Another colour for the windows",
                "Hex colour for the windows",
                &mut self.window_hex,
                &mut self.window_hex_text,
                DEFAULT_WINDOWS,
            );
        }
        Self::draw_transparency(
            ui,
            "Transparency of the windows",
            &mut self.window_transparency,
            &mut self.window_transparency_text,
            0,
        );
        if !season_colors_active {
            Self::draw_color(
                ui,
                "Another colour for the header",
                "Hex colour for the header",
                &mut self.header_hex,
                &mut self.header_hex_text,
                DEFAULT_HEADER,
            );
            Self::draw_color(
                ui,
                "Another colour for the bottom bar",
                "Hex colour for the bottom bar",
                &mut self.bar_hex,
                &mut self.bar_hex_text,
                DEFAULT_BAR,
            );
        }
        Self::draw_transparency(
            ui,
            "Transparency of the bottom bar",
            &mut self.bar_transparency,
            &mut self.bar_transparency_text,
            50,
        );
    }

    fn draw_color(
        ui: &mut Ui,
        label: &str,
        hex_label: &str,
        color: &mut Option<String>,
        text: &mut String,
        default: Color,
    ) {
        if ui.input(hex_label, text).placeholder("#C13270").changed() {
            *color = Some(text.clone());
        }
        let mut selected = color.as_deref().and_then(Color::named).unwrap_or(default);
        if Color::named(text.trim()).is_none() {
            ui.text("Use six hexadecimal digits, such as #C13270")
                .small();
        }
        if ui.color(label, &mut selected).changed() {
            *color = Some(hex(selected));
            *text = hex(selected);
        }
    }

    fn draw_transparency(
        ui: &mut Ui,
        label: &str,
        value: &mut Option<String>,
        text: &mut String,
        default: u8,
    ) {
        if ui.input(label, text).placeholder("0.5").changed() {
            *value = Some(text.clone());
        }
        let mut selected = value.as_deref().and_then(transparency).unwrap_or(default);
        if transparency(text).is_none() {
            ui.text("Use a number from 0 to 1").small();
        }
        if ui.slider(label, &mut selected, 0..=100).changed() {
            let formatted = format!("{:.2}", f32::from(selected) / 100.0);
            *value = Some(formatted.clone());
            *text = formatted;
        }
    }

    fn draw_avatar(&mut self, ui: &mut Ui) {
        ui.input("Search effects", &mut self.effect_search)
            .placeholder("Search")
            .longest(24);
        let search = search_key(&self.effect_search);
        let mut effects = vec!["Nothing".to_owned()];
        effects.extend(
            Effect::all()
                .iter()
                .filter(|effect| search_key(&effect.name()).contains(&search))
                .map(|effect| effect.name().into_owned()),
        );
        let mut chosen = self
            .effect
            .as_ref()
            .map_or_else(|| "Nothing".to_owned(), |effect| effect.name().into_owned());
        if ui.pick_text("Effect", &mut chosen, &effects).changed() {
            self.effect = if chosen == "Nothing" {
                None
            } else {
                Effect::named(&chosen).or_else(|| chosen.parse().ok().map(Effect::numbered))
            };
        }

        ui.input("Search item", &mut self.hand_item_search)
            .placeholder("Search")
            .longest(24);
        let search = search_key(&self.hand_item_search);
        let mut items = vec!["Nothing".to_owned()];
        items.extend(
            HandItem::all()
                .iter()
                .filter(|item| search_key(&item.name()).contains(&search))
                .map(|item| item.name().into_owned()),
        );
        let mut chosen = self
            .hand_item
            .as_ref()
            .map_or_else(|| "Nothing".to_owned(), |item| item.name().into_owned());
        if ui.pick_text("In the hand", &mut chosen, &items).changed() {
            self.hand_item = if chosen == "Nothing" {
                None
            } else {
                HandItem::named(&chosen).or_else(|| chosen.parse().ok().map(HandItem::numbered))
            };
        }
    }
}

#[actions]
impl Appearance {
    /// Paints the windows: `:wincolor blue`. Without a colour, uses the default custom colour.
    #[command("wincolor")]
    fn paint_windows(&mut self, color: Option<Color>) {
        self.window_hex = color.map(hex);
        self.window_hex_text = self
            .window_hex
            .clone()
            .unwrap_or_else(|| DEFAULT_WINDOWS_HEX.to_owned());
    }

    /// Paints the header: `:headercolor blue`. Without a colour, uses the default custom colour.
    #[command("headercolor")]
    fn paint_header(&mut self, color: Option<Color>) {
        self.header_hex = color.map(hex);
        self.header_hex_text = self
            .header_hex
            .clone()
            .unwrap_or_else(|| DEFAULT_HEADER_HEX.to_owned());
    }

    /// Paints the bottom bar: `:barcolor pink`. Without a colour, uses the default custom colour.
    #[command("barcolor")]
    fn paint_bar(&mut self, color: Option<Color>) {
        self.bar_hex = color.map(hex);
        self.bar_hex_text = self
            .bar_hex
            .clone()
            .unwrap_or_else(|| DEFAULT_BAR_HEX.to_owned());
    }

    /// Paints the windows with the colours of the season, or stops.
    #[command("seasonal")]
    fn follow_seasons(&mut self) {
        let mut seasons = self.seasons == Seasons::On;
        switch("Colours of the season", &mut seasons);
        self.seasons = if seasons { Seasons::On } else { Seasons::Off };
    }

    /// Shows an effect on you by its name. Only you see it. Without a name, none.
    #[command("fx")]
    fn pretend_effect(&mut self, name: String) {
        self.effect = Effect::named(&name).or_else(|| name.parse().ok().map(Effect::numbered));
        if self.effect.is_none() && !name.is_empty() {
            tell("There is nothing with that name");
        }
    }

    /// Shows something in your hand by its name. Only you see it. Without a name, nothing.
    #[command("handitem")]
    fn pretend_hand_item(&mut self, name: String) {
        self.hand_item =
            HandItem::named(&name).or_else(|| name.parse().ok().map(HandItem::numbered));
        if self.hand_item.is_none() && !name.is_empty() {
            tell("There is nothing with that name");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_custom_colors_and_opacity_match_the_preferences() {
        let appearance = Appearance::default();
        assert!(!appearance.official_design);
        assert_eq!(appearance.seasons, Seasons::On);
        assert_eq!(
            (
                appearance
                    .window_hex
                    .as_deref()
                    .and_then(Color::named)
                    .unwrap_or(DEFAULT_WINDOWS),
                appearance
                    .header_hex
                    .as_deref()
                    .and_then(Color::named)
                    .unwrap_or(DEFAULT_HEADER),
                appearance
                    .bar_hex
                    .as_deref()
                    .and_then(Color::named)
                    .unwrap_or(DEFAULT_BAR),
                appearance
                    .bar_transparency
                    .as_deref()
                    .and_then(transparency)
                    .unwrap_or(50)
            ),
            (DEFAULT_WINDOWS, DEFAULT_HEADER, DEFAULT_BAR, 50)
        );
    }

    #[test]
    fn transparency_text_is_limited_to_a_unit_interval() {
        assert_eq!(
            [
                transparency("0"),
                transparency("0.5"),
                transparency("1"),
                transparency("1.1"),
                transparency(""),
            ],
            [Some(0), Some(50), Some(100), None, None]
        );
    }

    #[test]
    fn search_ignores_accents_and_case() {
        assert_eq!(search_key("Poción de HÉROE"), search_key("pocion de heroe"));
        assert!(search_key("poción").contains(&search_key("pocion")));
        assert!(search_key("pocion").contains(&search_key("poción")));
    }

    #[test]
    fn seasonal_setting_keeps_its_boolean_saved_format() {
        assert_eq!(serde_json::to_string(&Seasons::On).unwrap(), "true");
        assert_eq!(
            serde_json::from_str::<Seasons>("false").unwrap(),
            Seasons::Off
        );
    }

    #[test]
    fn custom_color_controls_lock_only_while_seasonal_colors_are_active() {
        let day = |month, day| Day {
            year: 2026,
            month,
            day,
        };
        assert!(seasonal_colors_active(Seasons::On, day(10, 4)));
        assert!(seasonal_colors_active(Seasons::On, day(12, 24)));
        assert!(!seasonal_colors_active(Seasons::Off, day(10, 4)));
        assert!(!seasonal_colors_active(Seasons::On, day(11, 4)));
    }
}
