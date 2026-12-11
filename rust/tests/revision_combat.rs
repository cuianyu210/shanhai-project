use shanhai_project::{cards::CardKind, combat::*};

#[test]
fn aggregate_unlock_query_tracks_individual_recipe_configuration() {
    let mut battle = DemoCombat::new(42);
    battle.set_recipe_unlocked(ComboId::Ultimate, false);
    assert!(!battle.snapshot().combo_unlocked);
    assert_eq!(battle.snapshot().combos_unlocked, [true, false, true, true]);
    battle.set_recipe_unlocked(ComboId::Ultimate, true);
    assert!(battle.snapshot().combo_unlocked);
}

fn opening(kinds: &[CardKind], config: DemoConfig) -> DemoCombat {
    (0..100_000)
        .map(|seed| DemoCombat::with_config(seed, config))
        .find(|b| {
            let mut available = b.snapshot().zones.hand;
            kinds.iter().all(|k| {
                if let Some(i) = available.iter().position(|id| b.card_kind(*id) == Some(*k)) {
                    available.remove(i);
                    true
                } else {
                    false
                }
            })
        })
        .expect("requested opening exists")
}
fn id(b: &DemoCombat, kind: CardKind) -> u64 {
    b.snapshot()
        .zones
        .hand
        .into_iter()
        .find(|id| b.card_kind(*id) == Some(kind))
        .unwrap()
}
fn play(b: &mut DemoCombat, kind: CardKind) {
    b.submit_card(id(b, kind), kind.target()).unwrap();
    b.advance_time(0.85).unwrap();
}

#[test]
fn earlier_enemy_response_cannot_be_skipped_by_buffering_a_lethal_card() {
    let mut battle = opening(
        &[CardKind::RedClaw, CardKind::RedClaw],
        DemoConfig {
            ally_health: 1,
            boss_health: 8,
            opening_counter: 1,
        },
    );
    let attacks: Vec<_> = battle
        .snapshot()
        .zones
        .hand
        .into_iter()
        .filter(|id| battle.card_kind(*id) == Some(CardKind::RedClaw))
        .collect();
    battle.submit_card(attacks[0], Target::Boss).unwrap();
    battle.submit_card(attacks[1], Target::Boss).unwrap();
    battle.advance_time(5.0).unwrap();
    assert_eq!(battle.snapshot().battle_result, BattleResult::Defeat);
    assert_eq!(battle.snapshot().boss.health, 2);
}

#[test]
fn preparation_cards_keep_the_whole_hand_and_new_draws_until_each_charge_expires() {
    let mut b = opening(
        &[
            CardKind::HiddenClaw,
            CardKind::CoiledResolve,
            CardKind::ReadTheWind,
        ],
        DemoConfig {
            opening_counter: 99,
            ..DemoConfig::default()
        },
    );
    play(&mut b, CardKind::HiddenClaw);
    play(&mut b, CardKind::CoiledResolve);
    assert_eq!(b.snapshot().ally.guard, 4);
    assert_eq!(b.snapshot().ally.status.retain, 2);
    let kept = b.snapshot().zones.hand;
    b.end_turn(1).unwrap();
    b.advance_time(3.0).unwrap();
    assert!(kept.iter().all(|id| b.snapshot().zones.hand.contains(id)));
    assert_eq!(b.snapshot().zones.hand.len(), 8);
    assert_eq!(b.snapshot().ally.status.retain, 1);
    assert_eq!(b.snapshot().ally.spirit, 3);
    assert_eq!(b.snapshot().ally.guard, 0);
    play(&mut b, CardKind::ReadTheWind);
    assert_eq!(b.snapshot().zones.hand.len(), 10);
    let full = b.snapshot().zones.hand;
    let draw = b.snapshot().zones.draw_pile;
    b.end_turn(2).unwrap();
    b.advance_time(3.0).unwrap();
    assert_eq!(b.snapshot().zones.hand, full);
    assert_eq!(b.snapshot().zones.draw_pile, draw);
    assert_eq!(b.snapshot().ally.status.retain, 0);
    b.end_turn(3).unwrap();
    b.advance_time(3.0).unwrap();
    assert_eq!(b.snapshot().zones.hand.len(), 5);
    assert!(shanhai_project::diagnostics::snapshot_violations(&b.snapshot()).is_empty());
}

#[test]
fn shared_opener_branches_into_only_the_ultimate_and_locks_new_commands() {
    let mut b = opening(
        &[
            CardKind::GatherEssence,
            CardKind::FierceClaw,
            CardKind::RedClaw,
            CardKind::FiveTailSweep,
            CardKind::HornCharge,
        ],
        DemoConfig {
            opening_counter: 99,
            ..DemoConfig::default()
        },
    );
    play(&mut b, CardKind::GatherEssence);
    play(&mut b, CardKind::FierceClaw);
    play(&mut b, CardKind::RedClaw);
    play(&mut b, CardKind::FiveTailSweep);
    assert!(
        !b.drain_events()
            .iter()
            .any(|e| matches!(e, CombatEvent::ComboStarted(_, _)))
    );
    b.submit_card(id(&b, CardKind::HornCharge), Target::Boss)
        .unwrap();
    b.advance_time(0.95).unwrap();
    assert!(b.snapshot().ultimate_active);
    assert_eq!(b.end_turn(1), Err(CombatError::Busy));
    b.advance_time(3.0).unwrap();
    assert_eq!(b.snapshot().boss.health, 24);
    assert_eq!(b.snapshot().ally.spirit, 0);
    let combos: Vec<_> = b
        .drain_events()
        .into_iter()
        .filter_map(|e| {
            if let CombatEvent::ComboStarted(id, _) = e {
                Some(id)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(combos, vec![ComboId::Ultimate]);
    assert_eq!(b.snapshot().combos_used, [false, true, false, false]);
    assert_eq!(b.snapshot().boss.status.stun, 1);
}

#[test]
fn enemy_preview_accounts_for_exposed_and_shield_before_payment() {
    let mut b = opening(
        &[CardKind::GatherEssence, CardKind::TailGuard],
        DemoConfig {
            opening_counter: 99,
            ..DemoConfig::default()
        },
    );
    play(&mut b, CardKind::GatherEssence);
    play(&mut b, CardKind::TailGuard);
    assert_eq!(b.snapshot().enemy_preview.hits, vec![8]);
    assert_eq!(b.snapshot().enemy_preview.blocked, 6);
    assert_eq!(b.snapshot().enemy_preview.health_loss, 2);
    b.end_turn(1).unwrap();
    b.advance_time(3.0).unwrap();
    assert_eq!(b.snapshot().ally.health, 58);
}

#[test]
fn basic_tutorial_continues_to_combo_without_resetting_or_running_a_clock() {
    let mut b = DemoCombat::new_tutorial(42);
    play(&mut b, CardKind::HiddenClaw);
    b.advance_time(2.).unwrap();
    let hp = b.snapshot().boss.health;
    play(&mut b, CardKind::TailGuard);
    b.advance_time(2.).unwrap();
    b.end_turn(1).unwrap();
    b.advance_time(3.).unwrap();
    assert_eq!(b.snapshot().boss.health, hp);
    assert_eq!(
        b.snapshot().tutorial.unwrap().expected_card(),
        Some(CardKind::FierceClaw)
    );
    let before = b.snapshot();
    b.advance_time(30.).unwrap();
    assert_eq!(b.snapshot(), before);
}

#[test]
fn independently_used_normal_recipe_does_not_disable_ultimate_or_restart_on_wrong_opener() {
    let mut b = opening(
        &[
            CardKind::FierceClaw,
            CardKind::FierceClaw,
            CardKind::RedClaw,
            CardKind::HornCharge,
        ],
        DemoConfig {
            opening_counter: 99,
            ..Default::default()
        },
    );
    play(&mut b, CardKind::FierceClaw);
    play(&mut b, CardKind::RedClaw);
    play(&mut b, CardKind::HornCharge);
    b.advance_time(2.0).unwrap();
    assert_eq!(b.snapshot().combos_used, [true, false, false, false]);
    play(&mut b, CardKind::FierceClaw);
    assert_eq!(b.snapshot().combo_stack, vec![CardKind::FierceClaw]);
    b.end_turn(1).unwrap();
    b.advance_time(3.0).unwrap();
    assert_eq!(b.snapshot().combos_used, [false, false, false, false]);
    let mut c = opening(
        &[CardKind::FierceClaw, CardKind::FierceClaw],
        DemoConfig {
            opening_counter: 99,
            ..Default::default()
        },
    );
    play(&mut c, CardKind::FierceClaw);
    play(&mut c, CardKind::FierceClaw);
    assert!(c.snapshot().combo_stack.is_empty());
}

#[test]
fn queued_end_turn_survives_ultimate_but_cannot_overtake_its_enemy_response() {
    let mut b = opening(
        &[
            CardKind::GatherEssence,
            CardKind::FierceClaw,
            CardKind::RedClaw,
            CardKind::FiveTailSweep,
            CardKind::HornCharge,
        ],
        DemoConfig {
            opening_counter: 5,
            ..Default::default()
        },
    );
    play(&mut b, CardKind::GatherEssence);
    for k in [
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::FiveTailSweep,
        CardKind::HornCharge,
    ] {
        b.submit_card(id(&b, k), k.target()).unwrap();
    }
    b.end_turn(1).unwrap();
    b.advance_time(12.0).unwrap();
    assert_eq!(b.snapshot().turn, 2);
    assert_eq!(b.snapshot().boss.health, 24);
    let events = b.drain_events();
    let turn = events
        .iter()
        .position(|e| matches!(e, CombatEvent::TurnStarted(2)))
        .unwrap();
    assert_eq!(
        events[..turn]
            .iter()
            .filter(|e| matches!(e, CombatEvent::BossActed(_)))
            .count(),
        2
    );
    assert!(
        !events[turn..]
            .iter()
            .any(|e| matches!(e, CombatEvent::BossActed(_)))
    );
}

#[test]
fn lethal_ultimate_stops_later_hits_and_retains_every_card_zone() {
    let mut b = opening(
        &[
            CardKind::GatherEssence,
            CardKind::FierceClaw,
            CardKind::RedClaw,
            CardKind::FiveTailSweep,
            CardKind::HornCharge,
        ],
        DemoConfig {
            boss_health: 40,
            opening_counter: 99,
            ..Default::default()
        },
    );
    for k in [
        CardKind::GatherEssence,
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::FiveTailSweep,
        CardKind::HornCharge,
    ] {
        play(&mut b, k);
    }
    b.drain_events();
    b.advance_time(5.0).unwrap();
    let events = b.drain_events();
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(
                e,
                CombatEvent::Hit {
                    target: Target::Boss,
                    ..
                }
            ))
            .count(),
        1
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| matches!(e, CombatEvent::Finished(_)))
            .count(),
        1
    );
    assert!(shanhai_project::diagnostics::snapshot_violations(&b.snapshot()).is_empty());
    let finished = b.snapshot();
    b.advance_time(30.0).unwrap();
    assert_eq!(b.snapshot(), finished);
}

#[test]
fn a_lethal_draw_attack_does_not_draw_after_victory() {
    let mut b = opening(
        &[CardKind::TrailPounce],
        DemoConfig {
            boss_health: 3,
            opening_counter: 99,
            ..Default::default()
        },
    );
    let draw = b.snapshot().zones.draw_pile;
    play(&mut b, CardKind::TrailPounce);
    assert_eq!(b.snapshot().battle_result, BattleResult::Victory);
    assert_eq!(b.snapshot().zones.draw_pile, draw);
    assert_eq!(b.snapshot().zones.hand.len(), 4);
}

#[test]
fn drawing_at_capacity_leaves_unavailable_draws_in_the_deck_and_scry_conserves_cards() {
    let mut b = opening(
        &[
            CardKind::HiddenClaw,
            CardKind::CoiledResolve,
            CardKind::ReadTheWind,
            CardKind::FindOpening,
        ],
        DemoConfig {
            opening_counter: 99,
            ..Default::default()
        },
    );
    play(&mut b, CardKind::HiddenClaw);
    play(&mut b, CardKind::CoiledResolve);
    for t in [1, 2] {
        b.end_turn(t).unwrap();
        b.advance_time(3.0).unwrap();
    }
    assert_eq!(b.snapshot().zones.hand.len(), 10);
    let draw = b.snapshot().zones.draw_pile.len();
    play(&mut b, CardKind::ReadTheWind);
    assert_eq!(b.snapshot().zones.hand.len(), 10);
    assert_eq!(b.snapshot().zones.draw_pile.len(), draw - 1);
    play(&mut b, CardKind::FindOpening);
    assert!(b.snapshot().pending_choice.is_none());
    assert!(shanhai_project::diagnostics::snapshot_violations(&b.snapshot()).is_empty());
}

#[test]
fn locking_only_ultimate_preserves_the_normal_recipe() {
    let mut b = opening(
        &[
            CardKind::FierceClaw,
            CardKind::RedClaw,
            CardKind::HornCharge,
        ],
        DemoConfig {
            opening_counter: 99,
            ..Default::default()
        },
    );
    b.set_recipe_unlocked(ComboId::Ultimate, false);
    for k in [
        CardKind::FierceClaw,
        CardKind::RedClaw,
        CardKind::HornCharge,
    ] {
        play(&mut b, k);
    }
    b.advance_time(2.0).unwrap();
    assert_eq!(b.snapshot().boss.health, 124);
    assert_eq!(b.snapshot().combos_used, [true, false, false, false]);
    assert_eq!(b.snapshot().combos_unlocked, [true, false, true, true]);
}
