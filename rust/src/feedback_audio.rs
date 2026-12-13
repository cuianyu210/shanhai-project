//! Local authored audio. Presentation clocks and cue rotation never touch combat RNG.
use godot::classes::{
    AudioEffectHardLimiter, AudioServer, AudioStream, AudioStreamOggVorbis, AudioStreamPlayer, Node,
};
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

impl VolumeChannel {
    fn apply(self, percent: u8) {
        let buses: &[&str] = match self {
            Self::Music => &["Music"],
            Self::Effects => &["UI", "SFX"],
        };
        // Keep the old 60% mix at -8 dB. Zero mutes the bus, not the player.
        let gain = -8. + 20. * (f32::from(percent.max(1)) / f32::from(DEFAULT_VOLUME)).log10();
        let mut server = AudioServer::singleton();
        for &name in buses {
            let index = server.get_bus_index(name);
            server.set_bus_volume_db(index, gain);
            server.set_bus_mute(index, percent == 0);
        }
    }
}

const BATTLE_MUSIC: &str = "res://audio/music/tanggu_wind.ogg";

const MUSIC_FADE_SECONDS: f32 = 0.35;

enum MusicState {
    Playing,
    Fading { remaining: f32, initial: f32 },
    Released,
}

pub struct FeedbackAudio {
    players: Vec<Gd<AudioStreamPlayer>>,
    streams: Vec<Vec<Gd<AudioStream>>>,
    variants: [usize; 13],
    next_ui: usize,
    next_sfx: usize,
    music: Gd<AudioStreamPlayer>,
    duck_remaining: f32,
    music_gain: f32,
    music_state: MusicState,
    effects_muted: bool,
}
impl FeedbackAudio {
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let mut server = AudioServer::singleton();
        for name in ["UI", "SFX", "Music"] {
            if server.get_bus_index(name) < 0 {
                server.add_bus();
                let i = server.get_bus_count() - 1;
                server.set_bus_name(i, name);
            }
        }
        VolumeChannel::Music.apply(DEFAULT_VOLUME);
        VolumeChannel::Effects.apply(DEFAULT_VOLUME);
        if server.get_bus_effect_count(0) == 0 {
            let mut limiter = AudioEffectHardLimiter::new_gd();
            limiter.set_ceiling_db(-1.);
            limiter.set_pre_gain_db(0.);
            limiter.set_release(0.08);
            server.add_bus_effect(0, &limiter);
        }
        let streams = Self::load_sounds();
        let players = (0..12)
            .map(|i| {
                let mut p = AudioStreamPlayer::new_alloc();
                p.set_name(&format!("FeedbackVoice{i}"));
                parent.add_child(&p);
                p
            })
            .collect();
        let mut music = AudioStreamPlayer::new_alloc();
        music.set_name("BattleMusic");
        music.set_bus("Music");
        music.set_stream(&load::<AudioStreamOggVorbis>(BATTLE_MUSIC));
        music.set_volume_db(-5.);
        parent.add_child(&music);
        music.play();
        Self {
            players,
            streams,
            variants: [0; 13],
            next_ui: 0,
            next_sfx: 3,
            music,
            duck_remaining: 0.,
            music_gain: -5.,
            music_state: MusicState::Playing,
            effects_muted: false,
        }
    }
    fn load_sounds() -> Vec<Vec<Gd<AudioStream>>> {
        KEYS.iter()
            .enumerate()
            .map(|(i, key)| {
                let count = if matches!(i, 3 | 5 | 8 | 9) { 3 } else { 1 };
                (0..count)
                    .map(|variant| {
                        let suffix = if variant == 0 {
                            String::new()
                        } else {
                            format!("_{}", variant + 1)
                        };
                        load::<AudioStream>(&format!("res://audio/feedback/{key}{suffix}.wav"))
                    })
                    .collect()
            })
            .collect()
    }
    pub fn play(&mut self, sound: Sound) {
        if self.effects_muted || self.streams.is_empty() {
            return;
        }
        let index = sound as usize;
        let ui = index < 3;
        let slot = if ui { self.next_ui } else { self.next_sfx };
        let p = &mut self.players[slot];
        p.stop();
        let variants = &self.streams[index];
        p.set_stream(&variants[self.variants[index] % variants.len()]);
        self.variants[index] += 1;
        p.set_bus(if ui { "UI" } else { "SFX" });
        p.set_volume_db(if ui { -3. } else { 0. });
        p.play();
        if ui {
            self.next_ui = (self.next_ui + 1) % 3;
        } else {
            self.next_sfx = 3 + (self.next_sfx - 3 + 1) % 9;
        }
        if matches!(
            sound,
            Sound::Heavy | Sound::Horn | Sound::Ultimate | Sound::Combo | Sound::Evolution
        ) {
            self.duck_remaining = self.duck_remaining.max(0.5);
        }
    }
    pub fn update(&mut self, dt: f32, battle_finished: bool) {
        match &mut self.music_state {
            MusicState::Released => return,
            MusicState::Playing if battle_finished => {
                // Start at the actual ducked level, independent of the visual outro.
                self.music_state = MusicState::Fading {
                    remaining: MUSIC_FADE_SECONDS,
                    initial: self.music.get_volume_linear(),
                };
                return;
            }
            MusicState::Fading { remaining, initial } => {
                *remaining -= dt;
                if *remaining <= 0. {
                    self.release_music();
                } else {
                    let gain = *initial * (*remaining / MUSIC_FADE_SECONDS).powi(2);
                    self.music.set_volume_linear(gain);
                }
                return;
            }
            MusicState::Playing => {}
        }
        self.duck_remaining = (self.duck_remaining - dt).max(0.);
        let target = if self.duck_remaining > 0. { -9. } else { -5. };
        let speed = if self.duck_remaining > 0. { 35. } else { 8. };
        self.music_gain += (target - self.music_gain).clamp(-speed * dt, speed * dt);
        self.music.set_volume_db(self.music_gain);
    }
    /// Clear transient voices while preserving the shared tutorial/battle loop.
    pub fn stop(&mut self) {
        for p in &mut self.players {
            p.stop();
            p.set_stream(Gd::<AudioStream>::null_arg());
        }
    }
    pub fn reset(&mut self) {
        self.stop();
        if self.streams.is_empty() {
            self.streams = Self::load_sounds();
        }
        self.music_state = MusicState::Playing;
        self.duck_remaining = 0.;
        self.music_gain = -5.;
        self.music.set_volume_db(-5.);
        // Tutorial handoff keeps the cursor; a fresh encounter reloads the Ogg.
        if self.music.get_stream().is_none() {
            self.music
                .set_stream(&load::<AudioStreamOggVorbis>(BATTLE_MUSIC));
        }
        if !self.music.is_playing() {
            self.music.play();
        }
    }
    fn release_music(&mut self) {
        if matches!(self.music_state, MusicState::Released) {
            return;
        }
        self.music.set_volume_linear(0.);
        self.music.stop();
        self.music.set_stream(Gd::<AudioStream>::null_arg());
        self.music_state = MusicState::Released;
    }
    pub fn finish(&mut self) {
        self.release_music();
        self.stop();
        self.streams.clear();
    }
    pub fn set_volume(&mut self, channel: VolumeChannel, percent: u8) {
        channel.apply(percent);
        if matches!(channel, VolumeChannel::Effects) {
            self.effects_muted = percent == 0;
            if self.effects_muted {
                self.stop();
                self.duck_remaining = 0.;
            }
        }
    }
}
