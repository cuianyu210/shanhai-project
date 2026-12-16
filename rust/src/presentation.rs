use crate::actor_view::{Actor, actor, actor_resource};
use crate::battle_effects::BattleEffects;
use crate::cards::{CardKind, GrowthStage};
use crate::choice_ui::ChoiceUi;
use crate::combat::*;
use crate::diagnostics::DiagnosticLog;
use crate::energy_ui::EnergyUi;
use crate::feedback_audio::{FeedbackAudio, Sound, VolumeChannel};
use crate::guidance_ui::{Gesture, GuidanceUi, SettingsUi};
use crate::hand_ui::{HandLayout, HandUi, Press};
use crate::move_list_ui::MoveListUi;
use crate::pile_ui::PileUi;
use crate::status_ui::{UnitUi, counts};
use crate::targeting::{TargetRegion, hit_enemy};
use crate::ui_common::{rect, rich, symbol, text};
use godot::classes::control::MouseFilter;
use godot::classes::{
    Button, ColorRect, Control, InputEvent, InputEventMouseButton, InputEventMouseMotion, Label,
    Line2D, Node, Node2D, RichTextLabel, Sprite2D, StyleBoxFlat, Texture2D,
};
use godot::global::{HorizontalAlignment, MouseButton};
use godot::prelude::*;
use serde_json::{Value, json};

const ROOM: &str = "StageLayer/CombatRoom";
const ALLY: Vector2 = Vector2::new(480.0, 650.0);
const BOSS: Vector2 = Vector2::new(1120.0, 650.0);
pub struct BattleView {
    actor_stage: GrowthStage,
    stage: Gd<Control>,
    hud: Gd<Control>,
    hand: HandUi,
    ally: Actor,
    boss: Actor,
    ally_ui: UnitUi,
    boss_ui: UnitUi,
    energy: EnergyUi,
    intent: Gd<RichTextLabel>,
    draw: Gd<Button>,
    discard: Gd<Button>,
    end_turn: Gd<Button>,
    arrow: Gd<Line2D>,
    area: Gd<Line2D>,
    held: Option<Press>,
    finishing: Option<(BattleResult, f32)>,
    veil: Gd<ColorRect>,
    ending: Gd<Label>,
    effects: BattleEffects,
    elapsed: f32,
    diagnostics: Option<DiagnosticLog>,
    last_pointer_trace: f32,
    logged_hover: Option<u64>,
    ending_logged: bool,
    pub piles: PileUi,
    ultimate_remaining: f32,
    pending_finish: Option<BattleResult>,
    tutorial_end_pose: bool,
    inspector: Gd<Control>,
    inspector_text: Gd<Label>,
    pinned: Option<(Target, usize)>,
    audio: FeedbackAudio,
    source_style: u8,
    combo_hit: u8,
    pub choice: ChoiceUi,
    target_glow: Gd<Line2D>,
    enemy_regions: Vec<TargetRegion>,
    event_pointer: Option<Vector2>,
    #[cfg(feature = "test-harness")]
    test_pointer: Option<Vector2>,
    guidance: GuidanceUi,
    settings: SettingsUi,
    move_list: MoveListUi,
    rejected: Option<(u64, f32)>,
    content_ally_scene: String,
    content_enemy_scene: String,
    closing_phase: Option<crate::battle_flow::ClosingPhase>,
}

impl BattleView {
    pub(crate) fn advisor_card_ready(&self, id: u64) -> bool {
        self.hand.is_landed(id)
    }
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

    pub fn new(root: &mut Gd<Node2D>, battle: &DemoCombat) -> Self {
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
        // The painted scene contains its own atmosphere; avoid overlaying the
        // old geometric wash on top of its authored materials.
        wash.hide();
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
        let (ally, boss) = if battle.is_runtime() {
            let catalog = crate::content::runtime_catalog();
            let encounter = catalog
                .encounter("opening.duel")
                .expect("validated opening");
            (
                actor_resource(
                    &mut stage,
                    &catalog
                        .stage(&encounter.ally_stage)
                        .unwrap()
                        .presentation
                        .scene,
                    "zheng",
                    ALLY,
                ),
                actor_resource(
                    &mut stage,
                    &catalog
                        .stage(&encounter.enemy_stage)
                        .unwrap()
                        .presentation
                        .scene,
                    "jinwu",
                    BOSS,
                ),
            )
        } else {
            (
                actor(&mut stage, "zheng", ALLY),
                actor(&mut stage, "jinwu", BOSS),
            )
        };
        let content_ally_scene = ally.root.get_scene_file_path().to_string();
        let content_enemy_scene = boss.root.get_scene_file_path().to_string();
        for actor in [&ally, &boss] {
            if let Some(texture) = actor.sprite.get_texture() {
                godot_print!(
                    "SHANHAI_ACTOR scene={} texture={} grid={}x{}",
                    actor.root.get_scene_file_path(),
                    texture.get_path(),
                    actor.sprite.get_hframes(),
                    actor.sprite.get_vframes()
                );
            }
        }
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
                load::<Texture2D>(&format!(
                    "res://images/vfx/{}{name}.png",
                    if battle.is_runtime() { "duel/" } else { "" }
                )),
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
            if battle.is_runtime() {
                sun.hide();
            }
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
        let effects = BattleEffects::new(
            front,
            assets,
            sunlight,
            room.get_node_as("RadialBlur"),
            flash_overlay,
            battle_shade,
        );
        Self {
            actor_stage: GrowthStage::One,
            stage,
            hud: hud.clone(),
            hand: HandUi::new(hud.get_node_as("HandAnchor")),
            ally,
            boss,
            ally_ui,
            boss_ui,
            energy: EnergyUi::new(&hud),
            intent,
            draw: hud.get_node_as("DrawPileButton"),
            discard: hud.get_node_as("DiscardPileButton"),
            end_turn,
            arrow,
            area,
            held: None,
            finishing: None,
            veil,
            ending,
            effects,
            elapsed: 0.0,
            diagnostics: None,
            last_pointer_trace: -1.0,
            logged_hover: None,
            ending_logged: false,
            piles,
            ultimate_remaining: 0.0,
            pending_finish: None,
            tutorial_end_pose: false,
            inspector,
            inspector_text,
            pinned: None,
            audio,
            source_style: 0,
            combo_hit: 0,
            choice,
            target_glow,
            enemy_regions,
            event_pointer: None,
            #[cfg(feature = "test-harness")]
            test_pointer: None,
            guidance,
            settings,
            move_list,
            rejected: None,
            content_ally_scene,
            content_enemy_scene,
            closing_phase: None,
        }
    }

    pub fn enable_diagnostics(&mut self, log: Option<DiagnosticLog>) {
        self.effects.enable_diagnostics(log.clone());
        self.diagnostics = log;
        self.trace("ui.ready",json!({"target_regions":{"Ally":[310,400,335,260],"Boss":[950,320,340,340],"PlayArea":[655,365,290,260]}}));
    }
    pub fn diagnostic_state(&self) -> Value {
        let pointer = self.pointer_in(&self.hand.anchor);
        let stage_pointer = self.pointer_in(&self.stage);
        let cards:Vec<_>=self.hand.cards.iter().map(|c|{
            let p=c.node.get_position();let scale=c.node.get_scale();
            json!({"id":c.id,"position":[p.x,p.y],"scale":[scale.x,scale.y],"angle":c.node.get_rotation(),"z":c.node.get_z_index()})
        }).collect();
        let stage = self.stage.get_global_position();
        let hand = self.hand.anchor.get_global_position();
        json!({"hand_pointer":[pointer.x,pointer.y],"stage_pointer":[stage_pointer.x,stage_pointer.y],
            "stage_origin":[stage.x,stage.y],"hand_origin":[hand.x,hand.y],
            "pressed_card":self.held.as_ref().map(|h|h.id),"dragging":self.held.as_ref().is_some_and(|h|h.moved),"aimed_card":Value::Null,
            "cards":cards,"effects":self.effects.len(),"flights":self.hand.flights.len(),
            "ally_animation":self.ally.player.get_current_animation().to_string(),"boss_animation":self.boss.player.get_current_animation().to_string(),
            "ally_scene":self.ally.root.get_scene_file_path().to_string(),"boss_scene":self.boss.root.get_scene_file_path().to_string(),
            "ending":self.finishing.map(|(result,time)|json!({"result":result,"elapsed":time})),
            "settings_open":self.settings.is_open(),"move_list_open":self.move_list.is_open(),"rejected_card":self.rejected.map(|(id,_)|id),"energy_feedback":self.energy.feedback_remaining(),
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
        if self.held.is_some() {
            self.trace("input.cancel", json!({"reason":reason}));
        }
        self.held = None;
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
        self.hand.hit_card(self.pointer_in(&self.hand.anchor))
    }
    pub fn cancel(&mut self) {
        self.cancel_reason("focus_lost");
    }
    fn pointer_in(&self, node: &Gd<Control>) -> Vector2 {
        let pointer = self.event_pointer;
        #[cfg(feature = "test-harness")]
        let pointer = pointer.or(self.test_pointer);
        pointer
            .map(|p| node.get_global_transform_with_canvas().affine_inverse() * p)
            .unwrap_or_else(|| node.get_local_mouse_position())
    }
    pub fn input(&mut self, event: Gd<InputEvent>, battle: &mut DemoCombat) {
        if self.closing_phase.is_some() {
            return;
        }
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
                self.audio.play(Sound::Cancel);
                self.cancel_reason("right_button");
                return;
            }
            if button.get_button_index() != MouseButton::LEFT {
                return;
            }
            if button.is_pressed() {
                if let Some(card) = self.hit_card()
                    && !battle.snapshot().reserved_cards.contains(&card)
                {
                    self.begin_card_drag(card, battle);
                }
            } else if let Some(mut press) = self.held.take()
                && let Some(kind) = battle.card_kind(press.id)
            {
                press.moved |= self.pointer_in(&self.hand.anchor).distance_to(press.origin) > 8.0;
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
            let p = self.pointer_in(&self.hand.anchor);
            let was_dragging = self.held.as_ref().is_some_and(|h| h.moved);
            if let Some(held) = &mut self.held
                && p.distance_to(held.origin) > 8.0
            {
                held.moved = true;
            }
            if !was_dragging && self.held.as_ref().is_some_and(|h| h.moved) {
                self.trace("input.drag_started", json!({}));
            }
            if (self.held.is_some()) && self.elapsed - self.last_pointer_trace >= 0.2 {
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
        let p = self.pointer_in(&self.hand.anchor);
        if let Some(c) = self.hand.cards.iter().find(|c| c.id == id) {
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
    pub fn test_set_pointer(&mut self, position: Vector2) {
        self.test_pointer = Some(position);
    }
    #[cfg(feature = "test-harness")]
    pub fn test_cancel_drag(&mut self) {
        self.cancel_reason("test_harness");
    }
    #[cfg(feature = "test-harness")]
    pub fn test_hover_update(&mut self, battle: &mut DemoCombat, id: u64, dt: f32) {
        self.event_pointer = self
            .hand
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
            self.energy.reject();
        }
        self.audio.play(Sound::Cancel);
    }
    pub(crate) fn submit(&mut self, battle: &mut DemoCombat, id: u64, target: Target) {
        if self.overlay_open() || self.piles.is_open() {
            return;
        }
        self.trace("input.submit_attempt",json!({"card_id":id,"card":battle.card_kind(id),"target":target,"battle":battle.diagnostic_state()}));
        if let Err(err) = battle.submit_card(id, target) {
            self.reject_card(id, err == CombatError::InsufficientSpirit);
        } else {
            self.refresh_end_turn(battle);
            self.audio.play(Sound::Submit);
        }
        self.cancel_reason("submission_complete");
    }
    fn sync_cards(&mut self, battle: &DemoCombat, s: &DemoSnapshot, dt: f32) {
        if self
            .held
            .as_ref()
            .is_some_and(|h| !battle.can_begin_card_drag(h.id))
        {
            self.cancel_reason("card_interaction_locked");
        }
        let hand_ids = &s.zones.hand;
        if self
            .held
            .as_ref()
            .is_some_and(|h| !hand_ids.contains(&h.id))
        {
            self.cancel_reason("selected_card_left_hand");
        }
        let start = self.draw_position_in_hand();
        for (id, kind) in self.hand.reconcile(battle, s, start) {
            self.trace("ui.card_created", json!({"card_id":id,"card":kind.name()}));
        }
        let hover = if self.held.is_none()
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
        self.hand.layout(
            battle,
            s,
            HandLayout {
                held: self.held.as_ref(),
                hover,
                cursor: self.pointer_in(&self.hand.anchor),
                overlay_open: self.overlay_open(),
                pile_open: self.piles.is_open(),
                rejected: self.rejected,
                elapsed: self.elapsed,
            },
            dt,
        );
        self.arrow.clear_points();
        self.target_glow.clear_points();
        self.area.hide();
        let active = self.held.as_ref().filter(|h| h.moved).map(|h| h.id);
        if let Some(id) = active
            && let Some(kind) = battle.card_kind(id)
        {
            self.area.set_visible(
                std::env::var("SHANHAI_DEBUG_REGIONS").is_ok_and(|v| v == "1")
                    && kind.target() != Target::Boss,
            );
            if kind.target() == Target::Boss {
                let start = self
                    .hand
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
            .anchor
            .get_global_transform_with_canvas()
            .affine_inverse()
            * center
    }

    fn consume_events(&mut self, events: Vec<CombatEvent>) {
        for event in events {
            self.trace("presentation.event", json!({"effect":event}));
            match event {
                CombatEvent::EvolutionTriggered => {
                    self.cancel_reason("evolution");
                    self.piles.close();
                    self.pinned = None;
                    self.audio.play(Sound::Guard);
                    self.effects
                        .sheet(ALLY + Vector2::new(0., -140.), "shield", 2.5, 0.);
                }
                CombatEvent::EvolutionStarted => {
                    self.cancel_reason("evolution_transition");
                    self.ally.play("cry");
                    self.audio.play(Sound::Evolution);
                    for i in 0..5 {
                        let angle = i as f32 * 1.2566;
                        self.effects.sheet(
                            ALLY + Vector2::new(angle.cos() * 80., -150. + angle.sin() * 65.),
                            "wave",
                            2.3,
                            i as f32 * 0.12,
                        );
                    }
                    self.effects.particles(
                        ALLY + Vector2::new(0., -140.),
                        "mote",
                        Color::from_rgb(0.5, 1.5, 1.3),
                    );
                    self.effects.flash_alpha = 0.3;
                }
                CombatEvent::EvolutionCompleted => {
                    self.set_ally_form(GrowthStage::Two);
                    self.ally.play("cry");
                    self.audio.play(Sound::Ultimate);
                    self.effects.shake = 18.;
                    self.effects.flash_alpha = 0.65;
                    self.effects.blur_timer = 0.25;
                    self.effects
                        .sheet(ALLY + Vector2::new(0., -150.), "burst", 3., 0.);
                    self.effects
                        .particles(ALLY + Vector2::new(0., -140.), "spark", Color::WHITE);
                }
                CombatEvent::ProtectedHit => {
                    self.effects
                        .sheet(ALLY + Vector2::new(0., -140.), "shield", 2.6, 0.);
                    self.effects.particles(
                        ALLY + Vector2::new(60., -150.),
                        "mote",
                        Color::from_rgb(0.6, 1.5, 1.3),
                    );
                    self.audio.play(Sound::Guard);
                }
                CombatEvent::ActionStarted { .. } => {}
                CombatEvent::ComboStarted(combo, stage) => {
                    self.audio.play(Sound::Combo);
                    self.source_style = if combo == ComboId::Ultimate { 5 } else { 4 };
                    if combo == ComboId::Ultimate {
                        self.ultimate_remaining = combo.definition().duration;
                        self.audio.play(Sound::Charge);
                        self.effects.ultimate_effect();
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
                        self.audio.play(Sound::Guard);
                        self.effects
                            .sheet(ALLY + Vector2::new(0., -140.), "shield", 3., 0.45);
                    } else if combo == ComboId::Fracture {
                        self.audio.play(Sound::Status);
                        self.effects.sound_wave(BOSS + Vector2::new(0., -150.));
                    }
                    if stage == GrowthStage::Two {
                        self.effects.particles(
                            ALLY + Vector2::new(0., -150.),
                            "mote",
                            Color::from_rgb(0.5, 1.5, 1.3),
                        );
                        self.effects.sheet(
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
                    self.effects.floating_message(
                        Target::Ally,
                        combo.definition().name,
                        Color::from_rgb(1.0, 0.85, 0.3),
                    );
                    if combo == ComboId::Normal {
                        self.effects
                            .sheet(BOSS + Vector2::new(0., -145.), "wave", 2.2, 0.0);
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
                    if guard_after > guard_before {
                        self.audio.play(Sound::Guard);
                    } else if (0..8).any(|i| new[i] > old[i]) {
                        self.audio.play(Sound::Status);
                    }
                }
                CombatEvent::CardPlayed(kind) => {
                    let animation =
                        if self.content_ally_scene == "res://scenes/creatures/zheng_young.tscn" {
                            kind.stage_one_content()
                                .map(|c| c.animation.clone())
                                .unwrap_or_else(|| kind.animation().into())
                        } else {
                            kind.animation().into()
                        };
                    self.source_style = match animation.as_str() {
                        "horn" | "pounce" => 1,
                        "sweep" => 2,
                        "cry" => 3,
                        _ => 0,
                    };
                    if self.source_style == 3 {
                        self.effects.sound_wave(ALLY + Vector2::new(0.0, -150.0));
                    }
                    self.ally.play(&animation);
                    if animation == "cry" {
                        self.audio.play(Sound::Cry);
                    }
                    if matches!(animation.as_str(), "charge" | "breath") {
                        self.audio.play(Sound::Charge);
                    }
                    if kind.upgraded(self.actor_stage) {
                        self.effects.particles(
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
                    } else if animation == "guard" || animation == "bind" {
                        "shield"
                    } else {
                        "wave"
                    };
                    self.effects
                        .sheet(pos, sheet, if kind.is_attack() { 2.4 } else { 2.0 }, 0.16);
                    self.effects.particles(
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
                    if m == BossMove::DazzlingCry {
                        self.audio.play(Sound::Cry);
                    }
                    match m {
                        BossMove::BorrowFusang => {
                            self.effects.gather_sunlight();
                            self.effects.sheet(
                                BOSS + Vector2::new(0.0, -180.0),
                                "shield",
                                1.5,
                                0.0,
                            );
                            self.effects.particles(
                                BOSS + Vector2::new(0.0, -260.0),
                                "feather",
                                Color::WHITE,
                            );
                        }
                        BossMove::FoldedWingRest => self.effects.particles(
                            BOSS + Vector2::new(0.0, -200.0),
                            "feather",
                            Color::WHITE,
                        ),
                        BossMove::ThreeLegFlurry => {
                            for i in 0..3 {
                                self.effects.sheet(
                                    ALLY + Vector2::new(i as f32 * 25.0 - 25.0, -140.0),
                                    "claw",
                                    1.1,
                                    i as f32 * 0.15,
                                );
                            }
                        }
                        BossMove::Sunfire => {
                            self.effects.blur_timer = 0.35;
                            self.effects
                                .sheet(Vector2::new(780.0, 480.0), "sunfire", 6.0, 0.16);
                            self.effects.particles(
                                ALLY + Vector2::new(0.0, -120.0),
                                "spark",
                                Color::WHITE,
                            );
                        }
                        _ => {
                            self.effects.sheet(
                                ALLY + Vector2::new(0.0, -130.0),
                                if m == BossMove::DazzlingCry {
                                    "wave"
                                } else {
                                    "burst"
                                },
                                1.4,
                                0.0,
                            );
                            self.effects.particles(
                                ALLY + Vector2::new(0.0, -90.0),
                                "spark",
                                Color::WHITE,
                            );
                        }
                    }
                }
                CombatEvent::PhaseChanged(p) => {
                    self.effects.gather_sunlight();
                    // The tutorial's HP phases change behaviour, not growth form.
                    // Its production actor already uses the encounter's final stage.
                    let terminal_form =
                        self.content_enemy_scene != "res://scenes/creatures/jinwu.tscn";
                    self.boss.play(match (terminal_form, p) {
                        (true, BossPhase::BorrowingLight) => "borrow",
                        (true, _) => "sunfire",
                        (false, BossPhase::BorrowingLight) => "phase2",
                        (false, _) => "phase3",
                    });
                    self.effects.particles(
                        BOSS + Vector2::new(0.0, -260.0),
                        "feather",
                        Color::WHITE,
                    );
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
                    self.effects.impact_shape(target, self.source_style, strong);
                    self.audio.play(if damage == 0 {
                        Sound::Guard
                    } else if self.source_style == 5 && strong {
                        Sound::Ultimate
                    } else if self.source_style == 1 {
                        Sound::Horn
                    } else if strong {
                        Sound::Heavy
                    } else {
                        match self.source_style {
                            2 => Sound::Tail,
                            _ => Sound::Claw,
                        }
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
                        self.effects.sheet(
                            (if target == Target::Boss { BOSS } else { ALLY })
                                + Vector2::new(0.0, -145.0),
                            "shield",
                            2.5,
                            0.0,
                        );
                    }
                    self.effects.damage_number(target, damage, blocked);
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
    fn sync_content_actors(&mut self, b: &crate::duel::DuelCombat) {
        use crate::battle_flow::ClosingPhase;
        let regressed = b.snapshot().closing.is_some_and(|c| {
            matches!(
                c.phase,
                ClosingPhase::Regression | ClosingPhase::Collapse | ClosingPhase::Black
            ) && c.victory
        });
        let ally_path = if regressed {
            b.regression_scene().unwrap()
        } else {
            &b.stage().presentation.scene
        };
        if self.content_ally_scene != ally_path {
            self.ally.player.stop();
            self.stage.remove_child(&self.ally.root);
            self.ally.root.queue_free();
            self.ally = actor_resource(&mut self.stage, ally_path, "zheng", ALLY);
            self.content_ally_scene = ally_path.into();
            self.ally.play("idle");
        }
        let enemy_path = &b
            .catalog
            .stage(&b.snapshot().enemy_stage)
            .unwrap()
            .presentation
            .scene;
        if self.content_enemy_scene != *enemy_path {
            self.boss.player.stop();
            self.stage.remove_child(&self.boss.root);
            self.boss.root.queue_free();
            self.boss = actor_resource(&mut self.stage, enemy_path, "jinwu", BOSS);
            self.content_enemy_scene = enemy_path.clone();
            self.boss.play("idle");
        }
        self.actor_stage = if b.stage().ordinal == 1 {
            GrowthStage::One
        } else {
            GrowthStage::Two
        };
    }
    fn consume_content_events(
        &mut self,
        events: Vec<crate::duel::DuelEvent>,
        b: &crate::duel::DuelCombat,
    ) {
        use crate::battle_flow::ClosingPhase;
        use crate::duel::DuelEvent;
        for event in events {
            match event {
                DuelEvent::Card(index) => self.consume_events(vec![CombatEvent::CardPlayed(
                    CardKind::Content(index as u32),
                )]),
                DuelEvent::Combo(index) => {
                    self.audio.play(Sound::Combo);
                    let recipe = &b.catalog.combos[index];
                    self.source_style = if recipe.ultimate { 5 } else { 4 };
                    self.combo_hit = 0;
                    self.effects.floating_message(
                        Target::Ally,
                        &recipe.name,
                        Color::from_rgb(1., 0.85, 0.3),
                    );
                    if recipe.ultimate {
                        self.ultimate_remaining = recipe.duration;
                        self.effects.ultimate_effect();
                        self.audio.play(Sound::Charge);
                    }
                }
                DuelEvent::Enemy(index) => {
                    let action = &b.catalog.actions[index];
                    if !action.components.is_empty() {
                        self.effects.floating_message(
                            Target::Boss,
                            &action.name,
                            Color::from_rgb(1., 0.65, 0.2),
                        );
                        if action.ultimate {
                            self.effects.blur_timer = 0.4;
                            self.audio.play(Sound::Charge);
                        }
                        continue;
                    }
                    let m = match action.animations.first().map(|v| v.clip.as_str()) {
                        Some("borrow") => BossMove::BorrowFusang,
                        Some("flurry") => BossMove::ThreeLegFlurry,
                        Some("cry") => BossMove::DazzlingCry,
                        Some("sunfire") => BossMove::Sunfire,
                        Some("rest") => BossMove::FoldedWingRest,
                        _ => BossMove::ScorchPounce,
                    };
                    self.consume_events(vec![CombatEvent::BossActed(m)]);
                }
                DuelEvent::Animation { enemy, clip } => {
                    if enemy {
                        self.boss.play(&clip);
                    } else {
                        self.ally.play(&clip);
                    }
                }
                DuelEvent::Hit {
                    enemy,
                    damage,
                    blocked,
                } => self.consume_events(vec![CombatEvent::Hit {
                    target: if enemy { Target::Boss } else { Target::Ally },
                    damage,
                    blocked,
                }]),
                DuelEvent::State {
                    enemy,
                    before,
                    after,
                } => self.consume_events(vec![CombatEvent::StateChanged {
                    target: if enemy { Target::Boss } else { Target::Ally },
                    before: before.status,
                    after: after.status,
                    guard_before: before.guard,
                    guard_after: after.guard,
                }]),
                DuelEvent::Protected => self.consume_events(vec![CombatEvent::ProtectedHit]),
                DuelEvent::EvolutionTriggered => {
                    self.consume_events(vec![CombatEvent::EvolutionTriggered])
                }
                DuelEvent::EvolutionStarted => {
                    self.consume_events(vec![CombatEvent::EvolutionStarted])
                }
                DuelEvent::EvolutionCompleted => {
                    self.sync_content_actors(b);
                    self.ally.play("cry");
                    self.effects.flash_alpha = 0.65;
                    self.effects.shake = 18.;
                    self.audio.play(Sound::Ultimate);
                }
                DuelEvent::Turn(_) => {}
                DuelEvent::Closing(phase) => {
                    self.closing_phase = Some(phase);
                    self.pinned = None;
                    self.cancel();
                    self.piles.close();
                    self.move_list.close();
                    self.settings.close();
                    self.choice.root.hide();
                    self.intent.hide();
                    self.end_turn.set_disabled(true);
                    self.hud.hide();
                    self.ally_ui
                        .caption
                        .get_parent()
                        .unwrap()
                        .cast::<Control>()
                        .hide();
                    self.boss_ui
                        .caption
                        .get_parent()
                        .unwrap()
                        .cast::<Control>()
                        .hide();
                    self.ending.hide();
                    match phase {
                        ClosingPhase::EnemyUltimate => {
                            let clip = b
                                .finale_action()
                                .and_then(|a| a.animations.first())
                                .map(|a| a.clip.as_str())
                                .unwrap_or("sunfire");
                            self.boss.play(clip);
                            self.effects.gather_sunlight();
                            self.effects.sheet(
                                BOSS + Vector2::new(-100., -180.),
                                "sunfire",
                                5.,
                                0.,
                            );
                            self.audio.play(Sound::Charge);
                        }
                        ClosingPhase::Clash => {
                            self.ally.play("horn");
                            self.effects.duel_clash();
                            self.effects.ultimate_effect();
                            self.effects.sheet(Vector2::new(800., 470.), "wave", 6., 0.);
                            self.effects
                                .sheet(Vector2::new(800., 470.), "sunfire", 5., 0.);
                            self.effects.shake = 25.;
                            self.audio.play(Sound::Ultimate);
                        }
                        ClosingPhase::Counterkill => {
                            self.boss.play("defeat");
                            self.effects
                                .sheet(BOSS + Vector2::new(0., -130.), "burst", 5., 0.);
                            self.effects.flash_alpha = 0.8;
                            self.audio.play(Sound::Ultimate);
                        }
                        ClosingPhase::Regression => {
                            self.sync_content_actors(b);
                            self.ally.play(crate::content_resources::REGRESSION_CLIP);
                            self.effects
                                .sheet(ALLY + Vector2::new(0., -70.), "wave", 2., 0.);
                        }
                        ClosingPhase::Fallen => self.ally.play("defeat"),
                        ClosingPhase::Collapse => {}
                        ClosingPhase::Black => {
                            self.audio.finish();
                            self.effects.reset();
                            self.ally.player.stop();
                            self.boss.player.stop();
                            self.veil.set_color(Color::BLACK);
                        }
                    }
                }
            }
        }
    }
    pub fn update(&mut self, battle: &mut DemoCombat, dt: f32) {
        self.elapsed += dt;
        self.energy.tick(dt);
        self.rejected = self
            .rejected
            .and_then(|(id, t)| (t > dt).then_some((id, t - dt)));
        let viewport = self.stage.get_viewport_rect();
        let inverse = self
            .stage
            .get_global_transform_with_canvas()
            .affine_inverse();
        let top = inverse * viewport.position;
        let size = inverse * (viewport.position + viewport.size) - top;
        let room = self.stage.get_parent().unwrap().cast::<Control>();
        self.settings.layout(Vector2::ZERO, room.get_size());
        let s = battle.snapshot();
        self.audio
            .update(dt, s.tutorial.is_none() && s.phase == CombatPhase::Finished);
        self.move_list.configure(battle);
        self.move_list.update(room.get_size(), &s);
        if battle.is_runtime() {
            self.ending.hide();
        }
        self.piles.layout(top, size);
        self.choice.layout(top, size);
        self.effects.layout(top, size);
        self.ultimate_remaining = (self.ultimate_remaining - dt).max(0.0);
        if self.ultimate_remaining <= 0.0
            && let Some(result) = self.pending_finish.take()
        {
            self.start_ending(result);
        }
        self.consume_events(battle.drain_events());
        let form = if s.evolution_remaining_ms > 0 && s.evolution_remaining_ms <= 900 {
            GrowthStage::Two
        } else {
            s.stage
        };
        if let Some(b) = &mut battle.duel {
            self.sync_content_actors(b);
            let events = b.events();
            self.consume_content_events(events, b);
        } else {
            self.set_ally_form(form);
        }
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
        self.energy.refresh(s.available_energy, dt);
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
        let effect = if let Some(b) = &battle.duel {
            let action = &b.catalog.actions[b.intent_index()];
            let mut parts = vec![format!(
                "{} {}",
                symbol("attack", 30),
                hits.iter()
                    .map(i32::to_string)
                    .collect::<Vec<_>>()
                    .join(" / ")
            )];
            if hits.is_empty() {
                parts.clear();
            }
            let components = if action.components.is_empty() {
                vec![action]
            } else {
                action
                    .components
                    .iter()
                    .filter_map(|id| b.catalog.action(id))
                    .collect()
            };
            for part in components {
                for cue in &part.effects {
                    use crate::content::{Effect, StatusKind};
                    match &cue.effect {
                        Effect::Shield { amount } => {
                            parts.push(format!("{} {amount}", symbol("guard", 28)))
                        }
                        Effect::Status {
                            target,
                            status,
                            amount,
                        } => parts.push(format!(
                            "{} {}",
                            symbol(
                                match status {
                                    StatusKind::Weak => "stun",
                                    StatusKind::Exposed => "exposed",
                                    StatusKind::Radiance => "radiance",
                                    _ => "hunt",
                                },
                                28
                            ),
                            if *target == crate::content::EffectTarget::Enemy
                                && s.ally.status.invulnerable
                            {
                                0
                            } else {
                                *amount
                            }
                        )),
                        _ => {}
                    }
                }
            }
            if parts.is_empty() {
                symbol("rest", 32)
            } else {
                parts.join("  ")
            }
        } else {
            effect
        };
        self.intent.set_text(&format!(
            "[center]{}   {} {}张[/center]",
            effect,
            symbol("draw", 28),
            s.boss.action_counter
        ));
        self.choice.update(battle, &s);
        self.piles.update(battle, &s);
        self.sync_cards(battle, &s, dt);
        self.update_guidance(&s, battle, dt);
        self.effects
            .update_lighting(s.boss.phase, dt, self.elapsed, self.finishing.is_some());
        self.hand.advance_flights(dt);
        let finished_pose =
            self.finishing.is_some() || self.tutorial_end_pose || self.closing_phase.is_some();
        self.ally.tick(dt, "idle", finished_pose);
        self.boss.tick(
            dt,
            if battle.is_runtime() {
                "idle"
            } else {
                s.boss.phase.idle()
            },
            finished_pose,
        );
        let offset = self.effects.advance(
            dt,
            self.elapsed,
            self.ultimate_remaining > 0.0
                || s.evolution_remaining_ms > 0
                || matches!(
                    self.closing_phase,
                    Some(
                        crate::battle_flow::ClosingPhase::EnemyUltimate
                            | crate::battle_flow::ClosingPhase::Clash
                    )
                ),
        );
        let ap = self.ally.root.get_position();
        let bp = self.boss.root.get_position();
        self.ally.root.set_position(ap + offset);
        self.boss.root.set_position(bp + offset);
        if let Some(b) = &battle.duel
            && let Some(closing) = b.snapshot().closing
        {
            let start = if closing.victory { 8.8 } else { 1.2 };
            let length = if closing.victory { 2.0 } else { 1.4 };
            let fade = ((closing.age - start) / length).clamp(0., 1.);
            self.veil.set_color(Color::from_rgba(0., 0., 0., fade));
            self.ending.hide();
            self.hud
                .set_modulate(Color::from_rgba(1., 1., 1., 1. - fade));
        }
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

impl BattleView {
    pub fn overlay_open(&self) -> bool {
        self.settings.is_open() || self.move_list.is_open()
    }
    pub fn toggle_settings(&mut self) {
        if self.closing_phase.is_some() {
            return;
        }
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
        if self.closing_phase.is_some() {
            return;
        }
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
        self.move_list.configure(battle);
        self.move_list.update(room.get_size(), &battle.snapshot());
        self.trace("input.move_list", json!({"open":self.move_list.is_open()}));
    }
    pub fn set_volume(&mut self, channel: VolumeChannel, value: f64) {
        let percent = value.round().clamp(0., 100.) as u8;
        self.audio.set_volume(channel, percent);
        self.settings.set_percent(channel, percent);
    }
    pub(crate) fn into_world_settings(mut self) -> SettingsUi {
        self.stop_feedback();
        self.settings.close();
        self.settings
    }
    pub fn stop_feedback(&mut self) {
        self.audio.shutdown();
        self.ally.player.stop();
        self.boss.player.stop();
    }
    pub fn reset_feedback(&mut self) {
        self.closing_phase = None;
        self.audio.reset();
        self.cancel();
        self.settings.close();
        self.move_list.close();
        self.guidance.reset();
        self.rejected = None;
        self.energy.reset();
        self.pinned = None;
        self.finishing = None;
        self.pending_finish = None;
        self.tutorial_end_pose = false;
        self.ending_logged = false;
        self.ultimate_remaining = 0.0;
        self.piles.close();
        self.hud.set_modulate(Color::WHITE);
        self.hud.show();
        self.ally_ui
            .caption
            .get_parent()
            .unwrap()
            .cast::<Control>()
            .show();
        self.boss_ui
            .caption
            .get_parent()
            .unwrap()
            .cast::<Control>()
            .show();
        self.veil.set_color(Color::TRANSPARENT_BLACK);
        self.ending.set_modulate(Color::TRANSPARENT_BLACK);
        self.intent.show();
        self.ally_ui.reset_opacity();
        self.boss_ui.reset_opacity();
        self.effects.reset();
        self.hand.reset();
        self.ally.kick = 0.0;
        self.boss.kick = 0.0;
        self.ally.flash = 0.0;
        self.boss.flash = 0.0;
        self.ally.play("idle");
        self.boss.play("idle");
    }
    fn status_blocked(&self) -> bool {
        self.overlay_open()
            || self.piles.is_open()
            || self.choice.root.is_visible()
            || self.closing_phase.is_some()
            || self.finishing.is_some()
            || self.tutorial_end_pose
    }
    pub fn inspect_status_click(&mut self, event: &Gd<InputEvent>) {
        if self.status_blocked() {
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
                    .status_at(b.get_position())
                    .map(|i| (Target::Ally, i))
                    .or_else(|| {
                        self.boss_ui
                            .status_at(b.get_position())
                            .map(|i| (Target::Boss, i))
                    });
            }
        }
    }
    pub(crate) fn refresh_end_turn(&mut self, battle: &DemoCombat) {
        let enabled = !self.piles.is_open() && !self.overlay_open() && battle.can_end_turn();
        self.end_turn.set_disabled(!enabled);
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
                self.hand
                    .cards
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
        let target_extent = if s.tutorial.is_some_and(|t| t.end_turn_step()) {
            self.end_turn.get_size() * 0.5 + Vector2::new(15., 15.)
        } else {
            Vector2::splat(65.)
        };
        self.guidance.update(
            s,
            Gesture {
                origin,
                target,
                target_extent,
                holding: self.held.is_some(),
            },
            self.overlay_open() || self.piles.is_open(),
            dt,
        );
        self.refresh_end_turn(battle);
        self.end_turn
            .set_modulate(if s.tutorial.is_some_and(|t| t.end_turn_step()) {
                Color::from_rgb(1.1 + (self.elapsed * 4.).sin().abs() * 0.25, 1.15, 0.8)
            } else {
                Color::WHITE
            });
        if self.status_blocked() || s.evolution_active || s.phase == CombatPhase::Finished {
            self.pinned = None;
        }
        let detail = self.pinned.and_then(|(target, i)| {
            if target == Target::Ally {
                self.ally_ui.detail_for(i)
            } else {
                self.boss_ui.detail_for(i)
            }
        });
        if detail.is_none() {
            self.pinned = None;
        }
        self.inspector.set_visible(detail.is_some());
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
}
