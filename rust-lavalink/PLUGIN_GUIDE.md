# rust-lavalink Plugin Development Guide

## Overview

rust-lavalink supports a plugin system for extending functionality. Plugins can be written in Rust (compiled as dynamic libraries) or use the built-in plugin API.

## Plugin Types

### Source Plugins
Source plugins handle audio track resolution from various platforms (YouTube, SoundCloud, Twitch, etc.).

### Filter Plugins
Filter plugins add custom audio effects to the processing pipeline.

### Event Listener Plugins
Event plugins react to player events (track start, end, exception, etc.).

## Creating a Plugin

### Dynamic Library Plugin (Rust)

Create a Cargo project with `crate-type = ["cdylib"]`:

```toml
[package]
name = "my-plugin"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
rust-lavalink = { path = "../" }
```

Implement the `Plugin` trait:

```rust
use rust_lavalink::plugin::loader::Plugin;
use rust_lavalink::error::Result;

pub struct MyPlugin;

#[async_trait::async_trait]
impl Plugin for MyPlugin {
    fn name(&self) -> &str {
        "my-plugin"
    }

    async fn on_load(&self) -> Result<()> {
        println!("Plugin loaded");
        Ok(())
    }

    async fn on_enable(&self) -> Result<()> {
        println!("Plugin enabled");
        Ok(())
    }

    async fn on_disable(&self) -> Result<()> {
        println!("Plugin disabled");
        Ok(())
    }

    async fn on_server_started(&self) -> Result<()> {
        println!("Server started");
        Ok(())
    }

    async fn on_server_stopped(&self) -> Result<()> {
        println!("Server stopped");
        Ok(())
    }
}

// Export the plugin creation function
#[no_mangle]
pub extern "C" fn plugin_create() -> *mut std::ffi::c_void {
    Box::into_raw(Box::new(MyPlugin)) as *mut std::ffi::c_void
}
```

### Built-in Plugin

Built-in plugins are registered directly in the source code. See `src/plugin/builtin.rs`.

## Plugin Configuration

Add plugin configuration to `application.yml`:

```yaml
plugins:
  dynamic-loading: true
  plugin-dir: "./plugins"
  youtube:
    enabled: true
    oauth-client-id: "your-client-id"
    oauth-client-secret: "your-client-secret"
```

## Lifecycle Hooks

| Hook | Called When |
|------|-------------|
| `onPluginLoad` | Plugin is first loaded |
| `onPluginEnable` | Plugin is enabled |
| `onPluginDisable` | Plugin is disabled |
| `onServerStarted` | Server starts |
| `onServerStopped` | Server stops |
| `onPlayerCreate` | Player is created |
| `onPlayerDestroy` | Player is destroyed |
| `onTrackStart` | Track starts playing |
| `onTrackEnd` | Track ends |
| `onTrackException` | Track error occurs |
| `onTrackStuck` | Track is stuck |

## Example Plugins

- **YouTube Source**: `src/source/youtube.rs`
- **Twitch Source**: `src/source/twitch.rs`
- **SoundCloud Source**: `src/source/soundcloud.rs`
- **Local File Source**: `src/source/local.rs`
- **Metrics Plugin**: `src/metrics/prometheus.rs`

## API Reference

### PluginApi Trait

The `PluginApi` trait provides methods for:
- Registering custom audio sources
- Handling custom commands
- Registering event hooks
- Reacting to track events

See `src/plugin/api.rs` for the full API reference.

## Loading Plugins

Plugins are loaded from the `plugin-dir` directory specified in the configuration. Dynamic libraries must export a `plugin_create` function that returns a pointer to a `Plugin` trait object.

Place `.so` (Linux), `.dylib` (macOS), or `.dll` (Windows) files in the plugins directory.