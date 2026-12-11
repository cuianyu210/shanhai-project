use shanhai_project::{cards::CardKind, combat::*};

#[test]
fn card_text_colors_live_damage_without_changing_other_effects_or_state() {
    let mut battle = DemoCombat::new_tutorial(42);
    assert_eq!(
        battle.card_description(CardKind::HiddenClaw).render(true),
        "造成 4 点伤害。\n本回合结束时保留全部手牌。"
    );
    for kind in [CardKind::HiddenClaw, CardKind::TailGuard] {
        let id = battle
            .snapshot()
            .zones
            .hand
            .into_iter()
            .find(|id| battle.card_kind(*id) == Some(kind))
            .unwrap();
        battle.submit_card(id, kind.target()).unwrap();
        battle.advance_time(4.).unwrap();
    }
    battle.end_turn(1).unwrap();
    battle.advance_time(4.).unwrap();
    let claw = battle
        .snapshot()
        .zones
        .hand
        .into_iter()
        .find(|id| battle.card_kind(*id) == Some(CardKind::FierceClaw))
        .unwrap();
    battle
        .submit_card(claw, CardKind::FierceClaw.target())
        .unwrap();
    battle.advance_time(4.).unwrap();
    let before = battle.snapshot();
    assert_eq!(
        battle.card_description(CardKind::RedClaw).render(true),
        "造成 [color=#287B61]9[/color] 点伤害。"
    );
    assert_eq!(battle.card_text(CardKind::RedClaw), "造成 9 点伤害。");
    assert_eq!(
        battle.card_description(CardKind::TailGuard).render(true),
        "获得 6 点护盾。"
    );
    assert_eq!(battle.snapshot(), before);

    let mut weak = DemoCombat::with_rules(
        42,
        DemoConfig::default(),
        EncounterRules {
            attacks: [0; 4],
            ..EncounterRules::TRAINING
        },
    );
    for turn in 1..=2 {
        weak.end_turn(turn).unwrap();
        weak.advance_time(4.).unwrap();
    }
    assert_eq!(
        weak.card_description(CardKind::TrailPounce).render(true),
        "造成 [color=#A9474C]0[/color] 点伤害。\n随后抽 1 张牌。"
    );
}
