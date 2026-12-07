# 0088. Security fixes are exempt from the two-week rule

Date: 2026-12-07
Status: Accepted

Amends ADR 0006, as freemapper-core ADR 0052 amends its ADR 0004 and freemapper ADR 0244 its ADR 0012.

## Context

ADR 0006 holds every third-party dependency at least two weeks old. On 2026-12-07 RustSec published
RUSTSEC-2026-0649 for `serde_json` 1.0.131 to 1.0.156: deserializing a `RawValue` from a `Map` skips the JSON
check. The fix, 1.0.157, appeared the same day. `cargo deny` fails every branch until the lock moves, and
freemapper-core pinned `serde_json = "=1.0.154"`, so freemapper-print could not move without a new core release.

freemapper-print does not use `RawValue`.

## Decision

A version that fixes a RustSec advisory against a dependency in use may be taken on the day it appears. The
changelog names the advisory. The exemption covers the fixing release only; the next ordinary update follows
the two-week rule again.

For RUSTSEC-2026-0649 the core pin moves from v0.38.0 to v0.39.0, which only pins `serde_json` 1.0.157. No other
crate changes in `Cargo.lock`, and the code needs no change.

## Consequences

- `cargo deny` turns green again on every branch once this is on `main`.
- Cost if wrong: a fault in a fresh fix release reaches freemapper-print at once; the tests and `cargo deny`
  stay the guard.

Source: user decision, 2026-12-07; RUSTSEC-2026-0649; freemapper-core ADR 0052; freemapper ADR 0244.
