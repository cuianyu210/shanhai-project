use shanhai_project::{cards::CardKind, combat::*};

fn play(b: &mut DemoCombat, kind: CardKind) {
    let id = b
        .snapshot()
        .zones
        .hand
        .into_iter()
        .find(|id| b.card_kind(*id) == Some(kind))
        .unwrap();
    b.submit_card(id, kind.target()).unwrap();
    b.advance_time(4.).unwrap();
}
#[test]
fn first_turn_keeps_real_health_and_retains_the_next_combo() {
    let mut b = DemoCombat::new_tutorial(42);
    play(&mut b, CardKind::HiddenClaw);
    assert_eq!(
        b.snapshot().tutorial.unwrap().expected_card(),
        Some(CardKind::TailGuard)
    );
    assert_eq!(b.snapshot().boss.health, 176);
    play(&mut b, CardKind::TailGuard);
    let retained = b.snapshot().zones.hand.clone();
    b.end_turn(1).unwrap();
    b.advance_time(4.).unwrap();
    let s = b.snapshot();
    assert_eq!(
        s.tutorial.unwrap().expected_card(),
        Some(CardKind::FierceClaw)
    );
    assert_eq!(s.turn, 2);
    assert_eq!(s.boss.health, 176);
    assert_eq!(s.ally.spirit, 3);
    assert_eq!(s.ally.status.retain, 0);
    assert_eq!(s.zones.hand.len(), 8);
    assert!(retained.iter().all(|id| s.zones.hand.contains(id)));
}
#[test]
fn invalid_tutorial_actions_never_advance_or_pay() {
    let mut b = DemoCombat::new_tutorial(42);
    let before = b.snapshot();
    let guard = before
        .zones
        .hand
        .iter()
        .copied()
        .find(|id| b.card_kind(*id) == Some(CardKind::TailGuard))
        .unwrap();
    assert_eq!(
        b.submit_card(guard, Target::Ally),
        Err(CombatError::TutorialRestricted)
    );
    let attack = before
        .zones
        .hand
        .iter()
        .copied()
        .find(|id| b.card_kind(*id) == Some(CardKind::HiddenClaw))
        .unwrap();
    assert_eq!(
        b.submit_card(attack, Target::Ally),
        Err(CombatError::InvalidTarget)
    );
    assert!(b.end_turn(1).is_err());
    b.advance_time(120.).unwrap();
    assert_eq!(b.snapshot(), before);
}
