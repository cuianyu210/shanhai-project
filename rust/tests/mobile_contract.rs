//! Replay identical player intent across mobile frame rates and coarse frame delivery.
use shanhai_project::{combat::DemoCombat, content::ContentCatalog, duel::DuelCombat};
use std::sync::Arc;

fn opening() -> DuelCombat {
    let catalog = ContentCatalog::from_json(include_str!("../../content/opening.json")).unwrap();
    DuelCombat::new(Arc::new(catalog), "opening.duel", 6).unwrap()
}

fn play(b: &mut DuelCombat, name: &str) {
    let id = b
        .snapshot()
        .zones
        .hand
        .into_iter()
        .find(|id| b.card(*id).unwrap().id == name)
        .unwrap();
    b.submit(id).unwrap();
}

#[test]
fn four_seconds_is_inclusive_at_different_frame_rates() {
    for hz in [15, 30, 60, 90, 120] {
        for extra in [-1, 0, 1] {
            let mut b = opening();
            play(&mut b, "zheng.one.red_claw");
            for _ in 0..4 * hz + extra {
                b.advance(1. / hz as f32).unwrap();
            }
            play(&mut b, "zheng.one.tail_guard");
            b.advance(2.).unwrap();
            assert_eq!(
                b.snapshot()
                    .used_combos
                    .contains(&"zheng.one.cover".to_string()),
                extra <= 0,
                "{hz} Hz, {extra:+} frame"
            );
            assert!(b.violations().is_empty());
        }
    }
}

#[test]
fn double_submit_and_duplicate_turn_do_not_double_charge_or_draw() {
    let mut b = DemoCombat::new_opening(42);
    let s = b.snapshot();
    let id = *s
        .zones
        .hand
        .iter()
        .find(|&&id| b.card_kind(id).unwrap().content().unwrap().id == "zheng.one.red_claw")
        .unwrap();
    let target = b.card_kind(id).unwrap().target();
    b.submit_card(id, target).unwrap();
    assert!(b.submit_card(id, target).is_err());
    b.advance_time(0.9).unwrap();
    let paid = b.snapshot();
    assert_eq!(
        (paid.ally.spirit, paid.boss.health, paid.boss.action_counter),
        (2, s.boss.health - 6, s.boss.action_counter - 1)
    );
    b.end_turn(s.turn).unwrap();
    assert!(b.end_turn(s.turn).is_err());
    b.advance_time(5.).unwrap();
    assert_eq!(b.turn(), s.turn + 1);
    assert!(b.end_turn(s.turn).is_err());
    assert_eq!(b.snapshot().zones.hand.len(), 5);
}

#[test]
fn paid_choice_survives_stall_and_replayed_confirmation() {
    let mut b = DemoCombat::new_opening(42);
    let s = b.snapshot();
    let id = *s
        .zones
        .hand
        .iter()
        .find(|&&id| b.card_kind(id).unwrap().numeric_id() == 1009)
        .unwrap();
    b.submit_card(id, b.card_kind(id).unwrap().target())
        .unwrap();
    b.advance_time(1.).unwrap();
    let paid = b.snapshot();
    let c = paid.pending_choice.clone().unwrap();
    assert!(b.end_turn(paid.turn).is_err());
    b.advance_time(30.).unwrap();
    assert_eq!(b.snapshot().pending_choice, Some(c.clone()));
    b.choose_card(c.id, c.candidates[0]).unwrap();
    assert!(b.choose_card(c.id, c.candidates[0]).is_err());
    b.advance_time(1.).unwrap();
    let after = b.snapshot();
    assert_eq!(after.ally.spirit, paid.ally.spirit);
    assert_eq!(after.turn, paid.turn);
    assert_eq!(
        after
            .zones
            .hand
            .iter()
            .filter(|&&id| id == c.candidates[0])
            .count(),
        1
    );
    assert!(after.zones.revealed.is_empty());
}
