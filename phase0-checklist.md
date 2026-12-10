# Phase 0 checklist

- [ ] Discover and read the installed `rust-anything` skill in Claude Code environment.
- [ ] Run `scripts/fetch-reference.sh` and record commit hashes/licenses.
- [ ] Determine exact Lavadsp upstream dependency from Lavalink 4.2.2 version catalog/build files.
- [ ] Compare each SPEC section against pinned source, not only docs.
- [ ] Capture real REST/WS golden fixtures from Lavalink 4.2.2.
- [ ] Add fixtures for auth failure, missing/null/value patch fields, load result variants, all WS ops, resume/disconnect, filters and routeplanner.
- [ ] Confirm target release is still 4.2.2 or intentionally update target and all pinned references.
- [ ] Human review and sign-off on `SPEC/DISCREPANCIES.md`.
- [ ] Confirm workspace bootstrap builds in the target developer environment.

Phase 0 is not complete until fixtures are captured from a running reference server; docs-only payload examples are not golden fixtures.
