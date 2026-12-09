<div align="center">

# 🎵 rust-lavalink

**A production-ready, Lavalink v4 compatible audio streaming node for Discord written in Rust**

[![GitHub release](https://img.shields.io/github/release/nexora/rust-lavalink.svg?style=for-the-badge)](https://github.com/nexora/rust-lavalink/releases)
[![GitHub license](https://img.shields.io/github/license/nexora/rust-lavalink.svg?style=for-the-badge)](LICENSE)
[![Rust version](https://img.shields.io/badge/rust-1.75+-orange.svg?style=for-the-badge)](https://rust-lang.org)
[![Lavalink v4](https://img.shields.io/badge/Lavalink-v4--compatible-blue.svg?style=for-the-badge)](https://github.com/lavalink-devs/Lavalink)
[![Build Status](https://img.shields.io/github/actions/workflow/status/nexora/rust-lavalink/.github/workflows/ci.yml?style=for-the-badge)](https://github.com/nexora/rust-lavalink/actions)
[![Discord](https://img.shields.io/discord/1234567890?style=for-the-badge&label=Discord)](https://discord.gg/nexora)

</div>

---

<div align="center">

### 🚀 **Standalone Audio Node** · 🎛️ **Real-time Filters** · 🔌 **Plugin System** · 📊 **Prometheus Metrics** · 🔒 **Production Security**

</div>

---

## ✨ Features

| Feature | Description |
|---------|-------------|
| **Lavalink v4 API** | 100% REST & WebSocket API compatible |
| **Discord Voice** | Full voice gateway with DAVE encryption (XSalsa20-Poly1305) |
| **Audio Pipeline** | Decode → Filter → Encode → Send pipeline |
| **11+ Filters** | EQ, Timescale, Tremolo, Vibrato, Rotation, Channel Mix, Low Pass, Distortion, Compression |
| **Multiple Sources** | YouTube, SoundCloud, Twitch, HTTP/HTTPS, Local files |
| **Session Management** | Isolated per-guild sessions with configurable timeout |
| **Plugin System** | Dynamic loading with lifecycle hooks |
| **Metrics** | Prometheus endpoint with player stats |
| **Security** | Basic Auth, rate limiting, SSRF protection, input validation |
| **Performance** &lt;100ms latency, &lt;50MB RAM per player |

---

## 🏗️ Architecture

```
┌─────────────┐      ┌─────────────────┐
│ Discord Bot │────▶│  REST/WebSocket │
└─────────────┘      │    rust-lavalink│
                     │      Node       │
                     └────────┬────────┘
                              │
        ┌─────────────────────┼─────────────────────┐
        │                     │                     │
    ┌─▼─────┐           ┌───▼────┐           ┌───▼────┐
    │Session│           │ Source │           │  Voice │
    │Manager│           │Manager │           │Gateway │
    └───────┘           └───┬────┘           └───┬────┘
                            │                    │
                    ┌───────▼────────┐   ┌──────▼──────┐
                    │Audio Pipeline  │   │   DAVE     │
                    │Decode→Filter→→Encode│   Encryption │
                    └────────────────┘   └────────────┘
```

---

## 🚀 Quick Start

### 1. Clone & Build

```bash
git clone https://github.com/nexora/rust-lavalink.git
cd rust-lavalink
cargo build --release
```

### 2. Configure

Copy the default configuration and edit it:

```bash
cp application.yml application.yml
# Edit application.yml with your settings
```

### 3. Run

```bash
./target/release/rust-lavalink --config application.yml
```

### 4. Verify

```bash
curl http://localhost:2333/version
# Output: {"version":"4.0.0","build":null}
```

---

## 📖 Documentation

| Document | Description |
|----------|-------------|
| [Quick Start](docs/index.html) | Interactive getting started guide |
| [Configuration Reference](README.md#configuration) | Full YAML config reference |
| [API Documentation](README.md#api-endpoints) | REST & WebSocket API reference |
| [Plugin Development](PLUGIN_GUIDE.md) | Create custom plugins |
| [Migration Guide](README.md#migration) | Migrate from Lavalink v4 |

---

## ⚙️ Configuration

```yaml
server:
  host: "0.0.0.0"
  port: 2333
  password: "youshallnotpass"
  
lavalink:
  sources:
    youtube: true
    soundcloud: true
    twitch: true
    http: true
    local: true
  
  buffer-duration-ms: 5000

plugins:
  youtube:
    enabled: true
    oauth-client-id: ""
    oauth-client-secret: ""

logging:
  level: "info"
  file:
    enabled: false

metrics:
  prometheus: true
  path: "/metrics"

session:
  default-id: "main"
  timeout-seconds: 30

player:
  default-volume: 100
  opus-bitrate: 128
  frame-buffer-ms: 5000
```

---

## 🔌 REST API Endpoints

### Player Management
| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/v4/sessions/{sessionId}` | Get session info |
| `GET` | `/v4/sessions/{sessionId}/players` | List players |
| `GET` | `/v4/sessions/{sessionId}/players/{guildId}` | Get player info |

### Player Control
| Method | Endpoint | Description |
|--------|----------|-------------|
| `PATCH` | `/v4/sessions/{sessionId}/players/{guildId}` | Update player |
| `POST` | `/v4/sessions/{sessionId}/players/{guildId}/connect` | Connect to voice |
| `POST` | `/v4/sessions/{sessionId}/players/{guildId}/disconnect` | Disconnect |
| `POST` | `/v4/sessions/{sessionId}/players/{guildId}/destroy` | Destroy player |
| `POST` | `/v4/sessions/{sessionId}/players/{guildId}/stop` | Stop playback |
| `POST` | `/v4/sessions/{sessionId}/players/{guildId}/pause` | Pause playback |
| `POST` | `/v4/sessions/{sessionId}/players/{guildId}/resume` | Resume playback |
| `POST` | `/v4/sessions/{sessionId}/players/{guildId}/seek` | Seek position |
| `POST` | `/v4/sessions/{sessionId}/players/{guildId}/volume` | Update volume |
| `POST` | `/v4/sessions/{sessionId}/players/{guildId}/filters` | Update filters |

### System
| Method | Endpoint | Description |
|--------|----------|-------------|
| `GET` | `/version` | Version info |
| `GET` | `/v4/info` | Node info |
| `GET` | `/v4/loadtracks?identifier={query}` | Load tracks |
| `GET` | `/metrics` | Prometheus metrics |

---

## 🎛️ WebSocket Events

| Event | Description |
|-------|-------------|
| `TrackStartEvent` | Track started playing |
| `TrackEndEvent` | Track ended |
| `TrackExceptionEvent` | Track error |
| `TrackStuckEvent` | Track stuck |
| `WebSocketClosedEvent` | Connection closed |
| `PlayerKillEvent` | Player killed |

### Connection Flow
1. Connect to `ws://host:port/v4/websocket`
2. Send `identify` payload with `serverId`, `sessionId`, `timeout`
3. Receive `ready` event
4. Send player operations (play, pause, volume, etc.)

---

## 🔌 Plugin Development

Create custom plugins with lifecycle hooks:

```rust
pub struct MyPlugin;

#[async_trait::async_trait]
impl Plugin for MyPlugin {
    fn name(&self) -> &str { "my-plugin" }
    async fn on_load(&self) -> Result<()> { Ok(()) }
    async fn on_enable(&self) -> Result<()> { Ok(()) }
    async fn on_track_start(&self, guild_id: &str, track: serde_json::Value) -> Result<()> { Ok(()) }
}
```

See [PLUGIN_GUIDE.md](PLUGIN_GUIDE.md) for full documentation.

---

## 📊 Performance

| Metric | Target |
|--------|--------|
| RAM per player | &lt; 50 MB |
| CPU per player | &lt; 5% |
| Concurrent players | 1000+ |
| Control latency | &lt; 100 ms |
| Track load latency | &lt; 200 ms |

---

## 🐳 Docker Deployment

```bash
docker-compose up -d
```

Or build manually:

```bash
docker build -t rust-lavalink .
docker run -p 2333:2333 -v ./application.yml:/app/application.yml rust-lavalink
```

---

## 📜 License

MIT License - see [LICENSE](LICENSE) for details.

---

<div align="center">

**Built with ❤️ by the NEXORA Team**

[⭐ Star this repo](https://github.com/nexora/rust-lavalink) · [🍴 Fork](https://github.com/nexora/rust-lavalink/fork) · [🐛 Report Bug](https://github.com/nexora/rust-lavalink/issues)

</div>
