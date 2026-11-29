# Brief

**Question:** How do the shipped Lavalink 4.2.2 and NodeLink 3.10 servers expose their REST/WebSocket surface and startup experience, and does NEXORA’s Rust launcher plus low-RAM profile actually match that UX?

**Purpose:** Bring NEXORA to a Lavalink+NodeLink hybrid Rust server with low RAM use and a user-friendly run flow.

**Targets:**
- /home/nickfury6023/VEYNOVA/veynova-MusicBot-TS/Lavalink.jar
- /home/nickfury6023/.hermes/profiles/devops/cache/scratch/bench/nodelink/dist
- /home/nickfury6023/NEXORA/NEXORA/scripts/nexora-start.sh
- /home/nickfury6023/NEXORA/NEXORA/deploy/nexora.lowram.toml

**Constraints:**
- Static investigation only: do not execute the target apps
- Clean-room claims must be labelled; deep mode is available
- No secrets or credentials in notes

**Done when:** Evidence-backed finding on route/config parity plus a saved report and a verified low-RAM smoke test.
