//! Headless driver. Only runs the frame loop without any renderer interaction

use core::assert_matches;
use core::task::Waker;
use std::thread;

use wutengine_executor::ThreadLocalExecutor;

use crate::SysInstant;
use crate::runtime;
use crate::runtime::exit_now;
use crate::runtime::frame::FrameState;
use crate::runtime::frame::FrameTargets;
use crate::runtime::frame::FrameType;
use crate::runtime::frame::limiter::FrameLimiter;
use crate::runtime::hooks;

mod init;

#[derive(Debug)]
pub(crate) struct HeadlessApp {
    frame_limiter: FrameLimiter,
    main_thread_executor: ThreadLocalExecutor,
    phase: AppPhase,
}

#[derive(Debug)]
enum AppPhase {
    /// [`HeadlessApp::run`] has not been called yet
    NotStarted,

    /// Driver is running
    Running(FrameState),
}

impl HeadlessApp {
    /// Creates a new headless runner, running `tick_rate` game updates per second
    pub(crate) fn new(tick_rate: f64) -> Self {
        Self {
            frame_limiter: FrameLimiter::new(tick_rate),
            main_thread_executor: ThreadLocalExecutor::new(),
            phase: AppPhase::NotStarted,
        }
    }

    pub(crate) fn run(&mut self) -> ! {
        assert_matches!(
            self.phase,
            AppPhase::NotStarted,
            "Cannot run headless driver twice"
        );

        // Run initialization
        self.main_thread_executor.block_on(init::initialize());

        hooks::run_started_hooks();

        // Start running the frames/ticks
        self.phase = AppPhase::Running(FrameState::new(self.frame_limiter.interval));

        profiling::finish_frame!(); // So we can track the entire startup as a single "frame"

        while !runtime::should_quit() {
            self.frame_limiter.will_run_frame_at(SysInstant::now());

            self.main_thread_executor.run_ready(Waker::noop());

            let AppPhase::Running(frame_state) = &mut self.phase else {
                unreachable!();
            };

            frame_state.run_frame(FrameType::Continuous, &FrameTargets::empty());

            profiling::finish_frame!();

            let now_after_frame = SysInstant::now();

            let time_until_next_frame = self.frame_limiter.time_until_next_frame(now_after_frame);

            if !time_until_next_frame.is_zero() {
                thread::sleep(time_until_next_frame);
            }
        }

        hooks::run_quitting_hooks();
        exit_now(0);
    }
}
