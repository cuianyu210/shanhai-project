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
const VOLUME_DB: [f32; 4] = [-4., -8., -14., -60.];

pub struct FeedbackAudio {
    players: Vec<Gd<AudioStreamPlayer>>,
    streams: Vec<Vec<Gd<AudioStream>>>,
    variants: [usize; 13],
    next_ui: usize,
    next_sfx: usize,
    music: Gd<AudioStreamPlayer>,
    duck_remaining: f32,
    music_gain: f32,
    music_fade: Option<(f32, f32)>,
    pub muted: bool,
    volume_step: usize,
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
            let i = server.get_bus_index(name);
            server.set_bus_volume_db(i, VOLUME_DB[1]);
            server.set_bus_mute(i, false);
        }
        if server.get_bus_effect_count(0) == 0 {
            let mut limiter = AudioEffectHardLimiter::new_gd();
            limiter.set_ceiling_db(-1.);
            limiter.set_pre_gain_db(0.);
            limiter.set_release(0.08);
            server.add_bus_effect(0, &limiter);
        }
        let streams = KEYS
            .iter()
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
            .collect();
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
        let mut track = load::<AudioStreamOggVorbis>("res://audio/music/tanggu_battle.ogg");
        track.set_loop(true);
        music.set_stream(&track);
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
            music_fade: None,
            muted: false,
            volume_step: 1,
        }
    }
    pub fn play(&mut self, sound: Sound) {
        if self.muted {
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
    pub fn update(&mut self, dt: f32) {
        self.duck_remaining = (self.duck_remaining - dt).max(0.);
        if let Some((fade, duration)) = self.music_fade {
            let remaining = (fade - dt).max(0.);
            self.music_fade = Some((remaining, duration));
            self.music
                .set_volume_db(-5. - 55. * (1. - remaining / duration));
            if remaining == 0. {
                self.music.stop();
            }
            return;
        }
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
        self.music_fade = None;
        self.duck_remaining = 0.;
        self.music_gain = -5.;
        self.music.set_volume_db(-5.);
        if self.music.get_stream().is_none() {
            let mut track = load::<AudioStreamOggVorbis>("res://audio/music/tanggu_battle.ogg");
            track.set_loop(true);
            self.music.set_stream(&track);
        }
        if !self.music.is_playing() {
            self.music.play();
        }
    }
    pub fn fade_music(&mut self, duration: f32) {
        self.music_fade = Some((duration, duration));
    }
    pub fn finish(&mut self) {
        self.stop();
        self.music.stop();
        self.music.set_stream(Gd::<AudioStream>::null_arg());
    }
    pub fn volume_percent(&self) -> i32 {
        [100, 60, 30, 0][self.volume_step]
    }
    pub fn toggle(&mut self) {
        self.volume_step = (self.volume_step + 1) % 4;
        self.muted = self.volume_step == 3;
        let mut server = AudioServer::singleton();
        for name in ["UI", "SFX", "Music"] {
            let index = server.get_bus_index(name);
            server.set_bus_volume_db(index, VOLUME_DB[self.volume_step]);
            server.set_bus_mute(index, self.muted);
        }
        if self.muted {
            self.stop();
        }
    }
}
