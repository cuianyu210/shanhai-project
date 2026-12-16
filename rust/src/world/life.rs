//! Tanggu village life. The clock advances only on confirmed rest, never on a scene change.
use super::{Point, distance};
use serde::Serialize;

pub const CROPS: [&str; 2] = ["菘菜", "赤粟"];
pub const DAYS: [u8; 2] = [1, 2];
pub const COST: [u32; 2] = [2, 4];
pub const GOODS: [&str; 4] = ["菘菜", "赤粟", "银鲫", "金鳞"];
const PRICES: [u32; 4] = [5, 12, 3, 8];
pub const CAPACITY: u8 = 3;
pub const PLOTS: [Point; 6] = [
    [383., 493.],
    [419., 493.],
    [455., 493.],
    [383., 523.],
    [419., 523.],
    [455., 523.],
];
pub const FISH_WIDTH: f32 = 0.125;
pub const PERFECT: f32 = 0.035;
pub const FISH_LIMIT: f32 = 6.;

#[derive(Clone, Copy, Debug, Serialize)]
pub enum LifeKey {
    Switch,
    BuyFirst,
    BuySecond,
    Guide,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Focus {
    Plot(usize),
    Well,
    Market,
    Bed,
    Bank,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Panel {
    #[default]
    None,
    Market,
    Rest,
    Fishing,
    Guide,
}
#[derive(Default, Clone, Copy, Debug, Serialize, serde::Deserialize)]
pub struct Plot {
    pub tilled: bool,
    pub crop: Option<usize>,
    pub growth: u8,
    pub wet: bool,
}
impl Plot {
    pub fn ripe(&self) -> bool {
        self.crop.is_some_and(|c| self.growth >= DAYS[c])
    }
    pub fn frame(&self) -> i32 {
        match self.crop {
            None => i32::from(self.tilled),
            Some(c) if self.ripe() => 8 + c as i32,
            Some(c) => 2 + 2 * (c as i32 + i32::from(self.growth > 0)) + i32::from(self.wet),
        }
    }
}
#[derive(Serialize)]
pub struct Life {
    pub day: u32,
    pub coins: u32,
    pub seeds: [u32; 2],
    pub water: u8,
    pub bag: [u32; 4],
    pub selected: usize,
    pub plots: [Plot; 6],
    pub panel: Panel,
    pub notice: String,
    timer: f32,
    pub(super) casts: u32,
    pub fishing_time: f32,
    pub target: f32,
}
impl Default for Life {
    fn default() -> Self {
        Self {
            day: 1,
            coins: 0,
            seeds: [4, 2],
            water: CAPACITY,
            bag: [0; 4],
            selected: 0,
            plots: [Plot::default(); 6],
            panel: Panel::None,
            notice: String::new(),
            timer: 0.,
            casts: 0,
            fishing_time: 0.,
            target: 0.,
        }
    }
}
impl Life {
    pub fn focus(map: &str, p: Point) -> Option<Focus> {
        let [x, y] = p;
        if map == "inn" && (101.0..=239.).contains(&x) && (150.0..=214.).contains(&y) {
            return Some(Focus::Bed);
        }
        if map != "village" {
            return None;
        }
        if x >= 787. && (264.0..=337.).contains(&y) {
            return Some(Focus::Bank);
        }
        if (619.0..=717.).contains(&x) && (440.0..=475.).contains(&y) {
            return Some(Focus::Market);
        }
        if distance(p, [499., 441.]) <= 38. && y >= 433. {
            return Some(Focus::Well);
        }
        if y >= 478. {
            return PLOTS
                .iter()
                .enumerate()
                .filter(|(_, q)| (x - q[0]).abs() <= 18. && (y - q[1]).abs() <= 16.)
                .min_by(|(_, a), (_, b)| distance(**a, p).total_cmp(&distance(**b, p)))
                .map(|(i, _)| Focus::Plot(i));
        }
        None
    }
    pub fn prompt(&self, focus: Focus) -> String {
        match focus {
            Focus::Bank => "E  抛竿 · 汤谷河湾".into(),
            Focus::Well => "E  井边汲水 · 补满水壶".into(),
            Focus::Bed => "E  休息至明早".into(),
            Focus::Market => "E  赶集 · 卖货 / 买种".into(),
            Focus::Plot(i) => {
                let p = self.plots[i];
                match p.crop {
                    None if !p.tilled => "E  翻土".into(),
                    None => format!(
                        "E  播种 {}  ×{}     Q  换种",
                        CROPS[self.selected], self.seeds[self.selected]
                    ),
                    Some(c) if p.ripe() => format!("E  采收{}", CROPS[c]),
                    Some(c) if p.wet => {
                        format!("{}  已浇水 · 还需 {} 夜", CROPS[c], DAYS[c] - p.growth)
                    }
                    Some(c) => format!("E  浇水 · {}   {}/{} 天", CROPS[c], p.growth, DAYS[c]),
                }
            }
        }
    }
    pub fn modal(&self) -> bool {
        self.panel != Panel::None
    }
    pub fn dismiss(&mut self) -> bool {
        if !self.modal() {
            return false;
        }
        self.panel = Panel::None;
        self.clear_notice();
        true
    }
    pub fn clear_notice(&mut self) {
        self.notice.clear();
        self.timer = 0.;
    }
    pub(super) fn say(&mut self, s: impl Into<String>) {
        self.notice = s.into();
        self.timer = 2.4;
    }
    pub fn tick(&mut self, dt: f32) {
        self.timer = (self.timer - dt).max(0.);
        if self.timer == 0. {
            self.notice.clear();
        }
        if self.panel == Panel::Fishing {
            self.fishing_time += dt;
            if self.fishing_time >= FISH_LIMIT {
                self.panel = Panel::None;
                self.say("鱼游走了，再试一次吧");
            }
        }
    }
    pub fn cursor(&self) -> f32 {
        1. - ((self.fishing_time * 0.85) % 2. - 1.).abs()
    }
    pub fn on_target(&self) -> bool {
        (self.cursor() - self.target).abs() <= FISH_WIDTH
    }
    pub fn price(&self, i: usize) -> u32 {
        PRICES[i] + if self.special() == i { 2 } else { 0 }
    }
    pub fn special(&self) -> usize {
        ((self.day - 1) % 4) as usize
    }
    pub fn value(&self) -> u32 {
        self.bag
            .iter()
            .enumerate()
            .map(|(i, n)| n * self.price(i))
            .sum()
    }
    fn farm(&mut self, i: usize) {
        let p = &mut self.plots[i];
        match p.crop {
            None if !p.tilled => p.tilled = true,
            None => {
                let c = self.selected;
                if self.seeds[c] == 0 {
                    self.say("种子用完了，去东边青篷摊补货");
                    return;
                }
                self.seeds[c] -= 1;
                p.crop = Some(c);
            }
            Some(c) if p.ripe() => {
                self.bag[c] += 1;
                *p = Plot {
                    tilled: true,
                    ..Default::default()
                };
                self.say(format!("{}  +1", CROPS[c]));
            }
            Some(_) if p.wet => self.say("今天浇过了，回客舍睡一觉吧"),
            Some(_) if self.water == 0 => self.say("水壶空了，去田边石井打水"),
            Some(_) => {
                p.wet = true;
                self.water -= 1;
                self.say("已浇水 · 过夜后生长");
            }
        }
    }
    fn sleep(&mut self) {
        self.day += 1;
        let mut ripe = 0;
        for p in &mut self.plots {
            if p.wet && !p.ripe() {
                p.growth += 1;
                p.wet = false;
                ripe += u32::from(p.ripe());
            }
        }
        self.panel = Panel::None;
        self.say(if ripe == 0 {
            format!("第 {} 日 · 天亮了", self.day)
        } else {
            format!("第 {} 日 · {} 块田可以采收了", self.day, ripe)
        });
    }
    pub fn select(&mut self) {
        if !self.modal() {
            self.selected = 1 - self.selected;
            self.say(format!(
                "{}种 · 浇水 {} 天成熟",
                CROPS[self.selected], DAYS[self.selected]
            ));
        }
    }
    pub fn buy(&mut self, c: usize) {
        if self.panel != Panel::Market || c >= COST.len() {
            return;
        }
        if self.coins < COST[c] {
            self.say("铜钱不足，可以去东岸钓鱼换钱");
            return;
        }
        self.coins -= COST[c];
        self.seeds[c] += 1;
        self.selected = c;
        self.say(format!("买入{}种  +1", CROPS[c]));
    }
    pub fn use_action(&mut self, focus: Option<Focus>) {
        match self.panel {
            Panel::Guide => {
                self.dismiss();
            }
            Panel::Market => {
                let amount = self.value();
                if amount == 0 {
                    self.say("行囊里还没有可卖的东西");
                    return;
                }
                self.coins += amount;
                self.bag = [0; 4];
                self.say(format!("售出全部收成  +{amount} 文"));
            }
            Panel::Rest => self.sleep(),
            Panel::Fishing => {
                self.panel = Panel::None;
                if self.on_target() {
                    let i = if (self.cursor() - self.target).abs() <= PERFECT {
                        3
                    } else {
                        2
                    };
                    self.bag[i] += 1;
                    self.say(format!("钓到了{}  +1", GOODS[i]));
                } else {
                    self.say("空竿了 · 再按 E 抛竿");
                }
            }
            Panel::None => {
                self.clear_notice();
                match focus {
                    Some(Focus::Bed) => self.panel = Panel::Rest,
                    Some(Focus::Plot(i)) => self.farm(i),
                    Some(Focus::Market) => self.panel = Panel::Market,
                    Some(Focus::Well) => {
                        self.water = CAPACITY;
                        self.say("水壶已满");
                    }
                    Some(Focus::Bank) => {
                        self.panel = Panel::Fishing;
                        self.fishing_time = 0.;
                        self.target = 0.25 + ((self.casts % 51 * 37 + 23) % 51) as f32 / 100.;
                        self.casts = self.casts.wrapping_add(1);
                    }
                    None => {}
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_free_harvest_or_unpaid_seeds() {
        let mut l = Life::default();
        l.select();
        l.farm(0);
        l.farm(0);
        l.farm(0);
        l.farm(0);
        assert_eq!(l.water, 2);
        l.sleep();
        l.sleep();
        assert!(!l.plots[0].ripe());
        assert_eq!(l.plots[0].growth, 1);
        l.farm(0);
        l.sleep();
        assert!(l.plots[0].ripe());
        l.farm(0);
        assert_eq!(l.bag[1], 1);
        l.farm(0);
        l.farm(1);
        l.farm(1);
        assert!(l.plots[1].crop.is_none());
        l.use_action(Some(Focus::Market));
        l.buy(1);
        assert_eq!(l.seeds[1], 0);
        l.use_action(None);
        let total = l.coins;
        l.buy(1);
        assert_eq!(l.coins, total - COST[1]);
        assert_eq!(l.seeds[1], 1);
    }
    #[test]
    fn water_empty_and_fishing_timeout() {
        let mut l = Life::default();
        for i in 0..4 {
            l.farm(i);
            l.farm(i);
            l.farm(i);
        }
        assert_eq!(l.water, 0);
        assert!(!l.plots[3].wet);
        l.use_action(Some(Focus::Well));
        l.farm(3);
        assert!(l.plots[3].wet);
        l.use_action(Some(Focus::Bank));
        l.tick(6.1);
        assert!(!l.modal());
        assert_eq!(l.bag, [0; 4]);
    }
}
