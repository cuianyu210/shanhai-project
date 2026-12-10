use shanhai_project::{cards::CardKind, combat::*};
pub fn three_attacks(config: DemoConfig) -> DemoCombat {
    (0..10000)
        .map(|s| DemoCombat::with_config(s, config))
        .find(|b| {
            let h: Vec<_> = b
                .snapshot()
                .zones
                .hand
                .into_iter()
                .filter_map(|id| b.card_kind(id))
                .collect();
            h.iter().filter(|k| **k == CardKind::RedClaw).count() == 2
                && h.contains(&CardKind::StoneRend)
                && h.contains(&CardKind::StoneCry)
        })
        .unwrap()
}
pub fn attacks(b: &DemoCombat) -> Vec<u64> {
    let mut ids: Vec<_> = b
        .snapshot()
        .zones
        .hand
        .into_iter()
        .filter(|id| {
            matches!(
                b.card_kind(*id),
                Some(CardKind::RedClaw | CardKind::StoneRend)
            )
        })
        .collect();
    ids.sort_by_key(|id| b.card_kind(*id) != Some(CardKind::StoneRend));
    ids
}
