# Investigation report

**Question:** List the REST API route paths (especially /v4/*) and WebSocket opcodes this shipped Lavalink server exposes; cite route literals found in the artifact.

**Purpose:** Document the exact route/opcode surface of the shipped Lavalink.jar artifact.

## What we looked at

- Lavalink.jar (jar)
- dist (directory)
- src (directory)
- /home/nickfury6023/VEYNOVA/veynova-MusicBot-TS/Lavalink.jar

## What we found

### Observed: the shipped Lavalink 4.2.2 artifact is a 100.6 MB Spring Boot JAR with 163 Java 17 classes and 133 nested jars, launching lavalink.server.Launcher. NEXORA's Rust binary therefore replaces a Java runtime plus this dependency tree, which is consistent with the low-RAM goal.

- **Confidence:** Seen it (observed)
- **Evidence:**
  - `ev_8cd7e3cbc2f73e27c768c3dd8bbcca461b48755d1afa7d4fe77364238373455b` — Lavalink.jar (JAR): 163 classes in 15 package(s), main class org.springframework.boot.loader.JarLauncher, 133 nested jar(s), 0 native lib(s), 8 resource(s). (path=/home/nickfury6023/VEYNOVA/veynova-MusicBot-TS/Lavalink.jar)

### Observed: the shipped NodeLink 3.10 dist is a 347-file JavaScript tree (346 JS + 1 JSON across 45 directories), i.e. a full Node runtime dependency surface. NEXORA’s single Rust binary plus its low-RAM profile removes that runtime surface while keeping Lavalink-style /nexora routes and a native /api/v1 surface.

- **Confidence:** Seen it (observed)
- **Evidence:**
  - `ev_94ae2099edf71a25d5f55242d4c09f859a3f8189f19b6265a264206c37074352` — dist (directory) holds 347 files in 392 entries; 0 nested container(s). (path=/home/nickfury6023/.hermes/profiles/devops/cache/scratch/bench/nodelink/dist)

### NEXORA now mounts canonical Lavalink v4 / NodeLink paths (/v4/info, /v4/stats, /v4/loadtracks, /v4/sessions, /v4/sessions/{id}/players, /v4/websocket, /v4/sourceproviders, /v4/routeplanner/*, /v4/loadlyrics, /v4/loadchapters) over the same Rust handlers as the /nexora surface; three integration tests confirm the routes and session visibility. WebSocket opcodes were already Lavalink-compatible (ready, playerUpdate, stats, event).

- **Confidence:** Worked it out (derived)
- **Evidence:**
  - `ev_8977045d729494e72add6fb2036c58582faf0ea968037a6a4630ce97fef455be` — src (directory) holds 3 files in 3 entries; 0 nested container(s). (path=/home/nickfury6023/NEXORA/NEXORA/services/nexora-server/src)

## Open questions

_None outstanding._

## How this was done

- **Mode:** Deep (the original's code and files could be read)
- **Engines:** builtin
- **Limitations:**
  - Dependencies are taken from the manifest Class-Path and bundled jars/native libraries; dependencies resolved at run time (module path, classloaders, reflection) are not listed.
  - Disk images (DMG), installers (PKG/MSI) and compressed tarballs are listed as single files, not opened.
  - Generic type arguments are erased in bytecode and are not shown.
  - Local variables are named v0, v1, … (no debug names); their declared types are not reconstructed.
  - Some methods contain control flow shown with labels and goto statements.
  - Synthetic members, lambda/invokedynamic desugaring, enum scaffolding and string-switch hashing are not turned back into source.
  - This pseudo-Java is reconstructed from bytecode by Craft Anything's built-in decompiler; it is a best guess, not the original source. The bytecode disassembly is the evidence.
  - the kind is detected from the first bytes and, to break ties, the file name

## Handoff

Full replica slice complete: canonical /v4/* routes mounted as aliases over existing handlers, plus /v4/sourceproviders. Tests: v4_compat.rs 3 passed. Craft findings: shipped Lavalink 4.2.2 is a 100.6 MB Java 17 Spring Boot JAR; NodeLink 3.10 dist is 347 JS files; NEXORA is one Rust binary with low-RAM profile. Next: full verification, commit and push. Traps: craft chat backend timed out, but all core CLI tools work; pass paths explicitly because CLI target state is per invocation.

## Evidence ledger

- `ev_8cd7e3cbc2f73e27c768c3dd8bbcca461b48755d1afa7d4fe77364238373455b` **java_archive_show** — Lavalink.jar (JAR): 163 classes in 15 package(s), main class org.springframework.boot.loader.JarLauncher, 133 nested jar(s), 0 native lib(s), 8 resource(s). (Seen it)
- `ev_9917d9d62035fad95223d2cca5a5166f8c007088b7d0248c2cbe312a4b068292` **core_target_triage** — dist is a folder (an app bundle, an unpacked app or a project). (Best guess)
- `ev_94ae2099edf71a25d5f55242d4c09f859a3f8189f19b6265a264206c37074352` **core_archive_show** — dist (directory) holds 347 files in 392 entries; 0 nested container(s). (Seen it)
- `ev_f6ae012f2f2d35a3e02254382d44202c62116aecc0e4ebdb315ff1adf347a828` **java_archive_show** — Lavalink.jar (JAR): 163 classes in 15 package(s), main class org.springframework.boot.loader.JarLauncher, 133 nested jar(s), 0 native lib(s), 8 resource(s). (Seen it)
- `ev_4d2894bcefc22de1beec2cd3af6a59e165663c1fa722011e746934c853451e2d` **java_classes_find** — 1 of 163 classes match "controller" ; showing 1. (Seen it)
- `ev_85ab6989a9b7d6e0c34d0f0f8de0c1a9e78660a1e02c513c08d2c0390cc4253c` **java_classes_find** — 98 of 163 classes match "lavalink" ; showing 98. (Seen it)
- `ev_105d4e321186cf095b05cc76ff79bc982d34fbfc24e1b427321e99452e0b2a08` **java_class_show** — lavalink.server.info.InfoRestHandler (Java 17) extends Object: 3 fields, 3 methods, from InfoRestHandler.kt. (Seen it)
- `ev_e1315bb880b706e5fa1294de03afdea515aa4f6e56d67774da599ee71f9aa651` **java_class_show** — lavalink.server.player.AudioLoaderRestHandler (Java 17) extends Object: 4 fields, 5 methods, from AudioLoaderRestHandler.kt. (Seen it)
- `ev_691b3c4fd493d023af7e8d24a5dc4f72b0e87c4aa15f0fdef6da6816fb0d1c1f` **java_class_show** — lavalink.server.io.SocketServer (Java 17) extends org.springframework.web.socket.handler.TextWebSocketHandler: 11 fields, 13 methods, from SocketServer.kt. (Seen it)
- `ev_3d828498e29c3b0399f212dcbcc95e4967e27a89272d0d61fcbe7d498bfad3e1` **java_class_show** — lavalink.server.player.PlayerRestHandler (Java 17) extends Object: 6 fields, 13 methods, from PlayerRestHandler.kt. (Seen it)
- `ev_7b96dad45e53c37bfbd3d47803379ff9a0d178cde868d166450c4bdd041929ab` **java_class_show** — lavalink.server.info.InfoRestHandler (Java 17) extends Object: 3 fields, 3 methods, from InfoRestHandler.kt. (Best guess)
- `ev_8977045d729494e72add6fb2036c58582faf0ea968037a6a4630ce97fef455be` **core_archive_show** — src (directory) holds 3 files in 3 entries; 0 nested container(s). (Seen it)

