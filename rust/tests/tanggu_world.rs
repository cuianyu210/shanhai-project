use shanhai_project::world::World;
fn walk(w: &mut World, x: f32, y: f32, n: usize) {
    for _ in 0..n {
        w.step([x, y], 1. / 60.);
    }
}
#[test]
fn speed_collision_and_doors() {
    let mut w = World::tanggu().unwrap();
    let p = w.player();
    walk(&mut w, 1., 1., 12);
    let [x, y] = w.player();
    assert!(((x - p[0]).hypot(y - p[1]) - 20.).abs() < 0.01);
    let mut w = World::tanggu().unwrap();
    walk(&mut w, 0., -1., 300);
    assert!(w.player()[1] >= 100.);
    walk(&mut w, 0., 1., 240);
    assert_eq!(w.map_id(), "village");
    walk(&mut w, 0., 0., 60);
    let pos = w.player();
    walk(&mut w, 0., 0., 60);
    assert_eq!(w.player(), pos);
}
#[test]
fn village_round_trip_and_conversation() {
    let mut w = World::tanggu().unwrap();
    walk(&mut w, 0., 1., 85);
    walk(&mut w, 0., 0., 30);
    assert_eq!(w.map_id(), "village");
    assert_eq!(w.actors().count(), 7);
    let ids = |w: &World| {
        w.actors()
            .map(|(id, _, _)| id.to_owned())
            .collect::<Vec<_>>()
    };
    let before = ids(&w);
    walk(&mut w, 1., 0., 192);
    assert!((w.player()[0] - 672.).abs() < 3.);
    walk(&mut w, 0., -1., 20);
    walk(&mut w, 0., 0., 20);
    assert_eq!(w.map_id(), "home");
    walk(&mut w, 0., 1., 30);
    walk(&mut w, 0., 0., 20);
    assert_eq!(w.map_id(), "village");
    assert_eq!(ids(&w), before);
    walk(&mut w, -1., 0., 192);
    walk(&mut w, 0., -1., 20);
    assert_eq!(w.map_id(), "inn");
}
#[test]
fn conversation_locks_movement_and_residents_keep_their_own_positions() {
    let mut w = World::tanggu().unwrap();
    walk(&mut w, 0., 1., 75);
    walk(&mut w, 0., 0., 24);
    let p = w.player();
    assert_eq!(w.nearby(), Some("lan"));
    w.interact();
    assert_eq!(w.speech().unwrap().name, "阿岚");
    walk(&mut w, 1., 0., 20);
    assert_eq!(w.player(), p);
    assert!(w.dismiss());
    let npc = |w: &World| w.actors().find(|a| a.0 == "tao").unwrap().1.feet;
    let start = npc(&w);
    walk(&mut w, 0., 0., 90);
    assert_ne!(start, npc(&w));
    walk(&mut w, 0., -1., 17);
    let last = w.position("tao").unwrap();
    walk(&mut w, 0., 0., 50);
    assert_eq!(w.map_id(), "inn");
    walk(&mut w, 0., 1., 20);
    assert_eq!(w.map_id(), "village");
    assert_eq!(npc(&w), last);
}
#[test]
fn invalid_doors_are_rejected() {
    let mut data: serde_json::Value =
        serde_json::from_str(include_str!("../../content/tanggu.json")).unwrap();
    data["maps"]["village"]["doors"][0]["spawn"] = "missing".into();
    assert!(World::load(&data.to_string()).is_err());
}
#[test]
fn black_is_a_one_time_handoff() {
    use shanhai_project::{
        battle_flow::*,
        world::{GameFlow, GameSession},
    };
    for branch in [PrologueBranch::Rescue, PrologueBranch::Nightmare] {
        let win = branch == PrologueBranch::Rescue;
        let result = BattleOutcome {
            branch: Some(branch),
            reason: if win {
                OutcomeReason::EnemyDefeated
            } else {
                OutcomeReason::AllyDefeated
            },
            changes: if win {
                vec![CreatureChange {
                    creature: "zheng".into(),
                    stage: "zheng.zero".into(),
                    narrative_regression: true,
                }]
            } else {
                vec![]
            },
            run_finished: false,
        };
        let mut session = GameSession::new().unwrap();
        session.finish_opening(&result);
        assert_eq!(session.flow, GameFlow::Black);
        session.advance([1., 0.], 1.);
        assert_eq!(session.flow, GameFlow::Explore);
        assert_eq!(session.world.player(), [320., 176.]);
        assert_eq!(session.regression, win.then_some(0));
        session.finish_opening(&result);
        assert_eq!(session.flow, GameFlow::Explore);
    }
}
#[test]
fn bed_and_walls_block_feet_but_allow_sliding() {
    let mut w = World::tanggu().unwrap();
    walk(&mut w, -1., 0., 130);
    let [x, y] = w.player();
    assert!((227.0..229.0).contains(&x));
    walk(&mut w, -1., -1., 15);
    assert!(w.player()[1] < y);
    assert!(w.player()[0] >= 227.);
    walk(&mut w, 1., 0., 350);
    assert!(w.player()[0] <= 560.);
}

#[test]
fn local_interactions_and_locked_exit_hint() {
    let mut w = World::tanggu().unwrap();
    assert!(w.nearby().is_none());
    walk(&mut w, 0., -1., 60);
    assert_eq!(w.nearby(), Some("inn.scroll"));
    w.interact();
    let p = w.player();
    assert_eq!(w.speech().unwrap().name, "汤谷图");
    walk(&mut w, 1., 0., 36);
    assert_eq!(w.player(), p);
    assert!(w.dismiss());
    walk(&mut w, 0., 1., 115);
    assert_eq!(w.map_id(), "village");
    w.interact();
    assert!(w.speech().is_none());
}

#[test]
fn five_residents_move_and_the_river_has_a_bank() {
    let mut w = World::tanggu().unwrap();
    walk(&mut w, 0., 1., 75);
    walk(&mut w, 0., 0., 24);
    let x = w.player()[0];
    walk(&mut w, 1., 0., 360);
    assert!(w.player()[0] > x + 400. && w.player()[0] <= 807.);
    let mut w = World::tanggu().unwrap();
    walk(&mut w, 0., 1., 75);
    walk(&mut w, 0., 0., 24);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..1000 {
        for (id, pose, _) in w.actors() {
            if pose.walking {
                seen.insert(id.to_owned());
            }
        }
        w.step([0., 0.], 1. / 60.);
    }
    assert_eq!(seen.len(), 5);
}

// Walk the village on foot. No teleports or changes to combat state.
fn go(w: &mut World, axis: usize, target: f32) {
    let mut dir = [0.; 2];
    for _ in 0..600 {
        let delta = target - w.player()[axis];
        if delta.abs() < 1. {
            return;
        }
        dir[axis] = delta.signum();
        w.step(dir, 1. / 60.);
    }
    panic!(
        "could not reach {axis}:{target} from {:?} in {}",
        w.player(),
        w.map_id()
    );
}
fn visit(w: &mut World, id: &str, x: f32, y: f32) {
    go(w, 0, x);
    walk(w, 0., -1., 19);
    assert_eq!(w.map_id(), id);
    walk(w, 0., 0., 30);
    walk(w, 0., 1., 23);
    assert_eq!(w.map_id(), "village");
    walk(w, 0., 0., 30);
    assert_eq!(w.player(), [x, y]);
}
#[test]
fn all_five_buildings_connect_to_the_same_street() {
    let mut w = World::tanggu().unwrap();
    walk(&mut w, 0., 1., 75);
    walk(&mut w, 0., 0., 25);
    go(&mut w, 0, 171.);
    go(&mut w, 1, 281.);
    visit(&mut w, "herbs", 171., 281.);
    go(&mut w, 1, 324.);
    visit(&mut w, "home", 672., 324.);
    go(&mut w, 0, 594.);
    go(&mut w, 1, 755.);
    visit(&mut w, "weave", 376., 755.);
    visit(&mut w, "fisher", 705., 755.);
    go(&mut w, 0, 594.);
    go(&mut w, 1, 324.);
    visit(&mut w, "inn", 352., 324.);
}
#[test]
fn walking_across_a_doorway_does_not_enter_it() {
    let mut w = World::tanggu().unwrap();
    walk(&mut w, 0., 1., 75);
    walk(&mut w, 0., 0., 25);
    go(&mut w, 0, 399.);
    go(&mut w, 1, 290.);
    go(&mut w, 0, 311.);
    assert_eq!(w.map_id(), "village");
}
#[test]
fn residents_can_say_more_than_one_line_but_sights_stay_the_same() {
    let mut w = World::tanggu().unwrap();
    walk(&mut w, 0., 1., 75);
    walk(&mut w, 0., 0., 25);
    w.interact();
    let first = w.speech().unwrap().line.clone();
    w.dismiss();
    w.interact();
    assert_ne!(w.speech().unwrap().line, first);
    assert_eq!(w.speech().unwrap().name, "阿岚");
}
