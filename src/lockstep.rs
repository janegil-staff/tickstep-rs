// src/lockstep.rs
use std::collections::BTreeMap;
use std::fmt;

/// Player index, `0..player_count`.
pub type PlayerId = u8;
/// Simulation tick number.
pub type Tick = u32;

/// Errors from [`Lockstep`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LockstepError {
    /// Player id is not in `0..player_count`.
    UnknownPlayer(PlayerId),
    /// Input arrived for a tick that has already been executed.
    TickInPast { tick: Tick, current: Tick },
    /// Input arrived for a tick too far ahead (beyond the buffer window).
    TickTooFarAhead { tick: Tick, max: Tick },
    /// This player already sent input for this tick.
    DuplicateInput { player: PlayerId, tick: Tick },
    /// This player already sent a hash for this tick.
    DuplicateHash { player: PlayerId, tick: Tick },
}

impl fmt::Display for LockstepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownPlayer(p) => write!(f, "unknown player {p}"),
            Self::TickInPast { tick, current } => {
                write!(
                    f,
                    "tick {tick} already executed (current tick is {current})"
                )
            }
            Self::TickTooFarAhead { tick, max } => {
                write!(f, "tick {tick} is too far ahead (max {max})")
            }
            Self::DuplicateInput { player, tick } => {
                write!(f, "player {player} already sent input for tick {tick}")
            }
            Self::DuplicateHash { player, tick } => {
                write!(f, "player {player} already sent a hash for tick {tick}")
            }
        }
    }
}

impl std::error::Error for LockstepError {}

/// Result of comparing state hashes for one tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HashCheck {
    /// Not every player has reported a hash for this tick yet.
    Pending,
    /// Every player reported the same hash.
    InSync { tick: Tick, hash: u64 },
    /// Hashes differ. `hashes[i]` is player `i`'s hash.
    Desync { tick: Tick, hashes: Vec<u64> },
}

/// All players' commands for one tick, in player order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TickInputs<C> {
    pub tick: Tick,
    /// `commands[i]` holds player `i`'s commands (may be empty).
    pub commands: Vec<Vec<C>>,
}

/// Lockstep input buffer and tick scheduler.
///
/// Network-agnostic: you move inputs and hashes between peers however you
/// like (WebSocket, WebRTC, relay server) and feed them in here.
///
/// Every player must send exactly one input set per tick (an empty set
/// counts). Local input is scheduled `input_delay` ticks ahead, which gives
/// it time to reach the other players before that tick runs. Ticks
/// `0..input_delay` start pre-filled with empty input for everyone.
///
/// ```
/// use tickstep::Lockstep;
///
/// let mut ls: Lockstep<&str> = Lockstep::new(2, 2);
/// assert!(ls.needs_input(0).unwrap());
/// let t = ls.next_input_tick(0).unwrap();          // 2
/// ls.submit(0, t, vec!["move"]).unwrap();
/// ls.submit(1, t, vec![]).unwrap();                // from the network
///
/// while let Some(inputs) = ls.advance() {
///     // run your simulation for inputs.tick here
///     # let _ = inputs;
/// }
/// assert_eq!(ls.current_tick(), 3);
/// ```
#[derive(Clone, Debug)]
pub struct Lockstep<C> {
    player_count: u8,
    input_delay: u32,
    max_ahead: u32,
    current: Tick,
    /// tick -> per-player commands (None = not received yet)
    inputs: BTreeMap<Tick, Vec<Option<Vec<C>>>>,
    /// next tick each player still owes input for
    next_owed: Vec<Tick>,
    /// tick -> per-player hashes
    hashes: BTreeMap<Tick, Vec<Option<u64>>>,
    first_desync: Option<Tick>,
}

impl<C: Clone> Lockstep<C> {
    /// Create a scheduler for `player_count` players (1..=255) with the given
    /// input delay in ticks.
    ///
    /// # Panics
    /// Panics if `player_count` is zero.
    pub fn new(player_count: u8, input_delay: u32) -> Self {
        assert!(player_count > 0, "Lockstep::new: player_count must be > 0");
        let n = player_count as usize;
        let mut inputs = BTreeMap::new();
        for t in 0..input_delay {
            inputs.insert(t, vec![Some(Vec::new()); n]);
        }
        Lockstep {
            player_count,
            input_delay,
            max_ahead: input_delay.max(1) * 8 + 64,
            current: 0,
            inputs,
            next_owed: vec![input_delay; n],
            hashes: BTreeMap::new(),
            first_desync: None,
        }
    }

    /// Change how far ahead of the current tick input is accepted.
    /// Default is `input_delay * 8 + 64`.
    pub fn with_max_ahead(mut self, ticks: u32) -> Self {
        self.max_ahead = ticks.max(self.input_delay);
        self
    }

    pub fn player_count(&self) -> u8 {
        self.player_count
    }

    pub fn input_delay(&self) -> u32 {
        self.input_delay
    }

    /// The next tick to be executed.
    pub fn current_tick(&self) -> Tick {
        self.current
    }

    /// First tick at which a desync was detected, if any.
    pub fn first_desync(&self) -> Option<Tick> {
        self.first_desync
    }

    fn check_player(&self, player: PlayerId) -> Result<usize, LockstepError> {
        if player < self.player_count {
            Ok(player as usize)
        } else {
            Err(LockstepError::UnknownPlayer(player))
        }
    }

    /// The lowest tick this player has not sent input for yet.
    ///
    /// For the local player, this is where the next batch of commands goes.
    /// Input is always filled in order, so no tick is ever skipped (a
    /// skipped tick would stall every client forever).
    pub fn next_input_tick(&self, player: PlayerId) -> Result<Tick, LockstepError> {
        let p = self.check_player(player)?;
        Ok(self.next_owed[p])
    }

    /// `true` while this player's input window is not full, i.e. their
    /// next input tick is at most `current_tick + input_delay`.
    ///
    /// Call this every frame for the local player: when it is `true`,
    /// send this frame's commands to [`Lockstep::next_input_tick`].
    pub fn needs_input(&self, player: PlayerId) -> Result<bool, LockstepError> {
        let p = self.check_player(player)?;
        Ok(self.next_owed[p] <= self.current + self.input_delay)
    }

    /// Submit one player's commands for one tick.
    pub fn submit(
        &mut self,
        player: PlayerId,
        tick: Tick,
        commands: Vec<C>,
    ) -> Result<(), LockstepError> {
        let p = self.check_player(player)?;
        if tick < self.current {
            return Err(LockstepError::TickInPast {
                tick,
                current: self.current,
            });
        }
        let max = self.current + self.max_ahead;
        if tick > max {
            return Err(LockstepError::TickTooFarAhead { tick, max });
        }
        let n = self.player_count as usize;
        let slot = &mut self.inputs.entry(tick).or_insert_with(|| vec![None; n])[p];
        if slot.is_some() {
            return Err(LockstepError::DuplicateInput { player, tick });
        }
        *slot = Some(commands);
        while self
            .inputs
            .get(&self.next_owed[p])
            .is_some_and(|row| row[p].is_some())
        {
            self.next_owed[p] += 1;
        }
        Ok(())
    }

    /// Players whose input for the current tick has not arrived.
    /// Use it for a "waiting for player…" message.
    pub fn missing_players(&self) -> Vec<PlayerId> {
        match self.inputs.get(&self.current) {
            None => (0..self.player_count).collect(),
            Some(row) => row
                .iter()
                .enumerate()
                .filter(|(_, c)| c.is_none())
                .map(|(i, _)| i as PlayerId)
                .collect(),
        }
    }

    /// `true` when every player's input for the current tick has arrived.
    pub fn can_advance(&self) -> bool {
        self.inputs
            .get(&self.current)
            .is_some_and(|row| row.iter().all(Option::is_some))
    }

    /// If the current tick is ready, remove its inputs, move to the next
    /// tick and return them. Otherwise return `None`.
    pub fn advance(&mut self) -> Option<TickInputs<C>> {
        if !self.can_advance() {
            return None;
        }
        let row = self.inputs.remove(&self.current)?;
        let tick = self.current;
        self.current += 1;
        Some(TickInputs {
            tick,
            commands: row.into_iter().map(Option::unwrap_or_default).collect(),
        })
    }

    /// Record a player's state hash for a tick and compare once all
    /// players have reported.
    ///
    /// Checked ticks are dropped from memory. The first desync is
    /// remembered in [`Lockstep::first_desync`].
    pub fn record_hash(
        &mut self,
        player: PlayerId,
        tick: Tick,
        hash: u64,
    ) -> Result<HashCheck, LockstepError> {
        let p = self.check_player(player)?;
        let n = self.player_count as usize;
        let row = self.hashes.entry(tick).or_insert_with(|| vec![None; n]);
        if row[p].is_some() {
            return Err(LockstepError::DuplicateHash { player, tick });
        }
        row[p] = Some(hash);
        if row.iter().any(Option::is_none) {
            return Ok(HashCheck::Pending);
        }
        let hashes: Vec<u64> = self
            .hashes
            .remove(&tick)
            .unwrap_or_default()
            .into_iter()
            .flatten()
            .collect();
        if hashes.iter().all(|&h| h == hashes[0]) {
            Ok(HashCheck::InSync {
                tick,
                hash: hashes[0],
            })
        } else {
            if self.first_desync.map_or(true, |t| tick < t) {
                self.first_desync = Some(tick);
            }
            Ok(HashCheck::Desync { tick, hashes })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_ticks_are_prefilled() {
        let mut ls: Lockstep<u8> = Lockstep::new(3, 2);
        assert!(ls.advance().is_some());
        assert!(ls.advance().is_some());
        assert!(ls.advance().is_none());
        assert_eq!(ls.current_tick(), 2);
        assert_eq!(ls.missing_players(), vec![0, 1, 2]);
    }

    #[test]
    fn waits_for_all_players() {
        let mut ls: Lockstep<u8> = Lockstep::new(2, 0);
        ls.submit(0, 0, vec![1]).unwrap();
        assert!(!ls.can_advance());
        assert_eq!(ls.missing_players(), vec![1]);
        ls.submit(1, 0, vec![2, 3]).unwrap();
        let t = ls.advance().unwrap();
        assert_eq!(t.tick, 0);
        assert_eq!(t.commands, vec![vec![1], vec![2, 3]]);
    }

    #[test]
    fn out_of_order_arrival() {
        let mut ls: Lockstep<u8> = Lockstep::new(2, 0);
        ls.submit(1, 1, vec![11]).unwrap();
        ls.submit(0, 1, vec![10]).unwrap();
        ls.submit(0, 0, vec![]).unwrap();
        ls.submit(1, 0, vec![]).unwrap();
        assert_eq!(ls.advance().unwrap().tick, 0);
        assert_eq!(ls.advance().unwrap().commands, vec![vec![10], vec![11]]);
    }

    #[test]
    fn next_input_tick_tracks_gaps() {
        let mut ls: Lockstep<u8> = Lockstep::new(1, 2);
        assert_eq!(ls.next_input_tick(0), Ok(2));
        ls.submit(0, 2, vec![]).unwrap();
        assert_eq!(ls.next_input_tick(0), Ok(3));
        ls.submit(0, 4, vec![]).unwrap(); // gap at 3
        assert_eq!(ls.next_input_tick(0), Ok(3));
        ls.submit(0, 3, vec![]).unwrap();
        assert_eq!(ls.next_input_tick(0), Ok(5));
    }

    #[test]
    fn needs_input_fills_window_then_stops() {
        let mut ls: Lockstep<u8> = Lockstep::new(2, 2);
        // window is ticks 2..=2 at current 0
        assert_eq!(ls.needs_input(0), Ok(true));
        ls.submit(0, 2, vec![]).unwrap();
        assert_eq!(ls.needs_input(0), Ok(false));
        ls.advance().unwrap(); // tick 0 (prefilled)
        assert_eq!(ls.needs_input(0), Ok(true));
        assert_eq!(ls.next_input_tick(0), Ok(3));
    }

    #[test]
    fn local_loop_never_duplicates_or_skips() {
        // One input per frame, advancing whenever possible, for many frames.
        let mut ls: Lockstep<u8> = Lockstep::new(1, 3);
        for _ in 0..1000 {
            if ls.needs_input(0).unwrap() {
                let t = ls.next_input_tick(0).unwrap();
                ls.submit(0, t, vec![]).unwrap();
            }
            while ls.advance().is_some() {}
        }
        assert!(ls.current_tick() >= 999);
    }

    #[test]
    fn rejects_bad_input() {
        let mut ls: Lockstep<u8> = Lockstep::new(2, 1).with_max_ahead(10);
        assert_eq!(
            ls.submit(5, 1, vec![]),
            Err(LockstepError::UnknownPlayer(5))
        );
        assert_eq!(
            ls.submit(0, 0, vec![]),
            Err(LockstepError::DuplicateInput { player: 0, tick: 0 })
        );
        assert_eq!(
            ls.submit(0, 11, vec![]),
            Err(LockstepError::TickTooFarAhead { tick: 11, max: 10 })
        );
        ls.advance().unwrap();
        assert_eq!(
            ls.submit(0, 0, vec![]),
            Err(LockstepError::TickInPast {
                tick: 0,
                current: 1
            })
        );
    }

    #[test]
    fn hash_checks() {
        let mut ls: Lockstep<u8> = Lockstep::new(2, 0);
        assert_eq!(ls.record_hash(0, 5, 0xAA), Ok(HashCheck::Pending));
        assert_eq!(
            ls.record_hash(1, 5, 0xAA),
            Ok(HashCheck::InSync {
                tick: 5,
                hash: 0xAA
            })
        );
        assert_eq!(ls.first_desync(), None);

        ls.record_hash(0, 9, 1).unwrap();
        assert_eq!(
            ls.record_hash(1, 9, 2),
            Ok(HashCheck::Desync {
                tick: 9,
                hashes: vec![1, 2]
            })
        );
        ls.record_hash(0, 7, 1).unwrap();
        ls.record_hash(1, 7, 2).unwrap();
        assert_eq!(ls.first_desync(), Some(7));
        assert_eq!(
            ls.record_hash(0, 7, 1),
            Ok(HashCheck::Pending),
            "checked ticks are dropped, so a late repeat starts a new row"
        );
        assert_eq!(
            ls.record_hash(0, 7, 1),
            Err(LockstepError::DuplicateHash { player: 0, tick: 7 })
        );
    }
}
