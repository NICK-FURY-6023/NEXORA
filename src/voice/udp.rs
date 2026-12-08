//! Discord UDP RTP transport.

pub mod send;

use std::{net::SocketAddr, time::Duration};

use tokio::net::UdpSocket;

use crate::voice::encryption::RtpEncryptor;

/// RTP header and encrypted payload sender.
#[derive(Debug)]
pub struct RtpSender {
    socket: UdpSocket,
    target: SocketAddr,
    encryptor: Option<RtpEncryptor>,
    ssrc: u32,
    sequence: u16,
    timestamp: u32,
}

impl RtpSender {
    /// Bind a local UDP socket for a remote Discord target.
    ///
    /// # Errors
    ///
    /// Returns an error when the UDP socket cannot be bound.
    pub async fn bind(target: SocketAddr, ssrc: u32) -> std::io::Result<Self> {
        let socket = UdpSocket::bind("0.0.0.0:0").await?;
        socket.connect(target).await?;
        Ok(Self {
            socket,
            target,
            encryptor: None,
            ssrc,
            sequence: 0,
            timestamp: 0,
        })
    }

    /// Install Discord RTP encryption.
    pub fn set_encryptor(&mut self, encryptor: RtpEncryptor) {
        self.encryptor = Some(encryptor);
    }

    /// Remote Discord voice target.
    #[must_use]
    pub fn target(&self) -> SocketAddr {
        self.target
    }

    /// Send one Opus payload as an RTP packet.
    ///
    /// # Errors
    ///
    /// Returns an error when encryption or UDP transmission fails.
    pub async fn send_opus(&mut self, payload: &[u8]) -> std::io::Result<()> {
        let payload = match &mut self.encryptor {
            Some(encryptor) => encryptor
                .encrypt(payload)
                .map_err(|error| std::io::Error::other(error.to_string()))?,
            None => payload.to_vec(),
        };
        let mut packet = Vec::with_capacity(12 + payload.len());
        packet.push(0x80);
        packet.push(120);
        packet.extend_from_slice(&self.sequence.to_be_bytes());
        packet.extend_from_slice(&self.timestamp.to_be_bytes());
        packet.extend_from_slice(&self.ssrc.to_be_bytes());
        packet.extend_from_slice(&payload);
        self.sequence = self.sequence.wrapping_add(1);
        self.timestamp = self.timestamp.wrapping_add(960);
        self.socket.send(&packet).await?;
        Ok(())
    }

    /// Perform Discord's UDP IP-discovery exchange.
    ///
    /// # Errors
    ///
    /// Returns an error when discovery times out or the response is invalid.
    pub async fn discover_ip(&mut self) -> std::io::Result<SocketAddr> {
        let discovery = [0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01];
        self.socket.send(&discovery).await?;
        let mut response = [0_u8; 74];
        let received =
            tokio::time::timeout(Duration::from_secs(2), self.socket.recv(&mut response))
                .await
                .map_err(|_| {
                    std::io::Error::new(std::io::ErrorKind::TimedOut, "UDP discovery timed out")
                })??;
        if received < 8 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "UDP discovery response was too short",
            ));
        }
        let address = std::net::Ipv4Addr::new(response[8], response[9], response[10], response[11]);
        let port = u16::from_be_bytes([response[12], response[13]]);
        Ok(SocketAddr::from((address, port)))
    }
}
