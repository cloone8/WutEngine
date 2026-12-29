//! Frame limiter/pacer

use core::hint;
use core::time::Duration;

use crate::SysInstant;

#[derive(Debug)]
pub(crate) struct FrameLimiter {
    pub(crate) interval: Duration,
    /// When the next frame is due, or [`None`] if no frame was run yet
    next: Option<SysInstant>,
}

impl FrameLimiter {
    pub(crate) fn new(rate: f64) -> Self {
        assert!(
            rate.is_normal() && rate.is_sign_positive(),
            "Invalid frame limiter rate given"
        );

        let interval = Duration::from_secs_f64(1.0 / rate);

        FrameLimiter {
            interval,
            next: None,
        }
    }

    /// Forces the next deadline to be the given instant
    pub(crate) fn force_deadline(&mut self, instant: SysInstant) {
        self.next = Some(instant);
    }

    /// Returns how long to wait until running the next frame
    pub(crate) fn time_until_next_frame(&self, now: SysInstant) -> Duration {
        self.next_due(now).duration_since(now)
    }

    /// Returns whether a frame is due given that the current time is `now`.
    /// Shorthand for `self.next_due(now) == now`
    #[cfg_attr(
        not(feature = "interactive"),
        expect(unused, reason = "Not used by headless")
    )]
    pub(crate) fn is_due(&self, now: SysInstant) -> bool {
        self.next_due(now) == now
    }

    /// Returns when the next frame is supposed to start
    pub(crate) fn next_due(&self, now: SysInstant) -> SysInstant {
        let Some(next) = self.next else {
            hint::cold_path();
            // No frame has been run yet, so the first can be run whenever
            return now;
        };

        SysInstant::max(now, next)
    }

    /// Notifies the limiter that a frame was run at `now`.
    /// Returns the instant when the next frame should start running.
    pub(crate) fn will_run_frame_at(&mut self, now: SysInstant) -> SysInstant {
        // The next frame should be run either at the current deadline + the interval,
        // or when there's no current deadline, at the current frame + the interval
        let next = self
            .next
            .unwrap_or(now)
            .checked_add(self.interval)
            .expect("Invalid next");
        self.next = Some(next);

        if now > next {
            // After incrementing the next frame deadline by one interval,
            // it's still not caught up. This means we're late by more than one frame,
            // so to prevent running a bunch of frames to catch up all at once, we'll
            // re-anchor the deadline and run just a single frame
            let reanchored_next = now.checked_add(self.interval).expect("Invalid next");
            self.force_deadline(reanchored_next);
            return reanchored_next;
        }

        next
    }
}

/// These call [`FrameLimiter::run_frame_at`] with the moment a frame starts, and expect the deadline of the frame after it.
/// All times are made up, so nothing here sleeps
#[cfg(test)]
mod test {
    use core::time::Duration;

    use super::FrameLimiter;
    use super::SysInstant;

    /// The time between frames at [`RATE`]
    const INTERVAL: Duration = Duration::from_millis(((1.0 / RATE) * 1000.0) as u64);

    /// The frame rate used by the tests
    const RATE: f64 = 100.0;

    /// Returns a limiter whose first frame is due at the returned time
    fn new_limiter() -> (FrameLimiter, SysInstant) {
        let mut limiter = FrameLimiter::new(RATE);
        let first_due = SysInstant::now();

        limiter.force_deadline(first_due);

        (limiter, first_due)
    }

    /// Starts a frame `start_ms` after `base`, and asserts that the next one is due `expected_ms` after `base`
    #[track_caller]
    fn assert_next_due(
        limiter: &mut FrameLimiter,
        base: SysInstant,
        start_ms: u64,
        expected_ms: u64,
    ) {
        let next_due = limiter.will_run_frame_at(base + Duration::from_millis(start_ms));

        assert_eq!(
            Duration::from_millis(expected_ms),
            next_due.duration_since(base),
            "deadline after a frame that started at {start_ms} ms"
        );
    }

    /// Frames that start on time are exactly one interval apart
    #[test]
    fn on_time() {
        let (mut limiter, base) = new_limiter();

        assert_eq!(limiter.interval, INTERVAL, "interval from the rate");

        assert_next_due(&mut limiter, base, 0, 10);
        assert_next_due(&mut limiter, base, 10, 20);
        assert_next_due(&mut limiter, base, 20, 30);
    }

    /// A frame less than one interval late doesn't move the deadlines after it, so lateness doesn't add up
    #[test]
    fn slightly_late_keeps_deadlines() {
        let (mut limiter, base) = new_limiter();

        assert_next_due(&mut limiter, base, 3, 10);
        assert_next_due(&mut limiter, base, 14, 20);
        assert_next_due(&mut limiter, base, 20, 30);
    }

    /// A frame just over one interval late re-anchors: the next one is due a full interval after it started
    #[test]
    fn over_one_interval_late_reanchors() {
        let (mut limiter, base) = new_limiter();

        assert_next_due(&mut limiter, base, 15, 25);
        assert_next_due(&mut limiter, base, 25, 35);
    }

    /// After a long hitch, the missed frames are dropped instead of run in a burst
    #[test]
    fn long_hitch_does_not_burst() {
        let (mut limiter, base) = new_limiter();

        assert_next_due(&mut limiter, base, 95, 105);
        assert_next_due(&mut limiter, base, 105, 115);
    }

    /// Re-anchoring by hand, such as after a slow start-up, makes the deadlines count from the new time
    #[test]
    fn manual_reanchor() {
        let (mut limiter, base) = new_limiter();

        assert_next_due(&mut limiter, base, 0, 10);

        limiter.force_deadline(base + Duration::from_millis(503));

        assert_next_due(&mut limiter, base, 503, 513);
        assert_next_due(&mut limiter, base, 513, 523);
    }
}
