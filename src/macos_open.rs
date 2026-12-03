//! Links and files macOS asks Heion to open: an http(s) link clicked in
//! another app when Heion is the default browser, an HTML file opened with
//! Heion from the Finder, or either of them when they start Heion.
//!
//! macOS sends these as Apple Events. Winit's application delegate does not
//! take them, so Heion registers its own handlers. It does so when the
//! application is about to finish launching, after AppKit has put its own
//! handlers in place and before it delivers the event that launched Heion,
//! so a cold start is caught as well as a running window. Addresses wait in
//! a queue until the window can open them.

use std::sync::Mutex;

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::AnyObject, sel,
};
use objc2_app_kit::NSApplicationWillFinishLaunchingNotification;
use objc2_foundation::{NSAppleEventDescriptor, NSNotification, NSNotificationCenter, NSObject};
use url::Url;
use winit::event_loop::EventLoopProxy;

use crate::WakerEvent;

/// Four-character Apple Event codes, from the CoreServices headers.
const INTERNET_EVENT_CLASS: u32 = u32::from_be_bytes(*b"GURL");
const GET_URL: u32 = u32::from_be_bytes(*b"GURL");
const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
const OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

static OPENED: Mutex<Vec<Url>> = Mutex::new(Vec::new());

/// The addresses macOS asked to open since the last call, oldest first.
pub(crate) fn take() -> Vec<Url> {
    OPENED
        .lock()
        .map(|mut queue| std::mem::take(&mut *queue))
        .unwrap_or_default()
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "HeionOpenHandler"]
    #[ivars = EventLoopProxy<WakerEvent>]
    struct Handler;

    impl Handler {
        #[unsafe(method(applicationWillFinishLaunching:))]
        fn will_finish_launching(&self, _notification: &NSNotification) {
            let manager: Retained<AnyObject> =
                // SAFETY: a class method with no arguments, returning the
                // shared manager.
                unsafe { msg_send![objc2::class!(NSAppleEventManager), sharedAppleEventManager] };
            for (class, id, selector) in [
                (INTERNET_EVENT_CLASS, GET_URL, sel!(handleGetURL:withReplyEvent:)),
                (CORE_EVENT_CLASS, OPEN_DOCUMENTS, sel!(handleOpenDocuments:withReplyEvent:)),
            ] {
                // SAFETY: the selectors are methods of this class taking two
                // descriptors. The handler is never freed (see `install`),
                // which the manager, holding it unretained, relies on.
                unsafe {
                    let _: () = msg_send![
                        &manager,
                        setEventHandler: self,
                        andSelector: selector,
                        forEventClass: class,
                        andEventID: id
                    ];
                }
            }
        }

        #[unsafe(method(handleGetURL:withReplyEvent:))]
        fn get_url(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            let address = direct_object(event)
                .and_then(|object| object.stringValue())
                .map(|address| address.to_string());
            let url = address.as_deref().and_then(|address| Url::parse(address).ok());
            self.open(url.into_iter().filter(|url| matches!(url.scheme(), "http" | "https")));
        }

        #[unsafe(method(handleOpenDocuments:withReplyEvent:))]
        fn open_documents(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            let Some(list) = direct_object(event) else {
                return;
            };
            // A single file can arrive as the object itself rather than as a
            // list of one.
            let items: Vec<_> = match list.numberOfItems() {
                0 => vec![list],
                count => (1..=count)
                    .filter_map(|index| list.descriptorAtIndex(index))
                    .collect(),
            };
            let urls = items
                .iter()
                .filter_map(|item| item.fileURLValue())
                .filter_map(|url| url.absoluteString())
                .filter_map(|address| Url::parse(&address.to_string()).ok())
                .collect::<Vec<_>>();
            self.open(urls.into_iter());
        }
    }
);

impl Handler {
    fn open(&self, urls: impl Iterator<Item = Url>) {
        let Ok(mut queue) = OPENED.lock() else {
            return;
        };
        let before = queue.len();
        queue.extend(urls);
        if queue.len() > before {
            let _ = self.ivars().send_event(WakerEvent::OpenedFromSystem);
        }
    }
}

fn direct_object(event: &NSAppleEventDescriptor) -> Option<Retained<NSAppleEventDescriptor>> {
    // SAFETY: `paramDescriptorForKeyword:` takes a four-character code and
    // returns a descriptor or nil.
    unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] }
}

/// Start listening. Called before the event loop runs, so the handlers are in
/// place for the event that launched Heion.
pub(crate) fn install(proxy: EventLoopProxy<WakerEvent>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let handler = Handler::alloc(mtm).set_ivars(proxy);
    // SAFETY: Handler inherits NSObject's designated initializer.
    let handler: Retained<Handler> = unsafe { msg_send![super(handler), init] };
    // SAFETY: the selector is a method of Handler taking a notification.
    unsafe {
        NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
            &handler,
            sel!(applicationWillFinishLaunching:),
            Some(NSApplicationWillFinishLaunchingNotification),
            None,
        );
    }
    // Neither the notification centre nor the Apple Event manager retains
    // the handler, and both use it for as long as Heion runs.
    let _ = Retained::into_raw(handler);
}
