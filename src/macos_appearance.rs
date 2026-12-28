//! Keep Auto appearance tied to AppKit's application appearance. A window's
//! own appearance can be overridden, and its change events can be missed.

use std::{cell::Cell, ffi::c_void, ptr};

use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::Retained, runtime::AnyObject,
};
use objc2_app_kit::{NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSImage};
use objc2_foundation::{
    NSArray, NSBundle, NSDictionary, NSKeyValueObservingOptions, NSObject,
    NSObjectNSKeyValueObserverRegistration, NSString, NSUserDefaults, ns_string,
};
use winit::event_loop::EventLoopProxy;

use crate::WakerEvent;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeionAppearanceObserver"]
    #[ivars = EventLoopProxy<WakerEvent>]
    struct Observer;

    impl Observer {
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn appearance_changed(
            &self,
            _key_path: Option<&NSString>,
            _object: Option<&AnyObject>,
            _change: Option<&NSDictionary>,
            _context: *mut c_void,
        ) {
            let _ = self.ivars().send_event(WakerEvent::SystemAppearanceChanged);
        }
    }
);

pub(crate) struct AppearanceObserver {
    app: Retained<NSApplication>,
    observer: Retained<Observer>,
}

impl AppearanceObserver {
    pub(crate) fn install(proxy: EventLoopProxy<WakerEvent>) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let app = NSApplication::sharedApplication(mtm);
        let observer = Observer::alloc(mtm).set_ivars(proxy);
        // SAFETY: Observer inherits NSObject's designated initializer.
        let observer: Retained<Observer> = unsafe { msg_send![super(observer), init] };
        // SAFETY: AppKit changes effectiveAppearance on the main thread.
        // Both objects are retained until Drop removes this registration.
        unsafe {
            app.addObserver_forKeyPath_options_context(
                &observer,
                ns_string!("effectiveAppearance"),
                NSKeyValueObservingOptions::empty(),
                ptr::null_mut(),
            );
        }
        Some(Self { app, observer })
    }
}

impl Drop for AppearanceObserver {
    fn drop(&mut self) {
        // SAFETY: This instance registered that exact observer and key path.
        unsafe {
            self.app
                .removeObserver_forKeyPath(&self.observer, ns_string!("effectiveAppearance"));
        }
    }
}

pub(crate) fn system_is_dark() -> Option<bool> {
    let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
    // SAFETY: Both immutable appearance name constants are available on all
    // macOS versions supported by Heion.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    app.effectiveAppearance()
        .bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[light, dark]))
        .map(|matched| &*matched == dark)
}

thread_local! {
    static DOCK_ICON_DARK: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Show the dark app icon in the Dock while Heion is dark.
///
/// macOS draws the bundle's dark icon only when the Icon & Widget Style
/// setting is Dark, not when the system or Heion is dark. With the Default
/// style, Heion swaps the running icon itself. Any other style the user
/// chose is left to macOS.
pub(crate) fn sync_dock_icon(dark: bool) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    if DOCK_ICON_DARK.replace(Some(dark)) == Some(dark) {
        return;
    }
    let image = (dark && default_icon_style()).then(dark_icon).flatten();
    // SAFETY: Called on the main thread. A nil image restores the bundle icon.
    unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(image.as_deref()) };
}

fn default_icon_style() -> bool {
    NSUserDefaults::standardUserDefaults()
        .stringForKey(ns_string!("AppleIconAppearanceTheme"))
        .is_none()
}

fn dark_icon() -> Option<Retained<NSImage>> {
    // The in-page PNG has tighter margins. Use the same per-size insets
    // as the bundle icon so switching appearance never enlarges the tile.
    let path = NSBundle::mainBundle()
        .pathForResource_ofType(Some(ns_string!("HeionDark")), Some(ns_string!("icns")))?;
    NSImage::initWithContentsOfFile(NSImage::alloc(), &path)
}
