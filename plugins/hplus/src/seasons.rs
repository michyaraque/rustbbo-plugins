use plugins::api::Day;
use plugins::color::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LandingSeason {
    Halloween,
    Christmas,
}

pub const LANDING_VARIABLE_NAMES: [&str; 18] = [
    "landing.view.background_right.uri",
    "landing.view.background_gradient.uri",
    "landing.view.background_gradient_top.uri",
    "landing.view.bgobject.1",
    "landing.view.bgobject.2",
    "landing.view.bgobject.3",
    "landing.view.bgobject.4",
    "landing.view.bgobject.5",
    "landing.view.bgobject.6",
    "landing.view.bgobject.7",
    "landing.view.bgobject.8",
    "landing.view.bgobject.9",
    "landing.view.bgobject.10",
    "landing.view.bgobject.11",
    "landing.view.bgobject.12",
    "landing.view.bgobject.13",
    "landing.view.bgobject.14",
    "landing.view.bgobject.15",
];

const HALLOWEEN_VARIABLES: [(&str, &str); 18] = [
    (
        "landing.view.background_right.uri",
        "https://images.habbo.com/c_images/reception/background_right_hween15.png",
    ),
    (
        "landing.view.background_gradient.uri",
        "https://images.habbo.com/c_images/reception/background_gradient_Oct23.png",
    ),
    (
        "landing.view.background_gradient_top.uri",
        "https://images.habbo.com/c_images/reception/background_gradient_Oct23.png",
    ),
    (
        "landing.view.bgobject.1",
        "album1584/HSE23;randomwalk;50;-20;0;50;10;30;500",
    ),
    (
        "landing.view.bgobject.2",
        "album1584/HSE23;randomwalk;250;-20;0;20;20;10;1500",
    ),
    (
        "landing.view.bgobject.3",
        "album1584/HSE23;randomwalk;500;-20;0;20;30;10;750",
    ),
    (
        "landing.view.bgobject.4",
        "album1584/HSE23;randomwalk;750;-20;0;30;30;30;2000",
    ),
    (
        "landing.view.bgobject.5",
        "album1584/HSE23;randomwalk;850;-20;0;20;40;25;1700",
    ),
    (
        "landing.view.bgobject.6",
        "album1584/HSE23;randomwalk;1000;-20;0;30;30;30;2500",
    ),
    (
        "landing.view.bgobject.7",
        "album1584/HSE23;randomwalk;1250;-20;0;50;40;10;1000",
    ),
    (
        "landing.view.bgobject.8",
        "album1584/HSE23;randomwalk;1500;-20;0;40;60;30;500",
    ),
    (
        "landing.view.bgobject.9",
        "album1584/HSE23;randomwalk;1750;-20;0;20;20;10;1500",
    ),
    (
        "landing.view.bgobject.10",
        "album1584/HSE23;randomwalk;2000;-20;0;20;20;10;750",
    ),
    (
        "landing.view.bgobject.11",
        "album1584/HSE23;randomwalk;2250;-20;0;30;30;30;2000",
    ),
    (
        "landing.view.bgobject.12",
        "album1584/HSE23;randomwalk;2500;-20;0;30;30;30;2500",
    ),
    (
        "landing.view.bgobject.13",
        "album1584/HSE23;randomwalk;2750;-20;0;40;60;30;1000",
    ),
    (
        "landing.view.bgobject.14",
        "album1584/HSE23;randomwalk;3000;-20;0;50;40;10;2000",
    ),
    (
        "landing.view.bgobject.15",
        "album1584/HSE23;randomwalk;3500;-20;0;30;10;30;500",
    ),
];

const CHRISTMAS_VARIABLES: [(&str, &str); 18] = [
    (
        "landing.view.background_right.uri",
        "https://images.habbo.com/c_images/reception/xmas15_background_hotel_right.png",
    ),
    (
        "landing.view.background_gradient.uri",
        "https://images.habbo.com/c_images/xmas2012/Layer_4_stars_blue_8bit.png",
    ),
    (
        "landing.view.background_gradient_top.uri",
        "https://images.habbo.com/c_images/xmas2012/Layer_4_stars_blue_8bit.png",
    ),
    (
        "landing.view.bgobject.1",
        "xmas2012/snowflake_size_1;randomwalk;50;-20;0;50;10;30;500",
    ),
    (
        "landing.view.bgobject.2",
        "xmas2012/snowflake_size_2;randomwalk;250;-20;0;20;20;10;1500",
    ),
    (
        "landing.view.bgobject.3",
        "xmas2012/snowflake_size_1_blurred;randomwalk;500;-20;0;20;30;10;750",
    ),
    (
        "landing.view.bgobject.4",
        "xmas2012/snowflake_size_2;randomwalk;750;-20;0;30;30;30;2000",
    ),
    (
        "landing.view.bgobject.5",
        "xmas2012/snowflake_size_2;randomwalk;850;-20;0;20;40;25;1700",
    ),
    (
        "landing.view.bgobject.6",
        "xmas2012/snowflake_size_1_blurred;randomwalk;1000;-20;0;30;30;30;2500",
    ),
    (
        "landing.view.bgobject.7",
        "xmas2012/snowflake_size_2;randomwalk;1250;-20;0;50;40;10;1000",
    ),
    (
        "landing.view.bgobject.8",
        "xmas2012/snowflake_size_1;randomwalk;1500;-20;0;40;60;30;500",
    ),
    (
        "landing.view.bgobject.9",
        "xmas2012/snowflake_size_2;randomwalk;1750;-20;0;20;20;10;1500",
    ),
    (
        "landing.view.bgobject.10",
        "xmas2012/snowflake_size_1;randomwalk;2000;-20;0;20;20;10;750",
    ),
    (
        "landing.view.bgobject.11",
        "xmas2012/snowflake_size_2;randomwalk;2250;-20;0;30;30;30;2000",
    ),
    (
        "landing.view.bgobject.12",
        "xmas2012/snowflake_size_1;randomwalk;2500;-20;0;30;30;30;2500",
    ),
    (
        "landing.view.bgobject.13",
        "xmas2012/snowflake_size_2blurred;randomwalk;2750;-20;0;40;60;30;1000",
    ),
    (
        "landing.view.bgobject.14",
        "xmas2012/snowflake_size_2;randomwalk;3000;-20;0;50;40;10;2000",
    ),
    (
        "landing.view.bgobject.15",
        "xmas2012/snowflake_size_1;randomwalk;3500;-20;0;30;10;30;500",
    ),
];

pub fn for_day(today: Day) -> Option<LandingSeason> {
    match (today.month, today.day) {
        (10, _) => Some(LandingSeason::Halloween),
        (12, _) | (1, 1) => Some(LandingSeason::Christmas),
        _ => None,
    }
}

pub fn variables(season: LandingSeason) -> &'static [(&'static str, &'static str)] {
    match season {
        LandingSeason::Halloween => &HALLOWEEN_VARIABLES,
        LandingSeason::Christmas => &CHRISTMAS_VARIABLES,
    }
}

pub fn colors(today: Day) -> Option<(Color, Color)> {
    match for_day(today)? {
        LandingSeason::Halloween => {
            Some((Color::rgb(0xF0, 0x5D, 0x1A), Color::rgb(0x64, 0x01, 0x82)))
        }
        LandingSeason::Christmas => {
            Some((Color::rgb(0x06, 0x75, 0x11), Color::rgb(0x69, 0x05, 0x05)))
        }
    }
}

pub fn header_color(today: Day) -> Option<Color> {
    colors(today).map(|(_, bar)| bar)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn day(month: u8, day: u8) -> Day {
        Day {
            year: 2026,
            month,
            day,
        }
    }

    #[test]
    fn only_october_and_christmas_dates_have_seasonal_colors() {
        assert_eq!(for_day(day(10, 4)), Some(LandingSeason::Halloween));
        assert_eq!(
            colors(day(10, 4)),
            Some((Color::rgb(240, 93, 26), Color::rgb(100, 1, 130)))
        );
        assert_eq!(for_day(day(12, 24)), Some(LandingSeason::Christmas));
        assert_eq!(for_day(day(1, 1)), Some(LandingSeason::Christmas));
        assert_eq!(for_day(day(1, 2)), None);
        assert_eq!(for_day(day(11, 1)), None);
    }

    #[test]
    fn each_season_has_all_landing_variables_in_the_reset_list() {
        for season in [LandingSeason::Halloween, LandingSeason::Christmas] {
            let variables = variables(season);
            assert_eq!(variables.len(), LANDING_VARIABLE_NAMES.len());
            assert_eq!(
                variables.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
                LANDING_VARIABLE_NAMES
            );
        }
    }
}
