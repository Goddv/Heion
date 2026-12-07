//! Dragging a finished download out of Heion: to Finder, Mail, or anything
//! else on the Mac that takes a file.
//!
//! egui sees the drag begin; AppKit has to carry it out of the window. The
//! session is started from winit's view with the mouse event that is
//! dragging, so the system draws the file's icon under the pointer and
//! hands the file to whatever it is dropped on. The file is offered to be
//! copied, never moved, so dropping it on a folder leaves Heion's copy where
//! the downloads list says it is.

use std::cell::OnceCell;
use std::path::Path;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession,
    NSDraggingSource, NSEvent, NSEventModifierFlags, NSEventType, NSWorkspace,
};
use objc2_foundation::{
    NSArray, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSURL,
};

define_class!(
    /// What AppKit asks how a dragged file may be dropped.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeionFileDragSource"]
    struct Source;

    unsafe impl NSObjectProtocol for Source {}

    unsafe impl NSDraggingSource for Source {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operation_mask(
            &self,
            _session: &NSDraggingSession,
            _context: NSDraggingContext,
        ) -> NSDragOperation {
            NSDragOperation::Copy
        }
    }
);

thread_local! {
    /// AppKit holds a dragging source only for the session; one is enough
    /// for every drag.
    static SOURCE: OnceCell<Retained<Source>> = const { OnceCell::new() };
}

/// Start dragging the file at `path` from where the pointer is. Returns
/// whether a drag began.
pub(crate) fn drag_file(window: &winit::window::Window, path: &Path) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    if !path.exists() {
        return false;
    }
    let Some(view) = crate::vibrancy::content_view(window) else {
        return false;
    };
    let Some(ns_window) = view.window() else {
        return false;
    };
    let path = NSString::from_str(&path.to_string_lossy());
    let url = NSURL::fileURLWithPath(&path);
    let item = NSDraggingItem::initWithPasteboardWriter(
        NSDraggingItem::alloc(),
        ProtocolObject::from_ref(&*url),
    );
    let icon = NSWorkspace::sharedWorkspace().iconForFile(&path);
    let pointer = ns_window.mouseLocationOutsideOfEventStream();
    let at = view.convertPoint_fromView(pointer, None);
    let size = 48.0;
    let frame = NSRect::new(
        NSPoint::new(at.x - size / 2.0, at.y - size / 2.0),
        NSSize::new(size, size),
    );
    // SAFETY: an NSImage is what a dragging frame's contents may be.
    unsafe { item.setDraggingFrame_contents(frame, Some(&icon)) };

    // The event egui saw is gone by the time its frame runs, so AppKit is
    // given one like it: the left button dragging, here, now.
    let app = NSApplication::sharedApplication(mtm);
    let current = app.currentEvent();
    let event = current
        .clone()
        .filter(|event| {
            matches!(
                event.r#type(),
                NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged
            )
        })
        .or_else(|| {
            NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                NSEventType::LeftMouseDragged,
                pointer,
                NSEventModifierFlags::empty(),
                current.as_ref().map_or(0.0, |event| event.timestamp()),
                ns_window.windowNumber(),
                None,
                0,
                1,
                1.0,
            )
        });
    let Some(event) = event else {
        return false;
    };
    let source = SOURCE.with(|cell| {
        cell.get_or_init(|| {
            let source = Source::alloc(mtm).set_ivars(());
            // SAFETY: NSObject's plain initialiser.
            unsafe { msg_send![super(source), init] }
        })
        .clone()
    });
    view.beginDraggingSessionWithItems_event_source(
        &NSArray::from_retained_slice(&[item]),
        &event,
        ProtocolObject::from_ref(&*source),
    );
    true
}
