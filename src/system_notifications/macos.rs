//! Page notifications in macOS's Notification Centre.
//!
//! The notification centre has one delegate per app, and the updater
//! (`platform/macos/HeionUpdater.m`) already sets one, for its update
//! reminder. So `install` runs after the updater has started, keeps whatever
//! delegate is there, and takes the centre's place in front of it: a click on
//! one of a page's notifications is handled here, and anything else is passed
//! on unchanged.
//!
//! The centre needs Heion running from its app bundle; a bare `cargo run`
//! binary has none, and asking for the centre there throws. Those builds keep
//! the toast over the page alone.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use block2::RcBlock;
use objc2::{
    AnyThread, DefinedClass, define_class, msg_send,
    rc::Retained,
    runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject},
    sel,
};
use objc2_foundation::{NSArray, NSBundle, NSError, NSString, NSURL};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification, UNNotificationAttachment,
    UNNotificationDefaultActionIdentifier, UNNotificationPresentationOptions,
    UNNotificationRequest, UNNotificationResponse, UNNotificationSound, UNUserNotificationCenter,
    UNUserNotificationCenterDelegate,
};
use winit::event_loop::EventLoopProxy;

use super::Outgoing;
use crate::WakerEvent;

static PROXY: OnceLock<Mutex<EventLoopProxy<WakerEvent>>> = OnceLock::new();
/// Set once the delegate is in place, which is also the sign Heion runs
/// from its bundle and the centre can be asked for.
static READY: AtomicBool = AtomicBool::new(false);
static ASKED: AtomicBool = AtomicBool::new(false);
static FRESH: AtomicU64 = AtomicU64::new(1);

pub struct Ivars {
    /// The delegate that was there before, the updater's.
    previous: Option<Retained<ProtocolObject<dyn UNUserNotificationCenterDelegate>>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "HeionPageNotifications"]
    #[ivars = Ivars]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// Heion only hands a notification to the centre once you are in
        /// another window, but the app can still be the active one — a sheet
        /// or the menu bar — so a page's notification is always shown.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            center: &UNUserNotificationCenter,
            notification: &UNNotification,
            completion: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            let identifier = notification.request().identifier().to_string();
            if super::tab_of(&identifier).is_some() {
                completion.call((UNNotificationPresentationOptions::Banner
                    | UNNotificationPresentationOptions::List
                    | UNNotificationPresentationOptions::Sound,));
                return;
            }
            match self.previous_answering(
                sel!(userNotificationCenter:willPresentNotification:withCompletionHandler:),
            ) {
                Some(previous) => previous
                    .userNotificationCenter_willPresentNotification_withCompletionHandler(
                        center,
                        notification,
                        completion,
                    ),
                None => completion.call((UNNotificationPresentationOptions::empty(),)),
            }
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            completion: &block2::DynBlock<dyn Fn()>,
        ) {
            let identifier = response.notification().request().identifier().to_string();
            let Some(tab) = super::tab_of(&identifier) else {
                match self.previous_answering(sel!(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:)) {
                    Some(previous) => previous
                        .userNotificationCenter_didReceiveNotificationResponse_withCompletionHandler(
                            center, response, completion,
                        ),
                    None => completion.call(()),
                }
                return;
            };
            // SAFETY: an immutable string constant from the framework.
            let default = unsafe { UNNotificationDefaultActionIdentifier };
            if &*response.actionIdentifier() == default
                && let Some(proxy) = PROXY.get()
            {
                let proxy = proxy
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                let _ = proxy.send_event(WakerEvent::NotificationActivated(tab));
            }
            completion.call(());
        }
    }
);

impl Delegate {
    /// The delegate that was there before, if it answers this callback.
    fn previous_answering(
        &self,
        selector: objc2::runtime::Sel,
    ) -> Option<&ProtocolObject<dyn UNUserNotificationCenterDelegate>> {
        let previous = self.ivars().previous.as_deref()?;
        previous.respondsToSelector(selector).then_some(previous)
    }
}

/// Whether Heion is running from an app bundle, which the notification
/// centre needs.
fn in_bundle() -> bool {
    let bundle = NSBundle::mainBundle();
    bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app")
}

/// Take the notification centre's delegate. Called once the updater has
/// started, so its delegate is the one passed on to.
pub(crate) fn install(proxy: EventLoopProxy<WakerEvent>) {
    if !in_bundle() {
        log::info!("not running from an app bundle: page notifications stay in the window");
        return;
    }
    let _ = PROXY.set(Mutex::new(proxy));
    let center = UNUserNotificationCenter::currentNotificationCenter();
    let delegate = Delegate::alloc().set_ivars(Ivars {
        previous: center.delegate(),
    });
    // SAFETY: NSObject's designated initializer.
    let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
    center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    // The centre holds its delegate weakly, and it is used for as long as
    // Heion runs.
    let _ = Retained::into_raw(delegate);
    READY.store(true, Ordering::Release);
}

/// Hand a page's notification to the notification centre. The first time
/// asks macOS for permission, which it asks you once; it remembers the answer
/// and System Settings › Notifications › Heion changes it.
pub(crate) fn show(outgoing: Outgoing) {
    if !READY.load(Ordering::Acquire) {
        return;
    }
    let center = UNUserNotificationCenter::currentNotificationCenter();
    if !ASKED.swap(true, Ordering::AcqRel) {
        let answered = RcBlock::new(|allowed: Bool, _error: *mut NSError| {
            if !allowed.as_bool() {
                log::info!("macOS notifications are turned off for Heion");
            }
        });
        center.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound,
            &answered,
        );
    }

    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(&outgoing.title));
    content.setBody(&NSString::from_str(&outgoing.body));
    // Grouped by tab in Notification Centre.
    content.setThreadIdentifier(&NSString::from_str(&format!(
        "heion-tab-{}",
        outgoing.tab.get()
    )));
    if !outgoing.silent {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    // macOS shows one picture, beside the text: the page's image if it sent
    // one, else its icon. Heion's own icon is shown regardless.
    if let Some(path) = outgoing
        .image
        .as_ref()
        .or(outgoing.icon.as_ref())
        .and_then(super::Picture::write_png)
    {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        // SAFETY: a file URL to a PNG written just now; no options.
        match unsafe {
            UNNotificationAttachment::attachmentWithIdentifier_URL_options_error(
                &NSString::from_str("image"),
                &url,
                None,
            )
        } {
            Ok(attachment) => content.setAttachments(&NSArray::from_retained_slice(&[attachment])),
            Err(error) => log::info!("macOS refused a notification image: {error:?}"),
        }
    }

    let identifier = super::identifier(
        outgoing.tab,
        &outgoing.tag,
        FRESH.fetch_add(1, Ordering::Relaxed),
    );
    let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
        &NSString::from_str(&identifier),
        &content,
        None,
    );
    let added = RcBlock::new(|error: *mut NSError| {
        // SAFETY: the framework passes NULL or a live error for this call.
        if let Some(error) = unsafe { error.as_ref() } {
            log::info!("macOS did not take a notification: {error:?}");
        }
    });
    center.addNotificationRequest_withCompletionHandler(&request, Some(&added));
}
