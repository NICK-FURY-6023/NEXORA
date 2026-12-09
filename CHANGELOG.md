# Changelog

All notable changes to this project are documented in this file.

The format is based on Keep a Changelog, and this project uses semantic
versioning.

## [Unreleased]

### Added

- Clean-room Lavalink v4-compatible REST and WebSocket server.
- Session/player registry, source manager registry, and event subsystem.
- Symphonia decode, resampling, DSP filters, and Opus encoding pipeline.
- Discord Voice gateway, RTP encryption, and UDP transport.
- Playback scheduler with cancellation, pause/resume, seek, metrics, natural
  completion, and playback failure cleanup.
- Prometheus metrics, security middleware, native plugin loader, Docker image,
  OpenAPI description, CI workflow, and migration documentation.

### Known limitations

- Full DAVE MLS group-state interoperability is not implemented.
- Audio sources are decoded fully in memory instead of constant-memory
  streaming.
- Native plugin ABI v1 does not yet register dynamic sources or PCM filters.
- Redis-backed cluster migration and in-process TLS termination are not
  implemented.
