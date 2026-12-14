mod integrity;
pub use crate::cards::Target;
use crate::cards::{
    CardDefinition, CardKind, GrowthStage, SeededRng, shuffle, starter_card_definitions,
    starter_card_instances,
};
pub use crate::combos::ComboId;
use crate::combos::{COMBO_COUNT, ComboEffect, ComboTracker};
use crate::diagnostics::DiagnosticLog;
use crate::evolution_state::EvolutionState;
use crate::tutorial::TutorialState;
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};

const STARTING_HAND_SIZE: usize = 5;
pub const MAX_HAND_SIZE: usize = 10;
const STARTING_SPIRIT: u8 = 3;
const BOSS_MAX_HEALTH: i32 = 180;
pub const FORMAL_BOSS_HEALTH: i32 = 320;

/// Initial values are injected for deterministic scenarios and future balancing.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct DemoConfig {
    pub ally_health: i32,
    pub boss_health: i32,
    pub opening_counter: i32,
}
impl Default for DemoConfig {
    fn default() -> Self {
        Self {
            ally_health: 60,
            boss_health: BOSS_MAX_HEALTH,
            opening_counter: 3,
        }
    }
}

/// Encounter data is separate from the tutorial's original training numbers.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct EncounterRules {
    pub attacks: [i32; 4],
    pub phase_thresholds: [i32; 2],
    pub borrow_guard: i32,
    pub evolution: bool,
    pub starting_stage: GrowthStage,
}
impl EncounterRules {
    pub const TRAINING: Self = Self {
        attacks: [5, 2, 2, 12],
        phase_thresholds: [120, 60],
        borrow_guard: 8,
        evolution: false,
        starting_stage: GrowthStage::One,
    };
    pub const FORMAL: Self = Self {
        attacks: [12, 5, 4, 18],
        phase_thresholds: [213, 106],
        borrow_guard: 12,
        evolution: true,
        starting_stage: GrowthStage::One,
    };
    fn damage(self, m: BossMove) -> i32 {
        match m {
            BossMove::ScorchPounce => self.attacks[0],
            BossMove::DazzlingCry => self.attacks[1],
            BossMove::ThreeLegFlurry => self.attacks[2],
            BossMove::Sunfire => self.attacks[3],
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum CombatEvent {
    EvolutionTriggered,
    EvolutionStarted,
    EvolutionCompleted,
    ProtectedHit,
    ActionStarted {
        id: u64,
        source: ActionSource,
    },
    CardPlayed(CardKind),
    BossActed(BossMove),
    PhaseChanged(BossPhase),
    Hit {
        target: Target,
        damage: i32,
        blocked: i32,
    },
    ComboStarted(ComboId, GrowthStage),
    ComboExpired,
    StateChanged {
        target: Target,
        before: StatusSnapshot,
        after: StatusSnapshot,
        guard_before: i32,
        guard_after: i32,
    },
    TurnStarted(u32),
    Finished(BattleResult),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum ActionSource {
    Card(CardKind),
    Enemy(BossMove),
    Combo(ComboId),
}

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum BattleResult {
    InProgress,
    Victory,
    Defeat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum CombatError {
    IntegrityMismatch,
    BattleFinished,
    CardNotInHand(u64),
    InsufficientSpirit,
    InvalidTarget,
    InvalidTurn(u32),
    InvalidDelta,
    Busy,
    TutorialRestricted,
    InvalidChoice,
    NoChoiceTarget,
}

#[derive(Hash, Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct StatusSnapshot {
    pub invulnerable: bool,
    pub hunt: u8,
    pub stun: u8,
    pub exposed: u8,
    pub radiance: u8,
    pub no_draw: bool,
    pub retain: u8,
}

#[derive(Hash, Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct CardZonesSnapshot {
    pub draw_pile: Vec<u64>,
    pub hand: Vec<u64>,
    pub discard_pile: Vec<u64>,
    pub resolving: Vec<u64>,
    pub exhausted: Vec<u64>,
    pub revealed: Vec<u64>,
}

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CombatantSnapshot {
    pub health: i32,
    pub max_health: i32,
    pub spirit: u8,
    pub max_spirit: u8,
    pub guard: i32,
    pub status: StatusSnapshot,
}

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum BossPhase {
    Nesting,
    BorrowingLight,
    ScorchingSun,
}

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum BossMove {
    ScorchPounce,
    DazzlingCry,
    BorrowFusang,
    ThreeLegFlurry,
    Sunfire,
    FoldedWingRest,
}

impl BossPhase {
    pub fn name(self) -> &'static str {
        match self {
            Self::Nesting => "一 · 栖桑试锋",
            Self::BorrowingLight => "二 · 振翼借曜",
            Self::ScorchingSun => "三 · 浴日焚野",
        }
    }
    pub fn idle(self) -> &'static str {
        match self {
            Self::Nesting => "idle",
            Self::BorrowingLight => "idle2",
            Self::ScorchingSun => "idle3",
        }
    }
}
impl BossMove {
    pub fn name(self) -> &'static str {
        match self {
            Self::ScorchPounce => "掠火扑击",
            Self::DazzlingCry => "曜光慑魂",
            Self::BorrowFusang => "扶桑借曜",
            Self::ThreeLegFlurry => "三足连袭",
            Self::Sunfire => "浴日焚野",
            Self::FoldedWingRest => "敛翼回息",
        }
    }
    pub fn animation(self) -> &'static str {
        match self {
            Self::ScorchPounce => "pounce",
            Self::DazzlingCry => "cry",
            Self::BorrowFusang => "borrow",
            Self::ThreeLegFlurry => "flurry",
            Self::Sunfire => "sunfire",
            Self::FoldedWingRest => "rest",
        }
    }
}
#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct BossSnapshot {
    pub health: i32,
    pub max_health: i32,
    pub guard: i32,
    pub status: StatusSnapshot,
    pub phase: BossPhase,
    pub pending_phase: Option<BossPhase>,
    pub next_move: BossMove,
    pub action_counter: i32,
}

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum ChoiceKind {
    Scry,
    ExhaustHand,
}
#[derive(Hash, Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct PendingChoice {
    pub id: u64,
    pub kind: ChoiceKind,
    pub source_card: u64,
    pub candidates: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct RecipeState {
    pub unlocked: bool,
    pub used: bool,
}

// Legacy slots only represent their original recipe families. New recipes
// are addressed by their full content ID, never by their position in F1.
fn legacy_recipe_id(stage: &str, id: ComboId) -> String {
    let key = match id {
        ComboId::Normal => "normal",
        ComboId::Ultimate => "ultimate",
        ComboId::Fortify => "fortify",
        ComboId::Fracture => "fracture",
    };
    format!("{stage}.{key}")
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DemoSnapshot {
    pub stage: GrowthStage,
    pub evolution_used: bool,
    pub evolution_active: bool,
    pub evolution_remaining_ms: u32,
    pub enemy_preview: DamagePreview,
    pub card_definition_count: usize,
    pub card_catalog: Vec<CardDefinition>,
    pub zones: CardZonesSnapshot,
    pub ally: CombatantSnapshot,
    pub boss: BossSnapshot,
    pub battle_result: BattleResult,
    pub turn: u32,
    pub global_tick: u64,
    pub pending_events: usize,
    pub reserved_cards: Vec<u64>,
    pub reserved_energy: u8,
    pub available_energy: u8,
    pub base_energy: u8,
    pub phase: CombatPhase,
    pub combo_stack: Vec<CardKind>,
    pub combo_remaining_ms: u32,
    pub combo_unlocked: bool,
    pub combo_used: bool,
    pub combos_used: [bool; COMBO_COUNT],
    pub combos_unlocked: [bool; COMBO_COUNT],
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub recipes: BTreeMap<String, RecipeState>,
    pub ultimate_active: bool,
    pub hand_limit: usize,
    pub tutorial: Option<TutorialState>,
    pub tutorial_finish_ms: u32,
    pub pending_choice: Option<PendingChoice>,
    pub choice_locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct DamagePreview {
    pub hits: Vec<i32>,
    pub blocked: i32,
    pub health_loss: i32,
}
fn attack_damage(base: i32, bonus: i32, weak: bool, exposed: bool) -> i32 {
    (base + bonus - if weak { 3 } else { 0 }).max(0) + if exposed { 3 } else { 0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub enum CombatPhase {
    Player,
    Resolving,
    Enemy,
    Finished,
    Selecting,
    Evolving,
}

#[derive(Clone, Copy, Debug)]
struct ActiveAction {
    boss_move: BossMove,
    command: QueuedEvent,
    age: f32,
    impacted: bool,
    hits: u8,
}

#[derive(Hash, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
enum QueuedEvent {
    Card(u64),
    BossAction,
    EndTurn(u32),
    Combo(ComboId),
}

#[derive(Clone)]
pub struct DemoCombat {
    rules: EncounterRules,
    stage: GrowthStage,
    evolution: EvolutionState,
    definitions: Vec<CardDefinition>,
    cards: Vec<crate::cards::CardInstance>,
    zones: CardZonesSnapshot,
    ally: CombatantSnapshot,
    boss: BossSnapshot,
    rng: SeededRng,
    event_queue: VecDeque<QueuedEvent>,
    execution_elapsed: f32,
    boss_action_queued: bool,
    battle_result: BattleResult,
    turn: u32,
    global_tick: u64,
    events: Vec<CombatEvent>,
    diagnostics: Option<DiagnosticLog>,
    seed: u64,
    initial_config: DemoConfig,
    active: Option<ActiveAction>,
    ending_turn: bool,
    clock: f64,
    submitted: std::collections::BTreeMap<u64, f64>,
    combo: ComboTracker,
    combo_modifier: i32,
    tutorial: Option<TutorialState>,
    tutorial_finish_remaining: f32,
    action_serial: u64,
    choice_serial: u64,
    pending_choice: Option<PendingChoice>,
    pub(crate) duel: Option<Box<crate::duel::DuelCombat>>,
    runtime_tutorial: bool,
    integrity: Option<integrity::Guard>,
}

impl DemoCombat {
    pub fn new_runtime_tutorial(seed: u64) -> Self {
        let mut b = Self::new_tutorial(seed);
        b.runtime_tutorial = true;
        b.protect_live_state();
        b
    }
    pub fn new_opening(seed: u64) -> Self {
        let mut b = Self::with_config(seed, DemoConfig::default());
        b.duel = Some(Box::new(
            crate::duel::DuelCombat::new(
                std::sync::Arc::new(crate::content::runtime_catalog().clone()),
                "opening.duel",
                seed,
            )
            .expect("validated opening"),
        ));
        b.protect_live_state();
        b
    }
    pub fn new(seed: u64) -> Self {
        Self::with_rules(
            seed,
            DemoConfig {
                boss_health: FORMAL_BOSS_HEALTH,
                ..DemoConfig::default()
            },
            EncounterRules::FORMAL,
        )
    }

    pub fn new_tutorial(seed: u64) -> Self {
        use CardKind::*;
        let mut b = Self::with_config(seed, DemoConfig::default());
        b.tutorial = Some(TutorialState {
            step: 0,
            playing: false,
        });
        // A fixed practice draw order, using the unchanged 20-card catalog.
        // HiddenClaw retains the first combo through turn one; the next copy
        // of each component is drawn normally on turn three for the ultimate.
        let sequence = [
            HiddenClaw,
            TailGuard,
            FierceClaw,
            RedClaw,
            HornCharge,
            StoneCry,
            TailGuard,
            FiveTailWall,
            WoundLick,
            CoiledResolve,
            GatherEssence,
            FierceClaw,
            RedClaw,
            FiveTailSweep,
            HornCharge,
        ];
        let mut available = std::mem::take(&mut b.zones.draw_pile);
        available.append(&mut b.zones.hand);
        let mut ordered = Vec::new();
        for kind in sequence {
            let index = available
                .iter()
                .position(|id| b.card_kind(*id) == Some(kind))
                .expect("Tutorial uses the production catalog");
            ordered.push(available.remove(index));
        }
        b.zones.hand.extend(ordered.drain(..STARTING_HAND_SIZE));
        b.zones.draw_pile = available;
        b.zones.draw_pile.extend(ordered.into_iter().rev());
        b
    }
    pub(crate) fn start_formal_battle(&mut self) {
        let serial = self.choice_serial;
        let log = self.diagnostics.clone();
        *self = if self.runtime_tutorial {
            Self::new_opening(self.seed)
        } else {
            Self::new(self.seed)
        };
        self.diagnostics = log;
        self.choice_serial = serial;
        self.trace("tutorial.completed", json!({"formal_battle":true}));
    }
    fn begin_tutorial_finish(&mut self) {
        if self.tutorial_finish_remaining > 0. {
            return;
        }
        if let Some(t) = &mut self.tutorial {
            t.step = 12;
            t.playing = false;
            self.tutorial_finish_remaining = 2.0;
            self.trace("tutorial.finishing", json!({"seconds":2.0}));
        }
    }

    pub fn with_config(seed: u64, config: DemoConfig) -> Self {
        Self::with_rules(seed, config, EncounterRules::TRAINING)
    }

    pub fn with_rules(seed: u64, config: DemoConfig, rules: EncounterRules) -> Self {
        let definitions = starter_card_definitions().to_vec();
        let cards = starter_card_instances(&definitions);
        let mut rng = SeededRng::new(seed);
        let mut draw_pile: Vec<_> = cards.iter().map(|card| card.id).collect();
        shuffle(&mut draw_pile, &mut rng);

        let mut hand = Vec::with_capacity(STARTING_HAND_SIZE);
        for _ in 0..STARTING_HAND_SIZE {
            if let Some(card_id) = draw_pile.pop() {
                hand.push(card_id);
            }
        }

        Self {
            rules,
            stage: rules.starting_stage,
            evolution: EvolutionState::new(rules.starting_stage),
            definitions,
            cards,
            zones: CardZonesSnapshot {
                draw_pile,
                hand,
                ..CardZonesSnapshot::default()
            },
            ally: CombatantSnapshot {
                health: config.ally_health,
                max_health: config.ally_health,
                spirit: STARTING_SPIRIT,
                max_spirit: STARTING_SPIRIT,
                guard: 0,
                status: StatusSnapshot::default(),
            },
            boss: BossSnapshot {
                health: config.boss_health,
                max_health: config.boss_health,
                guard: 0,
                status: StatusSnapshot::default(),
                phase: BossPhase::Nesting,
                pending_phase: None,
                next_move: BossMove::ScorchPounce,
                action_counter: config.opening_counter,
            },
            rng,
            event_queue: VecDeque::new(),
            execution_elapsed: 0.0,
            boss_action_queued: false,
            battle_result: BattleResult::InProgress,
            turn: 1,
            global_tick: 0,
            events: Vec::new(),
            diagnostics: None,
            seed,
            initial_config: config,
            active: None,
            ending_turn: false,
            clock: 0.0,
            submitted: Default::default(),
            combo: ComboTracker::default(),
            combo_modifier: 0,
            tutorial: None,
            tutorial_finish_remaining: 0.,
            action_serial: 0,
            choice_serial: 0,
            pending_choice: None,
            duel: None,
            runtime_tutorial: false,
            integrity: None,
        }
    }

    pub fn enable_diagnostics(&mut self, log: DiagnosticLog) {
        log.record("INFO","combat.initialized",json!({"seed":self.seed,"config":self.initial_config,"cards":self.cards,"catalog":self.definitions,"state":self.diagnostic_state()}));
        self.diagnostics = Some(log);
    }
    pub fn diagnostic_state(&self) -> Value {
        if let Some(b) = &self.duel {
            return json!({"content":b.catalog.fingerprint(),"state":b.snapshot(),"outcome":b.outcome()});
        }
        json!({"stage":self.stage,"evolution_used":self.evolution.used(),"evolution_pending":self.evolution.pending(),"evolution_remaining":self.evolution.remaining(),"invulnerable_until_turn":self.evolution.protected_until_turn(),"rules":self.rules,"turn":self.turn,"global_tick":self.global_tick,"ally":self.ally,"boss":self.boss,"result":self.battle_result,
            "zones":self.zones,"queue":self.event_queue,"boss_action_queued":self.boss_action_queued,"rng":self.rng,
            "window_elapsed":self.execution_elapsed,"phase":self.phase(),"clock":self.clock,"combo":self.combo.stack(),"combos_used":self.combo.used(),"combos_unlocked":self.combo.unlocked(),"ultimate_active":self.ultimate_active(),"choice":self.pending_choice,"reserved_energy":self.reserved_energy(),"tutorial":self.tutorial,"tutorial_finish_remaining":self.tutorial_finish_remaining})
    }
    fn trace(&self, event: &str, details: Value) {
        if let Some(log) = &self.diagnostics {
            log.record(
                "INFO",
                event,
                json!({"details":details,"state":self.diagnostic_state()}),
            );
        }
    }

    pub fn card_kind(&self, card_id: u64) -> Option<CardKind> {
        if let Some(b) = &self.duel {
            return b.card_index(card_id).map(|i| CardKind::Content(i as u32));
        }
        self.cards
            .iter()
            .find(|card| card.id == card_id)
            .map(|card| card.kind)
    }
    pub fn card_text(&self, kind: CardKind) -> String {
        self.card_description(kind).render(false)
    }
    pub fn card_description(&self, kind: CardKind) -> crate::card_text::CardText {
        if let (Some(b), Some(c)) = (&self.duel, kind.content()) {
            return crate::card_text::CardText::configured(
                c,
                b.card_preview(c),
                b.snapshot().ally.status.no_draw,
            );
        }
        let conditional = (kind == CardKind::RedClaw && self.boss.status.exposed > 0)
            || (kind == CardKind::HornCharge && self.boss.status.stun > 0);
        crate::card_text::CardText::new(
            kind,
            self.stage,
            self.card_damage_preview(kind),
            conditional,
            self.ally.status.no_draw,
        )
    }

    pub fn snapshot(&self) -> DemoSnapshot {
        if let Some(b) = &self.duel {
            return self.project_content_snapshot(b);
        }
        self.legacy_snapshot()
    }
    fn legacy_snapshot(&self) -> DemoSnapshot {
        DemoSnapshot {
            stage: self.stage,
            evolution_used: self.evolution.used(),
            evolution_active: self.evolution_active(),
            evolution_remaining_ms: (self.evolution.remaining() * 1000.).ceil() as u32,
            enemy_preview: self.enemy_preview(),
            card_definition_count: self.definitions.len(),
            card_catalog: self.definitions.clone(),
            zones: self.zones.clone(),
            ally: self.ally,
            boss: self.boss,
            battle_result: self.battle_result,
            turn: self.turn,
            global_tick: self.global_tick,
            pending_events: self.event_queue.len() + usize::from(self.active.is_some()),
            phase: self.phase(),
            combo_stack: self.combo.stack().to_vec(),
            combo_remaining_ms: self.combo.remaining_ms(self.clock),
            combo_unlocked: self.combo.unlocked().iter().all(|unlocked| *unlocked),
            combo_used: self.combo.used()[ComboId::Normal as usize],
            combos_used: self.combo.used(),
            combos_unlocked: self.combo.unlocked(),
            recipes: BTreeMap::new(),
            ultimate_active: self.ultimate_active(),
            hand_limit: MAX_HAND_SIZE,
            tutorial: self.tutorial,
            tutorial_finish_ms: (self.tutorial_finish_remaining * 1000.).round() as u32,
            pending_choice: self.pending_choice.clone(),
            choice_locked: self.choice_in_flight(),
            reserved_energy: self.reserved_energy(),
            available_energy: self.available_energy(),
            base_energy: STARTING_SPIRIT,
            reserved_cards: self
                .event_queue
                .iter()
                .filter_map(|e| {
                    if let QueuedEvent::Card(id) = e {
                        Some(*id)
                    } else {
                        None
                    }
                })
                .chain(self.active.and_then(|a| {
                    if !a.impacted {
                        if let QueuedEvent::Card(id) = a.command {
                            Some(id)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                }))
                .collect(),
        }
    }

    fn project_content_snapshot(&self, b: &crate::duel::DuelCombat) -> DemoSnapshot {
        let d = b.snapshot();
        let mut s = self.legacy_snapshot();
        s.stage = if b.stage().ordinal == 1 {
            GrowthStage::One
        } else {
            GrowthStage::Two
        };
        s.ally = d.ally;
        s.boss.health = d.enemy.health;
        s.boss.max_health = d.enemy.max_health;
        s.boss.guard = d.enemy.guard;
        s.boss.status = d.enemy.status;
        s.boss.action_counter = d.counter;
        s.boss.phase = BossPhase::Nesting;
        s.boss.pending_phase = None;
        let action = &b.catalog.actions[b.intent_index()];
        s.boss.next_move = match action.animations.first().map(|v| v.clip.as_str()) {
            Some("borrow") => BossMove::BorrowFusang,
            Some("rest") => BossMove::FoldedWingRest,
            Some("cry") => BossMove::DazzlingCry,
            Some("flurry") => BossMove::ThreeLegFlurry,
            Some("sunfire") => BossMove::Sunfire,
            _ => BossMove::ScorchPounce,
        };
        s.enemy_preview = b.enemy_preview();
        s.battle_result = b.result();
        s.turn = d.turn;
        s.global_tick = b.global_tick();
        s.zones = d.zones;
        s.pending_events = if b.result() == BattleResult::InProgress {
            b.pending_count()
        } else {
            0
        };
        s.phase = b.phase();
        s.reserved_cards = b.reserved();
        s.available_energy = b.available_energy();
        s.reserved_energy = s.ally.spirit.saturating_sub(s.available_energy);
        s.base_energy = b.stage().attributes.energy;
        s.hand_limit = b.stage().attributes.hand_limit;
        s.pending_choice = d.choice;
        s.choice_locked = b.choice_in_flight();
        s.ultimate_active = b.ultimate_active();
        s.tutorial = None;
        s.tutorial_finish_ms = 0;
        s.evolution_active = d.evolving;
        s.evolution_used = d.evolution_used;
        s.evolution_remaining_ms = (d.evolution_remaining * 1000.).ceil() as u32;
        s.card_catalog = b
            .stage()
            .deck
            .iter()
            .map(|e| {
                let i = b.catalog.cards.iter().position(|c| c.id == e.card).unwrap();
                let kind = CardKind::Content(i as u32);
                CardDefinition {
                    kind,
                    name: kind.name(),
                    cost: b.catalog.cards[i].cost,
                    copies: e.copies,
                }
            })
            .collect();
        s.card_definition_count = s.card_catalog.len();
        s.combo_stack = b
            .combo_progress()
            .iter()
            .map(|id| {
                CardKind::Content(b.catalog.cards.iter().position(|c| c.id == *id).unwrap() as u32)
            })
            .collect();
        s.combo_remaining_ms = b.combo_remaining();
        for key in &b.stage().combos {
            s.recipes.insert(
                key.clone(),
                RecipeState {
                    unlocked: !d.locked_combos.contains(key),
                    used: d.used_combos.contains(key),
                },
            );
        }
        for recipe in &crate::combos::COMBOS {
            let key = legacy_recipe_id(&d.stage, recipe.id);
            let state = s.recipes.get(&key);
            s.combos_used[recipe.id as usize] = state.is_some_and(|v| v.used);
            s.combos_unlocked[recipe.id as usize] = state.is_some_and(|v| v.unlocked);
        }
        s.combo_used = s.combos_used[ComboId::Normal as usize];
        s.combo_unlocked = s.recipes.values().all(|v| v.unlocked);
        s
    }
    pub fn display_name(&self, kind: CardKind) -> &str {
        if self.runtime_tutorial {
            return &kind
                .stage_one_content()
                .expect("validated tutorial card")
                .name;
        }
        kind.name()
    }
    pub fn is_runtime(&self) -> bool {
        self.runtime_tutorial || self.duel.is_some()
    }
    /// Presentation identity for both the legacy-numbered tutorial and content cards.
    pub fn presentation_card(&self, kind: CardKind) -> Option<&crate::content::CardDefinition> {
        if self.runtime_tutorial {
            kind.stage_one_content()
        } else {
            kind.content()
        }
    }
    pub fn reserved_energy(&self) -> u8 {
        if let Some(b) = &self.duel {
            return b
                .snapshot()
                .ally
                .spirit
                .saturating_sub(b.available_energy());
        }
        self.event_queue
            .iter()
            .filter_map(|e| {
                if let QueuedEvent::Card(id) = e {
                    self.card_kind(*id)
                } else {
                    None
                }
            })
            .chain(self.active.and_then(|a| {
                if !a.impacted {
                    if let QueuedEvent::Card(id) = a.command {
                        self.card_kind(id)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }))
            .map(|k| k.cost())
            .sum()
    }
    pub fn enemy_preview(&self) -> DamagePreview {
        if let Some(b) = &self.duel {
            return b.enemy_preview();
        }
        let base = self.rules.damage(self.boss.next_move);
        let count = match self.boss.next_move {
            BossMove::ThreeLegFlurry => 3,
            BossMove::BorrowFusang | BossMove::FoldedWingRest => 0,
            _ => 1,
        };
        let hits: Vec<_> = (0..count)
            .map(|i| {
                if self.ally.status.invulnerable {
                    return 0;
                }
                attack_damage(
                    base,
                    if self.boss.status.radiance > 0 { 2 } else { 0 },
                    self.boss.status.stun > 0,
                    i < self.ally.status.exposed,
                )
            })
            .collect();
        let total: i32 = hits.iter().sum();
        let blocked = total.min(self.ally.guard);
        DamagePreview {
            hits,
            blocked,
            health_loss: total - blocked,
        }
    }
    pub fn card_damage_preview(&self, kind: CardKind) -> i32 {
        if let (Some(b), Some(c)) = (&self.duel, kind.content()) {
            return b.card_preview(c).first().copied().unwrap_or(0);
        }
        attack_damage(
            self.card_base_damage(kind),
            self.attack_bonus(),
            self.ally.status.stun > 0,
            self.boss.status.exposed > 0,
        )
    }
    /// Difference between the card's current-stage damage and its live preview.
    /// Positive values are increases; negative values are reductions.
    pub fn card_damage_change(&self, kind: CardKind) -> i32 {
        if kind.is_attack() {
            self.card_damage_preview(kind) - kind.damage_at(self.stage)
        } else {
            0
        }
    }
    pub fn tutorial_state(&self) -> Option<TutorialState> {
        self.tutorial
    }
    pub fn result(&self) -> BattleResult {
        if let Some(b) = &self.duel {
            return b.result();
        }
        self.battle_result
    }
    pub fn turn(&self) -> u32 {
        if let Some(b) = &self.duel {
            return b.snapshot().turn;
        }
        self.turn
    }

    pub fn stage(&self) -> GrowthStage {
        if let Some(b) = &self.duel {
            return if b.stage().ordinal == 1 {
                GrowthStage::One
            } else {
                GrowthStage::Two
            };
        }
        self.stage
    }
    pub fn enemy_guard_preview(&self) -> i32 {
        self.rules.borrow_guard
    }
    fn attack_bonus(&self) -> i32 {
        (if self.ally.status.hunt > 0 { 3 } else { 0 })
            + if self.ally.status.radiance > 0 { 2 } else { 0 }
    }
    fn card_base_damage(&self, kind: CardKind) -> i32 {
        let e = kind.effects_at(self.stage);
        e.damage
            + if self.boss.status.exposed > 0 {
                e.exposed_bonus
            } else {
                0
            }
            + if self.boss.status.stun > 0 {
                e.weak_bonus
            } else {
                0
            }
    }
    pub fn available_energy(&self) -> u8 {
        if let Some(b) = &self.duel {
            return b.available_energy();
        }
        self.ally.spirit.saturating_sub(self.reserved_energy())
    }
    pub fn set_combo_unlocked(&mut self, unlocked: bool) {
        let _ = self.checked_update(|battle| battle.apply_set_combo_unlocked(unlocked));
    }

    fn apply_set_combo_unlocked(&mut self, unlocked: bool) {
        if let Some(b) = &mut self.duel {
            for key in b.stage().combos.clone() {
                b.set_recipe_unlocked(&key, unlocked);
            }
            return;
        }
        self.combo.set_all_unlocked(unlocked);
    }
    pub fn set_recipe_unlocked(&mut self, id: ComboId, unlocked: bool) {
        let _ = self.checked_update(|battle| battle.apply_set_recipe_unlocked(id, unlocked));
    }

    fn apply_set_recipe_unlocked(&mut self, id: ComboId, unlocked: bool) {
        if let Some(b) = &mut self.duel {
            b.set_recipe_unlocked(&legacy_recipe_id(&b.stage().id, id), unlocked);
            return;
        }
        self.combo.set_unlocked(id, unlocked);
    }
    pub fn ultimate_active(&self) -> bool {
        if let Some(b) = &self.duel {
            return b.ultimate_active();
        }
        self.active
            .is_some_and(|a| a.command == QueuedEvent::Combo(ComboId::Ultimate))
    }
    pub fn phase(&self) -> CombatPhase {
        if let Some(b) = &self.duel {
            return b.phase();
        }
        if self.battle_result != BattleResult::InProgress {
            CombatPhase::Finished
        } else if self.evolution_active() {
            CombatPhase::Evolving
        } else if self.ending_turn
            || self.active.is_some_and(|a| {
                matches!(a.command, QueuedEvent::BossAction | QueuedEvent::EndTurn(_))
            })
        {
            CombatPhase::Enemy
        } else if self.pending_choice.is_some() {
            CombatPhase::Selecting
        } else if self.active.is_some() {
            CombatPhase::Resolving
        } else {
            CombatPhase::Player
        }
    }

    pub fn drain_events(&mut self) -> Vec<CombatEvent> {
        std::mem::take(&mut self.events)
    }

    /// Unaffordable cards remain inspectable; payment is checked on submission.
    pub fn can_begin_card_drag(&self, card_id: u64) -> bool {
        if let Some(b) = &self.duel {
            return !b.input_locked()
                && b.snapshot().zones.hand.contains(&card_id)
                && !b.reserved().contains(&card_id);
        }
        self.validate_card_interaction(card_id).is_ok()
    }

    /// Read-only permission assuming the card's valid target.
    pub fn can_play_card(&self, card_id: u64) -> bool {
        if let Some(b) = &self.duel {
            return b.can_play(card_id);
        }
        self.validate_card_interaction(card_id)
            .and_then(|kind| self.validate_card_payment(card_id, kind))
            .is_ok()
    }

    pub fn submit_card(&mut self, card_id: u64, target: Target) -> Result<(), CombatError> {
        self.checked_update(|battle| battle.apply_submit_card(card_id, target))?
    }

    fn apply_submit_card(&mut self, card_id: u64, target: Target) -> Result<(), CombatError> {
        if let Some(b) = &mut self.duel {
            let before = self.diagnostics.as_ref().map(|_| b.snapshot());
            let expected = b.card(card_id).map(|c| match c.target.as_str() {
                "enemy" => Target::Boss,
                "area" => Target::PlayArea,
                _ => Target::Ally,
            });
            let result = if expected != Some(target) {
                Err(CombatError::InvalidTarget)
            } else {
                b.submit(card_id)
            };
            if let Some(log) = &self.diagnostics {
                log.record(if result.is_ok(){"INFO"}else{"WARN"},if result.is_ok(){"combat.submit.accepted"}else{"combat.submit.rejected"},json!({"card_id":card_id,"target":target,"reason":result.as_ref().err(),"before":before,"after":b.snapshot()}));
            }
            return result;
        }
        let before = self.diagnostics.as_ref().map(|_| self.diagnostic_state());
        let result = self.submit_card_inner(card_id, target);
        if let Some(log) = &self.diagnostics {
            log.record(if result.is_ok(){"INFO"}else{"WARN"},if result.is_ok(){"combat.submit.accepted"}else{"combat.submit.rejected"},json!({"card_id":card_id,"card":self.card_kind(card_id),"target":target,"reason":result.err(),"before":before,"after":self.diagnostic_state()}));
        }
        result
    }
    fn validate_card_interaction(&self, card_id: u64) -> Result<CardKind, CombatError> {
        if self.choice_in_flight() || self.ultimate_active() || self.evolution_active() {
            return Err(CombatError::Busy);
        }
        if self.battle_result != BattleResult::InProgress {
            return Err(CombatError::BattleFinished);
        }
        if let Some(t) = self.tutorial
            && self
                .card_kind(card_id)
                .is_none_or(|kind| !t.allows_card(kind))
        {
            return Err(CombatError::TutorialRestricted);
        }
        if self.phase() == CombatPhase::Enemy {
            return Err(CombatError::Busy);
        }
        if self
            .event_queue
            .iter()
            .any(|e| matches!(e, QueuedEvent::EndTurn(_)))
        {
            return Err(CombatError::InvalidTurn(self.turn));
        }
        if !self.zones.hand.contains(&card_id)
            || self.event_queue.contains(&QueuedEvent::Card(card_id))
            || self
                .active
                .is_some_and(|a| a.command == QueuedEvent::Card(card_id))
        {
            return Err(CombatError::CardNotInHand(card_id));
        }
        let kind = self.card_kind(card_id).expect("hand IDs are known cards");
        Ok(kind)
    }

    fn validate_card_payment(&self, card_id: u64, kind: CardKind) -> Result<(), CombatError> {
        if kind.cost() > self.available_energy() {
            return Err(CombatError::InsufficientSpirit);
        }
        if kind == CardKind::BurnThought && self.exhaust_candidates(card_id).is_empty() {
            return Err(CombatError::NoChoiceTarget);
        }
        Ok(())
    }

    fn submit_card_inner(&mut self, card_id: u64, target: Target) -> Result<(), CombatError> {
        let kind = self.validate_card_interaction(card_id)?;
        self.validate_card_payment(card_id, kind)?;
        if kind.target() != target {
            return Err(CombatError::InvalidTarget);
        }
        if let Some(t) = &mut self.tutorial
            && !t.is_complete()
        {
            t.playing = true;
        }
        self.submitted.insert(card_id, self.clock);
        self.event_queue.push_back(QueuedEvent::Card(card_id));
        Ok(())
    }

    pub fn advance_time(&mut self, delta_seconds: f32) -> Result<(), CombatError> {
        self.checked_update(|battle| battle.apply_advance_time(delta_seconds))?
    }

    fn apply_advance_time(&mut self, delta_seconds: f32) -> Result<(), CombatError> {
        if let Some(b) = &mut self.duel {
            let before = self.diagnostics.as_ref().map(|_| b.snapshot());
            let offset = b.pending_events().len();
            let result = b.advance(delta_seconds);
            if let Some(log) = &self.diagnostics {
                for event in &b.pending_events()[offset..] {
                    log.record("INFO", "combat.content.event", json!({"event":event}));
                }
                if b.pending_events().len() > offset || result.is_err() {
                    log.record(
                        "INFO",
                        "combat.queue.resolved",
                        json!({"before":before,"after":b.snapshot(),"error":result.as_ref().err()}),
                    );
                }
            }
            return result;
        }
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            if let Some(log) = &self.diagnostics {
                log.record(
                    "ERROR",
                    "combat.invalid_time",
                    json!({"delta":format!("{delta_seconds:?}"),"state":self.diagnostic_state()}),
                );
            }
            return Err(CombatError::InvalidDelta);
        }
        if self.tutorial_finish_remaining > 0. {
            self.tutorial_finish_remaining =
                (self.tutorial_finish_remaining - delta_seconds).max(0.);
            if self.tutorial_finish_remaining <= 0.000001 {
                self.start_formal_battle();
            }
            return Ok(());
        }
        if self.battle_result != BattleResult::InProgress {
            return Ok(());
        }
        if self.tutorial.is_some_and(|t| t.paused()) {
            return Ok(());
        }
        let mut remaining = delta_seconds;
        while remaining > 0.000001 && self.battle_result == BattleResult::InProgress {
            if self.evolution.remaining() > 0. {
                let elapsed = self.evolution.advance_transform(remaining);
                remaining -= elapsed;
                self.clock += f64::from(elapsed);
                if self.evolution.remaining() <= 0.000001 {
                    self.complete_evolution();
                }
                continue;
            }
            if self.pending_choice.is_some() {
                if self.tutorial.is_none() {
                    self.clock += f64::from(remaining);
                }
                break;
            }
            let step = remaining.min(0.05).min(0.25 - self.execution_elapsed);
            self.execution_elapsed += step;
            if self.tutorial.is_none() {
                self.clock += f64::from(step);
            }
            if self
                .combo
                .expire(self.clock, self.submitted.values().copied())
            {
                self.events.push(CombatEvent::ComboExpired);
            }
            remaining -= step;

            if let Some(mut action) = self.active {
                action.age += step;
                if let QueuedEvent::Combo(combo) = action.command {
                    let effect = combo.definition().effect(self.stage);
                    if let ComboEffect::Attack { damage, weak } = effect {
                        for (index, time) in combo.definition().impacts.into_iter().enumerate() {
                            if action.hits == index as u8 && action.age >= time - 0.000001 {
                                let before = self.boss;
                                self.damage_boss_raw((damage[index] + self.combo_modifier).max(0));
                                action.hits += 1;
                                if action.hits == 3 && self.boss.health > 0 {
                                    self.boss.status.stun =
                                        self.boss.status.stun.saturating_add(weak);
                                }
                                self.status_event(Target::Boss, before);
                                if self.battle_result != BattleResult::InProgress {
                                    break;
                                }
                            }
                        }
                    } else if action.hits == 0 && action.age >= 0.45 - 0.000001 {
                        let ally_before = self.ally;
                        let boss_before = self.boss;
                        match effect {
                            ComboEffect::Buff { shield, radiance } => {
                                self.ally.guard += shield;
                                self.ally.status.radiance =
                                    self.ally.status.radiance.saturating_add(radiance);
                            }
                            ComboEffect::Debuff { exposed, weak } => {
                                self.boss.status.exposed =
                                    self.boss.status.exposed.saturating_add(exposed);
                                self.boss.status.stun = self.boss.status.stun.saturating_add(weak);
                            }
                            _ => unreachable!(),
                        }
                        self.status_event(Target::Ally, ally_before);
                        self.status_event(Target::Boss, boss_before);
                        action.hits = 1;
                    }
                } else if !action.impacted && action.age >= 0.2 - 0.000001 {
                    action.impacted = true;
                    self.active = Some(action);
                    let before = self.diagnostics.as_ref().map(|_| self.diagnostic_state());
                    match action.command {
                        QueuedEvent::Card(id) => self.resolve_card(id),
                        QueuedEvent::BossAction | QueuedEvent::EndTurn(_) => {
                            self.resolve_boss_action();
                            action.hits = 1;
                        }
                        QueuedEvent::Combo(_) => unreachable!(),
                    }
                    if let Some(log) = &self.diagnostics {
                        log.record("INFO", "combat.queue.resolved", json!({"command":action.command,"before":before,"after":self.diagnostic_state()}));
                    }
                }
                if action.impacted
                    && matches!(
                        action.command,
                        QueuedEvent::BossAction | QueuedEvent::EndTurn(_)
                    )
                    && action.boss_move == BossMove::ThreeLegFlurry
                {
                    for (index, time) in [(1, 0.5), (2, 0.8)] {
                        if action.hits == index
                            && action.age >= time - 0.000001
                            && self.battle_result == BattleResult::InProgress
                        {
                            let before = self.ally;
                            self.damage_ally(self.rules.damage(BossMove::ThreeLegFlurry));
                            self.status_event(Target::Ally, before);
                            action.hits += 1;
                            if action.hits == 3 {
                                self.finish_boss_action();
                            }
                        }
                    }
                }
                if self.battle_result != BattleResult::InProgress {
                    self.active = None;
                    break;
                }
                let duration = match action.command {
                    QueuedEvent::Card(_) => 0.6,
                    QueuedEvent::Combo(id) => id.definition().duration,
                    _ => 1.2,
                };
                if action.age >= duration - 0.000001 {
                    self.active = None;
                    if matches!(action.command, QueuedEvent::EndTurn(_)) {
                        self.ending_turn = false;
                        if !self.evolution.pending() {
                            self.finish_turn();
                        }
                    }
                } else {
                    self.active = Some(action);
                }
            }
            if self.execution_elapsed >= 0.25 - 0.000001 {
                self.execution_elapsed = 0.0;
                self.process_execution_window();
            }
            if self.tutorial.is_some_and(|t| !t.is_complete() && t.playing)
                && self.active.is_none()
                && self.event_queue.is_empty()
                && self.pending_choice.is_none()
            {
                if let Some(t) = &mut self.tutorial {
                    t.playing = false;
                    t.complete_action();
                }
                self.trace("tutorial.step_completed", json!({"tutorial":self.tutorial,"tutorial_finish_remaining":self.tutorial_finish_remaining}));
                break;
            }
        }
        if self.tutorial.is_some_and(|t| t.is_complete())
            || (self.tutorial.is_some() && self.battle_result != BattleResult::InProgress)
        {
            self.begin_tutorial_finish();
        }
        Ok(())
    }

    pub fn end_turn(&mut self, turn_id: u32) -> Result<(), CombatError> {
        self.checked_update(|battle| battle.apply_end_turn(turn_id))?
    }

    fn apply_end_turn(&mut self, turn_id: u32) -> Result<(), CombatError> {
        if let Some(b) = &mut self.duel {
            let before = self.diagnostics.as_ref().map(|_| b.snapshot());
            let result = b.end_turn(turn_id);
            if let Some(log) = &self.diagnostics {
                log.record(if result.is_ok(){"INFO"}else{"WARN"},if result.is_ok(){"combat.turn.accepted"}else{"combat.turn.rejected"},json!({"requested_turn":turn_id,"reason":result.as_ref().err(),"before":before,"after":b.snapshot()}));
            }
            return result;
        }
        let before = self.diagnostics.as_ref().map(|_| self.diagnostic_state());
        let result = self.end_turn_inner(turn_id);
        if let Some(log) = &self.diagnostics {
            log.record(if result.is_ok(){"INFO"}else{"WARN"},if result.is_ok(){"combat.turn.accepted"}else{"combat.turn.rejected"},json!({"requested_turn":turn_id,"reason":result.err(),"before":before,"after":self.diagnostic_state()}));
        }
        result
    }
    /// Whether a request for this turn would be accepted, without queuing it.
    pub fn can_end_turn(&self) -> bool {
        match &self.duel {
            Some(b) => b.can_end_turn(),
            None => self.validate_end_turn(self.turn).is_ok(),
        }
    }
    fn validate_end_turn(&self, turn_id: u32) -> Result<(), CombatError> {
        if self.choice_in_flight() || self.ultimate_active() || self.evolution_active() {
            return Err(CombatError::Busy);
        }
        if self
            .tutorial
            .is_some_and(|t| !t.end_turn_step() || t.playing)
        {
            return Err(CombatError::TutorialRestricted);
        }
        if self.battle_result != BattleResult::InProgress {
            return Err(CombatError::BattleFinished);
        }
        if self.phase() == CombatPhase::Enemy {
            return Err(CombatError::Busy);
        }
        if turn_id != self.turn {
            return Err(CombatError::InvalidTurn(turn_id));
        }
        if self.event_queue.contains(&QueuedEvent::EndTurn(turn_id)) {
            return Err(CombatError::InvalidTurn(turn_id));
        }
        Ok(())
    }
    fn end_turn_inner(&mut self, turn_id: u32) -> Result<(), CombatError> {
        self.validate_end_turn(turn_id)?;
        if let Some(t) = &mut self.tutorial
            && !t.is_complete()
        {
            t.playing = true;
        }
        self.event_queue.push_back(QueuedEvent::EndTurn(turn_id));
        Ok(())
    }

    fn process_execution_window(&mut self) {
        if self.active.is_some() || self.battle_result != BattleResult::InProgress {
            return;
        }
        if self.evolution.pending() && self.event_queue.is_empty() {
            self.evolution.begin_transform();
            self.events.push(CombatEvent::EvolutionStarted);
            self.trace("combat.evolution.started", json!({}));
            return;
        }
        if let Some(command) = self.event_queue.pop_front() {
            if matches!(command,QueuedEvent::EndTurn(turn) if turn!=self.turn) {
                return;
            }
            // An end request may have been submitted before its preceding cards
            // produced a counter-zero response. Close that old-turn resolution
            // first; otherwise its response leaks into the freshly drawn turn.
            if matches!(command, QueuedEvent::EndTurn(_))
                && self
                    .event_queue
                    .iter()
                    .any(|event| matches!(event, QueuedEvent::BossAction | QueuedEvent::Combo(_)))
            {
                self.event_queue.push_back(command);
                return;
            }
            self.action_serial += 1;
            let source = match command {
                QueuedEvent::Card(id) => ActionSource::Card(self.card_kind(id).unwrap()),
                QueuedEvent::Combo(id) => ActionSource::Combo(id),
                _ => ActionSource::Enemy(self.boss.next_move),
            };
            self.events.push(CombatEvent::ActionStarted {
                id: self.action_serial,
                source,
            });
            match command {
                QueuedEvent::EndTurn(turn) => {
                    if turn != self.turn {
                        return;
                    }
                    self.clear_combo();
                    self.ending_turn = true;
                    self.events
                        .push(CombatEvent::BossActed(self.boss.next_move));
                }
                QueuedEvent::Combo(id) => {
                    let before = self.ally;
                    if matches!(
                        id.definition().effect(self.stage),
                        ComboEffect::Attack { .. }
                    ) {
                        self.combo_modifier =
                            self.attack_bonus() - if self.ally.status.stun > 0 { 3 } else { 0 };
                        self.ally.status.hunt = self.ally.status.hunt.saturating_sub(1);
                        self.ally.status.radiance = self.ally.status.radiance.saturating_sub(1);
                        self.ally.status.stun = self.ally.status.stun.saturating_sub(1);
                    }
                    self.status_event(Target::Ally, before);
                    self.events.push(CombatEvent::ComboStarted(id, self.stage));
                }
                QueuedEvent::BossAction => self
                    .events
                    .push(CombatEvent::BossActed(self.boss.next_move)),
                QueuedEvent::Card(id) => {
                    if let Some(kind) = self.card_kind(id) {
                        self.events.push(CombatEvent::CardPlayed(kind));
                    }
                }
            }
            self.trace("combat.queue.begin", json!({"command":command}));
            self.active = Some(ActiveAction {
                boss_move: self.boss.next_move,
                command,
                age: 0.0,
                impacted: false,
                hits: 0,
            });
        }
    }

    fn resolve_card(&mut self, card_id: u64) {
        let Some(kind) = self.card_kind(card_id) else {
            return;
        };
        let ally_before = self.ally;
        let boss_before = self.boss;

        self.zones.hand.retain(|id| *id != card_id);
        self.ally.spirit -= kind.cost();
        self.zones.resolving.push(card_id);

        let effect = kind.effects_at(self.stage);
        match kind {
            CardKind::HiddenClaw => {
                self.damage_boss(self.card_base_damage(kind));
                self.ally.status.retain = self.ally.status.retain.saturating_add(effect.retain);
            }
            CardKind::CoiledResolve => {
                self.ally.guard += effect.shield;
                self.ally.status.retain = self.ally.status.retain.saturating_add(effect.retain);
            }
            CardKind::RedClaw => self.damage_boss(self.card_base_damage(kind)),
            CardKind::HornCharge => self.damage_boss(self.card_base_damage(kind)),
            CardKind::StoneRend => {
                self.damage_boss(self.card_base_damage(kind));
                self.boss.status.exposed = self.boss.status.exposed.saturating_add(effect.exposed);
            }
            CardKind::FiveTailSweep => {
                self.damage_boss(self.card_base_damage(kind));
                if self.stage == GrowthStage::Two && self.boss.health > 0 {
                    self.boss.status.stun = self.boss.status.stun.saturating_add(effect.weak);
                }
            }
            CardKind::TailGuard => self.ally.guard += effect.shield,
            CardKind::FiveTailWall => self.ally.guard += effect.shield,
            CardKind::WoundLick => {
                self.ally.health = (self.ally.health + effect.heal).min(self.ally.max_health)
            }
            CardKind::FierceClaw => {
                self.ally.status.hunt = self.ally.status.hunt.saturating_add(effect.hunt);
                self.ally.guard += effect.shield;
            }
            CardKind::StoneCry => {
                self.boss.status.stun = self.boss.status.stun.saturating_add(effect.weak)
            }
            CardKind::FindOpening => {
                self.boss.status.exposed = self.boss.status.exposed.saturating_add(effect.exposed);
                if !self.ally.status.no_draw {
                    for _ in 0..effect.scry {
                        if let Some(id) = self.take_draw_card() {
                            self.zones.revealed.push(id);
                        } else {
                            break;
                        }
                    }
                    if !self.zones.revealed.is_empty() {
                        self.open_choice(ChoiceKind::Scry, card_id, self.zones.revealed.clone());
                    }
                }
            }
            CardKind::TrailPounce => {
                self.damage_boss(effect.damage);
                self.draw_cards(effect.draw);
            }
            CardKind::Content(_) => unreachable!("configured cards use the content runtime"),
            CardKind::BurnThought => {
                self.open_choice(
                    ChoiceKind::ExhaustHand,
                    card_id,
                    self.exhaust_candidates(card_id),
                );
            }
            CardKind::ReadTheWind => {
                self.draw_cards(effect.draw);
                self.ally.status.no_draw = true;
            }
            CardKind::GatherEssence => {
                self.ally.spirit = self.ally.spirit.saturating_add(effect.energy);
                self.ally.status.exposed =
                    self.ally.status.exposed.saturating_add(effect.self_exposed);
            }
        }

        self.status_event(Target::Ally, ally_before);
        self.status_event(Target::Boss, boss_before);
        if self.pending_choice.is_none() {
            self.finish_card(card_id, kind);
        }
    }

    fn finish_card(&mut self, card_id: u64, kind: CardKind) {
        let submitted = self.submitted.remove(&card_id).unwrap_or(self.clock);
        self.zones.resolving.retain(|id| *id != card_id);
        if kind.exhausts() {
            self.zones.exhausted.push(card_id);
        } else {
            self.zones.discard_pile.push(card_id);
        }
        if self.battle_result != BattleResult::InProgress {
            return;
        }
        if let Some(combo) = self.combo.record(kind, submitted) {
            self.event_queue.push_front(QueuedEvent::Combo(combo));
        }
        self.global_tick += 1;
        self.trace("combat.tick", json!({"source":"card"}));
        if !self.boss_action_queued {
            self.boss.action_counter -= 1;
        }
        if self.boss.health > 0 && self.boss.action_counter <= 0 && !self.boss_action_queued {
            // This card's response precedes every later card, but follows its
            // associated combo reward when this card completed a recipe.
            let index = usize::from(matches!(
                self.event_queue.front(),
                Some(QueuedEvent::Combo(_))
            ));
            self.event_queue.insert(index, QueuedEvent::BossAction);
            self.boss_action_queued = true;
        }
    }

    fn resolve_boss_action(&mut self) {
        let ally_before = self.ally;
        let boss_before = self.boss;
        self.boss_action_queued = false;
        self.boss.guard = 0;
        match self.boss.next_move {
            BossMove::ScorchPounce => self.damage_ally(self.rules.damage(BossMove::ScorchPounce)),
            BossMove::DazzlingCry => {
                self.damage_ally(self.rules.damage(BossMove::DazzlingCry));
                if !self.ally.status.invulnerable {
                    self.ally.status.stun = self.ally.status.stun.saturating_add(2);
                }
            }
            BossMove::BorrowFusang => {
                self.boss.guard += self.rules.borrow_guard;
                self.boss.status.radiance = self.boss.status.radiance.saturating_add(1);
            }
            BossMove::ThreeLegFlurry => {
                self.damage_ally(self.rules.damage(BossMove::ThreeLegFlurry));
            }
            BossMove::Sunfire => {
                self.damage_ally(self.rules.damage(BossMove::Sunfire));
                self.boss.status.exposed = self.boss.status.exposed.saturating_add(2);
            }
            BossMove::FoldedWingRest => {}
        }
        self.status_event(Target::Ally, ally_before);
        self.status_event(Target::Boss, boss_before);
        if self.boss.next_move != BossMove::ThreeLegFlurry {
            self.finish_boss_action();
        }
    }

    fn finish_boss_action(&mut self) {
        let ally_before = self.ally;
        let boss_before = self.boss;
        let attacking = !matches!(
            self.boss.next_move,
            BossMove::BorrowFusang | BossMove::FoldedWingRest
        );
        if attacking {
            self.boss.status.radiance = self.boss.status.radiance.saturating_sub(1);
            self.boss.status.stun = self.boss.status.stun.saturating_sub(1);
        }
        if self.battle_result == BattleResult::InProgress {
            if let Some(phase) = self.boss.pending_phase.take() {
                self.boss.phase = phase;
                self.events.push(CombatEvent::PhaseChanged(phase));
                self.boss.next_move = match phase {
                    BossPhase::Nesting => BossMove::ScorchPounce,
                    BossPhase::BorrowingLight => BossMove::BorrowFusang,
                    BossPhase::ScorchingSun => BossMove::Sunfire,
                };
            } else {
                self.boss.next_move = next_move(self.boss.phase, self.boss.next_move);
            }
            self.boss.action_counter = next_action_counter(self.boss.phase, self.boss.next_move);
        }
        self.status_event(Target::Ally, ally_before);
        self.status_event(Target::Boss, boss_before);
    }

    fn clear_combo(&mut self) {
        self.combo.clear();
    }

    fn status_event<T: Into<CombatantSnapshot>>(&mut self, target: Target, before: T) {
        let before = before.into();
        let after: CombatantSnapshot = if target == Target::Ally {
            self.ally
        } else {
            self.boss.into()
        };
        if before.status != after.status || before.guard != after.guard {
            self.events.push(CombatEvent::StateChanged {
                target,
                before: before.status,
                after: after.status,
                guard_before: before.guard,
                guard_after: after.guard,
            });
        }
    }

    fn damage_boss(&mut self, base: i32) {
        let mut damage = base;
        if self.ally.status.radiance > 0 {
            damage += 2;
            self.ally.status.radiance -= 1;
        }
        if self.ally.status.hunt > 0 {
            damage += 3;
            self.ally.status.hunt -= 1;
        }
        if self.ally.status.stun > 0 {
            damage = (damage - 3).max(0);
            self.ally.status.stun -= 1;
        }
        self.damage_boss_raw(damage);
    }

    fn damage_boss_raw(&mut self, mut damage: i32) {
        if self.boss.status.exposed > 0 {
            damage += 3;
            self.boss.status.exposed -= 1;
        }
        let blocked = damage.min(self.boss.guard);
        self.boss.guard -= blocked;
        self.boss.health = (self.boss.health - damage + blocked).max(0);
        self.events.push(CombatEvent::Hit {
            target: Target::Boss,
            damage: damage - blocked,
            blocked,
        });
        self.update_boss_phase();
        self.check_result();
    }

    fn damage_ally(&mut self, base: i32) {
        if self.ally.status.invulnerable {
            self.events.push(CombatEvent::ProtectedHit);
            return;
        }
        let damage = attack_damage(
            base,
            if self.boss.status.radiance > 0 { 2 } else { 0 },
            self.boss.status.stun > 0,
            self.ally.status.exposed > 0,
        );
        let blocked = damage.min(self.ally.guard);
        let loss = damage - blocked;
        let evolves = self.rules.evolution
            && !self.evolution.used()
            && self.stage == GrowthStage::One
            && loss > 0
            && i64::from(self.ally.health - loss) * 10 < i64::from(self.ally.max_health);
        if evolves && loss >= self.ally.health {
            self.events.push(CombatEvent::ProtectedHit);
            self.trigger_evolution();
            return;
        }
        if self.ally.status.exposed > 0 {
            self.ally.status.exposed -= 1;
        }
        self.ally.guard -= blocked;
        self.ally.health = (self.ally.health - damage + blocked).max(0);
        self.events.push(CombatEvent::Hit {
            target: Target::Ally,
            damage: damage - blocked,
            blocked,
        });
        if evolves {
            self.trigger_evolution();
        }
        self.check_result();
    }

    pub fn evolution_active(&self) -> bool {
        if let Some(b) = &self.duel {
            return b.snapshot().evolving;
        }
        self.evolution.active()
    }

    fn trigger_evolution(&mut self) {
        self.evolution.trigger(self.turn);
        self.ally.health = (self.ally.health + self.ally.max_health / 2).min(self.ally.max_health);
        self.ally.status.invulnerable = true;
        self.clear_combo();
        self.submitted.clear();
        self.pending_choice = None;
        // Already caused enemy responses survive; old card/end requests do not.
        self.event_queue
            .retain(|e| matches!(e, QueuedEvent::BossAction));
        self.events.push(CombatEvent::EvolutionTriggered);
        self.trace("combat.evolution.triggered", json!({}));
    }

    fn complete_evolution(&mut self) {
        self.evolution.complete();
        self.stage = GrowthStage::Two;
        let offset = self.cards.iter().map(|c| c.id).max().unwrap_or(0);
        self.cards = starter_card_instances(&self.definitions);
        for card in &mut self.cards {
            card.id += offset;
        }
        self.zones = CardZonesSnapshot::default();
        self.zones.draw_pile = self.cards.iter().map(|c| c.id).collect();
        shuffle(&mut self.zones.draw_pile, &mut self.rng);
        self.ending_turn = false;
        self.finish_turn();
        self.events.push(CombatEvent::EvolutionCompleted);
        self.trace("combat.evolution.completed", json!({}));
    }

    fn update_boss_phase(&mut self) {
        let phase = if self.boss.health <= self.rules.phase_thresholds[1] {
            BossPhase::ScorchingSun
        } else if self.boss.health <= self.rules.phase_thresholds[0] {
            BossPhase::BorrowingLight
        } else {
            BossPhase::Nesting
        };
        if phase != self.boss.phase {
            self.boss.pending_phase = Some(phase);
        }
    }

    fn check_result(&mut self) {
        if self.boss.health <= 0 {
            self.battle_result = BattleResult::Victory;
            self.events
                .push(CombatEvent::Finished(BattleResult::Victory));
            self.clear_combo();
            self.event_queue.clear();
            self.zones.resolving.clear();
        } else if self.ally.health <= 0 {
            self.battle_result = BattleResult::Defeat;
            self.events
                .push(CombatEvent::Finished(BattleResult::Defeat));
            self.clear_combo();
            self.event_queue.clear();
            self.zones.resolving.clear();
        }
    }

    fn finish_turn(&mut self) {
        self.trace("combat.turn.begin", json!({"discarding":self.zones.hand}));
        let before = self.ally;
        if self.evolution.expire_protection(self.turn) {
            self.ally.status.invulnerable = false;
        }
        if self.ally.status.retain > 0 {
            self.ally.status.retain -= 1;
        } else {
            self.zones.discard_pile.append(&mut self.zones.hand);
        }
        self.ally.guard = 0;
        self.status_event(Target::Ally, before);
        self.ally.spirit = STARTING_SPIRIT;
        self.ally.status.no_draw = false;
        self.turn += 1;
        self.combo.reset_turn();
        self.events.push(CombatEvent::TurnStarted(self.turn));
        self.draw_cards(STARTING_HAND_SIZE);
        self.trace("combat.turn.started", json!({}));
    }

    fn take_draw_card(&mut self) -> Option<u64> {
        if self.zones.draw_pile.is_empty() && !self.zones.discard_pile.is_empty() {
            self.zones.draw_pile.append(&mut self.zones.discard_pile);
            shuffle(&mut self.zones.draw_pile, &mut self.rng);
        }
        self.zones.draw_pile.pop()
    }
    fn exhaust_candidates(&self, source: u64) -> Vec<u64> {
        self.zones
            .hand
            .iter()
            .copied()
            .filter(|id| {
                *id != source
                    && !self.event_queue.contains(&QueuedEvent::Card(*id))
                    && !self
                        .active
                        .is_some_and(|a| a.command == QueuedEvent::Card(*id))
            })
            .collect()
    }
    fn choice_in_flight(&self) -> bool {
        self.pending_choice.is_some() || self.active.is_some_and(|a|matches!(a.command,QueuedEvent::Card(id) if !a.impacted && self.card_kind(id).is_some_and(|k| matches!(k,CardKind::FindOpening|CardKind::BurnThought)))) || self.event_queue.iter().any(|e|matches!(e,QueuedEvent::Card(id) if self.card_kind(*id).is_some_and(|k| matches!(k,CardKind::FindOpening|CardKind::BurnThought))))
    }
    fn open_choice(&mut self, kind: ChoiceKind, source_card: u64, candidates: Vec<u64>) {
        self.clear_combo(); // selection helpers cannot be inserted into a live combo
        self.choice_serial += 1;
        self.pending_choice = Some(PendingChoice {
            id: self.choice_serial,
            kind,
            source_card,
            candidates,
        });
        self.trace(
            "combat.choice.opened",
            json!({"choice":self.pending_choice}),
        );
    }
    pub fn choose_card(&mut self, request: u64, selected: u64) -> Result<(), CombatError> {
        self.checked_update(|battle| battle.apply_choose_card(request, selected))?
    }

    fn apply_choose_card(&mut self, request: u64, selected: u64) -> Result<(), CombatError> {
        if let Some(b) = &mut self.duel {
            let before = self.diagnostics.as_ref().map(|_| b.snapshot());
            let result = b.choose(request, selected);
            if let Some(log) = &self.diagnostics {
                log.record(if result.is_ok(){"INFO"}else{"WARN"},"combat.choice.resolved",json!({"request":request,"selected":selected,"reason":result.as_ref().err(),"before":before,"after":b.snapshot()}));
            }
            return result;
        }
        let c = self
            .pending_choice
            .clone()
            .ok_or(CombatError::InvalidChoice)?;
        if c.id != request || !c.candidates.contains(&selected) {
            return Err(CombatError::InvalidChoice);
        }
        match c.kind {
            ChoiceKind::Scry => {
                self.zones.hand.push(selected);
                let mut bottom = self
                    .zones
                    .revealed
                    .iter()
                    .copied()
                    .filter(|id| *id != selected)
                    .rev()
                    .collect::<Vec<_>>();
                bottom.append(&mut self.zones.draw_pile);
                self.zones.draw_pile = bottom;
                self.zones.revealed.clear();
            }
            ChoiceKind::ExhaustHand => {
                self.zones.hand.retain(|id| *id != selected);
                self.zones.exhausted.push(selected);
                self.draw_cards(
                    self.card_kind(c.source_card)
                        .unwrap()
                        .effects_at(self.stage)
                        .draw,
                );
            }
        }
        self.pending_choice = None;
        self.finish_card(c.source_card, self.card_kind(c.source_card).unwrap());
        self.trace(
            "combat.choice.resolved",
            json!({"request":request,"selected":selected}),
        );
        Ok(())
    }

    fn draw_cards(&mut self, count: usize) {
        if self.ally.status.no_draw || self.battle_result != BattleResult::InProgress {
            return;
        }
        for _ in 0..count {
            if self.zones.hand.len() >= MAX_HAND_SIZE {
                break;
            }
            let Some(card_id) = self.take_draw_card() else {
                break;
            };
            self.zones.hand.push(card_id);
            self.trace(
                "combat.card.drawn",
                json!({"card_id":card_id,"kind":self.card_kind(card_id)}),
            );
        }
    }
}

fn next_action_counter(phase: BossPhase, move_kind: BossMove) -> i32 {
    match (phase, move_kind) {
        (BossPhase::Nesting, BossMove::ScorchPounce) => 3,
        (BossPhase::BorrowingLight, BossMove::ScorchPounce) => 2,
        (_, BossMove::DazzlingCry) => 3,
        (_, BossMove::BorrowFusang) => 3,
        (_, BossMove::ThreeLegFlurry) => 3,
        (_, BossMove::Sunfire) => 4,
        (_, BossMove::FoldedWingRest) => 3,
        _ => 3,
    }
}

fn next_move(phase: BossPhase, move_kind: BossMove) -> BossMove {
    match phase {
        BossPhase::Nesting => match move_kind {
            BossMove::ScorchPounce => BossMove::DazzlingCry,
            _ => BossMove::ScorchPounce,
        },
        BossPhase::BorrowingLight => match move_kind {
            BossMove::BorrowFusang => BossMove::ThreeLegFlurry,
            BossMove::ThreeLegFlurry => BossMove::ScorchPounce,
            _ => BossMove::BorrowFusang,
        },
        BossPhase::ScorchingSun => match move_kind {
            BossMove::Sunfire => BossMove::FoldedWingRest,
            BossMove::FoldedWingRest => BossMove::ThreeLegFlurry,
            _ => BossMove::Sunfire,
        },
    }
}

impl From<BossSnapshot> for CombatantSnapshot {
    fn from(b: BossSnapshot) -> Self {
        Self {
            health: b.health,
            max_health: b.max_health,
            spirit: 0,
            max_spirit: 0,
            guard: b.guard,
            status: b.status,
        }
    }
}
