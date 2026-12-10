mod common;
// Rules migrated for the approved turn/animation contract; historical cases remain in Git.
use shanhai_project::cards::CardKind;
use shanhai_project::combat::*;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn lethal_enemy_response_to_final_card_ends_battle_before_manual_turn() {
    use shanhai_project::combat::DemoConfig;
    let mut b = common::three_attacks(DemoConfig {
        ally_health: 1,
        opening_counter: 3,
        ..DemoConfig::default()
    });
    // Three attack cards consume the final spirit and trigger the enemy.
    for id in common::attacks(&b) {
        b.submit_card(id, Target::Boss).unwrap();
    }
    b.advance_time(6.0).unwrap();
    assert_eq!(b.snapshot().battle_result, BattleResult::Defeat);
    assert_eq!(b.snapshot().turn, 1);
    assert_eq!(b.snapshot().zones.hand.len(), 2);
    assert_eq!(b.snapshot().ally.spirit, 0);
}

#[test]
fn final_spirit_lethal_play_does_not_draw_a_new_hand() {
    use shanhai_project::combat::DemoConfig;
    let mut b = common::three_attacks(DemoConfig {
        boss_health: 15,
        ..DemoConfig::default()
    });
    // Seed 42 opens with FierceClaw, StoneCry, RedClaw, StoneRend, RedClaw.
    for id in common::attacks(&b) {
        b.submit_card(id, Target::Boss).unwrap();
    }
    b.advance_time(6.0).unwrap();
    assert_eq!(b.snapshot().battle_result, BattleResult::Victory);
    assert_eq!(b.snapshot().turn, 1);
    assert_eq!(b.snapshot().ally.spirit, 0);
    assert_eq!(b.snapshot().zones.hand.len(), 2);
}
#[test]
fn manual_end_request_after_third_card_cannot_end_the_new_turn() {
    let mut battle = common::three_attacks(DemoConfig::default());
    let initial = battle.snapshot();
    for id in common::attacks(&battle) {
        let target = battle.card_kind(id).unwrap().target();
        battle.submit_card(id, target).unwrap();
    }
    battle.end_turn(initial.turn).unwrap();
    battle.advance_time(6.0).unwrap();
    assert_eq!(battle.snapshot().turn, 2);
    assert_eq!(battle.snapshot().ally.spirit, 3);
}
#[test]
fn excess_reservations_and_invalid_time_do_not_mutate_state() {
    let mut battle = common::three_attacks(DemoConfig::default());
    let ids = battle.snapshot().zones.hand;
    let extra = *ids
        .iter()
        .find(|id| battle.card_kind(**id) == Some(CardKind::StoneCry))
        .unwrap();
    for id in &common::attacks(&battle) {
        battle
            .submit_card(*id, battle.card_kind(*id).unwrap().target())
            .unwrap();
    }
    let before = battle.snapshot();
    assert!(
        battle
            .submit_card(extra, battle.card_kind(extra).unwrap().target())
            .is_err()
    );
    assert_eq!(battle.snapshot(), before);
    assert!(battle.advance_time(f32::NAN).is_err());
    assert!(battle.advance_time(-1.0).is_err());
    assert_eq!(battle.snapshot(), before);
}
#[test]
fn many_turn_cycles_keep_every_physical_card_and_seed_reproducibility() {
    use shanhai_project::combat::DemoConfig;
    let config = DemoConfig {
        ally_health: 10000,
        ..DemoConfig::default()
    };
    let mut a = DemoCombat::with_config(42, config);
    let mut b = DemoCombat::with_config(42, config);
    for _ in 0..100 {
        let turn = a.snapshot().turn;
        a.end_turn(turn).unwrap();
        b.end_turn(turn).unwrap();
        a.advance_time(6.0).unwrap();
        b.advance_time(6.0).unwrap();
        assert_eq!(a.snapshot(), b.snapshot());
        let s = a.snapshot();
        let ids: Vec<_> = s
            .zones
            .hand
            .iter()
            .chain(&s.zones.draw_pile)
            .chain(&s.zones.discard_pile)
            .copied()
            .collect();
        assert_eq!(ids.len(), 20);
        assert_eq!(ids.into_iter().collect::<BTreeSet<_>>().len(), 20);
    }
}
#[test]
fn new_battle_starts_with_the_zheng_deck_and_five_card_hand() {
    let battle = DemoCombat::new(42);
    let snapshot = battle.snapshot();

    assert_eq!(snapshot.card_definition_count, 16);
    assert_eq!(snapshot.zones.hand.len(), 5);
    assert_eq!(snapshot.zones.draw_pile.len(), 15);
    assert!(snapshot.zones.discard_pile.is_empty());
    assert!(snapshot.zones.resolving.is_empty());
    assert_eq!(snapshot.ally.max_health, 60);
    assert_eq!(snapshot.ally.health, 60);
    assert_eq!(snapshot.ally.spirit, 3);

    let ids = snapshot
        .zones
        .draw_pile
        .iter()
        .chain(&snapshot.zones.hand)
        .chain(&snapshot.zones.discard_pile)
        .chain(&snapshot.zones.resolving)
        .copied()
        .collect::<Vec<_>>();

    assert_eq!(ids.len(), 20);
    assert_eq!(ids.iter().copied().collect::<BTreeSet<_>>().len(), 20);
}

#[test]
fn formal_opening_hand_is_shuffled_by_a_reproducible_battle_seed() {
    let first = DemoCombat::new(42).snapshot().zones.hand;
    let repeat = DemoCombat::new(42).snapshot().zones.hand;
    let other_seed = DemoCombat::new(43).snapshot().zones.hand;

    assert_eq!(first, repeat);
    assert_ne!(first, other_seed);
}

#[test]
fn starter_catalog_matches_the_twenty_card_design() {
    let snapshot = DemoCombat::new(42).snapshot();
    let actual = snapshot
        .card_catalog
        .iter()
        .map(|card| (card.kind, (card.copies, card.cost)))
        .collect::<BTreeMap<_, _>>();

    assert_eq!(
        actual,
        BTreeMap::from([
            (CardKind::RedClaw, (2, 1)),
            (CardKind::HornCharge, (2, 2)),
            (CardKind::StoneRend, (1, 1)),
            (CardKind::FiveTailSweep, (1, 2)),
            (CardKind::TailGuard, (2, 1)),
            (CardKind::FiveTailWall, (1, 2)),
            (CardKind::WoundLick, (1, 1)),
            (CardKind::FierceClaw, (2, 0)),
            (CardKind::StoneCry, (1, 1)),
            (CardKind::FindOpening, (1, 1)),
            (CardKind::TrailPounce, (1, 1)),
            (CardKind::ReadTheWind, (1, 0)),
            (CardKind::GatherEssence, (1, 0)),
            (CardKind::BurnThought, (1, 1)),
            (CardKind::HiddenClaw, (1, 1)),
            (CardKind::CoiledResolve, (1, 1)),
        ])
    );
}

#[test]
fn submission_reserves_without_committing_before_the_window() {
    let mut battle = DemoCombat::new(42);
    let card_id = battle
        .snapshot()
        .zones
        .hand
        .iter()
        .copied()
        .find(|id| battle.card_kind(*id) == Some(CardKind::RedClaw))
        .expect("seeded opening hand should contain a red claw");

    battle.submit_card(card_id, Target::Boss).unwrap();
    let snapshot = battle.snapshot();

    assert_eq!(snapshot.ally.spirit, 3);
    assert!(snapshot.zones.hand.contains(&card_id));
    assert!(snapshot.zones.resolving.is_empty());
    assert!(battle.submit_card(card_id, Target::Boss).is_err());
    assert_eq!(snapshot.boss.health, 320);
    assert_eq!(snapshot.battle_result, BattleResult::InProgress);
}

#[test]
fn executing_a_submitted_attack_moves_it_to_discard_and_damages_the_boss() {
    let mut battle = DemoCombat::new(42);
    let card_id = battle
        .snapshot()
        .zones
        .hand
        .iter()
        .copied()
        .find(|id| battle.card_kind(*id) == Some(CardKind::RedClaw))
        .expect("seeded opening hand should contain a red claw");

    battle.submit_card(card_id, Target::Boss).unwrap();
    battle.advance_time(0.85).unwrap();
    let snapshot = battle.snapshot();

    assert_eq!(snapshot.boss.health, 314);
    assert!(snapshot.zones.resolving.is_empty());
    assert_eq!(snapshot.zones.discard_pile, vec![card_id]);
}

#[test]
fn invalid_target_does_not_reserve_a_card_or_spirit() {
    let mut battle = DemoCombat::new(42);
    let card_id = battle
        .snapshot()
        .zones
        .hand
        .iter()
        .copied()
        .find(|id| battle.card_kind(*id) == Some(CardKind::RedClaw))
        .expect("seeded opening hand should contain a red claw");
    let before = battle.snapshot();

    assert!(battle.submit_card(card_id, Target::Ally).is_err());
    assert_eq!(battle.snapshot(), before);
}

#[test]
fn guard_is_removed_at_turn_end_and_spirit_and_hand_are_refilled() {
    let (mut battle, card_id) = (0..100)
        .map(DemoCombat::new)
        .find_map(|battle| {
            let card_id = battle
                .snapshot()
                .zones
                .hand
                .iter()
                .copied()
                .find(|id| battle.card_kind(*id) == Some(CardKind::TailGuard))?;
            Some((battle, card_id))
        })
        .expect("one of the first seeds should contain tail guard");

    battle.submit_card(card_id, Target::Ally).unwrap();
    battle.advance_time(6.0).unwrap();
    assert_eq!(battle.snapshot().ally.guard, 6);

    battle.end_turn(1).unwrap();
    battle.advance_time(6.0).unwrap();
    let snapshot = battle.snapshot();
    assert_eq!(snapshot.ally.guard, 0);
    assert_eq!(snapshot.ally.spirit, 3);
    assert_eq!(snapshot.turn, 2);
    assert_eq!(snapshot.zones.hand.len(), 5);
}
