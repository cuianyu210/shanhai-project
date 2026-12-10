use shanhai_project::{cards::CardKind, combat::*};

fn card(b: &DemoCombat, kind: CardKind) -> u64 {
    b.snapshot()
        .zones
        .hand
        .into_iter()
        .find(|id| b.card_kind(*id) == Some(kind))
        .unwrap()
}

#[test]
fn every_lesson_allows_only_the_requested_card_then_formal_play_unlocks() {
    let mut b = DemoCombat::new_tutorial(42);
    for step in 0..12 {
        let before = b.snapshot();
        assert_eq!(before.tutorial.unwrap().step, step);
        let expected = before.tutorial.unwrap().expected_card();
        for id in &before.zones.hand {
            assert_eq!(
                b.can_begin_card_drag(*id),
                expected.is_some() && b.card_kind(*id) == expected
            );
        }
        assert_eq!(
            b.snapshot(),
            before,
            "checking drag permission must not mutate the battle"
        );
        if let Some(kind) = expected {
            b.submit_card(card(&b, kind), kind.target()).unwrap();
            assert!(
                b.snapshot()
                    .zones
                    .hand
                    .iter()
                    .all(|id| !b.can_begin_card_drag(*id))
            );
            for _ in 0..120 {
                b.advance_time(0.05).unwrap();
                if !b.snapshot().tutorial.unwrap().playing {
                    break;
                }
            }
        } else if before.tutorial.unwrap().end_turn_step() {
            b.end_turn(before.turn).unwrap();
            for _ in 0..120 {
                b.advance_time(0.05).unwrap();
                if !b.snapshot().tutorial.unwrap().playing {
                    break;
                }
            }
        } else {
            panic!("unexpected non-action tutorial step");
        }
    }
    assert!(b.snapshot().tutorial.unwrap().is_complete());
    b.advance_time(3.).unwrap();
    assert!(b.snapshot().tutorial.is_none());
    assert!(
        b.snapshot()
            .zones
            .hand
            .iter()
            .all(|id| b.can_begin_card_drag(*id))
    );
}
