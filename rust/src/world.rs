//! Persistent component data. Coordinates are logical map units at the feet, not screen pixels.
pub mod life;
pub mod save;
use crate::battle_flow::{BattleOutcome, PrologueBranch};
use life::{Focus, Life, LifeKey, Panel};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Point = [f32; 2];
type Rect = [f32; 4];
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Approach {
    Up,
    Down,
}
#[derive(Deserialize)]
struct Door {
    direction: Approach,
    area: Rect,
    map: String,
    spawn: String,
}
#[derive(Deserialize)]
pub struct Map {
    pub name: String,
    pub scene: String,
    pub size: Point,
    #[serde(default)]
    pub scroll: bool,
    bounds: Rect,
    spawns: BTreeMap<String, Point>,
    doors: Vec<Door>,
    blocks: Vec<Rect>,
    props: Vec<(String, f32, f32, f32, f32)>,
}
fn contains(r: Rect, [x, y]: Point) -> bool {
    x >= r[0] && x <= r[2] && y >= r[1] && y <= r[3]
}
fn overlaps([x, y]: Point, r: Rect) -> bool {
    x + 7. > r[0] && x - 7. < r[2] && y > r[1] && y - 6. < r[3]
}
impl Map {
    fn clear(&self, p: Point) -> bool {
        contains(self.bounds, p)
            && !self.blocks.iter().any(|&r| overlaps(p, r))
            && !self
                .props
                .iter()
                .any(|&(_, x, y, w, h)| overlaps(p, [x - w, y - h, x + w, y]))
    }
    fn door(&self, p: Point) -> Option<&Door> {
        self.doors.iter().find(|d| contains(d.area, p))
    }
}
#[derive(Deserialize)]
struct Resident {
    id: String,
    map: String,
    name: String,
    look: u8,
    line: String,
    #[serde(default)]
    lines: Vec<String>,
    route: Vec<Point>,
    #[serde(default)]
    wander: bool,
    #[serde(default)]
    work: Option<Work>,
}
#[derive(Deserialize, Clone, Copy)]
struct Work {
    stop: usize,
    action: Activity,
    seconds: f32,
}
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Activity {
    Read,
    Water,
    Sort,
    Fish,
    Count,
    Mend,
}
impl Activity {
    pub fn caption(self) -> &'static str {
        match self {
            Self::Read => "读信",
            Self::Water => "汲水",
            Self::Sort => "分拣桑果",
            Self::Fish => "垂钓",
            Self::Count => "数太阳",
            Self::Mend => "补网",
        }
    }
    pub fn asset(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Water => "water",
            Self::Sort => "sort",
            Self::Fish => "fish",
            Self::Count => "count",
            Self::Mend => "mend",
        }
    }
}
#[derive(Deserialize)]
struct Sight {
    id: String,
    map: String,
    point: Point,
    name: String,
    line: String,
}
#[derive(Deserialize)]
struct Region {
    #[serde(default)]
    sights: Vec<Sight>,
    maps: BTreeMap<String, Map>,
    people: Vec<Resident>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Pose {
    pub map: String,
    pub feet: Point,
    pub facing: u8,
    pub walking: bool,
}
impl Pose {
    fn new(map: String, feet: Point) -> Self {
        Self {
            map,
            feet,
            facing: 0,
            walking: false,
        }
    }
}
struct Patrol {
    work: Option<Work>,
    work_left: f32,
    seed: u32,
    route: Vec<Point>,
    next: usize,
    pause: f32,
    wander: bool,
}
#[derive(Serialize)]
pub struct Speech {
    pub name: String,
    pub line: String,
}
#[derive(Default)]
struct Entities {
    poses: BTreeMap<String, Pose>,
    appearances: BTreeMap<String, u8>,
    brains: BTreeMap<String, Patrol>,
    voices: BTreeMap<String, Speech>,
    replies: BTreeMap<String, std::collections::VecDeque<String>>,
    sights: BTreeMap<String, (String, Point)>,
}
#[derive(Debug, Serialize)]
pub enum Event {
    Entered(String),
    Talking(String),
    Dismissed,
    VillageAction(Option<Focus>, Panel),
}
pub struct World {
    maps: BTreeMap<String, Map>,
    ecs: Entities,
    talking: Option<String>,
    life: Life,
    last_arrival: Option<save::Arrival>,
    arrival_left: f32,
    pub lock: f32,
    events: Vec<Event>,
}
const HERO: &str = "hero";
fn distance(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn motion(
    pose: &mut Pose,
    map: &Map,
    dir: Point,
    speed: f32,
    dt: f32,
    occupied: &[Point],
    npc: bool,
) {
    let [dx, dy] = dir;
    let norm = dx.hypot(dy);
    pose.walking = false;
    if norm < 0.001 {
        return;
    }
    pose.facing = if dx.abs() > dy.abs() {
        if dx > 0. { 2 } else { 1 }
    } else if dy > 0. {
        0
    } else {
        3
    };
    for axis in 0..2 {
        let mut p = pose.feet;
        p[axis] += dir[axis] * speed * dt / norm;
        if map.clear(p)
            && (!npc || map.door(p).is_none())
            && !occupied
                .iter()
                .any(|q| (q[0] - p[0]).abs() < 15. && (q[1] - p[1]).abs() < 10.)
        {
            pose.walking |= p != pose.feet;
            pose.feet = p;
        }
    }
}
impl World {
    pub fn tanggu() -> Result<Self, String> {
        Self::load(include_str!("../../content/tanggu.json"))
    }
    pub fn load(data: &str) -> Result<Self, String> {
        let Region {
            maps,
            people,
            sights,
        } = serde_json::from_str(data).map_err(|e| e.to_string())?;
        for (id, m) in &maps {
            for (key, &p) in &m.spawns {
                if !m.clear(p) || m.door(p).is_some() {
                    return Err(format!("invalid spawn {id}.{key}"));
                }
            }
            for d in &m.doors {
                let [left, top, right, bottom] = d.area;
                if left >= right
                    || top >= bottom
                    || !m.clear([(left + right) / 2., (top + bottom) / 2.])
                {
                    return Err(format!("blocked entrance: {id} to {}", d.map));
                }
                if !maps
                    .get(&d.map)
                    .is_some_and(|to| to.spawns.contains_key(&d.spawn))
                {
                    return Err(format!("invalid portal in {id}"));
                }
            }
        }
        let wake = *maps
            .get("inn")
            .and_then(|m| m.spawns.get("wake"))
            .ok_or("missing inn.wake")?;
        let mut ecs = Entities::default();
        ecs.poses.insert(HERO.into(), Pose::new("inn".into(), wake));
        ecs.appearances.insert(HERO.into(), 0);
        for r in people {
            let map = maps.get(&r.map).ok_or("missing map")?;
            if ecs.poses.contains_key(&r.id)
                || r.route.is_empty()
                || r.route
                    .iter()
                    .any(|&p| !map.clear(p) || map.door(p).is_some())
                || r.look > 6
                || r.work
                    .is_some_and(|j| j.stop >= r.route.len() || !(1.0..=10.).contains(&j.seconds))
            {
                return Err(format!("invalid resident {}", r.id));
            }
            ecs.poses.insert(r.id.clone(), Pose::new(r.map, r.route[0]));
            ecs.appearances.insert(r.id.clone(), r.look);
            ecs.brains.insert(
                r.id.clone(),
                Patrol {
                    work: r.work,
                    work_left: 0.,
                    seed: u32::from(r.look) + 1,
                    route: r.route,
                    next: 0,
                    pause: if r.work.is_some_and(|j| j.stop == 0) {
                        f32::from(r.look) * 0.48
                    } else {
                        0.
                    },
                    wander: r.wander,
                },
            );
            if !r.lines.is_empty() {
                ecs.replies.insert(r.id.clone(), r.lines.into());
            }
            ecs.voices.insert(
                r.id,
                Speech {
                    name: r.name,
                    line: r.line,
                },
            );
        }
        for s in sights {
            if !maps.contains_key(&s.map) || s.id == HERO || ecs.voices.contains_key(&s.id) {
                return Err(format!("invalid sight {}", s.id));
            }
            ecs.sights.insert(s.id.clone(), (s.map, s.point));
            ecs.voices.insert(
                s.id,
                Speech {
                    name: s.name,
                    line: s.line,
                },
            );
        }
        Ok(Self {
            maps,
            ecs,
            talking: None,
            life: Life::default(),
            last_arrival: None,
            arrival_left: 0.,
            lock: 0.,
            events: vec![Event::Entered("inn".into())],
        })
    }
    pub fn map_id(&self) -> &str {
        &self.ecs.poses[HERO].map
    }
    pub fn map(&self) -> &Map {
        &self.maps[self.map_id()]
    }
    pub fn props(&self) -> impl Iterator<Item = (&str, Point)> {
        self.map()
            .props
            .iter()
            .map(|(name, x, y, _, _)| (name.as_str(), [*x, *y]))
    }
    pub fn position(&self, id: &str) -> Option<Point> {
        self.ecs.poses.get(id).map(|p| p.feet)
    }
    pub fn player(&self) -> Point {
        self.ecs.poses[HERO].feet
    }
    pub fn activity(&self, id: &str) -> Option<(Activity, f32)> {
        let b = self.ecs.brains.get(id)?;
        let job = b.work?;
        (b.work_left > 0.).then(|| (job.action, 1. - b.work_left / job.seconds))
    }
    // Complete whole gesture cycles, at least 30 frames per second (36 frames per loop).
    pub(crate) fn work_cycles(&self, id: &str) -> f32 {
        self.ecs.brains[id]
            .work
            .map_or(1., |j| (j.seconds * 30. / 36.).ceil())
    }
    pub(crate) fn assigned_work(&self, id: &str) -> Option<Activity> {
        Some(self.ecs.brains.get(id)?.work?.action)
    }
    pub fn actors(&self) -> impl Iterator<Item = (&str, &Pose, u8)> {
        self.ecs
            .poses
            .iter()
            .filter(|(_, p)| p.map == self.map_id())
            .map(|(id, p)| (id.as_str(), p, self.ecs.appearances[id]))
    }
    pub fn events(&mut self) -> impl Iterator<Item = Event> + '_ {
        self.events.drain(..)
    }
    pub fn nearby(&self) -> Option<&str> {
        self.actors()
            .filter(|(id, _, _)| *id != HERO)
            .map(|(id, p, _)| (id, distance(p.feet, self.player())))
            .filter(|(_, d)| *d <= 46.)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
            .or_else(|| {
                self.ecs
                    .sights
                    .iter()
                    .filter(|(_, (map, _))| map == self.map_id())
                    .map(|(id, (_, p))| (id.as_str(), distance(self.player(), *p)))
                    .filter(|(_, d)| *d <= 41.)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(id, _)| id)
            })
    }
    pub fn life(&self) -> &Life {
        &self.life
    }
    pub fn focus(&self) -> Option<Focus> {
        Life::focus(self.map_id(), self.player())
    }
    pub fn life_key(&mut self, key: LifeKey) {
        if self.lock > 0. || self.talking.is_some() {
            return;
        }
        self.end_arrival();
        match key {
            LifeKey::Switch => self.life.select(),
            LifeKey::BuyFirst => self.life.buy(0),
            LifeKey::BuySecond => self.life.buy(1),
            LifeKey::Guide if self.life.panel == Panel::Guide => {
                self.life.dismiss();
            }
            LifeKey::Guide if !self.life.modal() => {
                self.life.clear_notice();
                self.life.panel = Panel::Guide;
            }
            _ => {}
        }
    }
    pub fn prompt(&self) -> Option<String> {
        if self.life.modal() {
            return None;
        }
        if let Some(f) = self.focus() {
            return Some(self.life.prompt(f));
        }
        let id = self.nearby()?;
        if let Some((job, _)) = self.activity(id) {
            return Some(format!(
                "E  交谈 · {}（{}）",
                self.ecs.voices[id].name,
                job.caption()
            ));
        }
        let action = if self.ecs.sights.contains_key(id) {
            "查看"
        } else {
            "交谈"
        };
        Some(format!("E   {action} · {}", self.ecs.voices[id].name))
    }
    pub fn speech(&self) -> Option<&Speech> {
        self.talking.as_ref().map(|id| &self.ecs.voices[id])
    }
    pub fn dismiss(&mut self) -> bool {
        self.end_arrival();
        if self.life.dismiss() {
            return true;
        }
        if let Some(id) = self.talking.take() {
            if let Some(queue) = self.ecs.replies.get_mut(&id)
                && let Some(next) = queue.pop_front()
            {
                let voice = self.ecs.voices.get_mut(&id).unwrap();
                queue.push_back(std::mem::replace(&mut voice.line, next));
            }
            self.events.push(Event::Dismissed);
            true
        } else {
            false
        }
    }
    pub fn interact(&mut self) {
        if self.lock > 0. || self.talking.is_some() {
            return;
        }
        self.end_arrival();
        let focus = self.focus();
        if self.life.modal() || focus.is_some() {
            let panel = self.life.panel;
            self.events.push(Event::VillageAction(focus, panel));
            self.life.use_action(focus);
            if panel == Panel::Rest {
                self.lock = 0.32;
            }
            return;
        }
        self.life.clear_notice();
        if let Some(id) = self.nearby().map(str::to_owned) {
            self.events.push(Event::Talking(id.clone()));
            self.talking = Some(id);
        }
    }
    pub fn step(&mut self, dir: Point, seconds: f32) {
        // Substeps keep the foot box from crossing a thin fence on a slow frame.
        let mut left = seconds.min(0.1);
        while left > 0.000001 {
            let dt = left.min(1. / 60.);
            left -= dt;
            if self.lock > 0. {
                self.lock = (self.lock - dt).max(0.);
                continue;
            }
            if dir != [0.; 2] {
                self.end_arrival();
            }
            self.arrival_left = (self.arrival_left - dt).max(0.);
            self.life.tick(dt);
            if self.talking.is_some() || (self.life.modal() && self.life.panel != Panel::Fishing) {
                for p in self.ecs.poses.values_mut() {
                    p.walking = false;
                }
                continue;
            }
            let mut occupied = Vec::new();
            for id in std::iter::once(HERO).chain(
                self.ecs
                    .appearances
                    .keys()
                    .map(String::as_str)
                    .filter(|id| *id != HERO),
            ) {
                let current = &self.ecs.poses[id];
                if current.map != self.ecs.poses[HERO].map {
                    continue;
                }
                let map = &self.maps[&current.map];
                occupied.clear();
                occupied.extend(
                    self.ecs
                        .poses
                        .iter()
                        .filter(|(key, p)| key.as_str() != id && p.map == current.map)
                        .map(|(_, p)| p.feet),
                );
                let p = self.ecs.poses.get_mut(id).unwrap();
                if let Some(brain) = self.ecs.brains.get_mut(id) {
                    let q = brain.route[brain.next];
                    if brain.work_left > 0. {
                        brain.work_left = (brain.work_left - dt).max(0.);
                        p.walking = false;
                        continue;
                    }
                    if brain.pause > 0. {
                        brain.pause = (brain.pause - dt).max(0.);
                        p.walking = false;
                        continue;
                    }
                    if distance(p.feet, q) < 1. {
                        // Local wandering never consumes battle RNG.
                        brain.seed = brain.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                        if let Some(work) = brain.work
                            && work.stop == brain.next
                        {
                            brain.work_left = work.seconds;
                            p.facing = 2;
                        }
                        if brain.route.len() == 1 {
                            // Stationary hosts alternate between their own work and greeting visitors.
                            brain.pause = 2. + (brain.seed % 3000) as f32 / 1000.;
                            p.walking = false;
                            continue;
                        }
                        let skip = if brain.wander {
                            (brain.seed >> 16) as usize % (brain.route.len() - 1)
                        } else {
                            0
                        };
                        brain.next = (brain.next + 1 + skip) % brain.route.len();
                        brain.pause = if brain.wander {
                            0.7 + (brain.seed % 2500) as f32 / 1000.
                        } else {
                            0.75
                        };
                        p.walking = false;
                        continue;
                    }
                    motion(
                        p,
                        map,
                        [q[0] - p.feet[0], q[1] - p.feet[1]],
                        26.,
                        dt,
                        &occupied,
                        true,
                    );
                    if !p.walking {
                        brain.next = (brain.next + 1) % brain.route.len();
                        brain.pause = 0.6;
                    }
                } else {
                    let old_y = p.feet[1];
                    let input = if self.life.modal() { [0.; 2] } else { dir };
                    motion(p, map, input, 100., dt, &occupied, false);
                    // Crossing a doorstep sideways must not pull the player indoors.
                    if let Some(d) = map.door(p.feet)
                        && match d.direction {
                            Approach::Up => p.feet[1] < old_y,
                            Approach::Down => p.feet[1] > old_y,
                        }
                    {
                        *p = Pose::new(d.map.clone(), self.maps[&d.map].spawns[&d.spawn]);
                        self.lock = 0.32;
                        self.events.push(Event::Entered(d.map.clone()));
                        break;
                    }
                }
            }
        }
    }
}
#[derive(Debug, PartialEq)]
pub enum GameFlow {
    Battle,
    Black,
    Explore,
}
pub struct GameSession {
    pub flow: GameFlow,
    pub world: World,
    pub branch: Option<PrologueBranch>,
    pub regression: Option<u8>,
    pub fade: f32,
}
impl GameSession {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            flow: GameFlow::Battle,
            world: World::tanggu()?,
            branch: None,
            regression: None,
            fade: 0.,
        })
    }
    pub fn finish_opening(&mut self, outcome: &BattleOutcome) {
        if self.flow != GameFlow::Battle || outcome.branch.is_none() {
            return;
        }
        self.branch = outcome.branch;
        self.regression = outcome
            .changes
            .iter()
            .any(|c| c.narrative_regression && c.stage == "zheng.zero")
            .then_some(0);
        self.flow = GameFlow::Black;
        self.fade = 1.;
    }
    pub fn advance(&mut self, dir: Point, dt: f32) {
        match self.flow {
            GameFlow::Black => {
                self.fade = (self.fade - dt * 1.5).max(0.);
                if self.fade == 0. {
                    self.flow = GameFlow::Explore;
                }
            }
            GameFlow::Explore => self.world.step(dir, dt),
            GameFlow::Battle => {}
        }
    }
}
