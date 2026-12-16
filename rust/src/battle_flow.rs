//! Encounter endings are separate from ordinary battle actions.
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum OutcomeReason {
    EnemyDefeated,
    AllyDefeated,
    AllyEscaped,
    EnemyEscaped,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum PrologueBranch {
    Rescue,
    Nightmare,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CreatureChange {
    pub creature: String,
    pub stage: String,
    pub narrative_regression: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BattleOutcome {
    pub reason: OutcomeReason,
    pub branch: Option<PrologueBranch>,
    pub changes: Vec<CreatureChange>,
    /// This result does not terminate a future multi-battle run.
    pub run_finished: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ClosingPhase {
    EnemyUltimate,
    Clash,
    Counterkill,
    Regression,
    Collapse,
    Black,
    Fallen,
}
#[derive(Clone, Debug, Serialize)]
pub struct ClosingState {
    pub victory: bool,
    pub age: f32,
    pub phase: ClosingPhase,
}
impl ClosingState {
    pub fn new(victory: bool) -> Self {
        Self {
            victory,
            age: 0.,
            phase: if victory {
                ClosingPhase::EnemyUltimate
            } else {
                ClosingPhase::Fallen
            },
        }
    }
    pub fn timeline(&self) -> &'static [(f32, ClosingPhase)] {
        if self.victory {
            &[
                (2.4, ClosingPhase::Clash),
                (4.8, ClosingPhase::Counterkill),
                (6.4, ClosingPhase::Regression),
                (8.8, ClosingPhase::Collapse),
                (10.8, ClosingPhase::Black),
            ]
        } else {
            &[(1.2, ClosingPhase::Collapse), (2.6, ClosingPhase::Black)]
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ControlMode {
    PlayerCards,
    EnemyPolicy,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum BattleSide {
    Ally,
    Enemy,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum EscapePolicy {
    Forbidden,
    Undesigned,
    Probability(f64),
}
impl EscapePolicy {
    /// A caller supplies a seeded draw in [0,1); unspecified rules cannot resolve.
    pub fn resolve(self, roll: f64) -> Option<bool> {
        match self {
            Self::Probability(p) if (0.0..1.0).contains(&roll) => Some(roll < p),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ParticipantIdentity {
    pub creature: String,
    pub stage: String,
    pub controller: ControlMode,
    pub side: BattleSide,
}
