//! Stats — native macOS menu-bar system monitor rewritten in Rust.
//!
//! Run with no arguments to launch the native macOS menu-bar app.
//! Optional CLI flags:
//!   --net-usage [all|today|daily]  Print per-app data usage report
//!   --json                         Print full telemetry snapshot as JSON
//!   --reset-net-today              Reset today's per-app network usage
//!   --reset-net-all                Reset all-time cumulative network usage
//!   --help                         Show usage

mod config;
mod format;
mod modules;
mod sys;
mod ui;

use config::AppConfig;
use format::format_bytes;
use modules::TelemetryCollector;
use std::env;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let cfg = AppConfig::load();

    if let Some(first) = args.first().map(|s| s.as_str()) {
        match first {
            "--help" | "-h" => {
                println!(
                    "Stats {} (Rust)\n\
                     Usage:\n\
                       stats                          Launch macOS menu-bar app\n\
                       stats --net-usage [all|today|daily]  Show per-app data usage\n\
                       stats --json                   Output live JSON telemetry snapshot\n\
                       stats --reset-net-today        Reset today's network usage\n\
                       stats --reset-net-all          Reset all-time network usage\n",
                    env!("CARGO_PKG_VERSION")
                );
                return;
            }
            "--json" => {
                let mut collector = TelemetryCollector::new(&cfg);
                let snap = collector.collect(&cfg);
                println!("{}", serde_json::to_string_pretty(&snap).unwrap_or_default());
                return;
            }
            "--reset-net-today" => {
                let mut collector = TelemetryCollector::new(&cfg);
                collector.net.reset_today();
                println!("Reset today's per-app network usage.");
                return;
            }
            "--reset-net-all" => {
                let mut collector = TelemetryCollector::new(&cfg);
                collector.net.reset_all();
                println!("Reset all-time per-app network usage.");
                return;
            }
            "--net-usage" => {
                let mode = args.get(1).map(|s| s.as_str()).unwrap_or("all");
                let mut collector = TelemetryCollector::new(&cfg);
                let snap = collector.collect(&cfg);
                collector.net.save_now();
                println!(
                    "Per-App Network Usage ({}) — Today: {} | All-Time: {}\n",
                    mode,
                    format_bytes(snap.net.today_total_in + snap.net.today_total_out),
                    format_bytes(snap.net.cumulative_total_in + snap.net.cumulative_total_out),
                );
                println!(
                    "{:<28} {:>12} {:>12} {:>12}",
                    "Application", "Download", "Upload", "Total"
                );
                println!("{}", "-".repeat(68));
                match mode {
                    "today" => {
                        let mut list = snap.net.apps.clone();
                        list.sort_by(|a, b| b.today_total().cmp(&a.today_total()));
                        for a in list.iter().take(30) {
                            println!(
                                "{:<28} {:>12} {:>12} {:>12}",
                                a.app_name,
                                format_bytes(a.today_in),
                                format_bytes(a.today_out),
                                format_bytes(a.today_total()),
                            );
                        }
                    }
                    "daily" => {
                        for date in &snap.net.available_dates {
                            println!("\n[{}]", date);
                            if let Some(entries) = snap.net.daily_by_date.get(date) {
                                for a in entries.iter().take(15) {
                                    println!(
                                        "  {:<26} {:>12} {:>12} {:>12}",
                                        a.app_name,
                                        format_bytes(a.today_in),
                                        format_bytes(a.today_out),
                                        format_bytes(a.today_total()),
                                    );
                                }
                            }
                        }
                    }
                    _ => {
                        for a in snap.net.apps.iter().take(30) {
                            println!(
                                "{:<28} {:>12} {:>12} {:>12}",
                                a.app_name,
                                format_bytes(a.cumulative_in),
                                format_bytes(a.cumulative_out),
                                format_bytes(a.cumulative_total()),
                            );
                        }
                    }
                }
                return;
            }
            _ => {}
        }
    }

    ui::run_gui(cfg);
}
