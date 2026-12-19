# Test Results

Date: 2026-12-19
Branch: `feature/lavalink-rust-migration`
Base local HEAD before remediation commit:
`3faed512ebfce07c894f76568801ba75afe61389`
Remote target: `origin/feature/lavalink-rust-migration` =
`ff7328ef8d0fe951cdae372ed7ff161b44d92167`

## Executed gates (local Windows host, rust-toolchain 1.100.0)

| Command | Exit | Result |
|---|---|---|
| `cargo fmt --all -- --check` | 0 | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | 0 | PASS |
| `cargo build --workspace` | 0 | PASS |
| `cargo test --workspace --all-targets` | 0 | PASS — 127 passed, 0 failed, 0 ignored |

### Test breakdown from the final `cargo test` run

| Target | Passed |
|---|---|
| `lavalink-config` unit tests | 2 |
| `lavalink-server` lib unit tests | 22 |
| `api_parity` integration | 10 |
| `rest_compat` integration | 18 |
| `session_player` integration | 29 |
| `websocket_slice3` integration | 35 |
| `websocket_store` integration | 11 |
| **Total** | **127** |

Zero failed, zero ignored across all targets.

## New/updated coverage relevant to this work order

- F1: `concurrent_player_limit_admission_is_atomic`,
  `player_limits_are_atomic_released_and_voice_failures_leak_nothing`
  (atomic admission, 503 rejection, no leak on voice failure, release on delete).
- F4: `reserve_without_runtime_rolls_back_to_resumable`,
  `detach_without_runtime_rolls_back_to_live`.
- F5: `constant_time_equality_correctness`.
- F6: `media_connection_side_effect_on_patch_and_get`,
  `voice_failure_preserves_prior_volume_and_filters`,
  `voice_failure_leaves_no_player`.
- F7: `hardening_inbound_text_rate_limit_closes_1008`,
  `hardening_inbound_text_byte_limit_closes`,
  `hardening_binary_frame_closes_1003`.
- F8: `hardening_capacity_warning_is_logged`,
  `hardening_connection_limit_returns_503`,
  `hardening_auth_failure_rate_limit_returns_429`.
- Existing contracts verified: `wt38_new_session_over_total_capacity_closes_1008_without_eviction`,
  `wt38_ws_resume_at_capacity_succeeds_without_eviction`,
  `wt30c_failed_track_replace_leaves_player_unchanged`,
  `stats_counts_a_tracked_player_as_playing`,
  `claim_guard_drop_restores_resumable_and_failed_commit_does_not_go_live`.

## Not executed / limitations

- Oracle-dependent differential tests and manual live-oracle checks were not run;
  the Kotlin oracle was left untouched per constraints.
- GitHub Actions has not executed this workflow because changes are not pushed and
  push authorization is pending.
- These are local test results; they are not Hermes approval.
