# Codec Specification

## Status

No codec implementation exists in the first slice. This document defines the
interface and the evidence required before any codec code or parity claim.
The first slice only handles HTTP validation and the captured error paths;
valid encoded-track input returns a documented `501 Not Implemented`/deferred
response.

## Non-negotiable rules

- Do not invent encoded-track byte layouts, magic numbers, version fields or
  fixtures.
- Do not claim Lavaplayer 2.2.7 codec parity without real fixtures and
  cross-runtime tests.
- Do not use real user content, real Discord audio or production secrets as test
  fixtures. Use synthetic, authorized inputs or a safe captured corpus.
- `CODEC-05_full_codec_blocked` remains BLOCKED. No safe codec corpus exists in
  the current G1 evidence.
- The encoded track is an opaque base64 string at the JSON protocol boundary.
  The Rust codec layer may interpret it only behind an explicit trait and a
  reviewed implementation.

## Why the format is not asserted here

The oracle uses Lavaplayer 2.2.7 (`dev.arbjerg:lavaplayer:2.2.7`) and its
`MessageInput`/`MessageOutput` APIs. The exact framing, version, chunking,
metadata and audio representation are behavior of that dependency and the
selected source/decoder. Reproducing them from memory or guessing is forbidden.
The pinned dependency and its official tests/API are the investigation source;
runtime fixtures must come from the isolated oracle or an authorized corpus.

## Interface sketch (to be implemented only after approval)

```text
trait TrackCodec:
    fn decode(encoded: &str) -> Result<DecodedTrack, CodecError>
    fn encode(track: &TrackData) -> Result<String, CodecError>

struct DecodedTrack:
    // opaque decoded audio/data + metadata, defined by the codec implementation
    // never exposed as a raw byte layout in REST responses unless the contract says so

enum CodecError:
    InvalidBase64
    UnsupportedVersion
    MalformedPayload
    UnsupportedCodec
    DecodeFailed { source: ... }
```

Requirements:

- Standard base64 input/output behavior consistent with the observed 500 for
  invalid base64 and the captured empty/missing parameter statuses.
- Explicit handling for empty payloads, unknown versions, truncation, invalid
  checksums/magic (if any), and oversized inputs.
- Deterministic errors and no panic on malformed input.
- No deserialization into executable code or plugin objects.
- Isolation from REST/session: codec errors map to API errors at the boundary.
- Tests: invalid base64 (captured), empty array (captured), missing params
  (captured), valid round-trip (blocked), cross-runtime equality (blocked),
  fuzz/robustness only after a safe corpus and explicit approval.

## Current API mapping

| Endpoint/case | Current behavior | Codec status |
|---|---|---|
| `GET /v4/decodetrack` missing both params | 400 `No track to decode provided` | No codec needed |
| `GET /v4/decodetrack?encodedTrack=notbase64` | 500 captured Java IllegalArgumentException message | Invalid-base64 path; no decode |
| `POST /v4/decodetracks` malformed/no body/wrong types | 400 `Bad Request` | No codec needed |
| `POST /v4/decodetracks` empty array | 400 `No tracks to decode provided` | No codec needed |
| Valid non-empty encoded tracks | 501 deferred | BLOCKED/UNRESOLVED |
| Player PATCH with encodedTrack | Deferred | BLOCKED/UNRESOLVED |
| Encode track for player response | Deferred | BLOCKED/UNRESOLVED |

## Investigation plan (not executed in this slice)

1. Read the pinned Lavaplayer 2.2.7 API and any official codec tests in a
   read-only, license-compliant manner. Record exact classes/methods and the
   format claim.
2. Define a synthetic capture procedure using the isolated oracle or a controlled
   harness, with no real user content. Obtain at least one valid encoded track
   and a set of malformed inputs.
3. Verify fixture provenance (hash, source, timestamp, synthetic marker) and
   store it outside the reference repo/evidence unless explicitly approved.
4. Implement a codec behind the trait; run unit, round-trip and cross-runtime
   tests against the oracle.
5. Only then change `/v4/decodetrack(s)` from 501 to real behavior and update
   `COMPATIBILITY_EXCEPTIONS.md`/`TEST_MATRIX.md`.

## Compatibility constraints for the future

- Preserve the observed 500 for invalid base64 (captured fixture) unless a
  human explicitly approves a FIX.
- Preserve 400 for missing/empty/malformed/wrong-type array inputs.
- Do not change status codes or messages silently.
- Codec parity includes encoded-track output for player responses, not only
  decoding input.
- Document any difference in metadata, userData, version or error text as an
  explicit exception.
- A future WebAssembly plugin interface is separate; do not imply Java plugin
  compatibility.
