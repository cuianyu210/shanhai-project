//! Characterization at the public combat seam, captured before the 2026-12-11 refactor.
//! Keep the recorded values fixed during structural changes; intentional rule changes
//! must review these alongside the ordinary, rule-specific behavioral tests.
use shanhai_project::{cards::starter_card_definitions, combat::*};

fn record(hash: &mut u64, value: &impl serde::Serialize) {
    for byte in serde_json::to_vec(value).unwrap() {
        *hash = (*hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
    }
}

fn battle_record(seed: u64, tutorial: bool) -> u64 {
    let mut battle = if tutorial {
        DemoCombat::new_tutorial(seed)
    } else {
        DemoCombat::new(seed)
    };
    let mut hash = 0xcbf29ce484222325;
    for step in 0..1200 {
        let snapshot = battle.snapshot();
        record(&mut hash, &snapshot);
        for definition in starter_card_definitions() {
            record(&mut hash, &battle.card_text(definition.kind));
        }
        if snapshot.battle_result != BattleResult::InProgress && snapshot.tutorial.is_none() {
            break;
        }
        if let Some(choice) = snapshot.pending_choice {
            let id = choice.candidates[(step + seed as usize) % choice.candidates.len()];
            battle.choose_card(choice.id, id).unwrap();
        } else if let Some(t) = snapshot.tutorial {
            if !t.playing && !t.is_complete() {
                if let Some(kind) = t.expected_card() {
                    let id = snapshot
                        .zones
                        .hand
                        .iter()
                        .copied()
                        .find(|id| battle.card_kind(*id) == Some(kind))
                        .unwrap();
                    battle.submit_card(id, kind.target()).unwrap();
                } else {
                    battle.end_turn(snapshot.turn).unwrap();
                }
            }
        } else if snapshot.phase == CombatPhase::Player && snapshot.pending_events == 0 {
            // Vary both decision order and buffering through the same public API.
            let mut ids = snapshot.zones.hand.clone();
            if !ids.is_empty() {
                let shift = (step + seed as usize) % ids.len();
                ids.rotate_left(shift);
            }
            let mut submitted = false;
            for id in ids {
                if battle.can_play_card(id) {
                    battle
                        .submit_card(id, battle.card_kind(id).unwrap().target())
                        .unwrap();
                    submitted = true;
                    if step % 3 != 0 {
                        break;
                    }
                }
            }
            if !submitted {
                battle.end_turn(snapshot.turn).unwrap();
            }
        }
        battle
            .advance_time([0.05, 0.2, 0.85, 1.3, 4.1][step % 5])
            .unwrap();
        record(&mut hash, &battle.drain_events());
        assert!(shanhai_project::diagnostics::snapshot_violations(&battle.snapshot()).is_empty());
    }
    hash
}

#[test]
fn recorded_battles_preserve_states_text_and_event_order() {
    let actual: Vec<_> = [false, true]
        .into_iter()
        .flat_map(|tutorial| {
            [0, 1, 7, 42, 99, 999]
                .into_iter()
                .map(move |seed| battle_record(seed, tutorial))
        })
        .collect();
    assert_eq!(
        actual,
        vec![
            12556202703017672011,
            1363247039077888757,
            7420996197832794889,
            11566583850950682979,
            157465848173496259,
            14136041385052585231,
            17358049949537234226,
            9249428480126621379,
            18026884630933152824,
            14676322409537546138,
            17418979405390125561,
            9158859211632810267
        ],
        "public state, card wording or event order changed from the pre-refactor recording"
    );
}
