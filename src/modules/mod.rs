//! Unified collector orchestrating all 10 Stats modules + history buffers.

pub mod battery;
pub mod bluetooth;
pub mod clock;
pub mod cpu;
pub mod disk;
pub mod gpu;
pub mod net;
pub mod ram;
pub mod remote;
pub mod sensors;

use crate::config::AppConfig;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

const HISTORY_LEN: usize = 60;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub timestamp: String,
    pub cpu: cpu::CpuMetrics,
    pub gpu: gpu::GpuMetrics,
    pub ram: ram::RamMetrics,
    pub disk: disk::DiskMetrics,
    pub net: net::NetMetrics,
    pub sensors: sensors::SensorsMetrics,
    pub battery: battery::BatteryMetrics,
    pub bluetooth: bluetooth::BluetoothMetrics,
    pub clock: clock::ClockMetrics,
    pub remote: remote::RemoteStatus,
    pub cpu_history: Vec<f64>,
    pub gpu_history: Vec<f64>,
    pub ram_history: Vec<f64>,
    pub net_down_history: Vec<f64>,
    pub net_up_history: Vec<f64>,
}

pub struct TelemetryCollector {
    cpu: cpu::CpuReader,
    gpu: gpu::GpuReader,
    ram: ram::RamReader,
    disk: disk::DiskReader,
    pub net: net::NetReader,
    sensors: sensors::SensorsReader,
    battery: battery::BatteryReader,
    bluetooth: bluetooth::BluetoothReader,
    pub remote: remote::RemoteServer,

    cpu_history: VecDeque<f64>,
    gpu_history: VecDeque<f64>,
    ram_history: VecDeque<f64>,
    net_down_history: VecDeque<f64>,
    net_up_history: VecDeque<f64>,
}

impl TelemetryCollector {
    pub fn new(cfg: &AppConfig) -> Self {
        let mut remote = remote::RemoteServer::new(cfg.remote_port);
        if cfg.remote_enabled {
            remote.start(cfg.remote_port);
        }
        Self {
            cpu: cpu::CpuReader::new(),
            gpu: gpu::GpuReader::new(),
            ram: ram::RamReader::new(),
            disk: disk::DiskReader::new(),
            net: net::NetReader::new(),
            sensors: sensors::SensorsReader::new(),
            battery: battery::BatteryReader::new(),
            bluetooth: bluetooth::BluetoothReader::new(),
            remote,
            cpu_history: VecDeque::with_capacity(HISTORY_LEN),
            gpu_history: VecDeque::with_capacity(HISTORY_LEN),
            ram_history: VecDeque::with_capacity(HISTORY_LEN),
            net_down_history: VecDeque::with_capacity(HISTORY_LEN),
            net_up_history: VecDeque::with_capacity(HISTORY_LEN),
        }
    }

    pub fn collect(&mut self, cfg: &AppConfig) -> TelemetrySnapshot {
        let cpu = self.cpu.sample(cfg.top_processes);
        let gpu = self.gpu.sample();
        let ram = self.ram.sample(cfg.top_processes);
        let disk = self.disk.sample();
        let net = self.net.sample(cfg.net_group_helpers);
        let battery = self.battery.sample();
        let sensors = self.sensors.sample(battery.temperature_c, gpu.temperature_c);
        let bluetooth = self.bluetooth.sample();
        let clock = clock::sample_clock(&cfg.world_clocks);

        push_history(&mut self.cpu_history, cpu.total_pct);
        push_history(&mut self.gpu_history, gpu.utilization_pct);
        push_history(&mut self.ram_history, ram.used_pct);
        push_history(&mut self.net_down_history, net.download_bps);
        push_history(&mut self.net_up_history, net.upload_bps);

        let snap = TelemetrySnapshot {
            timestamp: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(),
            cpu,
            gpu,
            ram,
            disk,
            net,
            sensors,
            battery,
            bluetooth,
            clock,
            remote: self.remote.status(),
            cpu_history: self.cpu_history.iter().copied().collect(),
            gpu_history: self.gpu_history.iter().copied().collect(),
            ram_history: self.ram_history.iter().copied().collect(),
            net_down_history: self.net_down_history.iter().copied().collect(),
            net_up_history: self.net_up_history.iter().copied().collect(),
        };

        if cfg.remote_enabled {
            if !self.remote.status().running || self.remote.status().port != cfg.remote_port {
                self.remote.start(cfg.remote_port);
            }
            if let Ok(json) = serde_json::to_string(&snap) {
                self.remote.update_payload(json);
            }
        } else if self.remote.status().running {
            self.remote.stop();
        }

        snap
    }
}

fn push_history(buf: &mut VecDeque<f64>, val: f64) {
    if buf.len() >= HISTORY_LEN {
        buf.pop_front();
    }
    buf.push_back(val);
}
