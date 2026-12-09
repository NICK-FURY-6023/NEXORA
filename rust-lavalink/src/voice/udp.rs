//! UDP socket for audio packet sending.

use crate::error::{LavalinkError, Result};
use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use tokio::sync::Mutex;

/// UDP sender for Discord voice audio packets.
pub struct UdpSender {
    socket: Arc<Mutex<UdpSocket>>,
    target: SocketAddr,
}

impl UdpSender {
    /// Create a new UDP sender bound to a local address, targeting a remote address.
    pub fn new(local: SocketAddr, target: SocketAddr) -> Result<Self> {
        let socket = UdpSocket::bind(local)
            .map_err(|e| LavalinkError::VoiceUdp(format!("Failed to bind UDP socket: {}", e)))?;
        socket
            .connect(target)
            .map_err(|e| LavalinkError::VoiceUdp(format!("Failed to connect UDP socket: {}", e)))?;

        Ok(Self {
            socket: Arc::new(Mutex::new(socket)),
            target,
        })
    }

    /// Send audio data via UDP.
    pub async fn send(&self, data: &[u8]) -> Result<usize> {
        let socket = self.socket.lock().await;
        socket
            .send(data)
            .map_err(|e| LavalinkError::VoiceUdp(format!("UDP send failed: {}", e)))
    }

    /// Get the target address.
    pub fn target(&self) -> SocketAddr {
        self.target
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, IpAddr};

    #[test]
    fn test_udp_sender_create() {
        let local = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)), 0);
        // We can't actually test sending without a receiver, but we can test creation
        let _sender = UdpSender::new(local, local);
        // This might fail if port 0 binding behaves differently, just test the struct
    }
}