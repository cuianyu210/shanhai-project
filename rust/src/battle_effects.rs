//! Battle visual effects and their lifetimes. Never mutates combat state.
use crate::{
    combat::{BossPhase, Target},
    diagnostics::DiagnosticLog,
    ui_common::text,
};
use godot::{
    classes::particle_process_material::{Parameter, ParticleFlags},
    classes::{
        ColorRect, Control, GpuParticles2D, Line2D, Node2D, ParticleProcessMaterial, Sprite2D,
        Texture2D,
    },
    prelude::*,
};
use serde_json::{Value, json};
const ALLY: Vector2 = Vector2::new(480., 650.);
const BOSS: Vector2 = Vector2::new(1120., 650.);
struct Effect {
    root: Gd<Node2D>,
    age: f32,
    duration: f32,
    sprite: Option<Gd<Sprite2D>>,
    travel: Option<(Vector2, Vector2)>,
}
pub(crate) struct BattleEffects {
    front: Gd<Node2D>,
    effects: Vec<Effect>,
    assets: std::collections::BTreeMap<String, Gd<Texture2D>>,
    sunlight: Vec<Gd<Sprite2D>>,
    blur: Gd<Control>,
    pub blur_timer: f32,
    flash_overlay: Gd<ColorRect>,
    pub flash_alpha: f32,
    battle_shade: Gd<ColorRect>,
    pub shake: f32,
    diagnostics: Option<DiagnosticLog>,
}
impl BattleEffects {
    pub fn new(
        front: Gd<Node2D>,
        assets: std::collections::BTreeMap<String, Gd<Texture2D>>,
        sunlight: Vec<Gd<Sprite2D>>,
        blur: Gd<Control>,
        flash_overlay: Gd<ColorRect>,
        battle_shade: Gd<ColorRect>,
    ) -> Self {
        Self {
            front,
            assets,
            sunlight,
            blur,
            flash_overlay,
            battle_shade,
            effects: vec![],
            blur_timer: 0.,
            flash_alpha: 0.,
            shake: 0.,
            diagnostics: None,
        }
    }
    pub fn enable_diagnostics(&mut self, log: Option<DiagnosticLog>) {
        self.diagnostics = log;
    }
    fn trace(&self, event: &str, details: Value) {
        if let Some(log) = &self.diagnostics {
            log.record("INFO", event, json!({"details": details}));
        }
    }
    pub fn len(&self) -> usize {
        self.effects.len()
    }
    pub fn layout(&mut self, top: Vector2, size: Vector2) {
        self.battle_shade.set_position(top);
        self.battle_shade.set_size(size);
        self.flash_overlay.set_position(top);
        self.flash_overlay.set_size(size);
    }
    pub fn update_lighting(&mut self, phase: BossPhase, dt: f32, elapsed: f32, finishing: bool) {
        self.blur_timer = (self.blur_timer - dt).max(0.0);
        self.blur.set_visible(self.blur_timer > 0.0 && !finishing);
        let brightness = match phase {
            BossPhase::Nesting => 0.0,
            BossPhase::BorrowingLight => 0.17,
            BossPhase::ScorchingSun => 0.35,
        };
        for (i, sun) in self.sunlight.iter_mut().enumerate() {
            sun.set_modulate(Color::from_rgba(
                1.0,
                0.84,
                0.52,
                brightness * (0.8 + 0.2 * (elapsed * 2.0 + i as f32).sin()),
            ));
        }
    }
    pub fn advance(&mut self, dt: f32, elapsed: f32, cinematic: bool) -> Vector2 {
        self.shake *= (-15.0 * dt).exp();
        let offset =
            Vector2::new((elapsed * 87.0).sin(), (elapsed * 113.0).cos() * 0.6) * self.shake;
        self.front.set_position(offset);
        self.battle_shade.set_color(Color::from_rgba(
            0.015,
            0.02,
            0.045,
            if cinematic { 0.6 } else { 0.0 },
        ));
        self.flash_alpha = (self.flash_alpha - dt * 1.8).max(0.0);
        self.flash_overlay
            .set_color(Color::from_rgba(1.0, 0.87, 0.63, self.flash_alpha));
        self.effects.retain_mut(|e| {
            e.age += dt;
            if e.age >= 0.0 {
                e.root.show();
                if let Some((start, end)) = e.travel {
                    let t = (e.age / e.duration).clamp(0.0, 1.0);
                    e.root.set_position(
                        start.lerp(end, t)
                            + Vector2::new(0.0, -30.0 * (std::f32::consts::PI * t).sin()),
                    );
                }
                if let Some(sprite) = &mut e.sprite {
                    sprite.set_frame(((e.age / e.duration) * 8.0).min(7.0) as i32);
                }
                e.root.set_modulate(Color::from_rgba(
                    1.0,
                    1.0,
                    1.0,
                    (1.0 - e.age / e.duration).max(0.0),
                ));
            }
            if e.age >= e.duration {
                e.root.queue_free();
                false
            } else {
                true
            }
        });
        offset
    }
    pub fn reset(&mut self) {
        for e in &mut self.effects {
            e.root.queue_free();
        }
        self.effects.clear();
        self.shake = 0.;
        self.flash_alpha = 0.;
    }
    pub fn ultimate_effect(&mut self) {
        // Ink fractures and five spectral tails share the model's impact schedule.
        for tail in 0..5 {
            let mut arc = Line2D::new_alloc();
            arc.set_width(8.0);
            arc.set_antialiased(true);
            arc.set_default_color(if tail % 2 == 0 {
                Color::from_rgb(0.42, 1.0, 0.88)
            } else {
                Color::from_rgb(1.0, 0.3, 0.48)
            });
            let mut points = PackedVector2Array::new();
            for i in 0..33 {
                let t = i as f32 / 32.;
                points.push(Vector2::new(
                    330. + t * 900.,
                    610. - (t * std::f32::consts::PI).sin() * (240. + tail as f32 * 58.)
                        + (t * 19. + tail as f32).sin() * 8.,
                ));
            }
            arc.set_points(&points);
            self.front.add_child(&arc);
            arc.hide();
            self.effects.push(Effect {
                root: arc.upcast(),
                age: -0.55 - tail as f32 * 0.07,
                duration: 1.65,
                sprite: None,
                travel: None,
            });
        }
        for (time, scale) in [(0.65, 2.8), (1.15, 3.8), (1.85, 7.0)] {
            self.sheet(BOSS + Vector2::new(0., -150.), "burst", scale, time);
        }
    }
    pub fn duel_clash(&mut self) {
        let center = Vector2::new(800., 460.);
        for (start, color) in [
            (Vector2::new(490., 500.), Color::from_rgb(0.35, 1., 0.82)),
            (Vector2::new(1090., 410.), Color::from_rgb(1., 0.6, 0.12)),
        ] {
            for layer in 0..3 {
                let mut arc = Line2D::new_alloc();
                arc.set_width([54., 24., 7.][layer]);
                arc.set_antialiased(true);
                arc.set_default_color(if layer == 2 {
                    Color::from_rgb(1., 0.96, 0.8)
                } else {
                    Color::from_rgba(
                        color.r,
                        color.g,
                        color.b,
                        if layer == 0 { 0.22 } else { 0.85 },
                    )
                });
                let points: Vec<_> = (0..25)
                    .map(|i| {
                        let t = i as f32 / 24.;
                        start.lerp(center, t)
                            + Vector2::new(0., (t * std::f32::consts::PI).sin() * -45.)
                    })
                    .collect();
                arc.set_points(&PackedVector2Array::from(points.as_slice()));
                self.front.add_child(&arc);
                self.effects.push(Effect {
                    root: arc.upcast(),
                    age: 0.,
                    duration: 2.4,
                    sprite: None,
                    travel: None,
                });
            }
        }
        for i in 0..6 {
            self.sheet(center, "burst", 3.0 + i as f32 * 0.35, i as f32 * 0.35);
            self.sheet(center, "wave", 4., i as f32 * 0.35);
        }
    }
    pub fn particles(&mut self, pos: Vector2, kind: &str, color: Color) {
        if self.effects.len() > 32 {
            self.trace(
                "vfx.budget_drop",
                json!({"kind":kind,"active_effects":self.effects.len()}),
            );
            return;
        }
        let mut node = GpuParticles2D::new_alloc();
        node.set_position(pos);
        node.set_amount(48);
        node.set_lifetime(0.6);
        node.set_one_shot(true);
        node.set_explosiveness_ratio(1.0);
        node.set_texture(self.assets.get(kind).unwrap());
        node.set_visibility_rect(Rect2::new(Vector2::splat(-250.0), Vector2::splat(500.0)));
        let mut material = ParticleProcessMaterial::new_gd();
        material.set_particle_flag(ParticleFlags::DISABLE_Z, true);
        material.set_direction(Vector3::new(0.0, -1.0, 0.0));
        material.set_spread(100.0);
        material.set_gravity(Vector3::new(0.0, 140.0, 0.0));
        material.set_param_min(Parameter::INITIAL_LINEAR_VELOCITY, 55.0);
        material.set_param_max(Parameter::INITIAL_LINEAR_VELOCITY, 300.0);
        material.set_param_min(Parameter::SCALE, 0.07);
        material.set_param_max(Parameter::SCALE, 0.35);
        material.set_color(color);
        node.set_process_material(&material);
        self.front.add_child(&node);
        node.set_emitting(true);
        self.effects.push(Effect {
            root: node.upcast(),
            age: 0.0,
            duration: 0.9,
            sprite: None,
            travel: None,
        });
    }
    pub fn sheet(&mut self, pos: Vector2, kind: &str, scale: f32, delay: f32) {
        let mut node = Sprite2D::new_alloc();
        node.set_texture_filter(godot::classes::canvas_item::TextureFilter::LINEAR);
        node.set_position(pos);
        node.set_scale(Vector2::splat(scale));
        node.set_hframes(4);
        node.set_vframes(2);
        node.set_texture(self.assets.get(kind).unwrap());
        node.set_visible(delay == 0.0);
        let mut material = godot::classes::CanvasItemMaterial::new_gd();
        material.set_blend_mode(godot::classes::canvas_item_material::BlendMode::ADD);
        node.set_material(&material);
        self.front.add_child(&node);
        self.effects.push(Effect {
            root: node.clone().upcast(),
            age: -delay,
            duration: 0.5,
            sprite: Some(node),
            travel: None,
        });
    }
    pub fn damage_number(&mut self, target: Target, damage: i32, blocked: i32) {
        let pos = if target == Target::Boss { BOSS } else { ALLY };
        let mut root = Node2D::new_alloc();
        root.set_position(pos + Vector2::new(-70.0, -200.0));
        root.set_z_index(80);
        self.front.add_child(&root);
        let value = if damage == 0 {
            format!("护盾 · {blocked}")
        } else {
            format!("-{damage}")
        };
        text(
            &mut root.clone().upcast(),
            "Damage",
            &value,
            Vector2::ZERO,
            Vector2::new(140.0, 50.0),
            30,
        );
        self.effects.push(Effect {
            root,
            age: 0.0,
            duration: 0.85,
            sprite: None,
            travel: Some((
                pos + Vector2::new(-70.0, -200.0),
                pos + Vector2::new(-70.0, -255.0),
            )),
        });
    }
    pub fn sound_wave(&mut self, pos: Vector2) {
        for i in 0..3 {
            let mut line = Line2D::new_alloc();
            line.set_position(pos);
            line.set_width(2.5);
            line.set_default_color(Color::from_rgb(0.9, 0.77, 0.48));
            let mut points = PackedVector2Array::new();
            for j in 0..49 {
                let a = j as f32 / 48.0 * std::f32::consts::TAU;
                points.push(Vector2::new(a.cos() * 80.0, a.sin() * 50.0));
            }
            line.set_points(&points);
            self.front.add_child(&line);
            line.set_scale(Vector2::splat(0.5 + i as f32 * 0.4));
            self.effects.push(Effect {
                root: line.upcast(),
                age: -(i as f32) * 0.1,
                duration: 0.6,
                sprite: None,
                travel: None,
            });
        }
    }
    pub fn gather_sunlight(&mut self) {
        for i in 0..8 {
            let start = self.sunlight[i].get_position();
            let end = BOSS + Vector2::new(0.0, -180.0);
            let mut sprite = Sprite2D::new_alloc();
            sprite.set_texture(self.assets.get("spark").unwrap());
            sprite.set_scale(Vector2::splat(0.24));
            sprite.set_position(start);
            sprite.hide();
            self.front.add_child(&sprite);
            self.effects.push(Effect {
                root: sprite.upcast(),
                age: -(i as f32) * 0.04,
                duration: 0.7,
                sprite: None,
                travel: Some((start, end)),
            });
        }
    }
    pub fn floating_message(&mut self, target: Target, message: &str, color: Color) {
        let origin =
            if target == Target::Boss { BOSS } else { ALLY } + Vector2::new(-160.0, -330.0);
        let mut root = Node2D::new_alloc();
        root.set_position(origin);
        root.set_z_index(100);
        self.front.add_child(&root);
        let mut label = text(
            &mut root.clone().upcast(),
            "Feedback",
            message,
            Vector2::ZERO,
            Vector2::new(320.0, 48.0),
            25,
        );
        label.add_theme_color_override("font_color", color);
        self.effects.push(Effect {
            root,
            age: 0.0,
            duration: 1.0,
            sprite: None,
            travel: Some((origin, origin + Vector2::new(0.0, -38.0))),
        });
    }
    pub fn impact_shape(&mut self, target: Target, style: u8, strong: bool) {
        let pos = if target == Target::Boss { BOSS } else { ALLY } + Vector2::new(0.0, -145.0);
        let color = if target == Target::Boss {
            Color::from_rgb(1.0, 0.88, 0.48)
        } else {
            Color::from_rgb(1.0, 0.45, 0.16)
        };
        let mut root = Node2D::new_alloc();
        root.set_position(pos);
        root.set_z_index(50);
        self.front.add_child(&root);
        for layer in 0..3 {
            let mut line = Line2D::new_alloc();
            line.set_width(if layer == 0 { 18.0 } else { 6.0 });
            line.set_default_color(if layer == 2 { Color::WHITE } else { color });
            line.set_antialiased(true);
            let mut points = PackedVector2Array::new();
            if style == 1 || style == 4 || style == 5 {
                let r = if strong { 145.0 } else { 85.0 } + layer as f32 * 19.0;
                for i in 0..49 {
                    let a = i as f32 / 48.0 * std::f32::consts::TAU;
                    points.push(Vector2::new(a.cos() * r, a.sin() * r * 0.68));
                }
            } else {
                let extent = if style == 2 { 270.0 } else { 125.0 };
                for i in 0..17 {
                    let t = i as f32 / 16.0;
                    points.push(Vector2::new(
                        (t - 0.5) * extent * 2.0,
                        (t - 0.5) * -140.0
                            + layer as f32 * 29.0
                            + (t * std::f32::consts::PI).sin()
                                * if style == 2 { -85.0 } else { 25.0 },
                    ));
                }
            }
            line.set_points(&points);
            root.add_child(&line);
        }
        self.effects.push(Effect {
            root,
            age: 0.0,
            duration: if strong { 0.38 } else { 0.23 },
            sprite: None,
            travel: None,
        });
        if style == 5 && strong {
            self.sheet(pos, "burst", 4.2, 0.0);
            if target == Target::Ally {
                self.sheet(Vector2::new(800.0, 460.0), "sunfire", 7.0, 0.0);
            }
            let mut slash = Line2D::new_alloc();
            slash.set_width(14.0);
            slash.set_default_color(Color::from_rgb(1.0, 0.94, 0.68));
            slash.set_antialiased(true);
            slash.set_points(&PackedVector2Array::from(&[
                Vector2::new(140.0, 650.0),
                Vector2::new(800.0, 450.0),
                Vector2::new(1480.0, 230.0),
            ]));
            self.front.add_child(&slash);
            self.effects.push(Effect {
                root: slash.upcast(),
                age: 0.0,
                duration: 0.22,
                sprite: None,
                travel: None,
            });
            self.particles(pos, "spark", Color::from_rgb(1.0, 0.7, 0.2));
            self.fracture_stage();
        }
        self.shake = self.shake.max(if strong { 16.0 } else { 5.0 });
        self.flash_alpha = self.flash_alpha.max(if strong { 0.24 } else { 0.055 });
    }
    pub fn fracture_stage(&mut self) {
        let mut root = Node2D::new_alloc();
        root.set_z_index(45);
        self.front.add_child(&root);
        for band in 0..3 {
            let mut strike = Line2D::new_alloc();
            strike.set_antialiased(true);
            strike.set_width(26.0 - band as f32 * 8.0);
            strike.set_default_color(match band {
                0 => Color::from_rgb(0.08, 0.12, 0.18),
                1 => Color::from_rgb(0.92, 0.3, 0.55),
                _ => Color::from_rgb(0.68, 1.0, 0.89),
            });
            let mut fracture = PackedVector2Array::new();
            for i in 0..57 {
                let t = i as f32 / 56.;
                fracture.push(Vector2::new(
                    420. + 1040. * t,
                    80. + 580. * t + (t * std::f32::consts::PI).sin() * (t * 65.).sin() * 30.,
                ));
            }
            strike.set_points(&fracture);
            root.add_child(&strike);
        }
        for index in 0..24 {
            let a = index as f32 * 2.399;
            let r = 95. + (index % 6) as f32 * 28.;
            let p = BOSS + Vector2::new(a.cos() * r, -145. + a.sin() * r * 0.75);
            let mut shard = godot::classes::Polygon2D::new_alloc();
            shard.set_polygon(&PackedVector2Array::from(&[
                p,
                p + Vector2::new(14., -38.),
                p + Vector2::new(34., 3.),
                p + Vector2::new(5., 16.),
            ]));
            shard.set_color(if index % 3 == 0 {
                Color::from_rgb(0.75, 0.95, 0.87)
            } else {
                Color::from_rgb(0.09, 0.14, 0.2)
            });
            root.add_child(&shard);
        }
        self.effects.push(Effect {
            root,
            age: 0.,
            duration: 0.65,
            sprite: None,
            travel: None,
        });
    }
}
