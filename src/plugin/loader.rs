//! Native dynamic-plugin loader.

// Loading a native shared library and calling its versioned C ABI requires
// unsafe code. Every operation is isolated in this module and documented at
// the call site.
#![allow(unsafe_code)]

use std::{
    ffi::{c_char, CStr, CString},
    path::{Path, PathBuf},
};

use async_trait::async_trait;
use serde_json::Value;

use super::{Plugin, PluginCapability, PluginCommand, PluginEvent, PluginManifest};

/// Stable ABI version understood by this loader.
pub const PLUGIN_ABI_VERSION: u32 = 1;

/// C ABI exposed by native plugins.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PluginV1 {
    /// ABI version.
    pub abi_version: u32,
    /// UTF-8 JSON manifest pointer.
    pub manifest_json: *const c_char,
    /// Optional command handler.
    pub handle_command: Option<extern "C" fn(command: *const c_char) -> *mut c_char>,
}

/// A plugin loaded from a shared library.
pub struct DynamicPlugin {
    manifest: PluginManifest,
    // The library must remain loaded for the function pointer to stay valid.
    _library: libloading::Library,
    handler: Option<extern "C" fn(command: *const c_char) -> *mut c_char>,
}

impl DynamicPlugin {
    /// Load a native plugin.
    ///
    /// # Errors
    ///
    /// Returns an error for an incompatible ABI, malformed manifest, or a
    /// platform loading failure.
    pub fn load(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let path = path.as_ref();
        // SAFETY: The library is kept alive in this struct. The symbol has the
        // exact function signature declared by PluginV1, and the ABI version is
        // checked before the pointer is retained or called.
        let library = unsafe { libloading::Library::new(path) }
            .map_err(|error| anyhow::anyhow!("failed to load {}: {error}", path.display()))?;
        // SAFETY: The symbol name is ASCII and the loaded library is kept alive.
        let symbol = unsafe { library.get::<*const PluginV1>(b"lavalink_rs_plugin_v1\0") }
            .map_err(|error| {
                anyhow::anyhow!("{} has no plugin entry point: {error}", path.display())
            })?;
        // SAFETY: The symbol points to a static PluginV1 structure whose ABI
        // version and manifest pointer are validated below.
        let descriptor = unsafe { **symbol };
        if descriptor.abi_version != PLUGIN_ABI_VERSION {
            anyhow::bail!(
                "{} uses plugin ABI {}; expected {PLUGIN_ABI_VERSION}",
                path.display(),
                descriptor.abi_version
            );
        }
        if descriptor.manifest_json.is_null() {
            anyhow::bail!("{} has a null manifest", path.display());
        }
        // SAFETY: The pointer is non-null and the plugin contract requires it
        // to point to a NUL-terminated UTF-8 string valid for this call.
        let manifest_json = unsafe { CStr::from_ptr(descriptor.manifest_json) }
            .to_str()
            .map_err(|error| anyhow::anyhow!("plugin manifest is not UTF-8: {error}"))?;
        let manifest: PluginManifest = serde_json::from_str(manifest_json)
            .map_err(|error| anyhow::anyhow!("invalid plugin manifest: {error}"))?;
        Ok(Self {
            manifest,
            _library: library,
            handler: descriptor.handle_command,
        })
    }
}

#[async_trait]
impl Plugin for DynamicPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }

    async fn on_command(&self, command: &PluginCommand) -> anyhow::Result<Value> {
        let Some(handler) = self.handler else {
            return Ok(Value::Null);
        };
        let input = CString::new(serde_json::to_string(command)?)?;
        // SAFETY: `handler` came from the validated PluginV1 ABI and remains
        // valid while `_library` is alive. The returned pointer is copied into
        // an owned Rust string and then freed by the plugin.
        let output = handler(input.as_ptr());
        if output.is_null() {
            return Ok(Value::Null);
        }
        // SAFETY: The ABI requires a NUL-terminated UTF-8 JSON string. The
        // pointer is valid until the plugin's matching release function, which
        // is called immediately after copying.
        let json = unsafe { CStr::from_ptr(output) }.to_str()?.to_owned();
        // SAFETY: The ABI requires plugins to return memory allocated for the
        // host and provide the matching exported release function.
        unsafe {
            if let Ok(release) = self
                ._library
                .get::<extern "C" fn(*mut c_char)>(b"lavalink_rs_free\0")
            {
                release(output);
            }
        }
        Ok(serde_json::from_str(&json)?)
    }

    async fn on_event(&self, _event: &PluginEvent) -> anyhow::Result<()> {
        Ok(())
    }
}

/// Discovers and loads native plugins from a directory.
#[derive(Debug, Default)]
pub struct PluginLoader {
    directory: PathBuf,
}

impl PluginLoader {
    /// Create a loader for a directory.
    #[must_use]
    pub fn new(directory: impl Into<PathBuf>) -> Self {
        Self {
            directory: directory.into(),
        }
    }

    /// Discover loadable plugin files.
    #[must_use]
    pub fn discover(&self) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(&self.directory) else {
            return Vec::new();
        };
        entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                matches!(
                    path.extension().and_then(|extension| extension.to_str()),
                    Some("dll" | "so" | "dylib")
                )
            })
            .collect()
    }

    /// Load all discovered plugins.
    ///
    /// # Errors
    ///
    /// Returns the first plugin load error.
    pub fn load_all(&self) -> anyhow::Result<Vec<DynamicPlugin>> {
        self.discover()
            .into_iter()
            .map(DynamicPlugin::load)
            .collect()
    }
}

/// A plugin with only event capability.
#[derive(Debug)]
pub struct EventOnlyPlugin {
    manifest: PluginManifest,
}

impl EventOnlyPlugin {
    /// Create an event-only plugin.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            manifest: PluginManifest {
                name: name.into(),
                version: env!("CARGO_PKG_VERSION").to_owned(),
                description: "Event-only plugin".to_owned(),
                capabilities: vec![PluginCapability::Events],
            },
        }
    }
}

#[async_trait]
impl Plugin for EventOnlyPlugin {
    fn manifest(&self) -> &PluginManifest {
        &self.manifest
    }
}
