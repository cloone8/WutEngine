use core::cell::Cell;
use core::cell::OnceCell;
use core::task::Waker;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::task::Wake;

use winit::application::ApplicationHandler;
use winit::dpi::Size;
use winit::event::DeviceEvent;
use winit::event::DeviceId;
use winit::event::StartCause;
use winit::event::WindowEvent;
use winit::event_loop::ActiveEventLoop;
use winit::event_loop::ControlFlow;
use winit::event_loop::EventLoopProxy;
use winit::window::Window as WinitWindow;
use winit::window::WindowAttributes;
use winit::window::WindowId;
use wutengine_executor::ThreadLocalExecutor;
use wutengine_renderer::surfaces;
use wutengine_renderer::surfaces::SurfaceId;
use wutengine_renderer::surfaces::SurfaceType;

use crate::SysInstant;
use crate::log;
use crate::runtime;
use crate::runtime::exit_now;
use crate::runtime::frame::FrameState;
use crate::runtime::frame::limiter::FrameLimiter;
use crate::runtime::hooks;
use crate::time;
use crate::window;
use crate::window::Window;
use crate::window::WindowSettings;
use crate::window::WindowSnapshot;

mod conversion;
mod init;
mod window_events;

#[derive(Debug)]
pub(crate) struct WutEngineApp {
    /// State-specific data
    phase: AppPhase,

    /// Mappings from `winit` to WutEngine window IDs
    window_map: HashMap<WindowId, Window>,

    /// Driver-specific data for each window
    native_windows: HashMap<Window, WindowData>,

    /// The main-thread async executor
    main_thread_executor: ThreadLocalExecutor,

    /// The waker given to the executor
    executor_signal: OnceCell<Waker>,

    /// The frame pacer/limiter, if any
    frame_limiter: Option<FrameLimiter>,

    /// Whether we are currently allowed to create/have surfaces
    surfaces_allowed: bool,

    /// Used only to choose when to call [`profiling::finish_frame`]
    ran_frame: bool,
}

impl WutEngineApp {
    pub(crate) fn new() -> Self {
        Self {
            phase: AppPhase::NotStarted,
            window_map: HashMap::default(),
            native_windows: HashMap::default(),
            main_thread_executor: ThreadLocalExecutor::new(),
            executor_signal: OnceCell::new(),
            frame_limiter: Some(FrameLimiter::new(120.0)), //TODO: Limit to 120fps for testing only
            surfaces_allowed: false,
            ran_frame: false,
        }
    }
}

#[derive(Debug)]
struct WindowData {
    native: Arc<dyn WinitWindow>,
    surface: Option<SurfaceId>,
    frame_stamp: Option<u64>,
}

#[derive(Debug)]
#[non_exhaustive]
enum AppPhase {
    NotStarted,
    Starting { ready: Rc<Cell<bool>> },
    Running { frame_state: FrameState },
}

impl ApplicationHandler for WutEngineApp {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.surfaces_allowed = true;

        if matches!(self.phase, AppPhase::NotStarted) {
            // One-time startup for this driver.
            init::driver_startup(self, event_loop);
            return;
        }

        // Non-startup: Recreate surfaces
        profiling::scope!("recreate surfaces");
        log::debug!("Recreating surfaces");

        let main_window = Window::main();

        for (&window, data) in &mut self.native_windows {
            if data.surface.is_some() {
                continue;
            }

            let surface_type = if Some(window) == main_window {
                SurfaceType::Main
            } else {
                SurfaceType::Other
            };

            data.surface = Some(Self::initialize_surface(
                Arc::clone(&data.native),
                surface_type,
            ));
        }
    }

    fn window_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        profiling::function_scope!();

        _ = event_loop;

        let Some(window) = self.window_map.get(&window_id).copied() else {
            log::debug!("Got window event for unknown window (winit ID: {window_id:?})");
            return;
        };

        match event {
            WindowEvent::ScaleFactorChanged { .. } => {
                self.window_scale_factor_changed(window, &event);
            }
            WindowEvent::SurfaceResized(_) => {
                self.window_surface_resized(window, &event);
            }
            WindowEvent::CloseRequested => {
                Self::window_close_requested(window);
            }
            WindowEvent::Destroyed => {
                Self::window_destroyed(window);
            }
            WindowEvent::RedrawRequested => {
                self.window_redraw_requested(window);
            }
            _ => {}
        }
    }

    fn new_events(&mut self, event_loop: &dyn ActiveEventLoop, cause: StartCause) {
        let _ = (event_loop, cause);
    }

    fn resumed(&mut self, event_loop: &dyn ActiveEventLoop) {
        let _ = event_loop;
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        let _ = event_loop;
    }

    fn device_event(
        &mut self,
        event_loop: &dyn ActiveEventLoop,
        device_id: Option<DeviceId>,
        event: DeviceEvent,
    ) {
        let _ = (event_loop, device_id, event);
    }

    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        if self.ran_frame {
            profiling::finish_frame!();
            self.ran_frame = false;
        }

        self.initialize_pending_windows(event_loop);
        self.handle_closed_windows();

        // Both starts the first frame, and requests redraws for any new windows
        // and windows whose stale redraw requests were dropped
        if let Some(limiter) = &self.frame_limiter {
            let now = SysInstant::now();
            let next_due = limiter.next_due(now);

            if next_due == now {
                event_loop.set_control_flow(ControlFlow::Wait);
                self.request_redraws(time::frame_num());
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(next_due));
            }
        } else {
            self.request_redraws(time::frame_num());
        }

        // Run the async executor
        self.main_thread_executor.run_ready(
            self.executor_signal
                .get_or_init(|| Waker::from(WinitWaker::new(event_loop))),
        );

        // This only does something if we're currently in the startup phase
        init::finish_initialization(self);

        if runtime::should_quit() {
            hooks::run_quitting_hooks();
            exit_now(0);
        }
    }

    fn suspended(&mut self, event_loop: &dyn ActiveEventLoop) {
        let _ = event_loop;
    }

    fn memory_warning(&mut self, event_loop: &dyn ActiveEventLoop) {
        let _ = event_loop;
    }

    fn destroy_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        let _ = event_loop;

        profiling::function_scope!();

        log::debug!("Destroying all surfaces");

        self.surfaces_allowed = false;

        for window in self.native_windows.values_mut() {
            let Some(surface_id) = window.surface.take() else {
                continue;
            };

            surfaces::remove(surface_id);
        }
    }

    #[cfg(any(target_os = "macos", target_os = "ios"))]
    fn macos_handler(
        &mut self,
    ) -> Option<&mut dyn winit::application::macos::ApplicationHandlerExtMacOS> {
        None
    }
}

impl WutEngineApp {
    /// Creates native windows and surfaces for all pending windows
    fn initialize_pending_windows(&mut self, el: &dyn ActiveEventLoop) {
        profiling::function_scope!();

        let main_window = Window::main();

        window::initialize_windows(|window, settings| {
            log::debug!("Initializing window {window}");

            let surface_type = if main_window == Some(window) {
                SurfaceType::Main
            } else {
                SurfaceType::Other
            };

            let window_attributes = window_settings_to_attributes(settings);

            #[cfg(target_arch = "wasm32")]
            let window_attributes =
                crate::platform::web::finish_window_attributes(window, window_attributes);

            let native_window: Arc<dyn WinitWindow> = match el.create_window(window_attributes) {
                Ok(native) => Arc::from(native),
                Err(e) => {
                    log::error!("Failed to create native window: {e}");
                    return Err(Arc::new(e));
                }
            };

            let prev = self.window_map.insert(native_window.id(), window);

            assert!(
                prev.is_none(),
                "Window with native window ID already in map"
            );

            let surface_id = if self.surfaces_allowed {
                Some(Self::initialize_surface(
                    Arc::clone(&native_window),
                    surface_type,
                ))
            } else {
                None
            };

            let snapshot = create_snapshot_from_native(native_window.as_ref());

            self.native_windows.insert(
                window,
                WindowData {
                    native: native_window,
                    surface: surface_id,
                    frame_stamp: None,
                },
            );

            Ok(snapshot)
        });
    }

    fn initialize_surface(
        native_window: Arc<dyn WinitWindow>,
        surface_type: SurfaceType,
    ) -> SurfaceId {
        let surface_size: (u32, u32) = native_window.surface_size().into();

        surfaces::initialize(
            surface_type,
            surface_size,
            Window::DEFAULT_CLEAR_COLOR,
            Arc::clone(&native_window),
            Some(Box::new(move || {
                native_window.pre_present_notify();
            })),
        )
    }

    fn handle_closed_windows(&mut self) {
        profiling::function_scope!();

        let closed = window::close_windows();

        for window in closed {
            self.cleanup_closed_window(window);
        }
    }

    fn cleanup_closed_window(&mut self, window: Window) {
        profiling::function_scope!();

        let window_data = self
            .native_windows
            .remove(&window)
            .expect("Missing native window");

        let native_window_id = window_data.native.id();

        let removed = self.window_map.remove(&native_window_id);

        assert_eq!(Some(window), removed, "Invalid window mapping given");

        if let Some(surface) = window_data.surface {
            surfaces::remove(surface);
        }
    }
}

#[derive(Debug)]
struct WinitWaker {
    proxy: EventLoopProxy,
}

impl WinitWaker {
    fn new(el: &dyn ActiveEventLoop) -> Arc<Self> {
        Arc::new(Self {
            proxy: el.create_proxy(),
        })
    }
}

impl Wake for WinitWaker {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.proxy.wake_up();
    }
}

/// Converts these window settings to a winit [`WindowAttributes`].
/// This adds the general options. Each specific platform adds their own options later with
/// [`platform::finish_window_attributes`](crate::platform::finish_window_attributes)
fn window_settings_to_attributes(settings: &WindowSettings) -> WindowAttributes {
    let mut attrs = WindowAttributes::default();

    attrs.surface_size = Some(Size::Logical(conversion::logical_size_to_winit(
        settings.size,
    )));
    attrs.title.clone_from(&settings.title);

    attrs
}

fn create_snapshot_from_native(native: &dyn WinitWindow) -> WindowSnapshot {
    profiling::function_scope!();

    let pixels = conversion::pixel_size_from_winit(native.surface_size());
    let scale_factor = native.scale_factor();
    let size = pixels.to_logical(scale_factor);

    WindowSnapshot {
        pixels,
        size,
        scale_factor,
    }
}
