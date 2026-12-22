//! Network telemetry module with live bandwidth AND persistent per-app
//! cumulative + daily data usage tracking via /usr/bin/nettop.

use crate::config::app_support_dir;
use crate::sys::run_cmd;
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrafficTotals {
    pub bytes_in: u64,
    pub bytes_out: u64,
    pub last_seen: String,
}

impl TrafficTotals {
    pub fn total(&self) -> u64 {
        self.bytes_in.saturating_add(self.bytes_out)
    }

    pub fn add(&mut self, down: u64, up: u64, ts: &str) {
        self.bytes_in = self.bytes_in.saturating_add(down);
        self.bytes_out = self.bytes_out.saturating_add(up);
        self.last_seen = ts.to_string();
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedNetUsage {
    /// Cumulative all-time totals keyed by app name
    pub cumulative: BTreeMap<String, TrafficTotals>,
    /// Daily totals keyed by "YYYY-MM-DD" -> app name -> totals
    pub daily: BTreeMap<String, BTreeMap<String, TrafficTotals>>,
    /// When all-time totals were last reset
    pub reset_at: String,
}

impl Default for PersistedNetUsage {
    fn default() -> Self {
        Self {
            cumulative: BTreeMap::new(),
            daily: BTreeMap::new(),
            reset_at: Local::now().format("%Y-%m-%d %H:%M").to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppNetUsage {
    pub app_name: String,
    pub download_bps: f64,
    pub upload_bps: f64,
    pub today_in: u64,
    pub today_out: u64,
    pub cumulative_in: u64,
    pub cumulative_out: u64,
    pub is_running: bool,
}

impl AppNetUsage {
    pub fn today_total(&self) -> u64 {
        self.today_in.saturating_add(self.today_out)
    }
    pub fn cumulative_total(&self) -> u64 {
        self.cumulative_in.saturating_add(self.cumulative_out)
    }
    pub fn live_total_bps(&self) -> f64 {
        self.download_bps + self.upload_bps
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetMetrics {
    pub interface: String,
    pub local_ip: String,
    pub download_bps: f64,
    pub upload_bps: f64,
    pub total_in_bytes: u64,
    pub total_out_bytes: u64,
    pub today_date: String,
    pub today_total_in: u64,
    pub today_total_out: u64,
    pub cumulative_total_in: u64,
    pub cumulative_total_out: u64,
    pub reset_at: String,
    pub available_dates: Vec<String>,
    /// Merged per-app list (sorted by cumulative or live)
    pub apps: Vec<AppNetUsage>,
    /// Raw daily map snapshot for date selector in UI / JSON export
    pub daily_by_date: BTreeMap<String, Vec<AppNetUsage>>,
}

#[derive(Debug, Clone, Copy)]
struct ProcCounter {
    bytes_in: u64,
    bytes_out: u64,
}

pub struct NetReader {
    store: PersistedNetUsage,
    store_path: PathBuf,
    prev_iface_bytes: Option<(u64, u64, Instant)>,
    prev_procs: HashMap<String, ProcCounter>,
    seeded_initial: bool,
    last_nettop_time: Option<Instant>,
    last_save: Instant,
    tick: u32,
    interface: String,
    local_ip: String,
    last_rates: HashMap<String, (f64, f64)>,
    last_running: HashMap<String, bool>,
}

impl NetReader {
    pub fn new() -> Self {
        let store_path = app_support_dir().join("net_usage.json");
        let (store, had_existing) = match fs::read_to_string(&store_path)
            .ok()
            .and_then(|s| serde_json::from_str::<PersistedNetUsage>(&s).ok())
        {
            Some(s) => (s, true),
            None => (PersistedNetUsage::default(), false),
        };

        let (interface, local_ip) = detect_active_interface();

        Self {
            store,
            store_path,
            prev_iface_bytes: None,
            prev_procs: HashMap::new(),
            seeded_initial: had_existing,
            last_nettop_time: None,
            last_save: Instant::now(),
            tick: 0,
            interface,
            local_ip,
            last_rates: HashMap::new(),
            last_running: HashMap::new(),
        }
    }

    pub fn save_now(&self) {
        if let Ok(json) = serde_json::to_string_pretty(&self.store) {
            let tmp = self.store_path.with_extension("json.tmp");
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &self.store_path);
            }
        }
    }

    pub fn reset_today(&mut self) {
        let today = Local::now().format("%Y-%m-%d").to_string();
        self.store.daily.remove(&today);
        self.save_now();
    }

    pub fn reset_all(&mut self) {
        self.store = PersistedNetUsage::default();
        self.prev_procs.clear();
        self.last_rates.clear();
        self.last_nettop_time = None;
        self.seeded_initial = true;
        self.save_now();
    }

    pub fn sample(&mut self, group_helpers: bool) -> NetMetrics {
        if self.tick % 10 == 0 {
            let (iface, ip) = detect_active_interface();
            self.interface = iface;
            self.local_ip = ip;
        }

        let now = Instant::now();
        let (total_in_bytes, total_out_bytes) = read_interface_bytes(&self.interface);
        let (download_bps, upload_bps, iface_din, iface_dout) = match self.prev_iface_bytes {
            Some((prev_in, prev_out, prev_t)) => {
                let dt = now.duration_since(prev_t).as_secs_f64();
                let d_in = total_in_bytes.saturating_sub(prev_in);
                let d_out = total_out_bytes.saturating_sub(prev_out);
                if dt > 0.1 {
                    (d_in as f64 / dt, d_out as f64 / dt, d_in, d_out)
                } else {
                    (0.0, 0.0, d_in, d_out)
                }
            }
            None => (0.0, 0.0, 0, 0),
        };
        self.prev_iface_bytes = Some((total_in_bytes, total_out_bytes, now));

        let today = Local::now().format("%Y-%m-%d").to_string();
        let ts = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();

        // Poll nettop every 2nd tick to keep CPU usage ultra-low
        let should_poll_nettop = self.tick % 2 == 0 || self.prev_procs.is_empty();
        self.tick = self.tick.wrapping_add(1);

        if should_poll_nettop {
            let dt = self
                .last_nettop_time
                .map(|t| now.duration_since(t).as_secs_f64().max(0.5))
                .unwrap_or(2.0);
            self.last_nettop_time = Some(now);
            self.poll_nettop(group_helpers, &today, &ts, dt, iface_din, iface_dout);
        }

        if self.last_save.elapsed().as_secs() >= 15 {
            self.save_now();
            self.last_save = now;
        }

        let today_map = self.store.daily.get(&today);
        let mut all_names: std::collections::BTreeSet<String> = self
            .store
            .cumulative
            .keys()
            .cloned()
            .collect();
        if let Some(tm) = today_map {
            for k in tm.keys() {
                all_names.insert(k.clone());
            }
        }
        for k in self.last_rates.keys() {
            all_names.insert(k.clone());
        }

        let mut apps: Vec<AppNetUsage> = all_names
            .into_iter()
            .map(|name| {
                let cum = self.store.cumulative.get(&name);
                let tod = today_map.and_then(|m| m.get(&name));
                let (dl_bps, ul_bps) = self.last_rates.get(&name).copied().unwrap_or((0.0, 0.0));
                let is_running = self.last_running.get(&name).copied().unwrap_or(false);
                AppNetUsage {
                    app_name: name,
                    download_bps: dl_bps,
                    upload_bps: ul_bps,
                    today_in: tod.map(|t| t.bytes_in).unwrap_or(0),
                    today_out: tod.map(|t| t.bytes_out).unwrap_or(0),
                    cumulative_in: cum.map(|t| t.bytes_in).unwrap_or(0),
                    cumulative_out: cum.map(|t| t.bytes_out).unwrap_or(0),
                    is_running,
                }
            })
            .filter(|a| a.cumulative_total() > 0 || a.today_total() > 0 || a.live_total_bps() > 0.0)
            .collect();

        apps.sort_by(|a, b| {
            b.cumulative_total()
                .cmp(&a.cumulative_total())
                .then_with(|| b.live_total_bps().total_cmp(&a.live_total_bps()))
        });

        let today_total_in: u64 = today_map
            .map(|m| m.values().map(|v| v.bytes_in).sum())
            .unwrap_or(0);
        let today_total_out: u64 = today_map
            .map(|m| m.values().map(|v| v.bytes_out).sum())
            .unwrap_or(0);
        let cumulative_total_in: u64 = self.store.cumulative.values().map(|v| v.bytes_in).sum();
        let cumulative_total_out: u64 = self.store.cumulative.values().map(|v| v.bytes_out).sum();

        let mut available_dates: Vec<String> = self.store.daily.keys().cloned().collect();
        if !available_dates.contains(&today) {
            available_dates.push(today.clone());
        }
        available_dates.sort();
        available_dates.reverse();

        let mut daily_by_date: BTreeMap<String, Vec<AppNetUsage>> = BTreeMap::new();
        for (date, map) in &self.store.daily {
            let mut entries: Vec<AppNetUsage> = map
                .iter()
                .map(|(name, totals)| {
                    let cum = self.store.cumulative.get(name);
                    let (dl_bps, ul_bps) = if date == &today {
                        self.last_rates.get(name).copied().unwrap_or((0.0, 0.0))
                    } else {
                        (0.0, 0.0)
                    };
                    AppNetUsage {
                        app_name: name.clone(),
                        download_bps: dl_bps,
                        upload_bps: ul_bps,
                        today_in: totals.bytes_in,
                        today_out: totals.bytes_out,
                        cumulative_in: cum.map(|c| c.bytes_in).unwrap_or(totals.bytes_in),
                        cumulative_out: cum.map(|c| c.bytes_out).unwrap_or(totals.bytes_out),
                        is_running: self.last_running.get(name).copied().unwrap_or(false),
                    }
                })
                .filter(|a| a.today_total() > 0)
                .collect();
            entries.sort_by(|a, b| b.today_total().cmp(&a.today_total()));
            daily_by_date.insert(date.clone(), entries);
        }

        NetMetrics {
            interface: self.interface.clone(),
            local_ip: self.local_ip.clone(),
            download_bps,
            upload_bps,
            total_in_bytes,
            total_out_bytes,
            today_date: today,
            today_total_in,
            today_total_out,
            cumulative_total_in,
            cumulative_total_out,
            reset_at: self.store.reset_at.clone(),
            available_dates,
            apps,
            daily_by_date,
        }
    }

    fn poll_nettop(
        &mut self,
        group_helpers: bool,
        today: &str,
        ts: &str,
        elapsed_secs: f64,
        _iface_din: u64,
        _iface_dout: u64,
    ) {
        // Filter strictly to Wi-Fi and Wired interfaces to exclude loopback (127.0.0.1)
        // IPC traffic and VPN tunnel double-counting.
        let Some(out) = run_cmd(
            "/usr/bin/nettop",
            &[
                "-t",
                "wifi",
                "-t",
                "wired",
                "-P",
                "-L",
                "1",
                "-n",
                "-x",
                "-J",
                "bytes_in,bytes_out",
            ],
        ) else {
            return;
        };

        let is_first_baseline = self.prev_procs.is_empty();
        let mut rates_by_app: HashMap<String, (f64, f64)> = HashMap::new();
        let mut running_by_app: HashMap<String, bool> = HashMap::new();
        let mut deltas_by_app: HashMap<String, (u64, u64)> = HashMap::new();
        let mut seen_keys = std::collections::HashSet::new();

        for line in out.lines().skip(1) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let cols: Vec<&str> = trimmed.split(',').collect();
            if cols.len() < 3 {
                continue;
            }
            let proc_id_raw = cols[0].trim();
            let bytes_in = cols[1].trim().parse::<u64>().unwrap_or(0);
            let bytes_out = cols[2].trim().parse::<u64>().unwrap_or(0);
            if proc_id_raw.is_empty() {
                continue;
            }

            let app_name = normalize_app_name(proc_id_raw, group_helpers);
            running_by_app.insert(app_name.clone(), true);

            let key = proc_id_raw.to_string();
            seen_keys.insert(key.clone());

            let (din, dout) = if let Some(prev) = self.prev_procs.get(&key) {
                // Only count positive increases from the persistent high-water mark.
                // Never treat a temporary counter dip as a full fresh download!
                let d_in = bytes_in.saturating_sub(prev.bytes_in);
                let d_out = bytes_out.saturating_sub(prev.bytes_out);
                (d_in, d_out)
            } else if !self.seeded_initial && is_first_baseline {
                // First ever launch (empty store): seed real current Wi-Fi/Wired totals once.
                (bytes_in, bytes_out)
            } else {
                // Always baseline newly seen PIDs on first observation so we never
                // double-count historical socket bytes when a PID flickers in nettop.
                (0, 0)
            };

            // Persist high-water mark per PID so temporary omissions in nettop never double-count!
            let updated = match self.prev_procs.get(&key) {
                Some(prev) => ProcCounter {
                    bytes_in: prev.bytes_in.max(bytes_in),
                    bytes_out: prev.bytes_out.max(bytes_out),
                },
                None => ProcCounter {
                    bytes_in,
                    bytes_out,
                },
            };
            self.prev_procs.insert(key, updated);

            if din > 0 || dout > 0 {
                let entry = deltas_by_app.entry(app_name.clone()).or_insert((0, 0));
                entry.0 = entry.0.saturating_add(din);
                entry.1 = entry.1.saturating_add(dout);

                if elapsed_secs > 0.1 && !is_first_baseline {
                    let rate_entry = rates_by_app.entry(app_name).or_insert((0.0, 0.0));
                    rate_entry.0 += din as f64 / elapsed_secs;
                    rate_entry.1 += dout as f64 / elapsed_secs;
                }
            }
        }

        // Only prune PIDs from prev_procs once the OS confirms the process has actually exited.
        self.prev_procs.retain(|key, _| {
            if seen_keys.contains(key) {
                return true;
            }
            if let Some(idx) = key.rfind('.') {
                if let Ok(pid) = key[idx + 1..].parse::<libc::pid_t>() {
                    return unsafe { libc::kill(pid, 0) } == 0;
                }
            }
            false
        });

        for (app, (din, dout)) in deltas_by_app {
            self.store
                .cumulative
                .entry(app.clone())
                .or_default()
                .add(din, dout, ts);
            self.store
                .daily
                .entry(today.to_string())
                .or_default()
                .entry(app)
                .or_default()
                .add(din, dout, ts);
        }

        self.seeded_initial = true;
        self.last_rates = rates_by_app;
        self.last_running = running_by_app;
    }
}

/// Strip PID suffix (e.g. "Google Chrome H.1234" -> "Google Chrome H") and optionally group helpers.
fn normalize_app_name(raw: &str, group_helpers: bool) -> String {
    let without_pid = match raw.rfind('.') {
        Some(idx) if raw[idx + 1..].chars().all(|c| c.is_ascii_digit()) && idx > 0 => &raw[..idx],
        _ => raw,
    };
    let name = without_pid.trim();
    if !group_helpers {
        return name.to_string();
    }

    // Group common browser/app helper processes into parent app names
    let lower = name.to_ascii_lowercase();
    for suffix in [
        " helper (renderer)",
        " helper (gpu)",
        " helper (plugin)",
        " helper (alerts)",
        " helper",
        " h",
        " networking",
        " web content",
    ] {
        if lower.ends_with(suffix) && name.len() > suffix.len() {
            let trimmed = name[..name.len() - suffix.len()].trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }

    if name.starts_with("com.apple.WebKit") {
        return "Safari / WebKit".to_string();
    }
    if name.starts_with("Google Chrome") {
        return "Google Chrome".to_string();
    }
    if name.starts_with("Arc ") || name == "Arc" {
        return "Arc".to_string();
    }
    if name.starts_with("Brave Browser") {
        return "Brave Browser".to_string();
    }
    if name.starts_with("Microsoft Edge") {
        return "Microsoft Edge".to_string();
    }
    if name.starts_with("Code Helper") || name == "Electron" {
        return "VS Code".to_string();
    }

    name.to_string()
}

fn detect_active_interface() -> (String, String) {
    let iface = run_cmd("/sbin/route", &["-n", "get", "default"])
        .and_then(|out| {
            out.lines().find_map(|line| {
                let t = line.trim();
                t.strip_prefix("interface:").map(|s| s.trim().to_string())
            })
        })
        .unwrap_or_else(|| "en0".to_string());

    let ip = run_cmd("/usr/sbin/ipconfig", &["getifaddr", &iface])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Offline".to_string());

    (iface, ip)
}

fn read_interface_bytes(iface: &str) -> (u64, u64) {
    let Some(out) = run_cmd("/usr/sbin/netstat", &["-ibn", "-I", iface]) else {
        return (0, 0);
    };
    let mut ibytes = 0u64;
    let mut obytes = 0u64;
    for line in out.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 10 && cols[2].starts_with("<Link#") {
            ibytes = cols[6].parse::<u64>().unwrap_or(0);
            obytes = cols[9].parse::<u64>().unwrap_or(0);
            break;
        }
    }
    (ibytes, obytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_app_name() {
        assert_eq!(normalize_app_name("curl.12345", true), "curl");
        assert_eq!(normalize_app_name("Google Chrome H.456", true), "Google Chrome");
        assert_eq!(
            normalize_app_name("Spotify Helper (Renderer).999", true),
            "Spotify"
        );
        assert_eq!(normalize_app_name("com.apple.WebKit.789", true), "Safari / WebKit");
        assert_eq!(normalize_app_name("curl.12345", false), "curl");
    }
}
