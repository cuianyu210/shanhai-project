mod common;
use shanhai_project::cards::CardKind;
use shanhai_project::combat::*;

#[test]
fn thinking_does_not_advance_enemy_or_damage_player() {
    let mut battle = DemoCombat::new(42);
    let before = battle.snapshot();
    battle.advance_time(180.0).unwrap();
    assert_eq!(battle.snapshot().ally, before.ally);
    assert_eq!(battle.snapshot().boss, before.boss);
    assert_eq!(battle.snapshot().global_tick, 0);
}

#[test]
fn three_cards_keep_their_effects_and_award_combo_damage() {
    let recipe = [
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::HornCharge,
    ];
    let mut battle = (0..10000)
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
            recipe.iter().all(|k| {
                b.snapshot()
                    .zones
                    .hand
                    .iter()
                    .any(|id| b.card_kind(*id) == Some(*k))
            })
        })
        .unwrap();
    for kind in recipe {
        let id = battle
            .snapshot()
            .zones
            .hand
            .into_iter()
            .find(|id| battle.card_kind(*id) == Some(kind))
            .unwrap();
        battle.submit_card(id, kind.target()).unwrap();
        battle.advance_time(0.85).unwrap();
    }
    battle.advance_time(1.5).unwrap();
    assert_eq!(battle.snapshot().boss.health, 124, "26 normal + 30 bonus");
}

#[test]
fn ending_turn_executes_enemy_before_refilling_resources() {
    let mut battle = DemoCombat::new(42);
    battle.end_turn(1).unwrap();
    battle.advance_time(0.25).unwrap();
    assert_eq!(
        battle.snapshot().turn,
        1,
        "enemy animation must finish first"
    );
    assert!(battle.submit_card(1, Target::Boss).is_err());
    battle.advance_time(2.0).unwrap();
    assert_eq!(battle.snapshot().ally.health, 48);
    assert_eq!(battle.snapshot().turn, 2);
    assert_eq!(battle.snapshot().ally.spirit, 3);
}

#[test]
fn tutorial_waits_for_correct_action_and_freezes_time() {
    let mut battle = DemoCombat::new_tutorial(42);
    let before = battle.snapshot();
    battle.advance_time(120.0).unwrap();
    assert_eq!(battle.snapshot(), before);
    let id = before
        .zones
        .hand
        .iter()
        .find(|id| battle.card_kind(**id) == Some(CardKind::TailGuard))
        .copied()
        .unwrap();
    assert!(battle.submit_card(id, Target::Ally).is_err());
    assert_eq!(battle.snapshot(), before);
    let attack = before
        .zones
        .hand
        .iter()
        .find(|id| battle.card_kind(**id) == Some(CardKind::HiddenClaw))
        .copied()
        .unwrap();
    battle.submit_card(attack, Target::Boss).unwrap();
    battle.advance_time(10.0).unwrap();
    assert_eq!(battle.snapshot().tutorial.unwrap().step, 1);
    assert_eq!(battle.snapshot().boss.health, 176);
}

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
fn play(b: &mut DemoCombat, kind: CardKind) {
    let id = b
        .snapshot()
        .zones
        .hand
        .into_iter()
        .find(|id| b.card_kind(*id) == Some(kind))
        .unwrap();
    b.submit_card(id, kind.target()).unwrap();
    b.advance_time(0.85).unwrap();
}
#[test]
fn tutorial_all_steps_progress_only_on_success_and_reset() {
    let mut b = DemoCombat::new_tutorial(42);
    for _ in 0..40 {
        let Some(t) = b.snapshot().tutorial else {
            break;
        };
        if t.is_complete() {
            b.advance_time(3.).unwrap();
            break;
        }
        let before = b.snapshot();
        b.advance_time(90.0).unwrap();
        assert_eq!(b.snapshot(), before);
        if let Some(k) = t.expected_card() {
            play(&mut b, k);
            if let Some(c) = b.snapshot().pending_choice {
                b.choose_card(c.id, c.candidates[0]).unwrap();
            }
            b.advance_time(10.0).unwrap();
        } else if t.end_turn_step() {
            b.end_turn(b.snapshot().turn).unwrap();
            b.advance_time(10.0).unwrap();
        } else {
            panic!("unexpected non-action tutorial step");
        }
    }
    assert_eq!(b.snapshot(), DemoCombat::new(42).snapshot());
}
#[test]
fn expired_combo_does_not_award_bonus() {
    let mut b = opening(&[
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::HornCharge,
    ]);
    play(&mut b, CardKind::FierceClaw);
    b.advance_time(5.0).unwrap();
    play(&mut b, CardKind::RedClaw);
    play(&mut b, CardKind::HornCharge);
    b.advance_time(5.0).unwrap();
    assert_eq!(b.snapshot().boss.health, 154);
    assert!(!b.drain_events().contains(&CombatEvent::ComboStarted(
        ComboId::Normal,
        shanhai_project::cards::GrowthStage::One
    )));
}
#[test]
fn locked_combo_keeps_normal_card_effects() {
    let mut b = opening(&[
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::HornCharge,
    ]);
    b.set_combo_unlocked(false);
    for k in [
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::HornCharge,
    ] {
        play(&mut b, k);
    }
    b.advance_time(5.0).unwrap();
    assert_eq!(b.snapshot().boss.health, 154);
}
#[test]
fn combo_weakens_following_enemy_response() {
    let mut b = opening(&[
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::HornCharge,
    ]);
    for k in [
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::HornCharge,
    ] {
        play(&mut b, k);
    }
    b.advance_time(5.0).unwrap();
    b.end_turn(1).unwrap();
    b.advance_time(2.0).unwrap();
    assert_eq!(b.snapshot().ally.health, 58); // 5 - 3, no retroactive immunity
    assert_eq!(b.snapshot().turn, 2);
    assert!(b.snapshot().combo_stack.is_empty());
}
#[test]
fn wrong_order_is_not_silently_rearranged() {
    let mut b = opening(&[
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::HornCharge,
    ]);
    for k in [
        CardKind::RedClaw,
        CardKind::FierceClaw,
        CardKind::HornCharge,
    ] {
        play(&mut b, k);
    }
    b.advance_time(5.0).unwrap();
    assert_eq!(b.snapshot().boss.health, 157);
}
#[test]
fn guard_protects_before_it_is_cleared() {
    let mut b = opening(&[CardKind::TailGuard]);
    play(&mut b, CardKind::TailGuard);
    b.end_turn(1).unwrap();
    b.advance_time(2.0).unwrap();
    assert_eq!(b.snapshot().ally.health, 60);
    assert_eq!(b.snapshot().ally.guard, 0);
}
#[test]
fn healing_caps_and_all_target_requires_play_area() {
    let mut b = opening(&[CardKind::WoundLick, CardKind::FiveTailSweep]);
    play(&mut b, CardKind::WoundLick);
    assert_eq!(b.snapshot().ally.health, 60);
    let id = b
        .snapshot()
        .zones
        .hand
        .into_iter()
        .find(|id| b.card_kind(*id) == Some(CardKind::FiveTailSweep))
        .unwrap();
    let before = b.snapshot();
    assert!(b.submit_card(id, Target::Boss).is_err());
    assert_eq!(b.snapshot(), before);
    play(&mut b, CardKind::FiveTailSweep);
    assert_eq!(b.snapshot().boss.health, 170);
}
#[test]
fn larger_time_step_matches_small_steps_with_actions() {
    let mut a = common::three_attacks(DemoConfig::default());
    let mut b = a.clone();
    for id in common::attacks(&a) {
        let target = a.card_kind(id).unwrap().target();
        a.submit_card(id, target).unwrap();
        b.submit_card(id, target).unwrap();
    }
    a.advance_time(10.0).unwrap();
    for _ in 0..200 {
        b.advance_time(0.05).unwrap();
    }
    assert_eq!(a.snapshot(), b.snapshot());
}
#[test]
fn active_card_remains_reserved_until_impact() {
    let mut b = DemoCombat::new(42);
    let id = b.snapshot().zones.hand[0];
    b.submit_card(id, b.card_kind(id).unwrap().target())
        .unwrap();
    b.advance_time(0.3).unwrap();
    assert!(b.snapshot().reserved_cards.contains(&id));
    assert!(
        b.submit_card(id, b.card_kind(id).unwrap().target())
            .is_err()
    );
    assert!(shanhai_project::diagnostics::snapshot_violations(&b.snapshot()).is_empty());
}
#[test]
fn idle_has_no_defeat_but_repeated_passes_do() {
    let mut b = DemoCombat::new(42);
    b.advance_time(1000.0).unwrap();
    assert_eq!(b.snapshot().ally.health, 60);
    for _ in 0..30 {
        if b.snapshot().battle_result != BattleResult::InProgress {
            break;
        }
        b.end_turn(b.snapshot().turn).unwrap();
        b.advance_time(5.0).unwrap();
    }
    assert_eq!(b.snapshot().battle_result, BattleResult::Defeat);
    let s = b.snapshot();
    b.advance_time(20.0).unwrap();
    assert_eq!(b.snapshot(), s);
}

#[test]
fn phase_change_preserves_current_telegraph_and_shield_expires_on_enemy_action() {
    let mut b = DemoCombat::with_config(
        42,
        DemoConfig {
            boss_health: 121,
            opening_counter: 99,
            ..DemoConfig::default()
        },
    );
    play(&mut b, CardKind::RedClaw);
    assert_eq!(b.snapshot().boss.next_move, BossMove::ScorchPounce);
    assert_eq!(
        b.snapshot().boss.pending_phase,
        Some(BossPhase::BorrowingLight)
    );
    b.end_turn(1).unwrap();
    b.advance_time(2.0).unwrap();
    assert_eq!(b.snapshot().boss.next_move, BossMove::BorrowFusang);
    b.end_turn(2).unwrap();
    b.advance_time(2.0).unwrap();
    assert_eq!(b.snapshot().boss.guard, 8);
    assert_eq!(b.snapshot().boss.next_move, BossMove::ThreeLegFlurry);
    b.end_turn(3).unwrap();
    b.advance_time(0.3).unwrap();
    assert_eq!(
        b.snapshot().boss.guard,
        8,
        "guard remains before enemy impact"
    );
    b.advance_time(0.3).unwrap();
    assert_eq!(b.snapshot().boss.guard, 0);
}
#[test]
fn flurry_hits_are_timed_and_radiance_consumes_once() {
    let mut b = DemoCombat::with_config(
        42,
        DemoConfig {
            boss_health: 121,
            opening_counter: 99,
            ..DemoConfig::default()
        },
    );
    play(&mut b, CardKind::RedClaw);
    for turn in [1, 2] {
        b.end_turn(turn).unwrap();
        b.advance_time(2.0).unwrap();
    }
    let hp = b.snapshot().ally.health;
    b.end_turn(3).unwrap();
    b.advance_time(0.5).unwrap();
    assert_eq!(b.snapshot().ally.health, hp - 4);
    assert_eq!(b.snapshot().boss.status.radiance, 1);
    b.advance_time(0.3).unwrap();
    assert_eq!(b.snapshot().ally.health, hp - 8);
    b.advance_time(1.0).unwrap();
    assert_eq!(b.snapshot().ally.health, hp - 12);
    assert_eq!(b.snapshot().boss.status.radiance, 0);
}
#[test]
fn final_phase_big_attack_exposes_then_rest_does_no_damage() {
    let mut b = DemoCombat::with_config(
        42,
        DemoConfig {
            boss_health: 61,
            opening_counter: 99,
            ..DemoConfig::default()
        },
    );
    play(&mut b, CardKind::RedClaw);
    b.end_turn(1).unwrap();
    b.advance_time(2.0).unwrap();
    assert_eq!(b.snapshot().boss.next_move, BossMove::Sunfire);
    let hp = b.snapshot().ally.health;
    b.end_turn(2).unwrap();
    b.advance_time(2.0).unwrap();
    assert_eq!(b.snapshot().ally.health, hp - 12);
    assert_eq!(b.snapshot().boss.status.exposed, 2);
    assert_eq!(b.snapshot().boss.next_move, BossMove::FoldedWingRest);
    b.end_turn(3).unwrap();
    b.advance_time(2.0).unwrap();
    assert_eq!(b.snapshot().ally.health, hp - 12);
}

#[test]
fn manual_end_queued_behind_cards_waits_for_associated_enemy_response() {
    let mut b = common::three_attacks(DemoConfig::default());
    for id in common::attacks(&b) {
        b.submit_card(id, b.card_kind(id).unwrap().target())
            .unwrap();
    }
    b.end_turn(1).unwrap();
    b.advance_time(8.0).unwrap();
    let events = b.drain_events();
    let turn = events
        .iter()
        .position(|e| matches!(e, CombatEvent::TurnStarted(2)))
        .unwrap();
    assert!(
        !events[turn + 1..]
            .iter()
            .any(|e| matches!(e, CombatEvent::BossActed(_))),
        "old-turn enemy actions must finish before refilling the new turn"
    );
}
