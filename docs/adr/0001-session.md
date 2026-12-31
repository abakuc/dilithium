# ADR 0001: Reconstruct before proposing credit

## Status

Proposed, 2026-12-29. Owner review pending.

## Context

Delayed events and duplicates can change the order seen by the host. A
forecast can help scheduling while leaving the confirmed charge unknown.

## Decision

Use a deterministic Rust decision core compiled to Wasm and a Go host.
Require complete measured intervals for delivery and eligible, confirmed
pricing for credit. Keep the simulator independent. Reusing its decision
implementation would hide correlated errors.

## Consequences

A session with missing prices can yield a delivery and unresolved credit.
Only the pinned synthetic plan reaches the disposable comparison. Live
device control and automatic settlement remain outside this scope.

## Evidence

The [contract](../../specs/session.md) defines the boundaries.
The [session comparisons](../../tests/session.rs) exercise adverse inputs.

## Supersedes

None.
