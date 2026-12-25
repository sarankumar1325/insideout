//! The island around the camera notch: a non-activating panel above the menu bar.
use crate::types::NotchGeometry;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{define_class, msg_send, sel, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplicationDidChangeScreenParametersNotification, NSColor, NSEvent, NSEventMask, NSEventType, NSMainMenuWindowLevel, NSPanel, NSScreen, NSTrackingArea,
    NSTrackingAreaOptions, NSWindow, NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObject, NSPoint, NSRect, NSSize};
use std::cell::{Cell, RefCell};
use std::ptr::NonNull;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

const NO_NOTCH: (f64, f64) = (190.0, 6.0);
const ESCAPE: u16 = 53;

define_class!(
    // SAFETY: NSPanel allows subclassing; no instance variables are added, so an
    // existing NSWindow can safely take this class.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "InsideoutNotchPanel"]
    struct Panel;

    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            false
        }

        // AppKit would otherwise push the panel below the menu bar
        #[unsafe(method(constrainFrameRect:toScreen:))]
        fn constrain(&self, rect: NSRect, _screen: Option<&NSScreen>) -> NSRect {
            rect
        }
    }
);

struct HoverIvars {
    app: AppHandle,
    inside: Cell<bool>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "InsideoutHoverOwner"]
    #[ivars = HoverIvars]
    struct Hover;

    impl Hover {
        #[unsafe(method(mouseEntered:))]
        fn entered(&self, _event: &NSEvent) {
            self.set(true);
        }

        #[unsafe(method(mouseExited:))]
        fn exited(&self, _event: &NSEvent) {
            self.set(false);
        }
    }
);

impl Hover {
    fn set(&self, inside: bool) {
        if self.ivars().inside.replace(inside) != inside {
            let _ = self.ivars().app.emit("notch:hover", inside);
        }
    }
}

struct Island {
    window: Retained<NSWindow>,
    hover: Retained<Hover>,
    size: (f64, f64),
    state: String,
    monitors: Vec<Retained<AnyObject>>,
}

thread_local! {
    static ISLAND: RefCell<Option<Island>> = const { RefCell::new(None) };
}

struct Spot {
    geometry: NotchGeometry,
    center_x: f64,
    top: f64,
}

fn spot(mtm: MainThreadMarker) -> Option<Spot> {
    for screen in NSScreen::screens(mtm) {
        let inset = screen.safeAreaInsets().top;
        if inset <= 0.0 {
            continue;
        }
        let (left, right) = (screen.auxiliaryTopLeftArea(), screen.auxiliaryTopRightArea());
        let start = left.origin.x + left.size.width;
        let width = right.origin.x - start;
        if width > 0.0 {
            let frame = screen.frame();
            return Some(Spot {
                geometry: NotchGeometry { has_notch: true, width, height: inset },
                center_x: start + width / 2.0,
                top: frame.origin.y + frame.size.height,
            });
        }
    }
    // the screen with the menu bar is the first one
    let frame = NSScreen::screens(mtm).firstObject()?.frame();
    Some(Spot {
        geometry: NotchGeometry { has_notch: false, width: NO_NOTCH.0, height: NO_NOTCH.1 },
        center_x: frame.origin.x + frame.size.width / 2.0,
        top: frame.origin.y + frame.size.height,
    })
}

pub fn geometry(mtm: MainThreadMarker) -> NotchGeometry {
    spot(mtm).map_or(NotchGeometry { has_notch: false, width: NO_NOTCH.0, height: NO_NOTCH.1 }, |s| s.geometry)
}

fn place(island: &Island, mtm: MainThreadMarker) {
    let Some(s) = spot(mtm) else { return };
    let (w, h) = island.size;
    let rect = NSRect::new(NSPoint::new((s.center_x - w / 2.0).round(), s.top - h), NSSize::new(w, h));
    island.window.setFrame_display(rect, true);
}

/// A resize does not always produce enter and exit events, so compare with the pointer.
fn sync_hover(island: &Island) {
    let p = NSEvent::mouseLocation();
    let f = island.window.frame();
    let inside = p.x >= f.origin.x && p.x <= f.origin.x + f.size.width && p.y >= f.origin.y && p.y <= f.origin.y + f.size.height;
    island.hover.set(inside);
}

fn remove_monitors(island: &mut Island) {
    for m in island.monitors.drain(..) {
        // SAFETY: each object came from an addMonitor call and is removed once.
        unsafe { NSEvent::removeMonitor(&m) };
    }
}

fn install_monitors(island: &mut Island, app: &AppHandle) {
    let mouse = NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
    let handle = app.clone();
    // clicks that go to other apps
    let global = RcBlock::new(move |_: NonNull<NSEvent>| {
        let _ = handle.emit("notch:dismiss", ());
    });
    island.monitors.extend(NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mouse, &global));
    // clicks in our own other windows, and Escape while the panel has the keyboard
    let handle = app.clone();
    let panel = island.window.windowNumber();
    let local = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit passes a live event.
        let e = unsafe { event.as_ref() };
        let outside = e.r#type() != NSEventType::KeyDown && e.windowNumber() != panel;
        let escape = e.r#type() == NSEventType::KeyDown && e.windowNumber() == panel && e.keyCode() == ESCAPE;
        if outside || escape {
            let _ = handle.emit("notch:dismiss", ());
        }
        event.as_ptr()
    });
    // SAFETY: the block returns the event it was given.
    let local = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mouse | NSEventMask::KeyDown, &local) };
    island.monitors.extend(local);
}

fn create(app: &AppHandle, mtm: MainThreadMarker) -> Result<(), String> {
    let fail = |e: tauri::Error| format!("Could not create the island: {e}.");
    let geo = geometry(mtm);
    let webview = WebviewWindowBuilder::new(app, "notch", WebviewUrl::App("notch.html".into()))
        .title("Insideout")
        .inner_size(geo.width, geo.height)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .focused(false)
        .visible(false)
        .accept_first_mouse(true)
        .skip_taskbar(true)
        .build()
        .map_err(fail)?;
    let ptr = webview.ns_window().map_err(fail)? as *mut NSWindow;
    // SAFETY: tauri hands out its live NSWindow; we retain it and are on the main thread.
    let window: Retained<NSWindow> = unsafe { Retained::retain(ptr) }.ok_or("The island window is missing.")?;
    // SAFETY: Panel adds no instance variables to NSPanel, which shares NSWindow's layout.
    unsafe {
        let class: &AnyClass = Panel::class();
        objc2::ffi::object_setClass(ptr as *mut AnyObject, class);
        window.setStyleMask(NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel);
        // without this a mask applied after creation still activates the app on click
        let prevents = sel!(_setPreventsActivation:);
        let responds: bool = msg_send![&*window, respondsToSelector: prevents];
        if responds {
            let _: () = msg_send![&*window, _setPreventsActivation: true];
        }
        let panel: &NSPanel = &*(ptr as *const NSPanel);
        panel.setBecomesKeyOnlyIfNeeded(false);
        panel.setFloatingPanel(true);
        window.setReleasedWhenClosed(false);
    }
    window.setLevel(NSMainMenuWindowLevel + 3);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    window.setHasShadow(false);
    window.setHidesOnDeactivate(false);
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setMovable(false);
    window.setAcceptsMouseMovedEvents(true);
    window.setAnimationBehavior(NSWindowAnimationBehavior::None);

    let hover = Hover::alloc(mtm).set_ivars(HoverIvars { app: app.clone(), inside: Cell::new(false) });
    // SAFETY: plain NSObject initialiser.
    let hover: Retained<Hover> = unsafe { msg_send![super(hover), init] };
    let view = window.contentView().ok_or("The island window has no view.")?;
    let options = NSTrackingAreaOptions::MouseEnteredAndExited | NSTrackingAreaOptions::ActiveAlways | NSTrackingAreaOptions::InVisibleRect;
    // SAFETY: the owner implements the two mouse methods and lives as long as the panel.
    unsafe {
        let area = NSTrackingArea::initWithRect_options_owner_userInfo(mtm.alloc(), NSRect::ZERO, options, Some(&hover), None);
        view.addTrackingArea(&area);
    }

    let island = Island { window, hover, size: (geo.width, geo.height), state: "rest".into(), monitors: Vec::new() };
    place(&island, mtm);
    island.window.orderFrontRegardless();
    ISLAND.with(|i| *i.borrow_mut() = Some(island));
    Ok(())
}

/// Shows or hides the panel to match the setting. Main thread only.
pub fn set_enabled(app: &AppHandle, enabled: bool) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let exists = ISLAND.with(|i| i.borrow().is_some());
    if enabled && !exists {
        if let Err(e) = create(app, mtm) {
            eprintln!("{e}");
        }
    } else if !enabled && exists {
        if let Some(mut island) = ISLAND.with(|i| i.borrow_mut().take()) {
            remove_monitors(&mut island);
            island.window.orderOut(None);
        }
        if let Some(w) = app.get_webview_window("notch") {
            let _ = w.destroy();
        }
    }
}

/// Resizes the panel, keeping it top-centred on the notch. Main thread only.
pub fn set_state(app: &AppHandle, state: &str, width: f64, height: f64) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    ISLAND.with(|cell| {
        let mut slot = cell.borrow_mut();
        let Some(island) = slot.as_mut() else { return };
        let was_open = island.state == "open";
        let open = state == "open";
        island.state = state.to_string();
        island.size = (width.clamp(1.0, 2000.0), height.clamp(1.0, 1400.0));
        place(island, mtm);
        if open && !was_open {
            install_monitors(island, app);
            island.window.makeKeyAndOrderFront(None);
        } else if !open && was_open {
            remove_monitors(island);
            if island.window.isKeyWindow() {
                // the only way to hand the keyboard back; both happen within one frame
                island.window.orderOut(None);
                island.window.orderFrontRegardless();
            }
        }
        sync_hover(island);
    });
}

/// Repositions the panel when displays change. Call once, on the main thread.
pub fn watch_screens() {
    let block = RcBlock::new(|_: NonNull<NSNotification>| {
        let Some(mtm) = MainThreadMarker::new() else { return };
        ISLAND.with(|i| {
            if let Some(island) = i.borrow().as_ref() {
                place(island, mtm);
            }
        });
    });
    // SAFETY: the notification is posted on the main thread; the observer lives forever.
    unsafe {
        let token = NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(Some(NSApplicationDidChangeScreenParametersNotification), None, None, &block);
        std::mem::forget(token);
    }
}
