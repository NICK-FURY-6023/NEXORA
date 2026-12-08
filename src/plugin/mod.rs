//! Extensible plugin API, loader, and built-in plugins.

pub mod api;
pub mod builtin;
pub mod loader;

pub use api::{
    Plugin, PluginCapability, PluginCommand, PluginContext, PluginEvent, PluginManifest,
    PluginManager,
};
pub use loader::{DynamicPlugin, PluginLoader};

