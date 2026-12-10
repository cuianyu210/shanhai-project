use shanhai_project::targeting::*;
#[test]
fn arrow_hits_the_pointed_enemy_instead_of_always_first() {
    let regions = [
        TargetRegion {
            id: 7,
            rect: [10., 20., 40., 80.],
            anchor: [30., 60.],
        },
        TargetRegion {
            id: 9,
            rect: [70., 20., 40., 80.],
            anchor: [90., 60.],
        },
    ];
    assert_eq!(hit_enemy(&regions, [90., 60.]).unwrap().id, 9);
    assert_eq!(hit_enemy(&regions, [30., 60.]).unwrap().id, 7);
    assert!(hit_enemy(&regions, [60., 60.]).is_none());
}
