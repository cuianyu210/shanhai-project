use shanhai_project::world::{
    GameFlow, GameSession,
    life::{LifeKey, Panel},
    save::Checkpoint,
};

fn started() -> GameSession {
    let mut s = GameSession::new().unwrap();
    s.flow = GameFlow::Explore;
    s
}
#[test]
fn reentering_changes_the_action_without_spending_anything() {
    let mut s = started();
    s.world.life_key(LifeKey::Switch);
    s.world.life_key(LifeKey::Guide);
    let mut seen = std::collections::HashSet::new();
    for generation in 1..=6 {
        let last = s.world.player();
        let bytes = Checkpoint::capture(&s, [37, 68], generation)
            .unwrap()
            .encode()
            .unwrap();
        let c = Checkpoint::decode(&bytes).unwrap();
        assert_eq!(c.volume, [37, 68]);
        s = c.resume().unwrap();
        assert_eq!(s.flow, GameFlow::Explore);
        let a = s.world.arrival().unwrap();
        assert_ne!(s.world.player(), last);
        if generation <= 5 {
            assert!(seen.insert(a));
        }
        assert_eq!(s.world.life().panel, Panel::None);
        assert_eq!(s.world.life().day, 1);
        assert_eq!(s.world.life().selected, 1);
        assert_eq!(s.world.life().seeds, [4, 2]);
        assert_eq!(s.world.life().bag, [0; 4]);
        assert_eq!(s.world.life().water, 3);
        s.world.step([0., 1.], 1. / 60.);
        assert!(s.world.arrival().is_none());
    }
}
#[test]
fn a_battle_is_not_a_village_save() {
    assert!(Checkpoint::capture(&GameSession::new().unwrap(), [80, 80], 1).is_err());
}

#[test]
fn persistent_progress_and_resident_lines_survive_but_not_open_panels() {
    use shanhai_project::battle_flow::PrologueBranch;
    let mut s = started();
    s.branch = Some(PrologueBranch::Rescue);
    s.regression = Some(0);
    for _ in 0..75 {
        s.world.step([0., 1.], 1. / 60.);
    }
    for _ in 0..30 {
        s.world.step([0.; 2], 1. / 60.);
    }
    s.world.interact();
    let first = s.world.speech().unwrap().line.clone();
    s.world.dismiss();
    s.world.interact();
    let second = s.world.speech().unwrap().line.clone();
    assert_ne!(first, second);
    let before = s.world.position("tao").unwrap();
    let mut data = serde_json::to_value(Checkpoint::capture(&s, [11, 99], 9).unwrap()).unwrap();
    data["coins"] = 432.into();
    data["day"] = 73.into();
    data["bag"] = serde_json::json!([3, 5, 1, 9]);
    let restored = Checkpoint::decode(&serde_json::to_vec(&data).unwrap())
        .unwrap()
        .resume()
        .unwrap();
    assert_eq!(restored.world.position("tao"), Some(before));
    assert_eq!(restored.world.life().bag, [3, 5, 1, 9]);
    assert_eq!(restored.world.life().coins, 432);
    assert_eq!(restored.world.life().day, 73);
    assert_eq!(restored.branch, Some(PrologueBranch::Rescue));
    assert_eq!(restored.regression, Some(0));
    assert!(restored.world.speech().is_none());
    let again =
        serde_json::to_value(Checkpoint::capture(&restored, [11, 99], 10).unwrap()).unwrap();
    assert_eq!(again["residents"]["lan"]["line"], second);
    assert_eq!(again["residents"], data["residents"]);
    assert_ne!(again["arrival"], data["arrival"]);
}

#[test]
fn never_restore_an_invalid_crop_or_patrol_or_an_unknown_version() {
    let data = serde_json::to_value(Checkpoint::capture(&started(), [1, 2], 1).unwrap()).unwrap();
    for pointer in [
        "/version",
        "/day",
        "/selected",
        "/plots/1/crop",
        "/water",
        "/residents/lan/next",
        "/residents/tao/feet/0",
    ] {
        let mut bad = data.clone();
        *bad.pointer_mut(pointer).unwrap() = if pointer == "/day" {
            0.into()
        } else if pointer.ends_with("/0") {
            1000.into()
        } else {
            253.into()
        };
        assert!(
            Checkpoint::decode(&serde_json::to_vec(&bad).unwrap())
                .and_then(|c| c.resume())
                .is_err(),
            "{pointer}"
        );
    }
}
