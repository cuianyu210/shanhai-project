//! Action-led practice. Waiting never costs a guided player combo time.
use crate::cards::CardKind;
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct TutorialState {
    pub step: u8,
    pub playing: bool,
}
impl TutorialState {
    pub fn is_complete(self) -> bool {
        self.step >= 12
    }
    pub fn paused(self) -> bool {
        !self.playing && !self.is_complete()
    }
    pub fn expected_card(self) -> Option<CardKind> {
        use CardKind::*;
        match self.step {
            0 => Some(HiddenClaw),
            1 => Some(TailGuard),
            3 | 8 => Some(FierceClaw),
            4 | 9 => Some(RedClaw),
            5 | 11 => Some(HornCharge),
            7 => Some(GatherEssence),
            10 => Some(FiveTailSweep),
            _ => None,
        }
    }
    pub fn allows_card(self, kind: CardKind) -> bool {
        !self.playing && self.expected_card() == Some(kind)
    }
    pub fn end_turn_step(self) -> bool {
        matches!(self.step, 2 | 6)
    }
    pub fn complete_action(&mut self) {
        self.playing = false;
        self.step = (self.step + 1).min(12);
    }
}
