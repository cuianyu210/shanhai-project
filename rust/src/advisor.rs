//! On-demand, outbound-only battle feed for the Windows companion.
use crate::duel::{DuelCombat, forecast::recommend};
use crate::{combat::DemoCombat, presentation::BattleView};
use serde_json::{Value, json};
use std::{
    io::Write,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{RecvTimeoutError, SyncSender, sync_channel},
    },
    time::Duration,
};

#[cfg(windows)]
mod peer;

pub(crate) struct AdvisorFeed {
    requested: Arc<AtomicBool>,
    tx: SyncSender<Frame>,
}

struct Frame {
    state: Value,
    combo_ms: u32,
    duel: Option<Box<DuelCombat>>,
}

impl AdvisorFeed {
    pub fn start() -> Option<Self> {
        if !cfg!(windows)
            || (!cfg!(debug_assertions) && option_env!("SHANHAI_ADVISOR_SHA256").is_none())
            || std::env::var("SHANHAI_ADVISOR").as_deref() == Ok("0")
        {
            return None;
        }
        let (tx, rx) = sync_channel::<Frame>(1);
        let requested = Arc::new(AtomicBool::new(false));
        let signal = Arc::clone(&requested);
        std::thread::Builder::new()
            .name("advisor-feed".into())
            .spawn(move || {
                let mut cached = None;
                #[cfg(windows)]
                let mut peer = peer::Verifier::default();
                loop {
                    #[cfg(windows)]
                    let connection = {
                        peer.expire();
                        open_pipe().ok().filter(|pipe| peer.accepts(pipe))
                    };
                    #[cfg(not(windows))]
                    let connection = None::<std::fs::File>;
                    if let Some(mut pipe) = connection {
                        signal.store(true, Ordering::Release);
                        match rx.recv_timeout(Duration::from_millis(500)) {
                            Ok(mut frame) => {
                                if let Some(duel) = frame.duel {
                                    let (state, plan) =
                                        cached.get_or_insert((Value::Null, Value::Null));
                                    if *state != frame.state {
                                        *state = frame.state.clone();
                                        *plan = json!(recommend(&duel, 32));
                                    }
                                    frame.state["plan"] = plan.clone();
                                } else {
                                    cached = None;
                                }
                                frame.state["combo_ms"] = json!(frame.combo_ms);
                                if let Ok(bytes) = serde_json::to_vec(&frame.state) {
                                    let _ = pipe.write_all(&bytes);
                                }
                            }
                            Err(RecvTimeoutError::Disconnected) => break,
                            Err(RecvTimeoutError::Timeout) => {}
                        }
                        signal.store(false, Ordering::Release);
                    } else {
                        cached = None;
                    }
                    if matches!(
                        rx.recv_timeout(Duration::from_millis(170)),
                        Err(RecvTimeoutError::Disconnected)
                    ) {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self { requested, tx })
    }

    pub fn publish(&self, battle: &DemoCombat, view: &BattleView) {
        if !self.requested.swap(false, Ordering::AcqRel) {
            return;
        }
        let s = battle.snapshot();
        let blocked = view.overlay_open() || view.piles.is_open();
        let card = |id, i, hand| -> Option<Value> {
            let kind = battle.card_kind(id)?;
            let def = battle
                .presentation_card(kind)
                .or_else(|| kind.stage_one_content())?;
            Some(
                json!({"key":def.id,"name":def.name,"cost":def.cost,"target":def.target,
                "position":i+1,"effects":def.effects,"exhaust":def.exhaust,
                "landed":hand && view.advisor_card_ready(id),
                "ready":hand && !blocked && view.advisor_card_ready(id) && battle.can_play_card(id)}),
            )
        };
        let hand: Vec<_> = s
            .zones
            .hand
            .iter()
            .enumerate()
            .filter_map(|(i, &id)| card(id, i, true))
            .collect();
        let choice = s.pending_choice.as_ref().filter(|_| !blocked).map(|c| json!({"kind":c.kind,
            "cards": c.candidates.iter().enumerate().filter_map(|(i, &id)| card(id,i,false)).collect::<Vec<_>>()}));
        let duel = battle.duel.as_deref();
        let recipes: Vec<_> = duel
            .into_iter()
            .flat_map(|b| {
                b.stage().combos.iter().filter_map(|id| {
                    let c = b.catalog.combo(id)?;
                    let r = s.recipes.get(id)?;
                    (r.unlocked && !r.used).then(|| {
                        json!({"name":c.name,"sequence":c.sequence,
                "effects":c.effects.iter().map(|e| &e.effect).collect::<Vec<_>>() })
                    })
                })
            })
            .collect();
        let intent = duel.map_or(s.boss.next_move.name(), |b| {
            b.catalog.actions[b.intent_index()].name.as_str()
        });
        // Only the move already announced in the HUD, with its component boundaries.
        let threats: Vec<Vec<_>> = duel.map_or_else(Vec::new, |b| {
            let action = &b.catalog.actions[b.intent_index()];
            let parts = if action.components.is_empty() {
                vec![action]
            } else {
                action
                    .components
                    .iter()
                    .filter_map(|id| b.catalog.action(id))
                    .collect()
            };
            parts
                .into_iter()
                .map(|part| part.effects.iter().map(|cue| &cue.effect).collect())
                .collect()
        });
        let settled = !blocked
            && (choice.is_some()
                || (s.pending_events == 0
                    && battle.can_end_turn()
                    && s.zones.hand.iter().all(|&id| view.advisor_card_ready(id))));
        let frame = json!({"version":1,"turn":s.turn,"phase":s.phase,
            "mode":if s.tutorial.is_some() { "tutorial" } else { "duel" },
            "busy":blocked || s.pending_events>0,"can_end":!blocked && battle.can_end_turn(),
            "energy":s.available_energy,"hp":s.ally.health,"max_hp":s.ally.max_health,
            "shield":s.ally.guard,"ally_status":s.ally.status,"enemy_status":s.boss.status,
            "hand_limit":s.hand_limit,"enemy_hp":s.boss.health,"enemy_shield":s.boss.guard,
            "threshold":if duel.is_some() { s.boss.max_health / 20 } else {0},
            "enemy_counter":s.boss.action_counter,"incoming":s.enemy_preview.hits,
            "intent":intent,"threats":threats,"hand":hand,"choice":choice,"recipes":recipes,
            "combo":duel.filter(|_|s.combo_remaining_ms>0).map(|b| b.combo_progress()).unwrap_or_default()});
        let _ = self.tx.try_send(Frame {
            state: frame,
            combo_ms: s.combo_remaining_ms,
            duel: duel.filter(|_| settled).map(|b| Box::new(b.clone())),
        });
    }
}

#[cfg(windows)]
fn open_pipe() -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const SECURITY_IDENTIFICATION: u32 = 0x0001_0000;
    std::fs::OpenOptions::new()
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(r"\\.\pipe\Shanhai.Advisor.v1")
}
