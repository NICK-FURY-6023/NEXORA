# Changelog

All notable changes to rust-lavalink will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [4.0.0] - 2026-12-09

### Added

- Initial release of rust-lavalink
- Lavalink v4 compatible REST API
- Lavalink v4 compatible WebSocket control API
- Discord voice gateway protocol implementation
- DAVE encryption (XSalsa20-Poly1305)
- Audio pipeline: decode → filter → encode
- Audio decoding: MP3, AAC, FLAC, OGG, WAV, Opus
- Opus encoding with libopus (quality level 10)
- Audio filters:
  - Equalizer (5-band parametric)
  - Timescale (speed/pitch/tempo)
  - Tremolo
  - Vibrato
  - Rotation
  - Channel Mix (mono/stereo/karaoke)
  - Low Pass
  - Distortion
  - Compression/Limiter
- Audio sources: YouTube, SoundCloud, Twitch, HTTP/HTTPS, Local files
- Session-based player management
- Plugin system with lifecycle hooks
- Prometheus metrics endpoint
- Configuration via YAML (Lavalink v4 compatible)
- Basic Auth authentication
- Rate limiting (token bucket)
- SSRF protection
- Docker support (multi-stage, Alpine-based)
- Docker Compose example
- CLI with start, validate, version subcommands

### Changed

- N/A (initial release)

### Deprecated

- `changeSlider` endpoint (kept for compatibility)

### Removed

- N/A (initial release)

### Fixed

- N/A (initial release)

### Security

- Constant-time password comparison
- Input validation on all endpoints
- SSRF prevention in URL loading
- Secure random session IDs