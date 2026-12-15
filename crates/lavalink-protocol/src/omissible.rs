//! Optional request fields that distinguish omitted, explicit null and present.
//!
//! The Kotlin protocol models these with `Omissible<T>`; this Rust equivalent is
//! used for request bodies only. Missing fields use `#[serde(default)]` and map
//! to `Omitted`, while `Present(None)` is produced for a nullable `T` that is
//! explicitly JSON null.

use serde::{Deserialize, Deserializer};

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Omissible<T> {
    #[default]
    Omitted,
    Present(T),
}

impl<T> Omissible<T> {
    pub fn is_present(&self) -> bool {
        matches!(self, Omissible::Present(_))
    }

    pub fn is_absent(&self) -> bool {
        !self.is_present()
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Omissible<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        T::deserialize(deserializer).map(Omissible::Present)
    }
}
