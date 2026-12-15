//! Session DTO and PATCH request.

use crate::omissible::Omissible;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Session {
    pub resuming: bool,
    #[serde(rename = "timeout")]
    pub timeout_secs: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SessionUpdate {
    #[serde(default)]
    pub resuming: Omissible<bool>,
    #[serde(default, rename = "timeout")]
    pub timeout: Omissible<i64>,
}
