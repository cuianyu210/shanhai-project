use shanhai_project::{cards::CardKind, combat::*};
fn opening(kinds: &[CardKind]) -> DemoCombat {
    (0..10000)
        .map(|seed| {
            DemoCombat::with_config(
                seed,
                DemoConfig {
                    opening_counter: 99,
                    ..DemoConfig::default()
                },
            )
        })
        .find(|b| {
            kinds.iter().all(|k| {
                b.snapshot()
                    .zones
                    .hand
                    .iter()
                    .any(|id| b.card_kind(*id) == Some(*k))
            })
        })
        .unwrap()
}
fn card(b: &DemoCombat, k: CardKind) -> u64 {
    b.snapshot()
        .zones
        .hand
        .into_iter()
        .find(|id| b.card_kind(*id) == Some(k))
        .unwrap()
}
fn play(b: &mut DemoCombat, k: CardKind) {
    b.submit_card(card(b, k), k.target()).unwrap();
    b.advance_time(0.85).unwrap();
}
#[test]
fn playable_feedback_matches_payment_reservations_and_choice_targets() {
    use CardKind::*;
    let mut b = opening(&[BurnThought, GatherEssence, FierceClaw, RedClaw, TailGuard]);
    let check = |b: &DemoCombat| {
        let before = b.snapshot();
        for id in &before.zones.hand {
            let mut probe = b.clone();
            assert_eq!(
                b.can_play_card(*id),
                probe
                    .submit_card(*id, b.card_kind(*id).unwrap().target())
                    .is_ok()
            );
        }
        assert_eq!(
            b.snapshot(),
            before,
            "feedback queries must not change state"
        );
    };
    check(&b);
    for k in [GatherEssence, FierceClaw, RedClaw, TailGuard] {
        let id = card(&b, k);
        b.submit_card(id, k.target()).unwrap();
        assert!(
            !b.can_play_card(id),
            "a reserved card cannot glow as playable"
        );
        check(&b);
        b.advance_time(0.85).unwrap();
    }
    let burn = card(&b, BurnThought);
    assert!(b.available_energy() >= BurnThought.cost());
    assert!(b.can_begin_card_drag(burn));
    assert!(!b.can_play_card(burn), "no other card remains to exhaust");
    check(&b);

    let mut empty_energy = opening(&[HornCharge, RedClaw, GatherEssence]);
    play(&mut empty_energy, HornCharge);
    play(&mut empty_energy, RedClaw);
    assert_eq!(empty_energy.available_energy(), 0);
    assert!(empty_energy.can_play_card(card(&empty_energy, GatherEssence)));
    check(&empty_energy);
    empty_energy.end_turn(1).unwrap();
    assert!(
        empty_energy
            .snapshot()
            .zones
            .hand
            .iter()
            .all(|id| !empty_energy.can_play_card(*id))
    );
}
#[test]
fn real_costs_reserve_before_payment_and_zero_energy_never_auto_passes() {
    let mut b = opening(&[
        CardKind::HornCharge,
        CardKind::FiveTailWall,
        CardKind::RedClaw,
    ]);
    b.submit_card(card(&b, CardKind::HornCharge), Target::Boss)
        .unwrap();
    assert!(
        b.submit_card(card(&b, CardKind::FiveTailWall), Target::Ally)
            .is_err()
    );
    b.advance_time(0.85).unwrap();
    assert_eq!(b.snapshot().ally.spirit, 1);
    play(&mut b, CardKind::RedClaw);
    b.advance_time(30.0).unwrap();
    assert_eq!(b.snapshot().ally.spirit, 0);
    assert_eq!(b.snapshot().turn, 1);
    assert_eq!(b.snapshot().boss.health, 160);
}

#[test]
fn gain_energy_overflows_only_this_turn_and_exhausts() {
    let mut b = opening(&[CardKind::GatherEssence]);
    let energy_card = card(&b, CardKind::GatherEssence);
    play(&mut b, CardKind::GatherEssence);
    assert_eq!(b.snapshot().ally.spirit, 5);
    assert_eq!(b.snapshot().ally.status.exposed, 1);
    assert!(b.snapshot().zones.exhausted.contains(&energy_card));
    assert!(shanhai_project::diagnostics::snapshot_violations(&b.snapshot()).is_empty());
    b.end_turn(1).unwrap();
    b.advance_time(2.0).unwrap();
    assert_eq!(b.snapshot().ally.spirit, 3);
}
#[test]
fn wind_draws_three_then_blocks_further_draws_without_blocking_damage() {
    let mut b = opening(&[CardKind::ReadTheWind, CardKind::TrailPounce]);
    let wind = card(&b, CardKind::ReadTheWind);
    play(&mut b, CardKind::ReadTheWind);
    assert_eq!(b.snapshot().zones.hand.len(), 7);
    assert!(b.snapshot().zones.exhausted.contains(&wind));
    play(&mut b, CardKind::TrailPounce);
    assert_eq!(b.snapshot().zones.hand.len(), 6);
    assert_eq!(b.snapshot().boss.health, 177);
}
#[test]
fn scry_reveals_three_and_places_unchosen_cards_at_bottom_in_order() {
    let mut b = opening(&[CardKind::FindOpening]);
    let source = card(&b, CardKind::FindOpening);
    let before = b.snapshot();
    let expected = before
        .zones
        .draw_pile
        .iter()
        .rev()
        .take(3)
        .copied()
        .collect::<Vec<_>>();
    play(&mut b, CardKind::FindOpening);
    let c = b.snapshot().pending_choice.unwrap();
    assert_eq!(c.candidates, expected);
    assert!(b.end_turn(1).is_err());
    assert_eq!(b.snapshot().global_tick, 0);
    assert!(b.choose_card(c.id, source).is_err());
    b.choose_card(c.id, c.candidates[1]).unwrap();
    assert!(b.choose_card(c.id, c.candidates[1]).is_err());
    let s = b.snapshot();
    assert!(s.zones.hand.contains(&expected[1]));
    assert_eq!(&s.zones.draw_pile[..2], &[expected[2], expected[0]]);
    assert!(s.zones.discard_pile.contains(&source));
    assert_eq!(s.global_tick, 1);
    assert!(shanhai_project::diagnostics::snapshot_violations(&s).is_empty());
}
#[test]
fn exhaust_choice_consumes_other_card_then_draws_without_recycling_itself() {
    let mut b = opening(&[CardKind::BurnThought, CardKind::TailGuard]);
    let source = card(&b, CardKind::BurnThought);
    let fodder = card(&b, CardKind::TailGuard);
    play(&mut b, CardKind::BurnThought);
    let c = b.snapshot().pending_choice.unwrap();
    assert!(!c.candidates.contains(&source));
    b.choose_card(c.id, fodder).unwrap();
    let s = b.snapshot();
    assert_eq!(s.zones.hand.len(), 5);
    assert!(s.zones.exhausted.contains(&fodder));
    assert!(s.zones.discard_pile.contains(&source));
    assert!(!s.zones.hand.contains(&source));
    assert!(shanhai_project::diagnostics::snapshot_violations(&s).is_empty());
}
#[test]
fn support_before_opener_does_not_poison_combo_and_interruption_clears_immediately() {
    let mut b = opening(&[
        CardKind::GatherEssence,
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::HornCharge,
    ]);
    play(&mut b, CardKind::GatherEssence);
    assert!(b.snapshot().combo_stack.is_empty());
    for k in [
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::HornCharge,
    ] {
        play(&mut b, k);
    }
    b.advance_time(2.0).unwrap();
    assert_eq!(b.snapshot().boss.health, 124);
    assert!(b.snapshot().combo_used);
    let mut c = opening(&[CardKind::FierceClaw, CardKind::TailGuard]);
    play(&mut c, CardKind::FierceClaw);
    play(&mut c, CardKind::TailGuard);
    assert!(c.snapshot().combo_stack.is_empty());
    assert_eq!(c.snapshot().ally.guard, 6);
}
#[test]
fn zero_energy_can_recover_but_cannot_borrow_pending_recovery() {
    let mut b = opening(&[
        CardKind::HornCharge,
        CardKind::RedClaw,
        CardKind::GatherEssence,
    ]);
    play(&mut b, CardKind::HornCharge);
    play(&mut b, CardKind::RedClaw);
    b.submit_card(card(&b, CardKind::GatherEssence), Target::Ally)
        .unwrap();
    assert_eq!(b.available_energy(), 0);
    b.advance_time(0.85).unwrap();
    assert_eq!(b.available_energy(), 2);
    assert_eq!(b.snapshot().turn, 1);
}
#[test]
fn draw_ban_blocks_scry_but_not_enemy_exposure_and_clears_next_turn() {
    let mut b = opening(&[CardKind::ReadTheWind, CardKind::FindOpening]);
    play(&mut b, CardKind::ReadTheWind);
    let hand = b.snapshot().zones.hand.len();
    play(&mut b, CardKind::FindOpening);
    assert!(b.snapshot().pending_choice.is_none());
    assert_eq!(b.snapshot().boss.status.exposed, 1);
    assert_eq!(b.snapshot().zones.hand.len(), hand - 1);
    b.end_turn(1).unwrap();
    b.advance_time(2.0).unwrap();
    assert!(!b.snapshot().ally.status.no_draw);
}
#[test]
fn waiting_choice_rejects_play_and_preserves_paid_card_and_all_zones() {
    let mut b = opening(&[CardKind::FindOpening, CardKind::RedClaw]);
    play(&mut b, CardKind::FindOpening);
    let s = b.snapshot();
    assert_eq!(s.ally.spirit, 2);
    assert!(
        b.submit_card(card(&b, CardKind::RedClaw), Target::Boss)
            .is_err()
    );
    b.advance_time(120.0).unwrap();
    assert_eq!(b.snapshot(), s);
    assert!(shanhai_project::diagnostics::snapshot_violations(&b.snapshot()).is_empty());
}
#[test]
fn reserved_cards_cannot_be_exhausted_and_exhausted_cards_never_recycle() {
    let mut b = opening(&[CardKind::BurnThought, CardKind::TailGuard]);
    let guard = card(&b, CardKind::TailGuard);
    let burn = card(&b, CardKind::BurnThought);
    b.submit_card(guard, Target::Ally).unwrap();
    b.submit_card(burn, Target::Ally).unwrap();
    b.advance_time(3.0).unwrap();
    let c = b.snapshot().pending_choice.unwrap();
    assert!(!c.candidates.contains(&guard));
    let chosen = c.candidates[0];
    b.choose_card(c.id, chosen).unwrap();
    b.advance_time(1.0).unwrap();
    for _ in 0..6 {
        if b.snapshot().battle_result != BattleResult::InProgress {
            break;
        }
        b.end_turn(b.snapshot().turn).unwrap();
        b.advance_time(2.0).unwrap();
        assert!(!b.snapshot().zones.hand.contains(&chosen));
        assert!(shanhai_project::diagnostics::snapshot_violations(&b.snapshot()).is_empty());
    }
}
#[test]
fn wrong_selection_card_breaks_combo_before_waiting_for_choice() {
    let mut b = opening(&[CardKind::FierceClaw, CardKind::FindOpening]);
    play(&mut b, CardKind::FierceClaw);
    play(&mut b, CardKind::FindOpening);
    assert!(b.snapshot().pending_choice.is_some());
    assert!(b.snapshot().combo_stack.is_empty());
}
#[test]
fn selection_card_locks_inputs_before_impact_to_preserve_choice_candidates() {
    let mut b = opening(&[CardKind::BurnThought, CardKind::RedClaw]);
    b.submit_card(card(&b, CardKind::BurnThought), Target::Ally)
        .unwrap();
    b.advance_time(0.3).unwrap();
    assert!(
        b.submit_card(card(&b, CardKind::RedClaw), Target::Boss)
            .is_err()
    );
    assert!(b.end_turn(1).is_err());
}
#[test]
fn completed_combo_cannot_restart_until_new_allied_turn() {
    let mut b = (0..10000)
        .map(|seed| {
            DemoCombat::with_config(
                seed,
                DemoConfig {
                    opening_counter: 99,
                    ..DemoConfig::default()
                },
            )
        })
        .find(|b| {
            let hand = b.snapshot().zones.hand;
            hand.iter()
                .filter(|id| b.card_kind(**id) == Some(CardKind::FierceClaw))
                .count()
                == 2
                && [CardKind::RedClaw, CardKind::HornCharge]
                    .iter()
                    .all(|k| hand.iter().any(|id| b.card_kind(*id) == Some(*k)))
        })
        .unwrap();
    b.set_recipe_unlocked(ComboId::Ultimate, false);
    for k in [
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::HornCharge,
    ] {
        play(&mut b, k);
    }
    b.advance_time(2.0).unwrap();
    assert!(b.snapshot().combo_used);
    play(&mut b, CardKind::FierceClaw);
    assert!(b.snapshot().combo_stack.is_empty());
    assert_eq!(b.snapshot().ally.status.hunt, 2);
    assert_eq!(
        b.drain_events()
            .iter()
            .filter(|e| **e
                == CombatEvent::ComboStarted(
                    ComboId::Normal,
                    shanhai_project::cards::GrowthStage::One
                ))
            .count(),
        1
    );
    b.end_turn(1).unwrap();
    b.advance_time(2.0).unwrap();
    assert!(!b.snapshot().combo_used);
}
