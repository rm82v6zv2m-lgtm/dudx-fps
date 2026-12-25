//! A cap on the game's frame rate, for the Steam Deck.
//!
//! The host skips the game's own limiter. Where little goes on, the game then makes more frames than the screen shows,
//! or than the player's frame limit lets through. The draw thread drops them, so they only take power.

use p101_draw::{PresentCounts, refresh_rate};
use p101_hooks::Game;
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

thread_local! {
    static FRAME_CAP: RefCell<FrameCap> = RefCell::default();
}

/// When the game's frames may end so that few of them are dropped.
#[derive(Default)]
pub struct FrameCap {
    /// How many frames a second the game may make. Zero until the first check.
    rate: f64,
    last_check: Option<Check>,
    /// When the last frame was due.
    last_due: Option<Instant>,
}

/// How many frames were shown, extra ones too, and how many dropped until this time.
struct Check {
    time: Instant,
    shown: u64,
    dropped: u64,
}

impl FrameCap {
    const CHECK_PERIOD: Duration = Duration::from_secs(1);

    /// Waits until the frame is due. Call it at the end of each frame while the game's window is in front.
    pub fn wait(game: Game<'_>) {
        let now = Instant::now();
        let left = FRAME_CAP.with_borrow_mut(|cap| {
            let is_recent = |last: &Check| now - last.time < Self::CHECK_PERIOD;
            if !cap.last_check.as_ref().is_some_and(is_recent) {
                let counts = PresentCounts::now(game);
                let refresh_rate = refresh_rate(unsafe { GetForegroundWindow() });
                cap.check(now, &counts, refresh_rate.into());
            }
            cap.time_left(now)
        });
        if !left.is_zero() {
            sleep(left);
        }
    }

    /// Adapts the rate to what became of the frames since the last check.
    fn check(&mut self, now: Instant, counts: &PresentCounts, refresh_rate: f64) {
        let shown = counts.game_frames() + counts.extra;
        let dropped = counts.dropped;
        let check = Check {
            time: now,
            shown,
            dropped,
        };
        self.rate = match self.last_check.replace(check) {
            Some(last) => {
                let per_second =
                    |new: u64, old: u64| (new - old) as f64 / (now - last.time).as_secs_f64();
                let shown = per_second(shown, last.shown);
                let dropped = per_second(dropped, last.dropped);
                Self::next_rate(self.rate, refresh_rate, shown, dropped)
            }
            None => refresh_rate,
        };
    }

    /// Returns the rate for the next second. If the last one dropped frames, that is how many were shown: a frame limit
    /// or a slow GPU lets no more through. Otherwise it rises step by step up to the refresh rate. Until it is there,
    /// extra frames fill the gaps.
    fn next_rate(rate: f64, refresh_rate: f64, shown: f64, dropped: f64) -> f64 {
        const TOLERATED_SHARE: f64 = 0.05;
        const RISE: f64 = 1.1;
        const LOWEST: f64 = 30.;
        let next = if dropped > shown * TOLERATED_SHARE {
            shown
        } else {
            rate * RISE
        };
        next.max(LOWEST).min(refresh_rate)
    }
    /// Returns how long the frame that ends now has to wait. One that is late does not wait, and the next may come
    /// earlier to make up for it, but never for more than one interval.
    fn time_left(&mut self, now: Instant) -> Duration {
        let interval = Duration::from_secs_f64(1. / self.rate);
        let due = self.last_due.map_or(now, |last| last + interval);
        let is_far_behind = due + interval < now;
        let due = if is_far_behind { now } else { due };
        self.last_due = Some(due);
        due.saturating_duration_since(now)
    }
}

/// Sleeps without a timer object, for which Wine would ask its server each time. Wine keeps such short times.
fn sleep(time: Duration) {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtDelayExecution(is_alertable: u8, time: *const i64) -> i32;
    }
    /// Counted in 100 ns, and negative if it starts now.
    const TICK: u128 = 100;
    let ticks = -((time.as_nanos() / TICK) as i64);
    unsafe { NtDelayExecution(0, &ticks) };
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    /// Returns how many frames end within a second if the game needs this long for each.
    fn frames_per_second(cost: impl Fn(u32) -> Duration) -> u32 {
        let start = Instant::now();
        let mut cap = FrameCap {
            rate: 90.,
            ..FrameCap::default()
        };
        let (mut now, mut count) = (start, 0);
        while now < start + Duration::from_secs(1) {
            now += cost(count);
            now += cap.time_left(now);
            count += 1;
        }
        count
    }

    #[test]
    fn fast_game_is_held_at_refresh_rate() {
        assert!((90..=92).contains(&frames_per_second(|_| 3 * MS)));
        let uneven = |frame| if frame % 5 == 0 { 15 * MS } else { 6 * MS };
        assert!((90..=92).contains(&frames_per_second(uneven)));
    }

    #[test]
    fn slow_game_never_waits() {
        assert_eq!(frames_per_second(|_| 20 * MS), 50);
    }

    #[test]
    fn long_pause_is_not_made_up_for() {
        let start = Instant::now();
        let mut cap = FrameCap {
            rate: 100.,
            ..FrameCap::default()
        };
        cap.time_left(start);
        let after_pause = start + 5000 * MS;
        assert_eq!(cap.time_left(after_pause), Duration::ZERO);
        assert_eq!(cap.time_left(after_pause + MS), 9 * MS);
    }

    /// Returns the rate after each second, if the game could make more frames and `limit` of them are shown.
    fn rates_under_limit(mut rate: f64, limit: f64, seconds: usize) -> Vec<f64> {
        let next = |_| {
            let shown = rate.min(limit);
            rate = FrameCap::next_rate(rate, 90., shown, rate - shown);
            rate
        };
        (0..seconds).map(next).collect()
    }

    #[test]
    fn follows_frame_limit_down_and_up() {
        for limit in [40., 45., 60.] {
            let rates = rates_under_limit(90., limit, 30);
            assert!(
                rates
                    .iter()
                    .all(|rate| (limit..limit * 1.11).contains(rate))
            );
            assert_eq!(rates_under_limit(limit, 90., 10).last(), Some(&90.));
        }
    }

    #[test]
    fn slow_frames_do_not_lower_the_rate() {
        assert_eq!(FrameCap::next_rate(90., 90., 40., 0.), 90.);
        assert_eq!(FrameCap::next_rate(90., 90., 88., 2.), 90.);
    }
}
