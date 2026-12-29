//! LocalDeck's tray panel: a small glass window under the menu-bar icon that renders `tray.html`.
//! A glance surface like the native menu (which stays on right click), not a second UI. Used only
//! where `platform::HAS_TRAY_PANEL`.

use crate::{appearance, platform, windows};
use std::cell::RefCell;
use tauri::window::{Effect, EffectState, EffectsBuilder};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, Rect, Runtime, Webview, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};

/// Window label; `capabilities/tray.json` refers to it.
pub const LABEL: &str = "tray";
const WIDTH: f64 = 304.0;
/// Until the page reports how tall its content is.
const INITIAL_HEIGHT: f64 = 320.0;
const HEIGHT_RANGE: (f64, f64) = (60.0, 900.0);
const CORNER_RADIUS: f64 = 14.0;
/// Distance from the menu bar and the screen edges.
const GAP: f64 = 6.0;
/// Assumed when the real icon's frame is not known.
const ICON_SIZE: LogicalSize<f64> = LogicalSize::new(40.0, 24.0);

thread_local! {
    /// Main thread: held while the panel is open.
    static PRESS_WATCH: RefCell<Option<platform::PressWatch>> = const { RefCell::new(None) };
}

/// A rectangle in logical pixels, measured from the primary screen's top left.
#[derive(Debug, Clone, Copy)]
struct Area {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

impl Area {
    fn new(position: LogicalPosition<f64>, size: LogicalSize<f64>) -> Self {
        Self {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
        }
    }

    fn contains(self, point: LogicalPosition<f64>) -> bool {
        (self.x..self.x + self.width).contains(&point.x)
            && (self.y..self.y + self.height).contains(&point.y)
    }
}

/// Where the panel goes: centred under the icon, but never past the edges of its screen.
fn origin(icon: Area, screen: Area) -> LogicalPosition<f64> {
    let left = screen.x + GAP;
    let right = (screen.x + screen.width - WIDTH - GAP).max(left);
    LogicalPosition::new(
        (icon.x + (icon.width - WIDTH) / 2.0).clamp(left, right),
        icon.y + icon.height + GAP,
    )
}

/// macOS draws the icon in every screen's menu bar but reports one frame. If that one is not on
/// the pointer's `screen`, assume an ordinary icon under the pointer.
fn icon_at(pointer: LogicalPosition<f64>, reported: Area, screen: Area) -> Area {
    if screen.contains(LogicalPosition::new(reported.x, reported.y)) {
        return reported;
    }
    Area::new(
        LogicalPosition::new(pointer.x - ICON_SIZE.width / 2.0, screen.y),
        ICON_SIZE,
    )
}

fn pointer<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Option<LogicalPosition<f64>>> {
    // Reported in the primary screen's scale, whichever screen it is on.
    let Some(primary) = app.primary_monitor()? else {
        return Ok(None);
    };
    let position = app.cursor_position()?;
    Ok(Some(position.to_logical(primary.scale_factor())))
}

/// The icon the pointer is on, and its screen.
fn locate<R: Runtime>(app: &AppHandle<R>, icon: Rect) -> tauri::Result<Option<(Area, Area)>> {
    let Some(pointer) = pointer(app)? else {
        return Ok(None);
    };
    let Some(screen) = app.monitor_from_point(pointer.x, pointer.y)? else {
        return Ok(None);
    };
    // Both the screen and an icon on it are reported in that screen's own scale.
    let scale = screen.scale_factor();
    let bounds = Area::new(
        screen.position().to_logical(scale),
        screen.size().to_logical(scale),
    );
    let reported = Area::new(icon.position.to_logical(scale), icon.size.to_logical(scale));
    Ok(Some((icon_at(pointer, reported, bounds), bounds)))
}

fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<WebviewWindow<R>> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("tray.html".into()))
        .title("LocalDeck")
        .inner_size(WIDTH, INITIAL_HEIGHT)
        .visible(false)
        // Creating a web page that asks for focus activates LocalDeck, which brings the main window
        // to the front along with the panel.
        .focused(false)
        .decorations(false)
        .resizable(false)
        .transparent(true)
        .theme(appearance::initial(app))
        .accept_first_mouse(true)
        .effects(
            EffectsBuilder::new()
                .effects([Effect::LiquidGlassRegular, Effect::Popover])
                .state(EffectState::Active)
                .radius(CORNER_RADIUS)
                .build(),
        )
        .build()?;
    platform::into_menu_panel(&window, CORNER_RADIUS)?;
    // So that the arrow keys reach the page as soon as the panel is open.
    AsRef::<Webview<R>>::as_ref(&window).set_focus()?;
    Ok(window)
}

/// The panel, created on first use.
fn panel<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<WebviewWindow<R>> {
    match app.get_webview_window(LABEL) {
        Some(window) => Ok(window),
        None => build(app),
    }
}

/// Moves the hidden panel under the icon and returns where that is.
fn place<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    icon: Rect,
) -> tauri::Result<Option<Area>> {
    let Some((icon, screen)) = locate(app, icon)? else {
        return Ok(None);
    };
    window.set_position(origin(icon, screen))?;
    Ok(Some(icon))
}

/// The pointer reached the icon: have the panel ready, so a click shows content right away.
pub fn prepare<R: Runtime>(app: &AppHandle<R>, icon: Rect) {
    let prepared = panel(app).and_then(|window| {
        if !window.is_visible()? {
            place(app, &window, icon)?;
            // The click may never come.
            windows::set_unused(app, LABEL);
        }
        Ok(())
    });
    if let Err(err) = prepared {
        tracing::warn!(%err, "could not prepare the tray panel");
    }
}

/// The icon was clicked: show the panel under it, or hide it again.
pub fn toggle<R: Runtime>(app: &AppHandle<R>, icon: Rect) {
    let toggled = panel(app).and_then(|window| {
        if window.is_visible()? {
            hide(app);
            return Ok(());
        }
        if let Some(icon) = place(app, &window, icon)? {
            PRESS_WATCH.set(Some(watch_presses(app, &window, icon)?));
        }
        window.show()?;
        windows::set_used(app, LABEL);
        Ok(())
    });
    if let Err(err) = toggled {
        tracing::warn!(%err, "could not toggle the tray panel");
    }
}

/// Losing the keyboard is not enough to close like a menu: a press on the menu bar, say to open
/// another app's menu, leaves it with the panel.
fn watch_presses<R: Runtime>(
    app: &AppHandle<R>,
    window: &WebviewWindow<R>,
    icon: Area,
) -> tauri::Result<platform::PressWatch> {
    let app = app.clone();
    platform::watch_outside_presses(window, move |press| {
        let on_icon = pointer(&app)
            .ok()
            .flatten()
            .is_some_and(|pointer| icon.contains(pointer));
        // A left click on the icon toggles the panel once the button is up again. A right click
        // opens the native menu, which gets the keyboard only if the panel has let go of it.
        // (Hiding doesn't drop this watch yet: `blurred` does, back on the event loop.)
        if press == platform::Press::Other || !on_icon {
            hide(&app);
        }
    })
}

/// The panel lost the keyboard: the user turned to something else. Main thread.
pub fn blurred<R: Runtime>(app: &AppHandle<R>) {
    PRESS_WATCH.set(None);
    hide(app);
}

pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.hide();
        windows::set_unused(app, LABEL);
    }
}

/// Makes the panel as tall as its content.
pub fn resize<R: Runtime>(app: &AppHandle<R>, height: f64) -> tauri::Result<()> {
    match app.get_webview_window(LABEL) {
        Some(window) => window.set_size(LogicalSize::new(
            WIDTH,
            height.clamp(HEIGHT_RANGE.0, HEIGHT_RANGE.1),
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAPTOP: Area = Area {
        x: 0.0,
        y: 0.0,
        width: 1800.0,
        height: 1169.0,
    };
    /// Above and to the left of the primary screen.
    const EXTERNAL: Area = Area {
        x: -2266.0,
        y: -1080.0,
        width: 1920.0,
        height: 1080.0,
    };

    fn icon(x: f64, y: f64) -> Area {
        Area {
            x,
            y,
            width: 40.0,
            height: 24.0,
        }
    }

    #[test]
    fn the_panel_is_centred_just_below_the_icon() {
        let at = origin(icon(1000.0, 0.0), LAPTOP);
        assert_eq!((at.x, at.y), (1020.0 - WIDTH / 2.0, 24.0 + GAP));
    }

    #[test]
    fn the_panel_stays_on_the_icons_screen() {
        let right = origin(icon(1750.0, 0.0), LAPTOP);
        assert_eq!(right.x + WIDTH, 1800.0 - GAP);
        // The icon can sit at a screen's left edge when the menu bar is crowded.
        let left = origin(icon(-2266.0, -1080.0), EXTERNAL);
        assert_eq!((left.x, left.y), (-2266.0 + GAP, -1080.0 + 24.0 + GAP));
        let right = origin(icon(-390.0, -1080.0), EXTERNAL);
        assert_eq!(right.x + WIDTH, -346.0 - GAP, "not onto the next screen");
    }

    #[test]
    fn a_screen_narrower_than_the_panel_does_not_panic() {
        let narrow = Area {
            width: 200.0,
            ..LAPTOP
        };
        assert_eq!(origin(icon(20.0, 0.0), narrow).x, GAP);
    }

    #[test]
    fn an_icon_reported_on_another_screen_is_taken_to_be_under_the_pointer() {
        let pointer = LogicalPosition::new(-900.0, -1070.0);
        let here = icon(-920.0, -1080.0);
        assert_eq!(icon_at(pointer, here, EXTERNAL).x, here.x);

        let elsewhere = icon_at(pointer, icon(1209.0, 7.0), EXTERNAL);
        assert!(elsewhere.contains(pointer), "a second press closes it");
        let at = origin(elsewhere, EXTERNAL);
        assert_eq!(at.x + WIDTH / 2.0, pointer.x);
        assert_eq!(at.y, EXTERNAL.y + ICON_SIZE.height + GAP);
    }
}
