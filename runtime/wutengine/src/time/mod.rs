//! Clocks: game time, real time, fixed time and the frame counter

use core::sync::atomic::AtomicBool;
use core::sync::atomic::AtomicU64;
use core::sync::atomic::Ordering;
use core::time::Duration;

use wutengine_sync::thread_context;

use crate::log;

#[derive(Debug)]
struct TimeState {
    /// Scaled game time in nanoseconds
    game_time: AtomicU64,

    /// Scaled game delta time in nanoseconds
    game_delta: AtomicU64,

    /// The time scale during the current frame, as a f64 encoded as a u64
    time_scale: AtomicU64,

    /// The requested time scale, as a f64 encoded as a u64, to be applied
    /// at the start of the next frame
    requested_time_scale: AtomicU64,

    /// Whether the game is currently paused
    paused: AtomicBool,

    /// The state of whether pause is requested or not
    requested_pause_state: AtomicBool,

    /// Unscaled real time in nanoseconds
    real_time: AtomicU64,

    /// Unscaled real delta time in nanoseconds
    real_delta: AtomicU64,

    /// Time in fixed-step increments in nanoseconds
    fixed_time: AtomicU64,

    /// Fixed-step delta in nanoseconds
    fixed_delta: AtomicU64,

    /// The requested fixed-step delta in nanoseconds.
    /// Applied to the real [`Self::fixed_delta`] at the
    /// beginning of each frame
    requested_fixed_delta: AtomicU64,

    /// Current fixed step number
    fixed_step_num: AtomicU64,

    /// Current frame number
    frame_num: AtomicU64,

    /// Flag that marks that the engine is currently running inside
    /// a fixed step
    in_fixed_step: AtomicBool,
}

impl TimeState {
    const fn new() -> Self {
        const INTERVAL_60HZ_NANOS: u64 = 16_666_667;
        Self {
            game_time: AtomicU64::new(0),
            game_delta: AtomicU64::new(0),
            time_scale: AtomicU64::new(f64::to_bits(1.0)),
            requested_time_scale: AtomicU64::new(f64::to_bits(1.0)),
            paused: AtomicBool::new(false),
            requested_pause_state: AtomicBool::new(false),
            real_time: AtomicU64::new(0),
            real_delta: AtomicU64::new(0),
            fixed_time: AtomicU64::new(0),
            requested_fixed_delta: AtomicU64::new(INTERVAL_60HZ_NANOS),
            fixed_delta: AtomicU64::new(INTERVAL_60HZ_NANOS),
            fixed_step_num: AtomicU64::new(0),
            frame_num: AtomicU64::new(0),
            in_fixed_step: AtomicBool::new(false),
        }
    }
}

/// The current time state
static TIME_STATE: TimeState = TimeState::new();

/// Returns the game time in seconds. Scaled by the time scale, and stopped while the game is
/// paused.
///
/// When queried from within the `fixed update`, returns the same as [`fixed_time`] instead.
#[must_use]
#[inline]
pub fn time() -> f64 {
    Duration::from_nanos(time_nanos()).as_secs_f64()
}

/// Returns the exact game time in nanoseconds. See [`time`]
///
/// When queried from within the `fixed update`, returns the same as [`fixed_time_nanos`] instead.
#[must_use]
#[inline]
pub fn time_nanos() -> u64 {
    thread_context::dbg_assert_frame_context();

    if in_fixed_step_region() {
        fixed_time_nanos()
    } else {
        TIME_STATE.game_time.load(Ordering::Relaxed)
    }
}

/// Returns the time scale for this current frame.
///
/// Note that setting the time scale using [`set_time_scale`] is only applied
/// at the next frame, meaning this function still returns the time scale for this _current_ frame.
#[must_use]
#[inline]
pub fn time_scale() -> f64 {
    thread_context::dbg_assert_frame_context();

    f64::from_bits(TIME_STATE.time_scale.load(Ordering::Relaxed))
}

/// Sets the time scale for the next frames. All finite values `0.0` or larger are allowed.
///
/// Setting extremely large scale values might result in abnormal behaviour.
///
/// Note that setting the time scale using this function is only applied
/// at the next frame, meaning [`time_scale`] still returns the time scale for this _current_ frame.
#[track_caller]
pub fn set_time_scale(scale: f64) {
    if !(scale.is_finite() && scale >= 0.0) {
        log::error!("Cannot set time scale to non-finite or negative value: {scale}");
        return;
    }

    TIME_STATE
        .requested_time_scale
        .store(scale.to_bits(), Ordering::Relaxed);
}

/// Returns whether the application is paused this frame.
///
/// Note that setting the pause state using [`set_paused`], [`pause`] and [`unpause`] is only
/// applied at the start of the next frame, meaning this function still returns the value for the
/// current frame when called.
#[must_use]
#[inline]
pub fn is_paused() -> bool {
    thread_context::dbg_assert_frame_context();

    TIME_STATE.paused.load(Ordering::Relaxed)
}

/// Sets the pause state of the application for the next frames.
///
/// Note that setting the pause state using [`set_paused`], [`pause`] and [`unpause`] is only
/// applied at the start of the next frame, meaning [`is_paused`] still returns the value for the
/// current frame when called.
pub fn set_paused(paused: bool) {
    TIME_STATE
        .requested_pause_state
        .store(paused, Ordering::Relaxed);
}

/// The same as [`set_paused(true)`](`set_paused`)
///
/// Note that setting the pause state using [`set_paused`], [`pause`] and [`unpause`] is only
/// applied at the start of the next frame, meaning [`is_paused`] still returns the value for the
/// current frame when called.
#[inline]
pub fn pause() {
    set_paused(true);
}

/// The same as [`set_paused(false)`](`set_paused`)
///
/// Note that setting the pause state using [`set_paused`], [`pause`] and [`unpause`] is only
/// applied at the start of the next frame, meaning [`is_paused`] still returns the value for the
/// current frame when called.
#[inline]
pub fn unpause() {
    set_paused(false);
}

/// Returns the game time this frame took in seconds. Scaled by the time scale, and zero while the game is paused.
///
/// When queried from within the `fixed update`, returns the same as [`fixed_delta`] instead.
#[must_use]
#[inline]
pub fn delta() -> f32 {
    Duration::from_nanos(delta_nanos()).as_secs_f32()
}

/// Returns the exact game time this frame took in nanoseconds. See [`delta`]
///
/// When queried from within the `fixed update`, returns the same as [`fixed_delta_nanos`] instead.
#[must_use]
#[inline]
pub fn delta_nanos() -> u64 {
    thread_context::dbg_assert_frame_context();

    if in_fixed_step_region() {
        fixed_delta_nanos()
    } else {
        TIME_STATE.game_delta.load(Ordering::Relaxed)
    }
}

/// Returns the real time in seconds. Not scaled and never paused
#[must_use]
#[inline]
pub fn unscaled_time() -> f64 {
    Duration::from_nanos(unscaled_time_nanos()).as_secs_f64()
}

/// Returns the exact real time in nanoseconds. See [`unscaled_time`]
#[must_use]
#[inline]
pub fn unscaled_time_nanos() -> u64 {
    thread_context::dbg_assert_frame_context();

    TIME_STATE.real_time.load(Ordering::Relaxed)
}

/// Returns the real time this frame took in seconds. Not scaled and never paused
#[must_use]
#[inline]
pub fn unscaled_delta() -> f32 {
    Duration::from_nanos(unscaled_delta_nanos()).as_secs_f32()
}

/// Returns the exact real time this frame took in nanoseconds. See [`unscaled_delta`]
#[must_use]
#[inline]
pub fn unscaled_delta_nanos() -> u64 {
    thread_context::dbg_assert_frame_context();

    TIME_STATE.real_delta.load(Ordering::Relaxed)
}

/// Returns the fixed time in seconds: the exact sum of the fixed steps actually run
#[must_use]
#[inline]
pub fn fixed_time() -> f64 {
    Duration::from_nanos(fixed_time_nanos()).as_secs_f64()
}

/// Returns the exact fixed time in nanoseconds. See [`fixed_time`]
#[must_use]
#[inline]
pub fn fixed_time_nanos() -> u64 {
    thread_context::dbg_assert_frame_context();

    TIME_STATE.fixed_time.load(Ordering::Relaxed)
}

/// Returns the length of one fixed step in seconds
#[must_use]
#[inline]
pub fn fixed_delta() -> f32 {
    Duration::from_nanos(fixed_delta_nanos()).as_secs_f32()
}

/// Returns the exact length of one fixed step in nanoseconds. See [`fixed_delta`]
#[must_use]
#[inline]
pub fn fixed_delta_nanos() -> u64 {
    thread_context::dbg_assert_frame_context();

    TIME_STATE.fixed_delta.load(Ordering::Relaxed)
}

/// Returns the number of fixed steps run so far
#[must_use]
#[inline]
pub fn fixed_step_num() -> u64 {
    thread_context::dbg_assert_frame_context();

    TIME_STATE.fixed_step_num.load(Ordering::Relaxed)
}

/// Returns the number of the current frame. Monotonic, and also counts non-rendered frames
#[must_use]
#[inline]
pub fn frame_num() -> u64 {
    thread_context::dbg_assert_frame_context();

    TIME_STATE.frame_num.load(Ordering::Relaxed)
}

/// Sets the fixed delta for the next frames. Must be higher than `0` and smaller than [`u64::MAX`]
/// nanoseconds.
///
/// Note that setting this does not affect the current frame, and only takes effect the next frame.
#[track_caller]
pub fn set_fixed_delta(fixed_delta: Duration) {
    let Ok(fixed_delta_nanos) = u64::try_from(fixed_delta.as_nanos()) else {
        log::error!(
            "Given fixed delta too large. It must fit within `u64::MAX` nanoseconds: {}",
            fixed_delta.as_nanos()
        );
        return;
    };

    if fixed_delta_nanos == 0 {
        log::error!("Cannot set a 0 fixed delta");
        return;
    }

    TIME_STATE
        .requested_fixed_delta
        .store(fixed_delta_nanos, Ordering::Relaxed);
}

/// Starts the fixed steps region, which changes what some of the time functions return.
/// Must not already be in a fixed steps region
pub(crate) fn start_fixed_steps() {
    thread_context::assert_main_context();

    let already_in_fixed_step = TIME_STATE.in_fixed_step.swap(true, Ordering::Relaxed);

    assert!(!already_in_fixed_step, "Engine already running fixed steps");

    assert_ne!(0, fixed_delta_nanos(), "Fixed delta cannot be 0");
}

#[inline]
fn in_fixed_step_region() -> bool {
    TIME_STATE.in_fixed_step.load(Ordering::Relaxed)
}

/// Ends the fixed steps region
/// Must be in a fixed steps region for this call to be valid
pub(crate) fn end_fixed_steps() {
    thread_context::assert_main_context();

    let was_in_fixed_step = TIME_STATE.in_fixed_step.swap(false, Ordering::Relaxed);

    assert!(was_in_fixed_step, "Engine was not running fixed steps");
}

/// Begins a single fixed step in the fixed steps region
pub(crate) fn begin_fixed_step() {
    thread_context::assert_main_context();

    assert!(
        in_fixed_step_region(),
        "Engine not inside fixed steps region"
    );

    TIME_STATE.fixed_time.fetch_add(
        TIME_STATE.fixed_delta.load(Ordering::Relaxed),
        Ordering::Relaxed,
    );

    TIME_STATE.fixed_step_num.fetch_add(1, Ordering::Relaxed);
}

/// Begins a new frame
pub(crate) fn begin_frame(real_timestamp_nanos: u64, override_delta_nanos: Option<u64>) {
    profiling::function_scope!();

    thread_context::assert_main_context();

    assert!(!in_fixed_step_region(), "Engine still in fixed step region");

    // Apply any requested time-change values
    apply_time_requests();

    // Update real time values
    let prev_real_timestamp = TIME_STATE
        .real_time
        .swap(real_timestamp_nanos, Ordering::Relaxed);

    debug_assert!(
        real_timestamp_nanos >= prev_real_timestamp,
        "New real timestamp should be equal to or larger than current"
    );

    let real_delta = real_timestamp_nanos - prev_real_timestamp;
    TIME_STATE.real_delta.store(real_delta, Ordering::Relaxed);

    let game_delta_nanos = compute_game_delta(
        override_delta_nanos.unwrap_or(real_delta),
        time_scale(),
        is_paused(),
    );

    // Update game time values
    TIME_STATE
        .game_time
        .fetch_add(game_delta_nanos, Ordering::Relaxed);
    TIME_STATE
        .game_delta
        .store(game_delta_nanos, Ordering::Relaxed);

    // Increment frame number
    TIME_STATE.frame_num.fetch_add(1, Ordering::Relaxed);
}

fn apply_time_requests() {
    let requested_fixed_delta = TIME_STATE.requested_fixed_delta.load(Ordering::Relaxed);

    TIME_STATE
        .fixed_delta
        .store(requested_fixed_delta, Ordering::Relaxed);

    let requested_time_scale = TIME_STATE.requested_time_scale.load(Ordering::Relaxed);

    TIME_STATE
        .time_scale
        .store(requested_time_scale, Ordering::Relaxed);

    let requested_pause_state = TIME_STATE.requested_pause_state.load(Ordering::Relaxed);

    TIME_STATE
        .paused
        .store(requested_pause_state, Ordering::Relaxed);
}

fn compute_game_delta(base_delta_nanos: u64, time_scale: f64, paused: bool) -> u64 {
    const MAX_DELTA_NANOS: u64 = 250_000_000; // 0.25s

    if paused {
        return 0;
    }

    let clamped_base_delta = u64::min(base_delta_nanos, MAX_DELTA_NANOS); //TODO: Make configurable, maybe?

    ((clamped_base_delta as f64) * time_scale).round() as u64
}
