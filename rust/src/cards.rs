#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum Target {
    Ally,
    Boss,
    PlayArea,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub enum GrowthStage {
    #[default]
    One,
    Two,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[repr(u8)]
pub enum CardKind {
    RedClaw = 0,
    HornCharge = 1,
    StoneRend = 2,
    FiveTailSweep = 3,
    TailGuard = 4,
    FiveTailWall = 5,
    WoundLick = 6,
    FierceClaw = 7,
    StoneCry = 8,
    FindOpening = 9,
    TrailPounce = 10,
    ReadTheWind = 11,
    GatherEssence = 12,
    BurnThought = 13,
    HiddenClaw = 14,
    CoiledResolve = 15,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CardDefinition {
    pub kind: CardKind,
    pub name: &'static str,
    pub copies: u8,
    pub cost: u8,
}

/// Numeric card effects shared by resolution, previews and wording.
/// Execution order and special choices remain explicit in the combat model.
#[derive(Clone, Copy, Debug, Default)]
pub struct CardEffects {
    pub damage: i32,
    pub shield: i32,
    pub heal: i32,
    pub hunt: u8,
    pub weak: u8,
    pub exposed: u8,
    pub self_exposed: u8,
    pub retain: u8,
    pub energy: u8,
    pub draw: usize,
    pub scry: usize,
    pub exposed_bonus: i32,
    pub weak_bonus: i32,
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
    /// Stable resource/test identifier; existing discriminants must never be renumbered.
    pub fn asset_id(self) -> u8 {
        self as u8
    }
    pub fn definition(self) -> CardDefinition {
        starter_card_definitions()
            .into_iter()
            .find(|d| d.kind == self)
            .expect("Every card family has a definition")
    }
    pub fn name(self) -> &'static str {
        self.definition().name
    }
    pub fn cost(self) -> u8 {
        self.definition().cost
    }
    pub fn exhausts(self) -> bool {
        matches!(self, Self::GatherEssence | Self::ReadTheWind)
    }
    pub fn damage_at(self, stage: GrowthStage) -> i32 {
        self.effects_at(stage).damage
    }
    pub fn shield_at(self, stage: GrowthStage) -> i32 {
        self.effects_at(stage).shield
    }
    pub fn base_damage(self) -> i32 {
        self.damage_at(GrowthStage::One)
    }
    pub fn shield(self) -> i32 {
        self.shield_at(GrowthStage::One)
    }
    pub fn effects_at(self, stage: GrowthStage) -> CardEffects {
        use CardKind::*;
        let evolved = stage == GrowthStage::Two;
        let pair = |one, two| if evolved { two } else { one };
        let mut e = CardEffects::default();
        match self {
            RedClaw => {
                e.damage = pair(6, 9);
                e.exposed_bonus = pair(0, 3);
            }
            HornCharge => {
                e.damage = pair(14, 20);
                e.weak_bonus = pair(0, 8);
            }
            StoneRend => {
                e.damage = pair(4, 6);
                e.exposed = pair(1, 2) as u8;
            }
            FiveTailSweep => {
                e.damage = pair(10, 14);
                e.weak = pair(0, 1) as u8;
            }
            HiddenClaw => {
                e.damage = pair(4, 6);
                e.retain = 1;
            }
            CoiledResolve => {
                e.shield = pair(4, 8);
                e.retain = 1;
            }
            TailGuard => e.shield = pair(6, 10),
            FiveTailWall => e.shield = pair(14, 22),
            WoundLick => e.heal = pair(5, 9),
            FierceClaw => {
                e.hunt = 2;
                e.shield = pair(0, 4);
            }
            StoneCry => e.weak = pair(2, 3) as u8,
            FindOpening => {
                e.exposed = 1;
                e.scry = 3;
            }
            TrailPounce => {
                e.damage = 3;
                e.draw = 1;
            }
            BurnThought => e.draw = 2,
            ReadTheWind => e.draw = 3,
            GatherEssence => {
                e.energy = 2;
                e.self_exposed = 1;
            }
        }
        e
    }
    pub fn target(self) -> Target {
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
