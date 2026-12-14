use crate::cards::{CardKind, GrowthStage};
pub const COMBO_COUNT: usize = 4;

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[repr(usize)]
pub enum ComboId {
    Normal,
    Ultimate,
    Fortify,
    Fracture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum ComboEffect {
    Attack { damage: [i32; 3], weak: u8 },
    Buff { shield: i32, radiance: u8 },
    Debuff { exposed: u8, weak: u8 },
}

pub struct ComboDefinition {
    pub id: ComboId,
    pub name: &'static str,
    pub sequence: &'static [CardKind],
    pub effects: [ComboEffect; 2],
    pub impacts: [f32; 3],
    pub duration: f32,
}
pub const COMBOS: [ComboDefinition; COMBO_COUNT] = [
    ComboDefinition {
        id: ComboId::Normal,
        name: "裂岳震魄",
        sequence: &[
            CardKind::FierceClaw,
            CardKind::RedClaw,
            CardKind::HornCharge,
        ],
        effects: [
            ComboEffect::Attack {
                damage: [6, 6, 18],
                weak: 1,
            },
            ComboEffect::Attack {
                damage: [10, 12, 26],
                weak: 1,
            },
        ],
        impacts: [0.25, 0.65, 1.1],
        duration: 1.5,
    },
    ComboDefinition {
        id: ComboId::Ultimate,
        name: "绝·五尾崩天",
        sequence: &[
            CardKind::FierceClaw,
            CardKind::RedClaw,
            CardKind::FiveTailSweep,
            CardKind::HornCharge,
        ],
        effects: [
            ComboEffect::Attack {
                damage: [12, 18, 90],
                weak: 1,
            },
            ComboEffect::Attack {
                damage: [18, 27, 135],
                weak: 2,
            },
        ],
        impacts: [0.65, 1.15, 1.85],
        duration: 2.4,
    },
    ComboDefinition {
        id: ComboId::Fortify,
        name: "固元蓄势",
        sequence: &[
            CardKind::CoiledResolve,
            CardKind::TailGuard,
            CardKind::FierceClaw,
        ],
        effects: [
            ComboEffect::Buff {
                shield: 8,
                radiance: 1,
            },
            ComboEffect::Buff {
                shield: 14,
                radiance: 2,
            },
        ],
        impacts: [0.45, 0.45, 0.45],
        duration: 1.,
    },
    ComboDefinition {
        id: ComboId::Fracture,
        name: "裂隙震魂",
        sequence: &[CardKind::StoneRend, CardKind::StoneCry],
        effects: [
            ComboEffect::Debuff {
                exposed: 1,
                weak: 1,
            },
            ComboEffect::Debuff {
                exposed: 2,
                weak: 2,
            },
        ],
        impacts: [0.45, 0.45, 0.45],
        duration: 1.,
    },
];
impl ComboDefinition {
    pub fn effect(&self, stage: GrowthStage) -> ComboEffect {
        self.effects[usize::from(stage == GrowthStage::Two)]
    }
}
impl ComboId {
    pub fn definition(self) -> &'static ComboDefinition {
        &COMBOS[self as usize]
    }
}

/// Ordered recipe progress and per-turn usage. The combat model owns the clock
/// and decides when a resolved card enters this tracker.
#[derive(Clone)]
pub(crate) struct ComboTracker {
    stack: Vec<CardKind>,
    last: Option<f64>,
    used: [bool; COMBO_COUNT],
    unlocked: [bool; COMBO_COUNT],
}
impl Default for ComboTracker {
    fn default() -> Self {
        Self {
            stack: vec![],
            last: None,
            used: [false; COMBO_COUNT],
            unlocked: [true; COMBO_COUNT],
        }
    }
}
impl ComboTracker {
    pub fn stack(&self) -> &[CardKind] {
        &self.stack
    }
    pub fn used(&self) -> [bool; COMBO_COUNT] {
        self.used
    }
    pub fn unlocked(&self) -> [bool; COMBO_COUNT] {
        self.unlocked
    }
    pub fn remaining_ms(&self, clock: f64) -> u32 {
        self.last
            .map(|t| ((4.0 - (clock - t)).max(0.0) * 1000.0).round() as u32)
            .unwrap_or(0)
    }
    pub fn clear(&mut self) {
        self.stack.clear();
        self.last = None;
    }
    pub fn reset_turn(&mut self) {
        self.used = [false; COMBO_COUNT];
    }
    pub fn set_all_unlocked(&mut self, unlocked: bool) {
        self.unlocked = [unlocked; COMBO_COUNT];
        self.clear();
    }
    pub fn set_unlocked(&mut self, id: ComboId, unlocked: bool) {
        self.unlocked[id as usize] = unlocked;
        self.clear();
    }
    pub fn expire(&mut self, clock: f64, submitted: impl Iterator<Item = f64>) -> bool {
        if self.last.is_some_and(|t| clock - t > 4.000001)
            && !submitted
                .into_iter()
                .any(|t| self.last.is_some_and(|last| t - last <= 4.000001))
        {
            self.clear();
            true
        } else {
            false
        }
    }
    pub fn record(&mut self, kind: CardKind, submitted: f64) -> Option<ComboId> {
        if self.last.is_some_and(|last| submitted - last > 4.000001) {
            self.clear();
        }
        let mut candidate = self.stack.clone();
        candidate.push(kind);
        let eligible: Vec<_> = COMBOS
            .iter()
            .filter(|recipe| {
                self.unlocked[recipe.id as usize]
                    && !self.used[recipe.id as usize]
                    && recipe.sequence.starts_with(&candidate)
            })
            .collect();
        if eligible.is_empty() {
            self.clear();
        } else if let Some(recipe) = eligible
            .iter()
            .find(|r| r.sequence.len() == candidate.len())
        {
            let combo = recipe.id;
            self.clear();
            self.used[combo as usize] = true;
            return Some(combo);
        } else {
            self.stack = candidate;
            self.last = Some(submitted);
        }
        None
    }
}
