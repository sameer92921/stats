//! Native macOS AppKit UI: NSStatusBar menu-bar items + Dashboard & Settings window.
//! Uses background telemetry polling so the macOS menu bar stays 100% responsive.

use crate::config::AppConfig;
use crate::format::{format_bar, format_bytes, format_duration, format_speed, format_speed_short};
use crate::modules::{TelemetryCollector, TelemetrySnapshot};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBezelStyle, NSButton, NSColor, NSFont,
    NSMenu, NSMenuItem, NSScrollView, NSSegmentedControl, NSStatusBar, NSStatusItem,
    NSTabView, NSTabViewItem, NSTextField, NSVariableStatusItemLength, NSView, NSWindow,
    NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSTimer};
use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NetViewMode {
    AllTime,
    Today,
    Live,
    DailyHistory,
}

enum ControlMsg {
    ResetToday,
    ResetAll,
    ReloadConfig(AppConfig),
}

struct SharedState {
    latest: TelemetrySnapshot,
    config: AppConfig,
    net_mode: NetViewMode,
    selected_date_idx: usize,
    tx: Sender<ControlMsg>,
}

struct StatusItemHandle {
    item: Retained<NSStatusItem>,
    summary_items: Vec<Retained<NSMenuItem>>,
}

struct UiHandles {
    cpu_item: StatusItemHandle,
    gpu_item: StatusItemHandle,
    ram_item: StatusItemHandle,
    disk_item: StatusItemHandle,
    net_item: StatusItemHandle,
    sensors_item: StatusItemHandle,
    battery_item: StatusItemHandle,
    bluetooth_item: StatusItemHandle,
    clock_item: StatusItemHandle,
    remote_item: StatusItemHandle,

    window: Retained<NSWindow>,
    tab_view: Retained<NSTabView>,

    overview_text: Retained<NSTextField>,
    cpu_text: Retained<NSTextField>,
    gpu_text: Retained<NSTextField>,
    ram_text: Retained<NSTextField>,
    disk_text: Retained<NSTextField>,
    net_text: Retained<NSTextField>,
    sensors_text: Retained<NSTextField>,
    battery_text: Retained<NSTextField>,
    bluetooth_text: Retained<NSTextField>,
    clock_text: Retained<NSTextField>,
    remote_text: Retained<NSTextField>,
    net_mode_seg: Retained<NSSegmentedControl>,
    net_date_label: Retained<NSTextField>,

    // Settings checkboxes
    chk_cpu: Retained<NSButton>,
    chk_gpu: Retained<NSButton>,
    chk_ram: Retained<NSButton>,
    chk_disk: Retained<NSButton>,
    chk_net: Retained<NSButton>,
    chk_sensors: Retained<NSButton>,
    chk_battery: Retained<NSButton>,
    chk_bluetooth: Retained<NSButton>,
    chk_clock: Retained<NSButton>,
    chk_remote: Retained<NSButton>,
    chk_group_helpers: Retained<NSButton>,
    chk_remote_server: Retained<NSButton>,
}

struct AppControllerIvars {
    state: RefCell<SharedState>,
    handles: RefCell<Option<UiHandles>>,
    rx_snap: Mutex<Receiver<TelemetrySnapshot>>,
}

define_class!(
    #[unsafe(super(objc2_foundation::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "StatsAppController"]
    #[ivars = AppControllerIvars]
    struct AppController;

    impl AppController {
        #[unsafe(method(onTick:))]
        fn on_tick(&self, _timer: *mut AnyObject) {
            let mut updated = None;
            if let Ok(rx) = self.ivars().rx_snap.lock() {
                while let Ok(snap) = rx.try_recv() {
                    updated = Some(snap);
                }
            }
            if let Some(snap) = updated {
                self.ivars().state.borrow_mut().latest = snap;
            }
            self.refresh_ui();
        }

        #[unsafe(method(openDashboard:))]
        fn open_dashboard(&self, _sender: *mut AnyObject) {
            self.show_window(0);
        }

        #[unsafe(method(openNetTab:))]
        fn open_net_tab(&self, _sender: *mut AnyObject) {
            self.show_window(5);
        }

        #[unsafe(method(openCpuTab:))]
        fn open_cpu_tab(&self, _sender: *mut AnyObject) {
            self.show_window(1);
        }

        #[unsafe(method(openGpuTab:))]
        fn open_gpu_tab(&self, _sender: *mut AnyObject) {
            self.show_window(2);
        }

        #[unsafe(method(openRamTab:))]
        fn open_ram_tab(&self, _sender: *mut AnyObject) {
            self.show_window(3);
        }

        #[unsafe(method(openDiskTab:))]
        fn open_disk_tab(&self, _sender: *mut AnyObject) {
            self.show_window(4);
        }

        #[unsafe(method(openSensorsTab:))]
        fn open_sensors_tab(&self, _sender: *mut AnyObject) {
            self.show_window(6);
        }

        #[unsafe(method(openBatteryTab:))]
        fn open_battery_tab(&self, _sender: *mut AnyObject) {
            self.show_window(7);
        }

        #[unsafe(method(openBluetoothTab:))]
        fn open_bluetooth_tab(&self, _sender: *mut AnyObject) {
            self.show_window(8);
        }

        #[unsafe(method(openClockTab:))]
        fn open_clock_tab(&self, _sender: *mut AnyObject) {
            self.show_window(9);
        }

        #[unsafe(method(openRemoteTab:))]
        fn open_remote_tab(&self, _sender: *mut AnyObject) {
            self.show_window(10);
        }

        #[unsafe(method(openSettingsTab:))]
        fn open_settings_tab(&self, _sender: *mut AnyObject) {
            self.show_window(11);
        }

        #[unsafe(method(onNetModeChanged:))]
        fn on_net_mode_changed(&self, _sender: *mut AnyObject) {
            let seg = {
                let h = self.ivars().handles.borrow();
                h.as_ref().map(|x| x.net_mode_seg.selectedSegment())
            };
            if let Some(idx) = seg {
                let mut st = self.ivars().state.borrow_mut();
                st.net_mode = match idx {
                    0 => NetViewMode::AllTime,
                    1 => NetViewMode::Today,
                    2 => NetViewMode::Live,
                    _ => NetViewMode::DailyHistory,
                };
            }
            self.refresh_ui();
        }

        #[unsafe(method(onPrevDate:))]
        fn on_prev_date(&self, _sender: *mut AnyObject) {
            {
                let mut st = self.ivars().state.borrow_mut();
                st.net_mode = NetViewMode::DailyHistory;
                let max = st.latest.net.available_dates.len().saturating_sub(1);
                if st.selected_date_idx < max {
                    st.selected_date_idx += 1;
                }
            }
            if let Some(h) = self.ivars().handles.borrow().as_ref() {
                h.net_mode_seg.setSelectedSegment(3);
            }
            self.refresh_ui();
        }

        #[unsafe(method(onNextDate:))]
        fn on_next_date(&self, _sender: *mut AnyObject) {
            {
                let mut st = self.ivars().state.borrow_mut();
                st.net_mode = NetViewMode::DailyHistory;
                if st.selected_date_idx > 0 {
                    st.selected_date_idx -= 1;
                }
            }
            if let Some(h) = self.ivars().handles.borrow().as_ref() {
                h.net_mode_seg.setSelectedSegment(3);
            }
            self.refresh_ui();
        }

        #[unsafe(method(onResetToday:))]
        fn on_reset_today(&self, _sender: *mut AnyObject) {
            let _ = self.ivars().state.borrow().tx.send(ControlMsg::ResetToday);
        }

        #[unsafe(method(onResetAll:))]
        fn on_reset_all(&self, _sender: *mut AnyObject) {
            let _ = self.ivars().state.borrow().tx.send(ControlMsg::ResetAll);
        }

        #[unsafe(method(onToggleSetting:))]
        fn on_toggle_setting(&self, _sender: *mut AnyObject) {
            let new_cfg = {
                let h_ref = self.ivars().handles.borrow();
                let Some(h) = h_ref.as_ref() else { return };
                let mut cfg = self.ivars().state.borrow().config.clone();
                cfg.menu_bar.cpu = is_checked(&h.chk_cpu);
                cfg.menu_bar.gpu = is_checked(&h.chk_gpu);
                cfg.menu_bar.ram = is_checked(&h.chk_ram);
                cfg.menu_bar.disk = is_checked(&h.chk_disk);
                cfg.menu_bar.net = is_checked(&h.chk_net);
                cfg.menu_bar.sensors = is_checked(&h.chk_sensors);
                cfg.menu_bar.battery = is_checked(&h.chk_battery);
                cfg.menu_bar.bluetooth = is_checked(&h.chk_bluetooth);
                cfg.menu_bar.clock = is_checked(&h.chk_clock);
                cfg.menu_bar.remote = is_checked(&h.chk_remote);
                cfg.net_group_helpers = is_checked(&h.chk_group_helpers);
                cfg.remote_enabled = is_checked(&h.chk_remote_server);
                cfg.save();
                cfg
            };
            {
                let st = self.ivars().state.borrow();
                let _ = st.tx.send(ControlMsg::ReloadConfig(new_cfg.clone()));
            }
            self.ivars().state.borrow_mut().config = new_cfg;
            self.refresh_ui();
        }

        #[unsafe(method(onQuit:))]
        fn on_quit(&self, _sender: *mut AnyObject) {
            let mtm = MainThreadMarker::from(self);
            let app = NSApplication::sharedApplication(mtm);
            app.terminate(None);
        }
    }
);

impl AppController {
    fn show_window(&self, tab_index: isize) {
        let mtm = MainThreadMarker::from(self);
        if let Some(h) = self.ivars().handles.borrow().as_ref() {
            h.tab_view.selectTabViewItemAtIndex(tab_index);
            h.window.makeKeyAndOrderFront(None);
        }
        let app = NSApplication::sharedApplication(mtm);
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
        self.refresh_ui();
    }

    fn refresh_ui(&self) {
        let mtm = MainThreadMarker::from(self);
        let st = self.ivars().state.borrow();
        let snap = &st.latest;
        let cfg = &st.config;
        let handles_ref = self.ivars().handles.borrow();
        let Some(h) = handles_ref.as_ref() else {
            return;
        };

        // Visibility & live titles for each NSStatusItem (updated in-place, never recreating NSMenu!)
        update_status_item(
            mtm,
            &h.cpu_item,
            cfg.menu_bar.cpu,
            &format!("CPU {:.0}%", snap.cpu.total_pct),
            &cpu_summary(snap),
        );
        update_status_item(
            mtm,
            &h.gpu_item,
            cfg.menu_bar.gpu,
            &format!("GPU {:.0}%", snap.gpu.utilization_pct),
            &gpu_summary(snap),
        );
        update_status_item(
            mtm,
            &h.ram_item,
            cfg.menu_bar.ram,
            &format!("RAM {:.0}%", snap.ram.used_pct),
            &ram_summary(snap),
        );
        update_status_item(
            mtm,
            &h.disk_item,
            cfg.menu_bar.disk,
            &format!("SSD {:.0}%", snap.disk.primary_used_pct),
            &disk_summary(snap),
        );
        update_status_item(
            mtm,
            &h.net_item,
            cfg.menu_bar.net,
            &format!(
                "↓{} ↑{}",
                format_speed_short(snap.net.download_bps),
                format_speed_short(snap.net.upload_bps)
            ),
            &net_menu_summary(snap),
        );
        let temp_str = snap
            .sensors
            .max_temp_c
            .map(|t| format!("{:.0}°C", t))
            .unwrap_or_else(|| "T --".to_string());
        update_status_item(
            mtm,
            &h.sensors_item,
            cfg.menu_bar.sensors,
            &temp_str,
            &sensors_summary(snap),
        );
        let bat_str = if snap.battery.present {
            let bolt = if snap.battery.is_charging { "⚡" } else { "" };
            format!("{}{:.0}%", bolt, snap.battery.level_pct)
        } else {
            "AC".to_string()
        };
        update_status_item(
            mtm,
            &h.battery_item,
            cfg.menu_bar.battery,
            &bat_str,
            &battery_summary(snap),
        );
        update_status_item(
            mtm,
            &h.bluetooth_item,
            cfg.menu_bar.bluetooth,
            &format!("BT {}", snap.bluetooth.connected_count),
            &bluetooth_summary(snap),
        );
        update_status_item(
            mtm,
            &h.clock_item,
            cfg.menu_bar.clock,
            &snap.clock.local_time_short,
            &clock_summary(snap),
        );
        update_status_item(
            mtm,
            &h.remote_item,
            cfg.menu_bar.remote,
            if snap.remote.running { "API ON" } else { "API OFF" },
            &remote_summary(snap),
        );

        // Refresh Dashboard text panels only when window is visible
        if h.window.isVisible() {
            set_label(&h.overview_text, &overview_text(snap));
            set_label(&h.cpu_text, &cpu_summary(snap));
            set_label(&h.gpu_text, &gpu_summary(snap));
            set_label(&h.ram_text, &ram_summary(snap));
            set_label(&h.disk_text, &disk_summary(snap));
            set_label(
                &h.net_text,
                &net_tab_text(snap, st.net_mode, st.selected_date_idx),
            );
            let date_text = snap
                .net
                .available_dates
                .get(st.selected_date_idx)
                .cloned()
                .unwrap_or_else(|| snap.net.today_date.clone());
            set_label(&h.net_date_label, &format!("Date: {}", date_text));
            set_label(&h.sensors_text, &sensors_summary(snap));
            set_label(&h.battery_text, &battery_summary(snap));
            set_label(&h.bluetooth_text, &bluetooth_summary(snap));
            set_label(&h.clock_text, &clock_summary(snap));
            set_label(&h.remote_text, &remote_summary(snap));
        }
    }
}

pub fn run_gui(initial_config: AppConfig) {
    let mtm = MainThreadMarker::new().expect("GUI must run on main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    let (tx_snap, rx_snap) = mpsc::channel::<TelemetrySnapshot>();
    let (tx_ctrl, rx_ctrl) = mpsc::channel::<ControlMsg>();

    let cfg_shared = Arc::new(Mutex::new(initial_config.clone()));
    let cfg_bg = Arc::clone(&cfg_shared);

    // Collect an initial snapshot right away so the menu bar shows real values immediately
    let mut collector = TelemetryCollector::new(&initial_config);
    let first_snap = collector.collect(&initial_config);

    // Spawn background telemetry polling thread
    thread::spawn(move || {
        loop {
            while let Ok(msg) = rx_ctrl.try_recv() {
                match msg {
                    ControlMsg::ResetToday => collector.net.reset_today(),
                    ControlMsg::ResetAll => collector.net.reset_all(),
                    ControlMsg::ReloadConfig(new_cfg) => {
                        if let Ok(mut g) = cfg_bg.lock() {
                            *g = new_cfg;
                        }
                    }
                }
            }
            let cfg_now = cfg_bg.lock().map(|g| g.clone()).unwrap_or_default();
            let interval = cfg_now.refresh_secs.clamp(1, 30);
            let snap = collector.collect(&cfg_now);
            if tx_snap.send(snap).is_err() {
                collector.net.save_now();
                break;
            }
            thread::sleep(Duration::from_secs(interval));
        }
    });

    let controller = mtm.alloc::<AppController>().set_ivars(AppControllerIvars {
        state: RefCell::new(SharedState {
            latest: first_snap,
            config: initial_config.clone(),
            net_mode: NetViewMode::AllTime,
            selected_date_idx: 0,
            tx: tx_ctrl,
        }),
        handles: RefCell::new(None),
        rx_snap: Mutex::new(rx_snap),
    });
    let controller: Retained<AppController> = unsafe { msg_send![super(controller), init] };

    let handles = build_ui(mtm, &controller, &initial_config);
    *controller.ivars().handles.borrow_mut() = Some(handles);
    controller.refresh_ui();
    // Show the dashboard window on launch so the user immediately sees Stats active
    controller.show_window(0);

    // Schedule 1-second UI refresh timer on main run loop (keep alive for entire process)
    let _keep_timer = unsafe {
        NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
            1.0,
            &controller,
            sel!(onTick:),
            None,
            true,
        )
    };

    app.run();
    drop(_keep_timer);
}

fn build_ui(mtm: MainThreadMarker, target: &AppController, cfg: &AppConfig) -> UiHandles {
    let status_bar = NSStatusBar::systemStatusBar();
    let make_item = |open_sel: objc2::runtime::Sel, include_net_actions: bool| {
        let item = status_bar.statusItemWithLength(NSVariableStatusItemLength);
        create_persistent_status_menu(mtm, item, target, open_sel, include_net_actions)
    };

    let cpu_item = make_item(sel!(openCpuTab:), false);
    let gpu_item = make_item(sel!(openGpuTab:), false);
    let ram_item = make_item(sel!(openRamTab:), false);
    let disk_item = make_item(sel!(openDiskTab:), false);
    let net_item = make_item(sel!(openNetTab:), true);
    let sensors_item = make_item(sel!(openSensorsTab:), false);
    let battery_item = make_item(sel!(openBatteryTab:), false);
    let bluetooth_item = make_item(sel!(openBluetoothTab:), false);
    let clock_item = make_item(sel!(openClockTab:), false);
    let remote_item = make_item(sel!(openRemoteTab:), false);

    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable
        | NSWindowStyleMask::Resizable;
    let rect = NSRect::new(NSPoint::new(220.0, 220.0), NSSize::new(820.0, 560.0));
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            mtm.alloc(),
            rect,
            style,
            objc2_app_kit::NSBackingStoreType::Buffered,
            false,
        )
    };
    window.setTitle(&NSString::from_str("Stats — System Monitor (Rust)"));
    unsafe {
        window.setReleasedWhenClosed(false);
    }

    let tab_rect = NSRect::new(NSPoint::new(12.0, 12.0), NSSize::new(796.0, 536.0));
    let tab_view = NSTabView::initWithFrame(mtm.alloc(), tab_rect);

    let overview_text = add_text_tab(mtm, &tab_view, "Overview");
    let cpu_text = add_text_tab(mtm, &tab_view, "CPU");
    let gpu_text = add_text_tab(mtm, &tab_view, "GPU");
    let ram_text = add_text_tab(mtm, &tab_view, "RAM");
    let disk_text = add_text_tab(mtm, &tab_view, "Disk");

    let (net_text, net_mode_seg, net_date_label) = add_net_tab(mtm, &tab_view, target);

    let sensors_text = add_text_tab(mtm, &tab_view, "Sensors");
    let battery_text = add_text_tab(mtm, &tab_view, "Battery");
    let bluetooth_text = add_text_tab(mtm, &tab_view, "Bluetooth");
    let clock_text = add_text_tab(mtm, &tab_view, "Clock");
    let remote_text = add_text_tab(mtm, &tab_view, "Remote");

    let (
        chk_cpu,
        chk_gpu,
        chk_ram,
        chk_disk,
        chk_net,
        chk_sensors,
        chk_battery,
        chk_bluetooth,
        chk_clock,
        chk_remote,
        chk_group_helpers,
        chk_remote_server,
    ) = add_settings_tab(mtm, &tab_view, target, cfg);

    if let Some(content) = window.contentView() {
        content.addSubview(&tab_view);
    }

    UiHandles {
        cpu_item,
        gpu_item,
        ram_item,
        disk_item,
        net_item,
        sensors_item,
        battery_item,
        bluetooth_item,
        clock_item,
        remote_item,
        window,
        tab_view,
        overview_text,
        cpu_text,
        gpu_text,
        ram_text,
        disk_text,
        net_text,
        sensors_text,
        battery_text,
        bluetooth_text,
        clock_text,
        remote_text,
        net_mode_seg,
        net_date_label,
        chk_cpu,
        chk_gpu,
        chk_ram,
        chk_disk,
        chk_net,
        chk_sensors,
        chk_battery,
        chk_bluetooth,
        chk_clock,
        chk_remote,
        chk_group_helpers,
        chk_remote_server,
    }
}

fn add_text_tab(
    mtm: MainThreadMarker,
    tab_view: &NSTabView,
    title: &str,
) -> Retained<NSTextField> {
    let item = unsafe {
        NSTabViewItem::initWithIdentifier(mtm.alloc(), Some(&NSString::from_str(title)))
    };
    item.setLabel(&NSString::from_str(title));

    let container = NSView::initWithFrame(
        mtm.alloc(),
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(780.0, 490.0)),
    );
    let (scroll, label) = make_scrollable_mono_label(
        mtm,
        NSRect::new(NSPoint::new(14.0, 14.0), NSSize::new(752.0, 462.0)),
    );
    container.addSubview(&scroll);
    item.setView(Some(&container));
    tab_view.addTabViewItem(&item);
    label
}

fn add_net_tab(
    mtm: MainThreadMarker,
    tab_view: &NSTabView,
    target: &AppController,
) -> (
    Retained<NSTextField>,
    Retained<NSSegmentedControl>,
    Retained<NSTextField>,
) {
    let item = unsafe {
        NSTabViewItem::initWithIdentifier(mtm.alloc(), Some(&NSString::from_str("Net")))
    };
    item.setLabel(&NSString::from_str("Net"));

    let container = NSView::initWithFrame(
        mtm.alloc(),
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(780.0, 490.0)),
    );

    // Segmented control: All Time | Today | Live | Daily
    let seg = NSSegmentedControl::initWithFrame(
        mtm.alloc(),
        NSRect::new(NSPoint::new(14.0, 444.0), NSSize::new(360.0, 30.0)),
    );
    seg.setSegmentCount(4);
    seg.setLabel_forSegment(&NSString::from_str("All Time"), 0);
    seg.setLabel_forSegment(&NSString::from_str("Today"), 1);
    seg.setLabel_forSegment(&NSString::from_str("Live Rate"), 2);
    seg.setLabel_forSegment(&NSString::from_str("Daily"), 3);
    seg.setSelectedSegment(0);
    unsafe {
        seg.setTarget(Some(target));
        seg.setAction(Some(sel!(onNetModeChanged:)));
    }
    container.addSubview(&seg);

    // Date navigation for Daily History
    let prev_btn = make_button(
        mtm,
        "◀ Prev",
        NSRect::new(NSPoint::new(386.0, 444.0), NSSize::new(70.0, 30.0)),
        target,
        sel!(onPrevDate:),
    );
    let next_btn = make_button(
        mtm,
        "Next ▶",
        NSRect::new(NSPoint::new(460.0, 444.0), NSSize::new(70.0, 30.0)),
        target,
        sel!(onNextDate:),
    );
    let reset_today_btn = make_button(
        mtm,
        "Reset Today",
        NSRect::new(NSPoint::new(548.0, 444.0), NSSize::new(102.0, 30.0)),
        target,
        sel!(onResetToday:),
    );
    let reset_all_btn = make_button(
        mtm,
        "Reset All",
        NSRect::new(NSPoint::new(656.0, 444.0), NSSize::new(98.0, 30.0)),
        target,
        sel!(onResetAll:),
    );
    container.addSubview(&prev_btn);
    container.addSubview(&next_btn);
    container.addSubview(&reset_today_btn);
    container.addSubview(&reset_all_btn);

    let date_label = NSTextField::labelWithString(&NSString::from_str("Date: Today"), mtm);
    date_label.setFrame(NSRect::new(
        NSPoint::new(16.0, 420.0),
        NSSize::new(400.0, 18.0),
    ));
    date_label.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(11.0, 0.0)));
    date_label.setTextColor(Some(&NSColor::secondaryLabelColor()));
    container.addSubview(&date_label);

    let (scroll, text) = make_scrollable_mono_label(
        mtm,
        NSRect::new(NSPoint::new(14.0, 14.0), NSSize::new(752.0, 400.0)),
    );
    container.addSubview(&scroll);

    item.setView(Some(&container));
    tab_view.addTabViewItem(&item);
    (text, seg, date_label)
}

#[allow(clippy::type_complexity)]
fn add_settings_tab(
    mtm: MainThreadMarker,
    tab_view: &NSTabView,
    target: &AppController,
    cfg: &AppConfig,
) -> (
    Retained<NSButton>,
    Retained<NSButton>,
    Retained<NSButton>,
    Retained<NSButton>,
    Retained<NSButton>,
    Retained<NSButton>,
    Retained<NSButton>,
    Retained<NSButton>,
    Retained<NSButton>,
    Retained<NSButton>,
    Retained<NSButton>,
    Retained<NSButton>,
) {
    let item = unsafe {
        NSTabViewItem::initWithIdentifier(mtm.alloc(), Some(&NSString::from_str("Settings")))
    };
    item.setLabel(&NSString::from_str("Settings"));

    let container = NSView::initWithFrame(
        mtm.alloc(),
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(780.0, 490.0)),
    );

    let header = NSTextField::labelWithString(
        &NSString::from_str("Menu Bar Modules (toggle items shown in the macOS menu bar)"),
        mtm,
    );
    header.setFrame(NSRect::new(
        NSPoint::new(24.0, 444.0),
        NSSize::new(600.0, 22.0),
    ));
    header.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
    container.addSubview(&header);

    let make_chk = |title: &str, x: f64, y: f64, checked: bool| {
        let btn = unsafe {
            NSButton::checkboxWithTitle_target_action(
                &NSString::from_str(title),
                Some(target),
                Some(sel!(onToggleSetting:)),
                mtm,
            )
        };
        btn.setFrame(NSRect::new(NSPoint::new(x, y), NSSize::new(260.0, 24.0)));
        btn.setState(if checked { 1 } else { 0 });
        container.addSubview(&btn);
        btn
    };

    let chk_cpu = make_chk("CPU Usage", 24.0, 404.0, cfg.menu_bar.cpu);
    let chk_gpu = make_chk("GPU Usage", 24.0, 372.0, cfg.menu_bar.gpu);
    let chk_ram = make_chk("RAM Usage", 24.0, 340.0, cfg.menu_bar.ram);
    let chk_disk = make_chk("Disk Usage", 24.0, 308.0, cfg.menu_bar.disk);
    let chk_net = make_chk("Network (Live + Per-App)", 24.0, 276.0, cfg.menu_bar.net);

    let chk_sensors = make_chk("Sensors (Temp / Fans)", 320.0, 404.0, cfg.menu_bar.sensors);
    let chk_battery = make_chk("Battery", 320.0, 372.0, cfg.menu_bar.battery);
    let chk_bluetooth = make_chk("Bluetooth Devices", 320.0, 340.0, cfg.menu_bar.bluetooth);
    let chk_clock = make_chk("Clock & World Clocks", 320.0, 308.0, cfg.menu_bar.clock);
    let chk_remote = make_chk("Remote API Indicator", 320.0, 276.0, cfg.menu_bar.remote);

    let opts_hdr = NSTextField::labelWithString(&NSString::from_str("Options"), mtm);
    opts_hdr.setFrame(NSRect::new(
        NSPoint::new(24.0, 224.0),
        NSSize::new(400.0, 22.0),
    ));
    opts_hdr.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
    container.addSubview(&opts_hdr);

    let chk_group_helpers = make_chk(
        "Group browser & app helper processes in Network Usage",
        24.0,
        188.0,
        cfg.net_group_helpers,
    );
    chk_group_helpers.setFrame(NSRect::new(
        NSPoint::new(24.0, 188.0),
        NSSize::new(480.0, 24.0),
    ));

    let chk_remote_server = make_chk(
        &format!(
            "Enable local Remote JSON server (http://127.0.0.1:{}/metrics)",
            cfg.remote_port
        ),
        24.0,
        156.0,
        cfg.remote_enabled,
    );
    chk_remote_server.setFrame(NSRect::new(
        NSPoint::new(24.0, 156.0),
        NSSize::new(560.0, 24.0),
    ));

    let note = NSTextField::labelWithString(
        &NSString::from_str(&format!(
            "Data & config stored at:\n{}",
            crate::config::app_support_dir().display()
        )),
        mtm,
    );
    note.setFrame(NSRect::new(
        NSPoint::new(24.0, 80.0),
        NSSize::new(680.0, 44.0),
    ));
    note.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(11.0, 0.0)));
    note.setTextColor(Some(&NSColor::secondaryLabelColor()));
    container.addSubview(&note);

    let quit_btn = make_button(
        mtm,
        "Quit Stats",
        NSRect::new(NSPoint::new(24.0, 26.0), NSSize::new(120.0, 32.0)),
        target,
        sel!(onQuit:),
    );
    container.addSubview(&quit_btn);

    item.setView(Some(&container));
    tab_view.addTabViewItem(&item);

    (
        chk_cpu,
        chk_gpu,
        chk_ram,
        chk_disk,
        chk_net,
        chk_sensors,
        chk_battery,
        chk_bluetooth,
        chk_clock,
        chk_remote,
        chk_group_helpers,
        chk_remote_server,
    )
}

fn make_scrollable_mono_label(
    mtm: MainThreadMarker,
    frame: NSRect,
) -> (Retained<NSScrollView>, Retained<NSTextField>) {
    let scroll = NSScrollView::initWithFrame(mtm.alloc(), frame);
    scroll.setHasVerticalScroller(true);
    scroll.setDrawsBackground(false);

    let label = NSTextField::wrappingLabelWithString(&NSString::from_str("Loading…"), mtm);
    label.setFrame(NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(frame.size.width - 20.0, 900.0),
    ));
    label.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(12.0, 0.0)));
    label.setSelectable(true);
    scroll.setDocumentView(Some(&label));
    (scroll, label)
}

fn make_button(
    mtm: MainThreadMarker,
    title: &str,
    frame: NSRect,
    target: &AppController,
    action: objc2::runtime::Sel,
) -> Retained<NSButton> {
    let btn = unsafe {
        NSButton::buttonWithTitle_target_action(
            &NSString::from_str(title),
            Some(target),
            Some(action),
            mtm,
        )
    };
    btn.setFrame(frame);
    btn.setBezelStyle(NSBezelStyle::Push);
    btn
}

fn is_checked(btn: &NSButton) -> bool {
    btn.state() == 1
}

fn set_label(label: &NSTextField, text: &str) {
    label.setStringValue(&NSString::from_str(text));
}

const MENU_SUMMARY_LINES: usize = 12;

fn create_persistent_status_menu(
    mtm: MainThreadMarker,
    item: Retained<NSStatusItem>,
    target: &AppController,
    open_sel: objc2::runtime::Sel,
    include_net_actions: bool,
) -> StatusItemHandle {
    let menu = NSMenu::initWithTitle(mtm.alloc(), &NSString::from_str("Stats"));
    let mut summary_items = Vec::with_capacity(MENU_SUMMARY_LINES);
    for _ in 0..MENU_SUMMARY_LINES {
        let mi = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                mtm.alloc(),
                &NSString::from_str(""),
                None,
                &NSString::from_str(""),
            )
        };
        mi.setEnabled(false);
        mi.setHidden(true);
        menu.addItem(&mi);
        summary_items.push(mi);
    }

    menu.addItem(&NSMenuItem::separatorItem(mtm));

    let open_mi = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc(),
            &NSString::from_str("Open Details…"),
            Some(open_sel),
            &NSString::from_str(""),
        )
    };
    unsafe { open_mi.setTarget(Some(target)) };
    menu.addItem(&open_mi);

    let dash_mi = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc(),
            &NSString::from_str("Open Dashboard…"),
            Some(sel!(openDashboard:)),
            &NSString::from_str("d"),
        )
    };
    unsafe { dash_mi.setTarget(Some(target)) };
    menu.addItem(&dash_mi);

    if include_net_actions {
        let rt_mi = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                mtm.alloc(),
                &NSString::from_str("Reset Today's Data Usage"),
                Some(sel!(onResetToday:)),
                &NSString::from_str(""),
            )
        };
        unsafe { rt_mi.setTarget(Some(target)) };
        menu.addItem(&rt_mi);

        let ra_mi = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                mtm.alloc(),
                &NSString::from_str("Reset All-Time Data Usage"),
                Some(sel!(onResetAll:)),
                &NSString::from_str(""),
            )
        };
        unsafe { ra_mi.setTarget(Some(target)) };
        menu.addItem(&ra_mi);
    }

    let settings_mi = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc(),
            &NSString::from_str("Settings…"),
            Some(sel!(openSettingsTab:)),
            &NSString::from_str(","),
        )
    };
    unsafe { settings_mi.setTarget(Some(target)) };
    menu.addItem(&settings_mi);

    menu.addItem(&NSMenuItem::separatorItem(mtm));

    let quit_mi = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc(),
            &NSString::from_str("Quit Stats"),
            Some(sel!(onQuit:)),
            &NSString::from_str("q"),
        )
    };
    unsafe { quit_mi.setTarget(Some(target)) };
    menu.addItem(&quit_mi);

    item.setMenu(Some(&menu));
    let _ = Bool::YES;
    StatusItemHandle {
        item,
        summary_items,
    }
}

fn update_status_item(
    mtm: MainThreadMarker,
    handle: &StatusItemHandle,
    visible: bool,
    title: &str,
    summary_text: &str,
) {
    if handle.item.isVisible() != visible {
        handle.item.setVisible(visible);
    }
    if !visible {
        return;
    }
    if let Some(btn) = handle.item.button(mtm) {
        btn.setTitle(&NSString::from_str(title));
        btn.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(
            12.0, 0.0,
        )));
    }

    let lines: Vec<&str> = summary_text.lines().collect();
    for (idx, mi) in handle.summary_items.iter().enumerate() {
        if let Some(line) = lines.get(idx) {
            mi.setTitle(&NSString::from_str(line));
            mi.setHidden(false);
        } else {
            mi.setHidden(true);
        }
    }
}

fn overview_text(s: &TelemetrySnapshot) -> String {
    let bat_line = if s.battery.present {
        format!(
            "Battery:   {:.0}% ({})  [{}]",
            s.battery.level_pct,
            s.battery.state,
            format_bar(s.battery.level_pct / 100.0, 20)
        )
    } else {
        "Battery:   AC Power (no battery)".to_string()
    };

    let net_today = s.net.today_total_in.saturating_add(s.net.today_total_out);
    let net_all = s
        .net
        .cumulative_total_in
        .saturating_add(s.net.cumulative_total_out);

    let mut out = format!(
        "STATS OVERVIEW — {}\n\
         ======================================================================\n\
         CPU:       {:5.1}%  [{}]  ({} cores)\n\
         GPU:       {:5.1}%  [{}]  ({})\n\
         RAM:       {:5.1}%  [{}]  ({} / {})\n\
         Disk:      {:5.1}%  [{}]  ({} free)\n\
         {}\n\
         Network:   ↓ {}  ↑ {}   ({} / {})\n\
                    Today Total: {}   |   All-Time Total: {}\n\
         Sensors:   Max Temp {}   |   Thermal: {}\n\
         Bluetooth: {} connected ({})\n\
         Clock:     {}   |   {}\n\
         Remote:    {}\n\n\
         TOP APPS BY CUMULATIVE DATA USAGE\n\
         ----------------------------------------------------------------------\n",
        s.timestamp,
        s.cpu.total_pct,
        format_bar(s.cpu.total_pct / 100.0, 20),
        s.cpu.logical_cores,
        s.gpu.utilization_pct,
        format_bar(s.gpu.utilization_pct / 100.0, 20),
        s.gpu.name,
        s.ram.used_pct,
        format_bar(s.ram.used_pct / 100.0, 20),
        format_bytes(s.ram.used_bytes),
        format_bytes(s.ram.total_bytes),
        s.disk.primary_used_pct,
        format_bar(s.disk.primary_used_pct / 100.0, 20),
        format_bytes(s.disk.primary_free_bytes),
        bat_line,
        format_speed(s.net.download_bps),
        format_speed(s.net.upload_bps),
        s.net.interface,
        s.net.local_ip,
        format_bytes(net_today),
        format_bytes(net_all),
        s.sensors
            .max_temp_c
            .map(|t| format!("{:.0}°C", t))
            .unwrap_or_else(|| "N/A".to_string()),
        s.sensors.thermal_state,
        s.bluetooth.connected_count,
        if s.bluetooth.powered_on { "On" } else { "Off" },
        s.clock.local_time,
        s.clock.local_date,
        if s.remote.running {
            s.remote.bind_addr.clone()
        } else {
            "Disabled".to_string()
        }
    );

    for app in s.net.apps.iter().take(6) {
        out.push_str(&format!(
            "  {:<26}  Today: {:>10}   All-Time: {:>10}\n",
            truncate(&app.app_name, 26),
            format_bytes(app.today_total()),
            format_bytes(app.cumulative_total()),
        ));
    }
    out
}

fn cpu_summary(s: &TelemetrySnapshot) -> String {
    let mut out = format!(
        "CPU — {}\n\
         Total: {:.1}%   User: {:.1}%   System: {:.1}%   Idle: {:.1}%\n\
         Cores: {} physical / {} logical\n\
         Load Avg: {:.2} / {:.2} / {:.2}   Uptime: {}\n\n\
         Top Processes:\n",
        s.cpu.model,
        s.cpu.total_pct,
        s.cpu.user_pct,
        s.cpu.system_pct,
        s.cpu.idle_pct,
        s.cpu.physical_cores,
        s.cpu.logical_cores,
        s.cpu.load_avg[0],
        s.cpu.load_avg[1],
        s.cpu.load_avg[2],
        format_duration(s.cpu.uptime_secs),
    );
    for p in &s.cpu.top_processes {
        out.push_str(&format!("  {:<28} {:6.1}%  (pid {})\n", truncate(&p.name, 28), p.usage_pct, p.pid));
    }
    out
}

fn gpu_summary(s: &TelemetrySnapshot) -> String {
    format!(
        "GPU — {}\n\
         Vendor: {}\n\
         Device Utilization:   {:5.1}%  [{}]\n\
         Renderer Utilization: {:5.1}%\n\
         Tiler Utilization:    {:5.1}%\n\
         In-Use Memory:        {}\n\
         Allocated Memory:     {}\n\
         Cores:                {}\n\
         Temperature:          {}\n",
        s.gpu.name,
        s.gpu.vendor,
        s.gpu.utilization_pct,
        format_bar(s.gpu.utilization_pct / 100.0, 22),
        s.gpu.renderer_pct,
        s.gpu.tiler_pct,
        format_bytes(s.gpu.in_use_bytes),
        format_bytes(s.gpu.allocated_bytes),
        s.gpu
            .cores
            .map(|c| c.to_string())
            .unwrap_or_else(|| "N/A".to_string()),
        s.gpu
            .temperature_c
            .map(|t| format!("{:.0}°C", t))
            .unwrap_or_else(|| "N/A".to_string()),
    )
}

fn ram_summary(s: &TelemetrySnapshot) -> String {
    let mut out = format!(
        "RAM — {:.1}% used ({} / {})\n\
         Pressure: {}\n\
         App Memory:  {}\n\
         Wired:       {}\n\
         Compressed:  {}\n\
         Cached:      {}\n\
         Free:        {}\n\
         Swap Used:   {} / {}\n\n\
         Top Memory Processes:\n",
        s.ram.used_pct,
        format_bytes(s.ram.used_bytes),
        format_bytes(s.ram.total_bytes),
        s.ram.pressure_level,
        format_bytes(s.ram.app_bytes),
        format_bytes(s.ram.wired_bytes),
        format_bytes(s.ram.compressed_bytes),
        format_bytes(s.ram.cached_bytes),
        format_bytes(s.ram.free_bytes),
        format_bytes(s.ram.swap_used_bytes),
        format_bytes(s.ram.swap_total_bytes),
    );
    for p in &s.ram.top_processes {
        out.push_str(&format!(
            "  {:<28} {:>10}  (pid {})\n",
            truncate(&p.name, 28),
            format_bytes(p.bytes),
            p.pid
        ));
    }
    out
}

fn disk_summary(s: &TelemetrySnapshot) -> String {
    let mut out = format!(
        "DISK — Throughput: Read {}  |  Write {}\n\nVolumes:\n",
        format_speed(s.disk.read_bps),
        format_speed(s.disk.write_bps),
    );
    for v in &s.disk.volumes {
        out.push_str(&format!(
            "  {} ({})\n    {} / {} ({:.1}% used, {} free)  [{}]\n",
            v.name,
            v.mount_point,
            format_bytes(v.used_bytes),
            format_bytes(v.total_bytes),
            v.used_pct,
            format_bytes(v.free_bytes),
            format_bar(v.used_pct / 100.0, 20),
        ));
    }
    out
}

fn net_menu_summary(s: &TelemetrySnapshot) -> String {
    let today_tot = s.net.today_total_in.saturating_add(s.net.today_total_out);
    let cum_tot = s
        .net
        .cumulative_total_in
        .saturating_add(s.net.cumulative_total_out);
    let mut out = format!(
        "Net ({}) — {}\n\
         Live:  ↓ {}  ↑ {}\n\
         Today: {} (↓ {} ↑ {})\n\
         Total: {} (↓ {} ↑ {})\n\
         Top Apps (Today / All-Time):\n",
        s.net.interface,
        s.net.local_ip,
        format_speed(s.net.download_bps),
        format_speed(s.net.upload_bps),
        format_bytes(today_tot),
        format_bytes(s.net.today_total_in),
        format_bytes(s.net.today_total_out),
        format_bytes(cum_tot),
        format_bytes(s.net.cumulative_total_in),
        format_bytes(s.net.cumulative_total_out),
    );
    for app in s.net.apps.iter().take(6) {
        out.push_str(&format!(
            "  {} — {} / {}\n",
            truncate(&app.app_name, 18),
            format_bytes(app.today_total()),
            format_bytes(app.cumulative_total()),
        ));
    }
    out
}

fn net_tab_text(s: &TelemetrySnapshot, mode: NetViewMode, date_idx: usize) -> String {
    let today_tot = s.net.today_total_in.saturating_add(s.net.today_total_out);
    let cum_tot = s
        .net
        .cumulative_total_in
        .saturating_add(s.net.cumulative_total_out);

    let mode_label = match mode {
        NetViewMode::AllTime => "ALL-TIME CUMULATIVE",
        NetViewMode::Today => "TODAY",
        NetViewMode::Live => "LIVE RATE",
        NetViewMode::DailyHistory => "DAILY HISTORY",
    };

    let mut out = format!(
        "NETWORK — {}  |  Interface: {}  |  IP: {}\n\
         Live Speed:    ↓ {:<12} ↑ {:<12}\n\
         Today Total:   {:<12} (↓ {}  ↑ {})\n\
         All-Time:      {:<12} (↓ {}  ↑ {})   [since {}]\n\
         ================================================================================\n\
         {:<24} {:<6} {:>11} {:>11} {:>11} {:>11}\n\
         --------------------------------------------------------------------------------\n",
        mode_label,
        s.net.interface,
        s.net.local_ip,
        format_speed(s.net.download_bps),
        format_speed(s.net.upload_bps),
        format_bytes(today_tot),
        format_bytes(s.net.today_total_in),
        format_bytes(s.net.today_total_out),
        format_bytes(cum_tot),
        format_bytes(s.net.cumulative_total_in),
        format_bytes(s.net.cumulative_total_out),
        s.net.reset_at,
        "Application",
        "State",
        "Download",
        "Upload",
        "Total",
        if mode == NetViewMode::Live { "All-Time" } else { "Live Rate" },
    );

    let mut rows = match mode {
        NetViewMode::DailyHistory => {
            let date = s
                .net
                .available_dates
                .get(date_idx)
                .cloned()
                .unwrap_or_else(|| s.net.today_date.clone());
            s.net
                .daily_by_date
                .get(&date)
                .cloned()
                .unwrap_or_default()
        }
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

    if rows.is_empty() {
        out.push_str("  No network usage recorded for this view yet.\n");
    }

    for app in rows.iter().take(40) {
        let state = if app.is_running { "RUN" } else { "idle" };
        match mode {
            NetViewMode::AllTime => {
                out.push_str(&format!(
                    " {:<24} {:<6} {:>11} {:>11} {:>11} {:>11}\n",
                    truncate(&app.app_name, 24),
                    state,
                    format_bytes(app.cumulative_in),
                    format_bytes(app.cumulative_out),
                    format_bytes(app.cumulative_total()),
                    format_speed(app.live_total_bps()),
                ));
            }
            NetViewMode::Today | NetViewMode::DailyHistory => {
                out.push_str(&format!(
                    " {:<24} {:<6} {:>11} {:>11} {:>11} {:>11}\n",
                    truncate(&app.app_name, 24),
                    state,
                    format_bytes(app.today_in),
                    format_bytes(app.today_out),
                    format_bytes(app.today_total()),
                    format_speed(app.live_total_bps()),
                ));
            }
            NetViewMode::Live => {
                out.push_str(&format!(
                    " {:<24} {:<6} {:>11} {:>11} {:>11} {:>11}\n",
                    truncate(&app.app_name, 24),
                    state,
                    format_speed(app.download_bps),
                    format_speed(app.upload_bps),
                    format_speed(app.live_total_bps()),
                    format_bytes(app.cumulative_total()),
                ));
            }
        }
    }

    out
}

fn sensors_summary(s: &TelemetrySnapshot) -> String {
    let mut out = format!("SENSORS — Thermal State: {}\n\n", s.sensors.thermal_state);
    if s.sensors.readings.is_empty() {
        out.push_str("  No SMC/thermal sensors exposed on this hardware.\n");
    } else {
        for r in &s.sensors.readings {
            out.push_str(&format!("  {:<26} {:>7.1} {}  ({})\n", r.name, r.value, r.unit, r.category));
        }
    }
    out
}

fn battery_summary(s: &TelemetrySnapshot) -> String {
    if !s.battery.present {
        return "BATTERY — No battery detected (AC / Desktop Mac).\n".to_string();
    }
    let time_str = s
        .battery
        .time_remaining_mins
        .map(|m| format_duration(m * 60))
        .unwrap_or_else(|| "Calculating…".to_string());
    format!(
        "BATTERY — {:.0}% ({})\n\
         Power Source:   {}\n\
         Time Remaining: {}\n\
         Health:         {}\n\
         Cycle Count:    {}\n\
         Temperature:    {}\n\
         Power Draw:     {}\n\
         Voltage:        {}\n\
         Capacity:       {} / {} mAh\n",
        s.battery.level_pct,
        s.battery.state,
        if s.battery.on_ac_power { "AC Adapter" } else { "Battery" },
        time_str,
        s.battery
            .health_pct
            .map(|h| format!("{:.1}%", h))
            .unwrap_or_else(|| "N/A".to_string()),
        s.battery
            .cycle_count
            .map(|c| c.to_string())
            .unwrap_or_else(|| "N/A".to_string()),
        s.battery
            .temperature_c
            .map(|t| format!("{:.1}°C", t))
            .unwrap_or_else(|| "N/A".to_string()),
        s.battery
            .wattage_w
            .map(|w| format!("{:.1} W", w))
            .unwrap_or_else(|| "N/A".to_string()),
        s.battery
            .voltage_v
            .map(|v| format!("{:.2} V", v))
            .unwrap_or_else(|| "N/A".to_string()),
        s.battery
            .max_capacity
            .map(|v| v.to_string())
            .unwrap_or_else(|| "?".to_string()),
        s.battery
            .design_capacity
            .map(|v| v.to_string())
            .unwrap_or_else(|| "?".to_string()),
    )
}

fn bluetooth_summary(s: &TelemetrySnapshot) -> String {
    let mut out = format!(
        "BLUETOOTH — Power: {}  |  Connected: {}\n\n",
        if s.bluetooth.powered_on { "On" } else { "Off" },
        s.bluetooth.connected_count
    );
    if s.bluetooth.devices.is_empty() {
        out.push_str("  No paired Bluetooth devices reported.\n");
    } else {
        for d in &s.bluetooth.devices {
            let status = if d.connected { "Connected" } else { "Paired" };
            let bat = d
                .battery_pct
                .map(|b| format!("{}%", b))
                .unwrap_or_else(|| "-".to_string());
            out.push_str(&format!(
                "  {:<26} {:<10} Battery: {:>4}  ({})\n",
                truncate(&d.name, 26),
                status,
                bat,
                d.device_type
            ));
        }
    }
    out
}

fn clock_summary(s: &TelemetrySnapshot) -> String {
    let mut out = format!(
        "CLOCK — Local: {}  ({})\nUTC:   {}\n\nWorld Clocks:\n",
        s.clock.local_time, s.clock.local_date, s.clock.utc_time
    );
    for wc in &s.clock.world_clocks {
        out.push_str(&format!(
            "  {:<16} {}   {}   ({})\n",
            wc.label, wc.time, wc.date, wc.offset_label
        ));
    }
    out
}

fn remote_summary(s: &TelemetrySnapshot) -> String {
    let mut out = format!(
        "REMOTE JSON TELEMETRY API\n\
         Status:   {}\n\
         Endpoint: {}\n",
        if s.remote.running { "Running" } else { "Stopped" },
        s.remote.bind_addr,
    );
    if let Some(err) = &s.remote.last_error {
        out.push_str(&format!("Error:    {}\n", err));
    }
    out.push_str(
        "\nEnable in the Settings tab to serve live JSON snapshots of all 10 modules\n\
         (including per-app cumulative and daily network usage) on localhost.\n",
    );
    out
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
