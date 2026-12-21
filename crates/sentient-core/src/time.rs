//! Virtual calendar. One simulation tick is one virtual minute.

use serde::{Deserialize, Serialize};

pub const TICKS_PER_HOUR: u64 = 60;
pub const TICKS_PER_DAY: u64 = 24 * TICKS_PER_HOUR;
pub const DAYS_PER_WEEK: u64 = 7;
pub const DAYS_PER_SEASON: u64 = 14;
pub const DAYS_PER_YEAR: u64 = DAYS_PER_SEASON * 4;
/// Worlds start at 06:00 on day 0.
pub const START_TICK: u64 = 6 * TICKS_PER_HOUR;

pub const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "Spring",
            Season::Summer => "Summer",
            Season::Autumn => "Autumn",
            Season::Winter => "Winter",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Clock {
    pub tick: u64,
    pub day: u64,
    pub minute_of_day: u32,
    pub hour: u32,
    pub minute: u32,
    pub weekday: u32,
    pub season: Season,
    pub day_of_season: u32,
    pub year: u32,
}

impl Clock {
    pub fn at(tick: u64) -> Clock {
        let day = tick / TICKS_PER_DAY;
        let minute_of_day = (tick % TICKS_PER_DAY) as u32;
        let season = match (day % DAYS_PER_YEAR) / DAYS_PER_SEASON {
            0 => Season::Spring,
            1 => Season::Summer,
            2 => Season::Autumn,
            _ => Season::Winter,
        };
        Clock {
            tick,
            day,
            minute_of_day,
            hour: minute_of_day / 60,
            minute: minute_of_day % 60,
            weekday: (day % DAYS_PER_WEEK) as u32,
            season,
            day_of_season: (day % DAYS_PER_SEASON) as u32 + 1,
            year: (day / DAYS_PER_YEAR) as u32 + 1,
        }
    }

    pub fn is_weekend(&self) -> bool {
        self.weekday >= 5
    }

    pub fn hour_f(&self) -> f32 {
        self.minute_of_day as f32 / 60.0
    }

    pub fn weekday_name(&self) -> &'static str {
        WEEKDAYS[self.weekday as usize]
    }

    pub fn label(&self) -> String {
        format!(
            "{} {:02}:{:02}, {} {} of Year {}",
            self.weekday_name(),
            self.hour,
            self.minute,
            self.season.name(),
            self.day_of_season,
            self.year
        )
    }

    pub fn date_label(&self) -> String {
        format!(
            "{}, {} {}, Year {}",
            self.weekday_name(),
            self.season.name(),
            self.day_of_season,
            self.year
        )
    }
}

/// Daylight factor 0 (night) .. 1 (noon), smooth across dawn/dusk.
pub fn daylight(minute_of_day: u32, season: Season) -> f32 {
    let (rise, set) = match season {
        Season::Spring => (6.0, 19.5),
        Season::Summer => (5.25, 20.75),
        Season::Autumn => (6.5, 18.75),
        Season::Winter => (7.5, 17.25),
    };
    let h = minute_of_day as f32 / 60.0;
    let ramp = 1.25;
    if h < rise - ramp * 0.5 || h > set + ramp * 0.5 {
        0.0
    } else if h < rise + ramp * 0.5 {
        (h - (rise - ramp * 0.5)) / ramp
    } else if h > set - ramp * 0.5 {
        1.0 - (h - (set - ramp * 0.5)) / ramp
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_math() {
        let c = Clock::at(START_TICK);
        assert_eq!((c.day, c.hour, c.minute), (0, 6, 0));
        let c = Clock::at(TICKS_PER_DAY * 15 + 13 * 60 + 5);
        assert_eq!(c.day, 15);
        assert_eq!(c.hour, 13);
        assert_eq!(c.minute, 5);
        assert_eq!(c.season, Season::Summer);
        assert_eq!(c.weekday, 1);
    }

    #[test]
    fn daylight_bounds() {
        assert_eq!(daylight(0, Season::Summer), 0.0);
        assert_eq!(daylight(12 * 60, Season::Winter), 1.0);
        let dusk = daylight(19 * 60 + 30, Season::Spring);
        assert!(dusk > 0.0 && dusk < 1.0);
    }
}
