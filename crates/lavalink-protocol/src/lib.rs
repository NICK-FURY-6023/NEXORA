//! Wire DTOs and serialization for the Lavalink 4.3.0 compatibility slice.
//!
//! This crate has no I/O, HTTP, audio or config dependencies. It owns the JSON
//! shapes that the server serializes and the error envelope.

pub mod error;
pub mod info;
pub mod load;
pub mod stats;

pub use error::ErrorResponse;
pub use info::{Git, Info, Plugin, Version};
pub use load::{EncodedTracks, LoadResult};
pub use stats::{Cpu, FrameStats, Memory, Stats};
