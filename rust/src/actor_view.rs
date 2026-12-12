//! Character animation and decorative reaction movement only.
use godot::{
    classes::{AnimationPlayer, Control, Node2D, PackedScene, Sprite2D},
    prelude::*,
};

pub(crate) struct Actor {
    pub(crate) player: Gd<AnimationPlayer>,
    pub(crate) sprite: Gd<Sprite2D>,
    timer: f32,
    pub(crate) flash: f32,
    pub(crate) root: Gd<Node2D>,
    home: Vector2,
    pub(crate) motion: f32,
    pub(crate) kick: f32,
    pub(crate) style: u8,
    actor_age: f32,
    authored_timing: bool,
}
pub(crate) fn actor(stage: &mut Gd<Control>, name: &str, slot: Vector2) -> Actor {
    actor_resource(
        stage,
        &format!("res://scenes/creatures/{name}.tscn"),
        name,
        slot,
    )
}
pub(crate) fn actor_resource(
    stage: &mut Gd<Control>,
    path: &str,
    name: &str,
    slot: Vector2,
) -> Actor {
    let scene = load::<PackedScene>(path);
    let mut node = scene.instantiate_as::<Node2D>();
    node.set_name(name);
    node.set_position(slot);
    node.set_z_index(20);
    stage.add_child(&node);
    let mut sprite: Gd<Sprite2D> = node.get_node_as("Sprite");
    let authored_timing = path.contains("zheng_young")
        || path.contains("zheng_duel")
        || path.contains("jinwu_final")
        || path.contains("zheng_cub");
    if authored_timing {
        sprite.set_texture_filter(godot::classes::canvas_item::TextureFilter::LINEAR_WITH_MIPMAPS);
    }
    Actor {
        player: node.get_node_as("Animator"),
        sprite,
        timer: 0.0,
        flash: 0.0,
        root: node.clone(),
        home: slot,
        motion: 0.0,
        kick: 0.0,
        style: 0,
        actor_age: 0.0,
        authored_timing,
    }
}
impl Actor {
    pub(crate) fn play(&mut self, name: &str) {
        self.actor_age = 0.0;
        self.motion = match name {
            "horn" | "pounce" => 95.0,
            "claw" => 38.0,
            "sweep" | "flurry" => 55.0,
            _ => 0.0,
        };
        self.player.set_speed_scale(
            if self.authored_timing
                || matches!(name, "idle" | "idle2" | "idle3" | "victory" | "defeat")
            {
                1.0
            } else {
                1.35
            },
        );
        self.player.play_ex().name(name).done();
        self.player.advance(0.0);
        self.timer =
            self.player.get_current_animation_length() as f32 / self.player.get_speed_scale();
    }
    pub(crate) fn tick(&mut self, dt: f32, idle: &str, finished: bool) {
        self.actor_age += dt;
        self.kick *= (-12.0 * dt).exp();
        let direction = if self.home.x < 800.0 { 1.0 } else { -1.0 };
        let t = (self.actor_age / 0.6).clamp(0.0, 1.0);
        let advance = (std::f32::consts::PI * t).sin() * self.motion;
        self.root.set_position(
            self.home
                + Vector2::new(
                    direction * (advance - self.kick),
                    if self.style == 1 {
                        -self.kick.abs() * 0.3
                    } else {
                        0.0
                    },
                ),
        );
        self.root
            .set_rotation(direction * self.kick * if self.style == 2 { 0.006 } else { 0.002 });
        self.flash = (self.flash - dt).max(0.0);
        self.sprite.set_modulate(if self.flash > 0.0 {
            Color::from_rgb(1.8, 1.5, 1.3)
        } else {
            Color::WHITE
        });
        if self.timer > 0.0 {
            self.timer -= dt;
            if self.timer <= 0.0 && !finished {
                self.player.set_speed_scale(1.0);
                self.player.play_ex().name(idle).done();
            }
        }
        if !finished && self.timer <= 0.0 && self.player.get_current_animation() != idle {
            self.player.set_speed_scale(1.0);
            self.player.play_ex().name(idle).done();
        }
    }
}
