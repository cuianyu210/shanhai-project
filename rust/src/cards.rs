#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum GrowthStage {
    #[default]
    One,
    Two,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[repr(u8)]
pub enum CardKind {
    RedClaw,
    HornCharge,
    StoneRend,
    FiveTailSweep,
    TailGuard,
    FiveTailWall,
    WoundLick,
    FierceClaw,
    StoneCry,
    FindOpening,
    TrailPounce,
    ReadTheWind,
    GatherEssence,
    BurnThought,
    HiddenClaw,
    CoiledResolve,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CardDefinition {
    pub kind: CardKind,
    pub name: &'static str,
    pub copies: u8,
    pub cost: u8,
}

impl CardKind {
    pub fn upgraded(self, stage: GrowthStage) -> bool {
        stage == GrowthStage::Two
            && !matches!(
                self,
                Self::FindOpening
                    | Self::TrailPounce
                    | Self::ReadTheWind
                    | Self::GatherEssence
                    | Self::BurnThought
            )
    }
    pub fn damage_at(self, stage: GrowthStage) -> i32 {
        if stage == GrowthStage::One {
            return self.base_damage();
        }
        match self {
            Self::RedClaw => 9,
            Self::HornCharge => 20,
            Self::StoneRend | Self::HiddenClaw => 6,
            Self::FiveTailSweep => 14,
            _ => self.base_damage(),
        }
    }
    pub fn shield_at(self, stage: GrowthStage) -> i32 {
        if stage == GrowthStage::One {
            return self.shield();
        }
        match self {
            Self::TailGuard => 10,
            Self::FiveTailWall => 22,
            Self::CoiledResolve => 8,
            Self::FierceClaw => 4,
            _ => 0,
        }
    }
    pub fn description_at(self, stage: GrowthStage) -> &'static str {
        if stage == GrowthStage::One {
            return self.description();
        }
        match self {
            Self::RedClaw => "造成 9 点伤害。\n目标有易伤时，基础伤害 +3。",
            Self::HornCharge => "造成 20 点伤害。\n目标有虚弱时，基础伤害 +8。",
            Self::StoneRend => "造成 6 点伤害。\n随后施加 2 次易伤。",
            Self::FiveTailSweep => "对所有敌人造成 14 点伤害。\n对存活目标施加 1 次虚弱。",
            Self::TailGuard => "获得 10 点护盾。",
            Self::FiveTailWall => "获得 22 点护盾。",
            Self::CoiledResolve => "获得 8 点护盾。\n本回合结束时保留全部手牌。",
            Self::HiddenClaw => "造成 6 点伤害。\n本回合结束时保留全部手牌。",
            Self::WoundLick => "恢复 9 点生命。",
            Self::StoneCry => "施加 3 次虚弱。",
            Self::FierceClaw => "接下来 2 次攻击，每段伤害 +3。\n获得 4 点护盾。",
            _ => self.description(),
        }
    }
    pub fn keyword_help(self) -> Option<&'static str> {
        match self {
            Self::HiddenClaw | Self::CoiledResolve => Some(
                "保留：回合结束时不弃牌，次数减 1。可叠加，也保留新抽到的牌。能量和护盾不保留；手牌上限为 10 张。",
            ),
            Self::FindOpening => Some(
                "易伤：下一段受到的攻击伤害 +3。\n滤抽：选 1 张入手，其余按原顺序放回牌库底。禁抽时无法滤抽。",
            ),
            Self::ReadTheWind => Some(
                "禁抽：本回合无法抽牌或滤抽，下回合开始时解除。\n消耗：本场战斗不再洗回牌库，下场战斗恢复。",
            ),
            Self::GatherEssence => Some(
                "能量可以超过 3，下回合恢复为 3。\n易伤：下一段受到的伤害 +3。\n消耗：本场战斗不再洗回牌库。",
            ),
            Self::BurnThought => Some(
                "不能消耗此牌或已提交的牌。消耗的牌本场不再洗回牌库，此牌仍进入弃牌堆。禁抽时只消耗，不抽牌。",
            ),
            Self::FierceClaw => Some("利爪强化：每段伤害 +3，每次攻击消耗 1 次。叠加只增加次数。"),
            Self::StoneCry => {
                Some("虚弱：每段攻击伤害 -3，最低为 0。每次攻击消耗 1 次，其他行动不消耗。")
            }
            Self::StoneRend => Some("易伤：每段受到的攻击伤害 +3，每次命中消耗 1 次。"),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        starter_card_definitions()[self as usize].name
    }
    pub fn exhausts(self) -> bool {
        matches!(self, Self::GatherEssence | Self::ReadTheWind)
    }
    pub fn cost(self) -> u8 {
        starter_card_definitions()[self as usize].cost
    }
    pub fn base_damage(self) -> i32 {
        match self {
            Self::RedClaw => 6,
            Self::HornCharge => 14,
            Self::StoneRend | Self::HiddenClaw => 4,
            Self::FiveTailSweep => 10,
            Self::TrailPounce => 3,
            _ => 0,
        }
    }
    pub fn shield(self) -> i32 {
        match self {
            Self::TailGuard => 6,
            Self::CoiledResolve => 4,
            Self::FiveTailWall => 14,
            _ => 0,
        }
    }
    pub fn effect_symbols(self) -> Vec<(&'static str, i32)> {
        use CardKind::*;
        match self {
            RedClaw | HornCharge | FiveTailSweep => vec![("attack", self.base_damage())],
            StoneRend => vec![("attack", self.base_damage()), ("exposed", 1)],
            TrailPounce => vec![("attack", self.base_damage()), ("draw", 1)],
            TailGuard | FiveTailWall => vec![("guard", self.shield())],
            WoundLick => vec![("heal", 5)],
            FierceClaw => vec![("hunt", 2)],
            StoneCry => vec![("stun", 2)],
            FindOpening => vec![("exposed", 1), ("scry", 3)],
            ReadTheWind => vec![("draw", 3), ("no_draw", 0), ("exhaust", 0)],
            GatherEssence => vec![("energy", 2), ("exposed", 1), ("exhaust", 0)],
            BurnThought => vec![("exhaust", 1), ("draw", 2)],
            HiddenClaw => vec![("attack", 4), ("retain", 1)],
            CoiledResolve => vec![("guard", 4), ("retain", 1)],
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::HiddenClaw => "造成 4 点伤害。\n本回合结束时保留全部手牌。",
            Self::CoiledResolve => "获得 4 点护盾。\n本回合结束时保留全部手牌。",
            Self::RedClaw => "造成 6 点伤害。",
            Self::HornCharge => "造成 14 点伤害。",
            Self::StoneRend => "造成 4 点伤害。\n随后施加 1 次易伤。",
            Self::FiveTailSweep => "对所有敌人\n造成 10 点伤害。",
            Self::TailGuard => "获得 6 点护盾。",
            Self::FiveTailWall => "获得 14 点护盾。",
            Self::WoundLick => "恢复 5 点生命。",
            Self::FierceClaw => "接下来 2 次攻击，\n每段伤害 +3。",
            Self::StoneCry => "施加 2 次虚弱。",
            Self::FindOpening => "施加 1 次易伤。\n查看牌库顶 3 张，选 1 张入手，其余放回牌库底。",
            Self::TrailPounce => "造成 3 点伤害。\n随后抽 1 张牌。",
            Self::BurnThought => "消耗另一张手牌，然后抽 2 张牌。",
            Self::ReadTheWind => "抽 3 张牌，本回合无法再抽牌或滤抽。\n消耗。",
            Self::GatherEssence => "获得 2 点能量和 1 次易伤。\n消耗。",
        }
    }
    /// Always-readable face text. Full timing/target details remain in description().
    pub fn face_description(self) -> &'static str {
        match self {
            Self::HiddenClaw => "造成 4 点伤害。\n本回合结束时保留全部手牌。",
            Self::CoiledResolve => "获得 4 点护盾。\n本回合结束时保留全部手牌。",
            Self::RedClaw => "造成 6 点伤害。",
            Self::HornCharge => "造成 14 点伤害。",
            Self::StoneRend => "造成 4 点伤害。\n施加 1 次易伤。",
            Self::FiveTailSweep => "对所有敌人\n造成 10 点伤害。",
            Self::TailGuard => "获得 6 点护盾。",
            Self::FiveTailWall => "获得 14 点护盾。",
            Self::WoundLick => "恢复 5 点生命。",
            Self::FierceClaw => "接下来 2 次攻击，\n每段伤害 +3。",
            Self::StoneCry => "施加 2 次虚弱。",
            Self::FindOpening => "施加 1 次易伤。\n查看牌库顶 3 张，\n选 1 张入手。",
            Self::TrailPounce => "造成 3 点伤害。\n抽 1 张牌。",
            Self::ReadTheWind => "抽 3 张牌，本回合无法再抽牌或滤抽。\n消耗。",
            Self::GatherEssence => "获得 2 点能量和 1 次易伤。\n消耗。",
            Self::BurnThought => "消耗另一张手牌，\n然后抽 2 张牌。",
        }
    }
    pub fn target(self) -> crate::combat::Target {
        use crate::combat::Target;
        match self {
            Self::FiveTailSweep => Target::PlayArea,
            Self::TailGuard
            | Self::FiveTailWall
            | Self::WoundLick
            | Self::FierceClaw
            | Self::ReadTheWind
            | Self::GatherEssence
            | Self::BurnThought
            | Self::CoiledResolve => Target::Ally,
            _ => Target::Boss,
        }
    }
    pub fn is_attack(self) -> bool {
        matches!(
            self,
            Self::RedClaw
                | Self::HornCharge
                | Self::StoneRend
                | Self::FiveTailSweep
                | Self::TrailPounce
                | Self::HiddenClaw
        )
    }
    pub fn category(self) -> &'static str {
        if self.is_attack() {
            "攻击"
        } else if matches!(
            self,
            Self::TailGuard | Self::FiveTailWall | Self::CoiledResolve
        ) {
            "防御"
        } else {
            "技能"
        }
    }
    pub fn animation(self) -> &'static str {
        match self {
            Self::RedClaw | Self::StoneRend | Self::HiddenClaw => "claw",
            Self::HornCharge => "horn",
            Self::FiveTailSweep => "sweep",
            Self::TrailPounce => "pounce",
            Self::TailGuard | Self::FiveTailWall | Self::CoiledResolve => "guard",
            Self::WoundLick => "heal",
            Self::FierceClaw | Self::StoneCry => "cry",
            _ => "watch",
        }
    }
}

pub const fn starter_card_definitions() -> [CardDefinition; 16] {
    use CardKind::*;

    [
        CardDefinition {
            kind: RedClaw,
            name: "赤爪",
            copies: 2,
            cost: 1,
        },
        CardDefinition {
            kind: HornCharge,
            name: "独角冲",
            copies: 2,
            cost: 2,
        },
        CardDefinition {
            kind: StoneRend,
            name: "裂石爪",
            copies: 1,
            cost: 1,
        },
        CardDefinition {
            kind: FiveTailSweep,
            name: "五尾横扫",
            copies: 1,
            cost: 2,
        },
        CardDefinition {
            kind: TailGuard,
            name: "盘尾护身",
            copies: 2,
            cost: 1,
        },
        CardDefinition {
            kind: FiveTailWall,
            name: "五尾成壁",
            copies: 1,
            cost: 2,
        },
        CardDefinition {
            kind: WoundLick,
            name: "舐伤",
            copies: 1,
            cost: 1,
        },
        CardDefinition {
            kind: FierceClaw,
            name: "奋爪",
            copies: 2,
            cost: 0,
        },
        CardDefinition {
            kind: StoneCry,
            name: "石鸣震魄",
            copies: 1,
            cost: 1,
        },
        CardDefinition {
            kind: FindOpening,
            name: "窥隙",
            copies: 1,
            cost: 1,
        },
        CardDefinition {
            kind: TrailPounce,
            name: "循迹扑",
            copies: 1,
            cost: 1,
        },
        CardDefinition {
            kind: ReadTheWind,
            name: "听风辨迹",
            copies: 1,
            cost: 0,
        },
        CardDefinition {
            kind: GatherEssence,
            name: "吞霞归元",
            copies: 1,
            cost: 0,
        },
        CardDefinition {
            kind: BurnThought,
            name: "焚念引灵",
            copies: 1,
            cost: 1,
        },
        CardDefinition {
            kind: HiddenClaw,
            name: "伏爪藏锋",
            copies: 1,
            cost: 1,
        },
        CardDefinition {
            kind: CoiledResolve,
            name: "敛尾守势",
            copies: 1,
            cost: 1,
        },
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CardInstance {
    pub id: u64,
    pub kind: CardKind,
}

pub fn starter_card_instances(definitions: &[CardDefinition]) -> Vec<CardInstance> {
    let mut next_id = 1;
    let mut instances = Vec::new();
    for definition in definitions {
        for _ in 0..definition.copies {
            instances.push(CardInstance {
                id: next_id,
                kind: definition.kind,
            });
            next_id += 1;
        }
    }
    instances
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut value = self.state;
        value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        value ^ (value >> 31)
    }

    fn index(&mut self, bound: usize) -> usize {
        let bound = bound as u64;
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let value = self.next_u64();
            if value >= threshold {
                return (value % bound) as usize;
            }
        }
    }
}

pub fn shuffle<T>(items: &mut [T], rng: &mut SeededRng) {
    for index in (1..items.len()).rev() {
        let other = rng.index(index + 1);
        items.swap(index, other);
    }
}
