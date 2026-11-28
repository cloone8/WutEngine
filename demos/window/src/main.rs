//! Window: A tiny demo that opens a window and logs the update rates

use wutengine::log;
use wutengine::profiling;
use wutengine::runtime;
use wutengine::time;

#[wutengine::main(org = "wutengine", app = "demo_window")]
fn main() {
    profiling::function_scope!();

    let mut frame_num = 0;
    let mut time_nanos = 0;
    let mut fixed_steps = 0;

    runtime::hooks::register_on_frame_hook(move || {
        log_frame(&mut frame_num, &mut time_nanos, &mut fixed_steps);
    });
}

/// Logs the framerate and fixed step rate
fn log_frame(prev_frame_num: &mut u64, prev_time_nanos: &mut u64, prev_fixed_steps: &mut u64) {
    const NANOS_PER_SEC: u64 = 1_000_000_000;

    let now_nanos = time::unscaled_time_nanos();

    if *prev_time_nanos + NANOS_PER_SEC > now_nanos {
        return;
    }

    let elapsed_nanos = now_nanos - *prev_time_nanos;
    *prev_time_nanos = now_nanos;

    let frame_num = time::frame_num();
    let elapsed_frames = frame_num - *prev_frame_num;
    *prev_frame_num = frame_num;

    let fixed_steps = time::fixed_step_num();
    let elapsed_fixed_steps = fixed_steps - *prev_fixed_steps;
    *prev_fixed_steps = fixed_steps;

    let elapsed_seconds = (elapsed_nanos as f64) / (NANOS_PER_SEC as f64);
    let fps = elapsed_frames as f64 / elapsed_seconds;
    let fixed_rate = elapsed_fixed_steps as f64 / elapsed_seconds;

    log::info!("Framerate: {fps}, fixed steps: {fixed_rate}");
}
