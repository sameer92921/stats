//! GPU telemetry module via IOKit IOAccelerator (ioreg) and system_profiler fallback.

use crate::sys::{parse_ioreg_string, run_cmd};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GpuMetrics {
    pub name: String,
    pub vendor: String,
    pub utilization_pct: f64,
    pub renderer_pct: f64,
    pub tiler_pct: f64,
    pub allocated_bytes: u64,
    pub in_use_bytes: u64,
    pub temperature_c: Option<f64>,
    pub cores: Option<u32>,
}

pub struct GpuReader {
    cached_name: String,
    cached_vendor: String,
    cached_cores: Option<u32>,
    tick: u32,
    last: GpuMetrics,
}

impl GpuReader {
    pub fn new() -> Self {
        let (name, vendor, cores) = detect_gpu_identity();
        Self {
            cached_name: name,
            cached_vendor: vendor,
            cached_cores: cores,
            tick: 0,
            last: GpuMetrics::default(),
        }
    }

    pub fn sample(&mut self) -> GpuMetrics {
        if self.tick % 2 != 0 && !self.last.name.is_empty() {
            self.tick = self.tick.wrapping_add(1);
            return self.last.clone();
        }
        self.tick = self.tick.wrapping_add(1);

        let mut metrics = GpuMetrics {
            name: self.cached_name.clone(),
            vendor: self.cached_vendor.clone(),
            cores: self.cached_cores,
            ..Default::default()
        };

        if let Some(out) = run_cmd("/usr/sbin/ioreg", &["-r", "-d", "1", "-w", "0", "-c", "IOAccelerator"]) {
            if let Some(model) = parse_ioreg_string(&out, "model") {
                if !model.is_empty() {
                    metrics.name = model;
                }
            }
            if let Some(val) = extract_perf_num(&out, "\"Device Utilization %\"=") {
                metrics.utilization_pct = val.clamp(0.0, 100.0);
            }
            if let Some(val) = extract_perf_num(&out, "\"Renderer Utilization %\"=") {
                metrics.renderer_pct = val.clamp(0.0, 100.0);
            }
            if let Some(val) = extract_perf_num(&out, "\"Tiler Utilization %\"=") {
                metrics.tiler_pct = val.clamp(0.0, 100.0);
            }
            if let Some(val) = extract_perf_num(&out, "\"In use system memory\"=") {
                metrics.in_use_bytes = val as u64;
            }
            if let Some(val) = extract_perf_num(&out, "\"Alloc system memory\"=") {
                metrics.allocated_bytes = val as u64;
            }
            if let Some(val) = extract_perf_num(&out, "\"Temperature(C)\"=") {
                if val > 0.0 && val < 150.0 {
                    metrics.temperature_c = Some(val);
                }
            }
        }

        self.last = metrics.clone();
        metrics
    }
}

fn detect_gpu_identity() -> (String, String, Option<u32>) {
    let mut name = "Integrated GPU".to_string();
    let mut vendor = "Apple".to_string();
    let mut cores = None;

    if let Some(json_str) = run_cmd("/usr/sbin/system_profiler", &["SPDisplaysDataType", "-json"]) {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&json_str) {
            if let Some(first) = val
                .get("SPDisplaysDataType")
                .and_then(|v| v.as_array())
                .and_then(|a| a.first())
            {
                if let Some(n) = first.get("sppci_model").and_then(|v| v.as_str()) {
                    name = n.to_string();
                }
                if let Some(v) = first.get("spdisplays_vendor").and_then(|v| v.as_str()) {
                    vendor = v.replace("sppci_vendor_", "").to_string();
                }
                if let Some(c) = first
                    .get("sppci_cores")
                    .and_then(|v| v.as_str())
                    .and_then(|s| s.parse::<u32>().ok())
                {
                    cores = Some(c);
                }
            }
        }
    }
    (name, vendor, cores)
}

fn extract_perf_num(text: &str, key: &str) -> Option<f64> {
    let idx = text.find(key)?;
    let rest = &text[idx + key.len()..];
    let mut end = 0;
    for ch in rest.chars() {
        if ch.is_ascii_digit() || ch == '.' || ch == '-' {
            end += ch.len_utf8();
        } else {
            break;
        }
    }
    if end == 0 {
        return None;
    }
    rest[..end].parse::<f64>().ok()
}
