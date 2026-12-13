use crate::combat::StatusSnapshot;
use crate::ui_common::text;
use godot::classes::control::MouseFilter;
use godot::classes::{Control, Label, Line2D, Node, Polygon2D, Texture2D, TextureRect};
use godot::prelude::*;

pub const STATUS_NAMES: [&str; 8] = [
    "护盾",
    "利爪强化",
    "虚弱",
    "易伤",
    "攻击强化",
    "禁抽",
    "保留",
    "无敌",
];
pub fn counts(guard: i32, s: StatusSnapshot) -> [i32; 8] {
    [
        guard,
        s.hunt.into(),
        s.stun.into(),
        s.exposed.into(),
        s.radiance.into(),
        i32::from(s.no_draw),
        s.retain.into(),
        i32::from(s.invulnerable),
    ]
}
pub fn detail(index: usize, value: i32, ally: bool) -> String {
    let rule = match index {
        0 => {
            if ally {
                "抵挡伤害，下回合开始时清除。"
            } else {
                "抵挡伤害，下次行动开始时清除。"
            }
        }
        1 => "每段攻击伤害 +3，每次攻击消耗 1 次。",
        2 => "每段攻击伤害 -3，最低为 0。每次攻击消耗 1 次，其他行动不消耗。",
        3 => "每段受到的伤害 +3，每次命中消耗 1 次。",
        4 => "每段攻击伤害 +2，每次攻击消耗 1 次。",
        6 => "回合结束时不弃牌，次数减 1。新抽到的牌也保留；能量和护盾不保留。",
        7 => {
            "挡住伤害和敌方新施加的负面效果，直到进化后首个完整回合的轮末敌方行动结束。已有负面状态不会移除。"
        }
        _ => "本回合无法抽牌或滤抽，下回合开始时解除。",
    };
    if index == 7 {
        format!("无敌 · 1回合\n{rule}")
    } else if index == 5 {
        format!("禁抽 · 本回合\n{rule}")
    } else {
        format!(
            "{} · 剩余 {} {}\n{}",
            STATUS_NAMES[index],
            value,
            if index == 0 { "点" } else { "次" },
            rule
        )
    }
}
pub struct UnitUi {
    pub caption: Gd<Label>,
    bar: Gd<Polygon2D>,
    gleam: Gd<Polygon2D>,
    trail: Gd<Polygon2D>,
    ratio: f32,
    trail_ratio: f32,
    damage_hold: f32,
    slots: Vec<Gd<Control>>,
    numbers: Vec<Gd<Label>>,
    values: [i32; 8],
    ally: bool,
    pulses: [f32; 8],
}
impl UnitUi {
    pub fn reset_opacity(&mut self) {
        if let Some(parent) = self.caption.get_parent() {
            parent.cast::<Control>().set_modulate(Color::WHITE);
        }
    }
    pub fn status_at(&self, viewport_pos: Vector2) -> Option<usize> {
        self.slots.iter().enumerate().find_map(|(i, slot)| {
            if self.values[i] <= 0 || !slot.is_visible_in_tree() {
                return None;
            }
            let local = slot.get_global_transform_with_canvas().affine_inverse() * viewport_pos;
            Rect2::new(Vector2::ZERO, slot.get_size())
                .contains_point(local)
                .then_some(i)
        })
    }
    pub fn detail_for(&self, index: usize) -> Option<String> {
        let value = *self.values.get(index)?;
        (value > 0).then(|| detail(index, value, self.ally))
    }
    pub fn new(stage: &mut Gd<Control>, pos: Vector2, ally: bool) -> Self {
        let mut anchor = Control::new_alloc();
        anchor.set_name(if ally {
            "AllyStatusUI"
        } else {
            "EnemyStatusUI"
        });
        anchor.set_position(pos);
        anchor.set_size(Vector2::new(260., 72.));
        anchor.set_mouse_filter(MouseFilter::IGNORE);
        anchor.set_z_index(110);
        stage.add_child(&anchor);
        let mut parent = anchor.upcast::<Node>();
        let shell = [
            (-3., 15.),
            (10., -1.),
            (248., -1.),
            (263., 15.),
            (248., 31.),
            (10., 31.),
        ];
        polygon(
            &mut parent,
            "HealthShadow",
            &shell.map(|(x, y)| (x, y + 3.)),
            Color::from_rgba(0.015, 0.018, 0.025, 0.85),
        );
        polygon(
            &mut parent,
            "HealthFrame",
            &shell,
            Color::from_rgb(0.035, 0.025, 0.04),
        );
        let mut rim = Line2D::new_alloc();
        rim.set_name("HealthRim");
        rim.set_width(1.4);
        rim.set_antialiased(true);
        rim.set_default_color(Color::from_rgb(0.93, 0.86, 0.73));
        rim.set_closed(true);
        rim.set_points(&PackedVector2Array::from(
            shell.map(|(x, y)| Vector2::new(x, y)).as_slice(),
        ));
        parent.add_child(&rim);
        polygon(
            &mut parent,
            "HealthTrack",
            &[
                (12., 5.),
                (246., 5.),
                (254., 15.),
                (246., 25.),
                (12., 25.),
                (4., 15.),
            ],
            Color::from_rgb(0.19, 0.075, 0.11),
        );
        let trail = polygon(
            &mut parent,
            "HealthLoss",
            &[],
            Color::from_rgb(0.98, 0.77, 0.51),
        );
        let bar = polygon(
            &mut parent,
            "HealthFill",
            &[],
            Color::from_rgb(0.82, 0.16, 0.25),
        );
        let gleam = polygon(
            &mut parent,
            "HealthGleam",
            &[],
            Color::from_rgba(1., 0.57, 0.47, 0.8),
        );
        let mut caption = text(
            &mut parent,
            "Caption",
            "",
            Vector2::new(0., 1.),
            Vector2::new(260., 28.),
            20,
        );
        caption.add_theme_color_override("font_color", Color::from_rgb(1., 0.97, 0.91));
        caption.add_theme_color_override("font_outline_color", Color::from_rgb(0.035, 0.02, 0.03));
        caption.add_theme_constant_override("outline_size", 2);
        caption.add_theme_constant_override("shadow_offset_x", 0);
        caption.add_theme_constant_override("shadow_offset_y", 1);
        let mut slots = Vec::new();
        let mut numbers = Vec::new();
        for (i, key) in [
            "guard",
            "hunt",
            "stun",
            "exposed",
            "radiance",
            "no_draw",
            "retain",
            "invulnerable",
        ]
        .iter()
        .enumerate()
        {
            let mut slot = Control::new_alloc();
            slot.set_name(&format!("Status_{key}"));
            slot.set_position(Vector2::new(i as f32 * 44.0, 38.0));
            slot.set_size(Vector2::new(38.0, 38.0));
            slot.set_mouse_filter(MouseFilter::IGNORE);
            parent.add_child(&slot);
            let mut icon = TextureRect::new_alloc();
            icon.set_position(Vector2::ZERO);
            icon.set_size(Vector2::splat(32.0));
            icon.set_expand_mode(godot::classes::texture_rect::ExpandMode::IGNORE_SIZE);
            icon.set_texture(&load::<Texture2D>(&format!(
                "res://images/status/{key}.svg"
            )));
            icon.set_mouse_filter(MouseFilter::IGNORE);
            slot.add_child(&icon);
            let mut p = slot.clone().upcast::<Node>();
            let number = text(
                &mut p,
                "Count",
                "",
                Vector2::new(18.0, 17.0),
                Vector2::new(26.0, 24.0),
                18,
            );
            slots.push(slot);
            numbers.push(number);
        }
        Self {
            caption,
            bar,
            gleam,
            trail,
            ratio: 1.,
            trail_ratio: 1.,
            damage_hold: 0.,
            slots,
            numbers,
            values: [0; 8],
            ally,
            pulses: [0.0; 8],
        }
    }
    pub fn refresh(&mut self, hp: i32, max: i32, guard: i32, status: StatusSnapshot, dt: f32) {
        self.caption.set_text(&format!("{hp} / {max}"));
        let ratio = (hp.max(0) as f32 / max.max(1) as f32).clamp(0., 1.);
        if ratio < self.ratio {
            self.damage_hold = 0.25;
        }
        if ratio > self.trail_ratio {
            self.trail_ratio = ratio;
        }
        self.ratio = ratio;
        self.damage_hold = (self.damage_hold - dt).max(0.);
        if self.damage_hold <= 0. {
            self.trail_ratio = (self.trail_ratio - dt * 0.65).max(ratio);
        }
        self.bar.set_visible(ratio > 0.);
        self.gleam.set_visible(ratio > 0.);
        self.trail.set_visible(self.trail_ratio > ratio);
        self.bar.set_polygon(&fill_points(ratio, 7., 23.));
        self.gleam.set_polygon(&fill_points(ratio, 7., 9.));
        self.trail
            .set_polygon(&fill_points(self.trail_ratio, 7., 23.));
        let values = counts(guard, status);
        let mut slot = 0;
        for (i, value) in values.iter().copied().enumerate() {
            if value != self.values[i] {
                self.pulses[i] = 0.45;
            }
            self.pulses[i] = (self.pulses[i] - dt).max(0.0);
            self.slots[i].set_visible(value > 0 || self.pulses[i] > 0.0);
            if value > 0 || self.pulses[i] > 0.0 {
                self.slots[i].set_position(Vector2::new(
                    (slot % 6) as f32 * 40.,
                    40. + (slot / 6) as f32 * 40.,
                ));
                slot += 1;
            }
            self.numbers[i].set_text(&if i == 5 {
                String::new()
            } else {
                format!("{value}")
            });
            let bright = 1.0 + self.pulses[i];
            self.slots[i].set_modulate(Color::from_rgba(
                bright,
                bright,
                bright,
                if value == 0 {
                    self.pulses[i] * 2.0
                } else {
                    1.0
                },
            ));
        }
        self.values = values;
    }
}

fn fill_points(ratio: f32, top: f32, bottom: f32) -> PackedVector2Array {
    let end = 8. + 244. * ratio.clamp(0., 1.);
    let bevel = 6_f32.min((end - 8.) * 0.4);
    PackedVector2Array::from(&[
        Vector2::new(8. + bevel, top),
        Vector2::new(end - bevel, top),
        Vector2::new(end, (top + bottom) * 0.5),
        Vector2::new(end - bevel, bottom),
        Vector2::new(8. + bevel, bottom),
        Vector2::new(8., (top + bottom) * 0.5),
    ])
}
fn polygon(
    parent: &mut Gd<Node>,
    name: &str,
    points: &[(f32, f32)],
    color: Color,
) -> Gd<Polygon2D> {
    let mut node = Polygon2D::new_alloc();
    node.set_name(name);
    node.set_color(color);
    node.set_antialiased(true);
    node.set_polygon(&PackedVector2Array::from(
        points
            .iter()
            .map(|(x, y)| Vector2::new(*x, *y))
            .collect::<Vec<_>>()
            .as_slice(),
    ));
    parent.add_child(&node);
    node
}
