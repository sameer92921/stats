//! RAM telemetry module (mach host_statistics64, sysctl vm.swapusage, top memory processes).

use crate::sys::{run_cmd, sysctl_bytes, sysctl_i32, sysctl_u64};
use serde::{Deserialize, Serialize};
use std::ptr;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RamProcess {
    pub pid: u32,
    pub name: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RamMetrics {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub app_bytes: u64,
    pub wired_bytes: u64,
    pub compressed_bytes: u64,
    pub free_bytes: u64,
    pub cached_bytes: u64,
    pub used_pct: f64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
    pub pressure_level: String,
    pub top_processes: Vec<RamProcess>,
}

#[repr(C)]
#[derive(Default)]
struct VmStatistics64 {
    free_count: u32,
    active_count: u32,
    inactive_count: u32,
    wire_count: u32,
    zero_fill_count: u64,
    reactivations: u64,
    pageins: u64,
    pageouts: u64,
    faults: u64,
    cow_faults: u64,
    lookups: u64,
    hits: u64,
    purges: u64,
    purgeable_count: u32,
    speculative_count: u32,
    decompressions: u64,
    compressions: u64,
    swapins: u64,
    swapouts: u64,
    compressor_page_count: u32,
    throttled_count: u32,
    external_page_count: u32,
    internal_page_count: u32,
    total_uncompressed_pages_in_compressor: u64,
}

#[repr(C)]
struct XswUsage {
    xsu_total: u64,
    xsu_avail: u64,
    xsu_used: u64,
    xsu_pagesize: u32,
    xsu_encrypted: u8,
}

pub struct RamReader {
    total_bytes: u64,
    page_size: u64,
    tick: u32,
    last_procs: Vec<RamProcess>,
}

impl RamReader {
    pub fn new() -> Self {
        let total_bytes = sysctl_u64("hw.memsize").unwrap_or(0);
        let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) as u64;
        Self {
            total_bytes,
            page_size,
            tick: 0,
            last_procs: Vec::new(),
        }
    }

    pub fn sample(&mut self, top_n: usize) -> RamMetrics {
        const HOST_VM_INFO64: i32 = 4;
        extern "C" {
            fn mach_host_self() -> u32;
            fn host_statistics64(
                host_priv: u32,
                flavor: i32,
                host_info_out: *mut i32,
                host_info_out_cnt: *mut u32,
            ) -> i32;
        }

        let mut stats = VmStatistics64::default();
        let mut count = (std::mem::size_of::<VmStatistics64>() / std::mem::size_of::<i32>()) as u32;
        let res = unsafe {
            host_statistics64(
                mach_host_self(),
                HOST_VM_INFO64,
                &mut stats as *mut VmStatistics64 as *mut i32,
                &mut count,
            )
        };

        let mut metrics = RamMetrics {
            total_bytes: self.total_bytes,
            ..Default::default()
        };

        if res == 0 {
            let ps = self.page_size;
            let app_pages = stats.internal_page_count.saturating_sub(stats.purgeable_count) as u64;
            let wired = stats.wire_count as u64 * ps;
            let compressed = stats.compressor_page_count as u64 * ps;
            let cached = (stats.external_page_count as u64 + stats.purgeable_count as u64) * ps;
            let free = (stats.free_count as u64 + stats.speculative_count as u64) * ps;
            let app = app_pages * ps;
            let used = app + wired + compressed;

            metrics.app_bytes = app;
            metrics.wired_bytes = wired;
            metrics.compressed_bytes = compressed;
            metrics.cached_bytes = cached;
            metrics.free_bytes = free;
            metrics.used_bytes = used;
            if self.total_bytes > 0 {
                metrics.used_pct = (used as f64 / self.total_bytes as f64 * 100.0).clamp(0.0, 100.0);
            }
        }

        if let Some(bytes) = sysctl_bytes("vm.swapusage") {
            if bytes.len() >= std::mem::size_of::<XswUsage>() {
                let xsw: XswUsage =
                    unsafe { ptr::read_unaligned(bytes.as_ptr() as *const XswUsage) };
                metrics.swap_total_bytes = xsw.xsu_total;
                metrics.swap_used_bytes = xsw.xsu_used;
            }
        }

        metrics.pressure_level = match sysctl_i32("kern.memorystatus_vm_pressure_level").unwrap_or(1) {
            1 => "Normal".to_string(),
            2 => "Warning".to_string(),
            4 => "Critical".to_string(),
            _ => "Normal".to_string(),
        };

        if self.tick % 2 == 0 || self.last_procs.is_empty() {
            self.last_procs = read_top_ram_processes(top_n);
        }
        self.tick = self.tick.wrapping_add(1);
        metrics.top_processes = self.last_procs.clone();

        metrics
    }
}

fn read_top_ram_processes(top_n: usize) -> Vec<RamProcess> {
    let Some(out) = run_cmd("/bin/ps", &["-Amco", "pid,rss,comm"]) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for line in out.lines().skip(1) {
        let trimmed = line.trim();
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let pid_s = match parts.next() {
            Some(s) if !s.is_empty() => s,
            _ => continue,
        };
        let rest = trimmed[pid_s.len()..].trim_start();
        let mut parts2 = rest.splitn(2, char::is_whitespace);
        let rss_s = match parts2.next() {
            Some(s) => s,
            None => continue,
        };
        let name = parts2.next().unwrap_or("").trim();
        if let (Ok(pid), Ok(rss_kb)) = (pid_s.parse::<u32>(), rss_s.parse::<u64>()) {
            if !name.is_empty() {
                list.push(RamProcess {
                    pid,
                    name: name.to_string(),
                    bytes: rss_kb * 1024,
                });
            }
        }
        if list.len() >= top_n {
            break;
        }
    }
    list
}
