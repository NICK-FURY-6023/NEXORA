//! DAVE capability boundary.
//!
//! Discord's DAVE end-to-end encryption protocol requires an MLS-compatible
//! group-state implementation and protocol-specific key material. This node
//! exposes the capability boundary and negotiation state, but does not claim
//! interoperability with DAVE until those primitives are implemented.

use thiserror::Error;

/// DAVE protocol version.
pub const DAVE_PROTOCOL_VERSION: u16 = 1;

/// DAVE negotiation failure.
#[derive(Debug, Error)]
pub enum DaveError {
    /// The peer did not offer a supported DAVE version.
    #[error("peer does not support a compatible DAVE protocol version")]
    UnsupportedVersion,
    /// Full MLS/DAVE interoperability is not implemented.
    #[error("DAVE MLS group state is not implemented in this build")]
    NotImplemented,
}

/// DAVE negotiation state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaveState {
    /// No DAVE capability has been negotiated.
    Disabled,
    /// A DAVE version was selected, but group state is unavailable.
    VersionSelected,
    /// DAVE group state is active.
    Active,
}

/// DAVE session boundary.
#[derive(Debug, Clone)]
pub struct DaveSession {
    state: DaveState,
    version: Option<u16>,
}

impl Default for DaveSession {
    fn default() -> Self {
        Self {
            state: DaveState::Disabled,
            version: None,
        }
    }
}

impl DaveSession {
    /// Negotiate a DAVE version.
    ///
    /// # Errors
    ///
    /// Returns an error when no compatible version is offered.
    pub fn negotiate(&mut self, offered_versions: &[u16]) -> Result<(), DaveError> {
        let version = offered_versions
            .iter()
            .copied()
            .filter(|version| *version == DAVE_PROTOCOL_VERSION)
            .max()
            .ok_or(DaveError::UnsupportedVersion)?;
        self.version = Some(version);
        self.state = DaveState::VersionSelected;
        Ok(())
    }

    /// Activate DAVE group state.
    ///
    /// # Errors
    ///
    /// Returns an error until full MLS group-state support is implemented.
    pub fn activate(&mut self) -> Result<(), DaveError> {
        self.state = DaveState::VersionSelected;
        Err(DaveError::NotImplemented)
    }

    /// Current negotiation state.
    #[must_use]
    pub fn state(&self) -> DaveState {
        self.state
    }

    /// Selected DAVE version.
    #[must_use]
    pub fn version(&self) -> Option<u16> {
        self.version
    }
}
