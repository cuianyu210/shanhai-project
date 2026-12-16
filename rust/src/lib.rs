#[cfg(all(feature = "test-harness", not(debug_assertions)))]
compile_error!("test-harness exposes debug battle controls and must not ship in release builds");

mod actor_view;
mod advisor;
mod battle_effects;
mod card_grid;
mod energy_ui;
mod evolution_state;
mod ui_common;
use godot::classes::{INode2D, Node2D};
use godot::prelude::*;

pub mod battle_flow;
pub mod card_text;
mod card_view;
pub mod cards;
mod choice_ui;
pub mod combat;
pub mod combos;
pub mod content;
mod content_resources;
pub mod diagnostics;
pub mod duel;
mod engine_logger;
mod feedback_audio;
mod guidance_ui;
mod hand_ui;
mod move_list_ui;
mod pile_ui;
mod presentation;
mod save_store;
mod status_ui;
pub mod targeting;
pub mod tutorial;
pub mod world;
mod world_view;
use diagnostics::DiagnosticLog;
use godot::classes::{Engine, InputEventKey, InputEventMouseButton, Logger, Os, ProjectSettings};
use serde_json::json;
use world::{GameFlow, GameSession};

struct ShanhaiProjectExtension;

#[gdextension]
unsafe impl ExtensionLibrary for ShanhaiProjectExtension {}

#[derive(GodotClass)]
#[class(base=Node2D)]
struct ShanhaiProject {
    base: Base<Node2D>,
    battle: combat::DemoCombat,
    view: Option<presentation::BattleView>,
    session: Option<GameSession>,
    village: Option<world_view::WorldView>,
    saves: Option<save_store::Store>,
    exiting: bool,
    log: Option<DiagnosticLog>,
    engine_log: Option<Gd<Logger>>,
    advisor: Option<advisor::AdvisorFeed>,
    monitor_seconds: f64,
    monitor_frames: u32,
    max_frame_seconds: f64,
    max_update_ms: f64,
    slow_frames: u32,
    last_viewport: Vector2,
    io_warned: bool,
    seed: u64,
}

#[godot_api]
impl INode2D for ShanhaiProject {
    fn init(base: Base<Node2D>) -> Self {
        let seed = std::env::var("SHANHAI_SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| {
                use std::sync::atomic::{AtomicU64, Ordering};
                static SERIAL: AtomicU64 = AtomicU64::new(0);
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos() as u64
                    ^ (u64::from(std::process::id()) << 32)
                    ^ SERIAL.fetch_add(1, Ordering::Relaxed)
            });
        Self {
            base,
            battle: combat::DemoCombat::new_tutorial(seed),
            view: None,
            session: None,
            village: None,
            saves: None,
            exiting: false,
            log: None,
            engine_log: None,
            advisor: None,
            monitor_seconds: 0.0,
            monitor_frames: 0,
            max_frame_seconds: 0.0,
            max_update_ms: 0.0,
            slow_frames: 0,
            last_viewport: Vector2::ZERO,
            io_warned: false,
            seed,
        }
    }

    fn ready(&mut self) {
        match GameSession::new() {
            Ok(session) => self.session = Some(session),
            Err(e) => {
                self.stop_invalid_session(&format!("汤谷地图配置错误: {e}"));
                return;
            }
        }
        let content_text =
            godot::classes::FileAccess::get_file_as_string("res://content/opening.json")
                .to_string();
        match content::load_game_catalog(&content_text)
            .and_then(|catalog| {
                content_resources::validate(&catalog)?;
                Ok(catalog)
            })
            .and_then(content::install_runtime_catalog)
        {
            Ok(()) => {}
            Err(error) => {
                godot_error!("Content load failed: {error}");
                self.stop_invalid_session("游戏配置与当前版本不匹配或无法加载，请检查游戏文件。");
                return;
            }
        }
        if !cfg!(feature = "test-harness")
            || std::env::var("SHANHAI_LEGACY_VALIDATION").as_deref() != Ok("1")
        {
            self.battle = combat::DemoCombat::new_runtime_tutorial(self.seed);
        }

        let project = std::env::var("SHANHAI_LOG_DIR").unwrap_or_else(|_| {
            ProjectSettings::singleton()
                .globalize_path("res://output/logs")
                .to_string()
        });
        let fallback = ProjectSettings::singleton()
            .globalize_path("user://diagnostics")
            .to_string();
        let metadata = json!({"engine":Engine::singleton().get_version_info().get("string").map(|v|v.to_string()),
            "engine_executable":Os::singleton().get_executable_path().to_string(),"version":env!("CARGO_PKG_VERSION"),"api":"4.5","seed":self.seed,
            "build_id":env!("SHANHAI_BUILD_ID"),"content":content::runtime_catalog().fingerprint(),
            "test_harness":cfg!(feature="test-harness"),"os":std::env::consts::OS,"arch":std::env::consts::ARCH,
            "preferred_log_root":project});
        let result = DiagnosticLog::start(&project, metadata.clone()).or_else(|primary| {
            let mut meta = metadata;
            meta["primary_path_error"] = json!(primary.to_string());
            DiagnosticLog::start(&fallback, meta)
        });
        match result {
            Ok(log) => {
                // Register the typed backtrace class before Godot dynamically supplies
                // its first instance through the logger callback (gdext 0.5.6).
                let _ = godot::classes::ScriptBacktrace::class_id();
                let mut relay = engine_logger::DemoEngineLogger::new_gd();
                relay.bind_mut().attach(log.clone());
                let relay = relay.upcast::<Logger>();
                Os::singleton().add_logger(&relay);
                self.engine_log = Some(relay);
                self.battle.enable_diagnostics(log.clone());
                godot_print!("SHANHAI_LOG_DIR {}", log.directory().display());
                self.log = Some(log);
            }
            Err(err) => godot_warn!("Diagnostic log unavailable; battle continues: {err}"),
        }
        let mut root = self.to_gd().upcast::<Node2D>();
        self.saves = save_store::Store::for_launch();
        if let Some(store) = &mut self.saves {
            match store.load() {
                Ok(Some((session, volume))) => {
                    self.session = Some(session);
                    let mut room =
                        root.get_node_as::<godot::classes::Control>("StageLayer/CombatRoom");
                    let mut settings = guidance_ui::SettingsUi::new(&mut room, &root);
                    settings.restore_volume(volume);
                    self.enter_world(settings);
                    return;
                }
                Ok(None) => {}
                Err(e) => {
                    let message = format!("{e}\n{}", Os::singleton().get_user_data_dir());
                    godot_warn!("{message}");
                    if godot::classes::DisplayServer::singleton().get_name() != "headless" {
                        Os::singleton().alert(&message);
                    }
                    self.base_mut().set_process(false);
                    self.base().get_tree().quit_ex().exit_code(2).done();
                    return;
                }
            }
        }
        self.view = Some(presentation::BattleView::new(&mut root, &self.battle));
        if let Some(view) = &mut self.view {
            view.enable_diagnostics(self.log.clone());
        }
        if let Some(log) = &self.log {
            log.record(
                "INFO",
                "runtime.ready",
                json!({"state":self.battle.diagnostic_state()}),
            );
        }
        godot_print!("SHANHAI_DEMO_READY cards=20 input=mouse state=battle");
        #[cfg(feature = "test-harness")]
        if Os::singleton()
            .get_cmdline_user_args()
            .as_slice()
            .iter()
            .any(|a| *a == "--tanggu")
        {
            self.test_enter_village();
            return;
        }
        self.advisor = advisor::AdvisorFeed::start();
    }

    fn process(&mut self, delta: f64) {
        if self.village.is_some() {
            self.advance_world(delta as f32);
            return;
        }
        // Let the last black frame, sound shutdown and diagnostic events complete first.
        if let Some(outcome) = self.battle.duel.as_ref().and_then(|d| d.outcome())
            && outcome.branch.is_some()
        {
            self.session.as_mut().unwrap().finish_opening(outcome);
            self.enter_inn();
            return;
        }
        let started = std::time::Instant::now();
        let was_tutorial = self.battle.tutorial_state().is_some();
        if let Err(error) = self.battle.advance_time(delta as f32) {
            if error == combat::CombatError::IntegrityMismatch {
                self.stop_invalid_session("战斗数据校验失败，本局已停止。请重新启动游戏。");
                return;
            }
            if let Some(log) = &self.log {
                log.record(
                    "ERROR",
                    "runtime.advance_failed",
                    json!({"error":error,"delta":format!("{delta:?}")}),
                );
            }
        }
        if let Some(view) = &mut self.view {
            if was_tutorial && self.battle.tutorial_state().is_none() {
                view.reset_feedback();
            }
            view.update(&mut self.battle, delta as f32);
            if let Some(feed) = &self.advisor {
                feed.publish(&self.battle, view);
            }
        }
        self.max_update_ms = self
            .max_update_ms
            .max(started.elapsed().as_secs_f64() * 1000.0);
        self.monitor_seconds += delta.max(0.0);
        self.monitor_frames += 1;
        self.max_frame_seconds = self.max_frame_seconds.max(delta);
        if delta > 0.1 {
            self.slow_frames += 1;
        }
        let viewport = self.base().get_viewport_rect().size;
        if viewport != self.last_viewport {
            if let Some(log) = &self.log {
                log.record(
                    "INFO",
                    "runtime.viewport_changed",
                    json!({"size":[viewport.x,viewport.y]}),
                );
            }
            self.last_viewport = viewport;
        }
        if self.monitor_seconds >= 1.0 {
            if let Some(log) = &self.log {
                let violations = diagnostics::snapshot_violations(&self.battle.snapshot());
                if !violations.is_empty() {
                    log.record(
                        "ERROR",
                        "audit.invariant_violation",
                        json!({"violations":violations,"state":self.battle.diagnostic_state()}),
                    );
                }
                log.record(if self.slow_frames>0{"WARN"}else{"INFO"},"runtime.heartbeat",json!({
                    "frames":self.monitor_frames,"sample_seconds":self.monitor_seconds,"max_frame_ms":self.max_frame_seconds*1000.0,
                    "max_update_ms":self.max_update_ms,"frames_over_100ms":self.slow_frames,"state":self.battle.diagnostic_state(),
                    "presentation":self.view.as_ref().map(|v|v.diagnostic_state())}));
                if !self.io_warned
                    && let Some(error) = log.last_error()
                {
                    self.io_warned = true;
                    godot_warn!("Diagnostic write failed: {error}");
                }
            }
            self.monitor_seconds = 0.0;
            self.monitor_frames = 0;
            self.max_frame_seconds = 0.0;
            self.max_update_ms = 0.0;
            self.slow_frames = 0;
        }
    }
    fn input(&mut self, event: Gd<godot::classes::InputEvent>) {
        if let Some(v) = &self.village {
            if event.is_pressed() && !event.is_echo() {
                use world::life::LifeKey;
                if event.is_action_pressed("ui_cancel") {
                    self.on_settings();
                } else if !v.settings.is_open()
                    && let Some(s) = &mut self.session
                    && s.flow == GameFlow::Explore
                {
                    if event.is_action_pressed("explore_talk") {
                        s.world.interact();
                    } else {
                        for (action, key) in [
                            ("life_switch", LifeKey::Switch),
                            ("life_buy_first", LifeKey::BuyFirst),
                            ("life_buy_second", LifeKey::BuySecond),
                            ("life_guide", LifeKey::Guide),
                        ] {
                            if event.is_action_pressed(action) {
                                s.world.life_key(key);
                                break;
                            }
                        }
                    }
                }
            }
            return;
        }
        if let Ok(key) = event.clone().try_cast::<InputEventKey>()
            && matches!(
                key.get_keycode(),
                godot::global::Key::ESCAPE | godot::global::Key::F1
            )
        {
            if key.is_pressed() && !key.is_echo() {
                if key.get_keycode() == godot::global::Key::F1 {
                    self.on_move_list();
                } else {
                    self.on_settings();
                }
            }
            if let Some(mut viewport) = self.base().get_viewport() {
                viewport.set_input_as_handled();
            }
            return;
        }
        if let Some(view) = &mut self.view {
            view.inspect_status_click(&event);
        }
        if let Some(log) = &self.log
            && let Ok(button) = event.clone().try_cast::<InputEventMouseButton>()
        {
            let p = button.get_position();
            log.record("INFO","input.raw_button",json!({"input_id":format!("{:?}",event.instance_id()),"button":button.get_button_index().ord(),"pressed":button.is_pressed(),"viewport_position":[p.x,p.y]}));
        }
    }
    fn exit_tree(&mut self) {
        self.advisor = None;
        if let Some(mut view) = self.view.take() {
            // Shutdown must not restart idle animations or schedule fresh UI work.
            view.stop_feedback();
        }
        if let Some(relay) = self.engine_log.take() {
            Os::singleton().remove_logger(&relay);
        }
        if let Some(log) = &self.log {
            log.finish("scene_exit", self.battle.diagnostic_state());
        }
    }
    fn unhandled_input(&mut self, event: Gd<godot::classes::InputEvent>) {
        if let Some(view) = &mut self.view {
            view.input(event, &mut self.battle);
        }
    }
    fn on_notification(&mut self, what: godot::classes::notify::CanvasItemNotification) {
        use godot::classes::notify::CanvasItemNotification as Notice;
        if matches!(
            what,
            Notice::WM_WINDOW_FOCUS_OUT | Notice::WM_WINDOW_FOCUS_IN | Notice::WM_CLOSE_REQUEST
        ) && let Some(log) = &self.log
        {
            log.record(
                "INFO",
                "runtime.window_notification",
                json!({"notification":format!("{what:?}"),"state":self.battle.diagnostic_state()}),
            );
        }
        if what == Notice::WM_CLOSE_REQUEST && self.village.is_some() && self.saves.is_some() {
            self.save_and_exit();
        }
        if what == godot::classes::notify::CanvasItemNotification::WM_WINDOW_FOCUS_OUT
            && let Some(view) = &mut self.view
        {
            view.cancel();
        }
    }
}

impl ShanhaiProject {
    fn enter_inn(&mut self) {
        self.advisor = None;
        let settings = self.view.take().unwrap().into_world_settings();
        self.enter_world(settings);
    }
    fn enter_world(&mut self, settings: guidance_ui::SettingsUi) {
        if self.saves.is_some() {
            self.base().get_tree().set_auto_accept_quit(false);
        }
        let stage = self
            .base()
            .get_node_as::<godot::classes::Node>("StageLayer");
        let mut view = world_view::WorldView::new(stage.clone(), settings);
        let mut room = stage.get_node_as::<godot::classes::Control>("CombatRoom");
        room.hide();
        room.queue_free();
        let session = self.session.as_ref().unwrap();
        if let Some(log) = &self.log {
            log.record(
                "INFO",
                "world.awake",
                json!({"branch":session.branch,"regression":session.regression}),
            );
        }
        view.render(session, self.base().get_viewport_rect().size, 0.);
        self.village = Some(view);
        self.monitor_seconds = 0.;
    }
    fn save_and_exit(&mut self) {
        if self.exiting {
            return;
        }
        let (Some(v), Some(store), Some(session)) =
            (&mut self.village, &mut self.saves, &self.session)
        else {
            return;
        };
        match store.save(session, v.settings.volume()) {
            Ok(()) => {
                self.exiting = true;
                self.base().get_tree().quit();
            }
            Err(reason) => {
                godot_warn!("TANGGU_SAVE_FAILED {reason}");
                v.settings.save_failed(&reason);
            }
        }
    }
    fn advance_world(&mut self, dt: f32) {
        let size = self.base().get_viewport_rect().size;
        let session = self.session.as_mut().unwrap();
        let view = self.village.as_mut().unwrap();
        if !view.settings.is_open() {
            let dir = godot::classes::Input::singleton().get_vector(
                "walk_left",
                "walk_right",
                "walk_up",
                "walk_down",
            );
            session.advance([dir.x, dir.y], dt);
        }
        for event in session.world.events() {
            if let Some(log) = &self.log {
                log.record("INFO", "world.event", json!({"event":event}));
            }
        }
        view.render(session, size, dt);
        self.monitor_seconds += f64::from(dt);
        if self.monitor_seconds >= 1. {
            if let Some(log) = &self.log {
                log.record("INFO","world.heartbeat",json!({"map":session.world.map_id(),"feet":session.world.player(),"viewport":[size.x,size.y]}));
            }
            self.monitor_seconds = 0.;
        }
    }
    fn stop_invalid_session(&mut self, message: &str) {
        self.advisor = None;
        self.base_mut().set_process(false);
        self.base_mut().set_process_input(false);
        self.base_mut().set_process_unhandled_input(false);
        // Do not build a snapshot of the suspect model during shutdown.
        if let Some(log) = self.log.take() {
            log.record("ERROR", "audit.integrity_mismatch", json!({}));
            log.finish("integrity_mismatch", json!(null));
        }
        godot_error!("{message}");
        if godot::classes::DisplayServer::singleton().get_name() != "headless" {
            Os::singleton().alert(message);
        }
        self.base().get_tree().quit_ex().exit_code(2).done();
    }
}

#[godot_api]
impl ShanhaiProject {
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_enter_village(&mut self) {
        if self.view.is_some() {
            self.session.as_mut().unwrap().flow = GameFlow::Explore;
            self.enter_inn();
        }
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_world_state(&self) -> GString {
        let s = self.session.as_ref().unwrap();
        let jobs = s
            .world
            .actors()
            .filter_map(|(id, _, _)| s.world.activity(id).map(|job| (id, job)))
            .collect::<std::collections::BTreeMap<_, _>>();
        json!({"jobs":jobs,"arrival":s.world.arrival(),"life":s.world.life(),"focus":s.world.focus(),"map":s.world.map_id(),"feet":s.world.player(),"talk":s.world.speech(),"branch":s.branch,"regression":s.regression,"actors":s.world.actors().collect::<Vec<_>>()}).to_string().as_str().into()
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_duel_start(&mut self, mode: i64) {
        let mut catalog = content::runtime_catalog().clone();
        if mode == 1 {
            catalog.encounters[0].ally_stage = "zheng.two".into();
            catalog.encounters[0].evolution = false;
        }
        if mode == 2 {
            catalog.encounters[0].enemy_health = 6;
        }
        if mode == 3 {
            catalog.stages[2].actions = vec!["jinwu.pounce".into()];
            catalog.encounters[0].finale_action = Some("jinwu.pounce".into());
            catalog.actions[0].ultimate = true;
            catalog.encounters[0].evolution = false;
            catalog.actions[0].effects[0].effect = content::Effect::Damage {
                amount: 60,
                hits: 1,
                exposed_bonus: 0,
                weak_bonus: 0,
            };
        }
        self.battle = combat::DemoCombat::with_config(42, combat::DemoConfig::default());
        self.battle.duel = Some(Box::new(
            duel::DuelCombat::new(std::sync::Arc::new(catalog), "opening.duel", 42).unwrap(),
        ));
        if let Some(v) = &mut self.view {
            v.reset_feedback();
            v.update(&mut self.battle, 0.);
        }
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_duel_state(&self) -> GString {
        self.battle
            .duel
            .as_ref()
            .map(|b| serde_json::to_string(&b.snapshot()).unwrap())
            .unwrap_or_else(|| "null".into())
            .as_str()
            .into()
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_advance(&mut self, delta: f32) {
        let was_tutorial = self.battle.tutorial_state().is_some();
        let _ = self.battle.advance_time(delta);
        if let Some(view) = &mut self.view {
            if was_tutorial && self.battle.tutorial_state().is_none() {
                view.reset_feedback();
            }
            view.update(&mut self.battle, delta);
        }
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_snapshot(&self) -> VarDictionary {
        let s = self.battle.snapshot();
        let mut d = VarDictionary::new();
        d.set(
            "stage",
            if s.stage == cards::GrowthStage::Two {
                2
            } else {
                1
            },
        );
        d.set("evolving", s.evolution_active);
        d.set("evolution_ms", s.evolution_remaining_ms);
        d.set("invulnerable", s.ally.status.invulnerable);
        d.set("evolution_used", s.evolution_used);
        d.set("hp", s.ally.health);
        d.set("boss_hp", s.boss.health);
        d.set("spirit", i64::from(s.ally.spirit));
        d.set("available", s.available_energy);
        d.set("reserved_energy", s.reserved_energy);
        d.set("no_draw", s.ally.status.no_draw);
        d.set("combo_used", s.combo_used);
        d.set("ultimate", s.ultimate_active);
        d.set("retain", s.ally.status.retain);
        d.set("tutorial_finish_ms", s.tutorial_finish_ms);
        d.set("exhausted", s.zones.exhausted.len() as i64);
        for (name, ids) in [
            ("draw_pile", &s.zones.draw_pile),
            ("discard_pile", &s.zones.discard_pile),
        ] {
            let mut cards = Array::<VarDictionary>::new();
            for id in ids {
                let mut card = VarDictionary::new();
                card.set("id", *id as i64);
                card.set("kind", self.battle.card_kind(*id).unwrap().numeric_id());
                cards.push(&card);
            }
            d.set(name, &cards);
        }
        d.set(
            "choice_id",
            s.pending_choice.as_ref().map(|c| c.id as i64).unwrap_or(-1),
        );
        let mut options = Array::<VarDictionary>::new();
        if let Some(c) = &s.pending_choice {
            for id in &c.candidates {
                let mut o = VarDictionary::new();
                o.set("id", *id as i64);
                o.set("kind", self.battle.card_kind(*id).unwrap().numeric_id());
                options.push(&o);
            }
        }
        d.set("choices", &options);
        d.set(
            "tutorial_expected",
            s.tutorial
                .and_then(|t| t.expected_card())
                .map(|k| k.numeric_id())
                .unwrap_or(-1),
        );
        d.set(
            "tutorial_end",
            s.tutorial.is_some_and(|t| t.end_turn_step()),
        );
        d.set("turn", i64::from(s.turn));
        d.set("counter", s.boss.action_counter);
        d.set("phase", s.boss.phase as i64);
        d.set("move", s.boss.next_move as i64);
        d.set("result", s.battle_result as i64);
        d.set("combat_phase", s.phase as i64);
        d.set("guard", s.ally.guard);
        d.set("hunt", s.ally.status.hunt);
        d.set("stun", s.boss.status.stun);
        d.set("exposed", s.boss.status.exposed);
        d.set("pending", s.pending_events as i64);
        d.set("combo_count", s.combo_stack.len() as i64);
        d.set(
            "combo_prefix",
            s.combo_stack
                == [
                    cards::CardKind::FierceClaw,
                    cards::CardKind::RedClaw,
                    cards::CardKind::HornCharge,
                ][..s.combo_stack.len().min(3)],
        );
        d.set(
            "tutorial",
            s.tutorial.map(|t| i64::from(t.step)).unwrap_or(-1),
        );
        d.set("tutorial_playing", s.tutorial.is_some_and(|t| t.playing));
        let mut hand = Array::<VarDictionary>::new();
        for id in s.zones.hand {
            let kind = self.battle.card_kind(id).unwrap();
            let mut c = VarDictionary::new();
            c.set("id", id as i64);
            c.set("kind", kind.numeric_id());
            c.set("cost", kind.cost());
            c.set("target", kind.target() as i64);
            hand.push(&c);
        }
        d.set("hand", &hand);
        d
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_play(&mut self, id: i64, target: i64) -> bool {
        let target = match target {
            0 => combat::Target::Ally,
            1 => combat::Target::Boss,
            _ => combat::Target::PlayArea,
        };
        self.battle.submit_card(id as u64, target).is_ok()
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_begin_card_drag(&mut self, id: i64) -> bool {
        self.view
            .as_mut()
            .is_some_and(|view| view.begin_card_drag(id as u64, &self.battle))
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_set_pointer(&mut self, position: Vector2) {
        if let Some(view) = &mut self.view {
            view.test_set_pointer(position);
        }
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_cancel_card_drag(&mut self) {
        if let Some(view) = &mut self.view {
            view.test_cancel_drag();
        }
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_hover_card(&mut self, id: i64, delta: f32) {
        if let Some(view) = &mut self.view {
            view.test_hover_update(&mut self.battle, id as u64, delta);
        }
    }

    #[cfg(feature = "test-harness")]
    #[func]
    fn test_render_scenario(&mut self, boss_health: i32) {
        self.battle = combat::DemoCombat::with_config(
            42,
            combat::DemoConfig {
                ally_health: 600,
                boss_health,
                opening_counter: 99,
            },
        );
        if let Some(log) = &self.log {
            self.battle.enable_diagnostics(log.clone());
        }
        if let Some(view) = &mut self.view {
            view.reset_feedback();
        }
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_opening_for(&mut self, mode: i64) {
        use cards::CardKind::*;
        let kinds: &[cards::CardKind] = match mode {
            4 => &[CoiledResolve, TailGuard, FierceClaw],
            5 => &[StoneRend, StoneCry],
            6 => &[HiddenClaw, ReadTheWind, BurnThought],
            0 => &[
                GatherEssence,
                FierceClaw,
                RedClaw,
                FiveTailSweep,
                HornCharge,
            ],
            1 => &[FindOpening, HiddenClaw, CoiledResolve],
            2 => &[BurnThought, CoiledResolve],
            _ => &[ReadTheWind, CoiledResolve],
        };
        self.battle = (0..100_000)
            .map(|seed| {
                combat::DemoCombat::with_config(
                    seed,
                    combat::DemoConfig {
                        opening_counter: 99,
                        ..Default::default()
                    },
                )
            })
            .find(|b| {
                kinds.iter().all(|k| {
                    b.snapshot()
                        .zones
                        .hand
                        .iter()
                        .any(|id| b.card_kind(*id) == Some(*k))
                })
            })
            .unwrap();
        if let Some(log) = &self.log {
            self.battle.enable_diagnostics(log.clone());
        }
        if let Some(view) = &mut self.view {
            view.reset_feedback();
        }
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_evolved_opening_for(&mut self, mode: i64) {
        use cards::CardKind::*;
        let kinds: &[cards::CardKind] = match mode {
            1 => &[CoiledResolve, TailGuard, FierceClaw],
            2 => &[StoneRend, StoneCry, RedClaw],
            _ => &[
                GatherEssence,
                FierceClaw,
                RedClaw,
                FiveTailSweep,
                HornCharge,
            ],
        };
        self.battle = (0..100_000)
            .map(|seed| {
                combat::DemoCombat::with_rules(
                    seed,
                    combat::DemoConfig {
                        boss_health: 600,
                        opening_counter: 99,
                        ..Default::default()
                    },
                    combat::EncounterRules {
                        starting_stage: cards::GrowthStage::Two,
                        ..combat::EncounterRules::TRAINING
                    },
                )
            })
            .find(|b| {
                kinds.iter().all(|k| {
                    b.snapshot()
                        .zones
                        .hand
                        .iter()
                        .any(|id| b.card_kind(*id) == Some(*k))
                })
            })
            .unwrap();
        if let Some(log) = &self.log {
            self.battle.enable_diagnostics(log.clone());
        }
        if let Some(view) = &mut self.view {
            view.reset_feedback();
        }
    }
    #[func]
    fn on_choice_pick(&mut self, index: i64) {
        if self.view.as_ref().is_some_and(|v| v.overlay_open()) {
            return;
        }
        if let Some(v) = &mut self.view {
            v.choice.pick(index as usize);
        }
    }
    #[func]
    fn on_choice_confirm(&mut self) {
        if self.view.as_ref().is_some_and(|v| v.overlay_open()) {
            return;
        }
        if let Some(v) = &self.view
            && let Some((request, id)) = v.choice.selection()
        {
            let _ = self.battle.choose_card(request, id);
        }
    }
    #[func]
    fn on_move_list(&mut self) {
        if let Some(v) = &mut self.view {
            v.toggle_move_list(&self.battle);
        }
    }
    #[func]
    fn on_save_exit(&mut self) {
        if self.village.as_ref().is_some_and(|v| v.settings.is_open()) {
            self.save_and_exit();
        }
    }
    #[func]
    fn on_discard_exit(&mut self) {
        if self
            .village
            .as_ref()
            .is_some_and(|v| v.settings.can_discard())
        {
            self.exiting = true;
            self.base().get_tree().quit();
        }
    }
    #[func]
    fn on_settings(&mut self) {
        if let Some(v) = &mut self.village {
            let s = self.session.as_mut().unwrap();
            if v.settings.is_open()
                || (s.flow == GameFlow::Explore && s.world.lock <= 0. && !s.world.dismiss())
            {
                v.settings.toggle();
            }
            return;
        }
        if let Some(v) = &mut self.view {
            v.toggle_settings();
        }
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_choose(&mut self, request: i64, id: i64) -> bool {
        self.battle.choose_card(request as u64, id as u64).is_ok()
    }
    #[func]
    fn on_draw_pile(&mut self) {
        self.open_pile(pile_ui::PileKind::Draw);
    }
    #[func]
    fn on_discard_pile(&mut self) {
        self.open_pile(pile_ui::PileKind::Discard);
    }
    fn open_pile(&mut self, kind: pile_ui::PileKind) {
        let s = self.battle.snapshot();
        if s.battle_result != combat::BattleResult::InProgress
            || s.phase == combat::CombatPhase::Finished
            || s.choice_locked
            || s.ultimate_active
            || s.evolution_active
            || s.tutorial.is_some()
            || self.view.as_ref().is_some_and(|v| v.overlay_open())
        {
            return;
        }
        if let Some(v) = &mut self.view {
            v.cancel();
            v.piles.toggle(kind);
            v.piles.update(&self.battle, &s);
        }
    }
    #[func]
    fn on_pile_close(&mut self) {
        if self.view.as_ref().is_some_and(|v| v.overlay_open()) {
            return;
        }
        if let Some(v) = &mut self.view {
            v.piles.close();
        }
    }
    #[func]
    fn on_music_volume(&mut self, value: f64) {
        if let Some(v) = &mut self.village {
            v.settings
                .set_percent(feedback_audio::VolumeChannel::Music, value.round() as u8);
        }
        if let Some(view) = &mut self.view {
            view.set_volume(feedback_audio::VolumeChannel::Music, value);
        }
    }
    #[func]
    fn on_effects_volume(&mut self, value: f64) {
        if let Some(v) = &mut self.village {
            v.settings
                .set_percent(feedback_audio::VolumeChannel::Effects, value.round() as u8);
        }
        if let Some(view) = &mut self.view {
            view.set_volume(feedback_audio::VolumeChannel::Effects, value);
        }
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_skip_tutorial(&mut self) {
        self.battle.start_formal_battle();
        if let Some(v) = &mut self.view {
            v.reset_feedback();
        }
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_ui_state(&self) -> GString {
        self.view
            .as_ref()
            .unwrap()
            .diagnostic_state()
            .to_string()
            .as_str()
            .into()
    }
    #[cfg(feature = "test-harness")]
    #[func]
    fn test_ui_submit(&mut self, id: i64, target: i64) {
        let target = match target {
            0 => combat::Target::Ally,
            1 => combat::Target::Boss,
            _ => combat::Target::PlayArea,
        };
        if let Some(v) = &mut self.view {
            v.submit(&mut self.battle, id as u64, target);
        }
    }

    #[func]
    fn on_end_turn(&mut self) {
        if self.village.is_some() {
            return;
        }
        if self
            .view
            .as_ref()
            .is_some_and(|v| v.piles.is_open() || v.overlay_open())
        {
            return;
        }
        if let Some(log) = &self.log {
            log.record(
                "INFO",
                "input.end_turn_button",
                json!({"turn":self.battle.turn(),"state":self.battle.diagnostic_state()}),
            );
        }
        if self.battle.end_turn(self.battle.turn()).is_ok()
            && let Some(view) = &mut self.view
        {
            view.refresh_end_turn(&self.battle);
        }
    }
}
