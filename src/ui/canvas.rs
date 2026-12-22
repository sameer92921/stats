//! Clean, uncluttered native macOS vector canvas (`StatsCanvasView`).
//! Focused on 5 simple views: Overview, Data Usage, CPU & RAM, Battery & Disk, Settings.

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
    Net,
    CpuRam,
    PowerDisk,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetViewMode {
    Today,
    AllTime,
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

            rgb(0.082, 0.088, 0.110, 1.0).setFill();
            NSBezierPath::fillRect(bounds);

            let st = self.ivars().state.borrow();
            match st.page {
                Page::Overview => draw_overview(&st.snap, w, h),
                Page::Net => draw_net(&st.snap, st.net_mode, st.selected_date_idx, w, h),
                Page::CpuRam => draw_cpu_ram(&st.snap, w, h),
                Page::PowerDisk => draw_power_disk(&st.snap, w, h),
                Page::Settings => {
                    draw_header("Settings", "Keep your menu bar clean — toggle only what you need", w);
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

// ---------- Palette ----------

fn rgb(r: f64, g: f64, b: f64, a: f64) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, a)
}
fn c_card() -> Retained<NSColor> {
    rgb(0.125, 0.135, 0.165, 1.0)
}
fn c_border() -> Retained<NSColor> {
    rgb(0.20, 0.22, 0.27, 0.9)
}
fn c_text() -> Retained<NSColor> {
    rgb(0.94, 0.95, 0.98, 1.0)
}
fn c_muted() -> Retained<NSColor> {
    rgb(0.58, 0.62, 0.70, 1.0)
}
fn c_blue() -> Retained<NSColor> {
    rgb(0.32, 0.63, 1.0, 1.0)
}
fn c_teal() -> Retained<NSColor> {
    rgb(0.20, 0.82, 0.76, 1.0)
}
fn c_green() -> Retained<NSColor> {
    rgb(0.28, 0.84, 0.48, 1.0)
}
fn c_amber() -> Retained<NSColor> {
    rgb(1.0, 0.72, 0.24, 1.0)
}
fn c_coral() -> Retained<NSColor> {
    rgb(1.0, 0.42, 0.42, 1.0)
}
fn c_purple() -> Retained<NSColor> {
    rgb(0.68, 0.46, 1.0, 1.0)
}

// ---------- Primitives ----------

fn make_text_attrs(font: &NSFont, color: &NSColor) -> Retained<NSDictionary<NSString, AnyObject>> {
    unsafe {
        let keys: [&NSString; 2] = [NSFontAttributeName, NSForegroundColorAttributeName];
        let objs: [&AnyObject; 2] = [font.as_ref(), color.as_ref()];
        NSDictionary::from_slices(&keys, &objs)
    }
}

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
    let ns = NSString::from_str(text);
    let attrs = make_text_attrs(&font, color);
    unsafe { ns.drawAtPoint_withAttributes(NSPoint::new(x, y), Some(&attrs)) };
}

fn draw_mono(text: &str, x: f64, y: f64, size: f64, color: &NSColor) {
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(size, 0.0);
    let ns = NSString::from_str(text);
    let attrs = make_text_attrs(&font, color);
    unsafe { ns.drawAtPoint_withAttributes(NSPoint::new(x, y), Some(&attrs)) };
}

fn draw_text_right(text: &str, right_x: f64, y: f64, size: f64, bold: bool, color: &NSColor) {
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(size, if bold { 0.3 } else { 0.0 });
    let ns = NSString::from_str(text);
    let attrs = make_text_attrs(&font, color);
    let sz = unsafe { ns.sizeWithAttributes(Some(&attrs)) };
    unsafe { ns.drawAtPoint_withAttributes(NSPoint::new(right_x - sz.width, y), Some(&attrs)) };
}

fn draw_text_center(text: &str, cx: f64, cy: f64, size: f64, bold: bool, color: &NSColor) {
    let font = NSFont::monospacedDigitSystemFontOfSize_weight(size, if bold { 0.35 } else { 0.0 });
    let ns = NSString::from_str(text);
    let attrs = make_text_attrs(&font, color);
    let sz = unsafe { ns.sizeWithAttributes(Some(&attrs)) };
    unsafe {
        ns.drawAtPoint_withAttributes(
            NSPoint::new(cx - sz.width / 2.0, cy - sz.height / 2.0),
            Some(&attrs),
        )
    };
}

fn draw_ring_gauge(cx: f64, cy: f64, radius: f64, pct: f64, stroke_w: f64, color: &NSColor) {
    let clamped = (pct / 100.0).clamp(0.0, 1.0);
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

    if clamped > 0.005 {
        let arc = NSBezierPath::bezierPath();
        arc.setLineWidth(stroke_w);
        arc.setLineCapStyle(objc2_app_kit::NSLineCapStyle::Round);
        arc.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle_clockwise(
            NSPoint::new(cx, cy),
            radius,
            -90.0,
            -90.0 + clamped * 360.0,
            false,
        );
        color.setStroke();
        arc.stroke();
    }
    draw_text_center(&format!("{:.0}%", pct), cx, cy, 13.0, true, &c_text());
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
        let py = y + h - (val / cap).clamp(0.0, 1.0) * (h - 4.0) - 2.0;
        if i == 0 {
            line.moveToPoint(NSPoint::new(px, py));
        } else {
            line.lineToPoint(NSPoint::new(px, py));
        }
        area.lineToPoint(NSPoint::new(px, py));
    }
    area.lineToPoint(NSPoint::new(x + w, y + h));
    area.closePath();

    color.colorWithAlphaComponent(fill_alpha).setFill();
    area.fill();
    color.setStroke();
    line.stroke();
}

fn draw_header(title: &str, subtitle: &str, w: f64) {
    draw_text(title, 22.0, 18.0, 21.0, true, &c_text());
    draw_text(subtitle, 22.0, 45.0, 11.5, false, &c_muted());
    rgb(1.0, 1.0, 1.0, 0.06).setFill();
    NSBezierPath::fillRect(NSRect::new(NSPoint::new(22.0, 68.0), NSSize::new(w - 44.0, 1.0)));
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

// ---------- Views ----------

fn draw_overview(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header(
        "Overview",
        &format!("{}  •  Uptime {}", s.cpu.model, format_duration(s.cpu.uptime_secs)),
        w,
    );

    let pad = 22.0;
    let gap = 12.0;
    let cw = (w - pad * 2.0 - gap * 3.0) / 4.0;
    let ch = 132.0;
    let y1 = 84.0;

    let bat_pct = if s.battery.present { s.battery.level_pct } else { 100.0 };
    let bat_sub = if s.battery.present { s.battery.state.clone() } else { "AC Power".to_string() };
    let kpis = [
        ("CPU", s.cpu.total_pct, format!("{} cores", s.cpu.logical_cores), c_blue()),
        ("MEMORY", s.ram.used_pct, format!("{} / {}", format_bytes(s.ram.used_bytes), format_bytes(s.ram.total_bytes)), c_green()),
        ("STORAGE", s.disk.primary_used_pct, format!("{} free", format_bytes(s.disk.primary_free_bytes)), c_amber()),
        ("BATTERY", bat_pct, bat_sub, if bat_pct < 20.0 { c_coral() } else { c_teal() }),
    ];

    for (i, (label, pct, sub, col)) in kpis.iter().enumerate() {
        let cx = pad + i as f64 * (cw + gap);
        draw_card(cx, y1, cw, ch);
        draw_text(label, cx + 14.0, y1 + 12.0, 10.5, true, &c_muted());
        draw_ring_gauge(cx + cw / 2.0, y1 + 66.0, 29.0, *pct, 6.5, col);
        draw_text_center(sub, cx + cw / 2.0, y1 + 112.0, 10.5, false, &c_muted());
    }

    // Live Network chart
    let y2 = y1 + ch + gap;
    draw_card(pad, y2, w - pad * 2.0, 118.0);
    draw_text("Network Live", pad + 14.0, y2 + 12.0, 12.5, true, &c_text());
    draw_text_right(
        &format!("↓ {}   ↑ {}", format_speed(s.net.download_bps), format_speed(s.net.upload_bps)),
        w - pad - 14.0,
        y2 + 12.0,
        12.0,
        true,
        &c_teal(),
    );
    let max_net = s
        .net_down_history
        .iter()
        .chain(s.net_up_history.iter())
        .copied()
        .fold(1024.0 * 16.0, f64::max);
    draw_sparkline(pad + 14.0, y2 + 38.0, w - pad * 2.0 - 28.0, 66.0, &s.net_down_history, max_net, &c_teal(), 0.22);
    draw_sparkline(pad + 14.0, y2 + 38.0, w - pad * 2.0 - 28.0, 66.0, &s.net_up_history, max_net, &c_coral(), 0.14);

    // Top Apps Today
    let y3 = y2 + 130.0;
    let today_tot = s.net.today_total_in.saturating_add(s.net.today_total_out);
    draw_card(pad, y3, w - pad * 2.0, 198.0);
    draw_text("Top Apps Today", pad + 14.0, y3 + 12.0, 12.5, true, &c_text());
    draw_text_right(
        &format!("Today: {}", format_bytes(today_tot)),
        w - pad - 14.0,
        y3 + 13.0,
        11.5,
        true,
        &c_teal(),
    );

    let mut today_apps = s.net.apps.clone();
    today_apps.sort_by(|a, b| b.today_total().cmp(&a.today_total()));
    let max_app = today_apps.first().map(|a| a.today_total()).unwrap_or(1).max(1);

    for (i, app) in today_apps.iter().take(5).enumerate() {
        let ry = y3 + 44.0 + i as f64 * 28.0;
        let dot = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
            NSPoint::new(pad + 14.0, ry + 5.0),
            NSSize::new(7.0, 7.0),
        ));
        if app.is_running { c_green().setFill() } else { c_muted().setFill() };
        dot.fill();

        draw_text(&truncate(&app.app_name, 26), pad + 28.0, ry, 12.0, false, &c_text());
        draw_bar(pad + 225.0, ry + 5.0, (w - pad * 2.0 - 340.0).max(80.0), 8.0, app.today_total() as f64 / max_app as f64, &c_teal());
        draw_text_right(&format_bytes(app.today_total()), w - pad - 14.0, ry, 12.0, true, &c_text());
    }
}

fn draw_net(s: &TelemetrySnapshot, mode: NetViewMode, date_idx: usize, w: f64, h: f64) {
    let selected_date = s
        .net
        .available_dates
        .get(date_idx)
        .cloned()
        .unwrap_or_else(|| s.net.today_date.clone());

    let sub = if mode == NetViewMode::DailyHistory {
        format!("Viewing {}  •  Wi-Fi/Wired only (no localhost or VPN double-counting)", selected_date)
    } else {
        format!("Interface {} ({})  •  Wi-Fi/Wired only (no localhost or VPN double-counting)", s.net.interface, s.net.local_ip)
    };
    draw_header("Data Usage", &sub, w);

    // Space at y = 76..110 for the native toolbar buttons
    let pad = 22.0;
    let gap = 12.0;
    let y_kpi = 118.0;
    let cw = (w - pad * 2.0 - gap * 2.0) / 3.0;
    let today_tot = s.net.today_total_in.saturating_add(s.net.today_total_out);
    let cum_tot = s.net.cumulative_total_in.saturating_add(s.net.cumulative_total_out);

    draw_card(pad, y_kpi, cw, 68.0);
    draw_text("LIVE SPEED", pad + 12.0, y_kpi + 10.0, 10.0, true, &c_muted());
    draw_mono(
        &format!("↓ {}   ↑ {}", format_speed(s.net.download_bps), format_speed(s.net.upload_bps)),
        pad + 12.0,
        y_kpi + 32.0,
        13.0,
        &c_teal(),
    );

    let x2 = pad + cw + gap;
    draw_card(x2, y_kpi, cw, 68.0);
    draw_text("TODAY", x2 + 12.0, y_kpi + 10.0, 10.0, true, &c_muted());
    draw_text(&format_bytes(today_tot), x2 + 12.0, y_kpi + 28.0, 18.0, true, &c_text());

    let x3 = x2 + cw + gap;
    draw_card(x3, y_kpi, cw, 68.0);
    draw_text("ALL TIME", x3 + 12.0, y_kpi + 10.0, 10.0, true, &c_muted());
    draw_text(&format_bytes(cum_tot), x3 + 12.0, y_kpi + 28.0, 18.0, true, &c_blue());

    // App list card
    let ty = y_kpi + 82.0;
    let th = (h - ty - 18.0).max(200.0);
    draw_card(pad, ty, w - pad * 2.0, th);

    let hy = ty + 12.0;
    draw_text("APP", pad + 28.0, hy, 10.0, true, &c_muted());
    draw_text_right("DOWNLOAD", w - pad - 178.0, hy, 10.0, true, &c_muted());
    draw_text_right("UPLOAD", w - pad - 100.0, hy, 10.0, true, &c_muted());
    draw_text_right("TOTAL", w - pad - 14.0, hy, 10.0, true, &c_muted());
    rgb(1.0, 1.0, 1.0, 0.06).setFill();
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
        NetViewMode::Today | NetViewMode::DailyHistory => rows.sort_by(|a, b| b.today_total().cmp(&a.today_total())),
        NetViewMode::AllTime => rows.sort_by(|a, b| b.cumulative_total().cmp(&a.cumulative_total())),
    }

    let max_val = rows
        .first()
        .map(|a| match mode {
            NetViewMode::AllTime => a.cumulative_total(),
            _ => a.today_total(),
        })
        .unwrap_or(1)
        .max(1) as f64;

    if rows.is_empty() {
        draw_text("No data recorded yet — browse the web to see live usage.", pad + 28.0, ty + 52.0, 12.0, false, &c_muted());
        return;
    }

    let max_rows = ((th - 42.0) / 29.0).floor().max(1.0) as usize;
    for (i, app) in rows.iter().take(max_rows).enumerate() {
        let ry = ty + 38.0 + i as f64 * 29.0;
        let dot = NSBezierPath::bezierPathWithOvalInRect(NSRect::new(
            NSPoint::new(pad + 14.0, ry + 5.0),
            NSSize::new(6.5, 6.5),
        ));
        if app.is_running { c_green().setFill() } else { c_muted().setFill() };
        dot.fill();

        draw_text(&truncate(&app.app_name, 22), pad + 28.0, ry + 1.0, 12.0, false, &c_text());
        let (dl, ul, tot) = match mode {
            NetViewMode::AllTime => (app.cumulative_in, app.cumulative_out, app.cumulative_total()),
            _ => (app.today_in, app.today_out, app.today_total()),
        };
        draw_bar(pad + 195.0, ry + 5.0, (w - pad * 2.0 - 445.0).max(60.0), 7.5, tot as f64 / max_val, &c_teal());
        draw_text_right(&format_bytes(dl), w - pad - 178.0, ry + 1.0, 11.0, false, &c_muted());
        draw_text_right(&format_bytes(ul), w - pad - 100.0, ry + 1.0, 11.0, false, &c_muted());
        draw_text_right(&format_bytes(tot), w - pad - 14.0, ry + 1.0, 12.0, true, &c_text());
    }
}

fn draw_cpu_ram(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header(
        "CPU & Memory",
        &format!("{}  •  {} cores  •  Pressure: {}", s.cpu.model, s.cpu.logical_cores, s.ram.pressure_level),
        w,
    );
    let pad = 22.0;
    let gap = 12.0;
    let hw = (w - pad * 2.0 - gap) / 2.0;

    // CPU card
    draw_card(pad, 84.0, hw, 150.0);
    draw_text("CPU", pad + 14.0, 96.0, 12.5, true, &c_text());
    draw_text_right(&format!("{:.1}%", s.cpu.total_pct), pad + hw - 14.0, 96.0, 12.5, true, &c_blue());
    draw_sparkline(pad + 14.0, 122.0, hw - 28.0, 74.0, &s.cpu_history, 100.0, &c_blue(), 0.22);
    draw_mono(
        &format!("User {:.1}%  •  Sys {:.1}%  •  Load {:.2}", s.cpu.user_pct, s.cpu.system_pct, s.cpu.load_avg[0]),
        pad + 14.0,
        208.0,
        10.5,
        &c_muted(),
    );

    // RAM card
    let rx = pad + hw + gap;
    draw_card(rx, 84.0, hw, 150.0);
    draw_text("Memory", rx + 14.0, 96.0, 12.5, true, &c_text());
    draw_text_right(&format!("{} / {}", format_bytes(s.ram.used_bytes), format_bytes(s.ram.total_bytes)), rx + hw - 14.0, 96.0, 11.5, true, &c_green());
    draw_sparkline(rx + 14.0, 122.0, hw - 28.0, 74.0, &s.ram_history, 100.0, &c_green(), 0.22);
    draw_mono(
        &format!("App {}  •  Wired {}  •  Swap {}", format_bytes(s.ram.app_bytes), format_bytes(s.ram.wired_bytes), format_bytes(s.ram.swap_used_bytes)),
        rx + 14.0,
        208.0,
        10.5,
        &c_muted(),
    );

    // Per-core bars
    let y2 = 248.0;
    draw_card(pad, y2, w - pad * 2.0, 98.0);
    draw_text("Per-Core CPU", pad + 14.0, y2 + 12.0, 12.0, true, &c_text());
    let cores = &s.cpu.per_core_pct;
    if !cores.is_empty() {
        let bw_total = w - pad * 2.0 - 28.0;
        let bgap = 6.0;
        let bw = (bw_total - bgap * (cores.len() - 1) as f64) / cores.len() as f64;
        for (i, &pct) in cores.iter().enumerate() {
            let bx = pad + 14.0 + i as f64 * (bw + bgap);
            let bar_h = 46.0;
            let fill_h = (bar_h * (pct / 100.0).clamp(0.0, 1.0)).max(2.0);
            rgb(1.0, 1.0, 1.0, 0.06).setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(NSRect::new(NSPoint::new(bx, y2 + 32.0), NSSize::new(bw, bar_h)), 4.0, 4.0).fill();
            c_blue().setFill();
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(NSRect::new(NSPoint::new(bx, y2 + 32.0 + bar_h - fill_h), NSSize::new(bw, fill_h)), 4.0, 4.0).fill();
            draw_mono(&format!("C{}", i + 1), bx + 4.0, y2 + 80.0, 9.5, &c_muted());
        }
    }

    // Top CPU & RAM processes side by side
    let y3 = y2 + 112.0;
    draw_card(pad, y3, hw, 174.0);
    draw_text("Top CPU Processes", pad + 14.0, y3 + 12.0, 12.0, true, &c_text());
    for (i, p) in s.cpu.top_processes.iter().take(5).enumerate() {
        let ry = y3 + 38.0 + i as f64 * 25.0;
        draw_text(&truncate(&p.name, 20), pad + 14.0, ry, 11.5, false, &c_text());
        draw_text_right(&format!("{:.1}%", p.usage_pct), pad + hw - 14.0, ry, 11.5, true, &c_blue());
    }

    draw_card(rx, y3, hw, 174.0);
    draw_text("Top Memory Processes", rx + 14.0, y3 + 12.0, 12.0, true, &c_text());
    for (i, p) in s.ram.top_processes.iter().take(5).enumerate() {
        let ry = y3 + 38.0 + i as f64 * 25.0;
        draw_text(&truncate(&p.name, 20), rx + 14.0, ry, 11.5, false, &c_text());
        draw_text_right(&format_bytes(p.bytes), rx + hw - 14.0, ry, 11.5, true, &c_green());
    }

    let _ = c_purple();
}

fn draw_power_disk(s: &TelemetrySnapshot, w: f64, _h: f64) {
    draw_header("Battery & Disk", &format!("Thermal State: {}", s.sensors.thermal_state), w);
    let pad = 22.0;

    // Battery Card
    draw_card(pad, 84.0, w - pad * 2.0, 152.0);
    if s.battery.present {
        let col = if s.battery.level_pct < 20.0 { c_coral() } else { c_green() };
        draw_ring_gauge(pad + 84.0, 160.0, 44.0, s.battery.level_pct, 9.0, &col);
        draw_text(&format!("Battery — {}", s.battery.state), pad + 156.0, 106.0, 15.0, true, &c_text());
        let rows = [
            ("Health", s.battery.health_pct.map(|v| format!("{:.1}%", v)).unwrap_or_else(|| "N/A".to_string())),
            ("Cycles", s.battery.cycle_count.map(|v| v.to_string()).unwrap_or_else(|| "N/A".to_string())),
            ("Temp", s.battery.temperature_c.map(|v| format!("{:.1}°C", v)).unwrap_or_else(|| "N/A".to_string())),
            ("Power", s.battery.wattage_w.map(|v| format!("{:.1} W", v)).unwrap_or_else(|| "N/A".to_string())),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            let rx = pad + 156.0 + (i % 2) as f64 * 220.0;
            let ry = 140.0 + (i / 2) as f64 * 32.0;
            draw_text(k, rx, ry, 11.5, false, &c_muted());
            draw_text(v, rx + 70.0, ry, 12.0, true, &c_text());
        }
    } else {
        draw_text("No battery detected (AC / Desktop Mac).", pad + 20.0, 150.0, 13.0, false, &c_muted());
    }

    // Disk Volumes
    let mut y = 250.0;
    for v in s.disk.volumes.iter().take(3) {
        draw_card(pad, y, w - pad * 2.0, 88.0);
        draw_text(&v.name, pad + 16.0, y + 14.0, 14.0, true, &c_text());
        draw_text_right(
            &format!("{:.1}% used  •  {} free of {}", v.used_pct, format_bytes(v.free_bytes), format_bytes(v.total_bytes)),
            w - pad - 16.0,
            y + 16.0,
            11.5,
            true,
            &c_amber(),
        );
        draw_bar(pad + 16.0, y + 52.0, w - pad * 2.0 - 32.0, 12.0, v.used_pct / 100.0, &c_amber());
        y += 100.0;
    }
}
