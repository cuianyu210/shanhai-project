//! Read-only simulations for the opt-in companion, never the live combat RNG.
use super::*;
use crate::combat::{BattleResult, ChoiceKind};

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub(crate) struct Plan {
    pub position: usize,
    pub line: Vec<String>,
    pub combo: Option<String>,
    pub wins: usize,
    pub samples: usize,
    pub lethal: bool,
}

struct Route {
    cards: Vec<u64>,
    combo: Option<String>,
    value: i32,
}

// A cheap continuation policy for trials. Damage, charges and timing are
// always resolved by DuelCombat, including actions between two combo cards.
fn utility(b: &DuelCombat, effects: impl Iterator<Item = impl std::borrow::Borrow<Effect>>) -> i32 {
    effects
        .map(|item| match item.borrow() {
            Effect::Damage { amount, hits, .. } => amount * *hits as i32,
            Effect::Shield { amount } => {
                if b.ally.status.invulnerable {
                    0
                } else {
                    (*amount).min((14 - b.ally.guard).max(0))
                }
            }
            Effect::Heal { amount } => (*amount).min(b.ally.max_health - b.ally.health),
            Effect::Draw { count } | Effect::Scry { count } => {
                if b.ally.status.no_draw {
                    0
                } else {
                    3 * *count as i32
                }
            }
            Effect::Energy { .. } => {
                if b.zones.hand.len() > 2 {
                    12
                } else {
                    0
                }
            }
            Effect::Status {
                status: StatusKind::Weak,
                amount,
                ..
            } => 4 * i32::from(*amount),
            Effect::Status {
                status: StatusKind::Hunt,
                amount,
                ..
            } => 3 * i32::from(*amount),
            _ => 2,
        })
        .sum()
}

fn combos(b: &DuelCombat) -> Vec<Route> {
    let mut routes = Vec::new();
    for key in &b.stage().combos {
        if b.used_combos.contains(key) || b.locked_combos.contains(key) {
            continue;
        }
        let recipe = b.catalog.combo(key).unwrap();
        let Some(rest) = recipe.sequence.strip_prefix(b.combo_progress()) else {
            continue;
        };
        let mut cards = Vec::new();
        let mut energy = 0;
        let mut value = 0;
        for name in rest {
            let Some(&id) = b
                .zones
                .hand
                .iter()
                .find(|id| !cards.contains(*id) && b.card(**id).unwrap().id == *name)
            else {
                break;
            };
            let c = b.card(id).unwrap();
            energy += c.cost;
            value += utility(b, c.effects.iter());
            cards.push(id);
        }
        if cards.len() != rest.len() || cards.is_empty() {
            continue;
        }
        if energy > b.available_energy() {
            if !b.combo_progress().is_empty() {
                continue;
            }
            let Some(&charge) = b.zones.hand.iter().find(|&&id| b.can_play(id) && b.card(id).unwrap().effects.iter().any(|e| matches!(e,Effect::Energy{amount} if b.available_energy()+amount>=energy))) else {continue};
            cards.insert(0, charge);
        }
        value += utility(b, recipe.effects.iter().map(|e| &e.effect));
        routes.push(Route {
            cards,
            combo: Some(recipe.name.clone()),
            value,
        });
    }
    routes
}

fn follow(b: &DuelCombat) -> Option<u64> {
    if let Some(c) = &b.choice {
        return c.candidates.iter().copied().max_by_key(|&id| {
            let value = utility(b, b.card(id).unwrap().effects.iter());
            if c.kind == ChoiceKind::Scry {
                value
            } else {
                -value
            }
        });
    }
    if let Some(route) = combos(b).into_iter().max_by_key(|r| r.value) {
        return Some(route.cards[0]);
    }
    b.zones
        .hand
        .iter()
        .copied()
        .filter(|&id| b.can_play(id))
        .max_by_key(|&id| {
            let c = b.card(id).unwrap();
            10 * utility(b, c.effects.iter()) / i32::from(c.cost.max(1))
        })
}

fn step(b: &mut DuelCombat, id: Option<u64>) -> bool {
    let result = match (&b.choice, id) {
        (Some(c), Some(id)) => b.choose(c.id, id),
        (None, Some(id)) => b.submit(id),
        (_, None) => b.end_turn(b.turn),
    };
    if result.is_err() {
        return false;
    }
    for _ in 0..64 {
        if b.advance(0.2).is_err() {
            return false;
        }
        b.events.clear();
        if b.closing.is_some()
            || b.result() != BattleResult::InProgress
            || b.choice.is_some()
            || (b.pending_count() == 0 && !b.input_locked())
        {
            return true;
        }
    }
    false
}

fn winner(b: &DuelCombat) -> Option<bool> {
    b.closing.as_ref().map(|c| c.victory).or(match b.result() {
        BattleResult::Victory => Some(true),
        BattleResult::Defeat => Some(false),
        _ => None,
    })
}

pub(crate) fn recommend(b: &DuelCombat, samples: usize) -> Plan {
    let mut routes = Vec::new();
    let options = b.choice.as_ref().map_or(&b.zones.hand, |c| &c.candidates);
    let mut seen = BTreeSet::new();
    for &id in options {
        if (b.choice.is_some() || b.can_play(id)) && seen.insert(b.card_index(id)) {
            let mut value = utility(b, b.card(id).unwrap().effects.iter());
            if b.choice
                .as_ref()
                .is_some_and(|c| c.kind == ChoiceKind::ExhaustHand)
            {
                value = -value;
            }
            routes.push(Route {
                cards: vec![id],
                combo: None,
                value,
            });
        }
    }
    if b.can_end_turn() {
        routes.extend(combos(b));
        routes.push(Route {
            cards: vec![],
            combo: None,
            value: 0,
        });
    }
    // Common random numbers: draw order and enemy rolls are independent of
    // the live seed. Canonicalize first so reversing the hidden deck changes nothing.
    let mut base = b.clone();
    base.events.clear();
    base.zones.draw_pile.sort_unstable();
    let mut plans = Vec::new();
    for route in routes {
        let mut wins = 0;
        let mut forced_win = true;
        let mut survived = true;
        let mut completes = true;
        let mut margin = 0;
        for trial in 0..samples {
            let mut sim = base.clone();
            sim.rng = SeededRng::new(0x73a9e5 + 19391 * trial as u64);
            shuffle(&mut sim.zones.draw_pile, &mut sim.rng);
            if route.cards.is_empty() {
                step(&mut sim, None);
            }
            for &id in &route.cards {
                if winner(&sim).is_some() || !step(&mut sim, Some(id)) {
                    break;
                }
            }
            if let Some(name) = &route.combo {
                completes &= sim
                    .used_combos
                    .iter()
                    .any(|id| sim.catalog.combo(id).is_some_and(|c| c.name == *name));
            }
            forced_win &= winner(&sim) == Some(true);
            survived &= winner(&sim) != Some(false);
            for _ in 0..120 {
                if winner(&sim).is_some() {
                    break;
                }
                let next = follow(&sim);
                if !step(&mut sim, next) {
                    break;
                }
            }
            wins += usize::from(winner(&sim) == Some(true));
            margin += sim.ally.health - sim.enemy.health;
        }
        if !completes {
            continue;
        }
        let position = route.cards.first().map_or(0, |card| {
            options.iter().position(|id| id == card).unwrap() + 1
        });
        let rank = (
            forced_win,
            survived,
            wins,
            route.combo.is_some(),
            margin,
            route.value,
        );
        let line = route
            .cards
            .iter()
            .map(|&id| b.card(id).unwrap().name.clone())
            .collect();
        plans.push((
            rank,
            Plan {
                position,
                line,
                combo: route.combo,
                wins,
                samples,
                lethal: forced_win,
            },
        ));
    }
    plans.into_iter().max_by_key(|p| p.0).unwrap().1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "manual release benchmark: full matches across paired seeds"]
    fn paired_matches() {
        let catalog = Arc::new(
            ContentCatalog::from_json(include_str!("../../../content/opening.json")).unwrap(),
        );
        let mut wins = [0, 0];
        let mut calls = 0;
        let mut combos_played = [0, 0];
        let start = std::time::Instant::now();
        for seed in 0..40 {
            for policy in 0..2 {
                let mut b = DuelCombat::new(catalog.clone(), "opening.duel", seed).unwrap();
                for _ in 0..120 {
                    if winner(&b).is_some() {
                        break;
                    }
                    let id = if policy == 0 {
                        follow(&b)
                    } else {
                        calls += 1;
                        let plan = recommend(&b, 32);
                        let options = b.choice.as_ref().map_or(&b.zones.hand, |c| &c.candidates);
                        plan.position.checked_sub(1).map(|i| options[i])
                    };
                    let used = b.used_combos.len();
                    assert!(step(&mut b, id));
                    combos_played[policy] += usize::from(b.used_combos.len() > used);
                }
                wins[policy] += usize::from(winner(&b).unwrap());
            }
        }
        println!(
            "40 paired seeds wins {wins:?} combos {combos_played:?} calls {calls} elapsed {:?}",
            start.elapsed()
        );
    }

    fn hand(names: &[&str]) -> DuelCombat {
        let catalog =
            ContentCatalog::from_json(include_str!("../../../content/opening.json")).unwrap();
        let mut b = DuelCombat::new(Arc::new(catalog), "opening.duel", 42).unwrap();
        b.zones.draw_pile.append(&mut b.zones.hand);
        for name in names {
            let i = b
                .zones
                .draw_pile
                .iter()
                .position(|&id| b.card(id).unwrap().name == *name)
                .unwrap();
            b.zones.hand.push(b.zones.draw_pile.remove(i));
        }
        b.intent = b
            .catalog
            .actions
            .iter()
            .position(|a| a.id == "jinwu.pounce")
            .unwrap();
        b
    }

    #[test]
    fn ultimate_after_enemy_insertion_and_hidden_order_independence() {
        let mut b = hand(&["蓄力", "挥爪", "横扫", "顶撞"]);
        b.ally.spirit = 5;
        b.counter = 2;
        b.enemy.health = 135;
        b.submit(b.zones.hand[0]).unwrap();
        b.advance(0.8).unwrap();
        let before = b.snapshot();
        let plan = recommend(&b, 8);
        assert_eq!(plan.combo.as_deref(), Some("绝·五尾崩天"));
        assert_eq!(plan.line, ["挥爪", "横扫", "顶撞"]);
        assert_eq!(plan.wins, 8);
        assert_eq!(b.zones, before.zones);
        b.zones.draw_pile.reverse();
        b.rng = SeededRng::new(1234);
        assert_eq!(plan, recommend(&b, 8));
    }

    #[test]
    fn block_instead_of_dying_mid_combo() {
        let mut b = hand(&["挥爪", "盘尾", "护身"]);
        b.counter = 1;
        b.ally.health = 4;
        b.evolution_used = true;
        b.enemy.health = 25;
        assert_eq!(recommend(&b, 12).position, 3);
    }
}
