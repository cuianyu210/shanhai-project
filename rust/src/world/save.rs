//! Stable save data, independent of Godot nodes, battle snapshots and transient UI.
use super::{
    GameFlow, GameSession, HERO, Point, Pose, PrologueBranch, World, distance,
    life::{CAPACITY, CROPS, DAYS, Plot},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VERSION: u32 = 1;
pub const INTRO_SECONDS: f32 = 3.6;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Arrival {
    Fishing,
    Tea,
    Herbs,
    Silk,
    Fruit,
}
impl Arrival {
    const ALL: [Self; 5] = [
        Self::Fishing,
        Self::Tea,
        Self::Herbs,
        Self::Silk,
        Self::Fruit,
    ];
    fn place(self) -> (&'static str, Point) {
        match self {
            Self::Fishing => ("village", [798., 308.]),
            Self::Tea => ("inn", [386., 246.]),
            Self::Herbs => ("herbs", [428., 260.]),
            Self::Silk => ("weave", [385., 245.]),
            Self::Fruit => ("village", [211., 458.]),
        }
    }
    pub fn caption(self) -> &'static str {
        match self {
            Self::Fishing => "河湾  ·  静候鱼讯",
            Self::Tea => "客舍  ·  啜一口热茶",
            Self::Herbs => "药庐  ·  细辨草香",
            Self::Silk => "织坊  ·  迎光看绢",
            Self::Fruit => "桑果摊  ·  尝一颗桑葚",
        }
    }
}
impl World {
    pub fn arrival(&self) -> Option<Arrival> {
        self.last_arrival.filter(|_| self.arrival_left > 0.)
    }
    pub fn arrival_time(&self) -> f32 {
        INTRO_SECONDS - self.arrival_left
    }
    pub(super) fn end_arrival(&mut self) {
        self.arrival_left = 0.;
    }
    pub(crate) fn recovered(&mut self) {
        self.life.say("最近一次存档损坏，已恢复上一份进度");
    }
    // Advance through a ring of actions, skipping the spot just left and occupied locations.
    fn next_arrival(&self) -> Result<Arrival, String> {
        let all = Arrival::ALL;
        let next = all
            .iter()
            .position(|a| Some(*a) == self.last_arrival)
            .map_or(0, |i| i + 1);
        all.into_iter()
            .cycle()
            .skip(next)
            .take(all.len() - 1)
            .find(|a| {
                let (map, p) = a.place();
                self.maps
                    .get(map)
                    .is_some_and(|m| m.clear(p) && m.door(p).is_none())
                    && self.ecs.poses.iter().all(|(id, q)| {
                        q.map != map || distance(q.feet, p) > if id == HERO { 60. } else { 22. }
                    })
            })
            .ok_or_else(|| "汤谷没有可用的落脚点".to_string())
    }
}
#[derive(Serialize, Deserialize)]
struct ResidentState {
    feet: Point,
    facing: u8,
    next: usize,
    pause: f32,
    #[serde(default)]
    work_left: f32,
    seed: u32,
    line: String,
}
#[derive(Serialize, Deserialize)]
pub struct Checkpoint {
    pub version: u32,
    pub generation: u64,
    pub volume: [u8; 2],
    branch: Option<PrologueBranch>,
    regression: Option<u8>,
    arrival: Arrival,
    day: u32,
    coins: u32,
    seeds: [u32; 2],
    water: u8,
    bag: [u32; 4],
    selected: usize,
    plots: [Plot; 6],
    casts: u32,
    residents: BTreeMap<String, ResidentState>,
}
impl Checkpoint {
    pub fn capture(
        session: &GameSession,
        volume: [u8; 2],
        generation: u64,
    ) -> Result<Self, String> {
        if session.flow == GameFlow::Battle {
            return Err("序章尚未结束".into());
        }
        let w = &session.world;
        let l = &w.life;
        let residents = w
            .ecs
            .brains
            .iter()
            .map(|(id, b)| {
                let p = &w.ecs.poses[id];
                (
                    id.clone(),
                    ResidentState {
                        feet: p.feet,
                        facing: p.facing,
                        next: b.next,
                        pause: b.pause,
                        work_left: b.work_left,
                        seed: b.seed,
                        line: w.ecs.voices[id].line.clone(),
                    },
                )
            })
            .collect();
        Ok(Self {
            version: VERSION,
            generation,
            volume,
            branch: session.branch,
            regression: session.regression,
            arrival: w.next_arrival()?,
            day: l.day,
            coins: l.coins,
            seeds: l.seeds,
            water: l.water,
            bag: l.bag,
            selected: l.selected,
            plots: l.plots,
            casts: l.casts,
            residents,
        })
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }
    pub fn resume(self) -> Result<GameSession, String> {
        if self.version != VERSION
            || self.generation == 0
            || self.generation == u64::MAX
            || self.volume.iter().any(|v| *v > 100)
            || self.day == 0
            || self.day >= u32::MAX - 1
            || self.water > CAPACITY
            || self.selected >= CROPS.len()
            || self.coins > 1_000_000_000
            || self.bag.iter().chain(&self.seeds).any(|n| *n > 10_000_000)
            || self
                .regression
                .is_some_and(|r| r != 0 || self.branch != Some(PrologueBranch::Rescue))
        {
            return Err("存档数据超出范围".into());
        }
        for plot in &self.plots {
            let ok = match plot.crop {
                Some(c) => {
                    plot.tilled
                        && c < DAYS.len()
                        && plot.growth <= DAYS[c]
                        && !(plot.ripe() && plot.wet)
                }
                None => plot.growth == 0 && !plot.wet,
            };
            if !ok {
                return Err("田地数据异常".into());
            }
        }
        let mut session = GameSession::new()?;
        let w = &mut session.world;
        let (map, feet) = self.arrival.place();
        if !w
            .maps
            .get(map)
            .is_some_and(|m| m.clear(feet) && m.door(feet).is_none())
        {
            return Err("落脚点不可用".into());
        }
        for (id, r) in self.residents {
            let Some(b) = w.ecs.brains.get_mut(&id) else {
                continue;
            };
            let p = w.ecs.poses.get_mut(&id).unwrap();
            if !w.maps[&p.map].clear(r.feet)
                || r.facing > 3
                || r.next >= b.route.len()
                || !(0.0..=5.).contains(&r.pause)
                || !(0.0..=b.work.map_or(0., |j| j.seconds)).contains(&r.work_left)
                || (r.work_left > 0.
                    && b.work
                        .is_some_and(|j| distance(b.route[j.stop], r.feet) > 1.))
                || (map == p.map && distance(feet, r.feet) < 19.)
            {
                return Err("村民位置或巡逻数据异常".into());
            }
            p.feet = r.feet;
            p.facing = r.facing;
            b.next = r.next;
            b.seed = r.seed;
            b.pause = r.pause;
            b.work_left = r.work_left;
            // Only select lines authored in this build. Never display text supplied by a save.
            if let Some(lines) = w.ecs.replies.get_mut(&id) {
                let voice = w.ecs.voices.get_mut(&id).unwrap();
                if let Some(i) = lines.iter().position(|s| s == &r.line) {
                    lines.push_back(std::mem::take(&mut voice.line));
                    lines.rotate_left(i);
                    voice.line = lines.pop_front().unwrap();
                }
            }
        }
        let l = &mut w.life;
        l.day = self.day;
        l.coins = self.coins;
        l.water = self.water;
        l.bag = self.bag;
        l.seeds = self.seeds;
        l.selected = self.selected;
        l.plots = self.plots;
        l.casts = self.casts;
        let mut hero = Pose::new(map.into(), feet);
        hero.facing = 2;
        w.ecs.poses.insert(HERO.into(), hero);
        w.events.clear();
        w.events.push(super::Event::Entered(map.into()));
        w.last_arrival = Some(self.arrival);
        w.arrival_left = INTRO_SECONDS;
        session.flow = GameFlow::Explore;
        session.branch = self.branch;
        session.regression = self.regression;
        Ok(session)
    }
}
