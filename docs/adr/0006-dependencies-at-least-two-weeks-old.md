# 0006. Dependencies at least two weeks old

Date: 2026-11-08
Status: Accepted

## Context

freemapper only uses crate versions that are at least two weeks old (its ADR 0012). freemapper-print shares
its tooling and many of its crates.

## Decision

Every dependency version must be at least two weeks old. Where a newer release is younger, the older version is
pinned exactly, in `Cargo.toml` or in `Cargo.lock` for transitive crates. The first `Cargo.lock` was taken from
freemapper, so shared crates start at versions already checked there.

## Exemption

The suite's own crates from freemapper-core are exempt. A core release may be pinned on the day it appears
(core ADR 0004, ADR 0042). Third-party crates keep this rule.

## Amendment 2026-12-05

A release that is younger than two weeks may be taken when every older release of the crate is yanked, because cargo-deny
denies yanked crates (ADR 0068). `pin-project-lite` 0.2.19 (2026-12-02) is the case: 0.2.14 to 0.2.18 are yanked, and freemapper
uses 0.2.19 as well. The person decided this on 2026-12-05.

## Amendment 2026-12-07

A release that fixes a RustSec advisory may be taken on the day it appears (ADR 0088).

## Consequences

- `cargo update` can pull in a version that is too young, so every lock file change is checked against this
  rule.
- Cost if wrong: fixes from the newest releases arrive up to two weeks later.

Source: freemapper ADR 0012.
