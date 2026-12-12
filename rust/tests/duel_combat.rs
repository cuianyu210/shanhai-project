use shanhai_project::{content::ContentCatalog, duel::DuelCombat};
use std::sync::Arc;

fn catalog() -> Arc<ContentCatalog> {
    Arc::new(ContentCatalog::from_json(include_str!("../../content/opening.json")).unwrap())
}

#[test]
fn a_configured_card_pays_once_and_advances_the_enemy_once() {
    let mut battle = DuelCombat::new(catalog(), "opening.duel", 42).unwrap();
    let before = battle.snapshot();
    let id = before
        .zones
        .hand
        .iter()
        .copied()
        .find(|id| {
            let card = battle.card(*id).unwrap();
            card.id == "zheng.one.red_claw"
        })
        .unwrap();
    battle.submit(id).unwrap();
    battle.advance(0.9).unwrap();
    let after = battle.snapshot();
    assert_eq!(after.ally.spirit, 2);
    assert_eq!(after.enemy.health, before.enemy.health - 6);
    assert_eq!(after.counter, before.counter - 1);
    assert!(after.zones.discard_pile.contains(&id));
    assert!(battle.violations().is_empty());
}

#[test]
fn paid_exhaust_choice_resumes_the_same_card_without_paying_twice() {
    let mut battle = (0..100)
        .map(|seed| DuelCombat::new(catalog(), "opening.duel", seed).unwrap())
        .find(|b| {
            b.snapshot()
                .zones
                .hand
                .iter()
                .any(|id| b.card(*id).unwrap().id == "zheng.one.burn")
        })
        .unwrap();
    let id = battle
        .snapshot()
        .zones
        .hand
        .iter()
        .copied()
        .find(|id| battle.card(*id).unwrap().id == "zheng.one.burn")
        .unwrap();
    battle.submit(id).unwrap();
    battle.advance(1.).unwrap();
    let choice = battle.snapshot().choice.unwrap();
    assert_eq!(battle.snapshot().ally.spirit, 2);
    assert!(!choice.candidates.contains(&id));
    battle.choose(choice.id, choice.candidates[0]).unwrap();
    battle.advance(1.).unwrap();
    let state = battle.snapshot();
    assert_eq!(state.ally.spirit, 2);
    assert_eq!(state.zones.hand.len(), 5);
    assert_eq!(state.counter, 2);
    assert!(state.zones.exhausted.contains(&choice.candidates[0]));
    assert!(battle.violations().is_empty());
}

#[test]
fn reversing_two_base_cards_changes_the_combo_without_extra_counter_cost() {
    let make = || {
        (0..200)
            .map(|seed| DuelCombat::new(catalog(), "opening.duel", seed).unwrap())
            .find(|b| {
                let ids: Vec<_> = b
                    .snapshot()
                    .zones
                    .hand
                    .iter()
                    .map(|id| b.card(*id).unwrap().id.as_str())
                    .collect();
                ids.contains(&"zheng.one.red_claw") && ids.contains(&"zheng.one.tail_guard")
            })
            .unwrap()
    };
    for (order, guard, damage) in [
        (["red_claw", "tail_guard"], 12, 6),
        (["tail_guard", "red_claw"], 6, 16),
    ] {
        let mut b = make();
        for key in order {
            let id = b
                .snapshot()
                .zones
                .hand
                .iter()
                .copied()
                .find(|id| b.card(*id).unwrap().id == format!("zheng.one.{key}"))
                .unwrap();
            b.submit(id).unwrap();
            b.advance(0.7).unwrap();
        }
        b.advance(1.5).unwrap();
        let s = b.snapshot();
        assert_eq!(s.ally.guard, guard);
        assert_eq!(s.enemy.health, 320 - damage);
        assert_eq!(s.counter, 1);
        assert_eq!(s.used_combos.len(), 1);
    }
}

#[test]
fn ending_turn_resolves_the_telegraphed_action_before_refilling() {
    let mut b = DuelCombat::new(catalog(), "opening.duel", 42).unwrap();
    b.end_turn(1).unwrap();
    assert_eq!(b.snapshot().turn, 1);
    b.advance(0.1).unwrap();
    assert_eq!(b.snapshot().turn, 1);
    b.advance(5.).unwrap();
    assert_eq!(b.snapshot().turn, 2);
    assert_eq!(b.snapshot().ally.spirit, 3);
    assert_eq!(b.snapshot().zones.hand.len(), 5);
    assert!(b.snapshot().ally.health < 60);
    assert!(b.violations().is_empty());
}

#[test]
fn lethal_enemy_hit_evolves_once_and_rebuilds_the_complete_second_deck() {
    let mut c = (*catalog()).clone();
    c.encounters[0].finale = false;
    c.stages[2].actions = vec!["jinwu.pounce".into()];
    c.actions[0].effects[0].effect = shanhai_project::content::Effect::Damage {
        amount: 60,
        hits: 1,
        exposed_bonus: 0,
        weak_bonus: 0,
    };
    let mut b = DuelCombat::new(Arc::new(c), "opening.duel", 42).unwrap();
    let old = b.snapshot().zones.hand;
    b.end_turn(1).unwrap();
    b.advance(4.).unwrap();
    let s = b.snapshot();
    assert_eq!(s.stage, "zheng.two");
    assert_eq!(s.ally.health, 60);
    assert!(s.ally.status.invulnerable);
    assert_eq!(s.turn, 2);
    assert_eq!(b.stage().deck.len(), 12);
    assert!(s.zones.hand.iter().all(|id| !old.contains(id)));
    assert!(b.violations().is_empty());
}

#[test]
fn crossing_five_percent_runs_one_duel_regression_and_blackout() {
    use shanhai_project::battle_flow::{ClosingPhase, PrologueBranch};
    let mut c = (*catalog()).clone();
    c.encounters[0].enemy_health = 6;
    let mut b = DuelCombat::new(Arc::new(c), "opening.duel", 42).unwrap();
    let id = b
        .snapshot()
        .zones
        .hand
        .iter()
        .copied()
        .find(|id| b.card(*id).unwrap().id == "zheng.one.red_claw")
        .unwrap();
    b.submit(id).unwrap();
    b.advance(0.4).unwrap();
    assert_eq!(
        b.snapshot().closing.unwrap().phase,
        ClosingPhase::EnemyUltimate
    );
    assert!(b.end_turn(1).is_err());
    b.advance(12.).unwrap();
    let s = b.snapshot();
    assert_eq!(s.closing.unwrap().phase, ClosingPhase::Black);
    let outcome = b.outcome().unwrap();
    assert_eq!(outcome.branch, Some(PrologueBranch::Rescue));
    assert!(outcome.changes[0].narrative_regression);
    assert!(b.violations().is_empty());
    b.events();
    b.advance(60.).unwrap();
    assert!(b.events().is_empty());
}

#[test]
fn defeat_is_a_nightmare_blackout_without_regression() {
    use shanhai_project::battle_flow::{ClosingPhase, OutcomeReason, PrologueBranch};
    let mut c = (*catalog()).clone();
    c.encounters[0].evolution = false;
    c.actions[0].effects[0].effect = shanhai_project::content::Effect::Damage {
        amount: 60,
        hits: 1,
        exposed_bonus: 0,
        weak_bonus: 0,
    };
    let mut b = DuelCombat::new(Arc::new(c), "opening.duel", 42).unwrap();
    b.end_turn(1).unwrap();
    b.advance(5.).unwrap();
    assert_eq!(b.snapshot().closing.unwrap().phase, ClosingPhase::Black);
    let outcome = b.outcome().unwrap();
    assert_eq!(outcome.reason, OutcomeReason::AllyDefeated);
    assert_eq!(outcome.branch, Some(PrologueBranch::Nightmare));
    assert!(outcome.changes.is_empty());
    assert!(b.violations().is_empty());
}

#[test]
fn every_stage_recipe_is_reachable_using_only_its_real_base_cards() {
    for stage in ["zheng.one", "zheng.two"] {
        let original = catalog();
        for id in &original.stage(stage).unwrap().combos {
            let mut c = (*original).clone();
            c.encounters[0].ally_stage = stage.into();
            c.encounters[0].evolution = false;
            c.encounters[0].finale = false;
            c.encounters[0].enemy_health = 10000;
            let a = c.stages.iter_mut().find(|s| s.id == stage).unwrap();
            a.attributes.energy = 30;
            a.attributes.draw = 20;
            a.attributes.hand_limit = 20;
            let sequence = c.combo(id).unwrap().sequence.clone();
            let mut b = DuelCombat::new(Arc::new(c), "opening.duel", 42).unwrap();
            for key in sequence {
                let card = b
                    .snapshot()
                    .zones
                    .hand
                    .iter()
                    .copied()
                    .find(|v| b.card(*v).unwrap().id == key)
                    .unwrap();
                b.submit(card).unwrap();
                b.advance(0.65).unwrap();
                while b.phase() == shanhai_project::combat::CombatPhase::Enemy {
                    b.advance(0.05).unwrap();
                }
            }
            b.advance(4.).unwrap();
            assert_eq!(b.snapshot().used_combos, vec![id.clone()], "{id}");
            assert!(b.violations().is_empty());
        }
    }
}

#[test]
fn enemy_actions_are_reachable_and_never_repeat_immediately() {
    let mut c = (*catalog()).clone();
    c.stages[0].attributes.health = 100000;
    c.encounters[0].evolution = false;
    let c = Arc::new(c);
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..20 {
        let mut b = DuelCombat::new(c.clone(), "opening.duel", seed).unwrap();
        let mut since = 2;
        for _ in 0..25 {
            let before = b.snapshot();
            seen.insert(before.intent.clone());
            if c.action(&before.intent).unwrap().ultimate {
                assert!(since >= 2);
                since = 0;
            } else {
                since += 1;
            }
            b.end_turn(before.turn).unwrap();
            b.advance(4.).unwrap();
            assert_ne!(before.intent, b.snapshot().intent);
        }
    }
    for id in &c.stage("jinwu.final").unwrap().actions {
        assert!(seen.contains(id), "unreachable {id}");
    }
}

#[test]
fn configured_timelines_are_independent_of_frame_size() {
    let mut a = DuelCombat::new(catalog(), "opening.duel", 42).unwrap();
    let mut b = a.clone();
    a.end_turn(1).unwrap();
    b.end_turn(1).unwrap();
    a.advance(4.).unwrap();
    for _ in 0..400 {
        b.advance(0.01).unwrap();
    }
    assert_eq!(a.snapshot().ally, b.snapshot().ally);
    assert_eq!(a.snapshot().enemy, b.snapshot().enemy);
    assert_eq!(a.snapshot().turn, b.snapshot().turn);
    assert_eq!(a.snapshot().intent, b.snapshot().intent);
    assert_eq!(a.snapshot().zones, b.snapshot().zones);
}

#[test]
fn enemy_preview_keeps_all_hits_even_when_the_first_would_be_lethal() {
    let mut c = (*catalog()).clone();
    c.stages[0].attributes.health = 1;
    c.encounters[0].evolution = false;
    c.stages[2].actions = vec!["jinwu.flurry".into()];
    c.encounters[0].finale = false;
    let b = DuelCombat::new(Arc::new(c), "opening.duel", 42).unwrap();
    assert_eq!(b.enemy_preview().hits, vec![4, 4, 4]);
}

#[test]
fn paid_choice_card_locks_input_before_its_choice_opens() {
    let mut b = (0..100)
        .map(|seed| DuelCombat::new(catalog(), "opening.duel", seed).unwrap())
        .find(|b| {
            b.snapshot()
                .zones
                .hand
                .iter()
                .any(|id| b.card(*id).unwrap().id == "zheng.one.burn")
        })
        .unwrap();
    let hand = b.snapshot().zones.hand;
    let id = hand
        .iter()
        .copied()
        .find(|id| b.card(*id).unwrap().id == "zheng.one.burn")
        .unwrap();
    b.submit(id).unwrap();
    b.advance(0.05).unwrap();
    assert!(b.input_locked());
    assert!(b.submit(*hand.iter().find(|v| **v != id).unwrap()).is_err());
}

#[test]
fn another_creature_can_use_two_independent_stages_without_special_code() {
    let json = include_str!("../../content/opening.json").replace("zheng", "fixture_beast");
    let c = Arc::new(ContentCatalog::from_json(&json).unwrap());
    let b = DuelCombat::new(c, "opening.duel", 42).unwrap();
    assert_eq!(b.stage().owner, "fixture_beast");
    assert_eq!(b.stage().next.as_deref(), Some("fixture_beast.two"));
    assert_eq!(b.snapshot().zones.hand.len(), 5);
}

#[test]
fn ordinary_lethal_exhaust_card_returns_a_plain_outcome_and_keeps_its_zone() {
    let mut c = (*catalog()).clone();
    c.encounters[0].finale = false;
    c.encounters[0].enemy_health = 6;
    c.cards
        .iter_mut()
        .find(|c| c.id == "zheng.one.red_claw")
        .unwrap()
        .exhaust = true;
    let mut b = DuelCombat::new(Arc::new(c), "opening.duel", 42).unwrap();
    let id = b
        .snapshot()
        .zones
        .hand
        .into_iter()
        .find(|id| b.card(*id).unwrap().id == "zheng.one.red_claw")
        .unwrap();
    b.submit(id).unwrap();
    b.advance(1.).unwrap();
    assert!(b.snapshot().zones.exhausted.contains(&id));
    let outcome = b.outcome().unwrap();
    assert_eq!(
        outcome.reason,
        shanhai_project::battle_flow::OutcomeReason::EnemyDefeated
    );
    assert!(outcome.branch.is_none());
    assert!(outcome.changes.is_empty());
    assert!(!outcome.run_finished);
    assert!(b.violations().is_empty());
}

#[test]
fn opening_intent_is_seeded_and_can_include_every_authored_move() {
    let c = catalog();
    let seen: std::collections::BTreeSet<_> = (0..500)
        .map(|seed| {
            DuelCombat::new(c.clone(), "opening.duel", seed)
                .unwrap()
                .snapshot()
                .intent
        })
        .collect();
    for id in &c.stage("jinwu.final").unwrap().actions {
        assert!(seen.contains(id), "{id}");
    }
}

#[test]
fn finale_threshold_stops_remaining_hits_and_pending_requests_once() {
    use shanhai_project::{battle_flow::ClosingPhase, content::Effect, duel::DuelEvent};
    for (amount, expected) in [(304, 16), (310, 10), (400, 0)] {
        let mut c = (*catalog()).clone();
        c.cards[0].effects = vec![
            Effect::Damage {
                amount,
                hits: 3,
                exposed_bonus: 0,
                weak_bonus: 0,
            },
            Effect::Shield { amount: 99 },
        ];
        let mut b = DuelCombat::new(Arc::new(c), "opening.duel", 42).unwrap();
        let id = b
            .snapshot()
            .zones
            .hand
            .into_iter()
            .find(|id| b.card(*id).unwrap().id == "zheng.one.red_claw")
            .unwrap();
        b.submit(id).unwrap();
        b.end_turn(1).unwrap();
        b.advance(0.4).unwrap();
        assert_eq!(b.snapshot().enemy.health, expected);
        assert_eq!(b.snapshot().ally.guard, 0);
        assert!(b.reserved().is_empty());
        assert_eq!(b.pending_count(), 0);
        b.advance(15.).unwrap();
        let events = b.events();
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, DuelEvent::Hit { enemy: true, .. }))
                .count(),
            1
        );
        for phase in [
            ClosingPhase::EnemyUltimate,
            ClosingPhase::Clash,
            ClosingPhase::Counterkill,
            ClosingPhase::Regression,
            ClosingPhase::Collapse,
            ClosingPhase::Black,
        ] {
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e,DuelEvent::Closing(p) if *p==phase))
                    .count(),
                1
            );
        }
        assert!(b.violations().is_empty());
    }
}

#[test]
fn recipe_timeout_wrong_card_and_repeat_do_not_award_hidden_subsequences() {
    let mut c = (*catalog()).clone();
    c.stages[0].attributes.energy = 30;
    c.stages[0].attributes.draw = 20;
    c.stages[0].attributes.hand_limit = 20;
    for action in &mut c.actions {
        action.counter = 100;
    }
    for (keys, waits, count) in [
        (
            vec!["fierce_claw", "red_claw", "tail_guard"],
            vec![0.7, 0.7, 0.7],
            0,
        ),
        (vec!["red_claw", "tail_guard"], vec![5., 0.7], 0),
        (
            vec!["red_claw", "tail_guard", "red_claw", "tail_guard"],
            vec![1.5, 1.5, 1.5, 1.5],
            1,
        ),
    ] {
        let mut b = DuelCombat::new(Arc::new(c.clone()), "opening.duel", 42).unwrap();
        for (key, wait) in keys.into_iter().zip(waits) {
            let id = b
                .snapshot()
                .zones
                .hand
                .into_iter()
                .find(|id| b.card(*id).unwrap().id == format!("zheng.one.{key}"))
                .unwrap();
            b.submit(id).unwrap();
            b.advance(wait).unwrap();
        }
        b.advance(3.).unwrap();
        assert_eq!(b.snapshot().used_combos.len(), count);
    }
}

#[test]
fn encounter_escape_policy_is_local_and_unconfigured_probabilities_stay_undefined() {
    use shanhai_project::battle_flow::{BattleSide, EscapePolicy};
    let b = DuelCombat::new(catalog(), "opening.duel", 42).unwrap();
    assert_eq!(b.escape_policy(BattleSide::Ally), EscapePolicy::Forbidden);
    assert_eq!(b.escape_policy(BattleSide::Enemy), EscapePolicy::Forbidden);
    let mut c = (*catalog()).clone();
    c.encounters[0].ally_escape = true;
    let b = DuelCombat::new(Arc::new(c), "opening.duel", 42).unwrap();
    assert_eq!(b.escape_policy(BattleSide::Ally), EscapePolicy::Undesigned);
    assert_eq!(EscapePolicy::Probability(0.5).resolve(0.49), Some(true));
    assert_eq!(EscapePolicy::Probability(0.5).resolve(0.5), Some(false));
}

#[test]
fn every_enemy_intent_preview_matches_its_full_committed_damage() {
    let mut c = (*catalog()).clone();
    c.encounters[0].evolution = false;
    c.encounters[0].finale = false;
    c.stages[0].attributes.health = 1000;
    let c = Arc::new(c);
    for action in &c.stage("jinwu.final").unwrap().actions {
        let mut b = (0..500)
            .map(|seed| DuelCombat::new(c.clone(), "opening.duel", seed).unwrap())
            .find(|b| b.snapshot().intent == *action)
            .unwrap();
        let before = b.snapshot();
        let preview = b.enemy_preview();
        let again = b.enemy_preview();
        assert_eq!(preview, again);
        assert_eq!(before.ally, b.snapshot().ally);
        b.end_turn(before.turn).unwrap();
        b.advance(4.).unwrap();
        let hits: Vec<_> = b
            .events()
            .iter()
            .filter_map(|e| match e {
                shanhai_project::duel::DuelEvent::Hit {
                    enemy: false,
                    damage,
                    blocked,
                } => Some(damage + blocked),
                _ => None,
            })
            .collect();
        assert_eq!(hits, preview.hits, "{action}");
        assert_eq!(
            before.ally.health - b.snapshot().ally.health,
            preview.health_loss,
            "{action}"
        );
    }
}

#[test]
fn prior_normal_ultimate_does_not_disable_the_finale() {
    let mut c = (*catalog()).clone();
    c.encounters[0].evolution = false;
    c.stages[0].attributes.health = 1000;
    c.cards[0].effects = vec![shanhai_project::content::Effect::Damage {
        amount: 400,
        hits: 1,
        exposed_bonus: 0,
        weak_bonus: 0,
    }];
    let c = Arc::new(c);
    let mut b = (0..1000)
        .map(|seed| DuelCombat::new(c.clone(), "opening.duel", seed).unwrap())
        .find(|b| {
            if b.snapshot().intent != "jinwu.ultimate" {
                return false;
            }
            let mut future = b.clone();
            future.end_turn(1).unwrap();
            future.advance(4.).unwrap();
            future
                .snapshot()
                .zones
                .hand
                .iter()
                .any(|id| future.card(*id).unwrap().id == "zheng.one.red_claw")
        })
        .unwrap();
    b.end_turn(1).unwrap();
    b.advance(4.).unwrap();
    assert!(b.events().iter().any(|e|matches!(e,shanhai_project::duel::DuelEvent::Enemy(i) if c.actions[*i].id=="jinwu.ultimate")));
    let id = b
        .snapshot()
        .zones
        .hand
        .iter()
        .copied()
        .find(|id| b.card(*id).unwrap().id == "zheng.one.red_claw")
        .unwrap();
    b.submit(id).unwrap();
    b.advance(13.).unwrap();
    assert_eq!(
        b.outcome().unwrap().branch,
        Some(shanhai_project::battle_flow::PrologueBranch::Rescue)
    );
}

#[test]
fn evolution_uses_strict_ten_percent_and_protects_through_the_new_turn_response() {
    use shanhai_project::content::Effect;
    for (damage, evolves, health) in [
        (54, false, 6),
        (56, true, 34),
        (60, true, 60),
        (90, true, 60),
    ] {
        let mut c = (*catalog()).clone();
        c.encounters[0].finale = false;
        c.stages[2].actions = vec!["jinwu.pounce".into()];
        c.actions[0].effects[0].effect = Effect::Damage {
            amount: damage,
            hits: 1,
            exposed_bonus: 0,
            weak_bonus: 0,
        };
        let mut b = DuelCombat::new(Arc::new(c), "opening.duel", 42).unwrap();
        b.end_turn(1).unwrap();
        b.advance(4.).unwrap();
        assert_eq!(b.snapshot().evolution_used, evolves);
        assert_eq!(b.snapshot().ally.health, health);
        assert_eq!(b.snapshot().turn, 2);
        if evolves {
            assert!(b.snapshot().ally.status.invulnerable);
            assert_eq!(b.snapshot().stage, "zheng.two");
            b.end_turn(2).unwrap();
            b.advance(2.).unwrap();
            assert_eq!(b.snapshot().ally.health, health);
            assert!(!b.snapshot().ally.status.invulnerable);
            assert_eq!(b.snapshot().turn, 3);
        }
        assert!(b.violations().is_empty());
    }
}

#[test]
fn all_recipes_are_payable_from_real_five_card_hands_with_normal_energy() {
    for stage in ["zheng.one", "zheng.two"] {
        let mut c = (*catalog()).clone();
        c.encounters[0].ally_stage = stage.into();
        if stage == "zheng.two" {
            c.encounters[0].evolution = false;
        }
        let c = Arc::new(c);
        for recipe_id in &c.stage(stage).unwrap().combos {
            let recipe = c.combo(recipe_id).unwrap();
            let mut keys = recipe.sequence.clone();
            let cost: u32 = keys
                .iter()
                .map(|id| u32::from(c.card(id).unwrap().cost))
                .sum();
            if cost > 3 {
                keys.insert(
                    0,
                    if stage == "zheng.one" {
                        "zheng.one.gather"
                    } else {
                        "zheng.two.breathe"
                    }
                    .into(),
                );
            }
            let mut b = (0..30000)
                .map(|seed| DuelCombat::new(c.clone(), "opening.duel", seed).unwrap())
                .find(|b| {
                    keys.iter().all(|key| {
                        b.snapshot()
                            .zones
                            .hand
                            .iter()
                            .any(|id| b.card(*id).unwrap().id == *key)
                    })
                })
                .expect("recipe has a natural opening hand");
            for (index, key) in keys.iter().enumerate() {
                let id = b
                    .snapshot()
                    .zones
                    .hand
                    .iter()
                    .copied()
                    .find(|id| b.card(*id).unwrap().id == *key)
                    .unwrap();
                b.submit(id).unwrap();
                if cost > 3 && index == 0 {
                    b.advance(0.65).unwrap();
                }
            }
            b.advance(12.).unwrap();
            assert!(b.events().iter().any(|e|matches!(e,shanhai_project::duel::DuelEvent::Combo(i) if c.combos[*i].id==*recipe_id)),"{recipe_id}");
            assert!(b.violations().is_empty());
        }
    }
}
