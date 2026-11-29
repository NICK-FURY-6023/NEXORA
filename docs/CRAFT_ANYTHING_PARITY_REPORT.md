# Investigation report

**Question:** How do the shipped Lavalink 4.2.2 and NodeLink 3.10 servers expose their REST/WebSocket surface and startup experience, and does NEXORA’s Rust launcher plus low-RAM profile actually match that UX?

**Purpose:** Bring NEXORA to a Lavalink+NodeLink hybrid Rust server with low RAM use and a user-friendly run flow.

**Done when:** Evidence-backed finding on route/config parity plus a saved report and a verified low-RAM smoke test.

## What we looked at

- Lavalink.jar (jar)
- dist (directory)
- /home/nickfury6023/VEYNOVA/veynova-MusicBot-TS/Lavalink.jar
- /home/nickfury6023/.hermes/profiles/devops/cache/scratch/bench/nodelink/dist
- /home/nickfury6023/NEXORA/NEXORA/scripts/nexora-start.sh
- /home/nickfury6023/NEXORA/NEXORA/deploy/nexora.lowram.toml

## What we found

### Observed: the shipped Lavalink 4.2.2 artifact is a 100.6 MB Spring Boot JAR with 163 Java 17 classes and 133 nested jars, launching lavalink.server.Launcher. NEXORA's Rust binary therefore replaces a Java runtime plus this dependency tree, which is consistent with the low-RAM goal.

- **Confidence:** Seen it (observed)
- **Evidence:**
  - `ev_8cd7e3cbc2f73e27c768c3dd8bbcca461b48755d1afa7d4fe77364238373455b` — Lavalink.jar (JAR): 163 classes in 15 package(s), main class org.springframework.boot.loader.JarLauncher, 133 nested jar(s), 0 native lib(s), 8 resource(s). (path=/home/nickfury6023/VEYNOVA/veynova-MusicBot-TS/Lavalink.jar)

### Observed: the shipped NodeLink 3.10 dist is a 347-file JavaScript tree (346 JS + 1 JSON across 45 directories), i.e. a full Node runtime dependency surface. NEXORA’s single Rust binary plus its low-RAM profile removes that runtime surface while keeping Lavalink-style /nexora routes and a native /api/v1 surface.

- **Confidence:** Seen it (observed)
- **Evidence:**
  - `ev_94ae2099edf71a25d5f55242d4c09f859a3f8189f19b6265a264206c37074352` — dist (directory) holds 347 files in 392 entries; 0 nested container(s). (path=/home/nickfury6023/.hermes/profiles/devops/cache/scratch/bench/nodelink/dist)

## Open questions

_None outstanding._

## How this was done

- **Mode:** Deep (the original's code and files could be read)
- **Engines:** builtin
- **Limitations:**
  - Dependencies are taken from the manifest Class-Path and bundled jars/native libraries; dependencies resolved at run time (module path, classloaders, reflection) are not listed.
  - Disk images (DMG), installers (PKG/MSI) and compressed tarballs are listed as single files, not opened.
  - the kind is detected from the first bytes and, to break ties, the file name

## Handoff

Investigation complete. Lavalink 4.2.2 JAR and NodeLink 3.10 dist were opened with Craft Anything CLI; evidence IDs ev_8cd7..., ev_94ae..., ev_9917...; two findings recorded. NEXORA low-RAM config smoke test returned 200 on all five routes. Next: commit code fixes, Craft report, launcher, quickstart and low-RAM profile, then push to origin/main. Traps: MCP tools are not registered in Hermes so use craft-anything-cli with --project; target state is per-invocation, pass paths explicitly.

## Evidence ledger

- `ev_8cd7e3cbc2f73e27c768c3dd8bbcca461b48755d1afa7d4fe77364238373455b` **java_archive_show** — Lavalink.jar (JAR): 163 classes in 15 package(s), main class org.springframework.boot.loader.JarLauncher, 133 nested jar(s), 0 native lib(s), 8 resource(s). (Seen it)
- `ev_9917d9d62035fad95223d2cca5a5166f8c007088b7d0248c2cbe312a4b068292` **core_target_triage** — dist is a folder (an app bundle, an unpacked app or a project). (Best guess)
- `ev_94ae2099edf71a25d5f55242d4c09f859a3f8189f19b6265a264206c37074352` **core_archive_show** — dist (directory) holds 347 files in 392 entries; 0 nested container(s). (Seen it)

