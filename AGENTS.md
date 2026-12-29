# Dilithium contributor notes

## This repository

Read the README, specifications and proof scope before changing behaviour.
Use synthetic data only. Keep proprietary code, credentials, real identifiers
and generated evidence out of Git. Preserve existing work.

## Commands

Run the documented checks in the README. Keep economic decisions in Rust,
compile the same core to Wasm and use Go for orchestration. Add no Python.
Public builds must run independently. Use disposable fixtures for integration.

## Gates

Keep specifications, initial states, negative controls and comparisons together.
Treat a proposal, a model result, an observed posting and a release approval
as distinct facts. Never infer entitlement from missing evidence.
