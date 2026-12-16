use shanhai_project::world::{World, life::LifeKey};

fn go(w: &mut World, axis: usize, goal: f32) {
    for _ in 0..500 {
        let gap = goal - w.player()[axis];
        if gap.abs() < 1. {
            return;
        }
        let mut dir = [0.; 2];
        dir[axis] = gap.signum();
        w.step(dir, 1. / 60.);
    }
    panic!("blocked {:?} in {}", w.player(), w.map_id());
}
fn door(w: &mut World, to: &str) {
    let y = if to == "village" { 1. } else { -1. };
    for _ in 0..160 {
        if w.map_id() == to {
            break;
        }
        w.step([0., y], 1. / 60.);
    }
    assert_eq!(w.map_id(), to);
    for _ in 0..25 {
        w.step([0.; 2], 1. / 60.);
    }
}
#[test]
fn farm_sleep_harvest_trade_and_replant() {
    let mut w = World::tanggu().unwrap();
    door(&mut w, "village");
    go(&mut w, 1, 493.);
    go(&mut w, 0, 383.);
    assert!(w.prompt().unwrap().contains("翻土"));
    for _ in 0..3 {
        w.interact();
    }
    assert_eq!(w.life().seeds, [3, 2]);
    assert_eq!(w.life().water, 2);
    w.interact();
    assert_eq!(w.life().water, 2);
    go(&mut w, 0, 419.);
    w.interact();
    w.interact();
    go(&mut w, 0, 352.);
    go(&mut w, 1, 324.);
    door(&mut w, "inn");
    go(&mut w, 1, 195.);
    go(&mut w, 0, 165.);
    w.interact();
    assert!(w.dismiss());
    assert_eq!(w.life().day, 1);
    w.interact();
    w.interact();
    assert_eq!(w.life().day, 2);
    go(&mut w, 0, 320.);
    door(&mut w, "village");
    go(&mut w, 1, 493.);
    go(&mut w, 0, 419.);
    assert!(w.prompt().unwrap().contains("浇水"));
    go(&mut w, 0, 383.);
    w.interact();
    assert_eq!(w.life().bag, [1, 0, 0, 0]);
    go(&mut w, 0, 594.);
    go(&mut w, 1, 454.);
    go(&mut w, 0, 668.);
    w.interact();
    assert!(w.life().modal());
    let coins = w.life().coins;
    w.interact();
    assert!(w.life().coins > coins);
    let paid = w.life().coins;
    w.interact();
    assert_eq!(paid, w.life().coins);
    w.life_key(LifeKey::BuyFirst);
    assert_eq!(w.life().seeds[0], 3);
    assert!(w.dismiss());
}
#[test]
fn fishing_miss_catch_and_cancel() {
    let mut w = World::tanggu().unwrap();
    door(&mut w, "village");
    go(&mut w, 0, 799.);
    go(&mut w, 1, 303.);
    assert!(w.prompt().unwrap().contains("抛竿"));
    w.interact();
    assert!(w.life().modal());
    let pos = w.player();
    w.step([0., 1.], 0.01);
    assert_eq!(w.player(), pos);
    w.interact();
    assert_eq!(w.life().bag, [0; 4]);
    w.interact();
    assert!(w.dismiss());
    assert!(!w.life().modal());
    w.interact();
    for _ in 0..160 {
        w.step([0.; 2], 1. / 60.);
        if w.life().on_target() {
            break;
        }
    }
    assert!(w.life().on_target());
    w.interact();
    assert_eq!(w.life().bag.iter().sum::<u32>(), 1);
}
#[test]
fn the_side_of_the_bed_is_reachable_from_wake_without_a_detour() {
    let mut w = World::tanggu().unwrap();
    for _ in 0..80 {
        w.step([-1., 0.], 1. / 60.);
    }
    w.interact();
    assert_eq!(w.life().panel, shanhai_project::world::life::Panel::Rest);
    assert!(w.dismiss());
    assert_eq!(w.life().day, 1);
}

#[test]
fn every_plot_is_reachable_and_can_be_watered() {
    use shanhai_project::world::life::{Focus, PLOTS};
    let mut w = World::tanggu().unwrap();
    door(&mut w, "village");
    go(&mut w, 1, 493.);
    for (i, [x, y]) in PLOTS.into_iter().enumerate() {
        if i == 3 {
            go(&mut w, 0, 499.);
            go(&mut w, 1, 463.);
            assert_eq!(w.focus(), Some(Focus::Well));
            w.interact();
        }
        if i == 4 {
            w.life_key(LifeKey::Switch);
        }
        go(&mut w, 1, y);
        go(&mut w, 0, x);
        assert_eq!(w.focus(), Some(Focus::Plot(i)));
        for _ in 0..3 {
            w.interact();
        }
    }
    assert_eq!(w.life().seeds, [0, 0]);
    assert_eq!(w.life().water, 0);
    assert!(w.life().plots.iter().all(|p| p.wet));
}
