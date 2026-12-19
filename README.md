# Stats (Rust)

A lightweight, native macOS menu-bar system monitor rewritten in **Rust** using direct AppKit bindings (`objc2` / `objc2-app-kit`) — ~1.0 MB binary, zero Xcode requirement, zero webview overhead.

## Modules

All 10 Stats modules are implemented:

- **CPU** — Total/user/system/idle load, per-core usage, load averages, uptime, top processes
- **GPU** — GPU model/vendor, device/renderer/tiler utilization, allocated/in-use memory, temperature
- **RAM** — App/wired/compressed/cached/free memory, swap usage, pressure level, top memory processes
- **Disk** — Mounted volumes capacity & free space, live read/write throughput
- **Net** — Live download/upload speeds, active interface & IP, plus **per-app live rate, daily, and cumulative all-time data usage tracking**
- **Sensors** — Thermal state, battery/GPU temperatures, SMC temperatures & fan speeds (when exposed)
- **Battery** — Charge %, charging/AC state, time remaining, cycle count, health %, power draw, temperature
- **Bluetooth** — Connected & paired devices with battery percentages
- **Clock** — Local time/date plus configurable world clocks
- **Remote** — Optional local HTTP JSON telemetry server (`http://127.0.0.1:42069/metrics`)

## Per-App Data Usage Tracking (New)

Unlike the original Swift version (which only showed instantaneous transfer rates), this Rust port continuously tracks and persists **per-app network usage** to `~/Library/Application Support/Stats/net_usage.json`:

- **All-Time Cumulative** download / upload / total per app
- **Today** download / upload / total per app
- **Daily History** breakdown by date (`YYYY-MM-DD`) with `◀ Prev` / `Next ▶` navigation
- **Live Rate** (`B/s`, `KB/s`, `MB/s`, `GB/s`) per running app
- Optional **helper grouping** (e.g. groups `Google Chrome Helper (Renderer)` under `Google Chrome`)
- One-click **Reset Today** and **Reset All** controls in both the menu bar dropdown and the Net tab

## Build & Install

Requires Rust (`cargo` / `rustc`) on macOS:

```bash
# Run unit tests
cargo test

# Build, ad-hoc sign, and install to /Applications/Stats.app
./scripts/bundle.sh --install

# Launch
open -a /Applications/Stats.app
```

## CLI Usage

The bundled binary also supports terminal inspection:

```bash
# Per-app cumulative usage
/Applications/Stats.app/Contents/MacOS/Stats --net-usage all

# Today's per-app usage
/Applications/Stats.app/Contents/MacOS/Stats --net-usage today

# Daily breakdown by date
/Applications/Stats.app/Contents/MacOS/Stats --net-usage daily

# Full live telemetry snapshot as JSON
/Applications/Stats.app/Contents/MacOS/Stats --json

# Reset counters
/Applications/Stats.app/Contents/MacOS/Stats --reset-net-today
/Applications/Stats.app/Contents/MacOS/Stats --reset-net-all
```

## License

MIT — see [LICENSE](LICENSE).
