//! Real-time pacing for the fixed-tick simulation.
//!
//! The simulation itself only knows "advance one tick". The clock turns wall
//! time into a number of ticks to run, which is how pause and game speed work:
//! paused runs zero ticks, faster speeds run more ticks per second. The tick
//! results never depend on frame timing, only on how many ticks have run, so
//! the simulation stays deterministic whatever the frame rate.
//!
//! In single-player the clock lives inside the Unity plugin. In multiplayer
//! the server owns the clock and clients just follow the ticks it announces.

/// Ticks per second at speed 1.
pub const BASE_TICKS_PER_SECOND: u32 = 10;

/// Tick-rate multiplier for each speed level, 1 through 5.
pub const SPEED_MULTIPLIERS: [u32; 5] = [1, 2, 4, 8, 16];

/// Upper bound on ticks run in one `advance` call. If a frame takes far too
/// long (a breakpoint, a hitch) the backlog is dropped instead of freezing the
/// game trying to catch up.
pub const MAX_TICKS_PER_ADVANCE: u32 = 64;

use serde::{Deserialize, Serialize};

const MICROS_PER_SECOND: u64 = 1_000_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clock {
    paused: bool,
    speed: u8,
    accumulated_micros: u64,
}

impl Default for Clock {
    fn default() -> Self {
        Self { paused: false, speed: 1, accumulated_micros: 0 }
    }
}

impl Clock {
    pub fn paused(&self) -> bool {
        self.paused
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if paused {
            self.accumulated_micros = 0;
        }
    }

    pub fn toggle_pause(&mut self) {
        self.set_paused(!self.paused);
    }

    /// Current speed level, 1 (slowest) to 5 (fastest).
    pub fn speed(&self) -> u8 {
        self.speed
    }

    /// Sets the speed level, clamped to 1..=5.
    pub fn set_speed(&mut self, speed: u8) {
        self.speed = speed.clamp(1, SPEED_MULTIPLIERS.len() as u8);
    }

    pub fn ticks_per_second(&self) -> u32 {
        BASE_TICKS_PER_SECOND * SPEED_MULTIPLIERS[(self.speed - 1) as usize]
    }

    /// Adds `elapsed_micros` of wall time and returns how many ticks are due.
    pub fn advance(&mut self, elapsed_micros: u64) -> u32 {
        if self.paused {
            return 0;
        }
        let micros_per_tick = MICROS_PER_SECOND / self.ticks_per_second() as u64;
        self.accumulated_micros = self.accumulated_micros.saturating_add(elapsed_micros);
        let due = self.accumulated_micros / micros_per_tick;
        if due > MAX_TICKS_PER_ADVANCE as u64 {
            self.accumulated_micros = 0;
            return MAX_TICKS_PER_ADVANCE;
        }
        self.accumulated_micros -= due * micros_per_tick;
        due as u32
    }

    /// How far between the last tick and the next one we are, 0..=1000.
    /// Renderers use it to interpolate movement smoothly between ticks.
    pub fn alpha_permille(&self) -> u32 {
        let micros_per_tick = MICROS_PER_SECOND / self.ticks_per_second() as u64;
        (self.accumulated_micros * 1000 / micros_per_tick).min(1000) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_at_speed_one_is_base_rate() {
        let mut c = Clock::default();
        assert_eq!(c.advance(1_000_000), BASE_TICKS_PER_SECOND);
    }

    #[test]
    fn faster_speed_runs_more_ticks() {
        let mut c = Clock::default();
        c.set_speed(3);
        assert_eq!(c.advance(500_000), BASE_TICKS_PER_SECOND * 4 / 2);
    }

    #[test]
    fn paused_runs_nothing() {
        let mut c = Clock::default();
        c.set_paused(true);
        assert_eq!(c.advance(10_000_000), 0);
        c.set_paused(false);
        assert_eq!(c.advance(100_000), 1);
    }

    #[test]
    fn small_frames_accumulate() {
        let mut c = Clock::default();
        let total: u32 = (0..60).map(|_| c.advance(16_667)).sum();
        assert_eq!(total, 10); // ~1 second of 60 fps frames
    }

    #[test]
    fn huge_frame_is_capped() {
        let mut c = Clock::default();
        c.set_speed(5);
        assert_eq!(c.advance(60_000_000), MAX_TICKS_PER_ADVANCE);
        assert_eq!(c.advance(0), 0);
    }

    #[test]
    fn speed_is_clamped() {
        let mut c = Clock::default();
        c.set_speed(0);
        assert_eq!(c.speed(), 1);
        c.set_speed(99);
        assert_eq!(c.speed(), 5);
    }
}
