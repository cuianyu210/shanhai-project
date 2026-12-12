//! Card wording uses typed damage fragments, never searches translated sentences.
use crate::cards::{CardKind, GrowthStage};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Fragment {
    Text(String),
    Damage { value: i32, change: i32 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardText {
    fragments: Vec<Fragment>,
}

impl CardText {
    pub(crate) fn new(
        kind: CardKind,
        stage: GrowthStage,
        damage: i32,
        conditional: bool,
        no_draw: bool,
    ) -> Self {
        use CardKind::*;
        let e = kind.effects_at(stage);
        let evolved = stage == GrowthStage::Two;
        let mut result = Self {
            fragments: Vec::new(),
        };
        if kind.is_attack() {
            result.push(if kind == FiveTailSweep {
                if evolved {
                    "对所有敌人造成 "
                } else {
                    "对所有敌人\n造成 "
                }
            } else {
                "造成 "
            });
            result.fragments.push(Fragment::Damage {
                value: damage,
                change: damage - e.damage,
            });
            result.push(" 点伤害。");
        }
        match kind {
            RedClaw if evolved => result.push(if conditional {
                format!("\n已计入易伤加成 +{}。", e.exposed_bonus)
            } else {
                format!("\n目标有易伤时，基础伤害 +{}。", e.exposed_bonus)
            }),
            HornCharge if evolved => result.push(if conditional {
                format!("\n已计入虚弱加成 +{}。", e.weak_bonus)
            } else {
                format!("\n目标有虚弱时，基础伤害 +{}。", e.weak_bonus)
            }),
            StoneRend => result.push(format!("\n随后施加 {} 次易伤。", e.exposed)),
            FiveTailSweep if evolved => {
                result.push(format!("\n对存活目标施加 {} 次虚弱。", e.weak))
            }
            HiddenClaw => result.push("\n本回合结束时保留全部手牌。"),
            CoiledResolve => result.push(format!(
                "获得 {} 点护盾。\n本回合结束时保留全部手牌。",
                e.shield
            )),
            TailGuard | FiveTailWall => result.push(format!("获得 {} 点护盾。", e.shield)),
            WoundLick => result.push(format!("恢复 {} 点生命。", e.heal)),
            FierceClaw => {
                result.push(format!(
                    "接下来 {} 次攻击，{}每段伤害 +3。",
                    e.hunt,
                    if evolved { "" } else { "\n" }
                ));
                if evolved {
                    result.push(format!("\n获得 {} 点护盾。", e.shield));
                }
            }
            StoneCry => result.push(format!("施加 {} 次虚弱。", e.weak)),
            FindOpening => result.push(format!(
                "施加 {} 次易伤。\n查看牌库顶 {} 张，选 1 张入手，其余放回牌库底。",
                e.exposed, e.scry
            )),
            TrailPounce => result.push(format!("\n随后抽 {} 张牌。", e.draw)),
            BurnThought => result.push(format!("消耗另一张手牌，然后抽 {} 张牌。", e.draw)),
            ReadTheWind => result.push(format!(
                "抽 {} 张牌，本回合无法再抽牌或滤抽。\n消耗。",
                e.draw
            )),
            GatherEssence => result.push(format!(
                "获得 {} 点能量和 {} 次易伤。\n消耗。",
                e.energy, e.self_exposed
            )),
            _ => {}
        }
        if no_draw && (e.draw > 0 || e.scry > 0) {
            result.push("\n[color=#a44765]本回合抽牌无效[/color]");
        }
        result
    }

    pub fn configured(
        card: &crate::content::CardDefinition,
        previews: Vec<i32>,
        no_draw: bool,
    ) -> Self {
        use crate::content::{Effect, EffectTarget, StatusKind};
        let mut result = Self {
            fragments: Vec::new(),
        };
        let mut hit = 0;
        for (index, e) in card.effects.iter().enumerate() {
            if index > 0 {
                result.push("\n");
            }
            match e {
                Effect::Damage {
                    amount,
                    hits,
                    exposed_bonus,
                    weak_bonus,
                } => {
                    result.push(if card.target == "area" {
                        "对所有敌人造成 "
                    } else {
                        "造成 "
                    });
                    for i in 0..*hits {
                        if i > 0 {
                            result.push(" / ");
                        }
                        let value = previews.get(hit).copied().unwrap_or(*amount);
                        hit += 1;
                        result.fragments.push(Fragment::Damage {
                            value,
                            change: value - amount,
                        });
                    }
                    result.push(" 点伤害。");
                    if *exposed_bonus > 0 {
                        result.push(format!(
                            "\n目标有易伤时，基础伤害 +{exposed_bonus}（满足时已计入）。"
                        ));
                    }
                    if *weak_bonus > 0 {
                        result.push(format!(
                            "\n目标有虚弱时，基础伤害 +{weak_bonus}（满足时已计入）。"
                        ));
                    }
                }
                Effect::Shield { amount } => result.push(format!("获得 {amount} 点护盾。")),
                Effect::Heal { amount } => result.push(format!("恢复 {amount} 点生命。")),
                Effect::Energy { amount } => result.push(format!("获得 {amount} 点能量。")),
                Effect::Draw { count } => result.push(format!("抽 {count} 张牌。")),
                Effect::Scry { count } => result.push(format!(
                    "查看牌库顶 {count} 张，选 1 张入手，其余原序置底。"
                )),
                Effect::ExhaustChoice => result.push("消耗另一张手牌。"),
                Effect::Status {
                    target,
                    status,
                    amount,
                } => match status {
                    StatusKind::Hunt => {
                        result.push(format!("接下来 {amount} 次攻击，每段伤害 +3。"))
                    }
                    StatusKind::Radiance => {
                        result.push(format!("接下来 {amount} 次攻击，每段伤害 +2。"))
                    }
                    StatusKind::Retain => result.push(if *amount == 1 {
                        "本回合结束时保留全部手牌。".into()
                    } else {
                        format!("接下来 {amount} 次回合结束时保留全部手牌。")
                    }),
                    StatusKind::NoDraw => result.push("本回合无法再抽牌或滤抽。"),
                    StatusKind::Weak | StatusKind::Exposed => result.push(format!(
                        "{} {amount} 次{}。",
                        if *target == EffectTarget::Own {
                            "己方获得"
                        } else {
                            "施加"
                        },
                        if *status == StatusKind::Weak {
                            "虚弱"
                        } else {
                            "易伤"
                        }
                    )),
                },
            }
        }
        if card.exhaust {
            result.push("\n消耗。");
        }
        if no_draw
            && card
                .effects
                .iter()
                .any(|e| matches!(e, Effect::Draw { .. } | Effect::Scry { .. }))
        {
            result.push("\n[color=#a44765]本回合抽牌无效[/color]");
        }
        result
    }
    fn push(&mut self, text: impl Into<String>) {
        self.fragments.push(Fragment::Text(text.into()));
    }

    pub fn render(&self, highlight_damage: bool) -> String {
        self.fragments
            .iter()
            .map(|part| match part {
                Fragment::Text(text) => text.clone(),
                Fragment::Damage { value, change } if highlight_damage && *change != 0 => {
                    let color = if *change > 0 { "#287B61" } else { "#A9474C" };
                    format!("[color={color}]{value}[/color]")
                }
                Fragment::Damage { value, .. } => value.to_string(),
            })
            .collect()
    }
}
