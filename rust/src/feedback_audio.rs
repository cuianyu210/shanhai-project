//! Replaceable project-owned synthesis; no combat state or RNG dependency.
use godot::classes::{AudioServer, AudioStream, AudioStreamPlayer, Node};
use godot::prelude::*;
pub struct FeedbackAudio {
    players: Vec<Gd<AudioStreamPlayer>>,
    streams: Vec<Gd<AudioStream>>,
    next: usize,
    pub muted: bool,
    volume_step: usize,
}
impl FeedbackAudio {
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let mut server = AudioServer::singleton();
        for name in ["UI", "SFX"] {
            if server.get_bus_index(name) < 0 {
                server.add_bus();
                let i = server.get_bus_count() - 1;
                server.set_bus_name(i, name);
                server.set_bus_volume_db(i, -8.0);
            }
        }
        let streams = [
            "submit", "cancel", "status", "hit", "guard", "heavy", "charge", "ultimate",
        ]
        .iter()
        .map(|key| load::<AudioStream>(&format!("res://audio/feedback/{key}.wav")))
        .collect();
        let players = (0..6)
            .map(|i| {
                let mut p = AudioStreamPlayer::new_alloc();
                p.set_name(&format!("FeedbackVoice{i}"));
                parent.add_child(&p);
                p
            })
            .collect();
        Self {
            players,
            streams,
            next: 0,
            muted: false,
            volume_step: 1,
        }
    }
    pub fn play(&mut self, index: usize) {
        if self.muted {
            return;
        }
        let p = &mut self.players[self.next];
        p.stop();
        p.set_stream(&self.streams[index]);
        p.set_bus(if index < 3 { "UI" } else { "SFX" });
        p.play();
        self.next = (self.next + 1) % self.players.len();
    }
    pub fn stop(&mut self) {
        for p in &mut self.players {
            p.stop();
            p.set_stream(Gd::<AudioStream>::null_arg());
        }
    }
    pub fn volume_percent(&self) -> i32 {
        [100, 60, 30, 0][self.volume_step]
    }
    pub fn toggle(&mut self) {
        self.volume_step = (self.volume_step + 1) % 4;
        self.muted = self.volume_step == 3;
        let mut server = AudioServer::singleton();
        for name in ["UI", "SFX"] {
            let index = server.get_bus_index(name);
            server.set_bus_volume_db(index, [-4.0, -8.0, -14.0, -60.0][self.volume_step]);
        }
        if self.muted {
            self.stop();
        }
    }
}
