//! Clock telemetry module: local time/date + configurable world clocks.

use crate::config::WorldClockEntry;
use chrono::{FixedOffset, Local, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorldClockTime {
    pub label: String,
    pub time: String,
    pub date: String,
    pub offset_label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClockMetrics {
    pub local_time: String,
    pub local_time_short: String,
    pub local_date: String,
    pub utc_time: String,
    pub world_clocks: Vec<WorldClockTime>,
}

pub fn sample_clock(entries: &[WorldClockEntry]) -> ClockMetrics {
    let now_local = Local::now();
    let now_utc = Utc::now();

    let world_clocks = entries
        .iter()
        .map(|entry| {
            let secs = entry.offset_minutes * 60;
            let offset = FixedOffset::east_opt(secs).unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
            let dt = now_utc.with_timezone(&offset);
            let h = entry.offset_minutes / 60;
            let m = (entry.offset_minutes % 60).abs();
            let offset_label = if m == 0 {
                format!("UTC{:+}", h)
            } else {
                format!("UTC{:+}:{:02}", h, m)
            };
            WorldClockTime {
                label: entry.label.clone(),
                time: dt.format("%H:%M:%S").to_string(),
                date: dt.format("%a, %b %d").to_string(),
                offset_label,
            }
        })
        .collect();

    ClockMetrics {
        local_time: now_local.format("%H:%M:%S").to_string(),
        local_time_short: now_local.format("%H:%M").to_string(),
        local_date: now_local.format("%A, %B %d, %Y").to_string(),
        utc_time: now_utc.format("%H:%M:%S UTC").to_string(),
        world_clocks,
    }
}
