//! Window: A tiny demo that opens a window with a pulsing clear color, and logs the update rates.
//! Cycles through pausing and different time scales, which show in both the pulse and the fixed step rate

use core::f64::consts::TAU;

use wutengine::log;
use wutengine::math::color::Color;
use wutengine::profiling;
use wutengine::runtime;
use wutengine::time;
use wutengine::window::Window;

#[wutengine::main(org = "wutengine", app = "demo_window")]
fn main() {
    profiling::function_scope!();

    let mut frame_num = 0;
    let mut time_nanos = 0;
    let mut fixed_steps = 0;
    let mut time_phase = 0;

    runtime::hooks::register_on_frame_hook(move || {
        cycle_time_phases(&mut time_phase);
        pulse_clear_color();
        log_frame(&mut frame_num, &mut time_nanos, &mut fixed_steps);
    });
}

/// Switches between normal time, paused, half speed and double speed, a few seconds each.
///
/// Follows the real time. The game time stops while paused, so the demo would never unpause
fn cycle_time_phases(prev_phase: &mut usize) {
    /// The length of each phase, in seconds of real time
    const PHASE_LENGTH: f64 = 5.0;

    /// The name, pause state and time scale of each phase. The first is how the engine starts
    const PHASES: [(&str, bool, f64); 4] = [
        ("normal", false, 1.0),
        ("paused", true, 1.0),
        ("half speed", false, 0.5),
        ("double speed", false, 2.0),
    ];

    let phase = (time::unscaled_time() / PHASE_LENGTH) as usize % PHASES.len();

    if phase == *prev_phase {
        return;
    }

    *prev_phase = phase;

    let (name, paused, time_scale) = PHASES[phase];

    log::info!("Switching time to: {name}");

    // Both take effect at the start of the next frame
    time::set_paused(paused);
    time::set_time_scale(time_scale);
}

/// Fades the clear color of the main window from black to blue and back.
///
/// Follows the game time, so it stops while the game is paused and follows the time scale
fn pulse_clear_color() {
    /// The length of one full pulse, in seconds of game time
    const PERIOD: f64 = 4.0;

    let Some(window) = Window::main() else {
        // Running headless
        return;
    };

    // A cosine flipped and moved into the 0 to 1 range, so the pulse starts at black
    let phase = time::time() / PERIOD * TAU;
    let brightness = ((1.0 - phase.cos()) / 2.0) as f32;

    // Scaling the sRGB-encoded values makes the fade look more even than scaling linear light
    window.set_clear_color(Color::srgb(0.2 * brightness, 0.5 * brightness, brightness));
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
