//! Content-driven battle model. No engine objects or animation callbacks.
pub(crate) mod forecast;
use crate::battle_flow::*;
use crate::{
    cards::{SeededRng, shuffle},
    combat::{CardZonesSnapshot, CombatError, CombatantSnapshot, DamagePreview, StatusSnapshot},
    content::*,
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
};

#[derive(Clone, Debug, serde::Serialize)]
pub struct DuelSnapshot {
    pub stage: String,
    pub enemy_stage: String,
    pub ally: CombatantSnapshot,
    pub enemy: CombatantSnapshot,
    pub zones: CardZonesSnapshot,
    pub counter: i32,
    pub turn: u32,
    pub choice: Option<crate::combat::PendingChoice>,
    pub used_combos: Vec<String>,
    pub locked_combos: Vec<String>,
    pub intent: String,
    pub result: crate::combat::BattleResult,
    pub closing: Option<ClosingState>,
    pub evolution_used: bool,
    pub evolving: bool,
    pub evolution_remaining: f32,
}

#[derive(Hash, Clone, Debug)]
enum Request {
    Card(u64),
    Combo(usize),
    Enemy,
    EndTurn(u32),
}

#[derive(Clone)]
struct Active {
    request: Request,
    age: f32,
    duration: f32,
    effects: Vec<EffectCue>,
    cursor: usize,
    segments: Vec<(f32, usize)>,
    segment: usize,
    modifier: Option<i32>,
    enemy_preview: Option<DamagePreview>,
    animations: Vec<AnimationCue>,
    animation_cursor: usize,
}

impl Active {
    fn is_enemy(&self) -> bool {
        matches!(self.request, Request::Enemy | Request::EndTurn(_))
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub enum DuelEvent {
    Card(usize),
    Combo(usize),
    Enemy(usize),
    Animation {
        enemy: bool,
        clip: String,
    },
    Hit {
        enemy: bool,
        damage: i32,
        blocked: i32,
    },
    Protected,
    Turn(u32),
    EvolutionTriggered,
    EvolutionStarted,
    EvolutionCompleted,
    Closing(crate::battle_flow::ClosingPhase),
    State {
        enemy: bool,
        before: CombatantSnapshot,
        after: CombatantSnapshot,
    },
}

#[derive(Clone)]
pub struct DuelCombat {
    pub catalog: Arc<ContentCatalog>,
    encounter: EncounterDefinition,
    stage: String,
    ally: CombatantSnapshot,
    enemy: CombatantSnapshot,
    cards: BTreeMap<u64, usize>,
    zones: CardZonesSnapshot,
    rng: SeededRng,
    serial: u64,
    queue: VecDeque<Request>,
    counter: i32,
    turn: u32,
    choice: Option<crate::combat::PendingChoice>,
    choice_serial: u64,
    resolving_card: Option<(u64, usize)>,
    combo_stack: Vec<String>,
    used_combos: BTreeSet<String>,
    locked_combos: BTreeSet<String>,
    last_combo_time: Option<f64>,
    clock: f64,
    submissions: BTreeMap<u64, f64>,
    combo_modifier: Option<i32>,
    active: Option<Active>,
    intent: usize,
    last_intent: Option<usize>,
    since_ultimate: u32,
    enemy_queued: bool,
    acting_enemy: bool,
    result: crate::combat::BattleResult,
    events: Vec<DuelEvent>,
    tick: u64,
    closing: Option<ClosingState>,
    outcome: Option<BattleOutcome>,
    evolution_used: bool,
    evolution_pending: bool,
    evolution_remaining: f32,
    protected_until: Option<u32>,
}

impl DuelCombat {
    pub fn new(
        catalog: Arc<ContentCatalog>,
        encounter: &str,
        seed: u64,
    ) -> Result<Self, ContentError> {
        catalog.validate()?;
        let e = catalog
            .encounter(encounter)
            .ok_or_else(|| ContentError(format!("missing encounter {encounter}")))?
            .clone();
        let a = catalog.stage(&e.ally_stage).unwrap().attributes.clone();
        let unit = |health, energy| CombatantSnapshot {
            health,
            max_health: health,
            spirit: energy,
            max_spirit: energy,
            guard: 0,
            status: StatusSnapshot::default(),
        };
        let mut b = Self {
            stage: e.ally_stage.clone(),
            ally: unit(a.health, a.energy),
            enemy: unit(e.enemy_health, 0),
            encounter: e,
            catalog,
            cards: BTreeMap::new(),
            zones: Default::default(),
            rng: SeededRng::new(seed),
            serial: 0,
            queue: VecDeque::new(),
            counter: 3,
            turn: 1,
            choice: None,
            choice_serial: 0,
            resolving_card: None,
            combo_stack: Vec::new(),
            used_combos: BTreeSet::new(),
            locked_combos: BTreeSet::new(),
            last_combo_time: None,
            clock: 0.,
            submissions: BTreeMap::new(),
            combo_modifier: None,
            active: None,
            intent: 0,
            last_intent: None,
            since_ultimate: 2,
            enemy_queued: false,
            acting_enemy: false,
            result: crate::combat::BattleResult::InProgress,
            events: Vec::new(),
            tick: 0,
            closing: None,
            outcome: None,
            evolution_used: false,
            evolution_pending: false,
            evolution_remaining: 0.,
            protected_until: None,
        };
        b.rebuild();
        b.draw(a.draw);
        b.pick_enemy();
        Ok(b)
    }
    fn rebuild(&mut self) {
        self.cards.clear();
        self.zones = Default::default();
        for entry in &self.catalog.stage(&self.stage).unwrap().deck {
            let index = self
                .catalog
                .cards
                .iter()
                .position(|c| c.id == entry.card)
                .unwrap();
            for _ in 0..entry.copies {
                self.serial += 1;
                self.cards.insert(self.serial, index);
                self.zones.draw_pile.push(self.serial);
            }
        }
        shuffle(&mut self.zones.draw_pile, &mut self.rng);
    }
    pub fn stage(&self) -> &StageDefinition {
        self.catalog.stage(&self.stage).unwrap()
    }
    pub fn card(&self, id: u64) -> Option<&CardDefinition> {
        self.cards.get(&id).map(|i| &self.catalog.cards[*i])
    }
    pub fn card_index(&self, id: u64) -> Option<usize> {
        self.cards.get(&id).copied()
    }
    pub fn snapshot(&self) -> DuelSnapshot {
        DuelSnapshot {
            stage: self.stage.clone(),
            enemy_stage: self.encounter.enemy_stage.clone(),
            ally: self.ally,
            enemy: self.enemy,
            zones: self.zones.clone(),
            counter: self.counter,
            turn: self.turn,
            choice: self.choice.clone(),
            used_combos: self.used_combos.iter().cloned().collect(),
            locked_combos: self.locked_combos.iter().cloned().collect(),
            intent: self.catalog.actions[self.intent].id.clone(),
            result: self.result,
            closing: self.closing.clone(),
            evolution_used: self.evolution_used,
            evolving: self.evolution_pending || self.evolution_remaining > 0.,
            evolution_remaining: self.evolution_remaining,
        }
    }
    pub fn reserved(&self) -> Vec<u64> {
        self.queue
            .iter()
            .filter_map(|r| match r {
                Request::Card(id) => Some(*id),
                _ => None,
            })
            .collect()
    }
    pub fn available_energy(&self) -> u8 {
        self.ally.spirit.saturating_sub(
            self.reserved()
                .iter()
                .filter_map(|id| self.card(*id))
                .map(|c| c.cost)
                .sum(),
        )
    }
    pub fn can_play(&self, id: u64) -> bool {
        self.validate_play(id).is_ok()
    }
    fn validate_play(&self, id: u64) -> Result<(), CombatError> {
        if self.input_locked() {
            return Err(CombatError::Busy);
        }
        let reserved = self.reserved();
        if !self.zones.hand.contains(&id) || reserved.contains(&id) {
            return Err(CombatError::CardNotInHand(id));
        }
        let card = self.card(id).ok_or(CombatError::CardNotInHand(id))?;
        if card.cost > self.available_energy() {
            return Err(CombatError::InsufficientSpirit);
        }
        if card.effects.contains(&Effect::ExhaustChoice)
            && !self
                .zones
                .hand
                .iter()
                .any(|v| *v != id && !reserved.contains(v))
        {
            return Err(CombatError::NoChoiceTarget);
        }
        Ok(())
    }
    pub fn submit(&mut self, id: u64) -> Result<(), CombatError> {
        self.validate_play(id)?;
        self.submissions.insert(id, self.clock);
        self.queue.push_back(Request::Card(id));
        Ok(())
    }
    pub fn regression_scene(&self) -> Option<&str> {
        self.encounter.regression_scene.as_deref()
    }
    pub fn finale_action(&self) -> Option<&ActionDefinition> {
        self.encounter
            .finale_action
            .as_ref()
            .and_then(|id| self.catalog.action(id))
    }
    pub fn outcome(&self) -> Option<&BattleOutcome> {
        self.outcome.as_ref()
    }
    pub fn participants(&self) -> [ParticipantIdentity; 2] {
        [
            ParticipantIdentity {
                creature: self.stage().owner.clone(),
                stage: self.stage.clone(),
                controller: ControlMode::PlayerCards,
                side: BattleSide::Ally,
            },
            ParticipantIdentity {
                creature: self
                    .catalog
                    .stage(&self.encounter.enemy_stage)
                    .unwrap()
                    .owner
                    .clone(),
                stage: self.encounter.enemy_stage.clone(),
                controller: ControlMode::EnemyPolicy,
                side: BattleSide::Enemy,
            },
        ]
    }
    pub fn escape_policy(&self, side: BattleSide) -> EscapePolicy {
        let allowed = match side {
            BattleSide::Ally => self.encounter.ally_escape,
            BattleSide::Enemy => self.encounter.enemy_escape,
        };
        if !allowed {
            EscapePolicy::Forbidden
        } else {
            self.encounter
                .escape_probability
                .map(EscapePolicy::Probability)
                .unwrap_or(EscapePolicy::Undesigned)
        }
    }
    pub(crate) fn pending_events(&self) -> &[DuelEvent] {
        &self.events
    }
    pub fn result(&self) -> crate::combat::BattleResult {
        self.result
    }
    pub fn events(&mut self) -> Vec<DuelEvent> {
        std::mem::take(&mut self.events)
    }
    pub fn pending_count(&self) -> usize {
        self.queue.len() + usize::from(self.active.is_some())
    }
    pub fn global_tick(&self) -> u64 {
        self.tick
    }
    pub fn ultimate_active(&self) -> bool {
        self.active.as_ref().is_some_and(|a| match a.request {
            Request::Combo(i) => self.catalog.combos[i].ultimate,
            _ => false,
        })
    }
    fn enemy_acting(&self) -> bool {
        self.active.as_ref().is_some_and(Active::is_enemy)
    }
    pub fn input_locked(&self) -> bool {
        self.result != crate::combat::BattleResult::InProgress
            || self.closing.is_some()
            || self.evolution_pending
            || self.evolution_remaining > 0.
            || self.ultimate_active()
            || self.enemy_acting()
            || self.queue.iter().any(|r| matches!(r, Request::EndTurn(_)))
            || self.choice_in_flight()
    }
    pub(crate) fn choice_in_flight(&self) -> bool {
        let requires_choice = |e: &Effect| matches!(e, Effect::Scry { .. } | Effect::ExhaustChoice);
        self.choice.is_some()
            || self.active.as_ref().is_some_and(|a| {
                a.effects[a.cursor..]
                    .iter()
                    .any(|cue| requires_choice(&cue.effect))
            })
            || self.queue.iter().any(|r| match r {
                Request::Card(id) => self
                    .card(*id)
                    .is_some_and(|c| c.effects.iter().any(requires_choice)),
                _ => false,
            })
    }
    pub fn can_end_turn(&self) -> bool {
        !self.input_locked()
    }
    pub fn end_turn(&mut self, turn: u32) -> Result<(), CombatError> {
        if !self.can_end_turn() {
            return Err(CombatError::Busy);
        }
        if turn != self.turn {
            return Err(CombatError::InvalidTurn(turn));
        }
        self.queue.push_back(Request::EndTurn(turn));
        Ok(())
    }
    pub fn advance(&mut self, delta: f32) -> Result<(), CombatError> {
        if !delta.is_finite() || delta < 0. {
            return Err(CombatError::InvalidDelta);
        }
        let mut remaining = delta;
        while remaining > 0.000001 && self.result == crate::combat::BattleResult::InProgress {
            let dt = remaining.min(0.025);
            remaining -= dt;
            if self.closing.is_some() {
                self.advance_closing(dt);
                continue;
            }
            if self.evolution_remaining > 0. {
                self.evolution_remaining = (self.evolution_remaining - dt).max(0.);
                if self.evolution_remaining <= 0.000001 {
                    self.complete_evolution();
                }
                continue;
            }
            if self.evolution_pending && self.active.is_none() && self.queue.is_empty() {
                self.evolution_pending = false;
                self.evolution_remaining = 1.8;
                self.events.push(DuelEvent::EvolutionStarted);
                continue;
            }
            if self.choice.is_some() {
                continue;
            }
            if self.active.is_none() {
                self.begin_next();
            }
            // Count submission time, excluding only forced playback. Inspecting
            // a pile, settings or F1 never pauses the model's combo clock.
            if !self.enemy_acting() && !self.ultimate_active() {
                self.clock += f64::from(dt);
            }
            if self
                .last_combo_time
                .is_some_and(|t| self.clock - t > 4.000001)
                && !self.submissions.values().any(|t| {
                    self.last_combo_time
                        .is_some_and(|last| *t - last <= 4.000001)
                })
            {
                self.combo_stack.clear();
                self.last_combo_time = None;
            }
            let Some(mut action) = self.active.take() else {
                continue;
            };
            action.age += dt;
            self.acting_enemy = action.is_enemy();
            while action.animation_cursor < action.animations.len()
                && action.animations[action.animation_cursor].at <= action.age + 0.000001
            {
                self.events.push(DuelEvent::Animation {
                    enemy: self.acting_enemy,
                    clip: action.animations[action.animation_cursor].clip.clone(),
                });
                action.animation_cursor += 1;
            }
            while action.segment < action.segments.len()
                && action.segments[action.segment].0 <= action.age + 0.000001
            {
                let (_, index) = action.segments[action.segment];
                let component = self.catalog.actions[index].clone();
                action.modifier = None;
                if component
                    .effects
                    .iter()
                    .any(|e| matches!(e.effect, Effect::Damage { .. }))
                {
                    action.modifier = Some(self.consume_enemy_modifier());
                }
                self.events.push(DuelEvent::Enemy(index));
                action.segment += 1;
            }
            while action.cursor < action.effects.len()
                && action.effects[action.cursor].at <= action.age + 0.000001
            {
                let effect = action.effects[action.cursor].effect.clone();
                action.cursor += 1;
                self.combo_modifier = action.modifier;
                if matches!(action.request, Request::Card(_)) {
                    let (id, offset) = self.resolving_card.unwrap();
                    self.resolving_card = Some((id, offset + 1));
                    if self.choice_effect(id, &effect) {
                        break;
                    }
                }
                self.effect(&effect);
                if self.result != crate::combat::BattleResult::InProgress || self.closing.is_some()
                {
                    break;
                }
            }
            self.combo_modifier = None;
            self.acting_enemy = false;
            if self.closing.is_some() {
                self.cleanup_requests();
                continue;
            }
            if self.result != crate::combat::BattleResult::InProgress {
                self.cleanup_requests();
                break;
            }
            if action.age + 0.000001 >= action.duration && self.choice.is_none() {
                self.complete_action(action.request);
            } else {
                self.active = Some(action);
            }
        }
        Ok(())
    }
    fn begin_next(&mut self) {
        let Some(request) = self.queue.pop_front() else {
            return;
        };
        let mut action = Active {
            request: request.clone(),
            age: 0.,
            duration: 0.6,
            effects: Vec::new(),
            cursor: 0,
            segments: Vec::new(),
            segment: 0,
            modifier: None,
            enemy_preview: None,
            animations: Vec::new(),
            animation_cursor: 0,
        };
        match request {
            Request::Card(id) => {
                let card = self.card(id).unwrap().clone();
                self.ally.spirit -= card.cost;
                self.zones.hand.retain(|v| *v != id);
                self.zones.resolving.push(id);
                self.resolving_card = Some((id, 0));
                self.events
                    .push(DuelEvent::Card(self.card_index(id).unwrap()));
                let mut at = 0.2;
                for effect in card.effects {
                    match effect {
                        Effect::Damage {
                            amount,
                            hits,
                            exposed_bonus,
                            weak_bonus,
                        } => {
                            let bonus = if self.enemy.status.exposed > 0 {
                                exposed_bonus
                            } else {
                                0
                            } + if self.enemy.status.stun > 0 {
                                weak_bonus
                            } else {
                                0
                            };
                            for _ in 0..hits {
                                action.effects.push(EffectCue {
                                    at,
                                    effect: Effect::Damage {
                                        amount: amount + bonus,
                                        hits: 1,
                                        exposed_bonus: 0,
                                        weak_bonus: 0,
                                    },
                                });
                                at += 0.12;
                            }
                        }
                        _ => action.effects.push(EffectCue { at, effect }),
                    }
                }
                action.duration = action.duration.max(at + 0.15);
                if action
                    .effects
                    .iter()
                    .any(|c| matches!(c.effect, Effect::Damage { .. }))
                {
                    action.modifier = Some(self.consume_attack_modifier());
                }
            }
            Request::Combo(index) => {
                let recipe = self.catalog.combos[index].clone();
                action.duration = recipe.duration;
                action.effects = recipe.effects;
                action.animations = recipe.animations;
                if action
                    .effects
                    .iter()
                    .any(|c| matches!(c.effect, Effect::Damage { .. }))
                {
                    action.modifier = Some(self.consume_attack_modifier());
                }
                self.events.push(DuelEvent::Combo(index));
            }
            Request::Enemy | Request::EndTurn(_) => {
                if matches!(request,Request::EndTurn(turn) if turn!=self.turn) {
                    return;
                }
                // Freeze the whole move before the first segment spends any charges.
                action.enemy_preview = Some(self.enemy_preview());
                self.enemy.guard = 0;
                if matches!(request, Request::EndTurn(_)) {
                    self.combo_stack.clear();
                    self.last_combo_time = None;
                }
                let chosen = self.catalog.actions[self.intent].clone();
                let components = if chosen.components.is_empty() {
                    vec![chosen.id.clone()]
                } else {
                    chosen.components.clone()
                };
                let mut at = 0.;
                for component in components {
                    let index = self
                        .catalog
                        .actions
                        .iter()
                        .position(|a| a.id == component)
                        .unwrap();
                    let definition = &self.catalog.actions[index];
                    action.segments.push((at, index));
                    action
                        .effects
                        .extend(definition.effects.iter().cloned().map(|mut c| {
                            c.at += at;
                            c
                        }));
                    action
                        .animations
                        .extend(definition.animations.iter().cloned().map(|mut cue| {
                            cue.at += at;
                            cue
                        }));
                    at += definition.duration;
                }
                action.duration = at;
                if !chosen.components.is_empty() {
                    self.events.push(DuelEvent::Enemy(self.intent));
                }
            }
        }
        self.active = Some(action);
    }
    fn complete_action(&mut self, request: Request) {
        match request {
            Request::Card(id) => self.finish_card(id),
            Request::Combo(_) => {}
            Request::Enemy | Request::EndTurn(_) => {
                self.enemy_queued = false;
                self.select_enemy();
                if matches!(request, Request::EndTurn(_)) && !self.evolution_pending {
                    if self.protected_until.is_some_and(|t| self.turn >= t) {
                        self.ally.status.invulnerable = false;
                        self.protected_until = None;
                    }
                    self.finish_turn();
                }
            }
        }
    }
    fn finish_turn(&mut self) {
        if self.ally.status.retain > 0 {
            self.ally.status.retain -= 1;
        } else {
            self.zones.discard_pile.append(&mut self.zones.hand);
        }
        self.ally.guard = 0;
        self.ally.status.no_draw = false;
        self.ally.spirit = self.stage().attributes.energy;
        self.used_combos.clear();
        self.combo_stack.clear();
        self.last_combo_time = None;
        self.turn += 1;
        self.draw(self.stage().attributes.draw);
        self.events.push(DuelEvent::Turn(self.turn));
    }
    fn select_enemy(&mut self) {
        if self.catalog.actions[self.intent].ultimate {
            self.since_ultimate = 0;
        } else {
            self.since_ultimate += 1;
        }
        self.last_intent = Some(self.intent);
        self.pick_enemy();
    }
    fn pick_enemy(&mut self) {
        let ids = &self
            .catalog
            .stage(&self.encounter.enemy_stage)
            .unwrap()
            .actions;
        let candidates: Vec<_> = self
            .catalog
            .actions
            .iter()
            .enumerate()
            .filter(|(i, a)| {
                ids.contains(&a.id)
                    && Some(*i) != self.last_intent
                    && (!a.ultimate || self.since_ultimate >= 2)
            })
            .map(|(i, a)| {
                let mut weight = a.weight.max(1);
                if a.support {
                    if self.enemy.guard == 0 {
                        weight += 2;
                    }
                    if self.enemy.status.radiance == 0 {
                        weight += 1;
                    }
                }
                if a.ultimate && self.enemy.health * 2 < self.enemy.max_health {
                    weight += 2;
                }
                (i, weight)
            })
            .collect();
        let total: u32 = candidates.iter().map(|v| v.1).sum();
        if total > 0 {
            let mut roll = self.rng.range(total as usize) as u32;
            for (i, weight) in candidates {
                if roll < weight {
                    self.intent = i;
                    break;
                }
                roll -= weight;
            }
        }
        self.counter = self.catalog.actions[self.intent].counter;
    }
    fn consume_enemy_modifier(&mut self) -> i32 {
        let s = &mut self.enemy.status;
        let value = (if s.radiance > 0 { 2 } else { 0 }) + (if s.hunt > 0 { 3 } else { 0 })
            - (if s.stun > 0 { 3 } else { 0 });
        s.radiance = s.radiance.saturating_sub(1);
        s.hunt = s.hunt.saturating_sub(1);
        s.stun = s.stun.saturating_sub(1);
        value
    }
    fn choice_effect(&mut self, id: u64, effect: &Effect) -> bool {
        match effect {
            Effect::Scry { count } if !self.ally.status.no_draw => {
                for _ in 0..*count {
                    if let Some(next) = self.take_draw() {
                        self.zones.revealed.push(next);
                    } else {
                        break;
                    }
                }
                if !self.zones.revealed.is_empty() {
                    self.open_choice(
                        crate::combat::ChoiceKind::Scry,
                        id,
                        self.zones.revealed.clone(),
                    );
                    return true;
                }
            }
            Effect::ExhaustChoice => {
                let reserved = self.reserved();
                let candidates = self
                    .zones
                    .hand
                    .iter()
                    .copied()
                    .filter(|v| !reserved.contains(v))
                    .collect();
                self.open_choice(crate::combat::ChoiceKind::ExhaustHand, id, candidates);
                return true;
            }
            _ => {}
        }
        false
    }
    fn cleanup_requests(&mut self) {
        self.active = None;
        self.queue.clear();
        self.submissions.clear();
        self.resolving_card = None;
        self.choice = None;
        self.enemy_queued = false;
        for id in std::mem::take(&mut self.zones.resolving) {
            if self.card(id).is_some_and(|card| card.exhaust) {
                self.zones.exhausted.push(id);
            } else {
                self.zones.discard_pile.push(id);
            }
        }
        self.zones
            .draw_pile
            .extend(self.zones.revealed.drain(..).rev());
    }
    fn finish_card(&mut self, id: u64) {
        let card = self.card(id).unwrap().clone();
        self.resolving_card = None;
        self.zones.resolving.retain(|v| *v != id);
        if card.exhaust {
            self.zones.exhausted.push(id);
        } else {
            self.zones.discard_pile.push(id);
        }
        self.counter -= 1;
        self.tick += 1;
        if self.counter <= 0 && !self.enemy_queued {
            self.enemy_queued = true;
            self.queue.push_front(Request::Enemy);
        }
        let submitted = self.submissions.remove(&id).unwrap_or(self.clock);
        self.record_combo(&card.id, submitted);
    }
    pub fn set_recipe_unlocked(&mut self, id: &str, unlocked: bool) -> bool {
        if !self.stage().combos.iter().any(|key| key == id) {
            return false;
        }
        let changed = if unlocked {
            self.locked_combos.remove(id)
        } else {
            self.locked_combos.insert(id.into())
        };
        if changed {
            self.combo_stack.clear();
            self.last_combo_time = None;
        }
        true
    }
    fn record_combo(&mut self, card: &str, submitted: f64) {
        if self
            .last_combo_time
            .is_some_and(|t| submitted - t > 4.000001)
        {
            self.combo_stack.clear();
        }
        self.combo_stack.push(card.into());
        let eligible: Vec<_> = self
            .stage()
            .combos
            .iter()
            .filter_map(|id| self.catalog.combo(id))
            .filter(|c| {
                !self.used_combos.contains(&c.id)
                    && !self.locked_combos.contains(&c.id)
                    && c.sequence.starts_with(&self.combo_stack)
            })
            .collect();
        if let Some(done) = eligible
            .iter()
            .find(|c| c.sequence.len() == self.combo_stack.len())
        {
            let id = done.id.clone();
            let index = self.catalog.combos.iter().position(|c| c.id == id).unwrap();
            self.used_combos.insert(id);
            self.queue.push_front(Request::Combo(index));
            self.combo_stack.clear();
            self.last_combo_time = None;
        } else if eligible.is_empty() {
            self.combo_stack.clear();
            self.last_combo_time = None;
        } else {
            self.last_combo_time = Some(submitted);
        }
    }
    fn consume_attack_modifier(&mut self) -> i32 {
        let modifier = (if self.ally.status.hunt > 0 { 3 } else { 0 })
            + (if self.ally.status.radiance > 0 { 2 } else { 0 })
            - (if self.ally.status.stun > 0 { 3 } else { 0 });
        self.ally.status.hunt = self.ally.status.hunt.saturating_sub(1);
        self.ally.status.radiance = self.ally.status.radiance.saturating_sub(1);
        self.ally.status.stun = self.ally.status.stun.saturating_sub(1);
        modifier
    }
    fn open_choice(
        &mut self,
        kind: crate::combat::ChoiceKind,
        source_card: u64,
        candidates: Vec<u64>,
    ) {
        self.combo_stack.clear();
        self.last_combo_time = None;
        self.choice_serial += 1;
        self.choice = Some(crate::combat::PendingChoice {
            id: self.choice_serial,
            kind,
            source_card,
            candidates,
        });
    }
    pub fn choose(&mut self, request: u64, card: u64) -> Result<(), CombatError> {
        let choice = self
            .choice
            .as_ref()
            .filter(|c| c.id == request && c.candidates.contains(&card))
            .ok_or(CombatError::InvalidChoice)?
            .clone();
        match choice.kind {
            crate::combat::ChoiceKind::ExhaustHand => {
                self.zones.hand.retain(|v| *v != card);
                self.zones.exhausted.push(card);
            }
            crate::combat::ChoiceKind::Scry => {
                let full = self.zones.hand.len() >= self.stage().attributes.hand_limit;
                let revealed = std::mem::take(&mut self.zones.revealed);
                let others: Vec<_> = revealed
                    .into_iter()
                    .filter(|v| full || *v != card)
                    .collect();
                if !full {
                    self.zones.hand.push(card);
                }
                self.zones.draw_pile.splice(0..0, others.into_iter().rev());
            }
        }
        self.choice = None;
        Ok(())
    }
    fn take_draw(&mut self) -> Option<u64> {
        if self.zones.draw_pile.is_empty() {
            self.zones.draw_pile.append(&mut self.zones.discard_pile);
            shuffle(&mut self.zones.draw_pile, &mut self.rng);
        }
        self.zones.draw_pile.pop()
    }
    fn effect(&mut self, e: &Effect) {
        let source_before = if self.acting_enemy {
            self.enemy
        } else {
            self.ally
        };
        let target_before = if self.acting_enemy {
            self.ally
        } else {
            self.enemy
        };
        match e {
            Effect::Damage {
                amount,
                hits,
                exposed_bonus,
                weak_bonus,
            } => {
                let modifier = self.combo_modifier.unwrap_or_else(|| {
                    if self.acting_enemy {
                        self.consume_enemy_modifier()
                    } else {
                        self.consume_attack_modifier()
                    }
                });
                let target = if self.acting_enemy {
                    &self.ally
                } else {
                    &self.enemy
                };
                let base = *amount
                    + (if target.status.exposed > 0 {
                        *exposed_bonus
                    } else {
                        0
                    })
                    + (if target.status.stun > 0 {
                        *weak_bonus
                    } else {
                        0
                    });
                for _ in 0..*hits {
                    let target = if self.acting_enemy {
                        &self.ally
                    } else {
                        &self.enemy
                    };
                    if target.health <= 0 {
                        break;
                    }
                    if target.status.invulnerable {
                        self.events.push(DuelEvent::Protected);
                        continue;
                    }
                    let damage =
                        (base + modifier).max(0) + if target.status.exposed > 0 { 3 } else { 0 };
                    let blocked = damage.min(target.guard);
                    let loss = damage - blocked;
                    let evolves = self.acting_enemy
                        && self.encounter.evolution
                        && !self.evolution_used
                        && self.stage().next.is_some()
                        && loss > 0
                        && i64::from(self.ally.health - loss) * 10
                            < i64::from(self.ally.max_health);
                    if evolves && loss >= self.ally.health {
                        self.events.push(DuelEvent::Protected);
                        self.trigger_evolution();
                        continue;
                    }
                    let target = if self.acting_enemy {
                        &mut self.ally
                    } else {
                        &mut self.enemy
                    };
                    target.status.exposed = target.status.exposed.saturating_sub(1);
                    target.guard -= blocked;
                    target.health = (target.health - loss).max(0);
                    self.events.push(DuelEvent::Hit {
                        enemy: !self.acting_enemy,
                        damage: loss,
                        blocked,
                    });
                    if evolves {
                        self.trigger_evolution();
                    }
                    if !self.acting_enemy
                        && self.encounter.finale
                        && i64::from(self.enemy.health) * 20 <= i64::from(self.enemy.max_health)
                    {
                        self.begin_closing(true);
                        break;
                    }
                    if self.enemy.health == 0 {
                        self.finish_ordinary(OutcomeReason::EnemyDefeated);
                    } else if self.ally.health == 0 {
                        if self.encounter.finale {
                            self.begin_closing(false);
                        } else {
                            self.finish_ordinary(OutcomeReason::AllyDefeated);
                        }
                        break;
                    }
                }
            }
            Effect::Shield { amount } => {
                if self.acting_enemy {
                    self.enemy.guard += amount;
                } else {
                    self.ally.guard += amount;
                }
            }
            Effect::Heal { amount } => {
                let u = if self.acting_enemy {
                    &mut self.enemy
                } else {
                    &mut self.ally
                };
                u.health = (u.health + amount).min(u.max_health);
            }
            Effect::Energy { amount } => {
                let u = if self.acting_enemy {
                    &mut self.enemy
                } else {
                    &mut self.ally
                };
                u.spirit = u.spirit.saturating_add(*amount);
            }
            Effect::Status {
                target,
                status,
                amount,
            } => {
                let to_enemy = if self.acting_enemy {
                    *target == EffectTarget::Own
                } else {
                    *target == EffectTarget::Enemy
                };
                let u = if to_enemy {
                    &mut self.enemy
                } else {
                    &mut self.ally
                };
                if u.health > 0 && (!u.status.invulnerable || *target == EffectTarget::Own) {
                    apply_status(&mut u.status, *status, *amount);
                }
            }
            Effect::Draw { count } => self.draw(*count),
            Effect::Scry { .. } | Effect::ExhaustChoice => {}
        }
        let source_after = if self.acting_enemy {
            self.enemy
        } else {
            self.ally
        };
        let target_after = if self.acting_enemy {
            self.ally
        } else {
            self.enemy
        };
        if source_before != source_after {
            self.events.push(DuelEvent::State {
                enemy: self.acting_enemy,
                before: source_before,
                after: source_after,
            });
        }
        if target_before != target_after {
            self.events.push(DuelEvent::State {
                enemy: !self.acting_enemy,
                before: target_before,
                after: target_after,
            });
        }
    }
    pub fn phase(&self) -> crate::combat::CombatPhase {
        use crate::combat::CombatPhase;
        if self.result != crate::combat::BattleResult::InProgress || self.closing.is_some() {
            CombatPhase::Finished
        } else if self.evolution_pending || self.evolution_remaining > 0. {
            CombatPhase::Evolving
        } else if self.enemy_acting() {
            CombatPhase::Enemy
        } else if self.choice.is_some() {
            CombatPhase::Selecting
        } else if self.active.is_some() {
            CombatPhase::Resolving
        } else {
            CombatPhase::Player
        }
    }
    fn finish_ordinary(&mut self, reason: OutcomeReason) {
        self.result = match reason {
            OutcomeReason::EnemyDefeated | OutcomeReason::EnemyEscaped => {
                crate::combat::BattleResult::Victory
            }
            OutcomeReason::AllyDefeated | OutcomeReason::AllyEscaped => {
                crate::combat::BattleResult::Defeat
            }
        };
        self.outcome = Some(BattleOutcome {
            reason,
            branch: None,
            changes: Vec::new(),
            run_finished: false,
        });
        self.cleanup_requests();
    }
    pub fn card_preview(&self, card: &CardDefinition) -> Vec<i32> {
        let mut exposed = self.enemy.status.exposed;
        let modifier = (if self.ally.status.hunt > 0 { 3 } else { 0 })
            + (if self.ally.status.radiance > 0 { 2 } else { 0 })
            - (if self.ally.status.stun > 0 { 3 } else { 0 });
        let mut hits = Vec::new();
        for e in &card.effects {
            if let Effect::Damage {
                amount,
                hits: count,
                exposed_bonus,
                weak_bonus,
            } = e
            {
                let base = *amount
                    + (if exposed > 0 { *exposed_bonus } else { 0 })
                    + (if self.enemy.status.stun > 0 {
                        *weak_bonus
                    } else {
                        0
                    });
                for _ in 0..*count {
                    hits.push((base + modifier).max(0) + if exposed > 0 { 3 } else { 0 });
                    exposed = exposed.saturating_sub(1);
                }
            }
        }
        hits
    }
    pub fn enemy_preview(&self) -> DamagePreview {
        if let Some(preview) = self.active.as_ref().and_then(|a| a.enemy_preview.as_ref()) {
            return preview.clone();
        }
        let mut copy = self.clone();
        copy.events.clear();
        copy.encounter.evolution = false;
        copy.encounter.finale = false;
        // Preview every telegraphed hit even when the real unit would die early.
        copy.ally.health = i32::MAX / 4;
        copy.ally.max_health = i32::MAX / 4;
        let action = copy.catalog.actions[copy.intent].clone();
        let parts = if action.components.is_empty() {
            vec![action.id]
        } else {
            action.components
        };
        copy.acting_enemy = true;
        for id in parts {
            let effects = copy.catalog.action(&id).unwrap().effects.clone();
            copy.combo_modifier = if effects
                .iter()
                .any(|e| matches!(e.effect, Effect::Damage { .. }))
            {
                Some(copy.consume_enemy_modifier())
            } else {
                None
            };
            for cue in effects {
                copy.effect(&cue.effect);
            }
        }
        let mut hits = Vec::new();
        let mut blocked = 0;
        let mut loss = 0;
        for event in copy.events {
            match event {
                DuelEvent::Hit {
                    enemy: false,
                    damage,
                    blocked: b,
                } => {
                    hits.push(damage + b);
                    blocked += b;
                    loss += damage;
                }
                DuelEvent::Protected => hits.push(0),
                _ => {}
            }
        }
        crate::combat::DamagePreview {
            hits,
            blocked,
            health_loss: loss,
        }
    }
    pub fn intent_index(&self) -> usize {
        self.intent
    }
    pub fn combo_progress(&self) -> &[String] {
        &self.combo_stack
    }
    pub fn combo_remaining(&self) -> u32 {
        self.last_combo_time
            .map(|t| ((4. - (self.clock - t)).max(0.) * 1000.) as u32)
            .unwrap_or(0)
    }
    fn trigger_evolution(&mut self) {
        self.evolution_used = true;
        self.evolution_pending = true;
        self.protected_until = Some(self.turn + 1);
        self.ally.status.invulnerable = true;
        self.ally.health = (self.ally.health + self.ally.max_health / 2).min(self.ally.max_health);
        self.queue.retain(|r| matches!(r, Request::Enemy));
        self.submissions.clear();
        self.combo_stack.clear();
        self.last_combo_time = None;
        self.choice = None;
        self.events.push(DuelEvent::EvolutionTriggered);
    }
    fn complete_evolution(&mut self) {
        // The completion tolerance can leave a positive tail (e.g. 108 frames at 60 Hz).
        // Clear the active timer before rebuilding so the next frame cannot evolve again.
        self.evolution_remaining = 0.;
        let next = self
            .stage()
            .next
            .clone()
            .expect("validated evolution target");
        self.stage = next;
        let attributes = self.stage().attributes.clone();
        self.ally.max_health = attributes.health;
        self.ally.max_spirit = attributes.energy;
        self.ally.health = self.ally.health.min(attributes.health);
        self.rebuild();
        self.finish_turn();
        self.events.push(DuelEvent::EvolutionCompleted);
    }
    fn begin_closing(&mut self, victory: bool) {
        if self.closing.is_some() {
            return;
        }
        let closing = ClosingState::new(victory);
        self.events.push(DuelEvent::Closing(closing.phase));
        self.closing = Some(closing);
        self.combo_stack.clear();
        self.last_combo_time = None;
        self.evolution_pending = false;
        self.evolution_remaining = 0.;
        self.cleanup_requests();
    }
    fn advance_closing(&mut self, dt: f32) {
        let mut closing = self.closing.take().unwrap();
        let old = closing.age;
        closing.age += dt;
        for &(at, phase) in closing.timeline() {
            if old < at && closing.age >= at {
                closing.phase = phase;
                match phase {
                    ClosingPhase::Counterkill => self.enemy.health = 0,
                    ClosingPhase::Regression => {
                        let owner = self.stage().owner.clone();
                        self.stage = self
                            .catalog
                            .stages
                            .iter()
                            .filter(|s| s.owner == owner)
                            .min_by_key(|s| s.ordinal)
                            .unwrap()
                            .id
                            .clone();
                    }
                    ClosingPhase::Black => {
                        self.result = if closing.victory {
                            crate::combat::BattleResult::Victory
                        } else {
                            crate::combat::BattleResult::Defeat
                        };
                        self.outcome = Some(BattleOutcome {
                            reason: if closing.victory {
                                OutcomeReason::EnemyDefeated
                            } else {
                                OutcomeReason::AllyDefeated
                            },
                            branch: Some(if closing.victory {
                                PrologueBranch::Rescue
                            } else {
                                PrologueBranch::Nightmare
                            }),
                            changes: if closing.victory {
                                vec![CreatureChange {
                                    creature: self.stage().owner.clone(),
                                    // Story-only form. Keep the active battle stage resolvable
                                    // until the last animation and diagnostics have finished.
                                    stage: format!("{}.zero", self.stage().owner),
                                    narrative_regression: true,
                                }]
                            } else {
                                Vec::new()
                            },
                            run_finished: false,
                        });
                    }
                    _ => {}
                }
                self.events.push(DuelEvent::Closing(phase));
            }
        }
        self.closing = Some(closing);
    }
    fn draw(&mut self, count: usize) {
        if self.ally.status.no_draw {
            return;
        }
        for _ in 0..count {
            if self.zones.hand.len() >= self.stage().attributes.hand_limit {
                break;
            }
            if let Some(id) = self.take_draw() {
                self.zones.hand.push(id);
            } else {
                break;
            }
        }
    }
    pub(crate) fn hash_live_state(&self, h: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        self.stage.hash(h);
        self.ally.hash(h);
        self.enemy.hash(h);
        self.cards.hash(h);
        self.zones.hash(h);
        self.rng.hash(h);
        self.serial.hash(h);
        self.queue.hash(h);
        self.counter.hash(h);
        self.turn.hash(h);
        self.choice.hash(h);
        self.choice_serial.hash(h);
        self.resolving_card.hash(h);
        self.combo_stack.hash(h);
        self.used_combos.hash(h);
        self.locked_combos.hash(h);
        self.last_combo_time.map(f64::to_bits).hash(h);
        self.clock.to_bits().hash(h);
        self.submissions.len().hash(h);
        for (id, submitted) in &self.submissions {
            (id, submitted.to_bits()).hash(h);
        }
        self.combo_modifier.hash(h);
        self.active
            .as_ref()
            .map(|a| {
                (
                    &a.request,
                    a.age.to_bits(),
                    a.duration.to_bits(),
                    a.cursor,
                    a.segment,
                    a.modifier,
                )
            })
            .hash(h);
        if let Some(active) = &self.active {
            active.effects.len().hash(h);
            for cue in &active.effects {
                (cue.at.to_bits(), &cue.effect).hash(h);
            }
            active.segments.len().hash(h);
            for &(at, index) in &active.segments {
                (at.to_bits(), index).hash(h);
            }
        }
        self.intent.hash(h);
        self.last_intent.hash(h);
        self.since_ultimate.hash(h);
        self.enemy_queued.hash(h);
        self.acting_enemy.hash(h);
        self.result.hash(h);
        self.tick.hash(h);
        self.closing
            .as_ref()
            .map(|c| (c.victory, c.age.to_bits(), c.phase as u8))
            .hash(h);
        self.evolution_used.hash(h);
        self.evolution_pending.hash(h);
        self.evolution_remaining.to_bits().hash(h);
        self.protected_until.hash(h);
    }

    pub fn violations(&self) -> Vec<String> {
        let ids: Vec<_> = self
            .zones
            .hand
            .iter()
            .chain(&self.zones.draw_pile)
            .chain(&self.zones.discard_pile)
            .chain(&self.zones.resolving)
            .chain(&self.zones.exhausted)
            .chain(&self.zones.revealed)
            .collect();
        let unique: BTreeSet<_> = ids.iter().copied().collect();
        let mut errors = Vec::new();
        if ids.len() != self.cards.len() || ids.len() != unique.len() {
            errors.push("card conservation".into());
        }
        if self.zones.hand.len() > self.stage().attributes.hand_limit {
            errors.push("hand capacity".into());
        }
        errors
    }
}

fn apply_status(s: &mut StatusSnapshot, kind: StatusKind, amount: u8) {
    let value = match kind {
        StatusKind::Hunt => &mut s.hunt,
        StatusKind::Weak => &mut s.stun,
        StatusKind::Exposed => &mut s.exposed,
        StatusKind::Radiance => &mut s.radiance,
        StatusKind::Retain => &mut s.retain,
        StatusKind::NoDraw => {
            s.no_draw = amount > 0;
            return;
        }
    };
    *value = value.saturating_add(amount);
}

#[cfg(test)]
#[test]
fn integrity_checks_duel_resources_and_modifiers() {
    use crate::combat::DemoCombat;
    let original = DemoCombat::new_opening(42);
    let edits: [fn(&mut DuelCombat); 6] = [
        |d| d.ally.health -= 1,
        |d| d.ally.spirit += 1,
        |d| d.ally.guard += 1,
        |d| d.enemy.health -= 1,
        |d| d.counter += 1,
        |d| d.zones.hand.swap(0, 1),
    ];
    for edit in edits {
        let mut b = original.clone();
        edit(b.duel.as_mut().unwrap());
        assert_eq!(b.advance_time(0.01), Err(CombatError::IntegrityMismatch));
    }
}
