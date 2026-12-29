//! What makes the tray panel behave like a menu: a window that opens without activating LocalDeck,
//! and word of mouse presses elsewhere.

#[cfg(not(target_os = "macos"))]
pub use elsewhere::{into_menu_panel, watch_outside_presses, PressWatch};
#[cfg(target_os = "macos")]
pub use macos::{into_menu_panel, watch_outside_presses, PressWatch};

/// Whether the tray icon opens LocalDeck's own panel. Linux trays report neither clicks nor where
/// the icon is, so there the native menu stays the only tray surface.
pub const HAS_TRAY_PANEL: bool = cfg!(target_os = "macos");

/// Which mouse button went down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Left,
    Other,
}

#[cfg(target_os = "macos")]
mod macos {
    use super::Press;
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Bool, NSObjectProtocol};
    use objc2::{define_class, msg_send, sel, ClassType, MainThreadMarker};
    use objc2_app_kit::{
        NSEvent, NSEventMask, NSEventType, NSPanel, NSPopUpMenuWindowLevel, NSWindow,
        NSWindowCollectionBehavior, NSWindowStyleMask,
    };
    use std::ptr::NonNull;
    use std::rc::Rc;
    use tauri::{Runtime, WebviewWindow};

    define_class!(
        // SAFETY: NSPanel has no subclassing requirements and this adds no `Drop`.
        #[unsafe(super(NSPanel))]
        #[name = "LocalDeckMenuPanel"]
        // Never read: it stands in for the `focusable` flag tao's window class adds to NSWindow, so
        // that a tao window can become a `MenuPanel` (both classes need the same instance size).
        #[ivars = Bool]
        struct MenuPanel;

        impl MenuPanel {
            /// Borderless windows refuse the keyboard unless they say otherwise.
            #[unsafe(method(canBecomeKeyWindow))]
            fn can_become_key_window(&self) -> bool {
                true
            }
        }
    );

    /// Turns `window` into a non-activating panel: it takes the keyboard without activating
    /// LocalDeck (the app the user is in stays in front) and, like a menu, shows above every app
    /// and full-screen space. Its content is cut to `corner_radius`. Call it on the main thread,
    /// right after creating the window.
    pub fn into_menu_panel<R: Runtime>(
        window: &WebviewWindow<R>,
        corner_radius: f64,
    ) -> tauri::Result<()> {
        let ptr = window.ns_window()?.cast::<AnyObject>();
        // SAFETY: `ns_window` is the live NSWindow behind `window`, which outlives this function.
        let (object, ordinary) = unsafe { (&*ptr, &*ptr.cast::<NSWindow>()) };
        let class = MenuPanel::class();
        if class.instance_size() != object.class().instance_size() {
            // A tao update changed its window class. An ordinary window still works; it just brings
            // LocalDeck to the front when it opens.
            tracing::warn!("unexpected window layout; the tray panel stays an ordinary window");
            return Ok(());
        }
        // WebKit observes the window its view is in, by way of the window's class. Its view must be
        // out of there while that changes, or closing the window throws (and ends LocalDeck).
        let content = ordinary.contentView();
        ordinary.setContentView(None);
        // SAFETY: Same instance size (checked above), and whoever holds this window holds it as an
        // NSWindow, which an NSPanel is. What tao's class overrides (keyboard focus and dragging by
        // the background of a regular window) is what a panel does differently.
        let panel = unsafe {
            AnyObject::set_class(object, class);
            &*ptr.cast::<MenuPanel>()
        };
        panel.setContentView(content.as_deref());
        panel.setStyleMask(panel.styleMask() | NSWindowStyleMask::NonactivatingPanel);
        // macOS only takes note of that while a window is being created, and this one exists already.
        // Without saying so again, a click inside the panel activates LocalDeck and brings the main
        // window along. There is no public way to say it.
        if panel.respondsToSelector(sel!(_setPreventsActivation:)) {
            // SAFETY: The method is there (checked above) and takes one BOOL.
            let () = unsafe { msg_send![panel, _setPreventsActivation: true] };
        }
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        panel.setLevel(NSPopUpMenuWindowLevel);
        // LocalDeck is normally inactive while its panel is open.
        panel.setHidesOnDeactivate(false);
        // Cut the corners here rather than in the page: this way they are round, and the shadow
        // around them right, in the very frame the window changes size.
        if let Some(content) = panel.contentView() {
            content.setWantsLayer(true);
            if let Some(layer) = content.layer() {
                layer.setCornerRadius(corner_radius);
                layer.setMasksToBounds(true);
            }
        }
        Ok(())
    }

    /// See [`watch_outside_presses`]; dropping it ends the watch.
    pub struct PressWatch([Option<Retained<AnyObject>>; 2]);

    impl Drop for PressWatch {
        fn drop(&mut self) {
            for monitor in self.0.iter().flatten() {
                // SAFETY: AppKit handed out this token for exactly this call.
                unsafe { NSEvent::removeMonitor(monitor) };
            }
        }
    }

    /// Calls `on_press` (on the main thread) whenever a mouse button goes down outside `window`: in
    /// another app, on the menu bar, or elsewhere in LocalDeck. Presses in LocalDeck, its tray icon
    /// included, are reported before anything acts on them. `on_press` must not drop the watch
    /// itself: that would free it mid-call.
    pub fn watch_outside_presses<R: Runtime>(
        window: &WebviewWindow<R>,
        on_press: impl Fn(Press) + 'static,
    ) -> tauri::Result<PressWatch> {
        let inside = window.ns_window()?.cast_const().cast::<NSWindow>();
        let report = Rc::new(move |event: &NSEvent| {
            let pressed = MainThreadMarker::new().and_then(|mtm| event.window(mtm));
            if pressed.is_some_and(|window| Retained::as_ptr(&window) == inside) {
                return;
            }
            on_press(if event.r#type() == NSEventType::LeftMouseDown {
                Press::Left
            } else {
                Press::Other
            });
        });
        let own_report = report.clone();
        let elsewhere = RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: AppKit passes a live event.
            report(unsafe { event.as_ref() });
        });
        let in_localdeck = RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: As above.
            own_report(unsafe { event.as_ref() });
            event.as_ptr()
        });
        let presses =
            NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
        Ok(PressWatch([
            NSEvent::addGlobalMonitorForEventsMatchingMask_handler(presses, &elsewhere),
            // SAFETY: The block returns the very event it was given.
            unsafe {
                NSEvent::addLocalMonitorForEventsMatchingMask_handler(presses, &in_localdeck)
            },
        ]))
    }
}

/// Never reached at runtime (see [`HAS_TRAY_PANEL`]).
#[cfg(not(target_os = "macos"))]
mod elsewhere {
    use super::Press;
    use tauri::{Runtime, WebviewWindow};

    pub struct PressWatch;

    pub fn into_menu_panel<R: Runtime>(
        _window: &WebviewWindow<R>,
        _corner_radius: f64,
    ) -> tauri::Result<()> {
        Ok(())
    }

    pub fn watch_outside_presses<R: Runtime>(
        _window: &WebviewWindow<R>,
        _on_press: impl Fn(Press) + 'static,
    ) -> tauri::Result<PressWatch> {
        Ok(PressWatch)
    }
}
