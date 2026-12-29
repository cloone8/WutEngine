//! The main frame/step functions

use core::hint;
use core::time::Duration;

#[cfg(feature = "interactive")]
use wutengine_renderer::render;
#[cfg(feature = "interactive")]
use wutengine_renderer::surfaces;
#[cfg(feature = "interactive")]
use wutengine_renderer::surfaces::SurfaceId;
use wutengine_sync::thread_context;

use crate::log;
use crate::runtime::hooks;
use crate::time;
use crate::window;
#[cfg(feature = "interactive")]
use crate::window::Window;

cfg_select! {
    target_arch = "wasm32" => {
        use web_time::Instant;
    }
    _ => {
        use std::time::Instant;
    }
}

#[derive(Debug)]
pub(super) struct FrameState {
    clock_start: Instant,
    nominal_frame_time_nanos: u64,
}

/// What was happening before the call to [`FrameState::run_frame`]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FrameType {
    /// A previous frame. We're running continuously
    Continuous,

    /// An idle period where we were not simulating frames, for any reason.
    AfterIdle,
}

impl FrameState {
    pub(super) fn new(nominal_frame_time: Duration) -> Self {
        Self {
            clock_start: Instant::now(),
            nominal_frame_time_nanos: u64::try_from(nominal_frame_time.as_nanos())
                .expect("Nominal frame time too large"),
        }
    }
}

impl FrameState {
    #[expect(
        clippy::needless_pass_by_ref_mut,
        reason = "Will be used later, and making non-mut will make to too easy to use poorly until then"
    )]
    pub(super) fn run_frame(&mut self, frame_type: FrameType, targets: &FrameTargets) {
        profiling::function_scope!();
        thread_context::assert_main_context();

        log::trace!("Running frame");

        self.prepare_frame(frame_type);

        Self::fixed_update();

        Self::game_update();

        Self::animation();

        Self::late_update();

        Self::propagate_transforms();

        Self::prepare_render(targets);

        Self::render_graph();
    }

    fn prepare_frame(&self, frame_type: FrameType) {
        profiling::function_scope!();

        let cur_clock = Instant::now();

        let real_timestamp_nanos =
            u64::try_from(cur_clock.duration_since(self.clock_start).as_nanos())
                .expect("Real time overflow");

        let override_base_delta = if frame_type == FrameType::AfterIdle || time::frame_num() == 0 {
            hint::cold_path();
            Some(self.nominal_frame_time_nanos)
        } else {
            None
        };

        // Updates all timers so they become visible to callers
        time::begin_frame(real_timestamp_nanos, override_base_delta);

        // Apply any requests for window state changes
        window::apply_frame_start_requests();
    }

    fn fixed_update() {
        profiling::function_scope!();

        let game_time = time::time_nanos();
        let fixed_time = time::fixed_time_nanos();

        time::start_fixed_steps();

        debug_assert!(
            game_time >= fixed_time,
            "Fixed time should not have advanced further than game time"
        );

        let mut accumulator = game_time - fixed_time;

        let fixed_delta = time::fixed_delta_nanos();

        while accumulator >= fixed_delta {
            profiling::scope!("fixed step");

            time::begin_fixed_step();

            log::trace!("Running one fixed update step");

            accumulator -= fixed_delta;
        }

        time::end_fixed_steps();
    }

    fn game_update() {
        profiling::function_scope!();

        //NOTE: Temporary hook, remove ASAP when systems arrive
        hooks::run_on_frame_hooks();
    }

    fn animation() {
        profiling::function_scope!();
    }

    fn late_update() {
        profiling::function_scope!();
    }

    fn propagate_transforms() {
        profiling::function_scope!();
    }

    fn prepare_render(targets: &FrameTargets) {
        profiling::function_scope!();

        #[cfg(not(feature = "interactive"))]
        {
            _ = targets;
        }

        #[cfg(feature = "interactive")]
        targets.for_each_target(|window, surface| {
            surfaces::change_surface_clear_color(surface, window.clear_color());
        });
    }

    fn render_graph() {
        profiling::function_scope!();

        #[cfg(feature = "interactive")]
        {
            use crate::runtime;

            if !runtime::is_headless() {
                render::render();
            }
        }
    }
}

/// Target rendering windows and their surfaces for [`FrameState::run_frame`]
#[derive(Debug, Clone)]
pub(super) struct FrameTargets {
    /// Each window that currently has a surface
    #[cfg(feature = "interactive")]
    pub(super) surfaces: Vec<(Window, SurfaceId)>,
}

impl FrameTargets {
    pub(super) const fn empty() -> Self {
        Self {
            #[cfg(feature = "interactive")]
            surfaces: Vec::new(),
        }
    }

    #[cfg(feature = "interactive")]
    fn for_each_target(&self, f: impl Fn(Window, SurfaceId)) {
        for (window, surface) in &self.surfaces {
            f(*window, *surface);
        }
    }
}
