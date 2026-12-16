//! Regression: a positive sub-microsecond remainder used to re-enter evolution on the next frame.
use shanhai_project::{
    combat::{BattleResult, CombatError, DemoCombat},
    content::ContentCatalog,
    duel::{DuelCombat, DuelEvent},
};
use std::sync::Arc;

const SEEDS: [u64; 2] = [1797431655638495032, 1797237769536500020];

#[test]
fn end_turn_only_at_60_fps_survives_evolution_with_live_checks() {
    for seed in SEEDS {
        let mut b = DemoCombat::new_opening(seed);
        let mut entered = false;
        let mut next_turn = false;
        for _ in 0..60 * 120 {
            if b.result() != BattleResult::InProgress {
                break;
            }
            if b.can_end_turn() {
                let turn = b.turn();
                b.end_turn(turn).unwrap();
                assert_eq!(b.end_turn(turn), Err(CombatError::Busy));
            }
            b.advance_time(1.0 / 60.0).unwrap();
            if b.turn() == 9 && !entered {
                entered = true;
                let state = b.snapshot();
                assert!(state.evolution_used && state.ally.status.invulnerable);
                assert_eq!(state.zones.hand.len(), 5);
                assert_eq!(state.ally.spirit, 3);
            }
            next_turn |= b.turn() > 9;
        }
        assert!(entered && next_turn, "seed {seed}: expected turns 9 and 10");
        assert_eq!(b.result(), BattleResult::Defeat, "seed {seed}");
        b.advance_time(1. / 60.).unwrap();
        println!("seed {seed}: ended normally on turn {}", b.turn());
    }
}

#[test]
fn evolution_ends_with_no_residual_time_at_any_frame_boundary() {
    let c =
        Arc::new(ContentCatalog::from_json(include_str!("../../content/opening.json")).unwrap());
    for seed in SEEDS {
        for fps in [60, 24, 30, 40, 50, 59, 75, 90, 120, 144, 165, 240, 0] {
            let mut b = DuelCombat::new(c.clone(), "opening.duel", seed).unwrap();
            let mut counts = [0; 4];
            for frame in 0..30_000 {
                if b.result() != BattleResult::InProgress {
                    break;
                }
                if b.can_end_turn() {
                    b.end_turn(b.snapshot().turn).unwrap();
                }
                let dt = if fps == 0 {
                    [0.007, 0.017, 0.011, 0.033, 0.12, 0.004][frame % 6]
                } else {
                    1. / fps as f32
                };
                b.advance(dt).unwrap();
                for e in b.events() {
                    match e {
                        DuelEvent::EvolutionTriggered => counts[0] += 1,
                        DuelEvent::EvolutionStarted => counts[1] += 1,
                        DuelEvent::EvolutionCompleted => {
                            counts[2] += 1;
                            let s = b.snapshot();
                            assert_eq!(s.evolution_remaining, 0., "seed={seed} fps={fps}");
                            assert!(!s.evolving && b.can_end_turn());
                            assert_eq!(s.stage, "zheng.two");
                            assert_eq!(s.turn, 9);
                            assert_eq!((s.zones.hand.len(), s.zones.draw_pile.len()), (5, 15));
                            assert!(b.violations().is_empty());
                        }
                        DuelEvent::Turn(9) => counts[3] += 1,
                        _ => {}
                    }
                }
            }
            assert_eq!(counts, [1; 4], "seed={seed} fps={fps}");
            assert_eq!(b.result(), BattleResult::Defeat);
        }
    }
}
