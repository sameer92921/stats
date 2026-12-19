//! Battery telemetry module via IOKit AppleSmartBattery (ioreg) and pmset.

use crate::sys::{parse_ioreg_bool, parse_ioreg_i64, parse_ioreg_u64, run_cmd};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BatteryMetrics {
    pub present: bool,
    pub level_pct: f64,
    pub is_charging: bool,
    pub on_ac_power: bool,
    pub state: String,
    pub time_remaining_mins: Option<u64>,
    pub cycle_count: Option<u64>,
    pub health_pct: Option<f64>,
    pub temperature_c: Option<f64>,
    pub voltage_v: Option<f64>,
    pub amperage_a: Option<f64>,
    pub wattage_w: Option<f64>,
    pub max_capacity: Option<u64>,
    pub design_capacity: Option<u64>,
}

pub struct BatteryReader {
    tick: u32,
    last: BatteryMetrics,
}

impl BatteryReader {
    pub fn new() -> Self {
        Self {
            tick: 0,
            last: BatteryMetrics::default(),
        }
    }

    pub fn sample(&mut self) -> BatteryMetrics {
        if self.tick % 4 != 0 && self.tick > 0 {
            self.tick = self.tick.wrapping_add(1);
            return self.last.clone();
        }
        self.tick = self.tick.wrapping_add(1);

        let Some(out) = run_cmd("/usr/sbin/ioreg", &["-rn", "AppleSmartBattery"]) else {
            return BatteryMetrics {
                present: false,
                state: "Desktop / No Battery".to_string(),
                ..Default::default()
            };
        };

        if out.trim().is_empty() {
            return BatteryMetrics {
                present: false,
                state: "Desktop / No Battery".to_string(),
                ..Default::default()
            };
        }

        let current_cap = parse_ioreg_u64(&out, "CurrentCapacity")
            .or_else(|| parse_ioreg_u64(&out, "AppleRawCurrentCapacity"))
            .unwrap_or(0);
        let max_cap = parse_ioreg_u64(&out, "MaxCapacity")
            .or_else(|| parse_ioreg_u64(&out, "AppleRawMaxCapacity"))
            .unwrap_or(100);
        let design_cap = parse_ioreg_u64(&out, "DesignCapacity");
        let apple_raw_max = parse_ioreg_u64(&out, "AppleRawMaxCapacity");

        let is_charging = parse_ioreg_bool(&out, "IsCharging").unwrap_or(false);
        let on_ac_power = parse_ioreg_bool(&out, "ExternalConnected").unwrap_or(false);
        let fully_charged = parse_ioreg_bool(&out, "FullyCharged").unwrap_or(false);
        let cycle_count = parse_ioreg_u64(&out, "CycleCount");

        let level_pct = if max_cap > 0 {
            (current_cap as f64 / max_cap as f64 * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        let health_pct = match (apple_raw_max.or(Some(max_cap)), design_cap) {
            (Some(m), Some(d)) if d > 0 && m > 0 && d > 100 => {
                Some((m as f64 / d as f64 * 100.0).clamp(0.0, 100.0))
            }
            _ => None,
        };

        let temperature_c = parse_ioreg_i64(&out, "Temperature").and_then(|t| {
            let c = t as f64 / 100.0;
            if c > 0.0 && c < 100.0 {
                Some(c)
            } else {
                None
            }
        });

        let voltage_v = parse_ioreg_u64(&out, "Voltage").map(|mv| mv as f64 / 1000.0);
        let amperage_a = parse_ioreg_i64(&out, "Amperage").map(|ma| ma as f64 / 1000.0);
        let wattage_w = match (voltage_v, amperage_a) {
            (Some(v), Some(a)) => Some(v * a.abs()),
            _ => None,
        };

        let time_remaining_mins = parse_ioreg_u64(&out, "TimeRemaining")
            .filter(|&m| m > 0 && m < 65_535);

        let state = if is_charging {
            "Charging".to_string()
        } else if fully_charged && on_ac_power {
            "Full (AC)".to_string()
        } else if on_ac_power {
            "AC Power".to_string()
        } else {
            "Battery".to_string()
        };

        let metrics = BatteryMetrics {
            present: true,
            level_pct,
            is_charging,
            on_ac_power,
            state,
            time_remaining_mins,
            cycle_count,
            health_pct,
            temperature_c,
            voltage_v,
            amperage_a,
            wattage_w,
            max_capacity: apple_raw_max.or(Some(max_cap)),
            design_capacity: design_cap,
        };
        self.last = metrics.clone();
        metrics
    }
}
