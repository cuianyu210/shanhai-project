//! Reproducible public-information policy; its win rate is not a human estimate.
use shanhai_project::{
    combat::BattleResult,
    content::{ContentCatalog, Effect, StatusKind},
    duel::{DuelCombat, DuelEvent},
};
use std::{collections::BTreeMap, sync::Arc};
fn score(b: &DuelCombat, id: u64) -> i32 {
    let c = b.card(id).unwrap();
    let s = b.snapshot();
    let mut score = b.card_preview(c).iter().sum::<i32>() * 10;
    for e in &c.effects {
        score += match e {
            Effect::Shield { amount } => (*amount).min(b.enemy_preview().health_loss) * 10,
            Effect::Heal { amount } => (*amount).min(s.ally.max_health - s.ally.health) * 13,
            Effect::Energy { .. } => {
                if s.zones.hand.len() > 2 {
                    110
                } else {
                    0
                }
            }
            Effect::Draw { .. } | Effect::Scry { .. } => {
                if !s.ally.status.no_draw && s.zones.hand.len() < 7 {
                    45
                } else {
                    0
                }
            }
            Effect::Status {
                status: StatusKind::Hunt,
                ..
            } => {
                if s.ally.status.hunt < 2 {
                    70
                } else {
                    0
                }
            }
            Effect::Status {
                status: StatusKind::Weak,
                ..
            } if s.enemy.status.stun == 0 => 65,
            _ => 0,
        };
    }
    score / i32::from(c.cost.max(1))
}
fn main() {
    let count = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(1000);
    let c =
        Arc::new(ContentCatalog::from_json(include_str!("../../content/opening.json")).unwrap());
    let (mut wins, mut losses, mut capped, mut evolved) = (0, 0, 0, 0);
    let mut combos = BTreeMap::<String, u64>::new();
    let mut actions = BTreeMap::<String, u64>::new();
    for seed in 0..count {
        let mut b = DuelCombat::new(c.clone(), "opening.duel", seed).unwrap();
        for _ in 0..2500 {
            let s = b.snapshot();
            if s.result != BattleResult::InProgress {
                break;
            }
            if let Some(choice) = s.choice {
                let selected = *choice
                    .candidates
                    .iter()
                    .min_by_key(|id| score(&b, **id))
                    .unwrap();
                b.choose(choice.id, selected).unwrap();
            } else if !b.input_locked() && b.pending_count() == 0 {
                let mut next = None;
                // Prefer a complete affordable recipe from the public hand.
                for id in &b.stage().combos {
                    if s.used_combos.contains(id) {
                        continue;
                    }
                    let recipe = c.combo(id).unwrap();
                    let progress = b.combo_progress();
                    if !recipe.sequence.starts_with(progress) {
                        continue;
                    }
                    let mut available = s.zones.hand.clone();
                    let mut chosen = Vec::new();
                    let mut cost = 0;
                    for key in &recipe.sequence[progress.len()..] {
                        if let Some(index) = available
                            .iter()
                            .position(|id| b.card(*id).unwrap().id == *key)
                        {
                            let id = available.remove(index);
                            cost += usize::from(b.card(id).unwrap().cost);
                            chosen.push(id);
                        } else {
                            chosen.clear();
                            break;
                        }
                    }
                    if cost <= usize::from(b.available_energy()) && !chosen.is_empty() {
                        next = chosen.first().copied();
                        break;
                    }
                }
                let next = next.or_else(|| {
                    s.zones
                        .hand
                        .iter()
                        .copied()
                        .filter(|id| b.can_play(*id))
                        .max_by_key(|id| score(&b, *id))
                });
                if let Some(id) = next.filter(|id| b.can_play(*id)) {
                    b.submit(id).unwrap();
                } else {
                    b.end_turn(s.turn).unwrap();
                }
            }
            b.advance(0.2).unwrap();
            for e in b.events() {
                match e {
                    DuelEvent::Combo(i) => *combos.entry(c.combos[i].id.clone()).or_default() += 1,
                    DuelEvent::Enemy(i) => {
                        *actions.entry(c.actions[i].id.clone()).or_default() += 1
                    }
                    _ => {}
                }
            }
            assert!(b.violations().is_empty(), "seed {seed}");
        }
        if b.snapshot().evolution_used {
            evolved += 1;
        }
        match b.result() {
            BattleResult::Victory => wins += 1,
            BattleResult::Defeat => losses += 1,
            _ => capped += 1,
        }
    }
    println!(
        "DUEL_POLICY runs={count} wins={wins} losses={losses} capped={capped} evolved={evolved}"
    );
    println!("combos={combos:?}\nactions={actions:?}");
}
