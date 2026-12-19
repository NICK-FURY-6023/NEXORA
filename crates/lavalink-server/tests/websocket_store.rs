//! Store-level WebSocket lifecycle tests (WT-23b, WT-24b, WT-25, WT-26,
//! WT-27, WT-28, rollback, claim lapse). No WS dev-dependency required.

use std::sync::{Arc, Barrier};
use std::time::Duration;

use lavalink_protocol::{player::PlayerUpdate, Track, TrackInfo};
use lavalink_server::session_store::{SessionIdError, SessionLimits, SessionState, SessionStore};

fn track(position: u64) -> Track {
    Track {
        encoded: "QAAA".to_owned(),
        info: TrackInfo {
            identifier: "id".to_owned(),
            is_seekable: true,
            author: "a".to_owned(),
            length: 1000,
            is_stream: false,
            position,
            title: "t".to_owned(),
            uri: None,
            source_name: "test".to_owned(),
            artwork_url: None,
            isrc: None,
        },
        plugin_info: serde_json::Value::Null,
        user_data: serde_json::Value::Null,
    }
}

fn valid_id(id: &str) -> bool {
    id.len() == 16
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

fn state(store: &SessionStore, id: &str) -> Option<SessionState> {
    store.get(id).map(|entry| entry.state)
}

#[tokio::test]
async fn wt25_stale_and_duplicate_close() {
    let store = SessionStore::new(vec![]);
    assert!(store.create_with_id("s25", 1, None, true, 60));
    // A closes (conn 0 owner from test seam); B resumes with conn 2.
    assert!(store.detach("s25", 0));
    assert!(store.reserve_resume("s25", 2));
    assert!(store.commit_resume("s25", 2).is_some());
    assert!(store.seed_player_track("s25", 1, track(5)));

    // Stale close from A's owner id is a no-op.
    assert!(!store.detach("s25", 0));
    assert_eq!(state(&store, "s25"), Some(SessionState::Live { owner: 2 }));
    assert_eq!(store.track_players("s25").len(), 1);
    assert!(store.is_live_owned_by("s25", 2));

    // Duplicate detach from owner 2: first pauses, second no-op.
    assert!(store.detach("s25", 2));
    let gen = match state(&store, "s25") {
        Some(SessionState::Resumable { generation }) => generation,
        other => panic!("expected Resumable, got {other:?}"),
    };
    assert!(!store.detach("s25", 2));
    assert_eq!(
        state(&store, "s25"),
        Some(SessionState::Resumable { generation: gen })
    );

    // Non-resumable stale close removes nothing when owner mismatches.
    assert!(store.create_with_id("s25b", 1, None, false, 60));
    assert!(!store.detach("s25b", 9));
    assert!(store.get("s25b").is_some());
    assert!(store.detach("s25b", 0));
    assert!(store.get("s25b").is_none());

    // Stale close before B's reserve: claim fails, A's close pauses A.
    assert!(store.create_with_id("s25c", 1, None, true, 60));
    assert!(!store.reserve_resume("s25c", 2));
    assert!(store.detach("s25c", 0));
    assert!(matches!(
        state(&store, "s25c"),
        Some(SessionState::Resumable { .. })
    ));
}

#[tokio::test]
async fn wt25_stale_close_after_b_to_c_resume() {
    let store = SessionStore::new(vec![]);
    assert!(store.create_with_id("s25d", 1, None, true, 60));
    assert!(store.detach("s25d", 0));
    assert!(store.reserve_resume("s25d", 2));
    assert!(store.commit_resume("s25d", 2).is_some());
    assert!(store.detach("s25d", 2));
    assert!(store.reserve_resume("s25d", 3));
    assert!(store.commit_resume("s25d", 3).is_some());
    assert!(!store.detach("s25d", 2));
    assert_eq!(
        store.get("s25d").unwrap().state,
        SessionState::Live { owner: 3 }
    );
}

#[tokio::test]
async fn wt26_serial_orders_of_close_and_resume() {
    // All 6 serial orders of detach(A=1), reserve(B=2), commit(B=2).
    let ops = ["detach", "reserve", "commit"];
    for a in 0..3 {
        for b in 0..3 {
            for c in 0..3 {
                if a == b || b == c || a == c {
                    continue;
                }
                let order = [ops[a], ops[b], ops[c]];
                let store = SessionStore::new(vec![]);
                assert!(store.create_with_id("s26", 1, None, true, 60));
                assert!(store.seed_player_track("s26", 1, track(0)));
                let mut reserve_result = None;
                for op in order {
                    match op {
                        "detach" => {
                            store.detach("s26", 0);
                        }
                        "reserve" => reserve_result = Some(store.reserve_resume("s26", 2)),
                        "commit" => {
                            store.commit_resume("s26", 2);
                        }
                        _ => unreachable!(),
                    }
                }
                let final_state = state(&store, "s26");
                let resumed = final_state == Some(SessionState::Live { owner: 2 });
                let claimed = matches!(final_state, Some(SessionState::Claimed { connection: 2 }));
                let paused = matches!(final_state, Some(SessionState::Resumable { .. }));
                assert!(
                    resumed || paused || claimed,
                    "unexpected state {final_state:?} for {order:?}"
                );
                assert!(
                    !(resumed && paused),
                    "close and resume both won for {order:?}"
                );
                if final_state == Some(SessionState::Live { owner: 2 }) {
                    assert_eq!(
                        reserve_result,
                        Some(true),
                        "Live B without claim: {order:?}"
                    );
                }
                if reserve_result == Some(true) {
                    assert!(
                        resumed || claimed,
                        "successful claim left neither Live nor Claimed: {order:?}"
                    );
                }
            }
        }
    }
}

#[tokio::test]
async fn wt38_capacity_exhaustion_rejects_new_session_without_eviction() {
    let store = SessionStore::new_with_claim_lapse_and_limits(
        vec![],
        10_000,
        SessionLimits {
            max_sessions: 1,
            max_resumable_sessions: 1,
            max_players: 1_024,
            max_players_per_session: 32,
        },
    );
    assert!(store.create_with_id("s26-cap", 1, None, true, 60));
    assert!(store.seed_player_track("s26-cap", 1, track(17)));

    // Pause succeeds: total = 1 <= max; resumable = 0 < 1.
    assert!(store.detach("s26-cap", 0));
    let gen = match state(&store, "s26-cap") {
        Some(SessionState::Resumable { generation }) => generation,
        other => panic!("expected Resumable, got {other:?}"),
    };

    // Claimed keeps the retained budget occupied; a competing new session is
    // rejected and cannot evict the claimed session.
    assert!(store.reserve_resume("s26-cap", 2));
    assert!(!store.create_with_id("new", 1, None, false, 60));
    assert!(store.get("new").is_none());
    assert_eq!(
        state(&store, "s26-cap"),
        Some(SessionState::Claimed { connection: 2 })
    );

    // A failed close by a different owner is still a no-op.
    assert!(!store.detach("s26-cap", 3));
    assert_eq!(
        state(&store, "s26-cap"),
        Some(SessionState::Claimed { connection: 2 })
    );

    // A lapse/rollback produces a new generation; the original expired
    // generation is rejected without destroying the newer entry.
    assert!(!store.expire("s26-cap", gen));
    assert!(store.rollback_resume("s26-cap", 2));
    let new_gen = match state(&store, "s26-cap") {
        Some(SessionState::Resumable { generation }) => generation,
        other => panic!("expected Resumable, got {other:?}"),
    };
    assert_ne!(new_gen, gen);
    assert!(!store.create_with_id("another", 1, None, false, 60));

    // Expiry releases total and retained capacity and preserves no orphan.
    assert!(store.expire("s26-cap", new_gen));
    assert!(store.get("s26-cap").is_none());
    assert!(store.create_with_id("new", 1, None, false, 60));
    assert_eq!(
        store.get("new").unwrap().state,
        SessionState::Live { owner: 0 }
    );
}

#[tokio::test]
async fn wt38_resume_at_capacity_succeeds_without_eviction() {
    let store = SessionStore::new_with_claim_lapse_and_limits(
        vec![],
        10_000,
        SessionLimits {
            max_sessions: 2,
            max_resumable_sessions: 1,
            max_players: 1_024,
            max_players_per_session: 32,
        },
    );
    assert!(store.create_with_id("cap-a", 1, None, true, 60));
    assert!(store.seed_player_track("cap-a", 1, track(1)));
    // A is resumable; B is live and counts against the total-session budget.
    assert!(store.detach("cap-a", 0));
    assert!(store.create_with_id("cap-b", 1, None, false, 60));
    assert!(matches!(
        state(&store, "cap-a"),
        Some(SessionState::Resumable { .. })
    ));
    assert!(matches!(
        state(&store, "cap-b"),
        Some(SessionState::Live { .. })
    ));

    // Resuming A does not create a session or evict B; it only moves A to
    // Claimed, so the total stays at the limit.
    assert!(store.reserve_resume("cap-a", 2));
    assert!(store.commit_resume("cap-a", 2).is_some());
    assert_eq!(
        state(&store, "cap-a"),
        Some(SessionState::Live { owner: 2 })
    );
    assert!(store.get("cap-b").is_some(), "B was evicted at capacity");
    assert!(store
        .get("cap-b")
        .is_some_and(|e| matches!(e.state, SessionState::Live { .. })));

    // A new session is still rejected without touching either existing session.
    assert!(!store.create_with_id("cap-c", 1, None, false, 60));
    assert!(store.get("cap-a").is_some());
    assert!(store.get("cap-b").is_some());
}

#[test]
fn wt38_concurrent_creation_respects_total_session_boundary() {
    let store = SessionStore::new_with_claim_lapse_and_limits(
        vec![],
        10_000,
        SessionLimits {
            max_sessions: 4,
            max_resumable_sessions: 4,
            max_players: 1_024,
            max_players_per_session: 32,
        },
    );
    assert!(store.create_with_id("seed", 1, None, true, 60));

    const CREATORS: usize = 16;
    let barrier = Arc::new(Barrier::new(CREATORS));
    let mut joins = Vec::new();
    for creator in 0..CREATORS {
        let store = store.clone();
        let barrier = barrier.clone();
        joins.push(std::thread::spawn(move || {
            barrier.wait();
            store.create(1, Some(creator.to_string()), creator as u64 + 1)
        }));
    }

    let mut successes = Vec::new();
    let mut rejections = Vec::new();
    for join in joins {
        match join.join().expect("creator thread") {
            Ok(id) => successes.push(id),
            Err(SessionIdError::CapacityExhausted) => rejections.push(()),
            Err(error) => panic!("unexpected error {error:?}"),
        }
    }

    assert_eq!(successes.len(), 3, "one slot remains after the seed");
    assert_eq!(rejections.len(), CREATORS - 3);
    assert!(store.get("seed").is_some());
    for id in &successes {
        assert!(matches!(
            store.get(id).map(|entry| entry.state),
            Some(SessionState::Live { .. })
        ));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wt26_barrier_stress_close_vs_resume() {
    let store = Arc::new(SessionStore::new(vec![]));
    let handle = tokio::runtime::Handle::current();
    for round in 0..1000u64 {
        let id = format!("stress-{round}");
        assert!(store.create_with_id(&id, 1, None, true, 60));
        let barrier = Arc::new(Barrier::new(2));
        let s1 = store.clone();
        let id1 = id.clone();
        let b1 = barrier.clone();
        let handle1 = handle.clone();
        let t1 = std::thread::spawn(move || {
            b1.wait();
            handle1.block_on(async { s1.detach(&id1, 0) })
        });
        let s2 = store.clone();
        let id2 = id.clone();
        let b2 = barrier.clone();
        let handle2 = handle.clone();
        let t2 = std::thread::spawn(move || {
            b2.wait();
            handle2.block_on(async {
                let claimed = s2.reserve_resume(&id2, 2);
                let committed = if claimed {
                    s2.commit_resume(&id2, 2).is_some()
                } else {
                    false
                };
                (claimed, committed)
            })
        });
        let detached = t1.join().unwrap();
        let (claimed, committed) = t2.join().unwrap();
        assert_eq!(claimed, committed, "claim without commit for round {round}");
        let final_state = store.get(&id).map(|e| e.state);
        match final_state {
            Some(SessionState::Live { owner: 2 }) => {
                assert!(claimed, "live owner 2 without claim, round {round}");
            }
            Some(SessionState::Resumable { .. }) => {
                assert!(!claimed, "claim true but final Resumable, round {round}");
                assert!(detached, "Resumable without a detach, round {round}");
            }
            other => panic!("unexpected state {other:?} round {round}"),
        }
    }
}

#[tokio::test]
async fn wt23_wt24_rest_access_is_live_only() {
    let store = SessionStore::new(vec![]);
    assert!(store.create_with_id("s23", 1, None, true, 60));
    let path = "/v4/sessions/s23";
    // Live: metadata-only patch succeeds and leaves the session Live.
    let session = store
        .patch_session_metadata("s23", Some(true), Some(10), path)
        .expect("live patch");
    assert!(session.resuming);
    assert_eq!(session.timeout_secs, 10);
    assert!(matches!(
        state(&store, "s23"),
        Some(SessionState::Live { .. })
    ));
    // Combined invalid body on Live: source order assigns resuming before 400.
    assert!(store
        .patch_session_metadata("s23", Some(true), Some(0), path)
        .is_err());
    assert_eq!(store.get("s23").map(|entry| entry.resumable), Some(true));

    // Resumable and Claimed are invisible to every REST session/player method.
    assert!(store.detach("s23", 0));
    let Some(SessionState::Resumable { generation }) = state(&store, "s23") else {
        panic!("expected resumable");
    };
    for (method, id) in [("get_players", 0u64), ("claimed", 1)] {
        if method == "claimed" {
            assert!(store.reserve_resume("s23", 77));
        }
        assert!(store
            .patch_session_metadata("s23", Some(true), Some(20), path)
            .is_err());
        assert!(store.get_players("s23", path).is_err());
        assert!(store.get_player("s23", 1, path).is_err());
        assert!(store
            .patch_player("s23", 1, &player_update_volume(10), false, path)
            .is_err());
        assert!(store.destroy_player("s23", 1, path).is_err());
        assert_eq!(
            store
                .patch_session_metadata("s23", None, None, path)
                .unwrap_err()
                .status,
            404
        );
        if id == 0 {
            assert_eq!(
                state(&store, "s23"),
                Some(SessionState::Resumable { generation })
            );
            assert!(store.commit_resume("s23", 99).is_none());
        } else {
            assert_eq!(
                state(&store, "s23"),
                Some(SessionState::Claimed { connection: 77 })
            );
            assert!(store.rollback_resume("s23", 77));
        }
    }
}

fn player_update_volume(volume: i32) -> PlayerUpdate {
    PlayerUpdate {
        encoded_track: lavalink_protocol::omissible::Omissible::Omitted,
        identifier: lavalink_protocol::omissible::Omissible::Omitted,
        track: lavalink_protocol::omissible::Omissible::Omitted,
        position: lavalink_protocol::omissible::Omissible::Omitted,
        end_time: lavalink_protocol::omissible::Omissible::Omitted,
        volume: lavalink_protocol::omissible::Omissible::Present(volume),
        paused: lavalink_protocol::omissible::Omissible::Omitted,
        filters: lavalink_protocol::omissible::Omissible::Omitted,
        voice: lavalink_protocol::omissible::Omissible::Omitted,
    }
}

#[tokio::test]
async fn rollback_and_claim_lapse_restore_resumable() {
    let store = SessionStore::new_with_claim_lapse(vec![], 40);
    assert!(store.create_with_id("srb", 1, None, true, 60));
    assert!(store.detach("srb", 0));
    assert!(store.reserve_resume("srb", 5));
    assert_eq!(
        state(&store, "srb"),
        Some(SessionState::Claimed { connection: 5 })
    );
    assert!(!store.rollback_resume("srb", 6));
    assert!(store.rollback_resume("srb", 5));
    assert!(matches!(
        state(&store, "srb"),
        Some(SessionState::Resumable { .. })
    ));
    assert!(store.commit_resume("srb", 5).is_none());
    assert!(store.reserve_resume("srb", 7));
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(matches!(
        state(&store, "srb"),
        Some(SessionState::Resumable { .. })
    ));
    assert!(store.commit_resume("srb", 7).is_none());
    assert!(store.reserve_resume("srb", 8));
    assert!(store.commit_resume("srb", 8).is_some());
    assert_eq!(state(&store, "srb"), Some(SessionState::Live { owner: 8 }));
}

#[tokio::test]
async fn wt27_stats_live_excludes_resumable() {
    let store = SessionStore::new(vec![]);
    assert!(store.create_with_id("s27", 1, None, true, 60));
    assert!(store.seed_player_track("s27", 1, track(0)));
    assert_eq!(store.stats_live(), (1, 1));
    assert!(store.detach("s27", 0));
    assert_eq!(store.stats_live(), (0, 0));
    assert!(store.reserve_resume("s27", 3));
    assert_eq!(store.stats_live(), (0, 0));
    assert!(store.commit_resume("s27", 3).is_some());
    assert_eq!(store.stats_live(), (1, 1));
}

#[test]
fn wt28_session_id_shape_and_uniqueness() {
    let store = SessionStore::new(vec![]);
    let mut ids = std::collections::HashSet::new();
    for _ in 0..1000 {
        let id = store.create(1, None, 1).expect("id");
        assert!(valid_id(&id), "bad id {id:?}");
        assert!(ids.insert(id));
    }
    let store = Arc::new(SessionStore::new(vec![]));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let store = store.clone();
        handles.push(std::thread::spawn(move || {
            (0..100)
                .map(|_| store.create(1, None, 2).expect("id"))
                .collect::<Vec<_>>()
        }));
    }
    let mut all = std::collections::HashSet::new();
    for handle in handles {
        for id in handle.join().unwrap() {
            assert!(valid_id(&id), "bad id {id:?}");
            assert!(all.insert(id), "duplicate id");
        }
    }
    assert_eq!(all.len(), 800);
}
