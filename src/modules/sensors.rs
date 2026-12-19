//! Sensors telemetry module (thermal pressure, battery temp, GPU temp, and SMC helper if available).

use crate::sys::{parse_ioreg_i64, run_cmd};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SensorReading {
    pub name: String,
    pub value: f64,
    pub unit: String,
    pub category: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SensorsMetrics {
    pub readings: Vec<SensorReading>,
    pub max_temp_c: Option<f64>,
    pub thermal_state: String,
    pub fan_rpm: Vec<f64>,
}

pub struct SensorsReader {
    tick: u32,
    last: SensorsMetrics,
}

impl SensorsReader {
    pub fn new() -> Self {
        Self {
            tick: 0,
            last: SensorsMetrics::default(),
        }
    }

    pub fn sample(&mut self, battery_temp_c: Option<f64>, gpu_temp_c: Option<f64>) -> SensorsMetrics {
        if self.tick % 3 != 0 && !self.last.readings.is_empty() {
            self.tick = self.tick.wrapping_add(1);
            return self.last.clone();
        }
        self.tick = self.tick.wrapping_add(1);

        let mut readings = Vec::new();
        let mut fan_rpm = Vec::new();

        // Try reading SMC if an smc helper binary is bundled or installed
        let smc_paths = [
            "/Applications/Stats.app/Contents/Resources/smc",
            "/usr/local/bin/smc",
        ];
        let mut smc_found = false;
        for path in smc_paths {
            if Path::new(path).exists() {
                if let Some(out) = run_cmd(path, &["list", "-t"]) {
                    for line in out.lines() {
                        if let Some((key_part, val_part)) = line.split_once(']') {
                            let key = key_part.trim().trim_start_matches('[').trim();
                            if let Ok(val) = val_part.trim().parse::<f64>() {
                                if val > 0.0 && val < 130.0 && !key.is_empty() {
                                    readings.push(SensorReading {
                                        name: friendly_smc_name(key),
                                        value: val,
                                        unit: "°C".to_string(),
                                        category: "Temperature".to_string(),
                                    });
                                }
                            }
                        }
                    }
                    smc_found = !readings.is_empty();
                }
                if let Some(out) = run_cmd(path, &["fans"]) {
                    for line in out.lines() {
                        if line.to_ascii_lowercase().contains("actual") {
                            if let Some((_, rhs)) = line.split_once(':') {
                                if let Ok(rpm) = rhs.trim().parse::<f64>() {
                                    fan_rpm.push(rpm);
                                    readings.push(SensorReading {
                                        name: format!("Fan {}", fan_rpm.len()),
                                        value: rpm,
                                        unit: "RPM".to_string(),
                                        category: "Fan".to_string(),
                                    });
                                }
                            }
                        }
                    }
                }
                if smc_found {
                    break;
                }
            }
        }

        if let Some(bt) = battery_temp_c {
            readings.push(SensorReading {
                name: "Battery".to_string(),
                value: bt,
                unit: "°C".to_string(),
                category: "Temperature".to_string(),
            });
        }

        if let Some(gt) = gpu_temp_c {
            readings.push(SensorReading {
                name: "GPU".to_string(),
                value: gt,
                unit: "°C".to_string(),
                category: "Temperature".to_string(),
            });
        }

        // Always read macOS thermal level from pmset / ioreg as baseline
        let mut thermal_state = "Nominal".to_string();
        if let Some(out) = run_cmd("/usr/bin/pmset", &["-g", "therm"]) {
            if out.contains("CPU_Speed_Limit") {
                for line in out.lines() {
                    if let Some((_, rhs)) = line.split_once("CPU_Speed_Limit") {
                        let digits: String = rhs.chars().filter(|c| c.is_ascii_digit()).collect();
                        if let Ok(limit) = digits.parse::<u32>() {
                            thermal_state = if limit >= 100 {
                                "Nominal".to_string()
                            } else if limit >= 80 {
                                format!("Fair ({}%)", limit)
                            } else {
                                format!("Throttled ({}%)", limit)
                            };
                        }
                    }
                }
            }
        }

        // Also check AppleSmartBattery VirtualTemperature if not already present
        if !readings.iter().any(|r| r.name == "Battery") {
            if let Some(out) = run_cmd("/usr/sbin/ioreg", &["-rn", "AppleSmartBattery"]) {
                if let Some(raw_temp) = parse_ioreg_i64(&out, "Temperature") {
                    let c = raw_temp as f64 / 100.0;
                    if c > 5.0 && c < 95.0 {
                        readings.push(SensorReading {
                            name: "Battery".to_string(),
                            value: c,
                            unit: "°C".to_string(),
                            category: "Temperature".to_string(),
                        });
                    }
                }
            }
        }

        let max_temp_c = readings
            .iter()
            .filter(|r| r.unit == "°C")
            .map(|r| r.value)
            .fold(None::<f64>, |acc, v| Some(acc.map_or(v, |a| a.max(v))));

        let metrics = SensorsMetrics {
            readings,
            max_temp_c,
            thermal_state,
            fan_rpm,
        };
        self.last = metrics.clone();
        metrics
    }
}

fn friendly_smc_name(key: &str) -> String {
    match key {
        "TC0P" | "TC0D" | "TC0F" => "CPU Proximity".to_string(),
        "Tp09" | "Tp0T" | "Tp01" | "Tp05" => format!("CPU Core ({})", key),
        "TG0P" | "TG0D" | "Tg05" | "Tg0D" => "GPU".to_string(),
        "TB0T" | "TB1T" | "TB2T" => "Battery".to_string(),
        "Tm0P" => "Memory".to_string(),
        "TN0P" => "NAND Storage".to_string(),
        "TH0x" | "TH0a" | "TH0b" => "SSD".to_string(),
        "TA0P" => "Ambient".to_string(),
        "TW0P" => "Wi-Fi".to_string(),
        _ => key.to_string(),
    }
}
