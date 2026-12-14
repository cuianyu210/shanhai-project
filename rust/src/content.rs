//! Versioned, engine-independent authoring data. Names are not identities.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CardCategory {
    Attack,
    Defense,
    Skill,
}

#[derive(Hash, Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EffectTarget {
    Own,
    Enemy,
}

#[derive(Hash, Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StatusKind {
    Hunt,
    Weak,
    Exposed,
    Radiance,
    Retain,
    NoDraw,
}

#[derive(Hash, Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    Damage {
        amount: i32,
        #[serde(default = "one")]
        hits: usize,
        #[serde(default)]
        exposed_bonus: i32,
        #[serde(default)]
        weak_bonus: i32,
    },
    Shield {
        amount: i32,
    },
    Heal {
        amount: i32,
    },
    Energy {
        amount: u8,
    },
    Status {
        target: EffectTarget,
        status: StatusKind,
        amount: u8,
    },
    Draw {
        count: usize,
    },
    Scry {
        count: usize,
    },
    ExhaustChoice,
}
fn one() -> usize {
    1
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CreatureDefinition {
    pub id: String,
    pub name: String,
    pub stages: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CardDefinition {
    pub id: String,
    pub owner: String,
    pub name: String,
    pub category: CardCategory,
    pub cost: u8,
    pub target: String,
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub exhaust: bool,
    pub animation: String,
    pub portrait: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct DeckEntry {
    pub card: String,
    pub copies: u8,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StageAttributes {
    pub health: i32,
    pub energy: u8,
    pub draw: usize,
    pub hand_limit: usize,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StagePresentation {
    pub scene: String,
    pub animations: Vec<String>,
    #[serde(default)]
    pub foil: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct StageDefinition {
    pub id: String,
    pub owner: String,
    pub ordinal: u16,
    pub attributes: StageAttributes,
    pub deck: Vec<DeckEntry>,
    pub combos: Vec<String>,
    pub actions: Vec<String>,
    pub presentation: StagePresentation,
    #[serde(default)]
    pub next: Option<String>,
    #[serde(default)]
    pub playable: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EffectCue {
    pub at: f32,
    pub effect: Effect,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct AnimationCue {
    pub at: f32,
    pub clip: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ComboDefinition {
    pub id: String,
    pub owner: String,
    pub name: String,
    pub sequence: Vec<String>,
    pub effects: Vec<EffectCue>,
    pub animations: Vec<AnimationCue>,
    pub duration: f32,
    #[serde(default)]
    pub ultimate: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ActionDefinition {
    pub id: String,
    pub owner: String,
    pub name: String,
    pub counter: i32,
    pub duration: f32,
    pub effects: Vec<EffectCue>,
    pub animations: Vec<AnimationCue>,
    #[serde(default)]
    pub components: Vec<String>,
    #[serde(default)]
    pub ultimate: bool,
    #[serde(default)]
    pub support: bool,
    #[serde(default)]
    pub weight: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EncounterDefinition {
    pub id: String,
    pub ally_stage: String,
    pub enemy_stage: String,
    pub enemy_health: i32,
    pub evolution: bool,
    pub finale: bool,
    pub ally_escape: bool,
    pub enemy_escape: bool,
    #[serde(default)]
    pub escape_probability: Option<f64>,
    #[serde(default)]
    pub finale_action: Option<String>,
    #[serde(default)]
    pub regression_scene: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ContentCatalog {
    pub version: u32,
    pub creatures: Vec<CreatureDefinition>,
    pub stages: Vec<StageDefinition>,
    pub cards: Vec<CardDefinition>,
    pub combos: Vec<ComboDefinition>,
    pub actions: Vec<ActionDefinition>,
    pub encounters: Vec<EncounterDefinition>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentError(pub String);
impl std::fmt::Display for ContentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ContentError {}

impl ContentCatalog {
    pub fn stage(&self, id: &str) -> Option<&StageDefinition> {
        self.stages.iter().find(|v| v.id == id)
    }
    pub fn card(&self, id: &str) -> Option<&CardDefinition> {
        self.cards.iter().find(|v| v.id == id)
    }
    pub fn combo(&self, id: &str) -> Option<&ComboDefinition> {
        self.combos.iter().find(|v| v.id == id)
    }
    pub fn action(&self, id: &str) -> Option<&ActionDefinition> {
        self.actions.iter().find(|v| v.id == id)
    }
    pub fn encounter(&self, id: &str) -> Option<&EncounterDefinition> {
        self.encounters.iter().find(|v| v.id == id)
    }
    pub fn from_json(json: &str) -> Result<Self, ContentError> {
        let catalog: Self = serde_json::from_str(json).map_err(|e| ContentError(e.to_string()))?;
        catalog.validate()?;
        Ok(catalog)
    }

    pub fn validate(&self) -> Result<(), ContentError> {
        if self.version != 1 {
            return Err(ContentError(format!(
                "unsupported content version {}",
                self.version
            )));
        }
        let fail = |message: String| ContentError(message);
        let unique = |kind: &str, ids: Vec<&str>| -> Result<(), ContentError> {
            let mut seen = BTreeSet::new();
            for id in ids {
                if id.is_empty() || !seen.insert(id) {
                    return Err(fail(format!("{kind}: duplicate/empty id {id}")));
                }
            }
            Ok(())
        };
        unique(
            "creature",
            self.creatures.iter().map(|v| v.id.as_str()).collect(),
        )?;
        unique("stage", self.stages.iter().map(|v| v.id.as_str()).collect())?;
        unique("card", self.cards.iter().map(|v| v.id.as_str()).collect())?;
        unique("combo", self.combos.iter().map(|v| v.id.as_str()).collect())?;
        unique(
            "action",
            self.actions.iter().map(|v| v.id.as_str()).collect(),
        )?;
        unique(
            "encounter",
            self.encounters.iter().map(|v| v.id.as_str()).collect(),
        )?;
        let owners: BTreeSet<_> = self.creatures.iter().map(|c| c.id.as_str()).collect();
        for card in &self.cards {
            if !owners.contains(card.owner.as_str()) {
                return Err(ContentError(format!(
                    "card {}: missing creature owner {}",
                    card.id, card.owner
                )));
            }
            if !matches!(card.target.as_str(), "own" | "enemy" | "area")
                || !resource_path(&card.portrait)
            {
                return Err(fail(format!("card {}: invalid target/portrait", card.id)));
            }
            validate_effects(&card.id, card.effects.iter())?;
        }
        for creature in &self.creatures {
            unique(
                &creature.id,
                creature.stages.iter().map(String::as_str).collect(),
            )?;
            let mut ordinals = BTreeSet::new();
            for id in &creature.stages {
                let stage = self
                    .stage(id)
                    .ok_or_else(|| fail(format!("{}: missing stage {id}", creature.id)))?;
                if stage.owner != creature.id || !ordinals.insert(stage.ordinal) {
                    return Err(fail(format!("{}: invalid stage {id}", creature.id)));
                }
            }
        }
        for stage in &self.stages {
            if !self
                .creatures
                .iter()
                .any(|v| v.id == stage.owner && v.stages.contains(&stage.id))
                || stage.ordinal == 0
                || stage.attributes.health <= 0
                || !resource_path(&stage.presentation.scene)
                || !matches!(stage.presentation.foil.as_str(), "" | "gold" | "rainbow")
            {
                return Err(fail(format!(
                    "stage {}: invalid owner, ordinal, health or scene",
                    stage.id
                )));
            }
            if let Some(next) = &stage.next {
                let target = self
                    .stage(next)
                    .ok_or_else(|| fail(format!("{}: missing next stage {next}", stage.id)))?;
                if target.owner != stage.owner || target.ordinal <= stage.ordinal {
                    return Err(fail(format!("{}: invalid next stage {next}", stage.id)));
                }
            }
            let mut deck = BTreeSet::new();
            for entry in &stage.deck {
                let card = self
                    .card(&entry.card)
                    .ok_or_else(|| fail(format!("{}: missing card {}", stage.id, entry.card)))?;
                if card.owner != stage.owner
                    || entry.copies == 0
                    || !deck.insert(card.id.as_str())
                    || !stage.presentation.animations.contains(&card.animation)
                {
                    return Err(fail(format!("{}: invalid deck card {}", stage.id, card.id)));
                }
            }
            if stage.playable
                && (deck.is_empty()
                    || stage.attributes.hand_limit == 0
                    || stage.attributes.draw > stage.attributes.hand_limit)
            {
                return Err(fail(format!("{}: invalid playable deck/hand", stage.id)));
            }
            let mut recipes: Vec<&ComboDefinition> = Vec::new();
            for id in &stage.combos {
                let recipe = self
                    .combo(id)
                    .ok_or_else(|| fail(format!("{}: missing combo {id}", stage.id)))?;
                if recipe.owner != stage.owner
                    || recipe.sequence.len() < 2
                    || recipe.sequence.iter().any(|v| !deck.contains(v.as_str()))
                {
                    return Err(fail(format!("{}: invalid combo {id}", stage.id)));
                }
                for other in &recipes {
                    if recipe.sequence.starts_with(&other.sequence)
                        || other.sequence.starts_with(&recipe.sequence)
                    {
                        return Err(fail(format!(
                            "{}: ambiguous recipes {} and {id}",
                            stage.id, other.id
                        )));
                    }
                }
                validate_timeline(
                    id,
                    recipe.duration,
                    &recipe.effects,
                    &recipe.animations,
                    &stage.presentation.animations,
                )?;
                recipes.push(recipe);
            }
            for id in &stage.actions {
                let action = self
                    .action(id)
                    .ok_or_else(|| fail(format!("{}: missing action {id}", stage.id)))?;
                if action.owner != stage.owner || action.counter <= 0 || action.weight == 0 {
                    return Err(fail(format!("{id}: invalid owner/counter/weight")));
                }
                validate_timeline(
                    id,
                    action.duration,
                    &action.effects,
                    &action.animations,
                    &stage.presentation.animations,
                )?;
                for component in &action.components {
                    let child = self
                        .action(component)
                        .ok_or_else(|| fail(format!("{id}: missing component {component}")))?;
                    if child.owner != stage.owner
                        || !child.components.is_empty()
                        || !stage.actions.contains(component)
                    {
                        return Err(fail(format!(
                            "{id}: invalid or nested component {component}"
                        )));
                    }
                }
            }
        }
        for e in &self.encounters {
            let ally = self
                .stage(&e.ally_stage)
                .ok_or_else(|| fail(format!("{}: missing ally stage", e.id)))?;
            let enemy = self
                .stage(&e.enemy_stage)
                .ok_or_else(|| fail(format!("{}: missing enemy stage", e.id)))?;
            if !ally.playable
                || enemy.actions.is_empty()
                || e.enemy_health <= 0
                || (e.evolution && ally.next.is_none())
            {
                return Err(fail(format!("{}: invalid participants/evolution", e.id)));
            }
            if e.evolution
                && ally
                    .next
                    .as_ref()
                    .and_then(|id| self.stage(id))
                    .is_some_and(|next| next.attributes.health != ally.attributes.health)
            {
                return Err(fail(format!(
                    "{}: differing evolution health caps require an explicit transition policy",
                    e.id
                )));
            }
            if e.escape_probability
                .is_some_and(|v| !v.is_finite() || !(0.0..=1.0).contains(&v))
            {
                return Err(fail(format!("{}: invalid escape probability", e.id)));
            }
            if e.finale
                && (e.finale_action.as_ref().is_none_or(|id| {
                    !enemy.actions.contains(id) || self.action(id).is_none_or(|a| !a.ultimate)
                }) || e
                    .regression_scene
                    .as_ref()
                    .is_none_or(|s| !resource_path(s)))
            {
                return Err(fail(format!(
                    "{}: invalid finale action/regression scene",
                    e.id
                )));
            }
        }
        Ok(())
    }

    pub fn fingerprint(&self) -> String {
        let bytes = serde_json::to_vec(self).expect("validated content is serializable");
        format!(
            "{:016x}",
            bytes
                .iter()
                .fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(*b))
                    .wrapping_mul(0x100000001b3))
        )
    }
}

fn resource_path(value: &str) -> bool {
    value.starts_with("res://") && !value.contains("..") && !value.contains('\\')
}
fn validate_effects<'a>(
    id: &str,
    effects: impl Iterator<Item = &'a Effect>,
) -> Result<(), ContentError> {
    for e in effects {
        let valid = match e {
            Effect::Damage {
                amount,
                hits,
                exposed_bonus,
                weak_bonus,
            } => {
                *amount >= 0 && *hits > 0 && *hits <= 64 && *exposed_bonus >= 0 && *weak_bonus >= 0
            }
            Effect::Shield { amount } | Effect::Heal { amount } => *amount >= 0,
            Effect::Draw { count } | Effect::Scry { count } => *count > 0 && *count <= 100,
            _ => true,
        };
        if !valid {
            return Err(ContentError(format!("{id}: invalid effect {e:?}")));
        }
    }
    Ok(())
}
fn validate_timeline(
    id: &str,
    duration: f32,
    effects: &[EffectCue],
    animations: &[AnimationCue],
    clips: &[String],
) -> Result<(), ContentError> {
    let times: Vec<_> = effects.iter().map(|v| v.at).collect();
    if !duration.is_finite()
        || duration <= 0.
        || times
            .iter()
            .any(|t| !t.is_finite() || *t < 0. || *t > duration)
        || times.windows(2).any(|w| w[0] > w[1])
        || animations
            .iter()
            .any(|a| !a.at.is_finite() || a.at < 0. || a.at > duration || !clips.contains(&a.clip))
        || animations.windows(2).any(|w| w[0].at > w[1].at)
    {
        return Err(ContentError(format!("{id}: invalid timeline/animation")));
    }
    validate_effects(id, effects.iter().map(|v| &v.effect))
}

static RUNTIME: std::sync::OnceLock<ContentCatalog> = std::sync::OnceLock::new();
#[cfg(packed_catalog)]
pub(crate) fn load_game_catalog(text: &str) -> Result<ContentCatalog, ContentError> {
    // The encrypted release must not embed a second copy of the catalog in the DLL.
    if godot::classes::FileAccess::get_sha256("res://content/opening.json")
        != env!("PACKED_CATALOG_SHA256")
    {
        return Err(ContentError("opening.json differs from this build".into()));
    }
    ContentCatalog::from_json(text)
}

#[cfg(not(packed_catalog))]
pub(crate) fn load_game_catalog(text: &str) -> Result<ContentCatalog, ContentError> {
    load_local_catalog(text, !cfg!(debug_assertions))
}

#[cfg(not(packed_catalog))]
fn load_local_catalog(text: &str, require_bundled: bool) -> Result<ContentCatalog, ContentError> {
    let catalog = ContentCatalog::from_json(text)?;
    if require_bundled {
        // Compare the parsed data so JSON formatting and line endings do not matter.
        let bundled = ContentCatalog::from_json(include_str!("../../content/opening.json"))?;
        if catalog != bundled {
            return Err(ContentError("opening.json differs from this build".into()));
        }
    }
    Ok(catalog)
}

#[cfg(all(test, not(packed_catalog)))]
#[test]
fn integrity_rejects_valid_but_changed_release_content() {
    let mut data = load_local_catalog(include_str!("../../content/opening.json"), true).unwrap();
    assert!(load_local_catalog(&serde_json::to_string(&data).unwrap(), true).is_ok());
    data.encounters[0].enemy_health += 1;
    data.validate().unwrap();
    let edited = serde_json::to_string(&data).unwrap();
    assert!(load_local_catalog(&edited, true).is_err());
    assert!(load_local_catalog(&edited, false).is_ok());
}

pub fn runtime_catalog() -> &'static ContentCatalog {
    #[cfg(packed_catalog)]
    return RUNTIME
        .get()
        .expect("install verified PCK content before battle");
    #[cfg(not(packed_catalog))]
    RUNTIME.get_or_init(|| {
        ContentCatalog::from_json(include_str!("../../content/opening.json"))
            .expect("bundled catalog must validate")
    })
}
pub fn install_runtime_catalog(catalog: ContentCatalog) -> Result<(), ContentError> {
    catalog.validate()?;
    if let Some(existing) = RUNTIME.get() {
        if existing == &catalog {
            return Ok(());
        }
        return Err(ContentError(
            "content is frozen for this process; restart to reload".into(),
        ));
    }
    RUNTIME
        .set(catalog)
        .map_err(|_| ContentError("content already initialized".into()))
}

pub fn effect_summary(e: &Effect) -> String {
    match e {
        Effect::Damage { amount, hits, .. } => {
            if *hits == 1 {
                format!("{amount} 伤害")
            } else {
                format!("{amount}×{hits} 伤害")
            }
        }
        Effect::Shield { amount } => format!("{amount} 护盾"),
        Effect::Heal { amount } => format!("回复 {amount}"),
        Effect::Energy { amount } => format!("能量 +{amount}"),
        Effect::Draw { count } => format!("抽 {count}"),
        Effect::Scry { count } => format!("顶 {count} 选 1"),
        Effect::ExhaustChoice => "消耗另一张牌".into(),
        Effect::Status { status, amount, .. } => format!(
            "{} {amount} 次",
            match status {
                StatusKind::Hunt => "利爪强化",
                StatusKind::Weak => "虚弱",
                StatusKind::Exposed => "易伤",
                StatusKind::Radiance => "攻击强化",
                StatusKind::Retain => "整手保留",
                StatusKind::NoDraw => "禁抽",
            }
        ),
    }
}
