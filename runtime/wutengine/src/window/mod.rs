//! Window management

#![cfg_attr(
    not(feature = "interactive"),
    allow(
        unused,
        reason = "No windows in headless. Blanket allowing unused code for headless builds is cleaner than sprinkling attributes everywhere"
    )
)]

use core::error::Error;
use core::sync::atomic::AtomicBool;
use core::sync::atomic::Ordering;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::OnceLock;

use wutengine_macro::unique_id_type32;
use wutengine_math::color::Color;
use wutengine_sync::Mutex;
use wutengine_sync::RwLock;
use wutengine_sync::thread_context;

use crate::log;
use crate::runtime;

mod size;

pub use size::*;

unique_id_type32! {
    /// Handle to a WutEngine window
    pub Window
}

/// The current state of a [`Window`]
#[derive(Debug, Clone)]
pub enum WindowState {
    /// Window is queued for creation, but not actually created yet
    Pending,

    /// Window is open. Normal state
    Open,

    /// Window has been requested to close
    Closing,

    /// Window is closed
    Closed,

    /// Window creation failed. See contained error for reason
    Error(Arc<dyn Error + Send + Sync>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, derive_more::Display, derive_more::Error)]
#[display("Headless runs do not support window creation")]
struct HeadlessErr;

impl Window {
    /// The default clear color for a window
    pub const DEFAULT_CLEAR_COLOR: Color = Color::BLACK;

    /// Sends a request to create a new window. The handle is returned immediately,
    /// and the window itself is created as soon as possible on the main thread
    #[must_use]
    pub fn create(settings: WindowSettings) -> Self {
        let handle = Window::new();

        log::info!("Creating new window with handle {handle}");

        let mut window_map = window_manager().windows.write();

        if runtime::is_headless() {
            window_map.insert(
                handle,
                WindowData {
                    lifecycle: Lifecycle::Failed {
                        snapshot: Box::new(WindowSnapshot::guess_from_settings(&settings)),
                        err: Arc::new(HeadlessErr),
                    },
                    props: WindowProps {
                        clear_color: Window::DEFAULT_CLEAR_COLOR,
                    },
                    requests: WindowRequests {
                        close: AtomicBool::new(false),
                        clear_color: Mutex::new(Window::DEFAULT_CLEAR_COLOR),
                    },
                },
            );
        } else {
            window_map.insert(
                handle,
                WindowData {
                    lifecycle: Lifecycle::Pending {
                        settings: Box::new(settings),
                    },
                    props: WindowProps {
                        clear_color: Window::DEFAULT_CLEAR_COLOR,
                    },
                    requests: WindowRequests {
                        close: AtomicBool::new(false),
                        clear_color: Mutex::new(Window::DEFAULT_CLEAR_COLOR),
                    },
                },
            );
        }

        handle
    }

    /// Gets the current state of the window
    #[must_use]
    pub fn state(self) -> WindowState {
        self.with_data(|data| match &data.lifecycle {
            Lifecycle::Pending { .. } => {
                if data.requests.close.load(Ordering::Relaxed) {
                    WindowState::Closing
                } else {
                    WindowState::Pending
                }
            }
            Lifecycle::Open { .. } => {
                if data.requests.close.load(Ordering::Relaxed) {
                    WindowState::Closing
                } else {
                    WindowState::Open
                }
            }
            Lifecycle::Closed { .. } => WindowState::Closed,
            Lifecycle::Failed { err, .. } => WindowState::Error(Arc::clone(err)),
        })
    }

    /// Sends a request to close this window as soon as possible.
    /// If the window is the main window, also closes the game.
    pub fn close(self) {
        if self.is_main() {
            log::info!("Closing main window {self}");
            runtime::quit();
            return;
        }

        log::info!("Closing window {self}");

        let window_map = window_manager().windows.read();

        let window = window_map.get(&self).expect("Missing window");

        match window.lifecycle {
            Lifecycle::Pending { .. } => window.requests.close.store(true, Ordering::Relaxed),
            Lifecycle::Open { .. } => window.requests.close.store(true, Ordering::Relaxed),
            Lifecycle::Closed { .. } | Lifecycle::Failed { .. } => {
                // Nothing to do
            }
        }
    }

    /// Returns a handle to the main window.
    ///
    /// Returns [`None`] when running in headless mode. In normal (interactive)
    /// mode, returns [`Some`] after the [`started hook`](`crate::runtime::hooks::register_started_hook`)
    /// is called.
    #[must_use]
    #[inline]
    pub fn main() -> Option<Self> {
        *window_manager().main_window.lock()
    }

    /// Returns `true` if this window is the main window
    #[must_use]
    #[inline]
    pub fn is_main(self) -> bool {
        window_manager()
            .main_window
            .lock()
            .is_some_and(|main_window| main_window == self)
    }

    /// Marks this window as the "main" window.
    /// This is the window used for frame pacing, and also the window
    /// that quits the application if closed.
    pub(crate) fn mark_main(self) {
        self.with_data(|data| {
            if !data.lifecycle.is_pending() && !data.lifecycle.is_open() {
                log::error!("Cannot mark non pending/open window {self} as main window");
                return;
            }

            *window_manager().main_window.lock() = Some(self);
            log::debug!("Marked {self} as main window");
        });
    }

    /// Returns the logical size of the window.
    /// To get the size in pixels, see [`Self::pixels`]
    #[must_use]
    #[inline]
    pub fn size(self) -> LogicalSize {
        self.with_data(|data| match &data.lifecycle {
            Lifecycle::Pending { settings, .. } => settings.size,
            Lifecycle::Open { state, .. } => state.size,
            Lifecycle::Closed { last_state, .. } => last_state.size,
            Lifecycle::Failed { snapshot, .. } => snapshot.size,
        })
    }

    /// Returns the physical size (in pixels) of the window. If the window has not yet been created
    /// by the OS, the scale factor is not yet known, so the size in pixels might be off.
    #[must_use]
    #[inline]
    pub fn pixels(self) -> PixelSize {
        self.with_data(|data| match &data.lifecycle {
            Lifecycle::Pending { settings, .. } => PixelSize::from_logical(settings.size, 1.0),
            Lifecycle::Open { state, .. } => state.pixels,
            Lifecycle::Closed { last_state, .. } => last_state.pixels,
            Lifecycle::Failed { snapshot, .. } => snapshot.pixels,
        })
    }

    /// Returns the OS scale factor for this window.
    ///
    /// Note: Before the window is actually open (see [`WindowState`] and [`Self::state`]), the
    /// runtime cannot know the final scale factor yet. Until the window is actually open,
    /// this function always returns `1.0`
    #[must_use]
    #[inline]
    pub fn scale_factor(self) -> f64 {
        self.with_data(|data| match &data.lifecycle {
            Lifecycle::Pending { .. } => 1.0, // Can only guess
            Lifecycle::Open { state, .. } => state.scale_factor,
            Lifecycle::Closed { last_state, .. } => last_state.scale_factor,
            Lifecycle::Failed { snapshot, .. } => snapshot.scale_factor,
        })
    }

    /// Sets the clear color for this window.
    ///
    /// This value takes effect at the next frame. If multiple clear colors
    /// are set during a frame, the last one wins.
    pub fn set_clear_color(self, clear_color: Color) {
        self.with_data(|data| *data.requests.clear_color.lock() = clear_color);
    }

    /// Returns the currently active clear color.
    ///
    /// Note that clear colors set with [`Self::set_clear_color`] are applied at the start
    /// of the next frame, meaning that the value returned by this function will be different than a
    /// newly set value if a new frame hasn't started yet.
    #[must_use]
    #[inline]
    pub fn clear_color(self) -> Color {
        self.with_data(|data| data.props.clear_color)
    }
}

impl Window {
    #[inline]
    fn with_data<T>(self, cb: impl FnOnce(&WindowData) -> T) -> T {
        let windows = window_manager().windows.read();

        let data = windows
            .get(&self)
            .expect("Window should have been registered");

        cb(data)
    }
}

#[derive(Debug)]
struct WindowManager {
    /// Which window is the main window. Should only be [`None`] if the [`Self::windows`] map is
    /// empty.
    ///
    /// TODO: Change to an atomic type later.
    main_window: Mutex<Option<Window>>,

    /// All currently active windows
    windows: RwLock<HashMap<Window, WindowData>>,
}

/// Used when opening a window with [`create`]
#[derive(Debug, Clone)]
pub struct WindowSettings {
    /// The window title
    pub title: String,

    /// The requested window size, in logical points. The
    /// actual resolution might be different if the OS scale factor is not 1.0
    pub size: LogicalSize,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            title: "WutEngine".to_string(),
            size: (1280.0, 720.0).into(),
        }
    }
}

#[derive(Debug)]
struct WindowData {
    /// Lifecycle stage-specific data
    lifecycle: Lifecycle,

    /// Engine-owned properties for the current frame.
    /// Only written at frame start, and only on the main thread
    props: WindowProps,

    /// Requests for prop/state changes, made from any thread
    requests: WindowRequests,
}

#[derive(Debug, derive_more::IsVariant)]
enum Lifecycle {
    Pending {
        settings: Box<WindowSettings>,
    },
    Open {
        state: Box<WindowSnapshot>,
    },
    Closed {
        last_state: Box<WindowSnapshot>,
    },
    Failed {
        snapshot: Box<WindowSnapshot>,
        err: Arc<dyn Error + Send + Sync>,
    },
}

#[derive(Debug, Clone, Copy)]
struct WindowProps {
    clear_color: Color,
}

#[derive(Debug)]
struct WindowRequests {
    close: AtomicBool,
    clear_color: Mutex<Color>,
}

/// A snapshot of the state of a native window,
/// filled by the driver
#[derive(Debug, Clone, Copy)]
pub(crate) struct WindowSnapshot {
    /// The size of the (inner) window in pixels
    pub(crate) pixels: PixelSize,

    /// The size of the (inner) window in points
    pub(crate) size: LogicalSize,

    /// The scale factor of the native window
    pub(crate) scale_factor: f64,
}

impl WindowSnapshot {
    fn guess_from_settings(settings: &WindowSettings) -> Self {
        Self {
            pixels: PixelSize::from_logical(settings.size, 1.0),
            size: settings.size,
            scale_factor: 1.0,
        }
    }
}

static WINDOW_MANAGER: OnceLock<WindowManager> = OnceLock::new();

/// Returns the [`WindowManager`]
///
/// Panics if not yet initialized
#[inline]
fn window_manager() -> &'static WindowManager {
    WINDOW_MANAGER
        .get()
        .expect("Window manager not yet initialized")
}

/// Initializes the windowing subsystem
pub(crate) fn init() {
    profiling::function_scope!();
    thread_context::assert_main_context();

    log::debug!("Initializing window manager");

    WINDOW_MANAGER
        .set(WindowManager {
            main_window: Mutex::new(None),
            windows: RwLock::new(HashMap::new()),
        })
        .expect("Window manager already initialized");
}

/// Runs the queued window actions. This actually spawns native windows.
///
/// NOTE: The [`Window`] API cannot be used in the `initializer` callback as it will
/// deadlock, with the exception of [`Window::main`] and [`Window::is_main`].
pub(crate) fn initialize_windows(
    mut initializer: impl FnMut(
        Window,
        &WindowSettings,
    ) -> Result<WindowSnapshot, Arc<dyn Error + Send + Sync>>,
) {
    profiling::function_scope!();
    thread_context::assert_main_context();

    for (window, data) in window_manager().windows.write().iter_mut() {
        let Lifecycle::Pending { settings } = &data.lifecycle else {
            continue;
        };

        profiling::scope!("initialize_window");

        if data.requests.close.load(Ordering::Relaxed) {
            // If the window is pending but already wants to close, we won't
            // open it
            continue;
        }

        let window_snapshot = match initializer(*window, settings.as_ref()) {
            Ok(snapshot) => snapshot,
            Err(e) => {
                // Driver failed to open the window

                data.lifecycle = Lifecycle::Failed {
                    snapshot: Box::new(WindowSnapshot::guess_from_settings(settings)),
                    err: e,
                };

                continue;
            }
        };

        data.lifecycle = Lifecycle::Open {
            state: Box::new(window_snapshot),
        };
    }
}

/// Applies any requests for window state changes that can only happen
/// at a fixed point at the start of the frame
pub(crate) fn apply_frame_start_requests() {
    profiling::function_scope!();
    thread_context::assert_main_context();

    for window_data in window_manager().windows.write().values_mut() {
        window_data.props.clear_color = *window_data.requests.clear_color.get_mut();
    }
}

/// Closes any open windows that have been requested to close. Returns the closed windows
/// with their IDs and native windows
pub(crate) fn close_windows() -> Vec<Window> {
    profiling::function_scope!();
    thread_context::assert_main_context();

    let mut closed: Vec<Window> = Vec::new();

    for (&window, data) in window_manager().windows.write().iter_mut() {
        match &data.lifecycle {
            Lifecycle::Pending { settings } => {
                if data.requests.close.load(Ordering::Relaxed) {
                    // Change state to closed, but don't return to the runtime. It was never open
                    data.lifecycle = Lifecycle::Closed {
                        last_state: Box::new(WindowSnapshot::guess_from_settings(
                            settings.as_ref(),
                        )),
                    };
                }
            }
            Lifecycle::Open { state } => {
                if data.requests.close.load(Ordering::Relaxed) {
                    // Change state to closed and return to the runtime
                    closed.push(window);
                    data.lifecycle = Lifecycle::Closed {
                        last_state: state.clone(),
                    };
                }
            }
            Lifecycle::Closed { .. } => {
                // Already closed
            }
            Lifecycle::Failed { .. } => {
                // Nothing to handle here
            }
        }
    }

    closed
}

/// Refreshes the cached window data for this window to the new snapshot.
/// The window must be open
pub(crate) fn update_window_snapshot(window: Window, snapshot: WindowSnapshot) {
    profiling::function_scope!();
    thread_context::assert_main_context();

    let mut windows = window_manager().windows.write();
    let Some(window_data) = windows.get_mut(&window) else {
        log::error!("Cannot refresh data for unknown window {window}");
        return;
    };

    let Lifecycle::Open { state, .. } = &mut window_data.lifecycle else {
        log::error!("Cannot refresh data for non-open window {window}");
        return;
    };

    *state.as_mut() = snapshot;

    log::trace!("Window snapshot for window {window} updated");
}
