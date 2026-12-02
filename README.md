# NEXORA — canonical audio node

A single-binary Rust audio node: a **Lavalink v4 drop-in replacement** for Discord bots,
with the NodeLink feature set carried on the same surface. Zero-JVM, zero-Node, no
external audio server. Rust-native all the way down.

## What it does
- Serves the **Lavalink v4** REST surface (`/v4/...`) exactly as expected by clients
  such as Shoukaku, Wavelink and lavalink-client.
- Serves a clean **native `/api/v1`** surface for applications that want it.
- Decodes local media (MP3/FLAC/OGG/WAV/AAC/...) and streams **Opus** 20 ms frames.
- Resamples to 48 kHz stereo, applies DSP filters, encodes via libopus.
- One UDP voice socket per player, **RTP + AES-128-CTR**, to Discord voice gateways.
- Session resume, queue (native), source health, metrics.

## Quick start (from source)
```bash
cargo build --release
./target/release/nexora serve
# open http://127.0.0.1:8080/health
```

## Compatibility
Rows marked in `docs/COMPATIBILITY.md` that have a passing test are `implemented`.
Not yet implemented: full third-party client conformance, DAVE E2EE voice, and
credentialed commercial sources — see PROJECT_STATUS.md / COMPATIBILITY.md.

## License
Apache-2.0 (see LICENSE). Third-party crates carry their own licences; see
THIRD_PARTY_NOTICES.md.
