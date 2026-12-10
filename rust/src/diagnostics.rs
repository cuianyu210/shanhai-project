//! Local, structured diagnostics. Never calls Godot, uses gameplay RNG, or uploads data.
use serde_json::{Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};
static RUN: AtomicU64 = AtomicU64::new(0);

/// Passive audit only: never repairs or changes gameplay state.
pub fn snapshot_violations(s: &crate::combat::DemoSnapshot) -> Vec<String> {
    use std::collections::BTreeSet;
    let mut errors = Vec::new();
    let mut ids = BTreeSet::new();
    for id in s
        .zones
        .draw_pile
        .iter()
        .chain(&s.zones.hand)
        .chain(&s.zones.discard_pile)
        .chain(&s.zones.resolving)
        .chain(&s.zones.exhausted)
        .chain(&s.zones.revealed)
    {
        if !ids.insert(*id) {
            errors.push(format!("duplicate_card_id:{id}"));
        }
    }
    let expected: usize = s.card_catalog.iter().map(|c| c.copies as usize).sum();
    if ids.len() != expected {
        errors.push(format!(
            "card_conservation:expected={expected},unique={}",
            ids.len()
        ));
    }
    if s.zones.hand.len() > s.hand_limit {
        errors.push("hand_capacity_exceeded".into());
    }
    if s.reserved_energy > s.ally.spirit
        || s.available_energy != s.ally.spirit.saturating_sub(s.reserved_energy)
    {
        errors.push("invalid_spirit_or_reservations".into());
    }
    let mut reserved = BTreeSet::new();
    for id in &s.reserved_cards {
        if !s.zones.hand.contains(id) || !reserved.insert(*id) {
            errors.push(format!("invalid_reserved_card:{id}"));
        }
    }
    for (name, hp, max, guard) in [
        ("ally", s.ally.health, s.ally.max_health, s.ally.guard),
        ("boss", s.boss.health, s.boss.max_health, s.boss.guard),
    ] {
        if hp < 0 || hp > max || max <= 0 || guard < 0 {
            errors.push(format!("invalid_unit_values:{name}"));
        }
    }
    if s.battle_result != crate::combat::BattleResult::InProgress
        && (s.pending_events > 0 || !s.reserved_cards.is_empty())
    {
        errors.push("events_remaining_after_battle".into());
    }
    errors
}

#[derive(Clone, Copy, Debug)]
pub struct LogLimits {
    pub segment_bytes: u64,
    pub max_segments: u64,
}
impl Default for LogLimits {
    fn default() -> Self {
        Self {
            segment_bytes: 4 * 1024 * 1024,
            max_segments: 4,
        }
    }
}
fn unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

#[derive(Debug)]
struct WriterState {
    file: File,
    seq: u64,
    closed: bool,
    error: Option<String>,
    manifest: Value,
    segment: u64,
    bytes: u64,
    limits: LogLimits,
    event_counts: std::collections::BTreeMap<String, u64>,
    level_counts: std::collections::BTreeMap<String, u64>,
}

/// Clones share a writer only, never game state. Every accepted line is flushed.
#[derive(Clone, Debug)]
pub struct DiagnosticLog {
    directory: Arc<PathBuf>,
    session: Arc<String>,
    start: Instant,
    writer: Arc<Mutex<WriterState>>,
}
impl DiagnosticLog {
    pub fn start(root: impl AsRef<Path>, metadata: Value) -> io::Result<Self> {
        Self::with_limits(root, metadata, LogLimits::default())
    }
    pub fn with_limits(
        root: impl AsRef<Path>,
        metadata: Value,
        limits: LogLimits,
    ) -> io::Result<Self> {
        if limits.segment_bytes < 512 || limits.max_segments == 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid log limits",
            ));
        }
        fs::create_dir_all(root.as_ref())?;
        let session = format!(
            "run-{}-{}-{}",
            unix_ms(),
            std::process::id(),
            RUN.fetch_add(1, Ordering::Relaxed)
        );
        let directory = root.as_ref().join(&session);
        fs::create_dir(&directory)?;
        let file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(directory.join("events-0001.jsonl"))?;
        let manifest = json!({"producer":"shanhai_demo","schema":1,"session":session,"status":"open","started_unix_ms":unix_ms(),"metadata":metadata,"segment_bytes":limits.segment_bytes,"max_segments":limits.max_segments});
        fs::write(
            directory.join("session.json"),
            serde_json::to_vec_pretty(&manifest)?,
        )?;
        let log = Self {
            directory: Arc::new(directory),
            session: Arc::new(session),
            start: Instant::now(),
            writer: Arc::new(Mutex::new(WriterState {
                file,
                seq: 0,
                closed: false,
                error: None,
                manifest,
                segment: 1,
                bytes: 0,
                limits,
                event_counts: Default::default(),
                level_counts: Default::default(),
            })),
        };
        if !log.record("INFO", "session.started", metadata) {
            return Err(io::Error::other(
                log.last_error()
                    .unwrap_or_else(|| "initial log write failed".into()),
            ));
        }
        Ok(log)
    }
    pub fn directory(&self) -> &Path {
        &self.directory
    }
    pub fn record(&self, level: &str, event: &str, data: Value) -> bool {
        let mut state = self.writer.lock().unwrap_or_else(|p| p.into_inner());
        if state.closed || state.error.is_some() {
            return false;
        }
        state.seq += 1;
        let entry = json!({"schema":1,"session":self.session.as_str(),"seq":state.seq,"unix_ms":unix_ms(),"elapsed_ms":self.start.elapsed().as_millis(),"level":level,"event":event,"data":data});
        let mut bytes = match serde_json::to_vec(&entry) {
            Ok(b) => b,
            Err(err) => {
                state.error = Some(err.to_string());
                return false;
            }
        };
        bytes.push(b'\n');
        if state.bytes > 0 && state.bytes + bytes.len() as u64 > state.limits.segment_bytes {
            state.segment += 1;
            match OpenOptions::new().write(true).create_new(true).open(
                self.directory
                    .join(format!("events-{:04}.jsonl", state.segment)),
            ) {
                Ok(file) => state.file = file,
                Err(err) => {
                    state.error = Some(err.to_string());
                    return false;
                }
            }
            state.bytes = 0;
            if state.segment > state.limits.max_segments {
                let old = self.directory.join(format!(
                    "events-{:04}.jsonl",
                    state.segment - state.limits.max_segments
                ));
                if let Err(err) = fs::remove_file(old) {
                    state.error = Some(err.to_string());
                    return false;
                }
            }
        }
        let result = state
            .file
            .write_all(&bytes)
            .and_then(|()| state.file.flush());
        if let Err(err) = result {
            state.error = Some(err.to_string());
            return false;
        }
        if level == "ERROR" {
            let _ = state.file.sync_data();
        }
        state.bytes += bytes.len() as u64;
        *state.event_counts.entry(event.to_owned()).or_default() += 1;
        *state.level_counts.entry(level.to_owned()).or_default() += 1;
        true
    }
    pub fn last_error(&self) -> Option<String> {
        self.writer
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .error
            .clone()
    }
    pub fn finish(&self, reason: &str, data: Value) {
        if !self.record(
            "INFO",
            "session.finished",
            json!({"reason":reason,"state":data}),
        ) {
            return;
        }
        let mut state = self.writer.lock().unwrap_or_else(|p| p.into_inner());
        state.closed = true;
        state.manifest["status"] = json!("closed");
        state.manifest["finished_unix_ms"] = json!(unix_ms());
        state.manifest["reason"] = json!(reason);
        state.manifest["record_count"] = json!(state.seq);
        state.manifest["last_segment"] = json!(state.segment);
        state.manifest["event_counts"] = json!(state.event_counts);
        state.manifest["level_counts"] = json!(state.level_counts);
        if let Err(err) = fs::write(
            self.directory.join("session.json"),
            serde_json::to_vec_pretty(&state.manifest).unwrap_or_default(),
        ) {
            state.error = Some(err.to_string());
        }
        let _ = state.file.sync_data();
    }
}
