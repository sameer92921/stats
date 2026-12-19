//! Bluetooth telemetry module via system_profiler SPBluetoothDataType -json.

use crate::sys::run_cmd;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BluetoothDevice {
    pub name: String,
    pub address: String,
    pub device_type: String,
    pub battery_pct: Option<u8>,
    pub connected: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BluetoothMetrics {
    pub powered_on: bool,
    pub devices: Vec<BluetoothDevice>,
    pub connected_count: usize,
}

pub struct BluetoothReader {
    tick: u32,
    last: BluetoothMetrics,
}

impl BluetoothReader {
    pub fn new() -> Self {
        Self {
            tick: 0,
            last: BluetoothMetrics::default(),
        }
    }

    pub fn sample(&mut self) -> BluetoothMetrics {
        // Refresh every ~15 ticks (system_profiler is relatively slow)
        if self.tick % 15 != 0 && self.tick > 0 {
            self.tick = self.tick.wrapping_add(1);
            return self.last.clone();
        }
        self.tick = self.tick.wrapping_add(1);

        let Some(json_str) = run_cmd("/usr/sbin/system_profiler", &["SPBluetoothDataType", "-json"]) else {
            return self.last.clone();
        };
        let Ok(val) = serde_json::from_str::<Value>(&json_str) else {
            return self.last.clone();
        };

        let mut powered_on = false;
        let mut devices = Vec::new();

        if let Some(root) = val
            .get("SPBluetoothDataType")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
        {
            if let Some(state) = root
                .get("controller_properties")
                .and_then(|c| c.get("controller_state"))
                .and_then(|v| v.as_str())
            {
                powered_on = state.contains("on");
            }

            if let Some(connected) = root.get("device_connected").and_then(|v| v.as_array()) {
                for entry in connected {
                    if let Some(obj) = entry.as_object() {
                        for (name, info) in obj {
                            devices.push(parse_device(name, info, true));
                        }
                    }
                }
            }
            if let Some(not_connected) = root.get("device_not_connected").and_then(|v| v.as_array()) {
                for entry in not_connected.iter().take(6) {
                    if let Some(obj) = entry.as_object() {
                        for (name, info) in obj {
                            devices.push(parse_device(name, info, false));
                        }
                    }
                }
            }
        }

        let connected_count = devices.iter().filter(|d| d.connected).count();
        let metrics = BluetoothMetrics {
            powered_on,
            devices,
            connected_count,
        };
        self.last = metrics.clone();
        metrics
    }
}

fn parse_device(name: &str, info: &Value, connected: bool) -> BluetoothDevice {
    let address = info
        .get("device_address")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let device_type = info
        .get("device_minorType")
        .and_then(|v| v.as_str())
        .unwrap_or("Device")
        .to_string();
    let battery_pct = info
        .get("device_batteryLevelMain")
        .or_else(|| info.get("device_batteryLevelCase"))
        .or_else(|| info.get("device_batteryLevelLeft"))
        .and_then(|v| v.as_str())
        .and_then(|s| s.trim_end_matches('%').trim().parse::<u8>().ok());

    BluetoothDevice {
        name: name.to_string(),
        address,
        device_type,
        battery_pct,
        connected,
    }
}
