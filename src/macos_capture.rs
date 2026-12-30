//! A site's camera or microphone grant is separate from the Mac's permission
//! for Heion. Keep the outstanding Servo request tied to the original tab.

use std::cell::Cell;
use std::ffi::c_void;
use std::rc::{Rc, Weak};

use objc2::MainThreadMarker;
use servo::{PermissionFeature, PermissionRequest, WebViewId};

unsafe extern "C" {
    fn heion_authorize_capture(
        camera: bool,
        context: *const c_void,
        answer: extern "C" fn(*const c_void, bool),
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Device {
    Camera,
    Microphone,
}

fn physical_device(feature: PermissionFeature, test_capture: Option<&str>) -> Option<Device> {
    // Match the GStreamer backend's opt-in to synthetic sources exactly.
    if test_capture == Some("1") {
        return None;
    }
    match feature {
        PermissionFeature::Camera => Some(Device::Camera),
        PermissionFeature::Microphone => Some(Device::Microphone),
        _ => None,
    }
}

type Request = Cell<Option<PermissionRequest>>;

#[derive(Default)]
pub(crate) struct SystemPrompts(Vec<(WebViewId, Rc<Request>)>);

impl SystemPrompts {
    pub(crate) fn authorize(&mut self, tab: WebViewId, request: PermissionRequest) {
        let mock = std::env::var("HEION_TEST_CAPTURE").ok();
        let Some(device) = physical_device(request.feature(), mock.as_deref()) else {
            return request.allow();
        };
        let Some(_main) = MainThreadMarker::new() else {
            return request.deny();
        };

        // A completed callback has consumed its weak handle. Never retain the
        // tab or its document across a system prompt.
        self.0.retain(|(_, pending)| Rc::weak_count(pending) > 0);
        let pending = Rc::new(Cell::new(Some(request)));
        let context = Weak::into_raw(Rc::downgrade(&pending));
        self.0.push((tab, pending));
        // SAFETY: the bridge returns this opaque handle exactly once, on the
        // same main thread that owns the request. Only answer dereferences it.
        unsafe {
            heion_authorize_capture(device == Device::Camera, context.cast(), answer);
        }
    }

    pub(crate) fn cancel(&mut self, tab: WebViewId) {
        // Dropping an unanswered PermissionRequest tells Servo to deny it.
        // A late system response can no longer upgrade the weak handle.
        self.0.retain(|(owner, _)| *owner != tab);
    }
}

extern "C" fn answer(context: *const c_void, granted: bool) {
    // SAFETY: paired with Weak::into_raw in authorize, on the main queue.
    let weak = unsafe { Weak::<Request>::from_raw(context.cast()) };
    if let Some(request) = weak.upgrade().and_then(|pending| pending.take()) {
        if granted {
            request.allow();
        } else {
            request.deny();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_physical_capture_goes_to_avfoundation() {
        for (feature, device) in [
            (PermissionFeature::Camera, Device::Camera),
            (PermissionFeature::Microphone, Device::Microphone),
        ] {
            assert_eq!(physical_device(feature, Some("1")), None);
            for value in [None, Some("0"), Some("true"), Some("01")] {
                assert_eq!(physical_device(feature, value), Some(device));
            }
        }
        assert_eq!(physical_device(PermissionFeature::Geolocation, None), None);
    }
}
