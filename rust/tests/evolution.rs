use shanhai_project::cards::{CardKind, GrowthStage};
use shanhai_project::combat::*;

fn pass(b: &mut DemoCombat) {
    b.end_turn(b.snapshot().turn).unwrap();
    b.advance_time(5.).unwrap();
}
fn opening(kinds: &[CardKind], stage: GrowthStage) -> DemoCombat {
    (0..100_000)
        .map(|seed| {
            DemoCombat::with_rules(
                seed,
                DemoConfig {
                    opening_counter: 99,
                    ..DemoConfig::default()
                },
                EncounterRules {
                    starting_stage: stage,
                    ..EncounterRules::TRAINING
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
fn configured(attacks: [i32; 4]) -> DemoCombat {
    DemoCombat::with_rules(
        42,
        DemoConfig::default(),
        EncounterRules {
            attacks,
            ..EncounterRules::FORMAL
        },
    )
}

#[test]
fn formal_encounter_has_pressure_and_low_health_evolution_starts_a_fresh_turn() {
    let mut b = DemoCombat::new(42);
    assert_eq!(b.snapshot().boss.health, 320);
    for _ in 0..7 {
        let turn = b.snapshot().turn;
        b.end_turn(turn).unwrap();
        b.advance_time(5.).unwrap();
    }
    let s = b.snapshot();
    assert_eq!(s.battle_result, BattleResult::InProgress);
    assert_eq!(
        s.ally.health, 39,
        "At 9 HP the next 12 damage is voided, then heal 30"
    );
    assert_eq!(
        s.turn, 8,
        "The old end-turn must not also refill a second time"
    );
    assert_eq!(s.ally.spirit, 3);
    assert_eq!(s.zones.hand.len(), 5);
    assert_eq!(s.zones.draw_pile.len(), 15);
    assert!(s.zones.hand.iter().all(|id| *id > 20));
    assert!(s.zones.discard_pile.is_empty() && s.zones.exhausted.is_empty());
    assert_eq!(s.boss.health, 320);
}

#[test]
fn threshold_is_strict_and_lethal_hits_preserve_pre_hit_health() {
    for (damage, expected, evolves) in [
        (54, 6, false),
        (55, 35, true),
        (60, 60, true),
        (99, 60, true),
    ] {
        let mut b = configured([damage, 0, 0, 0]);
        pass(&mut b);
        assert_eq!(b.snapshot().ally.health, expected);
        assert_eq!(b.snapshot().evolution_used, evolves);
        assert_eq!(b.snapshot().battle_result, BattleResult::InProgress);
    }
    for damage in [6, 20] {
        // Keep the first phase so that the second move is the cry.
        let mut b = DemoCombat::with_rules(
            42,
            DemoConfig::default(),
            EncounterRules {
                attacks: [54, damage, 0, 0],
                phase_thresholds: [120, 60],
                ..EncounterRules::FORMAL
            },
        );
        pass(&mut b);
        pass(&mut b);
        assert_eq!(b.snapshot().ally.health, 36);
        assert_eq!(
            b.snapshot().ally.status.stun,
            0,
            "Triggering cry cannot apply weakness"
        );
    }
}

#[test]
fn invulnerability_covers_new_turn_end_response_but_not_following_turn() {
    let mut b = DemoCombat::with_rules(
        42,
        DemoConfig::default(),
        EncounterRules {
            attacks: [55, 7, 0, 0],
            phase_thresholds: [120, 60],
            ..EncounterRules::FORMAL
        },
    );
    pass(&mut b);
    assert_eq!(b.snapshot().stage, GrowthStage::Two);
    assert!(b.snapshot().ally.status.invulnerable);
    assert_eq!(b.enemy_preview().health_loss, 0);
    pass(&mut b);
    assert_eq!(b.snapshot().ally.health, 35);
    assert_eq!(b.snapshot().ally.status.stun, 0);
    assert!(!b.snapshot().ally.status.invulnerable);
    pass(&mut b);
    assert_eq!(b.snapshot().battle_result, BattleResult::Defeat);
    assert_eq!(b.snapshot().turn, 3);
}

#[test]
fn evolved_card_keeps_its_family_and_uses_the_stronger_damage_and_condition() {
    let mut b = DemoCombat::with_rules(
        42,
        DemoConfig {
            opening_counter: 99,
            ..DemoConfig::default()
        },
        EncounterRules {
            starting_stage: GrowthStage::Two,
            ..EncounterRules::TRAINING
        },
    );
    let id = b
        .snapshot()
        .zones
        .hand
        .iter()
        .copied()
        .find(|id| b.card_kind(*id) == Some(CardKind::RedClaw))
        .unwrap();
    assert_eq!(b.card_damage_preview(CardKind::RedClaw), 9);
    b.submit_card(id, Target::Boss).unwrap();
    b.advance_time(1.).unwrap();
    assert_eq!(b.snapshot().boss.health, 171);
}

#[test]
fn defensive_combo_adds_shield_and_attack_charges_without_consuming_claw_charges() {
    use CardKind::*;
    for (stage, shield, radiance) in [(GrowthStage::One, 18, 1), (GrowthStage::Two, 36, 2)] {
        let mut b = opening(&[CoiledResolve, TailGuard, FierceClaw], stage);
        play(&mut b, CoiledResolve);
        play(&mut b, TailGuard);
        play(&mut b, FierceClaw);
        b.advance_time(1.5).unwrap();
        assert_eq!(b.snapshot().ally.guard, shield);
        assert_eq!(b.snapshot().ally.status.radiance, radiance);
        assert_eq!(b.snapshot().ally.status.hunt, 2);
        assert_eq!(b.snapshot().global_tick, 3);
    }
}

#[test]
fn fracture_combo_adds_debuffs_and_evolved_attacks_use_existing_statuses() {
    use CardKind::*;
    for (stage, hp, exposed, weak) in [(GrowthStage::One, 176, 2, 3), (GrowthStage::Two, 174, 4, 5)]
    {
        let mut b = opening(&[StoneRend, StoneCry], stage);
        play(&mut b, StoneRend);
        play(&mut b, StoneCry);
        b.advance_time(1.5).unwrap();
        assert_eq!(b.snapshot().boss.health, hp);
        assert_eq!(b.snapshot().boss.status.exposed, exposed);
        assert_eq!(b.snapshot().boss.status.stun, weak);
        assert_eq!(b.snapshot().global_tick, 2);
        assert_eq!(
            b.card_damage_preview(RedClaw),
            if stage == GrowthStage::Two { 15 } else { 9 }
        );
        assert_eq!(
            b.card_damage_preview(HornCharge),
            if stage == GrowthStage::Two { 31 } else { 17 }
        );
    }
}

#[test]
fn shield_and_exposed_are_used_for_threshold_but_not_consumed_on_lethal_protection() {
    use CardKind::*;
    let seed = (0..10000)
        .find(|seed| {
            let b = DemoCombat::new(*seed);
            [TailGuard, GatherEssence].iter().all(|k| {
                b.snapshot()
                    .zones
                    .hand
                    .iter()
                    .any(|id| b.card_kind(*id) == Some(*k))
            })
        })
        .unwrap();
    for (attack, evolves, hp) in [(57, false, 6), (58, true, 35), (63, true, 60)] {
        let mut b = DemoCombat::with_rules(
            seed,
            DemoConfig {
                opening_counter: 99,
                ..DemoConfig::default()
            },
            EncounterRules {
                attacks: [attack, 2, 2, 12],
                ..EncounterRules::FORMAL
            },
        );
        play(&mut b, TailGuard);
        play(&mut b, GatherEssence);
        b.end_turn(1).unwrap();
        b.advance_time(0.5).unwrap();
        let s = b.snapshot();
        assert_eq!(s.evolution_used, evolves);
        assert_eq!(s.ally.health, hp);
        assert_eq!(s.ally.guard, if attack == 63 { 6 } else { 0 });
        assert_eq!(s.ally.status.exposed, if attack == 63 { 1 } else { 0 });
    }
}

#[test]
fn flurry_finishes_under_protection_then_opens_exactly_one_new_turn() {
    let mut b = DemoCombat::with_rules(
        42,
        DemoConfig {
            boss_health: 125,
            opening_counter: 99,
            ..DemoConfig::default()
        },
        EncounterRules {
            attacks: [54, 0, 3, 0],
            phase_thresholds: [120, 60],
            ..EncounterRules::FORMAL
        },
    );
    play(&mut b, CardKind::RedClaw);
    pass(&mut b); // 6 HP, enters the middle boss phase
    pass(&mut b); // boss shield and radiance
    b.end_turn(3).unwrap();
    b.advance_time(0.5).unwrap();
    assert_eq!(b.snapshot().ally.health, 31); // first hit 3+2, 6-5+30
    assert!(b.snapshot().evolution_active);
    assert!(b.end_turn(3).is_err());
    assert!(
        b.snapshot()
            .zones
            .hand
            .iter()
            .all(|id| !b.can_begin_card_drag(*id))
    );
    b.advance_time(5.).unwrap();
    let s = b.snapshot();
    assert_eq!(s.turn, 4);
    assert_eq!(s.ally.health, 31);
    assert_eq!(s.boss.status.radiance, 0);
    assert_eq!(s.boss.next_move, BossMove::ScorchPounce);
    assert!(s.ally.status.invulnerable);
    assert!(shanhai_project::diagnostics::snapshot_violations(&s).is_empty());
}

#[test]
fn evolution_cancels_old_queued_cards_and_end_request_without_rolling_back_damage() {
    use CardKind::*;
    let seed = (0..10000)
        .find(|seed| {
            DemoCombat::new(*seed)
                .snapshot()
                .zones
                .hand
                .iter()
                .filter(|id| DemoCombat::new(*seed).card_kind(**id) == Some(RedClaw))
                .count()
                == 2
        })
        .unwrap();
    let mut b = DemoCombat::with_rules(
        seed,
        DemoConfig {
            opening_counter: 1,
            ..DemoConfig::default()
        },
        EncounterRules {
            attacks: [99, 0, 0, 0],
            ..EncounterRules::FORMAL
        },
    );
    let ids: Vec<_> = b
        .snapshot()
        .zones
        .hand
        .into_iter()
        .filter(|id| b.card_kind(*id) == Some(RedClaw))
        .collect();
    for id in &ids {
        b.submit_card(*id, Target::Boss).unwrap();
    }
    b.end_turn(1).unwrap();
    b.advance_time(8.).unwrap();
    let s = b.snapshot();
    assert_eq!(s.boss.health, 174);
    assert_eq!(s.turn, 2);
    assert_eq!(s.global_tick, 1);
    assert_eq!(s.reserved_energy, 0);
    assert_eq!(s.pending_events, 0);
    assert_eq!(s.zones.hand.len(), 5);
    assert!(b.submit_card(ids[0], Target::Boss).is_err());
}

#[test]
fn evolved_attack_combo_keeps_input_and_inherits_stronger_effect() {
    use CardKind::*;
    let mut b = opening(&[FierceClaw, RedClaw, HornCharge], GrowthStage::Two);
    play(&mut b, FierceClaw);
    play(&mut b, RedClaw);
    play(&mut b, HornCharge);
    b.advance_time(3.).unwrap();
    assert_eq!(b.snapshot().boss.health, 97); // 12 + 23 + 10 + 12 + 26
    assert_eq!(b.snapshot().boss.status.stun, 1);
    assert_eq!(b.snapshot().combos_used, [true, false, false, false]);
    assert!(b.drain_events().contains(&CombatEvent::ComboStarted(
        ComboId::Normal,
        GrowthStage::Two
    )));
}

#[test]
fn evolved_buff_combo_and_attack_spend_each_modifier_once() {
    use CardKind::*;
    let mut b = opening(
        &[CoiledResolve, TailGuard, FierceClaw, RedClaw],
        GrowthStage::Two,
    );
    play(&mut b, CoiledResolve);
    play(&mut b, TailGuard);
    play(&mut b, FierceClaw);
    b.advance_time(2.).unwrap();
    play(&mut b, RedClaw);
    assert_eq!(b.snapshot().boss.health, 166); // 9 + claw3 + attack2
    assert_eq!(b.snapshot().ally.status.hunt, 1);
    assert_eq!(b.snapshot().ally.status.radiance, 1);
}

#[test]
fn evolution_rebuilds_exhausted_cards_and_clears_draw_ban_before_drawing() {
    use CardKind::*;
    let seed = (0..10000)
        .find(|seed| {
            let b = DemoCombat::new(*seed);
            [GatherEssence, ReadTheWind].iter().all(|k| {
                b.snapshot()
                    .zones
                    .hand
                    .iter()
                    .any(|id| b.card_kind(*id) == Some(*k))
            })
        })
        .unwrap();
    let mut b = DemoCombat::with_rules(
        seed,
        DemoConfig {
            opening_counter: 99,
            ..Default::default()
        },
        EncounterRules {
            attacks: [52, 0, 0, 0],
            ..EncounterRules::FORMAL
        },
    );
    play(&mut b, GatherEssence);
    play(&mut b, ReadTheWind);
    assert_eq!(b.snapshot().zones.exhausted.len(), 2);
    assert!(b.snapshot().ally.status.no_draw);
    pass(&mut b);
    let s = b.snapshot();
    assert_eq!(s.stage, GrowthStage::Two);
    assert_eq!(s.ally.health, 35);
    assert_eq!(s.ally.spirit, 3);
    assert!(!s.ally.status.no_draw);
    assert_eq!(s.zones.hand.len(), 5);
    assert_eq!(s.zones.draw_pile.len(), 15);
    assert!(s.zones.exhausted.is_empty());
    let all: Vec<_> = s
        .zones
        .hand
        .iter()
        .chain(&s.zones.draw_pile)
        .filter_map(|id| b.card_kind(*id))
        .collect();
    assert!(all.contains(&GatherEssence) && all.contains(&ReadTheWind));
}

#[test]
fn large_and_small_steps_agree_through_evolution_and_expiration() {
    let mut a = configured([55, 7, 0, 0]);
    let mut b = a.clone();
    for _ in 0..2 {
        a.end_turn(a.snapshot().turn).unwrap();
        b.end_turn(b.snapshot().turn).unwrap();
        a.advance_time(5.).unwrap();
        for _ in 0..100 {
            b.advance_time(0.05).unwrap();
        }
        assert_eq!(a.snapshot(), b.snapshot());
    }
}

#[test]
fn evolved_conditional_preview_does_not_describe_the_bonus_twice() {
    use CardKind::*;
    let mut b = opening(&[StoneRend, StoneCry], GrowthStage::Two);
    play(&mut b, StoneRend);
    play(&mut b, StoneCry);
    b.advance_time(2.).unwrap();
    assert!(b.card_text(RedClaw).contains("15 点伤害"));
    assert!(b.card_text(RedClaw).contains("已计入易伤加成"));
    assert!(b.card_text(HornCharge).contains("31 点伤害"));
    assert!(b.card_text(HornCharge).contains("已计入虚弱加成"));
}

#[test]
fn card_damage_change_tracks_status_and_conditional_modifiers() {
    use CardKind::*;

    let mut boosted = opening(&[FierceClaw, RedClaw], GrowthStage::One);
    assert_eq!(boosted.card_damage_change(RedClaw), 0);
    play(&mut boosted, FierceClaw);
    assert_eq!(boosted.card_damage_change(RedClaw), 3);
    for turn in 1..=2 {
        boosted.end_turn(turn).unwrap();
        boosted.advance_time(2.).unwrap();
    }
    assert_eq!(boosted.snapshot().ally.status.hunt, 2);
    assert_eq!(boosted.snapshot().ally.status.stun, 2);
    assert_eq!(
        boosted.card_damage_change(RedClaw),
        0,
        "equal buffs and debuffs cancel"
    );

    let mut weakened = DemoCombat::with_rules(
        42,
        DemoConfig {
            opening_counter: 99,
            ..DemoConfig::default()
        },
        EncounterRules {
            attacks: [0, 0, 0, 0],
            ..EncounterRules::TRAINING
        },
    );
    for turn in 1..=2 {
        weakened.end_turn(turn).unwrap();
        weakened.advance_time(2.).unwrap();
    }
    assert_eq!(weakened.snapshot().ally.status.stun, 2);
    assert_eq!(weakened.card_damage_change(RedClaw), -3);
    assert_eq!(weakened.card_damage_preview(TrailPounce), 0);
    assert_eq!(weakened.card_damage_change(TrailPounce), -3);
    assert_eq!(boosted.card_damage_change(TailGuard), 0);
    assert_eq!(
        opening(&[], GrowthStage::Two).card_damage_change(RedClaw),
        0
    );

    let mut exposed = opening(&[StoneRend, StoneCry], GrowthStage::Two);
    play(&mut exposed, StoneRend);
    play(&mut exposed, StoneCry);
    exposed.advance_time(2.).unwrap();
    assert_eq!(exposed.card_damage_preview(RedClaw), 15);
    assert_eq!(exposed.card_damage_change(RedClaw), 6);
}
