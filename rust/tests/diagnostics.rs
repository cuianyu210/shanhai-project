use serde_json::{Value, json};
use shanhai_project::diagnostics::DiagnosticLog;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

static TEST_ID: AtomicU64 = AtomicU64::new(0);

#[test]
fn a_rotation_write_failure_is_reported_without_changing_play() {
    use shanhai_project::{
        combat::{DemoCombat, Target},
        diagnostics::LogLimits,
    };
    let log = DiagnosticLog::with_limits(
        temp_root(),
        json!({}),
        LogLimits {
            segment_bytes: 1024,
            max_segments: 2,
        },
    )
    .unwrap();
    // Fault at the public filesystem boundary: the next segment cannot be a file.
    fs::create_dir(log.directory().join("events-0002.jsonl")).unwrap();
    let mut failed = false;
    for _ in 0..20 {
        if !log.record("INFO", "fault_probe", json!({"data":"x".repeat(200)})) {
            failed = true;
            break;
        }
    }
    assert!(failed && log.last_error().is_some());
    let mut traced = DemoCombat::new(42);
    let mut plain = DemoCombat::new(42);
    traced.enable_diagnostics(log);
    for battle in [&mut traced, &mut plain] {
        battle.submit_card(1, Target::Boss).unwrap();
        battle.advance_time(0.85).unwrap();
    }
    assert_eq!(traced.snapshot(), plain.snapshot());
}

#[test]
fn session_summary_keeps_total_event_counts_after_rotation() {
    use shanhai_project::diagnostics::LogLimits;
    let log = DiagnosticLog::with_limits(
        temp_root(),
        json!({}),
        LogLimits {
            segment_bytes: 1024,
            max_segments: 2,
        },
    )
    .unwrap();
    for n in 0..30 {
        log.record(
            "WARN",
            "input.rejected",
            json!({"n":n,"message":"x".repeat(160)}),
        );
    }
    log.finish("closed", json!({}));
    let manifest: Value =
        serde_json::from_str(&fs::read_to_string(log.directory().join("session.json")).unwrap())
            .unwrap();
    assert_eq!(manifest["event_counts"]["input.rejected"], 30);
    assert_eq!(manifest["level_counts"]["WARN"], 30);
}

#[test]
fn independent_sessions_never_overwrite_each_other_and_closed_logs_reject_writes() {
    let root = temp_root();
    let first = DiagnosticLog::start(&root, json!({"seed":42})).unwrap();
    let second = DiagnosticLog::start(&root, json!({"seed":43})).unwrap();
    assert_ne!(first.directory(), second.directory());
    first.finish("closed", json!({}));
    assert!(!first.record("INFO", "late_callback", json!({})));
    assert_eq!(records(first.directory()).len(), 2);
    assert!(second.record("INFO", "still_alive", json!({})));
}
#[test]
fn cloned_writers_keep_a_single_order_across_threads() {
    let log = DiagnosticLog::start(temp_root(), json!({})).unwrap();
    let threads: Vec<_> = (0..4)
        .map(|thread| {
            let writer = log.clone();
            std::thread::spawn(move || {
                for n in 0..20 {
                    assert!(writer.record(
                        "INFO",
                        "thread_message",
                        json!({"thread":thread,"n":n})
                    ));
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
    let rows = records(log.directory());
    assert_eq!(rows.len(), 81);
    for (i, row) in rows.iter().enumerate() {
        assert_eq!(row["seq"], (i + 1) as u64);
    }
}
#[test]
fn invalid_log_directory_returns_an_error_without_breaking_combat() {
    let root = temp_root();
    let file = root.join("not-a-directory");
    fs::write(&file, "occupied").unwrap();
    assert!(DiagnosticLog::start(&file, json!({})).is_err());
    let mut battle = shanhai_project::combat::DemoCombat::new(42);
    battle.advance_time(10.0).unwrap();
    assert_eq!(battle.snapshot().ally.health, 60);
}

#[test]
fn corrupt_card_identity_is_reported_without_modifying_the_snapshot() {
    use shanhai_project::{combat::DemoCombat, diagnostics::snapshot_violations};
    let mut snapshot = DemoCombat::new(42).snapshot();
    assert!(snapshot_violations(&snapshot).is_empty());
    snapshot.zones.hand[0] = snapshot.zones.hand[1];
    let before = snapshot.clone();
    let violations = snapshot_violations(&snapshot);
    assert!(violations.iter().any(|v| v.contains("duplicate_card_id")));
    assert_eq!(snapshot, before);
}

#[test]
fn attaching_logs_preserves_battle_results_and_records_requests_and_commits() {
    use shanhai_project::combat::{DemoCombat, Target};
    let log = DiagnosticLog::start(temp_root(), json!({})).unwrap();
    let mut plain = DemoCombat::new(42);
    let mut traced = DemoCombat::new(42);
    traced.enable_diagnostics(log.clone());
    for battle in [&mut plain, &mut traced] {
        assert!(battle.submit_card(1, Target::Ally).is_err());
        battle.submit_card(1, Target::Boss).unwrap();
        battle.advance_time(0.85).unwrap();
        battle.end_turn(1).unwrap();
        battle.advance_time(10.0).unwrap();
    }
    assert_eq!(plain.snapshot(), traced.snapshot());
    assert_eq!(plain.drain_events(), traced.drain_events());
    let rows = records(log.directory());
    let rejected = rows
        .iter()
        .find(|r| r["event"] == "combat.submit.rejected")
        .unwrap();
    assert_eq!(rejected["data"]["reason"], "InvalidTarget");
    assert_eq!(rejected["data"]["before"], rejected["data"]["after"]);
    assert!(
        rows.iter().any(|r| r["event"] == "combat.queue.resolved"
            && r["data"]["after"]["boss"]["health"] == 314)
    );
    assert!(rows.iter().any(|r| r["event"] == "combat.tick"));
}

#[test]
fn rotation_retains_a_bounded_tail_and_monotonic_sequence() {
    use shanhai_project::diagnostics::LogLimits;
    let log = DiagnosticLog::with_limits(
        temp_root(),
        json!({}),
        LogLimits {
            segment_bytes: 1024,
            max_segments: 2,
        },
    )
    .unwrap();
    for n in 0..50 {
        assert!(log.record("INFO", "sample", json!({"n":n,"payload":"x".repeat(120)})));
    }
    let rows = records(log.directory());
    assert!(rows.len() < 50);
    assert_eq!(rows.last().unwrap()["data"]["n"], 49);
    assert!(
        rows.windows(2)
            .all(|r| r[0]["seq"].as_u64().unwrap() < r[1]["seq"].as_u64().unwrap())
    );
    let count = fs::read_dir(log.directory())
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|x| x == "jsonl")
        })
        .count();
    assert_eq!(count, 2);
}
fn temp_root() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "shanhai-log-test-{}-{}",
        std::process::id(),
        TEST_ID.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&root).unwrap();
    root
}
fn records(dir: &std::path::Path) -> Vec<Value> {
    let mut files: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .collect();
    files.sort();
    files
        .into_iter()
        .flat_map(|p| {
            fs::read_to_string(p)
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str::<Value>(line).unwrap())
                .collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn session_records_unicode_payloads_in_order_and_flushes_before_close() {
    let log = DiagnosticLog::start(temp_root(), json!({"seed":42})).unwrap();
    assert!(log.record(
        "INFO",
        "input.submit",
        json!({"card":"赤爪","reason":"quote \" and newline\n"})
    ));
    let rows = records(log.directory());
    assert_eq!(rows[0]["event"], "session.started");
    assert_eq!(rows[1]["data"]["card"], "赤爪");
    assert_eq!(rows[1]["seq"], 2);
    assert!(rows[1]["unix_ms"].as_u64().unwrap() > 0);
    log.finish("window_closed", json!({"turn":1}));
    let rows = records(log.directory());
    assert_eq!(rows.last().unwrap()["event"], "session.finished");
    let manifest: Value =
        serde_json::from_str(&fs::read_to_string(log.directory().join("session.json")).unwrap())
            .unwrap();
    assert_eq!(manifest["status"], "closed");
}
