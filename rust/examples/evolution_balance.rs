//! Deterministic public-information policies; not a proof of human difficulty.
use shanhai_project::{cards::CardKind, combat::*, combos::COMBOS};

fn score(b: &DemoCombat, s: &DemoSnapshot, k: CardKind, attack_only: bool) -> i32 {
    use CardKind::*;
    if attack_only {
        return if k.is_attack() {
            b.card_damage_preview(k) * 10 / i32::from(k.cost())
        } else {
            -100
        };
    }
    let danger = s.enemy_preview.health_loss;
    let imminent = s.boss.action_counter <= 1 || s.available_energy <= k.cost();
    let hand = &s.zones.hand;
    let has_attack = hand.iter().any(|id| {
        b.card_kind(*id)
            .is_some_and(|c| c.is_attack() && c.cost() <= s.available_energy)
    });
    let missing = s.ally.max_health - s.ally.health;
    match k {
        TailGuard | FiveTailWall | CoiledResolve => {
            let prevented = danger.min(k.shield_at(s.stage));
            if prevented > 0 && imminent {
                prevented * 17 / i32::from(k.cost()) + 10
            } else if k == CoiledResolve && s.ally.status.retain == 0 && hand.len() > 3 {
                25
            } else {
                -10
            }
        }
        StoneCry => {
            if s.boss.status.stun == 0 && !s.ally.status.invulnerable {
                80 + if s.enemy_preview.hits.len() > 1 {
                    70
                } else {
                    0
                }
            } else {
                -10
            }
        }
        WoundLick => {
            if missing >= 5 && !s.ally.status.invulnerable {
                missing.min(if s.stage == shanhai_project::cards::GrowthStage::Two {
                    9
                } else {
                    5
                }) * 15
            } else {
                -10
            }
        }
        FierceClaw => {
            if has_attack && s.ally.status.hunt < 2 {
                140
            } else {
                -10
            }
        }
        GatherEssence => {
            if hand.len() > 2 && s.available_energy < 4 {
                200
            } else {
                -10
            }
        }
        ReadTheWind => {
            if !s.ally.status.no_draw && hand.len() < 7 && s.available_energy >= 1 {
                100
            } else {
                -10
            }
        }
        FindOpening => {
            if !s.ally.status.no_draw && s.available_energy >= 2 {
                55
            } else {
                -10
            }
        }
        BurnThought => {
            if !s.ally.status.no_draw && s.available_energy >= 2 && hand.len() > 2 && !has_attack {
                45
            } else {
                -10
            }
        }
        _ => {
            let damage = b.card_damage_preview(k);
            if damage >= s.boss.health + s.boss.guard {
                10000
            } else {
                damage * 10 / i32::from(k.cost())
                    + if k == StoneRend && s.boss.status.exposed == 0 {
                        30
                    } else {
                        0
                    }
                    + if k == HiddenClaw && s.ally.status.retain == 0 && hand.len() > 2 {
                        12
                    } else {
                        0
                    }
            }
        }
    }
}

fn run(
    seed: u64,
    policy: &str,
    hp: i32,
    rules: EncounterRules,
) -> (BattleResult, u32, i32, bool, u32, [u32; 4]) {
    let mut b = DemoCombat::with_rules(
        seed,
        DemoConfig {
            boss_health: hp,
            ..DemoConfig::default()
        },
        EncounterRules {
            evolution: policy != "stage1",
            ..rules
        },
    );
    let mut combos = [0; 4];
    let mut evolution_turn = 0;
    for _ in 0..1500 {
        let s = b.snapshot();
        if s.battle_result != BattleResult::InProgress {
            return (
                s.battle_result,
                s.turn,
                s.boss.health,
                s.evolution_used,
                evolution_turn,
                combos,
            );
        }
        if let Some(c) = s.pending_choice {
            let id = *c
                .candidates
                .iter()
                .max_by_key(|id| {
                    let k = b.card_kind(**id).unwrap();
                    let v = score(&b, &b.snapshot(), k, false);
                    if c.kind == ChoiceKind::Scry { v } else { -v }
                })
                .unwrap();
            b.choose_card(c.id, id).unwrap();
        } else if s.phase == CombatPhase::Player && s.pending_events == 0 {
            let attack_only = policy == "attack";
            let recipe = if attack_only {
                None
            } else {
                COMBOS
                    .iter()
                    .filter(|r| {
                        if s.combos_used[r.id as usize] || !r.sequence.starts_with(&s.combo_stack) {
                            return false;
                        }
                        let remaining = &r.sequence[s.combo_stack.len()..];
                        !remaining.is_empty()
                            && remaining.iter().map(|k| k.cost()).sum::<u8>() <= s.available_energy
                            && remaining
                                .iter()
                                .all(|k| s.zones.hand.iter().any(|id| b.card_kind(*id) == Some(*k)))
                    })
                    .max_by_key(|r| match r.id {
                        ComboId::Ultimate => 4,
                        ComboId::Normal => 3,
                        ComboId::Fortify => {
                            if s.enemy_preview.health_loss > 5 {
                                5
                            } else {
                                1
                            }
                        }
                        ComboId::Fracture => 2,
                    })
            };
            let next = recipe.map(|r| r.sequence[s.combo_stack.len()]);
            let candidate = s
                .zones
                .hand
                .iter()
                .copied()
                .filter(|id| b.card_kind(*id).unwrap().cost() <= s.available_energy)
                .max_by_key(|id| {
                    let k = b.card_kind(*id).unwrap();
                    if next == Some(k) {
                        1000
                    } else {
                        score(&b, &s, k, attack_only)
                    }
                });
            if let Some(id) = candidate.filter(|id| {
                next.is_some() || score(&b, &s, b.card_kind(*id).unwrap(), attack_only) > 0
            }) {
                b.submit_card(id, b.card_kind(id).unwrap().target())
                    .unwrap();
            } else {
                b.end_turn(s.turn).unwrap();
            }
        }
        b.advance_time(0.85).unwrap();
        for e in b.drain_events() {
            match e {
                CombatEvent::ComboStarted(id, _) => combos[id as usize] += 1,
                CombatEvent::EvolutionTriggered => evolution_turn = b.snapshot().turn,
                _ => {}
            }
        }
    }
    let s = b.snapshot();
    (
        s.battle_result,
        s.turn,
        s.boss.health,
        s.evolution_used,
        evolution_turn,
        combos,
    )
}
fn main() {
    let n = std::env::args()
        .nth(1)
        .and_then(|n| n.parse::<u64>().ok())
        .unwrap_or(1000);
    let values: Vec<i32> = std::env::args()
        .skip(2)
        .filter_map(|s| s.parse().ok())
        .collect();
    let hp = values.first().copied().unwrap_or(FORMAL_BOSS_HEALTH);
    let mut rules = EncounterRules::FORMAL;
    rules.phase_thresholds = [hp * 2 / 3, hp / 3];
    if values.len() == 6 {
        rules.attacks.copy_from_slice(&values[1..5]);
        rules.borrow_guard = values[5];
    }
    println!("configuration hp={hp} rules={rules:?}");
    for policy in ["stage1", "attack", "decisions"] {
        let (mut wins, mut stalls, mut evolved, mut turns, mut remaining_hp, mut trigger) =
            (0, 0, 0, 0, 0, 0);
        let mut combos = [0; 4];
        let mut win_seeds = Vec::new();
        for seed in 0..n {
            let (result, t, boss, e, et, c) = run(seed, policy, hp, rules);
            if result == BattleResult::Victory {
                wins += 1;
                if win_seeds.len() < 10 {
                    win_seeds.push(seed);
                }
            }
            stalls += u64::from(result == BattleResult::InProgress);
            evolved += u64::from(e);
            turns += u64::from(t);
            remaining_hp += u64::try_from(boss).unwrap();
            trigger += u64::from(et);
            for i in 0..4 {
                combos[i] += c[i];
            }
        }
        println!(
            "policy={policy} seeds={n} wins={wins} stalled={stalls} evolved={evolved} mean_turns={:.2} mean_boss_remaining={:.2} mean_evolution_turn={:.2} combos={combos:?} first_win_seeds={win_seeds:?}",
            turns as f64 / n as f64,
            remaining_hp as f64 / n as f64,
            trigger as f64 / evolved.max(1) as f64
        );
    }
}
