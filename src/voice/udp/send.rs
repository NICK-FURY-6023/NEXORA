//! Timed RTP packet scheduling.

use std::time::Duration;

use tokio::sync::mpsc;

use crate::voice::udp::RtpSender;

/// Receive encoded Opus packets and transmit them at Discord's 50 Hz cadence.
pub async fn run_packet_sender(
    mut sender: RtpSender,
    mut packets: mpsc::Receiver<Vec<u8>>,
) -> std::io::Result<()> {
    let mut interval = tokio::time::interval(Duration::from_millis(20));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            packet = packets.recv() => {
                let Some(packet) = packet else {
                    break;
                };
                sender.send_opus(&packet).await?;
            }
            _ = interval.tick() => {}
        }
    }
    Ok(())
}
