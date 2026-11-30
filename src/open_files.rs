//! Files opened from Finder or dropped on the Dock icon.
//!
//! macOS sends these as an "open documents" Apple Event, which winit doesn't pass on. The handler has
//! to be in place before launching ends: an app started by a double-click gets the event right then.

use eframe::egui;
use std::path::PathBuf;

#[cfg(not(target_os = "macos"))]
mod system {
    pub fn install() {}
}

#[cfg(target_os = "macos")]
mod system {
    use super::PathBuf;
    use objc2::{define_class, msg_send, rc::Retained, runtime::NSObject, sel, AnyThread};
    use objc2_foundation::{
        ns_string, NSAppleEventDescriptor, NSAppleEventManager, NSNotification,
        NSNotificationCenter,
    };

    const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
    const OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
    const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
    const LIST: u32 = u32::from_be_bytes(*b"list");

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "SquigsOpenFiles"]
        pub(super) struct Handler;

        impl Handler {
            #[unsafe(method(willFinishLaunching:))]
            fn will_finish_launching(&self, _notification: &NSNotification) {
                // SAFETY: openDocuments:withReplyEvent: has the signature Apple Event handlers need.
                unsafe {
                    let () = msg_send![
                        &NSAppleEventManager::sharedAppleEventManager(),
                        setEventHandler: self,
                        andSelector: sel!(openDocuments:withReplyEvent:),
                        forEventClass: CORE_EVENT_CLASS,
                        andEventID: OPEN_DOCUMENTS,
                    ];
                }
            }

            #[unsafe(method(openDocuments:withReplyEvent:))]
            fn open_documents(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
                super::push(paths(event));
            }
        }
    );

    impl Handler {
        pub(super) fn new() -> Retained<Self> {
            // SAFETY: NSObject's init takes no arguments and the class has no ivars.
            unsafe { msg_send![Self::alloc(), init] }
        }
    }

    pub(super) fn paths(event: &NSAppleEventDescriptor) -> Vec<PathBuf> {
        // SAFETY: both selectors take a four-char code and return an optional descriptor.
        let list = unsafe {
            let object: Option<Retained<NSAppleEventDescriptor>> =
                msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT];
            let Some(object) = object else {
                return Vec::new();
            };
            let list: Option<Retained<NSAppleEventDescriptor>> =
                msg_send![&object, coerceToDescriptorType: LIST];
            list.unwrap_or(object)
        };
        (1..=list.numberOfItems())
            .filter_map(|i| {
                list.descriptorAtIndex(i)?
                    .fileURLValue()?
                    .filePathURL()?
                    .path()
            })
            .map(|path| PathBuf::from(path.to_string()))
            .collect()
    }

    pub fn install() {
        let handler = Handler::new();
        // SAFETY: the observer takes one notification and lives as long as the app (forgotten below).
        unsafe {
            let () = msg_send![
                &NSNotificationCenter::defaultCenter(),
                addObserver: &*handler,
                selector: sel!(willFinishLaunching:),
                name: ns_string!("NSApplicationWillFinishLaunchingNotification"),
                object: std::ptr::null::<NSObject>(),
            ];
        }
        std::mem::forget(handler);
    }
}

pub use system::install;

use std::sync::Mutex;

static PENDING: Mutex<(Vec<PathBuf>, Option<egui::Context>)> = Mutex::new((Vec::new(), None));

#[cfg(target_os = "macos")]
fn push(paths: Vec<PathBuf>) {
    let mut pending = PENDING.lock().unwrap();
    pending.0.extend(paths);
    if let Some(ctx) = &pending.1 {
        ctx.request_repaint();
    }
}

/// Files asked for since the last call. Later ones wake `ctx` up.
pub fn take(ctx: &egui::Context) -> Vec<PathBuf> {
    let mut pending = PENDING.lock().unwrap();
    if pending.1.is_none() {
        pending.1 = Some(ctx.clone());
    }
    std::mem::take(&mut pending.0)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use objc2::{msg_send, rc::Retained};
    use objc2_foundation::{NSAppleEventDescriptor, NSString, NSURL};

    fn event(object: &NSAppleEventDescriptor) -> Retained<NSAppleEventDescriptor> {
        // SAFETY: builds an unsent odoc event; -1 is kAutoGenerateReturnID, 0 kAnyTransactionID.
        unsafe {
            let event: Retained<NSAppleEventDescriptor> = msg_send![
                objc2::class!(NSAppleEventDescriptor),
                appleEventWithEventClass: u32::from_be_bytes(*b"aevt"),
                eventID: u32::from_be_bytes(*b"odoc"),
                targetDescriptor: &*NSAppleEventDescriptor::currentProcessDescriptor(),
                returnID: -1i16,
                transactionID: 0i32,
            ];
            let () = msg_send![&event, setParamDescriptor: object, forKeyword: u32::from_be_bytes(*b"----")];
            event
        }
    }

    fn file(path: &str) -> Retained<NSAppleEventDescriptor> {
        NSAppleEventDescriptor::descriptorWithFileURL(&NSURL::fileURLWithPath(&NSString::from_str(
            path,
        )))
    }

    #[test]
    fn open_documents_events_queue_their_files() {
        let files = ["/tmp/a b.squigs", "/tmp/ø & 音 100%.exaclibre"];
        let list = NSAppleEventDescriptor::listDescriptor();
        for path in files {
            list.insertDescriptor_atIndex(&file(path), 0);
        }
        let ctx = egui::Context::default();
        assert!(take(&ctx).is_empty());
        let handler = system::Handler::new();
        for object in [
            list,
            file("/tmp/single.squigs"),
            NSAppleEventDescriptor::nullDescriptor(),
        ] {
            let reply = NSAppleEventDescriptor::nullDescriptor();
            // SAFETY: the selector the app registers, called the way the event manager calls it.
            unsafe {
                let () =
                    msg_send![&handler, openDocuments: &*event(&object), withReplyEvent: &*reply];
            }
        }
        let expected: Vec<PathBuf> = files
            .into_iter()
            .chain(["/tmp/single.squigs"])
            .map(PathBuf::from)
            .collect();
        assert_eq!(take(&ctx), expected);
        assert!(take(&ctx).is_empty());
    }
}
