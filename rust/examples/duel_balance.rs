//! Reproducible public-information policy; its win rate is not a human estimate.
use shanhai_project::{
    combat::{BattleResult, ChoiceKind, PendingChoice},
    content::{ContentCatalog, Effect, EffectTarget, StatusKind},
    duel::{DuelCombat, DuelEvent, DuelSnapshot},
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
fn select_candidate(b: &DuelCombat, choice: &PendingChoice) -> u64 {
    *choice
        .candidates
        .iter()
        .min_by_key(|id| match choice.kind {
            ChoiceKind::Scry => -score(b, **id),
            ChoiceKind::ExhaustHand => score(b, **id),
        })
        .unwrap()
}

fn next_combo_card(b: &DuelCombat, s: &DuelSnapshot) -> Option<u64> {
    let progress = b.combo_progress();
    let mut best = None;
    let mut preview = None;
    for id in &b.stage().combos {
        let recipe = b.catalog.combo(id).unwrap();
        if s.used_combos.contains(id)
            || s.locked_combos.contains(id)
            || !recipe.sequence.starts_with(progress)
        {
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
        if cost > usize::from(b.available_energy()) || chosen.is_empty() {
            continue;
        }
        // Compare remaining cards and their bonus using only visible information.
        // This is a heuristic, not a look-ahead into future draws or AI actions.
        let incoming = preview.get_or_insert_with(|| b.enemy_preview());
        let mut damage = 0;
        let mut shield = 0;
        let mut weak = 0;
        let mut setup = 0;
        let cards = chosen.iter().flat_map(|&i| &b.card(i).unwrap().effects);
        for effect in cards.chain(recipe.effects.iter().map(|cue| &cue.effect)) {
            match effect {
                Effect::Damage { amount, hits, .. } => damage += *amount * *hits as i32,
                Effect::Shield { amount } => shield += amount,
                Effect::Status {
                    status: StatusKind::Weak,
                    target: EffectTarget::Enemy,
                    amount,
                } => weak += i32::from(*amount),
                Effect::Status {
                    status: StatusKind::Exposed,
                    target: EffectTarget::Enemy,
                    amount,
                }
                | Effect::Status {
                    status: StatusKind::Hunt,
                    target: EffectTarget::Own,
                    amount,
                } => setup += 3 * i32::from(*amount),
                Effect::Status {
                    status: StatusKind::Radiance,
                    target: EffectTarget::Own,
                    amount,
                } => setup += 2 * i32::from(*amount),
                _ => {}
            }
        }
        // Estimate only the next attack; never credit more prevention than damage.
        if weak > 0 && s.enemy.status.stun == 0 {
            shield += incoming.hits.iter().map(|&hit| hit.min(3)).sum::<i32>();
        }
        let value = damage + setup + shield.min(incoming.health_loss);
        let candidate = (value, id, chosen[0]);
        best = Some(best.map_or(candidate, |old| std::cmp::max(old, candidate)));
    }
    best.map(|(_, _, card)| card)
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
                let selected = select_candidate(&b, &choice);
                b.choose(choice.id, selected).unwrap();
            } else if !b.input_locked() && b.pending_count() == 0 {
                let next = next_combo_card(&b, &s).or_else(|| {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choose_attack_or_cover_by_intent_not_recipe_order() {
        let mut c = ContentCatalog::from_json(include_str!("../../content/opening.json")).unwrap();
        for _ in 0..2 {
            for (seed, first) in [(6, "zheng.one.tail_guard"), (14, "zheng.one.red_claw")] {
                let b = DuelCombat::new(Arc::new(c.clone()), "opening.duel", seed).unwrap();
                let id = next_combo_card(&b, &b.snapshot()).unwrap();
                assert_eq!(b.card(id).unwrap().id, first, "seed {seed}");
            }
            c.stages[0].combos.reverse();
        }
    }

    #[test]
    fn scry_keeps_the_best_candidate_and_exhaust_removes_the_worst() {
        let c = Arc::new(
            ContentCatalog::from_json(include_str!("../../content/opening.json")).unwrap(),
        );
        for (key, keep) in [("zheng.one.find_opening", true), ("zheng.one.burn", false)] {
            let mut b =
                DuelCombat::new(c.clone(), "opening.duel", if keep { 42 } else { 37 }).unwrap();
            let id = b
                .snapshot()
                .zones
                .hand
                .into_iter()
                .find(|&i| b.card(i).unwrap().id == key)
                .unwrap();
            b.submit(id).unwrap();
            b.advance(1.).unwrap();
            let choice = b.snapshot().choice.unwrap();
            let scores = choice.candidates.iter().map(|&i| score(&b, i));
            let (low, high) = (scores.clone().min().unwrap(), scores.max().unwrap());
            assert!(low < high);
            let selected = select_candidate(&b, &choice);
            assert_eq!(score(&b, selected), if keep { high } else { low }, "{key}");
            b.choose(choice.id, selected).unwrap();
            assert_eq!(b.snapshot().zones.hand.contains(&selected), keep);
        }
    }
}
