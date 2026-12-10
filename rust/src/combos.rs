use crate::cards::{CardKind, GrowthStage};
pub const COMBO_COUNT: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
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
