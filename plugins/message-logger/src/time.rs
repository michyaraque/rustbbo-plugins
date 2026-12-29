use plugins::prelude::*;

pub const SECONDS_IN_A_DAY: i64 = 86_400;
const OFFSET_STEP: i64 = 900;

pub fn iso(seconds: i64) -> String {
    format!("{}T{}Z", date_text(seconds.div_euclid(SECONDS_IN_A_DAY)), clock_of(seconds))
}

fn clock_of(seconds: i64) -> String {
    let second_of_day = seconds.rem_euclid(SECONDS_IN_A_DAY);
    format!("{:02}:{:02}:{:02}", second_of_day / 3_600, second_of_day % 3_600 / 60, second_of_day % 60)
}

pub fn date_text(day: i64) -> String {
    let (year, month, day) = date_of(day);
    format!("{year:04}-{month:02}-{day:02}")
}

pub fn day_of_text(text: &str) -> Option<i64> {
    let mut parts = text.splitn(3, '-').map(str::parse::<i64>);
    let (year, month, day) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then(|| days_since_1970(year, month, day))
}

pub fn days_since_1970(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month_from_march = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

pub fn date_of(days_since_1970: i64) -> (i64, i64, i64) {
    let days_since_year_0_march = days_since_1970 + 719_468;
    let era = days_since_year_0_march.div_euclid(146_097);
    let day_of_era = days_since_year_0_march.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 { month_from_march + 3 } else { month_from_march - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub fn weekday_from_monday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

pub fn days_in_month(year: i64, month: i64) -> i64 {
    let (next_year, next_month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    days_since_1970(next_year, next_month, 1) - days_since_1970(year, month, 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    offset: i64,
    pub today: i64,
}

impl LocalTime {
    pub fn now() -> Self {
        Self::between(Clock.now(), Clock.seconds())
    }

    pub fn between(local: Date, utc_seconds: i64) -> Self {
        let local_day = days_since_1970(i64::from(local.year), i64::from(local.month), i64::from(local.day));
        let local_seconds =
            local_day * SECONDS_IN_A_DAY + i64::from(local.hour) * 3_600 + i64::from(local.minute) * 60 + i64::from(local.second);
        let offset = ((local_seconds - utc_seconds) as f64 / OFFSET_STEP as f64).round() as i64 * OFFSET_STEP;
        Self { offset, today: (utc_seconds + offset).div_euclid(SECONDS_IN_A_DAY) }
    }

    pub fn day(&self, seconds: i64) -> i64 {
        (seconds + self.offset).div_euclid(SECONDS_IN_A_DAY)
    }

    pub fn clock(&self, seconds: i64) -> String {
        clock_of(seconds + self.offset)
    }

    pub fn short_clock(&self, seconds: i64) -> String {
        let mut clock = self.clock(seconds);
        clock.truncate(5);
        clock
    }

    pub fn day_name(&self, day: i64) -> String {
        match self.today - day {
            0 => Hotel.translate("Today"),
            1 => Hotel.translate("Yesterday"),
            _ => date_text(day),
        }
    }
}
