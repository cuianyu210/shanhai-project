use crate::cards::{CardKind, GrowthStage};
use crate::choice_ui::ChoiceUi;
use crate::combat::*;
use crate::diagnostics::DiagnosticLog;
use crate::feedback_audio::FeedbackAudio;
use crate::guidance_ui::{Gesture, GuidanceUi, SettingsUi};
use crate::move_list_ui::MoveListUi;
use crate::status_ui::{UnitUi, counts};
use crate::targeting::{TargetRegion, hit_enemy};
use crate::{card_view, pile_ui::PileUi};
use godot::classes::control::MouseFilter;
use godot::classes::particle_process_material::{Parameter, ParticleFlags};
use godot::classes::{
    AnimationPlayer, Button, ColorRect, Control, GpuParticles2D, InputEvent, InputEventMouseButton,
    InputEventMouseMotion, Label, Line2D, Node, Node2D, PackedScene, ParticleProcessMaterial,
    RichTextLabel, Sprite2D, StyleBoxFlat, Texture2D,
};
use godot::global::{HorizontalAlignment, MouseButton};
use godot::prelude::*;
use serde_json::{Value, json};

const ROOM: &str = "StageLayer/CombatRoom";
const ALLY: Vector2 = Vector2::new(480.0, 650.0);
const BOSS: Vector2 = Vector2::new(1120.0, 650.0);
const CARD_DEAL_DURATION: f32 = 0.34;
const CARD_DEAL_STAGGER: f32 = 0.12;
const CARD_DEAL_START_SCALE: f32 = 0.26;

struct CardView {
    id: u64,
    node: Gd<Control>,
    deal: Option<CardDeal>,
}
#[derive(Clone, Copy)]
struct CardDeal {
    start: Vector2,
    elapsed: f32,
    delay: f32,
}
struct Actor {
    player: Gd<AnimationPlayer>,
    sprite: Gd<Sprite2D>,
    timer: f32,
    flash: f32,
    root: Gd<Node2D>,
    home: Vector2,
    motion: f32,
    kick: f32,
    style: u8,
    actor_age: f32,
}
struct Effect {
    root: Gd<Node2D>,
    age: f32,
    duration: f32,
    sprite: Option<Gd<Sprite2D>>,
    travel: Option<(Vector2, Vector2)>,
}
struct CardFlight {
    node: Gd<Control>,
    start: Vector2,
    age: f32,
}
struct Press {
    id: u64,
    origin: Vector2,
    grab: Vector2,
    moved: bool,
}

pub struct BattleView {
    actor_stage: GrowthStage,
    stage: Gd<Control>,
    hud: Gd<Control>,
    hand: Gd<Control>,
    front: Gd<Node2D>,
    cards: Vec<CardView>,
    card_scene: Gd<PackedScene>,
    ally: Actor,
    boss: Actor,
    ally_ui: UnitUi,
    boss_ui: UnitUi,
    energy: Gd<Label>,
    energy_display: Gd<Control>,
    energy_orb: Gd<godot::classes::TextureRect>,
    energy_flow: Gd<godot::classes::TextureRect>,
    previous_energy: Option<u8>,
    energy_gain_pulse: f32,
    energy_spend_pulse: f32,
    intent: Gd<RichTextLabel>,
    draw: Gd<Button>,
    discard: Gd<Button>,
    end_turn: Gd<Button>,
    arrow: Gd<Line2D>,
    area: Gd<Line2D>,
    held: Option<Press>,
    aimed: Option<u64>,
    effects: Vec<Effect>,
    flights: Vec<CardFlight>,
    sunlight: Vec<Gd<Sprite2D>>,
    blur: Gd<Control>,
    blur_timer: f32,
    finishing: Option<(BattleResult, f32)>,
    veil: Gd<ColorRect>,
    ending: Gd<Label>,
    assets: std::collections::BTreeMap<String, Gd<Texture2D>>,
    elapsed: f32,
    diagnostics: Option<DiagnosticLog>,
    last_pointer_trace: f32,
    logged_hover: Option<u64>,
    ending_logged: bool,
    pub piles: PileUi,
    ultimate_remaining: f32,
    pending_finish: Option<BattleResult>,
    tutorial_end_pose: bool,
    battle_shade: Gd<ColorRect>,
    inspector: Gd<Control>,
    inspector_text: Gd<Label>,
    pinned: Option<(Target, usize)>,
    audio: FeedbackAudio,
    shake: f32,
    flash_overlay: Gd<ColorRect>,
    flash_alpha: f32,
    source_style: u8,
    combo_hit: u8,
    pub choice: ChoiceUi,
    target_glow: Gd<Line2D>,
    enemy_regions: Vec<TargetRegion>,
    event_pointer: Option<Vector2>,
    guidance: GuidanceUi,
    settings: SettingsUi,
    move_list: MoveListUi,
    rejected: Option<(u64, f32)>,
    energy_feedback: f32,
}

pub(crate) fn text(
    parent: &mut Gd<Node>,
    name: &str,
    value: &str,
    pos: Vector2,
    size: Vector2,
    font: i32,
) -> Gd<Label> {
    let mut label = Label::new_alloc();
    label.set_name(name);
    label.set_text(value);
    label.set_position(pos);
    label.set_size(size);
    label.set_horizontal_alignment(HorizontalAlignment::CENTER);
    label.set_mouse_filter(MouseFilter::IGNORE);
    label.add_theme_font_size_override("font_size", font);
    label.add_theme_color_override("font_color", Color::from_html("#f4dfaf").unwrap());
    label.add_theme_color_override("font_shadow_color", Color::from_html("#142a2c").unwrap());
    label.add_theme_constant_override("shadow_offset_y", 2);
    parent.add_child(&label);
    label
}
pub(crate) fn rect(
    parent: &mut Gd<Node>,
    pos: Vector2,
    size: Vector2,
    color: Color,
) -> Gd<ColorRect> {
    let mut node = ColorRect::new_alloc();
    node.set_position(pos);
    node.set_size(size);
    node.set_color(color);
    node.set_mouse_filter(MouseFilter::IGNORE);
    parent.add_child(&node);
    node
}
pub(crate) fn ignore_mouse(node: &Gd<Node>) {
    if let Ok(mut c) = node.clone().try_cast::<Control>() {
        c.set_mouse_filter(MouseFilter::IGNORE);
    }
    for child in node.get_children().iter_shared() {
        ignore_mouse(&child);
    }
}
fn actor(stage: &mut Gd<Control>, name: &str, slot: Vector2) -> Actor {
    let scene = load::<PackedScene>(&format!("res://scenes/creatures/{name}.tscn"));
    let mut node = scene.instantiate_as::<Node2D>();
    node.set_name(name);
    node.set_position(slot);
    node.set_z_index(20);
    stage.add_child(&node);
    Actor {
        player: node.get_node_as("Animator"),
        sprite: node.get_node_as("Sprite"),
        timer: 0.0,
        flash: 0.0,
        root: node.clone(),
        home: slot,
        motion: 0.0,
        kick: 0.0,
        style: 0,
        actor_age: 0.0,
    }
}
impl Actor {
    fn play(&mut self, name: &str) {
        self.actor_age = 0.0;
        self.motion = match name {
            "horn" | "pounce" => 95.0,
            "claw" => 38.0,
            "sweep" | "flurry" => 55.0,
            _ => 0.0,
        };
        self.player.set_speed_scale(
            if matches!(name, "idle" | "idle2" | "idle3" | "victory" | "defeat") {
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
    fn tick(&mut self, dt: f32, idle: &str, finished: bool) {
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
                self.player.play_ex().name(idle).done();
            }
        }
        if !finished && self.timer <= 0.0 && self.player.get_current_animation() != idle {
            self.player.play_ex().name(idle).done();
        }
    }
}
impl BattleView {
    fn set_ally_form(&mut self, stage: GrowthStage) {
        if self.actor_stage == stage {
            return;
        }
        self.ally.player.stop();
        self.stage.remove_child(&self.ally.root);
        self.ally.root.queue_free();
        self.ally = actor(
            &mut self.stage,
            if stage == GrowthStage::Two {
                "zheng_stage2"
            } else {
                "zheng"
            },
            ALLY,
        );
        self.ally.root.set_name("zheng");
        self.actor_stage = stage;
        self.ally.play("idle");
    }
    fn start_ending(&mut self, result: BattleResult) {
        self.audio.stop();
        self.intent.hide();
        self.piles.close();
        self.finishing = Some((result, 0.0));
        self.cancel_reason("battle_finished");
        self.end_turn.set_disabled(true);
        self.ally.play(if result == BattleResult::Victory {
            "victory"
        } else {
            "defeat"
        });
        self.boss.play(if result == BattleResult::Victory {
            "defeat"
        } else {
            "rest"
        });
    }
    fn ultimate_effect(&mut self) {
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
    pub fn new(root: &mut Gd<Node2D>) -> Self {
        let room = root.get_node_as::<Control>(ROOM);
        let mut stage = room.get_node_as::<Control>("CombatSceneContainer");
        let mut wash = Sprite2D::new_alloc();
        wash.set_name("InkAtmosphere");
        wash.set_texture(&load::<Texture2D>(
            "res://images/backgrounds/tanggu/ink_wash.svg",
        ));
        wash.set_centered(false);
        wash.set_position(Vector2::new(-640., -360.));
        wash.set_z_index(8);
        stage.add_child(&wash);
        for p in ["AllyContainer/PreviewGuide", "EnemyContainer/PreviewGuide"] {
            stage.get_node_as::<Control>(p).hide();
        }
        stage.set_theme(&load::<godot::classes::Theme>(
            "res://themes/combat/combat_theme.tres",
        ));
        let hud = room.get_node_as::<Control>("CombatUi");
        for p in [
            "HandAnchor/PreviewHand",
            "AllyStatus",
            "EnemyStatus",
            "PreviewBadge",
            "PhasePanel",
            "HandCaption",
        ] {
            hud.get_node_as::<Control>(p).hide();
        }
        let mut end_turn = hud.get_node_as::<Button>("EndTurnButton");
        end_turn.set_disabled(false);
        end_turn.set_text("结束回合");
        end_turn.connect("pressed", &root.callable("on_end_turn"));
        let mut parent = stage.clone().upcast::<Node>();
        let intent = rich(
            &mut parent,
            "BossIntent",
            "",
            Vector2::new(925.0, 278.0),
            Vector2::new(420.0, 50.0),
            21,
        );
        let ally = actor(&mut stage, "zheng", ALLY);
        let boss = actor(&mut stage, "jinwu", BOSS);
        let ally_ui = UnitUi::new(&mut stage, Vector2::new(350.0, 386.0), true);
        let boss_ui = UnitUi::new(&mut stage, Vector2::new(990.0, 330.0), false);
        let mut front = Node2D::new_alloc();
        front.set_name("FrontBattleEffects");
        front.set_z_index(30);
        stage.add_child(&front);
        let mut arrow = Line2D::new_alloc();
        arrow.set_name("TargetArrow");
        arrow.set_width(4.0);
        arrow.set_default_color(Color::from_rgb(0.95, 0.84, 0.5));
        arrow.set_z_index(150);
        stage.add_child(&arrow);
        let mut area = Line2D::new_alloc();
        area.set_name("DebugPlayArea");
        area.set_width(2.0);
        area.set_default_color(Color::from_rgba(0.95, 0.8, 0.4, 0.7));
        area.set_z_index(110);
        stage.add_child(&area);
        area.set_points(&PackedVector2Array::from(&[
            Vector2::new(655.0, 365.0),
            Vector2::new(945.0, 365.0),
            Vector2::new(945.0, 625.0),
            Vector2::new(655.0, 625.0),
            Vector2::new(655.0, 365.0),
        ]));
        area.hide();
        let mut overlay = Control::new_alloc();
        overlay.set_name("DemoEnding");
        overlay.set_z_index(300);
        let mut room_copy = room.clone();
        room_copy.add_child(&overlay);
        overlay.set_anchors_and_offsets_preset(godot::classes::control::LayoutPreset::FULL_RECT);
        overlay.set_mouse_filter(MouseFilter::IGNORE);
        let mut overlay_node = overlay.clone().upcast::<Node>();
        let mut veil = rect(
            &mut overlay_node,
            Vector2::ZERO,
            Vector2::new(1600.0, 900.0),
            Color::from_rgba(0.02, 0.05, 0.06, 0.0),
        );
        veil.set_anchors_and_offsets_preset(godot::classes::control::LayoutPreset::FULL_RECT);
        let mut ending = text(
            &mut overlay_node,
            "EndText",
            "游戏 Demo 结束\n\n后续开发中",
            Vector2::new(400.0, 370.0),
            Vector2::new(800.0, 180.0),
            36,
        );
        ending.set_anchors_and_offsets_preset(godot::classes::control::LayoutPreset::CENTER);
        ending.set_position(Vector2::new(400.0, 370.0));
        ending.set_size(Vector2::new(800.0, 180.0));
        ending.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.0));
        let mut assets = std::collections::BTreeMap::new();
        for name in [
            "spark", "mote", "dust", "feather", "claw", "burst", "shield", "wave", "sunfire",
        ] {
            assets.insert(
                name.to_owned(),
                load::<Texture2D>(&format!("res://images/vfx/{name}.png")),
            );
        }
        let sun_texture = load::<Texture2D>("res://images/backgrounds/tanggu/sun.svg");
        let mut sunlight = Vec::new();
        for pos in [
            Vector2::new(1212.0, 64.0),
            Vector2::new(985.0, 210.0),
            Vector2::new(1070.0, 240.0),
            Vector2::new(1140.0, 280.0),
            Vector2::new(1230.0, 230.0),
            Vector2::new(1360.0, 210.0),
            Vector2::new(1470.0, 190.0),
            Vector2::new(1550.0, 270.0),
            Vector2::new(1430.0, 330.0),
            Vector2::new(1310.0, 355.0),
        ] {
            let mut sun = Sprite2D::new_alloc();
            sun.set_texture(&sun_texture);
            sun.set_position(pos);
            sun.set_scale(Vector2::splat(1.6));
            sun.set_z_index(9);
            sun.set_modulate(Color::from_rgba(1.0, 0.8, 0.4, 0.0));
            stage.add_child(&sun);
            sunlight.push(sun);
        }
        let guidance = GuidanceUi::new(&mut stage);
        let settings = SettingsUi::new(&mut room.clone(), root);
        let move_list = MoveListUi::new(&mut room.clone(), root);
        let mut parent = stage.clone().upcast::<Node>();
        let audio = FeedbackAudio::new(&mut parent);
        let mut inspector = Control::new_alloc();
        inspector.set_name("StatusInspector");
        inspector.set_position(Vector2::new(500.0, 270.0));
        inspector.set_z_index(180);
        inspector.set_mouse_filter(MouseFilter::IGNORE);
        stage.add_child(&inspector);
        let mut ip = inspector.clone().upcast::<Node>();
        let mut inspector_background = rect(
            &mut ip,
            Vector2::ZERO,
            Vector2::new(350.0, 150.0),
            Color::from_rgba(0.015, 0.04, 0.06, 0.97),
        );
        inspector_background.set_name("Background");
        let mut inspector_text = text(
            &mut ip,
            "Detail",
            "",
            Vector2::new(16.0, 12.0),
            Vector2::new(322.0, 126.0),
            19,
        );
        inspector_text.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
        inspector_text.set_horizontal_alignment(HorizontalAlignment::LEFT);
        inspector_text.add_theme_color_override("font_shadow_color", Color::TRANSPARENT_BLACK);
        inspector.hide();
        let mut flash_overlay = rect(
            &mut parent,
            Vector2::ZERO,
            Vector2::new(1600.0, 900.0),
            Color::from_rgba(1.0, 0.85, 0.55, 0.0),
        );
        flash_overlay.set_z_index(90);
        let choice = ChoiceUi::new(&mut stage, root);
        let piles = PileUi::new(&mut stage, root);
        let mut battle_shade = rect(
            &mut stage.clone().upcast(),
            Vector2::ZERO,
            Vector2::new(1600., 900.),
            Color::from_rgba(0.01, 0.015, 0.04, 0.0),
        );
        battle_shade.set_z_index(12);
        let mut target_glow = Line2D::new_alloc();
        target_glow.set_name("TargetHighlight");
        target_glow.set_width(3.0);
        target_glow.set_z_index(140);
        target_glow.set_default_color(Color::from_rgb(0.5, 1.0, 0.75));
        stage.add_child(&target_glow);
        let enemy_regions = vec![TargetRegion {
            id: 1,
            rect: [950., 320., 340., 340.],
            anchor: [1120., 490.],
        }];
        for (path, key) in [("DrawPileButton", "draw"), ("DiscardPileButton", "discard")] {
            let mut b = hud.get_node_as::<Button>(path);
            b.set_disabled(false);
            b.connect(
                "pressed",
                &root.callable(if path == "DrawPileButton" {
                    "on_draw_pile"
                } else {
                    "on_discard_pile"
                }),
            );
            b.set_button_icon(&load::<Texture2D>(&format!(
                "res://images/status/{key}.svg"
            )));
            b.set_expand_icon(true);
            b.add_theme_constant_override("icon_max_width", 30);
            b.add_theme_font_size_override("font_size", 20);
            for (state, alpha) in [
                ("normal", 0.38),
                ("hover", 0.85),
                ("pressed", 0.95),
                ("disabled", 0.22),
            ] {
                let mut style = StyleBoxFlat::new_gd();
                style.set_bg_color(Color::from_rgba(0.025, 0.07, 0.09, alpha));
                style.set_border_color(Color::from_rgba(0.44, 0.7, 0.63, alpha * 0.65));
                style.set_border_width_all(1);
                style.set_corner_radius_all(8);
                style.set_content_margin_all(10.);
                b.add_theme_stylebox_override(state, &style);
            }
        }
        Self {
            actor_stage: GrowthStage::One,
            stage,
            hud: hud.clone(),
            hand: hud.get_node_as("HandAnchor"),
            front,
            cards: vec![],
            card_scene: load("res://scenes/cards/card.tscn"),
            ally,
            boss,
            ally_ui,
            boss_ui,
            energy: hud.get_node_as("EnergyDisplay/EnergyCounter"),
            energy_display: hud.get_node_as("EnergyDisplay"),
            energy_orb: hud.get_node_as("EnergyDisplay/Icon"),
            energy_flow: hud.get_node_as("EnergyDisplay/Flow"),
            previous_energy: None,
            energy_gain_pulse: 0.,
            energy_spend_pulse: 0.,
            intent,
            draw: hud.get_node_as("DrawPileButton"),
            discard: hud.get_node_as("DiscardPileButton"),
            end_turn,
            arrow,
            area,
            held: None,
            aimed: None,
            effects: vec![],
            flights: vec![],
            sunlight,
            blur: room.get_node_as("RadialBlur"),
            blur_timer: 0.0,
            finishing: None,
            veil,
            ending,
            assets,
            elapsed: 0.0,
            diagnostics: None,
            last_pointer_trace: -1.0,
            logged_hover: None,
            ending_logged: false,
            piles,
            ultimate_remaining: 0.0,
            pending_finish: None,
            tutorial_end_pose: false,
            battle_shade,
            inspector,
            inspector_text,
            pinned: None,
            audio,
            shake: 0.0,
            flash_overlay,
            flash_alpha: 0.0,
            source_style: 0,
            combo_hit: 0,
            choice,
            target_glow,
            enemy_regions,
            event_pointer: None,
            guidance,
            settings,
            move_list,
            rejected: None,
            energy_feedback: 0.,
        }
    }

    pub fn enable_diagnostics(&mut self, log: Option<DiagnosticLog>) {
        self.diagnostics = log;
        self.trace("ui.ready",json!({"target_regions":{"Ally":[310,400,335,260],"Boss":[950,320,340,340],"PlayArea":[655,365,290,260]}}));
    }
    pub fn diagnostic_state(&self) -> Value {
        let pointer = self.pointer_in(&self.hand);
        let stage_pointer = self.pointer_in(&self.stage);
        let cards:Vec<_>=self.cards.iter().map(|c|{
            let p=c.node.get_position();let scale=c.node.get_scale();
            json!({"id":c.id,"position":[p.x,p.y],"scale":[scale.x,scale.y],"angle":c.node.get_rotation(),"z":c.node.get_z_index()})
        }).collect();
        let stage = self.stage.get_global_position();
        let hand = self.hand.get_global_position();
        json!({"hand_pointer":[pointer.x,pointer.y],"stage_pointer":[stage_pointer.x,stage_pointer.y],
            "stage_origin":[stage.x,stage.y],"hand_origin":[hand.x,hand.y],
            "pressed_card":self.held.as_ref().map(|h|h.id),"dragging":self.held.as_ref().is_some_and(|h|h.moved),"aimed_card":self.aimed,
            "cards":cards,"effects":self.effects.len(),"flights":self.flights.len(),
            "ally_animation":self.ally.player.get_current_animation().to_string(),"boss_animation":self.boss.player.get_current_animation().to_string(),
            "ending":self.finishing.map(|(result,time)|json!({"result":result,"elapsed":time})),
            "settings_open":self.settings.is_open(),"move_list_open":self.move_list.is_open(),"rejected_card":self.rejected.map(|(id,_)|id),"energy_feedback":self.energy_feedback,
            "arrow_points":self.arrow.get_point_count(),"end_button_disabled":self.end_turn.is_disabled()})
    }
    fn trace(&self, event: &str, data: Value) {
        if let Some(log) = &self.diagnostics {
            log.record(
                "INFO",
                event,
                json!({"details":data,"ui":self.diagnostic_state()}),
            );
        }
    }
    fn cancel_reason(&mut self, reason: &str) {
        if self.held.is_some() || self.aimed.is_some() {
            self.trace("input.cancel", json!({"reason":reason}));
        }
        self.held = None;
        self.aimed = None;
        self.arrow.clear_points();
        self.area.hide();
    }

    fn target_at(&self, kind: CardKind) -> Option<Target> {
        let p = self.pointer_in(&self.stage);
        if kind.target() == Target::Boss {
            return hit_enemy(&self.enemy_regions, [p.x, p.y])
                .filter(|r| r.id == 1)
                .map(|_| Target::Boss);
        }
        let (pos, size, target) = match kind.target() {
            Target::Boss => (
                Vector2::new(950.0, 320.0),
                Vector2::new(340.0, 340.0),
                Target::Boss,
            ),
            Target::Ally => (
                Vector2::new(655.0, 365.0),
                Vector2::new(290.0, 260.0),
                Target::Ally,
            ),
            Target::PlayArea => (
                Vector2::new(655.0, 365.0),
                Vector2::new(290.0, 260.0),
                Target::PlayArea,
            ),
        };
        Rect2::new(pos, size).contains_point(p).then_some(target)
    }
    fn hit_card(&self) -> Option<u64> {
        let pointer = self.pointer_in(&self.hand);
        self.cards
            .iter()
            .filter(|c| c.deal.is_none() && c.node.is_visible_in_tree())
            .filter(|c| {
                let local = (pointer - c.node.get_position()).rotated(-c.node.get_rotation())
                    / c.node.get_scale();
                local.x.abs() <= 150.0 && local.y.abs() <= 211.0
            })
            .max_by_key(|c| c.node.get_z_index())
            .map(|c| c.id)
    }
    pub fn cancel(&mut self) {
        self.cancel_reason("focus_lost");
    }
    fn pointer_in(&self, node: &Gd<Control>) -> Vector2 {
        self.event_pointer
            .map(|p| node.get_global_transform_with_canvas().affine_inverse() * p)
            .unwrap_or_else(|| node.get_local_mouse_position())
    }
    pub fn input(&mut self, event: Gd<InputEvent>, battle: &mut DemoCombat) {
        self.event_pointer = if let Ok(b) = event.clone().try_cast::<InputEventMouseButton>() {
            Some(b.get_position())
        } else if let Ok(m) = event.clone().try_cast::<InputEventMouseMotion>() {
            Some(m.get_position())
        } else {
            None
        };
        self.input_event(event, battle);
        self.event_pointer = None;
    }
    fn input_event(&mut self, event: Gd<InputEvent>, battle: &mut DemoCombat) {
        if self.piles.is_open() || self.overlay_open() {
            return;
        }
        if battle.snapshot().pending_choice.is_some() {
            self.cancel_reason("choice_pending");
            return;
        }
        if self.finishing.is_some() {
            if event.clone().try_cast::<InputEventMouseButton>().is_ok() {
                self.trace(
                    "input.ignored_after_finish",
                    json!({"input_id":format!("{:?}",event.instance_id())}),
                );
            }
            return;
        }
        if let Ok(button) = event.clone().try_cast::<InputEventMouseButton>() {
            self.trace("input.unhandled_button",json!({"input_id":format!("{:?}",event.instance_id()),"button":button.get_button_index().ord(),"pressed":button.is_pressed(),"hit_card":self.hit_card(),"battle":battle.diagnostic_state()}));
            if button.get_button_index() == MouseButton::RIGHT && button.is_pressed() {
                self.audio.play(1);
                self.cancel_reason("right_button");
                return;
            }
            if button.get_button_index() != MouseButton::LEFT {
                return;
            }
            if button.is_pressed() {
                if let Some(id) = self.aimed {
                    self.trace("input.aim_confirm",json!({"card_id":id,"target":battle.card_kind(id).and_then(|k|self.target_at(k))}));
                    if let Some(kind) = battle.card_kind(id)
                        && let Some(target) = self.target_at(kind)
                    {
                        self.submit(battle, id, target);
                        return;
                    }
                    if let Some(card) = self.hit_card() {
                        self.trace("input.aim_reselect", json!({"from":id,"to":card}));
                        self.aimed = None;
                        self.begin_card_drag(card, battle);
                    }
                } else if let Some(card) = self.hit_card()
                    && !battle.snapshot().reserved_cards.contains(&card)
                {
                    self.begin_card_drag(card, battle);
                }
            } else if let Some(mut press) = self.held.take()
                && let Some(kind) = battle.card_kind(press.id)
            {
                press.moved |= self.pointer_in(&self.hand).distance_to(press.origin) > 8.0;
                self.trace("input.release",json!({"card_id":press.id,"card":kind.name(),"moved":press.moved,"expected_target":kind.target(),"target":self.target_at(kind)}));
                if press.moved {
                    if let Some(target) = self.target_at(kind) {
                        self.submit(battle, press.id, target);
                    } else {
                        self.reject_card(press.id, false);
                        self.cancel_reason("invalid_attack_drop");
                    }
                }
            }
        } else if event.try_cast::<InputEventMouseMotion>().is_ok() {
            let p = self.pointer_in(&self.hand);
            let was_dragging = self.held.as_ref().is_some_and(|h| h.moved);
            if let Some(held) = &mut self.held
                && p.distance_to(held.origin) > 8.0
            {
                held.moved = true;
            }
            if !was_dragging && self.held.as_ref().is_some_and(|h| h.moved) {
                self.trace("input.drag_started", json!({}));
            }
            if (self.held.is_some() || self.aimed.is_some())
                && self.elapsed - self.last_pointer_trace >= 0.2
            {
                self.last_pointer_trace = self.elapsed;
                self.trace("input.pointer_sample", json!({"hit_card":self.hit_card()}));
            }
        }
    }
    pub fn begin_card_drag(&mut self, id: u64, battle: &DemoCombat) -> bool {
        if self.piles.is_open()
            || self.overlay_open()
            || self.finishing.is_some()
            || !battle.can_begin_card_drag(id)
        {
            self.trace(
                "input.drag_blocked",
                json!({"card_id":id,"tutorial":battle.snapshot().tutorial}),
            );
            if !self.overlay_open() && !self.piles.is_open() {
                self.reject_card(id, false);
            }
            return false;
        }
        let p = self.pointer_in(&self.hand);
        if let Some(c) = self.cards.iter().find(|c| c.id == id) {
            self.held = Some(Press {
                id,
                origin: p,
                grab: c.node.get_position() - p,
                moved: false,
            });
            self.trace("input.card_pressed", json!({"card_id":id}));
            return true;
        }
        false
    }
    #[cfg(feature = "test-harness")]
    pub fn test_cancel_drag(&mut self) {
        self.cancel_reason("test_harness");
    }
    #[cfg(feature = "test-harness")]
    pub fn test_hover_update(&mut self, battle: &mut DemoCombat, id: u64, dt: f32) {
        self.event_pointer = self
            .cards
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.node.get_global_transform_with_canvas() * Vector2::new(0., -80.));
        self.update(battle, dt);
        self.event_pointer = None;
    }
    fn reject_card(&mut self, id: u64, energy: bool) {
        self.rejected = Some((id, 0.65));
        if energy {
            self.energy_feedback = 0.65;
        }
        self.audio.play(1);
    }
    pub(crate) fn submit(&mut self, battle: &mut DemoCombat, id: u64, target: Target) {
        if self.overlay_open() || self.piles.is_open() {
            return;
        }
        self.trace("input.submit_attempt",json!({"card_id":id,"card":battle.card_kind(id),"target":target,"battle":battle.diagnostic_state()}));
        if let Err(err) = battle.submit_card(id, target) {
            self.reject_card(id, err == CombatError::InsufficientSpirit);
        } else {
            self.audio.play(0);
        }
        self.cancel_reason("submission_complete");
    }
    fn sync_cards(&mut self, battle: &DemoCombat, s: &DemoSnapshot, dt: f32) {
        if self
            .held
            .as_ref()
            .is_some_and(|h| !battle.can_begin_card_drag(h.id))
            || self.aimed.is_some_and(|id| !battle.can_begin_card_drag(id))
        {
            self.cancel_reason("card_interaction_locked");
        }
        let hand_ids = &s.zones.hand;
        self.cards.retain_mut(|c| {
            if hand_ids.contains(&c.id) {
                true
            } else {
                c.node
                    .get_node_as::<Control>("CardContainer/PlayableGlow")
                    .hide();
                c.node.set_z_index(55);
                self.flights.push(CardFlight {
                    start: c.node.get_position(),
                    node: c.node.clone(),
                    age: 0.0,
                });
                false
            }
        });
        if self.aimed.is_some_and(|id| !hand_ids.contains(&id))
            || self
                .held
                .as_ref()
                .is_some_and(|h| !hand_ids.contains(&h.id))
        {
            self.cancel_reason("selected_card_left_hand");
        }
        let deal_start = self.draw_position_in_hand();
        let mut new_card_index = 0;
        for id in hand_ids {
            if self.cards.iter().any(|c| c.id == *id) {
                continue;
            }
            let kind = battle.card_kind(*id).unwrap();
            let mut card = self.card_scene.instantiate_as::<Control>();
            card.set_name(&format!("HandCard{id}"));
            ignore_mouse(&card.clone().upcast());
            card_view::refresh(&mut card, battle, kind);
            card.set_position(deal_start);
            card.set_scale(Vector2::splat(CARD_DEAL_START_SCALE));
            card.hide();
            let mut mark = Line2D::new_alloc();
            mark.set_name("RejectedMark");
            mark.set_width(5.);
            mark.set_default_color(Color::from_rgb(1., 0.45, 0.5));
            mark.set_position(Vector2::new(115., -175.));
            mark.set_points(&PackedVector2Array::from(&[
                Vector2::new(-10., -10.),
                Vector2::new(10., 10.),
                Vector2::ZERO,
                Vector2::new(10., -10.),
                Vector2::new(-10., 10.),
            ]));
            mark.hide();
            card.add_child(&mark);
            let mut tutorial_outline = Node2D::new_alloc();
            tutorial_outline.set_name("TutorialOutline");
            let points = PackedVector2Array::from(&[
                Vector2::new(-155., -216.),
                Vector2::new(155., -216.),
                Vector2::new(155., 216.),
                Vector2::new(-155., 216.),
            ]);
            for (width, color) in [
                (9., Color::from_rgb(0.025, 0.02, 0.035)),
                (3., Color::from_rgb(1., 0.92, 0.72)),
            ] {
                let mut line = Line2D::new_alloc();
                line.set_points(&points);
                line.set_width(width);
                line.set_closed(true);
                line.set_antialiased(true);
                line.set_default_color(color);
                tutorial_outline.add_child(&line);
            }
            tutorial_outline.hide();
            card.add_child(&tutorial_outline);
            self.hand.add_child(&card);
            self.cards.push(CardView {
                id: *id,
                node: card,
                deal: Some(CardDeal {
                    start: deal_start,
                    elapsed: 0.0,
                    delay: new_card_index as f32 * CARD_DEAL_STAGGER,
                }),
            });
            new_card_index += 1;
            self.trace("ui.card_created", json!({"card_id":id,"card":kind.name()}));
        }
        let hover = if self.held.is_none()
            && self.aimed.is_none()
            && !self.piles.is_open()
            && s.pending_choice.is_none()
            && !self.overlay_open()
        {
            self.hit_card().filter(|id| {
                s.tutorial.is_none_or(|t| {
                    battle
                        .card_kind(*id)
                        .is_some_and(|kind| t.allows_card(kind))
                })
            })
        } else {
            None
        };
        if hover != self.logged_hover {
            self.logged_hover = hover;
            self.trace("input.hover_changed", json!({"card_id":hover}));
        }
        let n = hand_ids.len();
        let spacing = if n > 1 {
            (980.0 / (n - 1) as f32).min(160.0)
        } else {
            0.0
        };
        let cursor = self.pointer_in(&self.hand);
        let overlay_open = self.overlay_open();
        for c in &mut self.cards {
            let i = hand_ids.iter().position(|id| *id == c.id).unwrap();
            let f = if n > 1 {
                i as f32 / (n - 1) as f32 * 2.0 - 1.0
            } else {
                0.0
            };
            let mut pos = Vector2::new(
                (i as f32 - (n as f32 - 1.0) / 2.0) * spacing,
                12.0 * f * f - 8.0,
            );
            let selected = hover == Some(c.id) || self.aimed == Some(c.id);
            let mut scale = if selected { 0.78 } else { 0.54 };
            let mut angle = f * 0.10;
            let mut z = i as i32;
            if selected {
                pos.y -= 72.0;
                angle = 0.0;
                z = 40;
            }
            if let Some(h) = &self.held
                && h.id == c.id
                && h.moved
            {
                if battle.card_kind(c.id).unwrap().target() == Target::Boss {
                    pos.y -= 72.0;
                    scale = 0.64;
                } else {
                    pos = cursor + h.grab;
                    scale = 0.64;
                }
                angle = 0.0;
                z = 50;
            }
            if let Some(hi) = hover.and_then(|id| hand_ids.iter().position(|x| *x == id))
                && i != hi
            {
                pos.x += (i as f32 - hi as f32).signum() * (50.0 / (i.abs_diff(hi) as f32));
            }
            if let Some(mut deal) = c.deal {
                deal.elapsed += dt;
                if deal.elapsed < deal.delay {
                    c.node.hide();
                    c.node.set_position(deal.start);
                    c.node.set_scale(Vector2::splat(CARD_DEAL_START_SCALE));
                    c.node.set_rotation(0.0);
                    c.deal = Some(deal);
                } else {
                    c.node.show();
                    let t = ((deal.elapsed - deal.delay) / CARD_DEAL_DURATION).clamp(0.0, 1.0);
                    if t < 1.0 {
                        let eased = 1.0 - (1.0 - t).powi(3);
                        c.node.set_position(
                            deal.start.lerp(pos, eased)
                                + Vector2::new(0.0, -48.0 * (std::f32::consts::PI * t).sin()),
                        );
                        c.node.set_scale(Vector2::splat(
                            CARD_DEAL_START_SCALE + (scale - CARD_DEAL_START_SCALE) * eased,
                        ));
                        c.node.set_rotation(angle * eased);
                        c.node.set_z_index(20 + i as i32);
                        c.deal = Some(deal);
                    } else {
                        c.node.set_position(pos);
                        c.node.set_scale(Vector2::splat(scale));
                        c.node.set_rotation(angle);
                        c.node.set_z_index(z);
                        c.deal = None;
                    }
                }
            } else {
                let a = 1.0 - (-22.0 * dt).exp();
                let current_pos = c.node.get_position();
                let current_scale = c.node.get_scale();
                let rotation = c.node.get_rotation();
                c.node.set_position(current_pos.lerp(pos, a));
                c.node
                    .set_scale(current_scale.lerp(Vector2::splat(scale), a));
                c.node.set_rotation(rotation + (angle - rotation) * a);
                c.node.set_z_index(z);
            }
            let rejected = self.rejected.is_some_and(|(id, _)| id == c.id);
            let guided = s.tutorial.is_some_and(|t| {
                !t.is_complete() && !t.playing && t.expected_card() == battle.card_kind(c.id)
            });
            let mut highlight = c.node.get_node_as::<Control>("CardContainer/Highlight");
            highlight.set_visible(selected || rejected);
            c.node
                .get_node_as::<Node2D>("TutorialOutline")
                .set_visible(guided && !overlay_open && !self.piles.is_open());
            highlight.set_modulate(if rejected {
                Color::from_rgba(1., 0.35, 0.45, 0.9)
            } else {
                Color::from_rgba(0.65, 1., 0.85, 0.65 + 0.25 * (self.elapsed * 4.).sin())
            });
            c.node
                .get_node_as::<Line2D>("RejectedMark")
                .set_visible(rejected);
            let kind = battle.card_kind(c.id).unwrap();
            let allowed = s.tutorial.is_none_or(|t| t.allows_card(kind));
            let can_pay = kind.cost() <= s.available_energy;
            let playable = battle.can_play_card(c.id) && !overlay_open && !self.piles.is_open();
            let mut playable_glow = c
                .node
                .get_node_as::<godot::classes::TextureRect>("CardContainer/PlayableGlow");
            playable_glow.set_visible(playable);
            if playable {
                let pulse = 0.76 + 0.12 * (self.elapsed * 2.6 + i as f32 * 0.17).sin();
                playable_glow.set_modulate(Color::from_rgba(1., 1., 1., pulse));
            }
            card_view::refresh(&mut c.node, battle, kind);
            c.node
                .get_node_as::<godot::classes::TextureRect>(
                    "CardContainer/EnergyIcon/UnplayableEnergyIcon",
                )
                .set_visible(!can_pay);
            c.node.set_modulate(if s.reserved_cards.contains(&c.id) {
                Color::from_rgba(0.65, 0.8, 1.0, 0.55)
            } else if !allowed
                || s.phase == CombatPhase::Enemy
                || s.pending_choice.is_some()
                || s.ultimate_active
                || overlay_open
            {
                Color::from_rgba(0.6, 0.65, 0.7, 0.55)
            } else if !can_pay {
                Color::from_rgb(0.85, 0.55, 0.5)
            } else {
                Color::WHITE
            });
        }
        self.arrow.clear_points();
        self.target_glow.clear_points();
        self.area.hide();
        let active = self
            .aimed
            .or_else(|| self.held.as_ref().filter(|h| h.moved).map(|h| h.id));
        if let Some(id) = active
            && let Some(kind) = battle.card_kind(id)
        {
            self.area.set_visible(
                std::env::var("SHANHAI_DEBUG_REGIONS").is_ok_and(|v| v == "1")
                    && kind.target() != Target::Boss,
            );
            if kind.target() == Target::Boss {
                let start = self
                    .cards
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| {
                        self.stage
                            .get_global_transform_with_canvas()
                            .affine_inverse()
                            * (c.node.get_global_transform_with_canvas() * Vector2::new(0., -190.))
                    })
                    .unwrap_or(Vector2::new(800.0, 730.0));
                let pointer = self.pointer_in(&self.stage);
                let region = hit_enemy(&self.enemy_regions, [pointer.x, pointer.y]);
                let end = region
                    .map(|r| Vector2::new(r.anchor[0], r.anchor[1]))
                    .unwrap_or(pointer);
                if let Some(r) = region {
                    let mut ring = PackedVector2Array::new();
                    for i in 0..49 {
                        let a = i as f32 / 48. * std::f32::consts::TAU;
                        ring.push(Vector2::new(
                            r.anchor[0] + a.cos() * 110.,
                            r.anchor[1] + a.sin() * 130.,
                        ));
                    }
                    self.target_glow.set_points(&ring);
                }
                let mut points = PackedVector2Array::new();
                for i in 0..17 {
                    let t = i as f32 / 16.0;
                    points.push(
                        start.lerp(end, t)
                            + Vector2::new(0.0, -90.0 * (std::f32::consts::PI * t).sin()),
                    );
                }
                let dir = (end - start).normalized();
                points.push(end - dir.rotated(0.6) * 20.0);
                points.push(end);
                points.push(end - dir.rotated(-0.6) * 20.0);
                self.arrow.set_points(&points);
                let valid = self.target_at(kind).is_some();
                self.arrow.set_default_color(if valid {
                    Color::from_rgb(0.5, 1.0, 0.7)
                } else {
                    Color::from_rgb(0.95, 0.82, 0.4)
                });
            }
        }
    }
    fn draw_position_in_hand(&self) -> Vector2 {
        let center = self.draw.get_global_transform_with_canvas() * (self.draw.get_size() * 0.5);
        self.hand
            .get_global_transform_with_canvas()
            .affine_inverse()
            * center
    }
    fn particles(&mut self, pos: Vector2, kind: &str, color: Color) {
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
    fn sheet(&mut self, pos: Vector2, kind: &str, scale: f32, delay: f32) {
        let mut node = Sprite2D::new_alloc();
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
    fn damage_number(&mut self, target: Target, damage: i32, blocked: i32) {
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

    fn sound_wave(&mut self, pos: Vector2) {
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
    fn gather_sunlight(&mut self) {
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

    fn consume_events(&mut self, events: Vec<CombatEvent>) {
        for event in events {
            self.trace("presentation.event", json!({"effect":event}));
            match event {
                CombatEvent::EvolutionTriggered => {
                    self.cancel_reason("evolution");
                    self.piles.close();
                    self.pinned = None;
                    self.audio.play(4);
                    self.sheet(ALLY + Vector2::new(0., -140.), "shield", 2.5, 0.);
                }
                CombatEvent::EvolutionStarted => {
                    self.cancel_reason("evolution_transition");
                    self.ally.play("cry");
                    self.audio.play(6);
                    for i in 0..5 {
                        let angle = i as f32 * 1.2566;
                        self.sheet(
                            ALLY + Vector2::new(angle.cos() * 80., -150. + angle.sin() * 65.),
                            "wave",
                            2.3,
                            i as f32 * 0.12,
                        );
                    }
                    self.particles(
                        ALLY + Vector2::new(0., -140.),
                        "mote",
                        Color::from_rgb(0.5, 1.5, 1.3),
                    );
                    self.flash_alpha = 0.3;
                }
                CombatEvent::EvolutionCompleted => {
                    self.set_ally_form(GrowthStage::Two);
                    self.ally.play("cry");
                    self.audio.play(7);
                    self.shake = 18.;
                    self.flash_alpha = 0.65;
                    self.blur_timer = 0.25;
                    self.sheet(ALLY + Vector2::new(0., -150.), "burst", 3., 0.);
                    self.particles(ALLY + Vector2::new(0., -140.), "spark", Color::WHITE);
                }
                CombatEvent::ProtectedHit => {
                    self.sheet(ALLY + Vector2::new(0., -140.), "shield", 2.6, 0.);
                    self.particles(
                        ALLY + Vector2::new(60., -150.),
                        "mote",
                        Color::from_rgb(0.6, 1.5, 1.3),
                    );
                    self.audio.play(4);
                }
                CombatEvent::ActionStarted { .. } => {}
                CombatEvent::ComboStarted(combo, stage) => {
                    self.source_style = if combo == ComboId::Ultimate { 5 } else { 4 };
                    if combo == ComboId::Ultimate {
                        self.ultimate_remaining = combo.definition().duration;
                        self.audio.play(6);
                        self.ultimate_effect();
                    }
                    self.combo_hit = 0;
                    self.ally.play(match combo {
                        ComboId::Fortify => "guard",
                        ComboId::Fracture => "cry",
                        _ => "horn",
                    });
                    self.ally.motion = if matches!(combo, ComboId::Normal | ComboId::Ultimate) {
                        220.
                    } else {
                        0.
                    };
                    if combo == ComboId::Fortify {
                        self.audio.play(4);
                        self.sheet(ALLY + Vector2::new(0., -140.), "shield", 3., 0.45);
                    } else if combo == ComboId::Fracture {
                        self.audio.play(2);
                        self.sound_wave(BOSS + Vector2::new(0., -150.));
                    }
                    if stage == GrowthStage::Two {
                        self.particles(
                            ALLY + Vector2::new(0., -150.),
                            "mote",
                            Color::from_rgb(0.5, 1.5, 1.3),
                        );
                        self.sheet(
                            if combo == ComboId::Fortify {
                                ALLY
                            } else {
                                BOSS
                            } + Vector2::new(0., -145.),
                            "wave",
                            3.2,
                            0.35,
                        );
                    }
                    self.floating_message(
                        Target::Ally,
                        combo.definition().name,
                        Color::from_rgb(1.0, 0.85, 0.3),
                    );
                    if combo == ComboId::Normal {
                        self.sheet(BOSS + Vector2::new(0., -145.), "wave", 2.2, 0.0);
                    }
                }
                CombatEvent::ComboExpired => {}
                CombatEvent::StateChanged {
                    target: _,
                    before,
                    after,
                    guard_before,
                    guard_after,
                } => {
                    let old = counts(guard_before, before);
                    let new = counts(guard_after, after);
                    if (0..8).any(|i| new[i] > old[i]) {
                        self.audio.play(2);
                    }
                }
                CombatEvent::CardPlayed(kind) => {
                    self.source_style = match kind {
                        CardKind::HornCharge | CardKind::TrailPounce => 1,
                        CardKind::FiveTailSweep => 2,
                        CardKind::StoneCry => 3,
                        _ => 0,
                    };
                    if kind == CardKind::StoneCry {
                        self.sound_wave(ALLY + Vector2::new(0.0, -150.0));
                    }
                    self.ally.play(kind.animation());
                    if kind.upgraded(self.actor_stage) {
                        self.particles(
                            ALLY + Vector2::new(35., -155.),
                            "mote",
                            Color::from_rgb(0.7, 1.3, 1.2),
                        );
                        self.ally.motion *= 1.2;
                    }
                    let pos = if kind.target() == Target::Ally {
                        ALLY
                    } else {
                        BOSS
                    } + Vector2::new(0.0, -140.0);
                    let sheet = if kind.is_attack() {
                        "claw"
                    } else if matches!(
                        kind,
                        CardKind::TailGuard | CardKind::FiveTailWall | CardKind::CoiledResolve
                    ) {
                        "shield"
                    } else {
                        "wave"
                    };
                    self.sheet(pos, sheet, if kind.is_attack() { 2.4 } else { 2.0 }, 0.16);
                    self.particles(
                        pos,
                        if kind.target() == Target::Ally {
                            "mote"
                        } else {
                            "dust"
                        },
                        Color::WHITE,
                    );
                }
                CombatEvent::BossActed(m) => {
                    self.source_style = match m {
                        BossMove::ScorchPounce => 1,
                        BossMove::DazzlingCry => 3,
                        BossMove::Sunfire => 4,
                        _ => 0,
                    };
                    self.boss.play(m.animation());
                    match m {
                        BossMove::BorrowFusang => {
                            self.gather_sunlight();
                            self.sheet(BOSS + Vector2::new(0.0, -180.0), "shield", 1.5, 0.0);
                            self.particles(
                                BOSS + Vector2::new(0.0, -260.0),
                                "feather",
                                Color::WHITE,
                            );
                        }
                        BossMove::FoldedWingRest => self.particles(
                            BOSS + Vector2::new(0.0, -200.0),
                            "feather",
                            Color::WHITE,
                        ),
                        BossMove::ThreeLegFlurry => {
                            for i in 0..3 {
                                self.sheet(
                                    ALLY + Vector2::new(i as f32 * 25.0 - 25.0, -140.0),
                                    "claw",
                                    1.1,
                                    i as f32 * 0.15,
                                );
                            }
                        }
                        BossMove::Sunfire => {
                            self.blur_timer = 0.35;
                            self.sheet(Vector2::new(780.0, 480.0), "sunfire", 6.0, 0.16);
                            self.particles(ALLY + Vector2::new(0.0, -120.0), "spark", Color::WHITE);
                        }
                        _ => {
                            self.sheet(
                                ALLY + Vector2::new(0.0, -130.0),
                                if m == BossMove::DazzlingCry {
                                    "wave"
                                } else {
                                    "burst"
                                },
                                1.4,
                                0.0,
                            );
                            self.particles(ALLY + Vector2::new(0.0, -90.0), "spark", Color::WHITE);
                        }
                    }
                }
                CombatEvent::PhaseChanged(p) => {
                    self.gather_sunlight();
                    self.boss.play(if p == BossPhase::BorrowingLight {
                        "phase2"
                    } else {
                        "phase3"
                    });
                    self.particles(BOSS + Vector2::new(0.0, -260.0), "feather", Color::WHITE);
                }
                CombatEvent::Hit {
                    target,
                    damage,
                    blocked,
                } => {
                    let strong = self.source_style == 1
                        || ((self.source_style == 4 || self.source_style == 5)
                            && (target == Target::Ally || self.combo_hit == 2));
                    if matches!(self.source_style, 4 | 5) && target == Target::Boss {
                        self.combo_hit += 1;
                    }
                    self.impact_shape(target, self.source_style, strong);
                    self.audio.play(if self.source_style == 5 && strong {
                        7
                    } else if damage == 0 {
                        4
                    } else if strong {
                        5
                    } else {
                        3
                    });
                    let actor = if target == Target::Boss {
                        &mut self.boss
                    } else {
                        &mut self.ally
                    };
                    actor.flash = 0.16;
                    actor.style = self.source_style;
                    actor.kick = if damage == 0 {
                        7.0
                    } else if strong {
                        65.0
                    } else {
                        25.0
                    };
                    actor.play("hit");
                    if damage == 0 {
                        self.sheet(
                            (if target == Target::Boss { BOSS } else { ALLY })
                                + Vector2::new(0.0, -145.0),
                            "shield",
                            2.5,
                            0.0,
                        );
                    }
                    self.damage_number(target, damage, blocked);
                }
                CombatEvent::Finished(result) => {
                    if self.ultimate_remaining > 0.0 {
                        self.pending_finish = Some(result);
                    } else {
                        self.start_ending(result);
                    }
                }
                CombatEvent::TurnStarted(_) => {}
            }
        }
    }
    pub fn update(&mut self, battle: &mut DemoCombat, dt: f32) {
        self.elapsed += dt;
        self.energy_feedback = (self.energy_feedback - dt).max(0.);
        self.rejected = self
            .rejected
            .and_then(|(id, t)| (t > dt).then_some((id, t - dt)));
        let pulse = if self.energy_feedback > 0. {
            (self.energy_feedback * 18.).sin().abs()
        } else {
            0.
        };
        self.energy_display.set_modulate(Color::from_rgb(
            1. + pulse,
            1. - pulse * 0.55,
            1. - pulse * 0.5,
        ));
        let viewport = self.stage.get_viewport_rect();
        let inverse = self
            .stage
            .get_global_transform_with_canvas()
            .affine_inverse();
        let top = inverse * viewport.position;
        let size = inverse * (viewport.position + viewport.size) - top;
        let room = self.stage.get_parent().unwrap().cast::<Control>();
        self.settings.layout(Vector2::ZERO, room.get_size());
        self.move_list.update(room.get_size(), &battle.snapshot());
        self.piles.layout(top, size);
        self.choice.layout(top, size);
        self.battle_shade.set_position(top);
        self.battle_shade.set_size(size);
        self.flash_overlay.set_position(top);
        self.flash_overlay.set_size(size);
        self.ultimate_remaining = (self.ultimate_remaining - dt).max(0.0);
        if self.ultimate_remaining <= 0.0
            && let Some(result) = self.pending_finish.take()
        {
            self.start_ending(result);
        }
        let s = battle.snapshot();
        self.consume_events(battle.drain_events());
        let form = if s.evolution_remaining_ms > 0 && s.evolution_remaining_ms <= 900 {
            GrowthStage::Two
        } else {
            s.stage
        };
        self.set_ally_form(form);
        if s.tutorial.is_some() {
            self.finishing = None;
            self.pending_finish = None;
            if s.tutorial_finish_ms > 0 && !self.tutorial_end_pose {
                self.tutorial_end_pose = true;
                self.intent.hide();
                self.ally.play(if s.battle_result == BattleResult::Victory {
                    "victory"
                } else {
                    "defeat"
                });
                self.boss.play(if s.battle_result == BattleResult::Victory {
                    "defeat"
                } else {
                    "rest"
                });
            }
            let fade = ((650. - s.tutorial_finish_ms as f32) / 650.).clamp(0., 1.);
            self.veil.set_color(Color::from_rgba(
                0.015,
                0.02,
                0.03,
                if s.tutorial_finish_ms > 0 { fade } else { 0. },
            ));
        }
        self.ally_ui.refresh(
            s.ally.health,
            s.ally.max_health,
            s.ally.guard,
            s.ally.status,
            dt,
        );
        self.boss_ui.refresh(
            s.boss.health,
            s.boss.max_health,
            s.boss.guard,
            s.boss.status,
            dt,
        );
        self.energy.set_text(&format!("{}", s.available_energy));
        if let Some(previous) = self.previous_energy {
            if s.available_energy > previous {
                self.energy_gain_pulse = 0.55;
            }
            if s.available_energy < previous {
                self.energy_spend_pulse = 0.25;
            }
        }
        self.previous_energy = Some(s.available_energy);
        self.energy_gain_pulse = (self.energy_gain_pulse - dt).max(0.);
        self.energy_spend_pulse = (self.energy_spend_pulse - dt).max(0.);
        let empty = s.available_energy == 0;
        let gain = self.energy_gain_pulse / 0.55;
        let spend = self.energy_spend_pulse / 0.25;
        self.energy_orb.set_modulate(if empty {
            Color::from_rgb(0.32, 0.38, 0.42)
        } else {
            Color::from_rgb(1. + gain * 0.25, 1. + gain * 0.5, 1. + gain * 0.4)
        });
        self.energy.add_theme_color_override(
            "font_color",
            if empty {
                Color::from_rgb(0.94, 0.52, 0.59)
            } else {
                Color::from_rgb(1., 0.96, 0.82)
            },
        );
        let rotation = self.energy_flow.get_rotation() + dt * if empty { 0.08 } else { 0.35 };
        self.energy_flow.set_rotation(rotation);
        self.energy_flow.set_modulate(Color::from_rgba(
            1.,
            1.,
            1.,
            if empty {
                0.08
            } else {
                0.4 + gain * 0.6 - spend * 0.2
            },
        ));
        self.energy_flow
            .set_scale(Vector2::splat(1. + gain * 0.12 - spend * 0.04));
        self.draw.set_text(&s.zones.draw_pile.len().to_string());
        self.discard
            .set_text(&s.zones.discard_pile.len().to_string());
        let hits = &s.enemy_preview.hits;
        let damage = hits.first().copied().unwrap_or(0);
        let effect = match s.boss.next_move {
            BossMove::BorrowFusang => {
                format!(
                    "{} {}  {} 1",
                    symbol("guard", 30),
                    battle.enemy_guard_preview(),
                    symbol("radiance", 30)
                )
            }
            BossMove::FoldedWingRest => symbol("rest", 32),
            BossMove::ThreeLegFlurry => format!(
                "{} {}",
                symbol("attack", 30),
                hits.iter()
                    .map(i32::to_string)
                    .collect::<Vec<_>>()
                    .join(" / ")
            ),
            BossMove::DazzlingCry => format!(
                "{} {}  {} {}",
                symbol("attack", 30),
                damage,
                symbol("stun", 30),
                if s.ally.status.invulnerable { 0 } else { 2 }
            ),
            _ => format!("{} {}", symbol("attack", 32), damage),
        };
        self.intent.set_text(&format!(
            "[center]{}   {} {}张[/center]",
            effect,
            symbol("draw", 28),
            s.boss.action_counter
        ));
        self.choice.update(battle);
        self.piles.update(battle);
        self.sync_cards(battle, &s, dt);
        self.update_guidance(&s, battle, dt);
        self.blur_timer = (self.blur_timer - dt).max(0.0);
        self.blur
            .set_visible(self.blur_timer > 0.0 && self.finishing.is_none());
        let brightness = match s.boss.phase {
            BossPhase::Nesting => 0.0,
            BossPhase::BorrowingLight => 0.17,
            BossPhase::ScorchingSun => 0.35,
        };
        for (i, sun) in self.sunlight.iter_mut().enumerate() {
            sun.set_modulate(Color::from_rgba(
                1.0,
                0.84,
                0.52,
                brightness * (0.8 + 0.2 * (self.elapsed * 2.0 + i as f32).sin()),
            ));
        }
        self.flights.retain_mut(|f| {
            f.age += dt;
            let t = (f.age / 0.32).min(1.0);
            f.node.set_position(
                f.start.lerp(Vector2::new(500.0, 15.0), t)
                    + Vector2::new(0.0, -70.0 * (std::f32::consts::PI * t).sin()),
            );
            f.node.set_scale(Vector2::splat(0.52 * (1.0 - t * 0.7)));
            f.node
                .set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 1.0 - t));
            if t >= 1.0 {
                f.node.queue_free();
                false
            } else {
                true
            }
        });
        let finished_pose = self.finishing.is_some() || self.tutorial_end_pose;
        self.ally.tick(dt, "idle", finished_pose);
        self.boss.tick(dt, s.boss.phase.idle(), finished_pose);
        self.shake *= (-15.0 * dt).exp();
        let offset = Vector2::new(
            (self.elapsed * 87.0).sin(),
            (self.elapsed * 113.0).cos() * 0.6,
        ) * self.shake;
        let ap = self.ally.root.get_position();
        let bp = self.boss.root.get_position();
        self.ally.root.set_position(ap + offset);
        self.boss.root.set_position(bp + offset);
        self.front.set_position(offset);
        self.battle_shade.set_color(Color::from_rgba(
            0.015,
            0.02,
            0.045,
            if self.ultimate_remaining > 0.0 || s.evolution_remaining_ms > 0 {
                0.6
            } else {
                0.0
            },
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
        if let Some((_, time)) = &mut self.finishing {
            *time += dt;
            let fade = ((*time - 1.5) / 1.0).clamp(0.0, 1.0);
            self.hud
                .set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 1.0 - fade));
            for caption in [&self.ally_ui.caption, &self.boss_ui.caption] {
                if let Some(parent) = caption.get_parent() {
                    parent.cast::<Control>().set_modulate(Color::from_rgba(
                        1.0,
                        1.0,
                        1.0,
                        1.0 - fade,
                    ));
                }
            }
            self.veil
                .set_color(Color::from_rgba(0.015, 0.04, 0.045, fade * 0.94));
            self.ending.set_modulate(Color::from_rgba(
                1.0,
                1.0,
                1.0,
                ((*time - 2.5) / 0.5).clamp(0.0, 1.0),
            ));
            self.ending
                .set_position(self.veil.get_size() / 2.0 - Vector2::new(400.0, 90.0));
        }
        if !self.ending_logged && self.finishing.is_some_and(|(_, time)| time >= 3.0) {
            self.ending_logged = true;
            self.trace(
                "ui.ending_visible",
                json!({"text":self.ending.get_text().to_string()}),
            );
        }
    }
}

pub(crate) fn button(
    parent: &mut Gd<Node>,
    name: &str,
    value: &str,
    pos: Vector2,
    size: Vector2,
    callback: &Callable,
) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_name(name);
    b.set_text(value);
    b.set_position(pos);
    b.set_size(size);
    b.add_theme_font_size_override("font_size", 18);
    b.set_z_index(180);
    parent.add_child(&b);
    b.connect("pressed", callback);
    b
}

impl BattleView {
    pub fn overlay_open(&self) -> bool {
        self.settings.is_open() || self.move_list.is_open()
    }
    pub fn toggle_settings(&mut self) {
        if self.move_list.is_open() {
            self.move_list.close();
            return;
        }
        if self.piles.is_open() && !self.settings.is_open() {
            self.piles.close();
            return;
        }
        self.cancel_reason("settings_toggle");
        self.pinned = None;
        self.inspector.hide();
        self.settings.toggle();
    }
    pub fn toggle_move_list(&mut self, battle: &DemoCombat) {
        if battle.snapshot().battle_result != BattleResult::InProgress {
            return;
        }
        self.cancel_reason("move_list_toggle");
        self.pinned = None;
        self.inspector.hide();
        self.settings.close();
        self.piles.close();
        self.move_list.toggle();
        let room = self.stage.get_parent().unwrap().cast::<Control>();
        self.move_list.update(room.get_size(), &battle.snapshot());
        self.trace("input.move_list", json!({"open":self.move_list.is_open()}));
    }
    pub fn toggle_audio(&mut self) {
        self.audio.toggle();
        self.settings
            .audio
            .set_text(&format!("音量：{}%", self.audio.volume_percent()));
    }
    pub fn stop_feedback(&mut self) {
        self.audio.stop();
        self.ally.player.stop();
        self.boss.player.stop();
    }
    pub fn reset_feedback(&mut self) {
        self.audio.stop();
        self.cancel();
        self.settings.close();
        self.move_list.close();
        self.guidance.reset();
        self.rejected = None;
        self.energy_feedback = 0.;
        self.previous_energy = None;
        self.energy_gain_pulse = 0.;
        self.energy_spend_pulse = 0.;
        self.pinned = None;
        self.finishing = None;
        self.pending_finish = None;
        self.tutorial_end_pose = false;
        self.ending_logged = false;
        self.ultimate_remaining = 0.0;
        self.piles.close();
        self.hud.set_modulate(Color::WHITE);
        self.veil.set_color(Color::TRANSPARENT_BLACK);
        self.ending.set_modulate(Color::TRANSPARENT_BLACK);
        self.intent.show();
        self.ally_ui.reset_opacity();
        self.boss_ui.reset_opacity();
        for e in &mut self.effects {
            e.root.queue_free();
        }
        self.effects.clear();
        for f in &mut self.flights {
            f.node.queue_free();
        }
        self.flights.clear();
        for c in &mut self.cards {
            c.node.queue_free();
        }
        self.cards.clear();
        self.ally.kick = 0.0;
        self.boss.kick = 0.0;
        self.ally.flash = 0.0;
        self.boss.flash = 0.0;
        self.ally.play("idle");
        self.boss.play("idle");
        self.shake = 0.0;
        self.flash_alpha = 0.0;
    }
    pub fn inspect_status_click(&mut self, event: &Gd<InputEvent>) {
        if self.overlay_open() || self.piles.is_open() {
            return;
        }
        if let Ok(b) = event.clone().try_cast::<InputEventMouseButton>()
            && b.is_pressed()
        {
            if b.get_button_index() == MouseButton::RIGHT {
                self.pinned = None;
            } else if b.get_button_index() == MouseButton::LEFT {
                self.pinned = self
                    .ally_ui
                    .hovered_index()
                    .map(|i| (Target::Ally, i))
                    .or_else(|| self.boss_ui.hovered_index().map(|i| (Target::Boss, i)));
            }
        }
    }
    fn update_guidance(&mut self, s: &DemoSnapshot, battle: &DemoCombat, dt: f32) {
        let to_stage = self
            .stage
            .get_global_transform_with_canvas()
            .affine_inverse();
        let origin = s
            .tutorial
            .and_then(|t| t.expected_card())
            .and_then(|kind| {
                self.cards
                    .iter()
                    .find(|c| battle.card_kind(c.id) == Some(kind))
            })
            .map(|c| {
                to_stage * (c.node.get_global_transform_with_canvas() * Vector2::new(0., -120.))
            });
        let target = if s.tutorial.is_some_and(|t| t.end_turn_step()) {
            to_stage
                * (self.end_turn.get_global_transform_with_canvas()
                    * (self.end_turn.get_size() * 0.5))
        } else if s
            .tutorial
            .and_then(|t| t.expected_card())
            .is_some_and(|k| k.target() == Target::Boss)
        {
            BOSS + Vector2::new(0., -145.)
        } else {
            Vector2::new(800., 470.)
        };
        self.guidance.update(
            s,
            Gesture {
                origin,
                target,
                holding: self.held.is_some(),
            },
            self.overlay_open() || self.piles.is_open(),
            dt,
        );
        let can_end = s.battle_result == BattleResult::InProgress
            && !s.evolution_active
            && s.phase != CombatPhase::Enemy
            && !s.ultimate_active
            && !self.piles.is_open()
            && !s.choice_locked
            && s.tutorial.is_none_or(|t| t.end_turn_step() && !t.playing)
            && !self.overlay_open();
        self.end_turn.set_disabled(!can_end);
        self.end_turn
            .set_modulate(if s.tutorial.is_some_and(|t| t.end_turn_step()) {
                Color::from_rgb(1.1 + (self.elapsed * 4.).sin().abs() * 0.25, 1.15, 0.8)
            } else {
                Color::WHITE
            });
        let detail = self.pinned.map(|(target, i)| {
            if target == Target::Ally {
                self.ally_ui.detail_for(i)
            } else {
                self.boss_ui.detail_for(i)
            }
        });
        let overlay_open = self.overlay_open();
        self.inspector.set_visible(
            detail.is_some()
                && !self.piles.is_open()
                && s.pending_choice.is_none()
                && !overlay_open,
        );
        if let Some(detail) = detail {
            self.inspector_text.set_text(&detail);
            let height = (self.inspector_text.get_line_count().max(1) as f32 * 27. + 26.).max(72.);
            self.inspector_text
                .set_size(Vector2::new(322., height - 24.));
            self.inspector
                .get_node_as::<Control>("Background")
                .set_size(Vector2::new(350., height));
            let mut position = if self
                .pinned
                .is_some_and(|(target, _)| target == Target::Ally)
            {
                Vector2::new(350., 455.)
            } else {
                Vector2::new(990., 400.)
            };
            position.x = position.x.clamp(24., 1226.);
            position.y = position.y.clamp(390., (880. - height).max(390.));
            self.inspector.set_position(position);
        }
    }
    fn floating_message(&mut self, target: Target, message: &str, color: Color) {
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
    fn impact_shape(&mut self, target: Target, style: u8, strong: bool) {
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
    fn fracture_stage(&mut self) {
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

pub(crate) fn symbol(key: &str, size: i32) -> String {
    format!("[img={size}x{size}]res://images/status/{key}.svg[/img]")
}

fn rich(
    parent: &mut Gd<Node>,
    name: &str,
    value: &str,
    pos: Vector2,
    size: Vector2,
    font: i32,
) -> Gd<RichTextLabel> {
    let mut r = RichTextLabel::new_alloc();
    r.set_name(name);
    r.set_position(pos);
    r.set_size(size);
    r.set_use_bbcode(true);
    r.set_text(value);
    r.set_scroll_active(false);
    r.set_mouse_filter(MouseFilter::PASS);
    r.add_theme_font_size_override("normal_font_size", font);
    parent.add_child(&r);
    r
}
