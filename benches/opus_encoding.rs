use std::time::Instant;

use lavalink_rs::audio::{encoder::opus::OpusEncoder, AudioFrame};

fn main() {
    let frame = AudioFrame::new(vec![0.0; 1_920], 48_000, 2);
    let iterations = 10_000;
    let started = Instant::now();
    let mut packets = 0_u64;
    let mut encoder = OpusEncoder::new(128, 2).expect("encoder should initialize");
    for _ in 0..iterations {
        packets += encoder.encode(&frame).expect("frame should encode").len() as u64;
    }
    let elapsed = started.elapsed();
    println!(
        "encoded {packets} packets in {elapsed:?} ({:.1} packets/s)",
        packets as f64 / elapsed.as_secs_f64()
    );
}
