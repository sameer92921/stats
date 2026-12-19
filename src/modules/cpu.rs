//! CPU telemetry module (mach host_processor_info, sysctl, getloadavg, top processes).

use crate::sys::{run_cmd, sysctl_i32, sysctl_string};
use serde::{Deserialize, Serialize};
use std::ptr;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuProcess {
    pub pid: u32,
    pub name: String,
    pub usage_pct: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CpuMetrics {
    pub model: String,
    pub logical_cores: usize,
    pub physical_cores: usize,
    pub total_pct: f64,
    pub user_pct: f64,
    pub system_pct: f64,
    pub idle_pct: f64,
    pub per_core_pct: Vec<f64>,
    pub load_avg: [f64; 3],
    pub uptime_secs: u64,
    pub top_processes: Vec<CpuProcess>,
}

#[derive(Clone)]
struct CoreTicks {
    user: u32,
    system: u32,
    idle: u32,
    nice: u32,
}

impl CoreTicks {
    fn total(&self) -> u64 {
        self.user as u64 + self.system as u64 + self.idle as u64 + self.nice as u64
    }
}

pub struct CpuReader {
    model: String,
    logical_cores: usize,
    physical_cores: usize,
    prev_ticks: Vec<CoreTicks>,
    tick_counter: u32,
    last_procs: Vec<CpuProcess>,
}

impl CpuReader {
    pub fn new() -> Self {
        let model = sysctl_string("machdep.cpu.brand_string")
            .unwrap_or_else(|| "Apple Silicon".to_string());
        let logical_cores = sysctl_i32("hw.logicalcpu").unwrap_or(1).max(1) as usize;
        let physical_cores = sysctl_i32("hw.physicalcpu")
            .unwrap_or(logical_cores as i32)
            .max(1) as usize;
        let prev_ticks = read_core_ticks();
        Self {
            model,
            logical_cores,
            physical_cores,
            prev_ticks,
            tick_counter: 0,
            last_procs: Vec::new(),
        }
    }

    pub fn sample(&mut self, top_n: usize) -> CpuMetrics {
        let cur = read_core_ticks();
        let mut user_diff = 0u64;
        let mut sys_diff = 0u64;
        let mut idle_diff = 0u64;
        let mut per_core = Vec::with_capacity(cur.len());

        for (i, c) in cur.iter().enumerate() {
            if let Some(p) = self.prev_ticks.get(i) {
                let du = c.user.wrapping_sub(p.user) as u64 + c.nice.wrapping_sub(p.nice) as u64;
                let ds = c.system.wrapping_sub(p.system) as u64;
                let di = c.idle.wrapping_sub(p.idle) as u64;
                let dt = du + ds + di;
                user_diff += du;
                sys_diff += ds;
                idle_diff += di;
                if dt > 0 {
                    per_core.push(((du + ds) as f64 / dt as f64 * 100.0).clamp(0.0, 100.0));
                } else {
                    per_core.push(0.0);
                }
            }
        }

        let total_diff = user_diff + sys_diff + idle_diff;
        let (user_pct, system_pct, idle_pct, total_pct) = if total_diff > 0 {
            let u = user_diff as f64 / total_diff as f64 * 100.0;
            let s = sys_diff as f64 / total_diff as f64 * 100.0;
            let idle = idle_diff as f64 / total_diff as f64 * 100.0;
            (u, s, idle, (u + s).clamp(0.0, 100.0))
        } else {
            (0.0, 0.0, 100.0, 0.0)
        };

        self.prev_ticks = cur;

        let mut load = [0.0f64; 3];
        unsafe {
            libc::getloadavg(load.as_mut_ptr(), 3);
        }

        let uptime_secs = read_uptime_secs();

        if self.tick_counter % 2 == 0 || self.last_procs.is_empty() {
            self.last_procs = read_top_cpu_processes(top_n);
        }
        self.tick_counter = self.tick_counter.wrapping_add(1);

        CpuMetrics {
            model: self.model.clone(),
            logical_cores: self.logical_cores,
            physical_cores: self.physical_cores,
            total_pct,
            user_pct,
            system_pct,
            idle_pct,
            per_core_pct: per_core,
            load_avg: load,
            uptime_secs,
            top_processes: self.last_procs.clone(),
        }
    }
}

fn read_core_ticks() -> Vec<CoreTicks> {
    const PROCESSOR_CPU_LOAD_INFO: i32 = 2;
    const CPU_STATE_USER: usize = 0;
    const CPU_STATE_SYSTEM: usize = 1;
    const CPU_STATE_IDLE: usize = 2;
    const CPU_STATE_NICE: usize = 3;
    const CPU_STATE_MAX: usize = 4;

    extern "C" {
        fn mach_host_self() -> u32;
        fn host_processor_info(
            host: u32,
            flavor: i32,
            out_processor_count: *mut u32,
            out_processor_info: *mut *mut i32,
            out_processor_info_cnt: *mut u32,
        ) -> i32;
        fn vm_deallocate(target_task: u32, address: usize, size: usize) -> i32;
        fn mach_task_self() -> u32;
    }

    let mut num_cpus: u32 = 0;
    let mut info_array: *mut i32 = ptr::null_mut();
    let mut info_cnt: u32 = 0;

    let res = unsafe {
        host_processor_info(
            mach_host_self(),
            PROCESSOR_CPU_LOAD_INFO,
            &mut num_cpus,
            &mut info_array,
            &mut info_cnt,
        )
    };
    if res != 0 || info_array.is_null() {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(num_cpus as usize);
    unsafe {
        for i in 0..(num_cpus as usize) {
            let base = i * CPU_STATE_MAX;
            let user = *info_array.add(base + CPU_STATE_USER) as u32;
            let system = *info_array.add(base + CPU_STATE_SYSTEM) as u32;
            let idle = *info_array.add(base + CPU_STATE_IDLE) as u32;
            let nice = *info_array.add(base + CPU_STATE_NICE) as u32;
            out.push(CoreTicks {
                user,
                system,
                idle,
                nice,
            });
        }
        let byte_size = info_cnt as usize * std::mem::size_of::<i32>();
        vm_deallocate(mach_task_self(), info_array as usize, byte_size);
    }
    let _ = CoreTicks::total;
    out
}

fn read_uptime_secs() -> u64 {
    let bytes = match crate::sys::sysctl_bytes("kern.boottime") {
        Some(b) if b.len() >= std::mem::size_of::<libc::timeval>() => b,
        _ => return 0,
    };
    let tv: libc::timeval = unsafe { ptr::read_unaligned(bytes.as_ptr() as *const libc::timeval) };
    let now = unsafe { libc::time(ptr::null_mut()) };
    if now > tv.tv_sec {
        (now - tv.tv_sec) as u64
    } else {
        0
    }
}

fn read_top_cpu_processes(top_n: usize) -> Vec<CpuProcess> {
    let Some(out) = run_cmd("/bin/ps", &["-Arco", "pid,%cpu,comm"]) else {
        return Vec::new();
    };
    let mut list = Vec::new();
    for line in out.lines().skip(1) {
        let trimmed = line.trim();
        let mut parts = trimmed.splitn(3, char::is_whitespace);
        let pid_s = match parts.next() {
            Some(s) if !s.is_empty() => s,
            _ => continue,
        };
        let rest = trimmed[pid_s.len()..].trim_start();
        let mut parts2 = rest.splitn(2, char::is_whitespace);
        let cpu_s = match parts2.next() {
            Some(s) => s,
            None => continue,
        };
        let name = parts2.next().unwrap_or("").trim();
        if let (Ok(pid), Ok(pct)) = (pid_s.parse::<u32>(), cpu_s.parse::<f64>()) {
            if !name.is_empty() {
                list.push(CpuProcess {
                    pid,
                    name: name.to_string(),
                    usage_pct: pct,
                });
            }
        }
        if list.len() >= top_n {
            break;
        }
    }
    list
}
