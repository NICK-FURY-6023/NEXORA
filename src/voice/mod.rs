//! Discord voice gateway, UDP transport, and encryption.

pub mod dave;
pub mod discord;
pub mod encryption;
pub mod manager;
pub mod protocol;
pub mod select;
pub mod udp;

pub use manager::VoiceManager;
