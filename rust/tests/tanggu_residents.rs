use shanhai_project::world::{GameFlow, GameSession, World, save::Checkpoint};
use std::collections::BTreeSet;
fn street() -> GameSession {
    let mut s = GameSession::new().unwrap();
    s.flow = GameFlow::Explore;
    for _ in 0..75 {
        s.world.step([0., 1.], 1. / 60.);
    }
    for _ in 0..30 {
        s.world.step([0.; 2], 1. / 60.);
    }
    assert_eq!(s.world.map_id(), "village");
    s
}
#[test]
fn six_residents_have_independent_jobs_and_let_the_player_interact() {
    let mut s = street();
    let w = &mut s.world;
    let mut seen = BTreeSet::new();
    let mut concurrent = 0;
    for _ in 0..2100 {
        w.step([0.; 2], 1. / 60.);
        let mut active = 0;
        for (id, p, _) in w.actors() {
            if let Some((job, t)) = w.activity(id) {
                assert!(!p.walking);
                assert!((0.0..=1.).contains(&t));
                if id == "tao" {
                    assert!((p.feet[0] - 499.).abs() < 32. && p.feet[1] > 450.);
                }
                if id == "zhu" {
                    assert!(p.feet[0] > 770. && p.feet[1] < 350.);
                }
                seen.insert((id.to_owned(), job.caption()));
                active += 1;
            }
        }
        concurrent = concurrent.max(active);
    }
    assert_eq!(seen.len(), 6, "{seen:?}");
    assert!((2..6).contains(&concurrent));
    assert_eq!(w.life().bag, [0; 4]);
    assert_eq!(w.life().coins, 0);
    assert_eq!(w.life().water, 3);
    assert_eq!(w.life().day, 1);
    assert_eq!(w.life().seeds, [4, 2]);
}
#[test]
fn save_during_work_restores_the_phase_and_conversation_pauses_it() {
    let mut s = street();
    for _ in 0..400 {
        if s.world.activity("lan").is_some() {
            break;
        }
        s.world.step([0.; 2], 1. / 60.);
    }
    let before = s.world.activity("lan").unwrap();
    s.world.interact();
    assert_eq!(s.world.speech().unwrap().name, "阿岚");
    for _ in 0..30 {
        s.world.step([0.; 2], 1. / 60.);
    }
    assert_eq!(s.world.activity("lan").unwrap(), before);
    s.world.dismiss();
    let data = Checkpoint::capture(&s, [45, 50], 1)
        .unwrap()
        .encode()
        .unwrap();
    let mut next = Checkpoint::decode(&data).unwrap().resume().unwrap();
    for (id, _, _) in s.world.actors().filter(|a| a.0 != "hero") {
        assert_eq!(s.world.activity(id), next.world.activity(id));
    }
    next.world.step([0.; 2], 0.08);
    assert!(next.world.activity("lan").unwrap().1 > before.1);
}
#[test]
fn invalid_work_stops_are_rejected() {
    let mut data: serde_json::Value =
        serde_json::from_str(include_str!("../../content/tanggu.json")).unwrap();
    data["people"][0]["work"]["stop"] = 999.into();
    assert!(World::load(&data.to_string()).is_err());
}
