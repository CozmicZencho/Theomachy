//! The driver around a [`World`]: pacing, the input queue and the replay log.
//!
//! None of this is game state, which is why it lives outside `World`:
//! - The [`Clock`] (pause and speed) belongs to whoever runs the match. In
//!   single-player that is the local session; in multiplayer it is the server,
//!   and one player's machine must not decide it.
//! - Inputs wait here until their tick, then go to [`World::step`].
//! - Every step is recorded, so the session can hand out a [`Replay`] at any
//!   time.

use crate::{Clock, Command, GameSetup, Input, PlayerId, RejectReason, Rejection, Replay, World};
use std::collections::BTreeMap;

/// How many recent rejections are kept for the UI.
pub const REJECTION_HISTORY: usize = 16;

#[derive(Clone, Debug)]
pub struct Session {
    pub(crate) world: World,
    pub clock: Clock,
    /// Inputs waiting for their tick. A `BTreeMap`, so iteration is ordered.
    pub(crate) pending: BTreeMap<u64, Vec<Input>>,
    pub(crate) next_seq: BTreeMap<PlayerId, u32>,
    /// Ticks between submitting an input and it taking effect. 0 in
    /// single-player (the next tick); a few ticks in multiplayer, so inputs
    /// reach every peer before their tick runs.
    pub(crate) input_delay: u64,
    pub(crate) replay: Replay,
    recent_rejections: Vec<Rejection>,
    rejected_total: u32,
}

impl Session {
    pub fn new(setup: GameSetup) -> Self {
        let world = World::from_setup(&setup);
        Self::from_parts(world, Replay::new(setup))
    }

    /// A single-player session: one human god.
    pub fn single_player(seed: u64, width: u32, height: u32) -> Self {
        Self::new(GameSetup::single_player(seed, width, height))
    }

    pub(crate) fn from_parts(world: World, replay: Replay) -> Self {
        Self {
            world,
            clock: Clock::default(),
            pending: BTreeMap::new(),
            next_seq: BTreeMap::new(),
            input_delay: 0,
            replay,
            recent_rejections: Vec::new(),
            rejected_total: 0,
        }
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn input_delay(&self) -> u64 {
        self.input_delay
    }

    pub fn set_input_delay(&mut self, ticks: u64) {
        self.input_delay = ticks;
    }

    /// Stamps a local god's command and schedules it `input_delay` ticks
    /// ahead (the very next tick in single-player). Returns the stamped input,
    /// which in multiplayer is what gets sent to the other peers.
    pub fn submit(&mut self, player: PlayerId, command: Command) -> Input {
        let seq = self.next_seq.entry(player).or_insert(0);
        let input = Input { tick: self.world.tick + self.input_delay, player, seq: *seq, command };
        *seq = seq.wrapping_add(1);
        self.schedule(input);
        input
    }

    /// Schedules an already stamped input, such as one received from another
    /// peer. An input whose tick has already run is refused as too late.
    pub fn schedule(&mut self, input: Input) {
        if input.tick < self.world.tick {
            self.note_rejection(Rejection { input, reason: RejectReason::TooLate });
            return;
        }
        self.pending.entry(input.tick).or_default().push(input);
    }

    /// Runs exactly one tick with the inputs scheduled for it.
    pub fn step(&mut self) {
        let inputs = self.pending.remove(&self.world.tick).unwrap_or_default();
        for rejection in self.world.step(&inputs) {
            self.note_rejection(rejection);
        }
        self.replay.record_step(&inputs, &self.world);
    }

    /// Feeds wall time to the clock and runs however many ticks are due.
    /// Returns the number of ticks run.
    pub fn advance(&mut self, elapsed_micros: u64) -> u32 {
        let ticks = self.clock.advance(elapsed_micros);
        for _ in 0..ticks {
            self.step();
        }
        ticks
    }

    /// The match so far, ready to save to a file and play back.
    pub fn replay(&self) -> Replay {
        let mut replay = self.replay.clone();
        replay.end_tick = self.world.tick;
        replay.end_hash = self.world.state_hash();
        replay
    }

    /// Refused inputs, oldest first, at most [`REJECTION_HISTORY`] of them.
    pub fn recent_rejections(&self) -> &[Rejection] {
        &self.recent_rejections
    }

    /// How many inputs have been refused since the session began.
    pub fn rejected_total(&self) -> u32 {
        self.rejected_total
    }

    fn note_rejection(&mut self, rejection: Rejection) {
        if self.recent_rejections.len() == REJECTION_HISTORY {
            self.recent_rejections.remove(0);
        }
        self.recent_rejections.push(rejection);
        self.rejected_total = self.rejected_total.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_timing_does_not_change_results() {
        // 60 fps vs 30 fps for the same wall time must give the same state.
        let mut a = Session::single_player(11, 64, 64);
        let mut b = Session::single_player(11, 64, 64);
        for _ in 0..600 {
            a.advance(16_667);
        }
        for _ in 0..300 {
            b.advance(33_334);
        }
        assert_eq!(a.world().tick, b.world().tick);
        assert_eq!(a.world().state_hash(), b.world().state_hash());
    }

    #[test]
    fn paused_session_does_not_tick() {
        let mut s = Session::single_player(1, 32, 32);
        s.clock.set_paused(true);
        assert_eq!(s.advance(5_000_000), 0);
        assert_eq!(s.world().tick, 0);
    }

    #[test]
    fn pace_is_not_game_state() {
        let mut a = Session::single_player(8, 32, 32);
        let mut b = Session::single_player(8, 32, 32);
        b.clock.set_speed(5);
        for _ in 0..100 {
            a.step();
            b.step();
        }
        assert_eq!(a.world().state_hash(), b.world().state_hash());
    }

    #[test]
    fn submitted_input_applies_on_the_next_tick() {
        let mut s = Session::single_player(3, 32, 32);
        // No food, so no births muddy the count.
        s.world.tribes[0].stockpile.food = 0;
        let mut control = s.clone();
        let (hx, hy) = s.world().tribes[0].capital().unwrap().hearth;
        let input = s.submit(PlayerId(0), Command::SpawnVillager { x: hx, y: hy });
        assert_eq!(input.tick, 0);
        assert_eq!(input.seq, 0);
        assert_eq!(s.submit(PlayerId(0), Command::SpawnVillager { x: hx, y: hy }).seq, 1);
        s.step();
        control.step();
        assert_eq!(s.world().population(), control.world().population() + 2);
    }

    #[test]
    fn input_delay_holds_inputs_back() {
        let mut s = Session::single_player(3, 32, 32);
        s.set_input_delay(3);
        let mut control = s.clone();
        let (hx, hy) = s.world().tribes[0].capital().unwrap().hearth;
        assert_eq!(s.submit(PlayerId(0), Command::SpawnVillager { x: hx, y: hy }).tick, 3);
        for _ in 0..3 {
            s.step();
            control.step();
            assert_eq!(s.world().state_hash(), control.world().state_hash());
        }
        s.step();
        control.step();
        assert_eq!(s.world().population(), control.world().population() + 1);
    }

    #[test]
    fn rejections_are_kept_for_the_ui() {
        let mut s = Session::single_player(3, 32, 32);
        s.submit(PlayerId(9), Command::Bless { x: 0, y: 0 });
        s.step();
        s.schedule(Input { tick: 0, player: PlayerId(0), seq: 5, command: Command::Bless { x: 0, y: 0 } });
        assert_eq!(s.rejected_total(), 2);
        let reasons: Vec<_> = s.recent_rejections().iter().map(|r| r.reason).collect();
        assert_eq!(reasons, [RejectReason::UnknownPlayer, RejectReason::TooLate]);
        for _ in 0..40 {
            s.submit(PlayerId(9), Command::Bless { x: 0, y: 0 });
        }
        s.step();
        assert_eq!(s.recent_rejections().len(), REJECTION_HISTORY);
        assert_eq!(s.rejected_total(), 42);
    }
}
