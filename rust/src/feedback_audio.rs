//! Wwise owns banks, routing and playback. Only presentation chooses when to post events.
use godot::classes::{Engine, Node};
use godot::prelude::*;

#[derive(Clone, Copy)]
#[repr(usize)]
pub enum Sound {
    Submit,
    Cancel,
    Status,
    Claw,
    Guard,
    Heavy,
    Charge,
    Ultimate,
    Tail,
    Horn,
    Cry,
    Evolution,
    Combo,
}
const KEYS: [&str; 13] = [
    "submit",
    "cancel",
    "status",
    "hit",
    "guard",
    "heavy",
    "charge",
    "ultimate",
    "tail",
    "horn",
    "cry",
    "evolution",
    "combo",
];
pub const DEFAULT_VOLUME: u8 = 60;

#[derive(Clone, Copy)]
pub enum VolumeChannel {
    Music,
    Effects,
}

const MUSIC_FADE_SECONDS: f32 = 0.35;
const MUSIC_BANK: &str = "BattleMusic.bnk";
const FX_BANK: &str = "BattleEffects.bnk";

fn gain(percent: u8) -> f32 {
    // Preserve the original -8 dB at 60%. Mute does not stop the music clock.
    10_f32.powf(-8. / 20.) * f32::from(percent) / f32::from(DEFAULT_VOLUME)
}

fn child(parent: &mut Gd<Node>, name: &str) -> Gd<Node> {
    let mut node = Node::new_alloc();
    node.set_name(name);
    parent.add_child(&node);
    node
}

struct Bank {
    name: &'static str,
    loaded: bool,
}
impl Bank {
    fn set_loaded(&mut self, ak: &mut Gd<Object>, loaded: bool) -> bool {
        if self.loaded != loaded {
            // PostEvent and StopAll are queued. Flush both before removing their
            // definitions, even when the scene opens and closes in one frame.
            if !loaded {
                ak.call("render_audio", &[]);
            }
            let method = if loaded { "load_bank" } else { "unload_bank" };
            if !ak.call(method, &[self.name.to_variant()]).to::<bool>() {
                godot_error!("Wwise {method} failed for {}", self.name);
                return false;
            }
            self.loaded = loaded;
        }
        true
    }
}

struct Emitter {
    node: Gd<Node>,
    level: f32,
}
impl Emitter {
    fn new(ak: &mut Gd<Object>, parent: &mut Gd<Node>, name: &str) -> Self {
        let mut node = child(parent, name);
        if !ak
            .call("register_game_obj", &[node.to_variant(), name.to_variant()])
            .to::<bool>()
        {
            godot_error!("Wwise registration failed for {name}");
        }
        node.set_meta("playing_id", &0i64.to_variant());
        Self { node, level: -1. }
    }
    fn level(&mut self, ak: &mut Gd<Object>, listener: &Gd<Node>, value: f32) {
        if self.level == value {
            return;
        }
        if ak
            .call(
                "set_game_object_output_bus_volume",
                &[
                    self.node.to_variant(),
                    listener.to_variant(),
                    value.to_variant(),
                ],
            )
            .to::<bool>()
        {
            self.level = value;
            self.node.set_meta("gain", &value.to_variant());
        } else {
            godot_error!("Wwise failed to set gain for {}", self.node.get_name());
        }
    }
    fn post(&mut self, ak: &mut Gd<Object>, event: &str) -> bool {
        let id = ak
            .call("post_event", &[event.to_variant(), self.node.to_variant()])
            .to::<i64>();
        self.node.set_meta("playing_id", &id.to_variant());
        self.node.set_meta("event", &event.to_variant());
        id != 0
    }
    fn stop(&mut self, ak: &mut Gd<Object>) {
        ak.call("stop_all", &[self.node.to_variant()]);
        self.node.set_meta("playing_id", &0i64.to_variant());
    }
}

// A missing audio device must not prevent the battle scene from starting.
pub struct FeedbackAudio(Option<BattleAudio>);
impl FeedbackAudio {
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let audio = BattleAudio::try_new(parent);
        if audio.is_none() {
            godot_error!("Wwise unavailable: check the runtime manager, audio device and Init.bnk");
        }
        Self(audio)
    }
    pub fn play(&mut self, sound: Sound) {
        if let Some(audio) = &mut self.0 {
            audio.play(sound);
        }
    }
    pub fn stop(&mut self) {
        if let Some(audio) = &mut self.0 {
            audio.stop();
        }
    }
    pub fn reset(&mut self) {
        if let Some(audio) = &mut self.0 {
            audio.reset();
        }
    }
    pub fn update(&mut self, dt: f32, finished: bool) {
        if let Some(audio) = &mut self.0 {
            audio.update(dt, finished);
        }
    }
    pub fn set_volume(&mut self, channel: VolumeChannel, percent: u8) {
        if let Some(audio) = &mut self.0 {
            audio.set_volume(channel, percent);
        }
    }
    pub fn finish(&mut self) {
        if let Some(audio) = &mut self.0 {
            audio.finish();
        }
    }
    pub fn shutdown(&mut self) {
        if let Some(mut audio) = self.0.take() {
            audio.shutdown();
        }
    }
}

struct BattleAudio {
    ak: Gd<Object>,
    listener: Gd<Node>,
    music: Emitter,
    effects: Vec<Emitter>,
    music_bank: Bank,
    fx_bank: Bank,
    variants: [usize; 13],
    next_ui: usize,
    next_sfx: usize,
    channels: [u8; 2],
    duck_remaining: f32,
    music_db: f32,
    fade: Option<f32>,
}
impl BattleAudio {
    fn try_new(parent: &mut Gd<Node>) -> Option<Self> {
        let mut ak = Engine::singleton().get_singleton("Wwise")?;
        if !ak.call("is_initialized", &[]).to::<bool>() {
            return None;
        }
        let mut listener = child(parent, "BattleListener");
        if !ak
            .call("register_listener", &[listener.to_variant()])
            .to::<bool>()
        {
            listener.queue_free();
            return None;
        }
        let music = Emitter::new(&mut ak, parent, "BattleMusic");
        let effects = (0..12)
            .map(|i| Emitter::new(&mut ak, parent, &format!("FeedbackVoice{i}")))
            .collect();
        let mut audio = Self {
            ak,
            listener,
            music,
            effects,
            music_bank: Bank {
                name: MUSIC_BANK,
                loaded: false,
            },
            fx_bank: Bank {
                name: FX_BANK,
                loaded: false,
            },
            variants: [0; 13],
            next_ui: 0,
            next_sfx: 3,
            channels: [DEFAULT_VOLUME; 2],
            duck_remaining: 0.,
            music_db: -5.,
            fade: None,
        };
        audio.set_volume(VolumeChannel::Effects, DEFAULT_VOLUME);
        audio.reset();
        Some(audio)
    }
    pub fn play(&mut self, sound: Sound) {
        if self.channels[1] == 0 || !self.fx_bank.loaded {
            return;
        }
        let index = sound as usize;
        let slot = if index < 3 {
            let i = self.next_ui;
            self.next_ui = (i + 1) % 3;
            i
        } else {
            let i = self.next_sfx;
            self.next_sfx = 3 + (i - 3 + 1) % 9;
            i
        };
        let variant = self.variants[index];
        if matches!(
            sound,
            Sound::Claw | Sound::Heavy | Sound::Tail | Sound::Horn
        ) {
            self.variants[index] = (variant + 1) % 3;
        }
        let key = KEYS[index];
        let event = if variant == 0 {
            format!("Play_{key}")
        } else {
            format!("Play_{key}_{}", variant + 1)
        };
        let voice = &mut self.effects[slot];
        voice.stop(&mut self.ak);
        if !voice.post(&mut self.ak, &event) {
            godot_error!("Wwise event failed: {event}");
        }
        if matches!(
            sound,
            Sound::Heavy | Sound::Horn | Sound::Ultimate | Sound::Combo | Sound::Evolution
        ) {
            self.duck_remaining = 0.5;
        }
    }
    fn update_music_level(&mut self) {
        let envelope = self
            .fade
            .map_or(1., |remaining| (remaining / MUSIC_FADE_SECONDS).powi(2));
        let level = gain(self.channels[0]) * 10_f32.powf(self.music_db / 20.) * envelope;
        self.music.level(&mut self.ak, &self.listener, level);
    }
    pub fn update(&mut self, dt: f32, battle_finished: bool) {
        if self.music_bank.loaded {
            if let Some(time) = self.fade {
                if time <= dt {
                    self.release_music();
                } else {
                    self.fade = Some(time - dt);
                    self.update_music_level();
                }
            } else if battle_finished {
                self.fade = Some(MUSIC_FADE_SECONDS);
            } else {
                self.duck_remaining = (self.duck_remaining - dt).max(0.);
                let (target, speed) = if self.duck_remaining > 0. {
                    (-9., 35.)
                } else {
                    (-5., 8.)
                };
                self.music_db += (target - self.music_db).clamp(-speed * dt, speed * dt);
                self.update_music_level();
            }
        }
    }
    pub fn stop(&mut self) {
        for voice in &mut self.effects {
            voice.stop(&mut self.ak);
        }
    }
    pub fn reset(&mut self) {
        self.stop();
        self.fade = None;
        self.music_db = -5.;
        self.duck_remaining = 0.;
        self.fx_bank.set_loaded(&mut self.ak, true);
        self.update_music_level();
        // A teaching handoff must not post a second music event.
        if !self.music_bank.loaded && self.music_bank.set_loaded(&mut self.ak, true) {
            if !self.music.post(&mut self.ak, "Play_Tanggu") {
                godot_error!("Wwise could not post Play_Tanggu");
                self.music_bank.set_loaded(&mut self.ak, false);
            } else {
                godot_print!(
                    "SHANHAI_WWISE_READY music=Play_Tanggu effects={}",
                    self.fx_bank.loaded
                );
            }
        }
    }
    fn release_music(&mut self) {
        if !self.music_bank.loaded {
            return;
        }
        self.music.level(&mut self.ak, &self.listener, 0.);
        self.music.stop(&mut self.ak);
        self.music_bank.set_loaded(&mut self.ak, false);
    }
    pub fn finish(&mut self) {
        self.release_music();
        if self.fx_bank.loaded {
            self.stop();
            self.fx_bank.set_loaded(&mut self.ak, false);
        }
    }
    pub fn shutdown(&mut self) {
        self.finish();
        for node in self
            .effects
            .iter()
            .map(|v| &v.node)
            .chain([&self.music.node, &self.listener])
        {
            if !self
                .ak
                .call("unregister_game_obj", &[node.to_variant()])
                .to::<bool>()
            {
                godot_error!("Wwise failed to unregister {}", node.get_name());
            }
        }
    }
    pub fn set_volume(&mut self, channel: VolumeChannel, percent: u8) {
        match channel {
            VolumeChannel::Music => {
                self.channels[0] = percent;
                if self.music_bank.loaded {
                    self.update_music_level();
                }
            }
            VolumeChannel::Effects => {
                self.channels[1] = percent;
                for voice in &mut self.effects {
                    voice.level(&mut self.ak, &self.listener, gain(percent));
                }
                if percent == 0 {
                    self.stop();
                    self.duck_remaining = 0.;
                }
            }
        }
    }
}
