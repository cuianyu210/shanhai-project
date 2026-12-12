use shanhai_project::content::ContentCatalog;

#[test]
fn rejects_a_card_without_its_creature_owner() {
    let json = r#"{
      "version":1,
      "creatures":[], "stages":[], "combos":[], "actions":[], "encounters":[],
      "cards":[{"id":"orphan","owner":"missing","name":"挥爪","category":"attack",
        "cost":1,"target":"enemy","effects":[{"op":"damage","amount":6}],
        "animation":"claw","portrait":"res://images/cards/portraits/0.svg"}]
    }"#;
    let error = ContentCatalog::from_json(json).unwrap_err().to_string();
    assert!(
        error.contains("orphan") && error.contains("missing"),
        "{error}"
    );
}

#[test]
fn opening_catalog_has_independent_decks_and_loads_fourth_stage_directly() {
    let catalog = ContentCatalog::from_json(include_str!("../../content/opening.json")).unwrap();
    let one = catalog.stage("zheng.one").unwrap();
    let two = catalog.stage("zheng.two").unwrap();
    assert_eq!((one.deck.len(), two.deck.len()), (16, 12));
    assert_eq!(
        one.deck
            .iter()
            .map(|e| usize::from(e.copies))
            .sum::<usize>(),
        20
    );
    assert_eq!(
        two.deck
            .iter()
            .map(|e| usize::from(e.copies))
            .sum::<usize>(),
        20
    );
    assert_eq!((one.combos.len(), two.combos.len()), (6, 6));
    assert_eq!(catalog.stage("jinwu.final").unwrap().ordinal, 4);
    assert!(!catalog.stages.iter().any(|s| s.ordinal == 3));
    assert!(catalog.stage("jinwu.final").unwrap().deck.is_empty());
}

#[test]
fn rejects_ambiguous_recipes_and_foreign_cards() {
    let mut catalog =
        ContentCatalog::from_json(include_str!("../../content/opening.json")).unwrap();
    catalog.combos[1].sequence = catalog.combos[0].sequence.clone();
    assert!(
        catalog.validate().is_err(),
        "duplicate recipes must not double-award"
    );
    let mut catalog =
        ContentCatalog::from_json(include_str!("../../content/opening.json")).unwrap();
    catalog.cards[0].owner = "jinwu".into();
    assert!(
        catalog.validate().is_err(),
        "Zheng must not load a Jinwu card"
    );
}
