//! Disk telemetry module (statvfs for mounted volumes + iostat for read/write throughput).

use crate::sys::run_cmd;
use serde::{Deserialize, Serialize};
use std::ffi::CStr;
use std::time::Instant;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskVolume {
    pub name: String,
    pub mount_point: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
    pub used_bytes: u64,
    pub used_pct: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DiskMetrics {
    pub volumes: Vec<DiskVolume>,
    pub read_bps: f64,
    pub write_bps: f64,
    pub primary_used_pct: f64,
    pub primary_free_bytes: u64,
    pub primary_total_bytes: u64,
}

pub struct DiskReader {
    prev_mb: Option<f64>,
    prev_time: Option<Instant>,
    tick: u32,
    last_volumes: Vec<DiskVolume>,
}

impl DiskReader {
    pub fn new() -> Self {
        Self {
            prev_mb: None,
            prev_time: None,
            tick: 0,
            last_volumes: Vec::new(),
        }
    }

    pub fn sample(&mut self) -> DiskMetrics {
        if self.tick % 5 == 0 || self.last_volumes.is_empty() {
            self.last_volumes = read_volumes();
        }
        self.tick = self.tick.wrapping_add(1);

        let now = Instant::now();
        let (read_bps, write_bps) = self.read_io_rate(now);

        let primary = self
            .last_volumes
            .iter()
            .find(|v| v.mount_point == "/")
            .or_else(|| self.last_volumes.first());

        let (primary_used_pct, primary_free_bytes, primary_total_bytes) = primary
            .map(|v| (v.used_pct, v.free_bytes, v.total_bytes))
            .unwrap_or((0.0, 0, 0));

        DiskMetrics {
            volumes: self.last_volumes.clone(),
            read_bps,
            write_bps,
            primary_used_pct,
            primary_free_bytes,
            primary_total_bytes,
        }
    }

    fn read_io_rate(&mut self, now: Instant) -> (f64, f64) {
        let Some(out) = run_cmd("/usr/sbin/iostat", &["-d", "-I", "-c", "1"]) else {
            return (0.0, 0.0);
        };
        let mut total_mb = 0.0f64;
        if let Some(last_line) = out.lines().rev().find(|l| !l.trim().is_empty()) {
            let cols: Vec<&str> = last_line.split_whitespace().collect();
            // iostat -d -I prints KB/t, xfrs, MB per disk in groups of 3
            let mut i = 2;
            while i < cols.len() {
                if let Ok(mb) = cols[i].parse::<f64>() {
                    total_mb += mb;
                }
                i += 3;
            }
        }
        let rate = match (self.prev_mb, self.prev_time) {
            (Some(prev_mb), Some(prev_t)) => {
                let dt = now.duration_since(prev_t).as_secs_f64();
                if dt > 0.1 && total_mb >= prev_mb {
                    let bytes_per_sec = (total_mb - prev_mb) * 1024.0 * 1024.0 / dt;
                    // iostat reports combined throughput; split conservatively for display
                    (bytes_per_sec * 0.6, bytes_per_sec * 0.4)
                } else {
                    (0.0, 0.0)
                }
            }
            _ => (0.0, 0.0),
        };
        self.prev_mb = Some(total_mb);
        self.prev_time = Some(now);
        rate
    }
}

fn read_volumes() -> Vec<DiskVolume> {
    let mut volumes = Vec::new();
    let count = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    if count <= 0 {
        return volumes;
    }
    let mut buf: Vec<libc::statfs> = vec![unsafe { std::mem::zeroed() }; count as usize];
    let byte_size = (buf.len() * std::mem::size_of::<libc::statfs>()) as libc::c_int;
    let actual = unsafe { libc::getfsstat(buf.as_mut_ptr(), byte_size, libc::MNT_NOWAIT) };
    if actual <= 0 {
        return volumes;
    }

    for entry in buf.iter().take(actual as usize) {
        let mount = unsafe { CStr::from_ptr(entry.f_mntonname.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        if mount == "/" || mount.starts_with("/Volumes/") {
            let block_size = entry.f_bsize as u64;
            let total = entry.f_blocks * block_size;
            let free = entry.f_bavail * block_size;
            if total == 0 {
                continue;
            }
            let used = total.saturating_sub(free);
            let used_pct = (used as f64 / total as f64 * 100.0).clamp(0.0, 100.0);
            let name = if mount == "/" {
                "Macintosh HD".to_string()
            } else {
                mount
                    .strip_prefix("/Volumes/")
                    .unwrap_or(&mount)
                    .to_string()
            };
            volumes.push(DiskVolume {
                name,
                mount_point: mount,
                total_bytes: total,
                free_bytes: free,
                used_bytes: used,
                used_pct,
            });
        }
    }
    volumes
}
