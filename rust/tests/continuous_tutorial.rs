use shanhai_project::{cards::CardKind, combat::*};

#[test]
fn one_continuous_tutorial_teaches_both_combos_then_starts_a_clean_battle() {
    use CardKind::*;
    let actions = [
        Some(HiddenClaw),
        Some(TailGuard),
        None,
        Some(FierceClaw),
        Some(RedClaw),
        Some(HornCharge),
        None,
        Some(GatherEssence),
        Some(FierceClaw),
        Some(RedClaw),
        Some(FiveTailSweep),
        Some(HornCharge),
    ];
    for seed in [0, 42, 999] {
        let mut b = DemoCombat::new_tutorial(seed);
        let mut seen = Vec::new();
        let mut hp = 180;
        for action in actions {
            let before = b.snapshot();
            let t = before.tutorial.expect("Tutorial ended before all lessons");
            assert_eq!(t.expected_card(), action);
            b.advance_time(30.).unwrap();
            assert_eq!(
                b.snapshot(),
                before,
                "Waiting for the next action must be safe"
            );
            if let Some(kind) = action {
                let id = before
                    .zones
                    .hand
                    .iter()
                    .copied()
                    .find(|id| b.card_kind(*id) == Some(kind))
                    .expect("Lesson card must come from the real deck");
                b.submit_card(id, kind.target()).unwrap();
            } else {
                assert!(t.end_turn_step());
                b.end_turn(before.turn).unwrap();
            }
            for _ in 0..120 {
                b.advance_time(0.05).unwrap();
                seen.extend(b.drain_events());
                let s = b.snapshot();
                assert!(shanhai_project::diagnostics::snapshot_violations(&s).is_empty());
                assert!(
                    s.boss.health <= hp,
                    "No hidden health reset between lessons"
                );
                hp = s.boss.health;
                if s.tutorial.is_some_and(|t| !t.playing) {
                    break;
                }
            }
        }
        assert!(seen.iter().any(|e| matches!(
            e,
            CombatEvent::ComboStarted(ComboId::Normal, shanhai_project::cards::GrowthStage::One)
        )));
        assert!(seen.iter().any(|e| matches!(
            e,
            CombatEvent::ComboStarted(ComboId::Ultimate, shanhai_project::cards::GrowthStage::One)
        )));
        let ending = b.snapshot();
        assert_eq!(ending.battle_result, BattleResult::Victory);
        assert!(
            ending.tutorial.is_some(),
            "Allow the last hit to finish visually"
        );
        assert!(
            ending
                .zones
                .hand
                .iter()
                .all(|id| !b.can_begin_card_drag(*id))
        );
        b.advance_time(0.5).unwrap();
        assert!(b.snapshot().tutorial.is_some());
        b.advance_time(3.).unwrap();
        assert_eq!(
            b.snapshot(),
            DemoCombat::new(seed).snapshot(),
            "Formal battle must not inherit tutorial cards, statuses, or seed progression"
        );
    }
}
