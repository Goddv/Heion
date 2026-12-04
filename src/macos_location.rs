//! Where the Mac is, for pages the user has let ask.
//!
//! The engine asks the page's question itself — a page calling
//! `navigator.geolocation` gets the permission prompt first, and nothing
//! reaches this file unless the user allowed it. What the engine does not have
//! on macOS is a source of positions; this is one, built on Core Location.
//! macOS asks the user once more, the first time, whether Heion may know
//! where the Mac is, and a "no" there reaches the page as a denial.
//!
//! Core Location runs only while a page is waiting for a position or watching
//! one, and stops as soon as nobody is.

use std::cell::RefCell;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_core_location::{
    CLAuthorizationStatus, CLError, CLLocation, CLLocationManager, CLLocationManagerDelegate,
    kCLLocationAccuracyBest, kCLLocationAccuracyHundredMeters,
};
use objc2_foundation::{NSArray, NSError, NSObject, NSObjectProtocol};
use servo::{
    GeolocationDelegate, GeolocationError, GeolocationPositionData, GeolocationWatchId,
    PositionRequest, PositionWatch, WebView,
};

/// Pages waiting for a position, and pages watching one.
#[derive(Default)]
struct Waiting {
    requests: Vec<(PositionRequest, bool)>,
    watches: Vec<(PositionWatch, bool)>,
}

impl Waiting {
    fn is_empty(&self) -> bool {
        self.requests.is_empty() && self.watches.is_empty()
    }

    fn wants_high_accuracy(&self) -> bool {
        self.requests.iter().any(|(_, high)| *high) || self.watches.iter().any(|(_, high)| *high)
    }

    /// Every page waiting gets `position`; a single request is then done.
    fn deliver(&mut self, position: &GeolocationPositionData) {
        for (request, _) in self.requests.drain(..) {
            request.success(position.clone());
        }
        for (watch, _) in &self.watches {
            watch.update(position.clone());
        }
    }

    /// Every page waiting is told `error`. A watch stays open unless the
    /// error is a denial, which will not change while Heion runs.
    fn fail(&mut self, error: impl Fn() -> GeolocationError, permanent: bool) {
        for (request, _) in self.requests.drain(..) {
            request.failure(error());
        }
        for (watch, _) in &self.watches {
            watch.error(error());
        }
        if permanent {
            self.watches.clear();
        }
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeionLocationDelegate"]
    #[ivars = Rc<RefCell<Waiting>>]
    struct Listener;

    unsafe impl NSObjectProtocol for Listener {}

    unsafe impl CLLocationManagerDelegate for Listener {
        #[unsafe(method(locationManager:didUpdateLocations:))]
        fn did_update_locations(&self, manager: &CLLocationManager, locations: &NSArray<CLLocation>) {
            let Some(location) = locations.lastObject() else {
                return;
            };
            let position = position(&location);
            let mut waiting = self.ivars().borrow_mut();
            waiting.deliver(&position);
            if waiting.is_empty() {
                // SAFETY: a plain message to a live manager.
                unsafe { manager.stopUpdatingLocation() };
            }
        }

        #[unsafe(method(locationManager:didFailWithError:))]
        fn did_fail(&self, manager: &CLLocationManager, error: &NSError) {
            let code = CLError(error.code());
            // Not knowing yet is not a failure: Core Location keeps trying,
            // and the page's own timeout decides how long to wait.
            if code == CLError::LocationUnknown {
                return;
            }
            let denied = code == CLError::Denied;
            let mut waiting = self.ivars().borrow_mut();
            if denied {
                waiting.fail(
                    || GeolocationError::permission_denied("Location services are off for Heion"),
                    true,
                );
            } else {
                waiting.fail(
                    || GeolocationError::position_unavailable("The Mac could not find its location"),
                    false,
                );
            }
            if waiting.is_empty() {
                // SAFETY: a plain message to a live manager.
                unsafe { manager.stopUpdatingLocation() };
            }
        }

        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn did_change_authorization(&self, manager: &CLLocationManager) {
            // SAFETY: a plain message to a live manager.
            let status = unsafe { manager.authorizationStatus() };
            if status == CLAuthorizationStatus::Denied || status == CLAuthorizationStatus::Restricted
            {
                self.ivars().borrow_mut().fail(
                    || GeolocationError::permission_denied("Location services are off for Heion"),
                    true,
                );
                // SAFETY: a plain message to a live manager.
                unsafe { manager.stopUpdatingLocation() };
            }
        }
    }
);

fn position(location: &CLLocation) -> GeolocationPositionData {
    // SAFETY: plain property reads from a location Core Location handed over.
    unsafe {
        let coordinate = location.coordinate();
        let mut position = GeolocationPositionData::new(
            coordinate.latitude,
            coordinate.longitude,
            location.horizontalAccuracy().max(0.0),
        );
        // Core Location marks an unknown value with a negative accuracy, or
        // a negative course or speed.
        if location.verticalAccuracy() >= 0.0 {
            position.altitude = Some(location.altitude());
            position.altitude_accuracy = Some(location.verticalAccuracy());
        }
        if location.speed() >= 0.0 {
            position.speed = Some(location.speed());
        }
        if location.course() >= 0.0 {
            position.heading = Some(location.course());
        }
        position
    }
}

/// The source of positions handed to every web view.
pub(crate) struct Location {
    manager: Retained<CLLocationManager>,
    /// Kept here because the manager holds its delegate weakly.
    _listener: Retained<Listener>,
    waiting: Rc<RefCell<Waiting>>,
}

impl Location {
    pub(crate) fn new() -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let waiting = Rc::new(RefCell::new(Waiting::default()));
        let listener = Listener::alloc(mtm).set_ivars(waiting.clone());
        // SAFETY: Listener inherits NSObject's designated initializer.
        let listener: Retained<Listener> = unsafe { msg_send![super(listener), init] };
        // SAFETY: created and used on the main thread, whose run loop
        // delivers its callbacks.
        let manager = unsafe { CLLocationManager::new() };
        // SAFETY: the listener outlives the manager's use of it, being kept
        // beside it for as long as Heion runs.
        unsafe { manager.setDelegate(Some(ProtocolObject::from_ref(&*listener))) };
        Some(Self {
            manager,
            _listener: listener,
            waiting,
        })
    }

    /// Ask Core Location for positions, asking macOS for consent first if it
    /// has not been asked.
    fn start(&self) {
        let waiting = self.waiting.borrow();
        if waiting.is_empty() {
            return;
        }
        let accuracy = if waiting.wants_high_accuracy() {
            // SAFETY: reading an immutable constant.
            unsafe { kCLLocationAccuracyBest }
        } else {
            // SAFETY: reading an immutable constant.
            unsafe { kCLLocationAccuracyHundredMeters }
        };
        drop(waiting);
        // SAFETY: plain messages to a live manager, on the main thread.
        unsafe {
            let status = self.manager.authorizationStatus();
            if status == CLAuthorizationStatus::Denied
                || status == CLAuthorizationStatus::Restricted
            {
                self.waiting.borrow_mut().fail(
                    || GeolocationError::permission_denied("Location services are off for Heion"),
                    true,
                );
                return;
            }
            if status == CLAuthorizationStatus::NotDetermined {
                self.manager.requestWhenInUseAuthorization();
            }
            self.manager.setDesiredAccuracy(accuracy);
            self.manager.startUpdatingLocation();
        }
    }

    fn stop_if_idle(&self) {
        if self.waiting.borrow().is_empty() {
            // SAFETY: a plain message to a live manager.
            unsafe { self.manager.stopUpdatingLocation() };
        }
    }
}

impl GeolocationDelegate for Location {
    fn request_position(&self, _webview: WebView, request: PositionRequest) {
        let high = request.options().high_accuracy;
        self.waiting.borrow_mut().requests.push((request, high));
        self.start();
    }

    fn start_watch(&self, _webview: WebView, watch: PositionWatch) {
        let high = watch.options().high_accuracy;
        self.waiting.borrow_mut().watches.push((watch, high));
        self.start();
    }

    fn stop_watch(&self, _webview: WebView, id: &GeolocationWatchId) {
        self.waiting
            .borrow_mut()
            .watches
            .retain(|(watch, _)| watch.id() != *id);
        self.stop_if_idle();
    }
}
