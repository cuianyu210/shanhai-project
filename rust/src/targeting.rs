//! Stable logical regions; presentation displacement never enters targeting.
#[derive(Clone, Copy, Debug)]
pub struct TargetRegion {
    pub id: u64,
    pub rect: [f32; 4],
    pub anchor: [f32; 2],
}
pub fn hit_enemy(regions: &[TargetRegion], point: [f32; 2]) -> Option<TargetRegion> {
    regions.iter().rev().copied().find(|r| {
        point[0] >= r.rect[0]
            && point[0] < r.rect[0] + r.rect[2]
            && point[1] >= r.rect[1]
            && point[1] < r.rect[1] + r.rect[3]
    })
}
