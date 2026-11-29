use std::time::{Duration, Instant};

use nexora_audio_pipeline::clock::AudioClock;

#[test]
fn a_20ms_clock_reports_missed_deadlines_without_bursting() {
    let start = Instant::now();
    let mut clock = AudioClock::with_start(Duration::from_millis(20), start).unwrap();

    assert_eq!(clock.period(), Duration::from_millis(20));
    assert_eq!(clock.tick_at(start), 0);
    assert_eq!(clock.tick_at(start + Duration::from_millis(20)), 0);
    assert_eq!(clock.last_missed(), 0);

    let missed = clock.tick_at(start + Duration::from_millis(140));
    assert_eq!(missed, 5);
    assert_eq!(clock.last_missed(), 5);
    assert_eq!(clock.missed_deadlines(), 5);
    assert_eq!(clock.sequence(), 3);

    // After the stall the clock resynchronises: no catch-up burst.
    assert_eq!(clock.tick_at(start + Duration::from_millis(160)), 0);
    assert_eq!(clock.tick_at(start + Duration::from_millis(180)), 0);
    assert_eq!(clock.sequence(), 5);
    assert_eq!(clock.missed_deadlines(), 5);
}

#[test]
fn pause_and_resume_do_not_accumulate_missed_deadlines() {
    let start = Instant::now();
    let mut clock = AudioClock::with_start(Duration::from_millis(20), start).unwrap();

    assert_eq!(clock.tick_at(start), 0);
    clock.pause_at(start + Duration::from_millis(10));
    // Ticks while paused are inert; a naive wall-clock clock would see 25
    // missed periods here.
    assert_eq!(clock.tick_at(start + Duration::from_millis(500)), 0);
    assert_eq!(clock.missed_deadlines(), 0);

    clock.resume_at(start + Duration::from_millis(510));
    // The 500 ms pause shifted the deadline from 20 ms to 520 ms.
    assert_eq!(clock.tick_at(start + Duration::from_millis(520)), 0);
    assert_eq!(clock.missed_deadlines(), 0);
    assert_eq!(clock.last_missed(), 0);
    assert_eq!(clock.sequence(), 2);
}

#[test]
fn a_zero_period_clock_is_rejected() {
    assert!(AudioClock::new(Duration::ZERO).is_err());
}
