//! Lavalink v4 WebSocket control protocol.

pub mod inbound;
pub mod outbound;
pub mod protocol;
pub mod upgrade;

pub use inbound::InboundMessage;
pub use protocol::{ClientInfo, Identify, ResumeKey};

