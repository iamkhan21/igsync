use crate::{parse_date, profile, CalendarWorkout};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Naming {
    #[default]
    Original,
    Date,
    Weekday,
    DateWeekday,
    Duration,
    DateDuration,
}

impl Naming {
    pub fn title(self, w: &CalendarWorkout) -> String {
        let mut prefix = String::new();
        let mut suffix = String::new();
        if let Ok(day) = parse_date(&w.start_date) {
            let date = format!("{} {:.3}", day.day(), day.month().to_string());
            let weekday = format!("{:.3}", day.weekday().to_string());
            prefix = match self {
                Self::Date | Self::DateDuration => format!("{date} · "),
                Self::Weekday => format!("{weekday} · "),
                Self::DateWeekday => format!("{date} {weekday} · "),
                _ => String::new(),
            };
        }
        if matches!(self, Self::Duration | Self::DateDuration) {
            let doc = &w.workout_doc;
            let secs = profile::duration(doc, &profile::profile(doc));
            let minutes = (secs / 60.0).round() as u32;
            suffix = match (minutes / 60, minutes % 60) {
                (0, 0) => String::new(),
                (0, m) => format!(" · {m}m"),
                (h, 0) => format!(" · {h}h"),
                (h, m) => format!(" · {h}h {m}m"),
            };
        }
        let space = 64 - prefix.chars().count() - suffix.chars().count();
        let name: String = w.name.chars().take(space).collect();
        format!("{prefix}{name}{suffix}")
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    pub naming: Naming,
    pub automatic: bool,
    pub completed: bool,
    pub missed: bool,
    pub days: u8,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            naming: Naming::Original,
            automatic: false,
            completed: true,
            missed: true,
            days: 7,
        }
    }
}

impl Preferences {
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            matches!(self.days, 0 | 1 | 3 | 7 | 14 | 30),
            "Invalid retention period"
        );
        anyhow::ensure!(
            !self.automatic || self.completed || self.missed,
            "Select a cleanup category"
        );
        Ok(())
    }
}
