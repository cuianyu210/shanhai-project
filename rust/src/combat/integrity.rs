//! Detect edits between live model transactions. Presentation events are drained
//! independently and the advisor runs its own DuelCombat clones.
use super::{CombatError, DemoCombat};
use std::hash::{BuildHasher, Hash, Hasher, RandomState};

#[derive(Clone)]
pub(super) struct Guard {
    keys: RandomState,
    expected: Option<u64>,
}

impl DemoCombat {
    pub(super) fn protect_live_state(&mut self) {
        // Separate from the seeded gameplay RNG, including during tutorial exit.
        let keys = RandomState::new();
        let expected = Some(self.live_digest(&keys));
        self.integrity = Some(Guard { keys, expected });
    }

    fn live_digest(&self, keys: &RandomState) -> u64 {
        let mut h = keys.build_hasher();
        self.duel.is_some().hash(&mut h);
        if let Some(duel) = &self.duel {
            duel.hash_live_state(&mut h);
        } else {
            self.ally.hash(&mut h);
            self.boss.hash(&mut h);
            self.cards.hash(&mut h);
            self.zones.hash(&mut h);
            self.rng.hash(&mut h);
            self.turn.hash(&mut h);
            self.battle_result.hash(&mut h);
            self.pending_choice.hash(&mut h);
            self.event_queue.hash(&mut h);
            self.ending_turn.hash(&mut h);
            self.boss_action_queued.hash(&mut h);
            self.execution_elapsed.to_bits().hash(&mut h);
            self.submitted.len().hash(&mut h);
            for (id, time) in &self.submitted {
                (id, time.to_bits()).hash(&mut h);
            }
            self.active
                .map(|a| (a.command, a.age.to_bits(), a.impacted, a.hits))
                .hash(&mut h);
            self.tutorial.map(|t| (t.step, t.playing)).hash(&mut h);
            self.tutorial_finish_remaining.to_bits().hash(&mut h);
            self.combo.stack().hash(&mut h);
            self.combo.used().hash(&mut h);
            self.combo.unlocked().hash(&mut h);
            self.combo_modifier.hash(&mut h);
            self.clock.to_bits().hash(&mut h);
            self.seed.hash(&mut h);
            self.runtime_tutorial.hash(&mut h);
        }
        h.finish()
    }

    pub(super) fn checked_update<T>(
        &mut self,
        update: impl FnOnce(&mut Self) -> T,
    ) -> Result<T, CombatError> {
        let Some(guard) = &self.integrity else {
            // Legacy regression fixtures and offline balance simulations.
            return Ok(update(self));
        };
        if guard.expected != Some(self.live_digest(&guard.keys)) {
            // Never accept the edited state as a new baseline, even on a later call.
            self.integrity.as_mut().unwrap().expected = None;
            return Err(CombatError::IntegrityMismatch);
        }
        let result = update(self);
        // A successful tutorial transition replaces the entire model, including its keys.
        if let Some(guard) = &self.integrity {
            let expected = self.live_digest(&guard.keys);
            self.integrity.as_mut().unwrap().expected = Some(expected);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn integrity_rejects_in_range_edit_before_advance() {
        let mut b = DemoCombat::new_runtime_tutorial(41);
        b.ally.health -= 1;
        assert_eq!(b.advance_time(0.05), Err(CombatError::IntegrityMismatch));
    }

    #[test]
    fn integrity_rejects_out_of_band_duel_request() {
        let mut b = DemoCombat::new_opening(41);
        b.duel.as_mut().unwrap().end_turn(1).unwrap();
        assert_eq!(b.advance_time(0.05), Err(CombatError::IntegrityMismatch));
    }

    #[test]
    fn integrity_latches_failure_and_blocks_every_command() {
        let mut b = DemoCombat::new_runtime_tutorial(42);
        let id = b.zones.hand[0];
        b.ally.spirit += 1;
        assert_eq!(
            b.submit_card(id, Target::Boss),
            Err(CombatError::IntegrityMismatch)
        );
        b.ally.spirit -= 1;
        assert_eq!(b.choose_card(1, id), Err(CombatError::IntegrityMismatch));
        assert_eq!(b.end_turn(1), Err(CombatError::IntegrityMismatch));
        assert_eq!(b.advance_time(0.1), Err(CombatError::IntegrityMismatch));
        assert!(b.event_queue.is_empty());
    }

    #[test]
    fn integrity_checks_card_order_and_status() {
        let mut b = DemoCombat::new_runtime_tutorial(42);
        b.zones.hand.swap(0, 1);
        assert_eq!(b.end_turn(1), Err(CombatError::IntegrityMismatch));
        let mut b = DemoCombat::new_runtime_tutorial(42);
        b.ally.status.invulnerable = true;
        assert_eq!(b.choose_card(1, 1), Err(CombatError::IntegrityMismatch));
    }

    #[test]
    fn integrity_allows_transition_rejection_event_drain_and_advisor() {
        let mut b = DemoCombat::new_runtime_tutorial(42);
        b.advance_time(0.1).unwrap();
        b.start_formal_battle();
        assert_eq!(
            b.submit_card(u64::MAX, Target::Boss),
            Err(CombatError::InvalidTarget)
        );
        let duel = b.duel.as_mut().unwrap();
        let _ = crate::duel::forecast::recommend(duel, 2);
        duel.events();
        b.end_turn(1).unwrap();
        b.advance_time(3.).unwrap();
        assert_eq!(b.turn(), 2);
    }
}
