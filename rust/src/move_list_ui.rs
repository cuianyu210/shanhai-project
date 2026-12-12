//! On-demand, read-only recipes. Opening this view never changes combat time/state.
use crate::{
    cards::GrowthStage,
    combat::{BattleResult, DemoSnapshot},
    combos::{COMBOS, ComboEffect, ComboId},
    ui_common::{button, rect, text},
};
use godot::{
    classes::control::MouseFilter,
    classes::{Control, Label, Node, Node2D, Panel, StyleBoxFlat, Theme},
    global::HorizontalAlignment,
    prelude::*,
};

pub struct MoveListUi {
    overlay: Gd<Control>,
    panel: Gd<Panel>,
    stage_label: Gd<Label>,
    effects: Vec<Gd<Label>>,
    content_key: String,
    content_rows: Vec<Gd<Panel>>,
}

fn label(
    parent: &mut Gd<Node>,
    name: &str,
    value: &str,
    pos: Vector2,
    size: Vector2,
    font: i32,
) -> Gd<Label> {
    let mut l = text(parent, name, value, pos, size, font);
    l.set_horizontal_alignment(HorizontalAlignment::LEFT);
    l.add_theme_color_override("font_shadow_color", Color::TRANSPARENT_BLACK);
    l.add_theme_constant_override("outline_size", 0);
    l
}

fn make_panel(
    parent: &mut Gd<Node>,
    name: &str,
    pos: Vector2,
    size: Vector2,
    bg: Color,
    edge: Color,
) -> Gd<Panel> {
    let mut p = Panel::new_alloc();
    p.set_name(name);
    p.set_position(pos);
    p.set_size(size);
    p.set_mouse_filter(MouseFilter::IGNORE);
    let mut style = StyleBoxFlat::new_gd();
    style.set_bg_color(bg);
    style.set_border_color(edge);
    style.set_border_width_all(1);
    p.add_theme_stylebox_override("panel", &style);
    parent.add_child(&p);
    p
}

impl MoveListUi {
    pub fn new(room: &mut Gd<Control>, owner: &Gd<Node2D>) -> Self {
        let mut overlay = Control::new_alloc();
        overlay.set_name("MoveListOverlay");
        overlay.set_theme(&load::<Theme>("res://themes/combat/combat_theme.tres"));
        overlay.set_mouse_filter(MouseFilter::STOP);
        overlay.set_z_index(510);
        room.add_child(&overlay);
        let mut shade = rect(
            &mut overlay.clone().upcast(),
            Vector2::ZERO,
            Vector2::new(1600., 900.),
            Color::from_rgba(0.01, 0.02, 0.03, 0.85),
        );
        shade.set_anchors_and_offsets_preset(godot::classes::control::LayoutPreset::FULL_RECT);
        let panel = make_panel(
            &mut overlay.clone().upcast(),
            "Panel",
            Vector2::ZERO,
            Vector2::new(1380., 770.),
            Color::from_rgb(0.035, 0.07, 0.09),
            Color::from_rgb(0.65, 0.85, 0.78),
        );
        let mut parent = panel.clone().upcast();
        label(
            &mut parent,
            "Title",
            "出招表",
            Vector2::new(34., 24.),
            Vector2::new(250., 50.),
            34,
        );
        let stage_label = label(
            &mut parent,
            "Stage",
            "当前形态 · 一阶段",
            Vector2::new(255., 32.),
            Vector2::new(350., 40.),
            22,
        );
        let mut close = button(
            &mut parent,
            "Close",
            "F1 / Esc 关闭",
            Vector2::new(1112., 28.),
            Vector2::new(232., 48.),
            &owner.callable("on_move_list"),
        );
        close.set_z_index(0);
        label(
            &mut parent,
            "Rule",
            "按顺序出牌 · 相邻两张不超过4秒 · 每套每回合一次",
            Vector2::new(34., 85.),
            Vector2::new(1250., 36.),
            21,
        );
        let mut effects = Vec::new();
        for (index, r) in COMBOS.iter().enumerate() {
            let accent = if r.id == ComboId::Ultimate {
                Color::from_rgb(0.96, 0.57, 0.72)
            } else {
                Color::from_rgb(0.56, 0.88, 0.8)
            };
            let row = make_panel(
                &mut parent,
                &format!("Row{index}"),
                Vector2::new(30., 138. + index as f32 * 137.),
                Vector2::new(1320., 123.),
                Color::from_rgb(0.065, 0.115, 0.14),
                Color::from_rgb(0.2, 0.35, 0.36),
            );
            let mut row_parent = row.upcast();
            rect(
                &mut row_parent,
                Vector2::new(0., 0.),
                Vector2::new(4., 123.),
                accent,
            );
            let mut name = label(
                &mut row_parent,
                "Name",
                r.name,
                Vector2::new(22., 14.),
                Vector2::new(280., 40.),
                28,
            );
            name.add_theme_color_override("font_color", accent);
            let category = match r.id {
                ComboId::Normal => "攻击",
                ComboId::Ultimate => "绝招",
                ComboId::Fortify => "增益",
                ComboId::Fracture => "减益",
            };
            let cost: u8 = r.sequence.iter().map(|k| k.cost()).sum();
            label(
                &mut row_parent,
                "Cost",
                &format!("{category}  ·  合计 {cost} 能量"),
                Vector2::new(24., 65.),
                Vector2::new(280., 35.),
                21,
            );
            for (i, card) in r.sequence.iter().enumerate() {
                let x = 330. + i as f32 * 225.;
                let chip = make_panel(
                    &mut row_parent,
                    &format!("Card{i}"),
                    Vector2::new(x, 12.),
                    Vector2::new(197., 44.),
                    Color::from_rgb(0.12, 0.19, 0.22),
                    accent,
                );
                let mut cp = chip.upcast();
                label(
                    &mut cp,
                    "CardName",
                    card.name(),
                    Vector2::new(12., 7.),
                    Vector2::new(150., 30.),
                    23,
                );
                let mut number = label(
                    &mut cp,
                    "Energy",
                    &card.cost().to_string(),
                    Vector2::new(164., 7.),
                    Vector2::new(26., 30.),
                    22,
                );
                number.add_theme_color_override("font_color", accent);
                if i + 1 < r.sequence.len() {
                    label(
                        &mut row_parent,
                        &format!("Arrow{i}"),
                        "→",
                        Vector2::new(x + 201., 18.),
                        Vector2::new(24., 30.),
                        22,
                    );
                }
            }
            effects.push(label(
                &mut row_parent,
                "Effect",
                "",
                Vector2::new(330., 74.),
                Vector2::new(960., 34.),
                21,
            ));
        }
        label(
            &mut parent,
            "Notes",
            "表中为卡牌生效后追加的基础效果。「吞霞归元」可补充 2 点能量。",
            Vector2::new(34., 695.),
            Vector2::new(1290., 30.),
            20,
        );
        let mut clock = label(
            &mut parent,
            "Clock",
            "查看期间，已出手的招式继续结算，连招照常计时。",
            Vector2::new(34., 731.),
            Vector2::new(1290., 26.),
            18,
        );
        clock.add_theme_color_override("font_color", Color::from_rgb(0.65, 0.75, 0.76));
        overlay.hide();
        Self {
            overlay,
            panel,
            stage_label,
            effects,
            content_key: String::new(),
            content_rows: Vec::new(),
        }
    }
    pub fn is_open(&self) -> bool {
        self.overlay.is_visible()
    }
    pub fn close(&mut self) {
        self.overlay.hide();
    }
    pub fn toggle(&mut self) {
        let open = !self.is_open();
        self.overlay.set_visible(open);
        if self.is_open()
            && let Some(mut parent) = self.overlay.get_parent()
        {
            parent.move_child(&self.overlay, -1);
        }
    }
    pub fn configure(&mut self, battle: &crate::combat::DemoCombat) {
        let key = if let Some(b) = &battle.duel {
            b.stage().id.clone()
        } else if battle.is_runtime() {
            "tutorial".into()
        } else {
            String::new()
        };
        if key == self.content_key {
            return;
        }
        self.content_key = key.clone();
        for mut row in self.content_rows.drain(..) {
            self.panel.remove_child(&row);
            row.queue_free();
        }
        for i in 0..4 {
            self.panel
                .get_node_as::<Panel>(&format!("Row{i}"))
                .set_visible(key.is_empty());
        }
        self.panel
            .get_node_as::<Label>("Notes")
            .set_visible(key.is_empty());
        if key.is_empty() {
            return;
        }
        let catalog = crate::content::runtime_catalog();
        let stage = if let Some(b) = &battle.duel {
            b.stage()
        } else {
            catalog.stage("zheng.one").unwrap()
        };
        self.stage_label
            .set_text(&format!("当前形态 · 第 {} 阶段", stage.ordinal));
        for (i, id) in stage.combos.iter().enumerate() {
            let recipe = catalog.combo(id).unwrap();
            let row = make_panel(
                &mut self.panel.clone().upcast(),
                &format!("ContentRow{i}"),
                Vector2::new(30., 138. + i as f32 * 89.),
                Vector2::new(1320., 82.),
                Color::from_rgb(0.065, 0.115, 0.14),
                Color::from_rgb(0.2, 0.35, 0.36),
            );
            let mut parent = row.clone().upcast();
            label(
                &mut parent,
                "Name",
                &recipe.name,
                Vector2::new(18., 6.),
                Vector2::new(295., 32.),
                25,
            );
            let names: Vec<_> = recipe
                .sequence
                .iter()
                .map(|id| {
                    let c = catalog.card(id).unwrap();
                    format!("{} [{}]", c.name, c.cost)
                })
                .collect();
            label(
                &mut parent,
                "Sequence",
                &names.join(" → "),
                Vector2::new(320., 6.),
                Vector2::new(970., 32.),
                23,
            );
            let cost: u32 = recipe
                .sequence
                .iter()
                .map(|id| u32::from(catalog.card(id).unwrap().cost))
                .sum();
            label(
                &mut parent,
                "Cost",
                &format!("合计 {cost} 能量"),
                Vector2::new(18., 43.),
                Vector2::new(280., 28.),
                20,
            );
            let descriptions: Vec<_> = recipe
                .effects
                .iter()
                .map(|cue| crate::content::effect_summary(&cue.effect))
                .collect();
            label(
                &mut parent,
                "Effect",
                &descriptions.join(" · "),
                Vector2::new(320., 43.),
                Vector2::new(980., 30.),
                19,
            );
            self.content_rows.push(row);
        }
    }
    pub fn update(&mut self, size: Vector2, s: &DemoSnapshot) {
        self.overlay.set_size(size);
        let scale = ((size.x - 32.) / 1380.)
            .min((size.y - 32.) / 770.)
            .clamp(0.1, 1.);
        self.panel.set_scale(Vector2::splat(scale));
        let panel_size = self.panel.get_size();
        self.panel.set_position((size - panel_size * scale) * 0.5);
        if s.battle_result != BattleResult::InProgress {
            self.close();
        }
        if !self.is_open() {
            return;
        }
        if !self.content_key.is_empty() {
            return;
        }
        self.stage_label.set_text(if s.stage == GrowthStage::Two {
            "当前形态 · 二阶段"
        } else {
            "当前形态 · 一阶段"
        });
        for (r, line) in COMBOS.iter().zip(&mut self.effects) {
            line.set_text(&match r.effect(s.stage) {
                ComboEffect::Attack { damage, weak } => format!(
                    "追加 {} / {} / {} 伤害 · 存活目标获得 {weak} 次虚弱",
                    damage[0], damage[1], damage[2]
                ),
                ComboEffect::Buff { shield, radiance } => {
                    format!("追加 {shield} 护盾 · {radiance} 次攻击强化")
                }
                ComboEffect::Debuff { exposed, weak } => {
                    format!("追加 {exposed} 次易伤 · {weak} 次虚弱")
                }
            });
        }
    }
}
