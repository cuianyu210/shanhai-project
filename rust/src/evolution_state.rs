//! Evolution progress is separate from the active enemy action it must wait for.
use crate::cards::GrowthStage;

#[derive(Clone, Copy)]
enum Progress {
    Idle,
    WaitingForResponses,
    Transforming(f32),
}

#[derive(Clone)]
pub(crate) struct EvolutionState {
    used: bool,
    progress: Progress,
    protected_until_turn: Option<u32>,
}

impl EvolutionState {
    pub fn new(stage: GrowthStage) -> Self {
        Self {
            used: stage != GrowthStage::One,
            progress: Progress::Idle,
            protected_until_turn: None,
        }
    }
    pub fn used(&self) -> bool {
        self.used
    }
    pub fn pending(&self) -> bool {
        matches!(self.progress, Progress::WaitingForResponses)
    }
    pub fn remaining(&self) -> f32 {
        match self.progress {
            Progress::Transforming(seconds) => seconds,
            _ => 0.,
        }
    }
    pub fn active(&self) -> bool {
        self.pending() || self.remaining() > 0.
    }
    pub fn protected_until_turn(&self) -> Option<u32> {
        self.protected_until_turn
    }
    pub fn trigger(&mut self, turn: u32) {
        self.used = true;
        self.progress = Progress::WaitingForResponses;
        self.protected_until_turn = Some(turn + 1);
    }
    pub fn begin_transform(&mut self) {
        self.progress = Progress::Transforming(1.8);
    }
    pub fn advance_transform(&mut self, delta: f32) -> f32 {
        if let Progress::Transforming(remaining) = &mut self.progress {
            let elapsed = delta.min(*remaining);
            *remaining -= elapsed;
            elapsed
        } else {
            0.
        }
    }
    pub fn complete(&mut self) {
        self.progress = Progress::Idle;
    }
    pub fn expire_protection(&mut self, turn: u32) -> bool {
        if self.protected_until_turn.is_some_and(|until| turn >= until) {
            self.protected_until_turn = None;
            true
        } else {
            false
        }
    }
}
