//! The macOS Share menu: Mail, Messages, AirDrop, Notes, Reminders and the
//! rest of what the system offers for a link.

use objc2::{AnyThread, rc::Retained, runtime::AnyObject};
use objc2_app_kit::NSSharingServicePicker;
use objc2_foundation::{NSArray, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSURL};
use url::Url;

/// Offer `url` to the system's sharing services, in a menu hanging under
/// `anchor`: a rect in the window's logical points from its top left.
/// Returns whether the menu showed.
pub(crate) fn share(window: &winit::window::Window, url: &Url, anchor: [f64; 4]) -> bool {
    let Some(view) = crate::vibrancy::content_view(window) else {
        return false;
    };
    let Some(link) = NSURL::URLWithString(&NSString::from_str(url.as_str())) else {
        return false;
    };
    let link: Retained<AnyObject> = link.into();
    let items = NSArray::from_retained_slice(&[link]);
    // SAFETY: an NSURL is one of the items a sharing picker takes.
    let picker =
        unsafe { NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items) };
    let [x, y, width, height] = anchor;
    let bounds = view.bounds();
    let y = if view.isFlipped() {
        y
    } else {
        bounds.size.height - y - height
    };
    let rect = NSRect::new(
        NSPoint::new(x, y),
        NSSize::new(width.max(1.0), height.max(1.0)),
    );
    let edge = if view.isFlipped() {
        NSRectEdge::MaxY
    } else {
        NSRectEdge::MinY
    };
    picker.showRelativeToRect_ofView_preferredEdge(rect, &view, edge);
    true
}
