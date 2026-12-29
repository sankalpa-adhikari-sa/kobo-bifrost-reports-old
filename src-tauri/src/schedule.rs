//! When a report makes its file by itself.

use chrono::{DateTime, Datelike, Days, Local, NaiveTime, TimeDelta};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct Schedule {
    pub every: Every,
    /// `HH:MM`, for days and weeks.
    pub time: String,
    /// Sunday is 0.
    pub weekday: u32,
    /// Make no file when nothing changed since the last one.
    pub only_new: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Every {
    #[default]
    Never,
    Hour,
    Day,
    Week,
}

impl Schedule {
    /// The last moment, up to now, at which a file was due.
    fn latest(&self, now: DateTime<Local>) -> Option<DateTime<Local>> {
        let time = NaiveTime::parse_from_str(&self.time, "%H:%M").unwrap_or(NaiveTime::MIN);
        let back = match self.every {
            Every::Never | Every::Hour => return None,
            Every::Day => 1,
            Every::Week => 7,
        };
        let mut day = now.date_naive();
        if self.every == Every::Week {
            let ago = (now.weekday().num_days_from_sunday() + 7 - self.weekday % 7) % 7;
            day = day.checked_sub_days(Days::new(ago as u64))?;
        }
        // Skips a time the clocks jumped over.
        let at = |d: chrono::NaiveDate| d.and_time(time).and_local_timezone(Local).earliest();
        at(day).filter(|t| *t <= now).or_else(|| at(day.checked_sub_days(Days::new(back))?))
    }

    /// Whether its turn came since it was last checked. A turn missed while the app was closed
    /// is made up for once.
    pub fn is_due(&self, checked: Option<DateTime<Local>>, now: DateTime<Local>) -> bool {
        match (self.every, checked) {
            (Every::Never, _) => false,
            (_, None) => true,
            (Every::Hour, Some(c)) => now - c >= TimeDelta::hours(1),
            (_, Some(c)) => self.latest(now).is_some_and(|due| c < due),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(day: u32, hour: u32, minute: u32) -> DateTime<Local> {
        // 2026-12-27 is a Sunday.
        Local.with_ymd_and_hms(2026, 12, day, hour, minute, 0).unwrap()
    }

    #[test]
    fn knows_when_it_is_due() {
        let daily = Schedule { every: Every::Day, time: "17:00".into(), ..Default::default() };
        assert!(!daily.is_due(Some(at(28, 17, 1)), at(29, 16, 59)));
        assert!(daily.is_due(Some(at(28, 17, 1)), at(29, 17, 0)));
        assert!(!daily.is_due(Some(at(29, 17, 0)), at(29, 23, 0)));
        assert!(daily.is_due(Some(at(25, 9, 0)), at(29, 8, 0)), "missed while closed");

        let weekly = Schedule { every: Every::Week, time: "10:00".into(), weekday: 0, ..Default::default() };
        assert!(!weekly.is_due(Some(at(20, 10, 0)), at(27, 9, 0)));
        assert!(weekly.is_due(Some(at(20, 10, 0)), at(27, 10, 0)));
        assert!(!weekly.is_due(Some(at(27, 10, 0)), at(29, 12, 0)));

        let hourly = Schedule { every: Every::Hour, ..Default::default() };
        assert!(hourly.is_due(Some(at(29, 8, 0)), at(29, 9, 0)));
        assert!(!hourly.is_due(Some(at(29, 8, 0)), at(29, 8, 59)));
        assert!(!Schedule::default().is_due(None, at(29, 8, 0)));
    }
}
