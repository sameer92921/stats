//! Custom hardware-accelerated AppKit/CoreGraphics vector canvas (`StatsCanvasView`).
//! Draws sleek dark-mode cards, ring gauges, live sparkline area charts, stacked RAM bars,
//! per-core CPU bars, and visual per-app network usage bars — zero webview, ~1 MB binary.

use crate::format::{format_bytes, format_duration, format_speed};
use crate::modules::TelemetrySnapshot;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSBezierPath, NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName,
    NSStringDrawing, NSView,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};
use std::cell::RefCell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    Cpu,
    Gpu,
    Ram,
    Disk,
    Net,
    Sensors,
    Battery,
    Bluetooth,
    Clock,
    Remote,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetViewMode {
    AllTime,
    Today,
    Live,
    DailyHistory,
}

pub struct CanvasState {
    pub page: Page,
    pub snap: TelemetrySnapshot,
    pub net_mode: NetViewMode,
    pub selected_date_idx: usize,
}

pub struct CanvasIvars {
    pub state: RefCell<CanvasState>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "StatsCanvasView"]
    #[ivars = CanvasIvars]
    pub struct StatsCanvasView;

    impl StatsCanvasView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty_rect: NSRect) {
            let bounds = self.bounds();
            let w = bounds.size.width;
            let h = bounds.size.height;

            // Subtle dark slate background
            rgb(0.085, 0.092, 0.115, 1.0).setFill();
            NSBezierPath::fillRect(bounds);

            let st = self.ivars().state.borrow();
            match st.page {
                Page::Overview => draw_overview(&st.snap, w, h),
                Page::Cpu => draw_cpu(&st.snap, w, h),
                Page::Gpu => draw_gpu(&st.snap, w, h),
                Page::Ram => draw_ram(&st.snap, w, h),
                Page::Disk => draw_disk(&st.snap, w, h),
                Page::Net => draw_net(&st.snap, st.net_mode, st.selected_date_idx, w, h),
                Page::Sensors => draw_sensors(&st.snap, w, h),
                Page::Battery => draw_battery(&st.snap, w, h),
                Page::Bluetooth => draw_bluetooth(&st.snap, w, h),
                Page::Clock => draw_clock(&st.snap, w, h),
                Page::Remote => draw_remote(&st.snap, w, h),
                Page::Settings => {
                    // Settings uses native NSButton checkboxes overlaid on top of this canvas.
                }
            }
        }
    }
);

impl StatsCanvasView {
    pub fn new(mtm: objc2::MainThreadMarker, frame: NSRect, initial: CanvasState) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(CanvasIvars {
            state: RefCell::new(initial),
        });
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    pub fn update(&self, page: Page, snap: TelemetrySnapshot, net_mode: NetViewMode, date_idx: usize) {
        {
            let mut st = self.ivars().state.borrow_mut();
            st.page = page;
            st.snap = snap;
            st.net_mode = net_mode;
            st.selected_date_idx = date_idx;
        }
        self.setNeedsDisplay(true);
    }
}

// ---------- Color palette ----------

fn rgb(r: f64, g: f64, b: f64, a: f64) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, a)
}

fn c_card() -> Retained<NSColor> {
    rgb(0.125, 0.135, 0.168, 1.0)
}
fn c_border() -> Retained<NSColor> {
    rgb(0.21, 0.23, 0.285, 0.85)
}
fn c_text() -> Retained<NSColor> {
    rgb(0.94, 0.95, 0.98, 1.0)
}
fn c_muted() -> Retained<NSColor> {
    rgb(0.58, 0.62, 0.70, 1.0)
}
fn c_blue() -> Retained<NSColor> {
    rgb(0.32, 0.62, 1.0, 1.0)
}
fn c_teal() -> Retained<NSColor> {
    rgb(0.20, 0.82, 0.76, 1.0)
}
fn c_green() -> Retained<NSColor> {
    rgb(0.28, 0.84, 0.48, 1.0)
}
fn c_purple() -> Retained<NSColor> {
    rgb(0.68, 0.46, 1.0, 1.0)
}
fn c_amber() -> Retained<NSColor> {
    rgb(1.0, 0.72, 0.24, 1.0)
}
fn c_coral() -> Retained<NSColor> {
    rgb(1.0, 0.42, 0.42, 1.0)
}

// ---------- Drawing primitives ----------

fn draw_card(x: f64, y: f64, w: f64, h: f64) {
    let rect = NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
    let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, 12.0, 12.0);
    c_card().setFill();
    path.fill();
    path.setLineWidth(1.0);
    c_border().setStroke();
    path.stroke();
}

fn draw_text(text: &str, x: f64, y: f64, size: f64, bold: bool, color: &NSColor) {
    let font = if bold {
        NSFont::boldSystemFontOfSize(size)
    } else {
        NSFont::systemFontOfSize(size)
    };
    draw_text_with_font(text, x, y, &font, color);
}

fn draw_mono(text: &str, x: f64, y: f64, size: f64, color: &NSColor) {
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(size, 0.0);
    draw_text_with_font(text, x, y, &font, color);
}

fn make_text_attrs(font: &NSFont, color: &NSColor) -> Retained<NSDictionary<NSString, AnyObject>> {
    unsafe {
        let keys: [&NSString; 2] = [NSFontAttributeName, NSForegroundColorAttributeName];
        let objs: [&AnyObject; 2] = [font.as_ref(), color.as_ref()];
        NSDictionary::from_slices(&keys, &objs)
    }
}

fn draw_text_right(text: &str, right_x: f64, y: f64, size: f64, bold: bool, color: &NSColor) {
    let font = if bold {
        NSFont::monospacedDigitSystemFontOfSize_weight(size, 0.3)
    } else {
        NSFont::monospacedDigitSystemFontOfSize_weight(size, 0.0)
    };
    let ns = NSString::from_str(text);
    let attrs = make_text_attrs(&font, color);
    let sz = unsafe { ns.sizeWithAttributes(Some(&attrs)) };
    unsafe { ns.drawAtPoint_withAttributes(NSPoint::new(right_x - sz.width, y), Some(&attrs)) };
}

fn draw_text_with_font(text: &str, x: f64, y: f64, font: &NSFont, color: &NSColor) {
    let ns = NSString::from_str(text);
    let attrs = make_text_attrs(font, color);
    unsafe { ns.drawAtPoint_withAttributes(NSPoint::new(x, y), Some(&attrs)) };
}

fn draw_ring_gauge(cx: f64, cy: f64, radius: f64, pct: f64, stroke_w: f64, color: &NSColor) {
    let clamped = (pct / 100.0).clamp(0.0, 1.0);
    // Background track
    let track = NSBezierPath::bezierPath();
    track.setLineWidth(stroke_w);
    track.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle_clockwise(
        NSPoint::new(cx, cy),
        radius,
        0.0,
        360.0,
        false,
    );
    rgb(1.0, 1.0, 1.0, 0.08).setStroke();
    track.stroke();

    // Foreground arc (starts at top = 270 deg in flipped coords)
    if clamped > 0.005 {
        let arc = NSBezierPath::bezierPath();
        arc.setLineWidth(stroke_w);
        arc.setLineCapStyle(objc2_app_kit::NSLineCapStyle::Round);
        let start = -90.0;
        let end = start + clamped * 360.0;
        arc.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle_clockwise(
            NSPoint::new(cx, cy),
            radius,
            start,
            end,
            false,
        );
        color.setStroke();
        arc.stroke();
    }
}

fn draw_bar(x: f64, y: f64, w: f64, h: f64, ratio: f64, color: &NSColor) {
    let bg = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
        NSRect::new(NSPoint::new(x, y), NSSize::new(w, h)),
        h / 2.0,
        h / 2.0,
    );
    rgb(1.0, 1.0, 1.0, 0.08).setFill();
    bg.fill();

    let fill_w = (w * ratio.clamp(0.0, 1.0)).max(if ratio > 0.001 { h } else { 0.0 });
    if fill_w > 0.0 {
        let fg = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            NSRect::new(NSPoint::new(x, y), NSSize::new(fill_w, h)),
            h / 2.0,
            h / 2.0,
        );
        color.setFill();
        fg.fill();
    }
}

fn draw_sparkline(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    data: &[f64],
    max_val: f64,
    color: &NSColor,
    fill_alpha: f64,
) {
    // Subtle horizontal grid lines
    rgb(1.0, 1.0, 1.0, 0.05).setStroke();
    for i in 0..=2 {
        let gy = y + h * (i as f64 / 2.0);
        let grid = NSBezierPath::bezierPath();
        grid.setLineWidth(1.0);
        grid.moveToPoint(NSPoint::new(x, gy));
        grid.lineToPoint(NSPoint::new(x + w, gy));
        grid.stroke();
    }

    if data.len() < 2 {
        return;
    }

    let cap = max_val.max(1.0);
    let step = w / (data.len() - 1) as f64;

    let line = NSBezierPath::bezierPath();
    line.setLineWidth(2.0);
    line.setLineJoinStyle(objc2_app_kit::NSLineJoinStyle::Round);

    let area = NSBezierPath::bezierPath();
    area.moveToPoint(NSPoint::new(x, y + h));

    for (i, &val) in data.iter().enumerate() {
        let px = x + i as f64 * step;
        let norm = (val / cap).clamp(0.0, 1.0);
        let py = y + h - norm * (h - 4.0) - 2.0;
        if i == 0 {
            line.moveToPoint(NSPoint::new(px, py));
        } else {
            line.lineToPoint(NSPoint::new(px, py));
        }
        area.lineToPoint(NSPoint::new(px, py));
    }
    area.lineToPoint(NSPoint::new(x + w, y + h));
    area.closePath();

    let fill_col = color.colorWithAlphaComponent(fill_alpha);
    fill_col.setFill();
    area.fill();

    color.setStroke();
    line.stroke();
}

fn draw_header(title: &str, subtitle: &str, w: f64) {
    draw_text(title, 20.0, 18.0, 20.0, true, &c_text());
    draw_text(subtitle, 20.0, 44.0, 11.5, false, &c_muted());
    // thin accent divider
    rgb(1.0, 1.0, 1.0, 0.06).setFill();
    NSBezierPath::fillRect(NSRect::new(NSPoint::new(20.0, 66.0), NSSize::new(w - 40.0, 1.0)));
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

// ---------- Pages ----------

fn draw_overview(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header(
        "Overview",
        &format!("Live system telemetry  •  {}  •  {}", s.cpu.model, s.timestamp),
        w,
    );

    let pad = 20.0;
    let gap = 12.0;
    let card_w = (w - pad * 2.0 - gap * 3.0) / 4.0;
    let card_h = 132.0;
    let y1 = 80.0;

    // 4 KPI ring gauge cards
    let kpis = [
        ("CPU", s.cpu.total_pct, format!("{} cores", s.cpu.logical_cores), c_blue()),
        ("GPU", s.gpu.utilization_pct, truncate(&s.gpu.name, 16), c_purple()),
        (
            "RAM",
            s.ram.used_pct,
            format!("{} / {}", format_bytes(s.ram.used_bytes), format_bytes(s.ram.total_bytes)),
            c_green(),
        ),
        (
            "DISK",
            s.disk.primary_used_pct,
            format!("{} free", format_bytes(s.disk.primary_free_bytes)),
            c_amber(),
        ),
    ];

    for (i, (label, pct, sub, col)) in kpis.iter().enumerate() {
        let cx = pad + i as f64 * (card_w + gap);
        draw_card(cx, y1, card_w, card_h);
        draw_text(label, cx + 14.0, y1 + 12.0, 11.0, true, &c_muted());
        draw_ring_gauge(cx + card_w / 2.0, y1 + 64.0, 28.0, *pct, 6.5, col);
        draw_text_right(
            &format!("{:.0}%", pct),
            cx + card_w / 2.0 + 17.0,
            y1 + 54.0,
            13.0,
            true,
            &c_text(),
        );
        draw_text(sub, cx + 14.0, y1 + 105.0, 10.5, false, &c_muted());
    }

    // Live sparkline row (CPU + Network)
    let y2 = y1 + card_h + gap;
    let half_w = (w - pad * 2.0 - gap) / 2.0;
    let chart_h = 128.0;

    draw_card(pad, y2, half_w, chart_h);
    draw_text("CPU History", pad + 14.0, y2 + 12.0, 12.0, true, &c_text());
    draw_text_right(
        &format!("{:.1}%", s.cpu.total_pct),
        pad + half_w - 14.0,
        y2 + 12.0,
        12.0,
        true,
        &c_blue(),
    );
    draw_sparkline(pad + 14.0, y2 + 38.0, half_w - 28.0, 74.0, &s.cpu_history, 100.0, &c_blue(), 0.22);

    let nx = pad + half_w + gap;
    draw_card(nx, y2, half_w, chart_h);
    draw_text("Network Live", nx + 14.0, y2 + 12.0, 12.0, true, &c_text());
    draw_text_right(
        &format!("↓ {}   ↑ {}", format_speed(s.net.download_bps), format_speed(s.net.upload_bps)),
        nx + half_w - 14.0,
        y2 + 12.0,
        11.0,
        true,
        &c_teal(),
    );
    let max_net = s
        .net_down_history
        .iter()
        .chain(s.net_up_history.iter())
        .copied()
        .fold(1024.0 * 16.0, f64::max);
    draw_sparkline(nx + 14.0, y2 + 38.0, half_w - 28.0, 74.0, &s.net_down_history, max_net, &c_teal(), 0.20);
    draw_sparkline(nx + 14.0, y2 + 38.0, half_w - 28.0, 74.0, &s.net_up_history, max_net, &c_coral(), 0.12);

    // Top Apps by Cumulative Data Usage Card
    let y3 = y2 + chart_h + gap;
    let bot_h = 186.0;
    let today_tot = s.net.today_total_in.saturating_add(s.net.today_total_out);
    let cum_tot = s.net.cumulative_total_in.saturating_add(s.net.cumulative_total_out);
    draw_card(pad, y3, w - pad * 2.0, bot_h);
    draw_text("Top Apps — Data Usage", pad + 14.0, y3 + 12.0, 12.5, true, &c_text());
    draw_text_right(
        &format!("Today: {}   •   All-Time: {}", format_bytes(today_tot), format_bytes(cum_tot)),
        w - pad - 14.0,
        y3 + 13.0,
        11.0,
        false,
        &c_muted(),
    );

    let max_app = s
        .net
        .apps
        .first()
        .map(|a| a.cumulative_total())
        .unwrap_or(1)
        .max(1);
    let row_y0 = y3 + 40.0;
    for (i, app) in s.net.apps.iter().take(5).enumerate() {
        let ry = row_y0 + i as f64 * 27.0;
        let dot_col = if app.is_running { c_green() } else { c_muted() };
        let dot = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
            NSPoint::new(pad + 14.0, ry + 5.0),
            NSSize::new(7.0, 7.0),
        ));
        dot_col.setFill();
        dot.fill();

        draw_text(&truncate(&app.app_name, 24), pad + 28.0, ry, 11.5, false, &c_text());
        let bar_x = pad + 215.0;
        let bar_w = (w - pad * 2.0 - 400.0).max(80.0);
        draw_bar(bar_x, ry + 4.0, bar_w, 8.0, app.cumulative_total() as f64 / max_app as f64, &c_teal());
        draw_text_right(&format!("Today {}", format_bytes(app.today_total())), w - pad - 110.0, ry, 11.0, false, &c_muted());
        draw_text_right(&format_bytes(app.cumulative_total()), w - pad - 14.0, ry, 11.5, true, &c_text());
    }

    // Compact bottom status strip
    let y4 = y3 + bot_h + 10.0;
    let bat_str = if s.battery.present {
        format!("{:.0}% ({})", s.battery.level_pct, s.battery.state)
    } else {
        "AC".to_string()
    };
    draw_text(
        &format!(
            "Battery: {}   •   Thermal: {}   •   Bluetooth: {} connected   •   Uptime: {}   •   Clock: {}",
            bat_str,
            s.sensors.thermal_state,
            s.bluetooth.connected_count,
            format_duration(s.cpu.uptime_secs),
            s.clock.local_time,
        ),
        pad,
        y4,
        11.0,
        false,
        &c_muted(),
    );
}

fn draw_cpu(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header(
        "CPU",
        &format!("{}  •  {} physical / {} logical cores  •  Uptime {}", s.cpu.model, s.cpu.physical_cores, s.cpu.logical_cores, format_duration(s.cpu.uptime_secs)),
        w,
    );
    let pad = 20.0;
    let gap = 12.0;

    // Top row: Big gauge + live history chart
    draw_card(pad, 80.0, 200.0, 150.0);
    draw_ring_gauge(pad + 100.0, 146.0, 42.0, s.cpu.total_pct, 9.0, &c_blue());
    draw_text_right(&format!("{:.0}%", s.cpu.total_pct), pad + 120.0, 134.0, 18.0, true, &c_text());
    draw_mono(
        &format!("User {:.1}%  •  Sys {:.1}%", s.cpu.user_pct, s.cpu.system_pct),
        pad + 20.0,
        204.0,
        10.5,
        &c_muted(),
    );

    let cx = pad + 200.0 + gap;
    let cw = w - cx - pad;
    draw_card(cx, 80.0, cw, 150.0);
    draw_text("Load History", cx + 14.0, 92.0, 12.0, true, &c_text());
    draw_text_right(
        &format!("Load {:.2} / {:.2} / {:.2}", s.cpu.load_avg[0], s.cpu.load_avg[1], s.cpu.load_avg[2]),
        cx + cw - 14.0,
        92.0,
        11.0,
        false,
        &c_muted(),
    );
    draw_sparkline(cx + 14.0, 118.0, cw - 28.0, 98.0, &s.cpu_history, 100.0, &c_blue(), 0.24);

    // Per-core bars
    let y2 = 242.0;
    draw_card(pad, y2, w - pad * 2.0, 120.0);
    draw_text("Per-Core Utilization", pad + 14.0, y2 + 12.0, 12.0, true, &c_text());
    let cores = &s.cpu.per_core_pct;
    if !cores.is_empty() {
        let bw_total = w - pad * 2.0 - 28.0;
        let bgap = 6.0;
        let bw = (bw_total - bgap * (cores.len() - 1) as f64) / cores.len() as f64;
        for (i, &pct) in cores.iter().enumerate() {
            let bx = pad + 14.0 + i as f64 * (bw + bgap);
            let bar_h = 62.0;
            let fill_h = (bar_h * (pct / 100.0).clamp(0.0, 1.0)).max(2.0);
            let bg = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                NSRect::new(NSPoint::new(bx, y2 + 34.0), NSSize::new(bw, bar_h)),
                4.0,
                4.0,
            );
            rgb(1.0, 1.0, 1.0, 0.06).setFill();
            bg.fill();
            let fg = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                NSRect::new(NSPoint::new(bx, y2 + 34.0 + bar_h - fill_h), NSSize::new(bw, fill_h)),
                4.0,
                4.0,
            );
            c_blue().setFill();
            fg.fill();
            draw_mono(&format!("C{} {:.0}%", i + 1, pct), bx + 2.0, y2 + 100.0, 9.5, &c_muted());
        }
    }

    // Top CPU processes
    let y3 = y2 + 132.0;
    draw_card(pad, y3, w - pad * 2.0, 178.0);
    draw_text("Top CPU Processes", pad + 14.0, y3 + 12.0, 12.0, true, &c_text());
    for (i, p) in s.cpu.top_processes.iter().take(6).enumerate() {
        let ry = y3 + 38.0 + i as f64 * 22.0;
        draw_text(&truncate(&p.name, 30), pad + 14.0, ry, 11.5, false, &c_text());
        draw_bar(pad + 260.0, ry + 4.0, (w - pad * 2.0 - 380.0).max(80.0), 7.0, p.usage_pct / 100.0, &c_blue());
        draw_text_right(&format!("{:.1}%", p.usage_pct), w - pad - 14.0, ry, 11.5, true, &c_text());
    }
}

fn draw_gpu(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header("GPU", &format!("{}  •  {}", s.gpu.name, s.gpu.vendor), w);
    let pad = 20.0;
    let gap = 12.0;

    draw_card(pad, 80.0, 220.0, 170.0);
    draw_ring_gauge(pad + 110.0, 158.0, 46.0, s.gpu.utilization_pct, 10.0, &c_purple());
    draw_text_right(&format!("{:.0}%", s.gpu.utilization_pct), pad + 130.0, 146.0, 20.0, true, &c_text());
    draw_text("Device Utilization", pad + 56.0, 220.0, 11.0, false, &c_muted());

    let cx = pad + 220.0 + gap;
    let cw = w - cx - pad;
    draw_card(cx, 80.0, cw, 170.0);
    draw_text("GPU History", cx + 14.0, 92.0, 12.0, true, &c_text());
    draw_sparkline(cx + 14.0, 118.0, cw - 28.0, 118.0, &s.gpu_history, 100.0, &c_purple(), 0.24);

    let y2 = 262.0;
    draw_card(pad, y2, w - pad * 2.0, 150.0);
    draw_text("Breakdown", pad + 14.0, y2 + 12.0, 12.0, true, &c_text());
    let rows = [
        ("Renderer Utilization", format!("{:.1}%", s.gpu.renderer_pct), s.gpu.renderer_pct / 100.0, c_purple()),
        ("Tiler Utilization", format!("{:.1}%", s.gpu.tiler_pct), s.gpu.tiler_pct / 100.0, c_teal()),
        ("In-Use Memory", format_bytes(s.gpu.in_use_bytes), 0.0, c_blue()),
        ("Allocated Memory", format_bytes(s.gpu.allocated_bytes), 0.0, c_amber()),
    ];
    for (i, (label, val, ratio, col)) in rows.iter().enumerate() {
        let ry = y2 + 40.0 + i as f64 * 25.0;
        draw_text(label, pad + 14.0, ry, 11.5, false, &c_muted());
        if *ratio > 0.0 {
            draw_bar(pad + 200.0, ry + 4.0, (w - pad * 2.0 - 330.0).max(80.0), 8.0, *ratio, col);
        }
        draw_text_right(val, w - pad - 14.0, ry, 11.5, true, &c_text());
    }
}

fn draw_ram(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header(
        "Memory (RAM)",
        &format!("{} / {} used  •  Pressure: {}  •  Swap: {} / {}", format_bytes(s.ram.used_bytes), format_bytes(s.ram.total_bytes), s.ram.pressure_level, format_bytes(s.ram.swap_used_bytes), format_bytes(s.ram.swap_total_bytes)),
        w,
    );
    let pad = 20.0;
    let gap = 12.0;

    draw_card(pad, 80.0, 200.0, 150.0);
    draw_ring_gauge(pad + 100.0, 148.0, 42.0, s.ram.used_pct, 9.0, &c_green());
    draw_text_right(&format!("{:.0}%", s.ram.used_pct), pad + 120.0, 136.0, 18.0, true, &c_text());
    draw_text(&format!("Pressure: {}", s.ram.pressure_level), pad + 52.0, 204.0, 10.5, false, &c_muted());

    let cx = pad + 200.0 + gap;
    let cw = w - cx - pad;
    draw_card(cx, 80.0, cw, 150.0);
    draw_text("RAM History", cx + 14.0, 92.0, 12.0, true, &c_text());
    draw_sparkline(cx + 14.0, 118.0, cw - 28.0, 98.0, &s.ram_history, 100.0, &c_green(), 0.22);

    // Stacked memory bar card
    let y2 = 242.0;
    draw_card(pad, y2, w - pad * 2.0, 92.0);
    draw_text("Memory Composition", pad + 14.0, y2 + 12.0, 12.0, true, &c_text());
    let total = s.ram.total_bytes.max(1) as f64;
    let bx = pad + 14.0;
    let bw = w - pad * 2.0 - 28.0;
    let parts = [
        ("App", s.ram.app_bytes, c_blue()),
        ("Wired", s.ram.wired_bytes, c_coral()),
        ("Compressed", s.ram.compressed_bytes, c_amber()),
        ("Cached", s.ram.cached_bytes, c_purple()),
        ("Free", s.ram.free_bytes, c_green()),
    ];
    let mut cur_x = bx;
    for (_, bytes, col) in &parts {
        let seg_w = (*bytes as f64 / total) * bw;
        if seg_w > 1.0 {
            col.setFill();
            NSBezierPath::fillRect(NSRect::new(NSPoint::new(cur_x, y2 + 38.0), NSSize::new(seg_w, 16.0)));
            cur_x += seg_w;
        }
    }
    let mut lx = bx;
    for (name, bytes, col) in &parts {
        let dot = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(NSPoint::new(lx, y2 + 66.0), NSSize::new(8.0, 8.0)));
        col.setFill();
        dot.fill();
        draw_text(&format!("{} {}", name, format_bytes(*bytes)), lx + 12.0, y2 + 62.0, 10.5, false, &c_muted());
        lx += 118.0;
    }

    // Top RAM processes
    let y3 = y2 + 104.0;
    draw_card(pad, y3, w - pad * 2.0, 206.0);
    draw_text("Top Memory Processes", pad + 14.0, y3 + 12.0, 12.0, true, &c_text());
    let max_b = s.ram.top_processes.first().map(|p| p.bytes).unwrap_or(1).max(1) as f64;
    for (i, p) in s.ram.top_processes.iter().take(7).enumerate() {
        let ry = y3 + 38.0 + i as f64 * 23.0;
        draw_text(&truncate(&p.name, 30), pad + 14.0, ry, 11.5, false, &c_text());
        draw_bar(pad + 260.0, ry + 4.0, (w - pad * 2.0 - 380.0).max(80.0), 7.0, p.bytes as f64 / max_b, &c_green());
        draw_text_right(&format_bytes(p.bytes), w - pad - 14.0, ry, 11.5, true, &c_text());
    }
}

fn draw_disk(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header(
        "Disk & Storage",
        &format!("Live I/O: Read {}  •  Write {}", format_speed(s.disk.read_bps), format_speed(s.disk.write_bps)),
        w,
    );
    let pad = 20.0;
    let mut y = 84.0;
    for v in &s.disk.volumes {
        draw_card(pad, y, w - pad * 2.0, 96.0);
        draw_text(&v.name, pad + 16.0, y + 14.0, 14.0, true, &c_text());
        draw_text(&v.mount_point, pad + 16.0, y + 34.0, 11.0, false, &c_muted());
        draw_text_right(
            &format!("{:.1}% used  •  {} free of {}", v.used_pct, format_bytes(v.free_bytes), format_bytes(v.total_bytes)),
            w - pad - 16.0,
            y + 16.0,
            11.5,
            true,
            &c_amber(),
        );
        draw_bar(pad + 16.0, y + 60.0, w - pad * 2.0 - 32.0, 12.0, v.used_pct / 100.0, &c_amber());
        y += 108.0;
    }
}

fn draw_net(s: &TelemetrySnapshot, mode: NetViewMode, date_idx: usize, w: f64, h: f64) {
    let mode_title = match mode {
        NetViewMode::AllTime => "All-Time Cumulative",
        NetViewMode::Today => "Today",
        NetViewMode::Live => "Live Rate",
        NetViewMode::DailyHistory => "Daily History",
    };
    let selected_date = s
        .net
        .available_dates
        .get(date_idx)
        .cloned()
        .unwrap_or_else(|| s.net.today_date.clone());

    let subtitle = if mode == NetViewMode::DailyHistory {
        format!("Viewing {}  •  Interface {} ({})", selected_date, s.net.interface, s.net.local_ip)
    } else {
        format!("{}  •  Interface {} ({})  •  Tracking since {}", mode_title, s.net.interface, s.net.local_ip, s.net.reset_at)
    };
    draw_header("Network & Per-App Data", &subtitle, w);

    // Leave space at y = 74..110 for the native segmented controls & Reset buttons
    let pad = 20.0;
    let gap = 12.0;
    let y_kpi = 114.0;
    let card_w = (w - pad * 2.0 - gap * 2.0) / 3.0;
    let today_tot = s.net.today_total_in.saturating_add(s.net.today_total_out);
    let cum_tot = s.net.cumulative_total_in.saturating_add(s.net.cumulative_total_out);

    // 3 KPI summary cards
    draw_card(pad, y_kpi, card_w, 72.0);
    draw_text("LIVE SPEED", pad + 12.0, y_kpi + 10.0, 10.0, true, &c_muted());
    draw_mono(
        &format!("↓ {}   ↑ {}", format_speed(s.net.download_bps), format_speed(s.net.upload_bps)),
        pad + 12.0,
        y_kpi + 34.0,
        13.0,
        &c_teal(),
    );

    let x2 = pad + card_w + gap;
    draw_card(x2, y_kpi, card_w, 72.0);
    draw_text("TODAY TOTAL", x2 + 12.0, y_kpi + 10.0, 10.0, true, &c_muted());
    draw_text(&format_bytes(today_tot), x2 + 12.0, y_kpi + 28.0, 17.0, true, &c_text());
    draw_mono(
        &format!("↓{} ↑{}", format_bytes(s.net.today_total_in), format_bytes(s.net.today_total_out)),
        x2 + 12.0,
        y_kpi + 51.0,
        10.0,
        &c_muted(),
    );

    let x3 = x2 + card_w + gap;
    draw_card(x3, y_kpi, card_w, 72.0);
    draw_text("ALL-TIME TOTAL", x3 + 12.0, y_kpi + 10.0, 10.0, true, &c_muted());
    draw_text(&format_bytes(cum_tot), x3 + 12.0, y_kpi + 28.0, 17.0, true, &c_blue());
    draw_mono(
        &format!("↓{} ↑{}", format_bytes(s.net.cumulative_total_in), format_bytes(s.net.cumulative_total_out)),
        x3 + 12.0,
        y_kpi + 51.0,
        10.0,
        &c_muted(),
    );

    // Table card
    let ty = y_kpi + 84.0;
    let th = (h - ty - 16.0).max(200.0);
    draw_card(pad, ty, w - pad * 2.0, th);

    // Column headers
    let hy = ty + 12.0;
    draw_text("APPLICATION", pad + 28.0, hy, 10.0, true, &c_muted());
    draw_text_right("DOWNLOAD", w - pad - 180.0, hy, 10.0, true, &c_muted());
    draw_text_right("UPLOAD", w - pad - 102.0, hy, 10.0, true, &c_muted());
    draw_text_right(
        if mode == NetViewMode::Live { "TOTAL RATE" } else { "TOTAL" },
        w - pad - 14.0,
        hy,
        10.0,
        true,
        &c_muted(),
    );
    rgb(1.0, 1.0, 1.0, 0.07).setFill();
    NSBezierPath::fillRect(NSRect::new(NSPoint::new(pad + 12.0, hy + 18.0), NSSize::new(w - pad * 2.0 - 24.0, 1.0)));

    let mut rows = match mode {
        NetViewMode::DailyHistory => s
            .net
            .daily_by_date
            .get(&selected_date)
            .cloned()
            .unwrap_or_default(),
        _ => s.net.apps.clone(),
    };

    match mode {
        NetViewMode::AllTime => rows.sort_by(|a, b| b.cumulative_total().cmp(&a.cumulative_total())),
        NetViewMode::Today | NetViewMode::DailyHistory => {
            rows.sort_by(|a, b| b.today_total().cmp(&a.today_total()))
        }
        NetViewMode::Live => {
            rows.sort_by(|a, b| b.live_total_bps().total_cmp(&a.live_total_bps()))
        }
    }

    let max_val: f64 = rows
        .first()
        .map(|a| match mode {
            NetViewMode::AllTime => a.cumulative_total() as f64,
            NetViewMode::Today | NetViewMode::DailyHistory => a.today_total() as f64,
            NetViewMode::Live => a.live_total_bps(),
        })
        .unwrap_or(1.0)
        .max(1.0);

    let max_rows = ((th - 42.0) / 28.0).floor().max(1.0) as usize;
    for (i, app) in rows.iter().take(max_rows).enumerate() {
        let ry = ty + 38.0 + i as f64 * 28.0;
        if i % 2 == 1 {
            rgb(1.0, 1.0, 1.0, 0.025).setFill();
            NSBezierPath::fillRect(NSRect::new(NSPoint::new(pad + 8.0, ry - 3.0), NSSize::new(w - pad * 2.0 - 16.0, 26.0)));
        }

        let dot_col = if app.is_running { c_green() } else { c_muted() };
        let dot = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
            NSPoint::new(pad + 14.0, ry + 5.0),
            NSSize::new(6.5, 6.5),
        ));
        dot_col.setFill();
        dot.fill();

        draw_text(&truncate(&app.app_name, 22), pad + 28.0, ry + 1.0, 11.5, false, &c_text());

        let (dl_str, ul_str, tot_str, val) = match mode {
            NetViewMode::AllTime => (
                format_bytes(app.cumulative_in),
                format_bytes(app.cumulative_out),
                format_bytes(app.cumulative_total()),
                app.cumulative_total() as f64,
            ),
            NetViewMode::Today | NetViewMode::DailyHistory => (
                format_bytes(app.today_in),
                format_bytes(app.today_out),
                format_bytes(app.today_total()),
                app.today_total() as f64,
            ),
            NetViewMode::Live => (
                format_speed(app.download_bps),
                format_speed(app.upload_bps),
                format_speed(app.live_total_bps()),
                app.live_total_bps(),
            ),
        };

        let bar_x = pad + 190.0;
        let bar_w = (w - pad * 2.0 - 445.0).max(50.0);
        draw_bar(bar_x, ry + 5.0, bar_w, 7.0, val / max_val, &c_teal());

        draw_text_right(&dl_str, w - pad - 180.0, ry + 1.0, 11.0, false, &c_muted());
        draw_text_right(&ul_str, w - pad - 102.0, ry + 1.0, 11.0, false, &c_muted());
        draw_text_right(&tot_str, w - pad - 14.0, ry + 1.0, 11.5, true, &c_text());
    }
}

fn draw_sensors(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header("Sensors", &format!("Thermal State: {}", s.sensors.thermal_state), w);
    let pad = 20.0;
    draw_card(pad, 84.0, w - pad * 2.0, 260.0);
    if s.sensors.readings.is_empty() {
        draw_text("No hardware SMC sensors exposed on this Mac.", pad + 16.0, 112.0, 12.0, false, &c_muted());
        return;
    }
    for (i, r) in s.sensors.readings.iter().take(10).enumerate() {
        let ry = 100.0 + i as f64 * 24.0;
        draw_text(&r.name, pad + 16.0, ry, 12.0, false, &c_text());
        draw_text(&r.category, pad + 200.0, ry, 11.0, false, &c_muted());
        draw_text_right(&format!("{:.1} {}", r.value, r.unit), w - pad - 16.0, ry, 12.0, true, &c_coral());
    }
}

fn draw_battery(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header("Battery", &format!("Power State: {}", s.battery.state), w);
    let pad = 20.0;
    if !s.battery.present {
        draw_card(pad, 84.0, w - pad * 2.0, 120.0);
        draw_text("No battery detected (AC / Desktop Mac).", pad + 18.0, 130.0, 13.0, false, &c_muted());
        return;
    }
    draw_card(pad, 84.0, 220.0, 180.0);
    let bcol = if s.battery.level_pct < 20.0 { c_coral() } else { c_green() };
    draw_ring_gauge(pad + 110.0, 166.0, 48.0, s.battery.level_pct, 10.0, &bcol);
    draw_text_right(&format!("{:.0}%", s.battery.level_pct), pad + 132.0, 154.0, 20.0, true, &c_text());
    draw_text(&s.battery.state, pad + 78.0, 232.0, 11.5, false, &c_muted());

    let rx = pad + 232.0;
    let rw = w - rx - pad;
    draw_card(rx, 84.0, rw, 180.0);
    let stats = [
        ("Health", s.battery.health_pct.map(|v| format!("{:.1}%", v)).unwrap_or_else(|| "N/A".to_string())),
        ("Cycle Count", s.battery.cycle_count.map(|v| v.to_string()).unwrap_or_else(|| "N/A".to_string())),
        ("Temperature", s.battery.temperature_c.map(|v| format!("{:.1}°C", v)).unwrap_or_else(|| "N/A".to_string())),
        ("Power Draw", s.battery.wattage_w.map(|v| format!("{:.1} W", v)).unwrap_or_else(|| "N/A".to_string())),
        ("Voltage", s.battery.voltage_v.map(|v| format!("{:.2} V", v)).unwrap_or_else(|| "N/A".to_string())),
        ("Time Remaining", s.battery.time_remaining_mins.map(|m| format_duration(m * 60)).unwrap_or_else(|| "Calculating…".to_string())),
    ];
    for (i, (k, v)) in stats.iter().enumerate() {
        let ry = 102.0 + i as f64 * 25.0;
        draw_text(k, rx + 16.0, ry, 11.5, false, &c_muted());
        draw_text_right(v, rx + rw - 16.0, ry, 12.0, true, &c_text());
    }
}

fn draw_bluetooth(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header(
        "Bluetooth",
        &format!("Power: {}  •  {} connected", if s.bluetooth.powered_on { "On" } else { "Off" }, s.bluetooth.connected_count),
        w,
    );
    let pad = 20.0;
    draw_card(pad, 84.0, w - pad * 2.0, 300.0);
    if s.bluetooth.devices.is_empty() {
        draw_text("No Bluetooth devices reported.", pad + 16.0, 112.0, 12.0, false, &c_muted());
        return;
    }
    for (i, d) in s.bluetooth.devices.iter().take(10).enumerate() {
        let ry = 102.0 + i as f64 * 27.0;
        let dot = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(NSPoint::new(pad + 14.0, ry + 5.0), NSSize::new(7.0, 7.0)));
        if d.connected { c_blue().setFill() } else { c_muted().setFill() };
        dot.fill();
        draw_text(&truncate(&d.name, 28), pad + 30.0, ry, 12.0, false, &c_text());
        draw_text(&d.device_type, pad + 290.0, ry, 11.0, false, &c_muted());
        draw_text_right(
            &d.battery_pct.map(|b| format!("{}%", b)).unwrap_or_else(|| if d.connected { "Connected".to_string() } else { "Paired".to_string() }),
            w - pad - 16.0,
            ry,
            11.5,
            true,
            &c_text(),
        );
    }
}

fn draw_clock(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header("Clock & World Clocks", &s.clock.local_date, w);
    let pad = 20.0;
    draw_card(pad, 84.0, w - pad * 2.0, 106.0);
    draw_mono(&s.clock.local_time, pad + 22.0, 102.0, 38.0, &c_text());
    draw_text(&format!("Local Time  •  {}", s.clock.utc_time), pad + 22.0, 154.0, 11.5, false, &c_muted());

    let gap = 12.0;
    let cols = 2;
    let cw = (w - pad * 2.0 - gap) / cols as f64;
    for (i, wc) in s.clock.world_clocks.iter().take(6).enumerate() {
        let r = i / cols;
        let c = i % cols;
        let x = pad + c as f64 * (cw + gap);
        let y = 204.0 + r as f64 * 82.0;
        draw_card(x, y, cw, 70.0);
        draw_text(&wc.label, x + 14.0, y + 12.0, 12.5, true, &c_text());
        draw_text(&format!("{}  •  {}", wc.date, wc.offset_label), x + 14.0, y + 36.0, 10.5, false, &c_muted());
        draw_text_right(&wc.time, x + cw - 14.0, y + 22.0, 18.0, true, &c_blue());
    }
}

fn draw_remote(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header("Remote Telemetry API", "Optional local HTTP JSON server exposing all 10 modules", w);
    let pad = 20.0;
    draw_card(pad, 84.0, w - pad * 2.0, 150.0);
    let st_col = if s.remote.running { c_green() } else { c_muted() };
    draw_text(
        if s.remote.running { "●  RUNNING" } else { "○  STOPPED" },
        pad + 18.0,
        104.0,
        14.0,
        true,
        &st_col,
    );
    draw_mono(&s.remote.bind_addr, pad + 18.0, 134.0, 13.0, &c_text());
    draw_text(
        "Enable or disable the local server inside the Settings page.",
        pad + 18.0,
        172.0,
        11.5,
        false,
        &c_muted(),
    );
    if let Some(err) = &s.remote.last_error {
        draw_text(err, pad + 18.0, 198.0, 11.0, false, &c_coral());
    }
}
