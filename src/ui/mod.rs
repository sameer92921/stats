//! Streamlined native macOS AppKit UI: clean menu bar items + 5-page dashboard.

mod canvas;

use crate::config::AppConfig;
use crate::format::{format_bytes, format_duration, format_speed, format_speed_short};
use crate::modules::{TelemetryCollector, TelemetrySnapshot};
use canvas::{CanvasState, NetViewMode, Page, StatsCanvasView};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameDarkAqua, NSApplication,
    NSApplicationActivationPolicy, NSBackingStoreType, NSBezelStyle, NSButton, NSColor, NSFont,
    NSMenu, NSMenuItem, NSSegmentedControl, NSStatusBar, NSStatusItem, NSTextField,
    NSVariableStatusItemLength, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, NSTimer};
use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

enum ControlMsg {
    ResetToday,
    ResetAll,
    ReloadConfig(AppConfig),
}

struct SharedState {
    latest: TelemetrySnapshot,
    config: AppConfig,
    page: Page,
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
    battery_item: StatusItemHandle,

    window: Retained<NSWindow>,
    canvas: Retained<StatsCanvasView>,
    nav_buttons: Vec<(Page, Retained<NSButton>)>,

    net_toolbar: Retained<NSView>,
    net_mode_seg: Retained<NSSegmentedControl>,

    settings_panel: Retained<NSView>,
    chk_cpu: Retained<NSButton>,
    chk_gpu: Retained<NSButton>,
    chk_ram: Retained<NSButton>,
    chk_disk: Retained<NSButton>,
    chk_net: Retained<NSButton>,
    chk_battery: Retained<NSButton>,
    chk_group_helpers: Retained<NSButton>,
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

        #[unsafe(method(openOverview:))]
        fn open_overview(&self, _sender: *mut AnyObject) {
            self.show_page(Page::Overview);
        }
        #[unsafe(method(openNet:))]
        fn open_net(&self, _sender: *mut AnyObject) {
            self.show_page(Page::Net);
        }
        #[unsafe(method(openCpuRam:))]
        fn open_cpu_ram(&self, _sender: *mut AnyObject) {
            self.show_page(Page::CpuRam);
        }
        #[unsafe(method(openPowerDisk:))]
        fn open_power_disk(&self, _sender: *mut AnyObject) {
            self.show_page(Page::PowerDisk);
        }
        #[unsafe(method(openSettings:))]
        fn open_settings(&self, _sender: *mut AnyObject) {
            self.show_page(Page::Settings);
        }

        #[unsafe(method(onNetModeChanged:))]
        fn on_net_mode_changed(&self, _sender: *mut AnyObject) {
            let seg = self
                .ivars()
                .handles
                .borrow()
                .as_ref()
                .map(|x| x.net_mode_seg.selectedSegment());
            if let Some(idx) = seg {
                self.ivars().state.borrow_mut().net_mode = match idx {
                    0 => NetViewMode::Today,
                    1 => NetViewMode::AllTime,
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
                h.net_mode_seg.setSelectedSegment(2);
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
                h.net_mode_seg.setSelectedSegment(2);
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
                cfg.menu_bar.battery = is_checked(&h.chk_battery);
                cfg.net_group_helpers = is_checked(&h.chk_group_helpers);
                cfg.save();
                cfg
            };
            let _ = self
                .ivars()
                .state
                .borrow()
                .tx
                .send(ControlMsg::ReloadConfig(new_cfg.clone()));
            self.ivars().state.borrow_mut().config = new_cfg;
            self.refresh_ui();
        }

        #[unsafe(method(onQuit:))]
        fn on_quit(&self, _sender: *mut AnyObject) {
            let mtm = MainThreadMarker::from(self);
            NSApplication::sharedApplication(mtm).terminate(None);
        }
    }
);

impl AppController {
    fn show_page(&self, page: Page) {
        self.ivars().state.borrow_mut().page = page;
        let mtm = MainThreadMarker::from(self);
        if let Some(h) = self.ivars().handles.borrow().as_ref() {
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

        update_status_item(
            mtm,
            &h.cpu_item,
            cfg.menu_bar.cpu,
            &format!("CPU {:.0}%", snap.cpu.total_pct),
            &cpu_menu(snap),
        );
        update_status_item(
            mtm,
            &h.gpu_item,
            cfg.menu_bar.gpu,
            &format!("GPU {:.0}%", snap.gpu.utilization_pct),
            &format!("GPU: {:.1}% ({})", snap.gpu.utilization_pct, snap.gpu.name),
        );
        update_status_item(
            mtm,
            &h.ram_item,
            cfg.menu_bar.ram,
            &format!("RAM {:.0}%", snap.ram.used_pct),
            &ram_menu(snap),
        );
        update_status_item(
            mtm,
            &h.disk_item,
            cfg.menu_bar.disk,
            &format!("SSD {:.0}%", snap.disk.primary_used_pct),
            &format!(
                "Disk: {:.1}% used\n{} free",
                snap.disk.primary_used_pct,
                format_bytes(snap.disk.primary_free_bytes)
            ),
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
            &net_menu(snap),
        );
        let bat_str = if snap.battery.present {
            format!(
                "{}{:.0}%",
                if snap.battery.is_charging { "⚡" } else { "" },
                snap.battery.level_pct
            )
        } else {
            "AC".to_string()
        };
        update_status_item(
            mtm,
            &h.battery_item,
            cfg.menu_bar.battery,
            &bat_str,
            &format!(
                "Battery: {} ({})",
                bat_str,
                if snap.battery.present {
                    &snap.battery.state
                } else {
                    "AC"
                }
            ),
        );

        if h.window.isVisible() {
            h.net_toolbar.setHidden(st.page != Page::Net);
            h.settings_panel.setHidden(st.page != Page::Settings);

            for (p, btn) in &h.nav_buttons {
                let active = *p == st.page;
                btn.setState(if active { 1 } else { 0 });
                let tint = if active {
                    NSColor::colorWithSRGBRed_green_blue_alpha(0.32, 0.63, 1.0, 1.0)
                } else {
                    NSColor::colorWithSRGBRed_green_blue_alpha(0.82, 0.85, 0.90, 1.0)
                };
                btn.setContentTintColor(Some(&tint));
            }
            h.canvas
                .update(st.page, snap.clone(), st.net_mode, st.selected_date_idx);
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

    let mut collector = TelemetryCollector::new(&initial_config);
    let first_snap = collector.collect(&initial_config);

    thread::spawn(move || loop {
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
    });

    let controller = mtm.alloc::<AppController>().set_ivars(AppControllerIvars {
        state: RefCell::new(SharedState {
            latest: first_snap,
            config: initial_config.clone(),
            page: Page::Overview,
            net_mode: NetViewMode::Today,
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
    controller.show_page(Page::Overview);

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

    let cpu_item = make_item(sel!(openCpuRam:), false);
    let gpu_item = make_item(sel!(openCpuRam:), false);
    let ram_item = make_item(sel!(openCpuRam:), false);
    let disk_item = make_item(sel!(openPowerDisk:), false);
    let net_item = make_item(sel!(openNet:), true);
    let battery_item = make_item(sel!(openPowerDisk:), false);

    let win_w = 880.0;
    let win_h = 560.0;
    let sidebar_w = 164.0;

    let style = NSWindowStyleMask::Titled
        | NSWindowStyleMask::Closable
        | NSWindowStyleMask::Miniaturizable;
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            mtm.alloc(),
            NSRect::new(NSPoint::new(200.0, 200.0), NSSize::new(win_w, win_h)),
            style,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    window.setTitle(&NSString::from_str("Stats"));
    unsafe {
        window.setReleasedWhenClosed(false);
        if let Some(dark) = NSAppearance::appearanceNamed(NSAppearanceNameDarkAqua) {
            window.setAppearance(Some(&dark));
        }
    }
    window.setBackgroundColor(Some(&NSColor::colorWithSRGBRed_green_blue_alpha(
        0.068, 0.072, 0.092, 1.0,
    )));

    let content = window.contentView().expect("window contentView");

    // Clean 5-item left sidebar
    let sidebar = NSView::initWithFrame(
        mtm.alloc(),
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(sidebar_w, win_h)),
    );
    let brand = NSTextField::labelWithString(&NSString::from_str("◉  Stats"), mtm);
    brand.setFrame(NSRect::new(
        NSPoint::new(18.0, win_h - 46.0),
        NSSize::new(130.0, 26.0),
    ));
    brand.setFont(Some(&NSFont::boldSystemFontOfSize(16.0)));
    sidebar.addSubview(&brand);

    let nav_defs: [(Page, &str, objc2::runtime::Sel); 5] = [
        (Page::Overview, "  Overview", sel!(openOverview:)),
        (Page::Net, "  Data Usage", sel!(openNet:)),
        (Page::CpuRam, "  CPU & RAM", sel!(openCpuRam:)),
        (Page::PowerDisk, "  Battery & Disk", sel!(openPowerDisk:)),
        (Page::Settings, "  Settings", sel!(openSettings:)),
    ];

    let mut nav_buttons = Vec::with_capacity(nav_defs.len());
    for (i, (page, title, action)) in nav_defs.iter().enumerate() {
        let y = win_h - 94.0 - (i as f64) * 38.0;
        let btn = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(title),
                Some(target),
                Some(*action),
                mtm,
            )
        };
        btn.setFrame(NSRect::new(
            NSPoint::new(10.0, y),
            NSSize::new(sidebar_w - 20.0, 30.0),
        ));
        btn.setBezelStyle(NSBezelStyle::AccessoryBarAction);
        btn.setAlignment(objc2_app_kit::NSTextAlignment::Left);
        btn.setFont(Some(&NSFont::systemFontOfSize(13.0)));
        sidebar.addSubview(&btn);
        nav_buttons.push((*page, btn));
    }
    content.addSubview(&sidebar);

    let content_w = win_w - sidebar_w;
    let initial_snap = target.ivars().state.borrow().latest.clone();
    let canvas = StatsCanvasView::new(
        mtm,
        NSRect::new(NSPoint::new(sidebar_w, 0.0), NSSize::new(content_w, win_h)),
        CanvasState {
            page: Page::Overview,
            snap: initial_snap,
            net_mode: NetViewMode::Today,
            selected_date_idx: 0,
        },
    );
    content.addSubview(&canvas);

    // Data Usage Toolbar Overlay
    let net_toolbar = NSView::initWithFrame(
        mtm.alloc(),
        NSRect::new(
            NSPoint::new(sidebar_w, win_h - 108.0),
            NSSize::new(content_w, 34.0),
        ),
    );
    let seg = NSSegmentedControl::initWithFrame(
        mtm.alloc(),
        NSRect::new(NSPoint::new(22.0, 3.0), NSSize::new(260.0, 28.0)),
    );
    seg.setSegmentCount(3);
    seg.setLabel_forSegment(&NSString::from_str("Today"), 0);
    seg.setLabel_forSegment(&NSString::from_str("All Time"), 1);
    seg.setLabel_forSegment(&NSString::from_str("Daily"), 2);
    seg.setSelectedSegment(0);
    unsafe {
        seg.setTarget(Some(target));
        seg.setAction(Some(sel!(onNetModeChanged:)));
    }
    net_toolbar.addSubview(&seg);

    net_toolbar.addSubview(&make_btn(
        mtm,
        "◀",
        NSRect::new(NSPoint::new(294.0, 3.0), NSSize::new(36.0, 28.0)),
        target,
        sel!(onPrevDate:),
    ));
    net_toolbar.addSubview(&make_btn(
        mtm,
        "▶",
        NSRect::new(NSPoint::new(334.0, 3.0), NSSize::new(36.0, 28.0)),
        target,
        sel!(onNextDate:),
    ));
    net_toolbar.addSubview(&make_btn(
        mtm,
        "Reset Today",
        NSRect::new(NSPoint::new(content_w - 224.0, 3.0), NSSize::new(98.0, 28.0)),
        target,
        sel!(onResetToday:),
    ));
    net_toolbar.addSubview(&make_btn(
        mtm,
        "Reset All",
        NSRect::new(NSPoint::new(content_w - 118.0, 3.0), NSSize::new(96.0, 28.0)),
        target,
        sel!(onResetAll:),
    ));
    net_toolbar.setHidden(true);
    content.addSubview(&net_toolbar);

    // Simple Settings Panel
    let settings_panel = NSView::initWithFrame(
        mtm.alloc(),
        NSRect::new(NSPoint::new(sidebar_w, 0.0), NSSize::new(content_w, win_h - 74.0)),
    );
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
        settings_panel.addSubview(&btn);
        btn
    };

    let lbl = NSTextField::labelWithString(&NSString::from_str("Show in Menu Bar"), mtm);
    lbl.setFrame(NSRect::new(NSPoint::new(24.0, win_h - 112.0), NSSize::new(240.0, 20.0)));
    lbl.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
    settings_panel.addSubview(&lbl);

    let chk_cpu = make_chk("CPU %", 24.0, win_h - 148.0, cfg.menu_bar.cpu);
    let chk_ram = make_chk("RAM %", 24.0, win_h - 180.0, cfg.menu_bar.ram);
    let chk_net = make_chk("Network Speed (↓ ↑)", 24.0, win_h - 212.0, cfg.menu_bar.net);
    let chk_battery = make_chk("Battery %", 260.0, win_h - 148.0, cfg.menu_bar.battery);
    let chk_disk = make_chk("Disk %", 260.0, win_h - 180.0, cfg.menu_bar.disk);
    let chk_gpu = make_chk("GPU %", 260.0, win_h - 212.0, cfg.menu_bar.gpu);

    let opt_lbl = NSTextField::labelWithString(&NSString::from_str("Data Tracking"), mtm);
    opt_lbl.setFrame(NSRect::new(NSPoint::new(24.0, win_h - 266.0), NSSize::new(240.0, 20.0)));
    opt_lbl.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
    settings_panel.addSubview(&opt_lbl);

    let chk_group_helpers = make_chk(
        "Group browser & app helper processes together",
        24.0,
        win_h - 302.0,
        cfg.net_group_helpers,
    );
    chk_group_helpers.setFrame(NSRect::new(NSPoint::new(24.0, win_h - 302.0), NSSize::new(420.0, 24.0)));

    settings_panel.addSubview(&make_btn(
        mtm,
        "Quit Stats",
        NSRect::new(NSPoint::new(24.0, 32.0), NSSize::new(112.0, 30.0)),
        target,
        sel!(onQuit:),
    ));
    settings_panel.setHidden(true);
    content.addSubview(&settings_panel);

    UiHandles {
        cpu_item,
        gpu_item,
        ram_item,
        disk_item,
        net_item,
        battery_item,
        window,
        canvas,
        nav_buttons,
        net_toolbar,
        net_mode_seg: seg,
        settings_panel,
        chk_cpu,
        chk_gpu,
        chk_ram,
        chk_disk,
        chk_net,
        chk_battery,
        chk_group_helpers,
    }
}

fn make_btn(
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

const MENU_SUMMARY_LINES: usize = 8;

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
            &NSString::from_str("Open Stats…"),
            Some(open_sel),
            &NSString::from_str("o"),
        )
    };
    unsafe { open_mi.setTarget(Some(target)) };
    menu.addItem(&open_mi);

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
    }

    let settings_mi = unsafe {
        NSMenuItem::initWithTitle_action_keyEquivalent(
            mtm.alloc(),
            &NSString::from_str("Settings…"),
            Some(sel!(openSettings:)),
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
        btn.setFont(Some(&NSFont::monospacedDigitSystemFontOfSize_weight(12.0, 0.0)));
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

fn cpu_menu(s: &TelemetrySnapshot) -> String {
    format!(
        "CPU: {:.1}%  ({} cores)\nUptime: {}",
        s.cpu.total_pct,
        s.cpu.logical_cores,
        format_duration(s.cpu.uptime_secs),
    )
}

fn ram_menu(s: &TelemetrySnapshot) -> String {
    format!(
        "RAM: {:.1}% ({} / {})\nPressure: {}",
        s.ram.used_pct,
        format_bytes(s.ram.used_bytes),
        format_bytes(s.ram.total_bytes),
        s.ram.pressure_level,
    )
}

fn net_menu(s: &TelemetrySnapshot) -> String {
    let today_tot = s.net.today_total_in.saturating_add(s.net.today_total_out);
    let cum_tot = s
        .net
        .cumulative_total_in
        .saturating_add(s.net.cumulative_total_out);
    let mut out = format!(
        "Live: ↓ {}  ↑ {}\nToday: {}  •  All: {}",
        format_speed(s.net.download_bps),
        format_speed(s.net.upload_bps),
        format_bytes(today_tot),
        format_bytes(cum_tot),
    );
    let mut list = s.net.apps.clone();
    list.sort_by(|a, b| b.today_total().cmp(&a.today_total()));
    for app in list.iter().take(4) {
        out.push_str(&format!(
            "\n{} — {}",
            app.app_name,
            format_bytes(app.today_total())
        ));
    }
    out
}
